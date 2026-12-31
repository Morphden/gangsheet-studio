#[path = "src/icon.rs"]
mod icon;
fn main() -> std::io::Result<()> {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=Cargo.toml");
    println!("cargo:rerun-if-changed=src/icon.rs");
    println!("cargo:rerun-if-env-changed=GANGSHEET_WINDRES");
    let Some(windres) = std::env::var_os("GANGSHEET_WINDRES") else {
        return Ok(());
    };
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    // One 64 × 64 BGRA bitmap, followed by the 1-bit transparency mask.
    let mut b = vec![0u8, 0, 1, 0, 1, 0, 64, 64, 0, 0, 1, 0, 32, 0];
    for n in [
        40u32 + 64 * 64 * 4 + 512,
        22,
        40,
        64,
        128,
        0x200001,
        0,
        16384,
        0,
        0,
        0,
        0,
    ] {
        b.extend(n.to_le_bytes());
    }
    for y in (0..64).rev() {
        for x in 0..64 {
            let [r, g, blue, a] = icon::pixel(x, y);
            b.extend([blue, g, r, a])
        }
    }
    b.extend([0; 512]);
    std::fs::write(out.join("studio.ico"), b)?;
    let version = env!("CARGO_PKG_VERSION");
    let numeric = format!(
        "{},{},{},0",
        env!("CARGO_PKG_VERSION_MAJOR"),
        env!("CARGO_PKG_VERSION_MINOR"),
        env!("CARGO_PKG_VERSION_PATCH")
    );
    std::fs::write(
        out.join("app.rc"),
        format!(
            r#"1 ICON "studio.ico"
1 VERSIONINFO
FILEVERSION {numeric}
PRODUCTVERSION {numeric}
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904B0"
    BEGIN
      VALUE "FileDescription", "Gangsheet Studio"
      VALUE "ProductName", "Gangsheet Studio"
      VALUE "FileVersion", "{version}"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x0409, 1200
  END
END
"#
        ),
    )?;
    let r = std::process::Command::new(windres)
        .current_dir(&out)
        .args(["-i", "app.rc", "-O", "coff", "-o", "app.o"])
        .status()?;
    if !r.success() {
        return Err(std::io::Error::other("Could not embed Windows resources"));
    }
    println!("cargo:rustc-link-arg={}", out.join("app.o").display());
    Ok(())
}
