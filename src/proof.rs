//! Reproducible sample projects and opt-in local print trials.
use crate::{art, export, layout, model::*, project};
use anyhow::{Result, ensure};
use std::{fs, path::PathBuf, sync::atomic::AtomicBool, time::Instant};
/// Package the built-in artwork only. Never collect operator projects from disk.
pub fn write_samples(dir: &std::path::Path) -> Result<()> {
    fs::create_dir_all(dir)?;
    let mut job = project::sample()?;
    let sheet = dir.join("Ridge and Bloom.gang");
    let roll = dir.join("1 m roll - trim last.gang");
    ensure!(
        !sheet.exists() && !roll.exists(),
        "Choose a fresh sample directory."
    );
    project::save(&job, &sheet)?;
    job.mat.roll = true;
    job.mat.limit = METER;
    job.mat.slice = Slice::TrimLast;
    job.mat.pricing.basis = Basis::Meter;
    layout::arrange(&mut job, &AtomicBool::new(false))?;
    project::save(&job, &roll)?;
    Ok(())
}

pub fn run() -> Result<()> {
    let dir = PathBuf::from(
        std::env::args_os()
            .nth(2)
            .ok_or_else(|| anyhow::anyhow!("Pass output directory"))?,
    );
    if std::env::args().nth(1).as_deref() == Some("--samples") {
        return write_samples(&dir);
    }
    fs::create_dir_all(&dir)?;
    let start = Instant::now();
    let flag = AtomicBool::new(false);
    let mut job = project::sample()?;
    if let Some(source) = std::env::args_os().nth(4) {
        job = project::load(&PathBuf::from(source))?;
    }
    if std::env::args().nth(1).as_deref() == Some("--bench") {
        job.arts.clear();
        job.spots.clear();
        job.title = "Volume trial".into();
        job.mat.roll = true;
        for i in 0..100u8 {
            let mut bytes = vec![];
            let mut img =
                image::RgbaImage::from_pixel(1200, 1800, image::Rgba([i * 2, 90, 170, 255]));
            for row in 0..1800 {
                img.put_pixel(row % 1200, row, image::Rgba([22, 55, i, 140]))
            }
            img.write_to(
                &mut std::io::Cursor::new(&mut bytes),
                image::ImageFormat::Png,
            )?;
            let mut a = art::from_bytes(format!("Art{i}.png"), bytes)?;
            a.qty = 20;
            job.arts.push(a);
        }
        let a = start.elapsed();
        layout::arrange(&mut job, &flag)?;
        let b = start.elapsed();
        ensure!(
            job.pages() == 34 && job.qty() == 2000,
            "Volume count failed"
        );
        job.mat.nest = true;
        layout::arrange(&mut job, &flag)?;
        let c = start.elapsed();
        let dest = export::run(&job, &dir, &flag, |_, _| {})?;
        let result = format!(
            "100 originals, 2000 placements, {} parts, {} um. Generated and imported {:?}, rows {:?}, nest {:?}, export {:?}. Files {}",
            job.pages(),
            job.length(),
            a,
            b - a,
            c - b,
            start.elapsed() - c,
            dest.display()
        );
        fs::write(dir.join("measurements.txt"), result)?;
    } else {
        if let Some(mode) = std::env::args().nth(3) {
            job.mat.roll = true;
            job.mat.limit = if mode == "39in" { 39 * IN } else { METER };
            job.mat.slice = if mode == "last" {
                Slice::TrimLast
            } else {
                Slice::Full
            };
            job.mat.pricing.basis = Basis::Meter;
            layout::arrange(&mut job, &flag)?;
        }
        project::save(&job, &dir.join("Ridge and Bloom.gang"))?;
        job = project::load(&dir.join("Ridge and Bloom.gang"))?;
        for f in [Format::Png, Format::Tiff, Format::Pdf] {
            job.mat.format = f;
            layout::arrange(&mut job, &flag)?;
            export::run(&job, &dir, &flag, |_, _| {})?;
        }
        fs::write(
            dir.join("completed.txt"),
            format!(
                "{} pieces in {:?}, lengths {:?} micrometers, {}",
                job.qty(),
                start.elapsed(),
                job.heights(),
                job.price_text()
            ),
        )?;
    }
    Ok(())
}
