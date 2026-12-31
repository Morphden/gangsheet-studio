#![windows_subsystem = "windows"]
mod app;
mod art;
mod canvas;
mod dialogs;
mod export;
mod icon;
mod layout;
mod model;
mod panels;
mod project;
mod proof;
mod style;
#[cfg(test)]
mod tests;
fn main() {
    if let Err(e) = run() {
        if matches!(
            std::env::args().nth(1).as_deref(),
            Some("--proof" | "--bench" | "--samples" | "--preview")
        ) && let Some(arg) = std::env::args_os().nth(2)
        {
            let mut path = std::path::PathBuf::from(arg);
            path.set_extension("error.txt");
            let _ = std::fs::write(path, format!("{e:#}"));
        } else {
            rfd::MessageDialog::new()
                .set_title("Gangsheet Studio")
                .set_description(format!("{e:#}"))
                .show();
        }
        std::process::exit(1);
    }
}
fn run() -> anyhow::Result<()> {
    use eframe::egui::*;
    let mode = std::env::args_os().nth(1);
    let mode = mode.as_deref().and_then(|s| s.to_str());
    if matches!(mode, Some("--proof" | "--bench" | "--samples")) {
        return proof::run();
    }
    let shot = if mode == Some("--preview") {
        std::env::args_os().nth(2).map(std::path::PathBuf::from)
    } else {
        None
    };
    let im = image::RgbaImage::from_fn(64, 64, |x, y| image::Rgba(icon::pixel(x, y)));
    let icon = IconData {
        rgba: im.into_raw(),
        width: 64,
        height: 64,
    };
    let size = if std::env::args().nth(3).as_deref() == Some("minimum") {
        [1060., 620.]
    } else if std::env::args_os()
        .nth(3)
        .is_some_and(|s| s.to_string_lossy().starts_with("small"))
    {
        [1100., 675.]
    } else {
        [1340., 840.]
    };
    let viewport = ViewportBuilder::default()
        .with_inner_size(size)
        .with_min_inner_size([1060., 620.])
        .with_icon(icon);
    let options = eframe::NativeOptions {
        viewport,
        renderer: eframe::Renderer::Glow,
        hardware_acceleration: eframe::HardwareAcceleration::Preferred,
        persist_window: false,
        ..Default::default()
    };
    eframe::run_native(
        "Gangsheet Studio",
        options,
        Box::new(move |cc| {
            use eframe::glow::HasContext;
            let mut studio = app::Studio::new(&cc.egui_ctx, shot);
            if let Some(gl) = cc.gl.as_ref() {
                // SAFETY: eframe created the current GL context on this thread.
                studio.renderer = unsafe { gl.get_parameter_string(eframe::glow::RENDERER) };
            }
            Ok(Box::new(studio))
        }),
    )
    .map_err(|e| anyhow::anyhow!(e.to_string()))
}
