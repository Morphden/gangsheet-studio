use crate::{art, export, layout, model::*, project, style::*};
use anyhow::{Result, ensure};
use eframe::egui::*;
use std::{
    collections::HashMap,
    io::Write,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, Sender},
    },
    time::{Duration, Instant},
};

pub enum Msg {
    Progress(String),
    Loaded(Job, Option<PathBuf>, Option<String>),
    Arranged(Job),
    Saved(PathBuf),
    Exported(PathBuf),
    Fail(String),
}
pub struct Work {
    pub receiver: Receiver<Msg>,
    pub cancel: Arc<AtomicBool>,
    pub label: String,
    pub cancellable: bool,
}
#[derive(Copy, Clone, PartialEq)]
pub enum Dialog {
    Export,
    Rates,
    New,
    Open,
    Close,
    Sample,
    Presets,
    Done,
}
#[derive(Clone, Copy, Default, serde::Serialize, serde::Deserialize, PartialEq)]
#[serde(default)]
pub struct Preferences {
    pub dark: bool,
    pub unit: Unit,
}
impl Preferences {
    fn read() -> Self {
        std::fs::read(root().join("preferences.json"))
            .ok()
            .and_then(|d| serde_json::from_slice(&d).ok())
            .unwrap_or_default()
    }
    fn write(&self) -> Result<()> {
        project::atomic_file(&root().join("preferences.json"), |f| {
            f.write_all(&serde_json::to_vec_pretty(self)?)?;
            Ok(())
        })
    }
}
pub struct Studio {
    pub prefs: Preferences,
    pub renderer: String,
    pub j: Job,
    pub page: usize,
    pub selected: Option<usize>,
    pub dark_film: bool,
    pub zoom: f32,
    pub pan: Vec2,
    pub textures: HashMap<usize, TextureHandle>,
    pub history: Vec<Job>,
    pub redo: Vec<Job>,
    pub job_path: Option<PathBuf>,
    pub out: Option<PathBuf>,
    pub presets: Vec<Material>,
    pub modal: Option<Dialog>,
    pub work: Option<Work>,
    pub error: String,
    pub message: String,
    pub dirty: bool,
    pub sample: bool,
    pub pending: bool,
    pub reflow_at: Option<Instant>,
    pub changed: bool,
    pub skip_history: bool,
    pub dragging: Option<(usize, i64, i64)>,
    pub last_edit: Option<Instant>,
    pub closing: bool,
    pub preview: Option<PathBuf>,
    pub shot_count: u32,
    pub new_name: String,
}
fn root() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_default()
}
pub fn files() -> rfd::FileDialog {
    rfd::FileDialog::new().set_directory(root())
}
impl Studio {
    pub fn new(ctx: &Context, preview: Option<PathBuf>) -> Self {
        setup(ctx);
        let j = project::sample().unwrap_or_else(|_| Job::blank());
        let mut s = Self {
            j,
            page: 0,
            selected: None,
            dark_film: false,
            prefs: if preview.is_some() || cfg!(test) {
                Preferences::default()
            } else {
                Preferences::read()
            },
            renderer: String::new(),
            zoom: 1.,
            pan: Vec2::ZERO,
            textures: HashMap::new(),
            history: vec![],
            redo: vec![],
            job_path: None,
            out: None,
            presets: if preview.is_some() || cfg!(test) {
                project::defaults()
            } else {
                project::read_settings()
            },
            modal: None,
            work: None,
            error: String::new(),
            message: "".into(),
            dirty: false,
            sample: true,
            pending: false,
            reflow_at: None,
            changed: false,
            skip_history: false,
            dragging: None,
            last_edit: None,
            closing: false,
            preview,
            shot_count: 0,
            new_name: String::new(),
        };
        if !cfg!(test)
            && let Some(arg) = std::env::args_os().nth(1)
        {
            let p = PathBuf::from(arg);
            if p.is_file() {
                s.open(p);
            }
        }
        if s.preview.is_some() {
            match std::env::args().nth(3).as_deref() {
                Some(
                    mode @ ("dark" | "metric" | "slice" | "smallslice" | "smalldark"
                    | "smallexport" | "minimum" | "studio"),
                ) => {
                    s.prefs.dark = mode != "metric";
                    s.prefs.unit = if mode == "dark" {
                        Unit::Inches
                    } else {
                        Unit::Meters
                    };
                    if mode != "dark" {
                        s.j.mat.roll = true;
                        s.j.mat.limit = METER;
                        s.j.mat.slice = Slice::TrimLast;
                        s.j.mat.pricing.basis = Basis::Meter;
                        if let Err(err) = layout::arrange(&mut s.j, &AtomicBool::new(false)) {
                            s.error = err.to_string();
                        }
                    }
                    if mode == "studio" {
                        s.page = 2;
                    }
                    if matches!(mode, "slice" | "smallslice" | "smallexport" | "minimum") {
                        s.modal = Some(Dialog::Export);
                    }
                }
                Some("empty") => s.replace(Job::blank(), None, false),
                Some("export") => s.modal = Some(Dialog::Export),
                Some("rates") => s.modal = Some(Dialog::Rates),
                Some("editor") => {
                    s.page = 2;
                    if let Some(spot) = s.j.spots.get_mut(31) {
                        s.selected = Some(31);
                        spot.locked = true;
                    }
                }
                _ => {}
            }
        }
        apply_theme(ctx, s.prefs.dark);
        s
    }
    pub fn begin(
        &mut self,
        label: &str,
        cancellable: bool,
        work: impl FnOnce(Sender<Msg>, Arc<AtomicBool>) -> Result<Msg> + Send + 'static,
    ) {
        if self.work.is_some() {
            return;
        }
        let (tx, receiver) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let cancel = stop.clone();
        std::thread::spawn(move || {
            let msg = work(tx.clone(), stop).unwrap_or_else(|e| Msg::Fail(format!("{e:#}")));
            let _ = tx.send(msg);
        });
        self.work = Some(Work {
            receiver,
            cancel,
            label: label.into(),
            cancellable,
        });
    }
    pub fn remember(&mut self, before: Job) {
        if self.history.len() >= 45 {
            self.history.remove(0);
        }
        self.history.push(before);
        self.redo.clear();
        self.dirty = true;
        self.sample = false;
    }
    pub fn reset_view(&mut self) {
        self.page = 0;
        self.selected = None;
        self.pan = Vec2::ZERO;
        self.zoom = 1.;
        self.dragging = None
    }
    fn replace(&mut self, j: Job, path: Option<PathBuf>, sample: bool) {
        self.j = j;
        self.job_path = path;
        self.history.clear();
        self.redo.clear();
        self.pending = false;
        self.reflow_at = None;
        self.reset_view();
        self.dirty = false;
        self.sample = sample;
        self.error.clear();
        self.message.clear();
        self.skip_history = true;
    }
    pub fn arrange(&mut self) {
        let mut j = self.j.clone();
        self.reflow_at = None;
        self.message.clear();
        self.begin("Arranging artwork", true, move |_, c| {
            layout::arrange(&mut j, &c)?;
            Ok(Msg::Arranged(j))
        })
    }
    pub fn invalidate(&mut self) {
        self.changed = true;
        self.pending = true;
        self.reflow_at = Some(Instant::now() + Duration::from_millis(500));
        self.message.clear();
        self.error.clear()
    }
    pub fn check(&mut self) {
        self.error = layout::validate(&self.j)
            .err()
            .map(|e| e.to_string())
            .unwrap_or_default();
        self.pending = false;
        self.reflow_at = None;
    }
    pub fn undo(&mut self, redo: bool) {
        let next = if redo {
            self.redo.pop()
        } else {
            self.history.pop()
        };
        if let Some(j) = next {
            let old = std::mem::replace(&mut self.j, j);
            if redo {
                self.history.push(old)
            } else {
                self.redo.push(old)
            }
            self.selected = None;
            self.page = self.page.min(self.j.pages().saturating_sub(1));
            self.dirty = true;
            self.sample = false;
            self.skip_history = true;
            self.check();
            self.message.clear();
            self.last_edit = None;
            if !self.error.is_empty() {
                self.invalidate()
            }
        }
    }
    fn poll(&mut self, ctx: &Context) {
        while let Some(w) = &mut self.work {
            ctx.request_repaint_after(Duration::from_millis(60));
            let msg = match w.receiver.try_recv() {
                Ok(v) => v,
                Err(mpsc::TryRecvError::Empty) => break,
                Err(_) => Msg::Fail(
                    "Task interrupted. Check the source artwork and available memory.".into(),
                ),
            };
            if let Msg::Progress(p) = msg {
                w.label = p;
                continue;
            }
            self.work = None;
            match msg {
                Msg::Loaded(j, path, notice) => {
                    if let Some(n) = notice {
                        if self.sample {
                            self.history.clear();
                            self.redo.clear();
                            self.job_path = None;
                            self.sample = false;
                            self.dirty = true;
                        } else {
                            self.remember(self.j.clone())
                        }
                        self.j = j;
                        self.reset_view();
                        self.check();
                        self.message = n;
                        if !self.error.is_empty() {
                            self.pending = true;
                            self.reflow_at = None;
                            self.error = self.message.clone();
                        }
                    } else {
                        self.replace(j, path, false);
                        self.message = "Opened project".into()
                    }
                }
                Msg::Arranged(j) => {
                    if !self.pending && self.j.spots != j.spots {
                        self.remember(self.j.clone())
                    }
                    self.j = j;
                    self.selected = None;
                    self.page = self.page.min(self.j.pages().saturating_sub(1));
                    self.check();
                    self.message = format!("{} copies arranged", self.j.qty());
                }
                Msg::Saved(p) => {
                    self.message = format!("Saved {}", p.display());
                    self.dirty = false;
                    self.job_path = Some(p);
                    self.j.original_quote = Some(self.j.price_text());
                }
                Msg::Exported(p) => {
                    self.out = Some(p);
                    self.modal = Some(Dialog::Done)
                }
                Msg::Fail(e) => {
                    self.message = e.clone();
                    if self.pending {
                        self.error = e;
                        self.reflow_at = None
                    }
                }
                _ => {}
            }
        }
    }
    pub fn import(&mut self, paths: Vec<PathBuf>) {
        if paths.is_empty() {
            return;
        }
        let mut j = if self.sample {
            Job {
                mat: self.j.mat.clone(),
                title: "Untitled order".into(),
                ..Job::default()
            }
        } else {
            self.j.clone()
        };
        self.begin("Reading artwork", true, move |tx, c| {
            let mut failed = Vec::new();
            let mut count = 0;
            for (i, p) in paths.iter().enumerate() {
                ensure!(!c.load(Ordering::Relaxed), "Import cancelled");
                let _ = tx.send(Msg::Progress(format!(
                    "Reading file {} of {}",
                    i + 1,
                    paths.len()
                )));
                match art::load(p) {
                    Ok(a) => {
                        j.arts.push(a);
                        count += 1
                    }
                    Err(e) => failed.push(format!(
                        "{}: {e:#}",
                        p.file_name().unwrap_or_default().to_string_lossy()
                    )),
                }
            }
            ensure!(count > 0, "{}", failed.join("\n"));
            let n = match layout::arrange(&mut j, &c) {
                Ok(()) => format!("Imported {count} design(s)"),
                Err(e) => {
                    ensure!(!c.load(Ordering::Relaxed), "Import cancelled");
                    e.to_string()
                }
            };
            Ok(Msg::Loaded(
                j,
                None,
                Some(if failed.is_empty() {
                    n
                } else {
                    format!("{n}. Skipped {}", failed.join(", "))
                }),
            ))
        })
    }
    pub fn open(&mut self, p: PathBuf) {
        self.begin("Opening project", false, move |_, _| {
            Ok(Msg::Loaded(project::load(&p)?, Some(p), None))
        })
    }
    pub fn save(&mut self, as_new: bool) {
        if !self.ready() {
            return;
        }
        let j = self.j.clone();
        let path = if as_new { None } else { self.job_path.clone() }.or_else(|| {
            files()
                .set_title("Save editable project")
                .add_filter("Gangsheet project", &["gang"])
                .set_file_name(format!("{}.gang", export::safe_name(&j.title)))
                .save_file()
        });
        if let Some(mut path) = path {
            if path.extension().is_none() {
                path.set_extension("gang");
            }
            self.begin("Saving project", false, move |_, _| {
                project::save(&j, &path)?;
                Ok(Msg::Saved(path))
            })
        }
    }
    pub fn ready(&self) -> bool {
        self.work.is_none() && !self.pending && self.error.is_empty() && !self.j.spots.is_empty()
    }
    pub fn write_presets(&mut self) -> Result<()> {
        self.j.mat.validate()?;
        art::profile(&self.j.mat.profile)?;
        let name = self.new_name.trim().to_string();
        ensure!(!name.is_empty(), "Name the material first.");
        let mut p = self.presets.clone();
        let mut new = self.j.mat.clone();
        new.name = name.clone();
        if let Some(m) = p.iter_mut().find(|m| m.name == name) {
            *m = new
        } else {
            p.push(new)
        }
        project::atomic_file(&project::settings_path(), |f| {
            f.write_all(&serde_json::to_vec(&p)?)?;
            Ok(())
        })?;
        self.presets = p;
        self.j.mat.name = name;
        self.message = "Saved material preset beside the app".into();
        Ok(())
    }
    pub fn textures(&mut self, ctx: &Context) {
        let live = self
            .j
            .arts
            .iter()
            .map(|a| Arc::as_ptr(&a.src) as usize)
            .collect::<std::collections::HashSet<_>>();
        self.textures.retain(|k, _| live.contains(k));
        for a in &self.j.arts {
            let key = Arc::as_ptr(&a.src) as usize;
            self.textures.entry(key).or_insert_with(|| {
                let im = &a.src.preview;
                ctx.load_texture(
                    format!("art{key}"),
                    ColorImage::from_rgba_unmultiplied(
                        [im.width() as usize, im.height() as usize],
                        im.as_raw(),
                    ),
                    TextureOptions::LINEAR.with_mipmap_mode(Some(TextureFilter::Linear)),
                )
            });
        }
    }
    pub fn texture(&self, i: usize) -> TextureId {
        self.textures[&(Arc::as_ptr(&self.j.arts[i].src) as usize)].id()
    }
    pub fn command(&mut self, which: Dialog, ctx: &Context) {
        if self.dirty
            && matches!(
                which,
                Dialog::Open | Dialog::Close | Dialog::New | Dialog::Sample
            )
        {
            self.modal = Some(which);
            return;
        }
        match which {
            Dialog::New => self.replace(
                Job {
                    mat: self.presets[0].clone(),
                    ..Job::blank()
                },
                None,
                false,
            ),
            Dialog::Sample => {
                if let Ok(j) = project::sample() {
                    self.replace(j, None, true)
                }
            }
            Dialog::Open => {
                if let Some(p) = files()
                    .add_filter("Gangsheet project", &["gang"])
                    .pick_file()
                {
                    self.open(p)
                }
            }
            Dialog::Close => {
                self.closing = true;
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
            _ => self.modal = Some(which),
        }
    }
    fn view_controls(&mut self, ui: &mut Ui) {
        let theme = if self.prefs.dark { "Light" } else { "Dark" };
        if button(ui, theme, 78., 34., false)
            .on_hover_text("Switch the app theme. Film color is controlled separately.")
            .clicked()
        {
            self.prefs.dark = !self.prefs.dark;
        }
        ui.allocate_ui_with_layout(vec2(89., 35.), Layout::top_down(Align::Min), |ui| {
            let mut meters = self.prefs.unit == Unit::Meters;
            if dual(ui, ["in", "m"], &mut meters) {
                self.prefs.unit = if meters { Unit::Meters } else { Unit::Inches };
            }
        })
        .response
        .on_hover_text("Display lengths in inches or meters. Your pricing unit stays the same.");
    }

    fn top(&mut self, ctx: &Context) {
        let c = palette(self.prefs.dark);
        TopBottomPanel::top("header")
            .show_separator_line(false)
            .exact_height(66.)
            .frame(
                Frame::NONE
                    .fill(c.surface)
                    .inner_margin(Margin::symmetric(18, 0))
                    .stroke(Stroke::new(1_f32, c.border)),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(35., 35.), Sense::hover());
                    logo(ui.painter(), r);
                    let title = if ctx.content_rect().width() < 1090. {
                        "Gangsheet"
                    } else {
                        "Gangsheet Studio"
                    };
                    ui.label(bold(title, 19.));
                    ui.add_space(7.);
                    ui.separator();
                    ui.add_space(5.);
                    ui.scope(|ui| {
                        let w = (ui.available_width() - 729.).clamp(72., 220.);
                        if ui
                            .add(
                                TextEdit::singleline(&mut self.j.title)
                                    .desired_width(w)
                                    .hint_text("Order name")
                                    .font(strong(15.))
                                    .frame(false),
                            )
                            .on_hover_text("Rename this order")
                            .changed()
                        {
                            self.changed = true
                        }
                    });
                    if self.sample {
                        chip(ui, "SAMPLE", c.accent, c.tint)
                    } else if self.dirty {
                        ui.label(muted("Edited"));
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add_enabled_ui(self.ready(), |ui| {
                                button(ui, "Export files", 123., 36., true)
                            })
                            .inner
                            .clicked()
                        {
                            self.modal = Some(Dialog::Export)
                        }
                        self.view_controls(ui);
                        ui.add_space(5.);
                        ui.separator();
                        ui.add_space(5.);
                        ui.menu_button("More", |ui| {
                            if ui.button("Save project as...").clicked() {
                                ui.close();
                                self.save(true)
                            }
                            if ui.button("Open sample order").clicked() {
                                ui.close();
                                self.command(Dialog::Sample, ctx)
                            }
                            if ui.button("Material presets").clicked() {
                                ui.close();
                                self.new_name = self.j.mat.name.clone();
                                self.modal = Some(Dialog::Presets)
                            }
                        });
                        if ui
                            .add_enabled_ui(self.ready(), |ui| button(ui, "Save", 76., 34., false))
                            .inner
                            .on_hover_text("Save project  •  Ctrl+S")
                            .clicked()
                        {
                            self.save(false);
                        }
                        if button(ui, "Open", 78., 34., false).clicked() {
                            self.command(Dialog::Open, ctx)
                        }
                        if button(ui, "New", 74., 34., false).clicked() {
                            self.command(Dialog::New, ctx)
                        }
                    });
                });
            });
    }
    fn renderer_status(&self, ui: &mut Ui, c: Palette) {
        let driver = self.renderer.to_lowercase();
        let software = [
            "llvmpipe",
            "softpipe",
            "software",
            "swiftshader",
            "gdi generic",
            "basic render",
        ]
        .iter()
        .any(|v| driver.contains(v));
        let label = if software {
            "Software preview"
        } else if self.renderer.is_empty() {
            "OpenGL preview"
        } else {
            "GPU preview"
        };
        ui.label(muted(label).color(if software{c.muted}else{c.ok})).on_hover_text(format!(
            "OpenGL  ·  {}\nArtwork and sheet previews use this device. Print exports use the CPU.", self.renderer
        ));
    }

    fn bottom(&mut self, ctx: &Context) {
        let c = palette(self.prefs.dark);
        TopBottomPanel::bottom("status")
            .exact_height(32.)
            .frame(
                Frame::NONE
                    .fill(c.surface)
                    .inner_margin(Margin::symmetric(16, 0))
                    .stroke(Stroke::new(1_f32, c.border)),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    let (color, txt) = if !self.error.is_empty() {
                        (c.bad, self.error.as_str())
                    } else if self.pending {
                        (c.warn, "Layout needs updating")
                    } else if !self.message.is_empty() {
                        (c.muted, self.message.as_str())
                    } else if self.ready() {
                        (c.ok, "Layout checked")
                    } else {
                        (c.muted, "Ready for artwork")
                    };
                    let (r, _) = ui.allocate_exact_size(vec2(9., 9.), Sense::hover());
                    ui.painter().circle_filled(r.center(), 4., color);
                    let size = vec2((ui.available_width() - 345.).max(100.), 25.);
                    ui.allocate_ui_with_layout(size, Layout::left_to_right(Align::Center), |ui| {
                        ui.add(Label::new(muted(txt).color(color)).truncate())
                    })
                    .inner
                    .on_hover_text(txt);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(muted(format!(
                            "{} PPI    ·    {}    ·    Offline",
                            self.j.mat.ppi,
                            self.j.mat.format.ext().to_uppercase()
                        )));
                        ui.add_space(4.);
                        self.renderer_status(ui, c);
                    });
                });
            });
    }
}
impl eframe::App for Studio {
    fn clear_color(&self, _: &Visuals) -> [f32; 4] {
        palette(self.prefs.dark).border.to_normalized_gamma_f32()
    }
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        self.editor(ctx)
    }
}
impl Studio {
    pub fn editor(&mut self, ctx: &Context) {
        self.poll(ctx);
        if ctx.input(|i| i.viewport().close_requested())
            && !self.closing
            && (self.dirty || self.work.is_some())
        {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            if self.work.is_none() {
                self.modal = Some(Dialog::Close)
            }
        }
        self.changed = false;
        self.skip_history = false;
        if self.work.is_none() && self.modal.is_none() {
            let paths = ctx.input(|i| {
                i.raw
                    .dropped_files
                    .iter()
                    .filter_map(|f| f.path.clone())
                    .collect::<Vec<_>>()
            });
            self.import(paths);
            if !ctx.wants_keyboard_input() {
                if ctx.input(|i| i.modifiers.command && i.key_pressed(Key::Z)) {
                    self.undo(ctx.input(|i| i.modifiers.shift))
                }
                if ctx.input(|i| i.modifiers.command && i.key_pressed(Key::Y)) {
                    self.undo(true)
                }
                if ctx.input(|i| i.modifiers.command && i.key_pressed(Key::S)) {
                    self.save(false)
                }
                if ctx.input(|i| i.modifiers.command && i.key_pressed(Key::O)) {
                    self.command(Dialog::Open, ctx)
                }
                if ctx.input(|i| i.modifiers.command && i.key_pressed(Key::N)) {
                    self.command(Dialog::New, ctx)
                }
            }
        }
        let old = self.j.clone();
        let prefs = self.prefs;
        self.top(ctx);
        // Commit any field losing focus using the unit it was being edited in.
        let requested = std::mem::replace(&mut self.prefs, prefs);
        self.textures(ctx);
        self.bottom(ctx);
        self.left(ctx);
        self.right(ctx);
        self.workspace(ctx);
        self.dialogs(ctx);
        self.prefs = requested;
        if self.prefs != prefs {
            if self.prefs.dark != prefs.dark {
                apply_theme(ctx, self.prefs.dark);
            }
            if self.preview.is_none() && !cfg!(test) && self.prefs.write().is_err() {
                self.message =
                    "View settings apply for this session. The app folder is read-only.".into();
            }
            ctx.request_discard("View preferences changed");
        }
        if self.changed && !self.skip_history {
            if self
                .last_edit
                .is_none_or(|v| v.elapsed() > Duration::from_millis(450))
            {
                self.remember(old)
            } else {
                self.dirty = true;
                self.sample = false;
                self.redo.clear()
            }
            self.last_edit = Some(Instant::now());
        }
        if let Some(t) = self.reflow_at {
            if self.work.is_none()
                && self.modal.is_none()
                && Instant::now() >= t
                && !ctx.input(|i| i.pointer.any_down())
                && !ctx.wants_keyboard_input()
            {
                self.arrange()
            } else {
                ctx.request_repaint_after(Duration::from_millis(120))
            }
        }
        if let Some(dest) = self.preview.clone() {
            self.shot_count += 1;
            if self.shot_count == 5 {
                ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()))
            }
            ctx.request_repaint_after(Duration::from_millis(50));
            if let Some(image) = ctx.input(|i| {
                i.events.iter().find_map(|e| {
                    if let Event::Screenshot { image, .. } = e {
                        Some(image.clone())
                    } else {
                        None
                    }
                })
            }) {
                let bytes: Vec<u8> = image.pixels.iter().flat_map(|c| c.to_array()).collect();
                let _ = std::fs::write(dest.with_extension("renderer.txt"), &self.renderer);
                let _ = image::save_buffer(
                    dest,
                    &bytes,
                    image.width() as u32,
                    image.height() as u32,
                    image::ColorType::Rgba8,
                );
                self.closing = true;
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
        }
    }
}
