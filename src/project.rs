//! A project is a ZIP with a versioned order.json and numbered original files.
//! Restore only the referenced files in memory and revalidate the layout before use.
use crate::{art, layout, model::*};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File},
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

pub fn sample() -> Result<Job> {
    let mut a = art::from_bytes(
        "Ridge.svg".into(),
        include_bytes!("../sample/Ridge.svg").to_vec(),
    )?;
    let mut b = art::from_bytes(
        "Bloom.svg".into(),
        include_bytes!("../sample/Bloom.svg").to_vec(),
    )?;
    a.qty = 20;
    a.w = 4 * IN;
    a.h = 6 * IN;
    b.qty = 30;
    b.w = 7 * IN;
    b.h = 7 * IN;
    let mut j = Job {
        title: "Ridge & Bloom".into(),
        arts: vec![a, b],
        ..Job::default()
    };
    layout::arrange(&mut j, &AtomicBool::new(false))?;
    Ok(j)
}
pub fn atomic_file(path: &Path, write: impl FnOnce(&mut File) -> Result<()>) -> Result<()> {
    let tmp = path.with_file_name(format!(
        ".{}.{}.part",
        path.file_name().unwrap_or_default().to_string_lossy(),
        std::process::id()
    ));
    let mut f =
        File::create_new(&tmp).with_context(|| format!("Cannot create {}", tmp.display()))?;
    let result = write(&mut f).and_then(|_| Ok(f.sync_all()?));
    drop(f);
    let result = result.and_then(|_| Ok(fs::rename(&tmp, path)?));
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}
#[derive(Serialize, Deserialize)]
struct Manifest {
    version: u8,
    job: Job,
    sources: Vec<usize>,
}
pub fn save(j: &Job, path: &Path) -> Result<()> {
    layout::validate(j)?;
    let mut items = Vec::<&Vec<u8>>::new();
    let mut sources = vec![];
    for a in &j.arts {
        let bytes = &a.src.bytes;
        let id = items.iter().position(|&v| v == bytes).unwrap_or_else(|| {
            items.push(bytes);
            items.len() - 1
        });
        sources.push(id);
    }
    ensure!(
        items.iter().map(|b| b.len() as u64).sum::<u64>() <= 6_000_000_000,
        "This project exceeds the 6 GB original artwork limit. Split it into smaller projects."
    );
    let mut job = j.clone();
    job.original_quote = Some(j.price_text());
    let data = serde_json::to_vec(&Manifest {
        version: if j.mat.slice != Slice::Fit || j.mat.pricing.basis == Basis::Inch {
            2
        } else {
            1
        },
        job,
        sources,
    })?;
    ensure!(data.len() <= 96 << 20, "Project metadata exceeds 96 MiB.");
    atomic_file(path, |f| {
        let mut z = ZipWriter::new(&mut *f);
        let opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
        z.start_file("order.json", opts)?;
        z.write_all(&data)?;
        for (i, b) in items.iter().enumerate() {
            z.start_file(format!("originals/{i}"), opts)?;
            z.write_all(b)?
        }
        z.finish()?;
        f.flush()?;
        let mut check = ZipArchive::new(f)?;
        ensure!(
            check.len() == items.len() + 1,
            "Project write verification failed"
        );
        let mut bytes = Vec::new();
        check.by_name("order.json")?.read_to_end(&mut bytes)?;
        ensure!(bytes == data, "Damaged project manifest");
        Ok(())
    })
}
fn read_part(z: &mut ZipArchive<File>, name: &str, max: u64) -> Result<Vec<u8>> {
    let f = z.by_name(name)?;
    ensure!(f.size() <= max, "Project entry too large");
    let mut out = vec![];
    f.take(max + 1).read_to_end(&mut out)?;
    ensure!(out.len() as u64 <= max, "Invalid project size");
    Ok(out)
}
pub fn load(path: &Path) -> Result<Job> {
    let mut z = ZipArchive::new(File::open(path)?)?;
    ensure!(z.len() <= 2001, "Too many project entries");
    let Manifest {
        version,
        mut job,
        sources,
    } = serde_json::from_slice(&read_part(&mut z, "order.json", 96 << 20)?)?;
    ensure!(
        matches!(version, 1 | 2) && sources.len() == job.arts.len(),
        "Unsupported project version or invalid originals list"
    );
    job.validate_order()?;
    let mut originals = std::collections::HashMap::new();
    let mut total = 0u64;
    for (a, id) in job.arts.iter_mut().zip(sources) {
        if let std::collections::hash_map::Entry::Vacant(e) = originals.entry(id) {
            let data = read_part(&mut z, &format!("originals/{id}"), 512 << 20)?;
            total += data.len() as u64;
            ensure!(
                total <= 6_000_000_000,
                "This project exceeds the 6 GB original artwork limit."
            );
            e.insert(art::from_bytes(a.name.clone(), data)?.src);
        }
        a.src = originals[&id].clone();
    }
    layout::validate(&job)?;
    art::output_profile(&job)?;
    Ok(job)
}
pub fn defaults() -> Vec<Material> {
    let mut sticker = Material {
        name: "Sticker Vinyl".into(),
        nest: true,
        border: 3175,
        ..Material::default()
    };
    sticker.pricing.basis = Basis::Material;
    sticker.pricing.rate = 0.5;
    let mut roll = Material {
        name: "DTF Roll".into(),
        roll: true,
        ..Material::default()
    };
    roll.pricing.basis = Basis::Meter;
    roll.pricing.step = 0.1;
    vec![Material::default(), roll, sticker]
}
pub fn settings_path() -> PathBuf {
    std::env::current_exe()
        .unwrap_or_default()
        .with_file_name("materials.json")
}
pub fn read_settings() -> Vec<Material> {
    fs::read(settings_path())
        .ok()
        .and_then(|d| serde_json::from_slice::<Vec<Material>>(&d).ok())
        .filter(|m| !m.is_empty() && m.iter().all(|s| s.validate().is_ok()))
        .unwrap_or_else(defaults)
}
