//! Render from original artwork. Raster files use strips to bound sheet memory.
//! A staging directory keeps partially written sets out of the finished output.
use crate::{art, layout, model::*, project::atomic_file};
use anyhow::{Context, Result, ensure};
use image::{RgbaImage, imageops};
use pdf_writer::{Content, Filter, Finish, Name, Pdf, Rect, Ref};
use std::{
    borrow::Cow,
    collections::{BTreeSet, HashMap},
    fs::{self, File},
    io::{BufWriter, Write},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};
use tiff::{
    encoder::{Rational, TiffEncoder, TiffValue, colortype},
    tags::{ExtraSamples, ResolutionUnit, Tag, Type},
};

struct Icc<'a>(&'a [u8]);
impl TiffValue for Icc<'_> {
    const BYTE_LEN: u8 = 1;
    const FIELD_TYPE: Type = Type::UNDEFINED;
    fn count(&self) -> usize {
        self.0.len()
    }
    fn data(&self) -> Cow<'_, [u8]> {
        Cow::Borrowed(self.0)
    }
}
const LINES: u32 = 128;
struct Writer<'a> {
    j: &'a Job,
    icc: Vec<u8>,
    stop: &'a AtomicBool,
    cache: HashMap<(usize, u8), Arc<RgbaImage>>,
}
impl Writer<'_> {
    fn check(&self) -> Result<()> {
        ensure!(!self.stop.load(Ordering::Relaxed), "Export cancelled");
        Ok(())
    }
    fn bitmap(&mut self, id: usize, angle: u8) -> Result<Arc<RgbaImage>> {
        if let Some(img) = self.cache.get(&(id, angle)) {
            return Ok(img.clone());
        }
        let a = &self.j.arts[id];
        let ppi = self.j.mat.ppi;
        let (w, h) = (px(a.w, ppi) as u32, px(a.h, ppi) as u32);
        let bytes = w as u64 * h as u64 * 4;
        if bytes
            + self
                .cache
                .values()
                .map(|i| i.as_raw().len() as u64)
                .sum::<u64>()
            > 768 << 20
        {
            self.cache.clear()
        }
        let img = a
            .src
            .pixels(a.trim, w, h, &self.icc)
            .with_context(|| format!("Rendering {}", a.name))?;
        let img = Arc::new(match angle {
            1 => imageops::rotate90(&img),
            2 => imageops::rotate180(&img),
            3 => imageops::rotate270(&img),
            _ => img,
        });
        self.cache.insert((id, angle), img.clone());
        Ok(img)
    }
    fn strips(
        &mut self,
        spots: &[&Spot],
        w: u32,
        h: u32,
        mut emit: impl FnMut(&[u8]) -> Result<()>,
    ) -> Result<()> {
        let ppi = self.j.mat.ppi;
        let mut buf = vec![0; w as usize * 4 * LINES as usize];
        for y in (0..h).step_by(LINES as usize) {
            self.check()?;
            let end = (y + LINES).min(h);
            let band = &mut buf[..(end - y) as usize * w as usize * 4];
            band.fill(0);
            for &p in spots {
                let top = px(p.y, ppi) as u32;
                let left = px(p.x, ppi) as u32;
                let bottom = top + px(self.j.arts[p.art].size(p.turn).1, ppi) as u32;
                if bottom <= y || top >= end {
                    continue;
                }
                let img = self.bitmap(p.art, p.turn)?;
                let count = img.width() as usize * 4;
                ensure!(
                    left + img.width() <= w && bottom <= h,
                    "Copy falls outside output."
                );
                for row in top.max(y)..end.min(bottom) {
                    let start = ((row - y) * w + left) as usize * 4;
                    let from = (row - top) as usize * count;
                    let src = &img.as_raw()[from..from + count];
                    let dest = &mut band[start..start + count];
                    if self.j.mat.nest {
                        for (s, d) in src
                            .as_chunks::<4>()
                            .0
                            .iter()
                            .zip(dest.as_chunks_mut::<4>().0)
                        {
                            if s[3] != 0 {
                                ensure!(
                                    d[3] == 0,
                                    "Designs touch after rasterizing. Increase the gap and arrange again."
                                );
                                d.copy_from_slice(s)
                            }
                        }
                    } else {
                        dest.copy_from_slice(src)
                    }
                }
            }
            emit(band)?;
        }
        Ok(())
    }
    fn page(&mut self, file: &mut File, spots: &[&Spot], height: i64) -> Result<()> {
        let m = &self.j.mat;
        let p = m.ppi;
        let (w, h) = (px(m.width, p) as u32, px(height, p) as u32);
        match m.format {
            Format::Png => {
                let mut info = png::Info::with_size(w, h);
                info.color_type = png::ColorType::Rgba;
                info.bit_depth = png::BitDepth::Eight;
                info.icc_profile = Some(Cow::Owned(self.icc.clone()));
                let ppm = (p as f64 / 0.0254).round() as u32;
                info.pixel_dims = Some(png::PixelDimensions {
                    xppu: ppm,
                    yppu: ppm,
                    unit: png::Unit::Meter,
                });
                let mut buffer = BufWriter::new(file);
                let mut e = png::Encoder::with_info(&mut buffer, info)?;
                e.set_compression(png::Compression::Fast);
                let mut writer = e.write_header()?;
                let mut stream = writer.stream_writer_with_size(256 * 1024)?;
                self.strips(spots, w, h, |buf| Ok(stream.write_all(buf)?))?;
                stream.finish()?;
                writer.finish()?;
                buffer.flush()?;
            }
            Format::Tiff => {
                let mut e = TiffEncoder::new(file)?;
                let mut out = e.new_image::<colortype::RGB8>(w, h)?;
                out.extra_samples(&[ExtraSamples::UnassociatedAlpha])?;
                out.rows_per_strip(LINES)?;
                out.resolution(ResolutionUnit::Inch, Rational { n: p, d: 1 });
                out.encoder().write_tag(Tag::IccProfile, Icc(&self.icc))?;
                self.strips(spots, w, h, |buf| {
                    ensure!(
                        out.next_strip_sample_count() == buf.len() as u64,
                        "Invalid TIFF strip length"
                    );
                    Ok(out.write_strip(buf)?)
                })?;
                out.finish()?;
            }
            Format::Pdf => self.pdf(file, spots, height)?,
        }
        Ok(())
    }
    fn pdf(&mut self, file: &mut File, spots: &[&Spot], height: i64) -> Result<()> {
        let pt = |v| (inches(v) * 72.) as f32;
        let m = &self.j.mat;
        let mut pdf = Pdf::new();
        let mut id = Ref::new(1);
        let cat = id.bump();
        let pages = id.bump();
        let page = id.bump();
        let commands = id.bump();
        let profile = id.bump();
        pdf.catalog(cat).pages(pages);
        pdf.pages(pages).kids([page]).count(1);
        pdf.icc_profile(profile, &self.icc)
            .n(3)
            .alternate()
            .device_rgb();
        let mut refs = Vec::new();
        let mut vector = BTreeSet::new();
        for i in spots.iter().map(|s| s.art).collect::<BTreeSet<_>>() {
            self.check()?;
            let a = &self.j.arts[i];
            if a.src.svg && m.profile.is_empty() {
                let tree = art::tree(&a.src.bytes)?;
                if let Ok((chunk, r)) = svg2pdf::to_chunk(&tree, Default::default()) {
                    let mut remap = HashMap::new();
                    let chunk =
                        chunk.renumber(|old| *remap.entry(old).or_insert_with(|| id.bump()));
                    pdf.extend(&chunk);
                    refs.push((i, remap[&r]));
                    vector.insert(i);
                    continue;
                }
            }
            let img = if a.src.svg {
                self.bitmap(i, 0)?
            } else {
                let (_, _, w, h) = a.src.bounds(a.trim);
                Arc::new(a.src.pixels(a.trim, w, h, &self.icc)?)
            };
            let (w, h) = (img.width() as i32, img.height() as i32);
            let mut rgb = Vec::with_capacity(img.len() / 4 * 3);
            let mut alpha = Vec::with_capacity(img.len() / 4);
            for p in img.pixels() {
                rgb.extend_from_slice(&p.0[..3]);
                alpha.push(p[3])
            }
            let color = id.bump();
            let mask = id.bump();
            let rgb = deflate(&rgb)?;
            let alpha = deflate(&alpha)?;
            let mut x = pdf.image_xobject(color, &rgb);
            x.width(w).height(h).bits_per_component(8).s_mask(mask);
            x.color_space().icc_based(profile);
            x.filter(Filter::FlateDecode);
            x.finish();
            let mut a = pdf.image_xobject(mask, &alpha);
            a.width(w).height(h).bits_per_component(8);
            a.color_space().device_gray();
            a.filter(Filter::FlateDecode);
            a.finish();
            refs.push((i, color));
        }
        let mut pg = pdf.page(page);
        pg.parent(pages)
            .contents(commands)
            .media_box(Rect::new(0., 0., pt(m.width), pt(height)));
        {
            let mut res = pg.resources();
            let mut objects = res.x_objects();
            for (i, r) in refs {
                objects.pair(Name(format!("Art{i}").as_bytes()), r);
            }
        }
        pg.finish();
        let mut content = Content::new();
        for &s in spots {
            let art = &self.j.arts[s.art];
            let (w, h) = (pt(art.w), pt(art.h));
            let (x, y) = (pt(s.x), pt(height - s.y));
            let tr = match s.turn {
                1 => [0., -w, h, 0., x, y],
                2 => [-w, 0., 0., -h, x + w, y],
                3 => [0., w, -h, 0., x + h, y - w],
                _ => [w, 0., 0., h, x, y - h],
            };
            content.save_state().transform(tr);
            if vector.contains(&s.art) {
                let [l, t, w, h] = art.src.clip(art.trim);
                content.rect(0., 0., 1., 1.).clip_nonzero().end_path();
                content.transform([1. / w, 0., 0., 1. / h, -l / w, (t + h - 1.) / h]);
            }
            content
                .x_object(Name(format!("Art{}", s.art).as_bytes()))
                .restore_state();
        }
        pdf.stream(commands, &content.finish());
        file.write_all(&pdf.finish())?;
        Ok(())
    }
}
fn deflate(data: &[u8]) -> Result<Vec<u8>> {
    let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::fast());
    z.write_all(data)?;
    Ok(z.finish()?)
}
pub fn safe_name(s: &str) -> String {
    let name: String = s
        .chars()
        .take(70)
        .map(|c| {
            if c.is_alphanumeric() || " _-".contains(c) {
                c
            } else {
                '_'
            }
        })
        .collect();
    if name.trim().is_empty() {
        "Order".into()
    } else {
        name.trim().into()
    }
}
#[cfg(windows)]
fn available(path: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetDiskFreeSpaceExW(
            p: *const u16,
            free: *mut u64,
            total: *mut u64,
            totalfree: *mut u64,
        ) -> i32;
    }
    let path: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    let mut n = 0;
    // SAFETY: The path is a live, zero-terminated UTF-16 buffer and the optional outputs are null.
    (unsafe {
        GetDiskFreeSpaceExW(
            path.as_ptr(),
            &mut n,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    } != 0)
        .then_some(n)
}
pub fn run(
    j: &Job,
    folder: &Path,
    cancel: &AtomicBool,
    mut progress: impl FnMut(usize, usize),
) -> Result<PathBuf> {
    layout::validate(j)?;
    ensure!(j.qty() > 0, "Import artwork first.");
    let heights = j.heights();
    let mut parts = vec![vec![]; heights.len()];
    for p in &j.spots {
        parts[p.page].push(p)
    }
    let mut writer = Writer {
        j,
        icc: art::output_profile(j)?,
        stop: cancel,
        cache: Default::default(),
    };
    let m = &j.mat;
    #[cfg(windows)]
    if m.format == Format::Tiff
        && let Some(free) = available(folder)
    {
        let bytes = heights
            .iter()
            .map(|&h| {
                px(h, m.ppi) as u64 * px(m.width, m.ppi) as u64 * 4
                    + writer.icc.len() as u64
                    + 1024 * 1024
            })
            .sum::<u64>();
        ensure!(
            free > bytes,
            "Not enough space for uncompressed TIFF. Allow {:.2} GiB.",
            bytes as f64 / 1073741824.
        );
    }
    let base = safe_name(&j.title);
    let label = format!("{} - {}", base, m.format.ext().to_uppercase());
    let out = (0..10000)
        .map(|n| {
            if n == 0 {
                folder.join(&label)
            } else {
                folder.join(format!("{label} ({})", n + 1))
            }
        })
        .find(|p| !p.exists())
        .context("Choose another export folder")?;
    let staging = out.with_file_name(format!(
        ".{}.incomplete",
        out.file_name()
            .context("Invalid export folder")?
            .to_string_lossy()
    ));
    fs::create_dir(&staging)
        .context("Choose a writable folder without an unfinished export of this name")?;
    let mut created = Vec::new();
    let result = (|| -> Result<()> {
        for (i, &height) in heights.iter().enumerate() {
            writer.check()?;
            let path = staging.join(format!(
                "{base}_{:03}_of_{:03}.{}",
                i + 1,
                heights.len(),
                m.format.ext()
            ));
            progress(i, heights.len());
            atomic_file(&path, |file| writer.page(file, &parts[i], height))?;
            created.push(path);
        }
        writer.check()?;
        fs::rename(&staging, &out)?;
        Ok(())
    })();
    if result.is_err() {
        for path in created {
            let _ = fs::remove_file(path);
        }
        let _ = fs::remove_dir(&staging);
    }
    result?;
    Ok(out)
}
