use crate::model::*;
use anyhow::{Context, Result, anyhow, ensure};
use image::{
    DynamicImage, ImageDecoder, ImageReader, RgbaImage,
    imageops::{self, FilterType},
};
use moxcms::{ColorProfile, DataColorSpace, Layout};
use resvg::{tiny_skia as sk, usvg};
use std::{io::Cursor, path::Path, sync::Arc};
pub const GRID: usize = 224;
pub type Columns = Vec<(u16, u16)>;
#[derive(Default)]
pub struct Source {
    pub bytes: Vec<u8>,
    pub svg: bool,
    pub full: (u32, u32),
    pub crop: (u32, u32, u32, u32),
    pub preview: RgbaImage,
    pub columns: [Columns; 4],
    pub icc: Vec<u8>,
    pub warning: String,
}
pub fn srgb() -> Result<Vec<u8>> {
    Ok(ColorProfile::new_srgb().encode()?)
}
pub fn profile(data: &[u8]) -> Result<ColorProfile> {
    if data.is_empty() {
        return Ok(ColorProfile::new_srgb());
    }
    let p = ColorProfile::new_from_slice(data).context("Could not read the ICC profile")?;
    ensure!(
        p.color_space == DataColorSpace::Rgb,
        "Only RGB profiles are supported. Convert the source to RGB first."
    );
    Ok(p)
}
pub fn output_profile(j: &Job) -> Result<Vec<u8>> {
    if !j.mat.profile.is_empty() {
        profile(&j.mat.profile)?;
        return Ok((*j.mat.profile).clone());
    }
    if let Some(first) = j.arts.first() {
        let icc = &first.src.icc;
        if !icc.is_empty() && j.arts.iter().all(|a| a.src.icc == *icc) {
            return Ok(icc.clone());
        }
    }
    srgb()
}
fn convert(img: &mut RgbaImage, src: &[u8], dst: &[u8]) -> Result<()> {
    if src == dst || (src.is_empty() && dst == srgb()?) {
        return Ok(());
    }
    let transform = profile(src)?.create_transform_8bit(
        Layout::Rgba,
        &profile(dst)?,
        Layout::Rgba,
        Default::default(),
    )?;
    let mut buf = vec![0; img.width() as usize * 4];
    for row in img.as_mut().chunks_mut(buf.len()) {
        transform.transform(row, &mut buf)?;
        for (o, i) in row
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(buf.as_chunks::<4>().0)
        {
            o[..3].copy_from_slice(&i[..3])
        }
    }
    Ok(())
}
pub fn tree(bytes: &[u8]) -> Result<usvg::Tree> {
    let mut opt = usvg::Options::default();
    opt.image_href_resolver.resolve_string = Box::new(|_, _| None);
    let text = std::str::from_utf8(bytes).context("Use UTF-8 SVG")?;
    if text.contains("<text") {
        opt.fontdb_mut().load_system_fonts();
    }
    if text.contains("href") {
        let doc = usvg::roxmltree::Document::parse(text)?;
        for n in doc.descendants().filter(|e| e.is_element()) {
            for a in n.attributes().filter(|a| a.name() == "href") {
                ensure!(
                    a.value().starts_with('#') || a.value().starts_with("data:"),
                    "Embed linked SVG assets before importing."
                );
            }
        }
    }
    Ok(usvg::Tree::from_data(bytes, &opt)?)
}
fn render(t: &usvg::Tree, w: u32, h: u32, clip: [f32; 4]) -> Result<RgbaImage> {
    let mut p = sk::Pixmap::new(w, h).context("SVG render is too large")?;
    let sx = w as f32 / clip[2];
    let sy = h as f32 / clip[3];
    let tr = sk::Transform::from_row(
        sx / t.size().width(),
        0.,
        0.,
        sy / t.size().height(),
        -sx * clip[0],
        -sy * clip[1],
    );
    resvg::render(t, tr, &mut p.as_mut());
    let mut img =
        RgbaImage::from_raw(w, h, p.take()).context("Unexpected SVG pixel buffer size")?;
    unpremultiply(&mut img);
    Ok(img)
}
fn unpremultiply(img: &mut RgbaImage) {
    for p in img.pixels_mut() {
        let a = p[3] as u32;
        if a > 0 && a < 255 {
            for c in &mut p.0[..3] {
                *c = (((*c as u32) * 255 + a / 2) / a).min(255) as u8;
            }
        }
    }
}
fn resize(mut img: RgbaImage, w: u32, h: u32) -> RgbaImage {
    if img.dimensions() == (w, h) {
        return img;
    }
    for p in img.pixels_mut() {
        let a = p[3] as u32;
        if a != 255 {
            for c in &mut p.0[..3] {
                *c = ((*c as u32 * a + 127) / 255) as u8;
            }
        }
    }
    let mut out = imageops::resize(&img, w, h, FilterType::Triangle);
    unpremultiply(&mut out);
    out
}
fn decode(buf: &[u8]) -> Result<(RgbaImage, Vec<u8>)> {
    let mut d = ImageReader::new(Cursor::new(buf))
        .with_guessed_format()?
        .into_decoder()?;
    let (w, h) = d.dimensions();
    ensure!(
        w > 0 && h > 0 && w as u64 * h as u64 <= 110_000_000 && d.total_bytes() <= 800_000_000,
        "Artwork exceeds the single-image memory limit."
    );
    let icc = d.icc_profile()?.unwrap_or_default();
    profile(&icc)?;
    let o = d.orientation()?;
    let mut img = DynamicImage::from_decoder(d)?;
    img.apply_orientation(o);
    Ok((img.into_rgba8(), icc))
}
fn trim(img: &RgbaImage) -> Result<(u32, u32, u32, u32)> {
    let (mut l, mut t) = img.dimensions();
    let (mut r, mut b) = (0, 0);
    for (x, y, p) in img.enumerate_pixels() {
        if p[3] != 0 {
            l = l.min(x);
            t = t.min(y);
            r = r.max(x + 1);
            b = b.max(y + 1);
        }
    }
    ensure!(r > l && b > t, "The image is completely transparent.");
    Ok((l, t, r - l, b - t))
}
// Mark every cell touched by visible pixels. Closing interior holes protects cutouts.
fn outline(img: &RgbaImage, b: (u32, u32, u32, u32)) -> [Columns; 4] {
    let (l, t, w, h) = b;
    let n = GRID as u32;
    let mut bits = vec![false; GRID * GRID];
    for y in 0..h {
        let y0 = y * n / h;
        let y1 = ((y + 1) * n - 1) / h;
        for x in 0..w {
            if img.get_pixel(l + x, t + y)[3] != 0 {
                let x0 = x * n / w;
                let x1 = ((x + 1) * n - 1) / w;
                for iy in y0..=y1 {
                    for ix in x0..=x1 {
                        bits[(iy * n + ix) as usize] = true;
                    }
                }
            }
        }
    }
    let mut cols = std::array::from_fn(|_| vec![(n as u16, 0); GRID]);
    for y in 0..GRID {
        for x in 0..GRID {
            if bits[y * GRID + x] {
                for (k, (i, j)) in [
                    (x, y),
                    (GRID - 1 - y, x),
                    (GRID - 1 - x, GRID - 1 - y),
                    (y, GRID - 1 - x),
                ]
                .into_iter()
                .enumerate()
                {
                    let c = &mut cols[k][i];
                    c.0 = c.0.min(j as u16);
                    c.1 = c.1.max((j + 1) as u16);
                }
            }
        }
    }
    for c in &mut cols {
        if c.iter().all(|p| *p == (0, n as u16)) {
            c.clear()
        } else {
            for p in c.iter_mut() {
                if p.0 >= p.1 {
                    *p = (0, n as u16)
                }
            }
        }
    }
    cols
}
impl Source {
    pub fn bounds(&self, trim: bool) -> (u32, u32, u32, u32) {
        if trim {
            self.crop
        } else {
            (0, 0, self.full.0, self.full.1)
        }
    }
    pub fn clip(&self, trim: bool) -> [f32; 4] {
        let (x, y, w, h) = self.bounds(trim);
        let (f, g) = (self.full.0 as f32, self.full.1 as f32);
        [x as f32 / f, y as f32 / g, w as f32 / f, h as f32 / g]
    }
    pub fn pixels(&self, trimmed: bool, w: u32, h: u32, dst: &[u8]) -> Result<RgbaImage> {
        ensure!(
            w > 0 && h > 0 && w as u64 * h as u64 <= 110_000_000,
            "Single design exceeds 110 megapixels. Reduce output size or PPI."
        );
        let mut out = if self.svg {
            render(&tree(&self.bytes)?, w, h, self.clip(trimmed))?
        } else {
            let (mut original, _) = decode(&self.bytes)?;
            if trimmed {
                let (x, y, cw, ch) = self.crop;
                if self.full != (cw, ch) {
                    original = imageops::crop_imm(&original, x, y, cw, ch).to_image()
                }
            }
            resize(original, w, h)
        };
        convert(&mut out, &self.icc, dst)?;
        Ok(out)
    }
}
pub fn load(path: &Path) -> Result<Art> {
    ensure!(
        path.metadata()?.len() <= 512 * 1024 * 1024,
        "File exceeds 512 MiB."
    );
    let name = path
        .file_name()
        .context("No filename")?
        .to_string_lossy()
        .to_string();
    from_bytes(name, std::fs::read(path)?)
}
pub fn from_bytes(name: String, bytes: Vec<u8>) -> Result<Art> {
    let svg = name.to_lowercase().ends_with(".svg")
        || std::str::from_utf8(&bytes[..bytes.len().min(1024)]).is_ok_and(|s| s.contains("<svg"));
    let mut warning = String::new();
    let (img, icc) = if svg {
        let t = tree(&bytes)?;
        if String::from_utf8_lossy(&bytes).contains("<text") {
            warning =
                "SVG text depends on installed fonts. Convert text to paths for exact reprints."
                    .into()
        }
        let k = 1600. / t.size().width().max(t.size().height());
        (
            render(
                &t,
                (k * t.size().width()).round().max(1.) as u32,
                (k * t.size().height()).round().max(1.) as u32,
                [0., 0., 1., 1.],
            )?,
            vec![],
        )
    } else {
        let (i, p) = decode(&bytes).map_err(|e| anyhow!("{}: {e:#}", name))?;
        if p.is_empty() {
            warning = "No embedded ICC profile. Assuming sRGB.".into()
        }
        (i, p)
    };
    let full = img.dimensions();
    let crop = trim(&img)?;
    let columns = outline(&img, crop);
    let k = (420. / full.0.max(full.1) as f32).min(1.);
    let mut preview = resize(
        img,
        (full.0 as f32 * k).round().max(1.) as u32,
        (full.1 as f32 * k).round().max(1.) as u32,
    );
    convert(&mut preview, &icc, &[])?;
    let w = if svg {
        4 * IN
    } else {
        um(crop.2 as i64, 300).max(254)
    };
    let h = (w * crop.3 as i64 / crop.2 as i64).max(254);
    Ok(Art {
        name,
        w,
        h,
        qty: 1,
        trim: true,
        ratio: true,
        src: Arc::new(Source {
            bytes,
            svg,
            full,
            crop,
            preview,
            columns,
            icc,
            warning,
        }),
    })
}
