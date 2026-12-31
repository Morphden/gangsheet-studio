use crate::model::{Unit, inch};
use eframe::egui::*;
pub const WHITE: Color32 = Color32::WHITE;
pub const PURPLE: Color32 = Color32::from_rgb(93, 72, 225);
#[derive(Copy, Clone)]
pub struct Palette {
    pub surface: Color32,
    pub ink: Color32,
    pub muted: Color32,
    pub border: Color32,
    pub bg: Color32,
    pub light: Color32,
    pub accent: Color32,
    pub tint: Color32,
    pub ok: Color32,
    pub warn: Color32,
    pub bad: Color32,
    pub dot: Color32,
}
pub fn palette(dark: bool) -> Palette {
    let rgb = Color32::from_rgb;
    if dark {
        Palette {
            surface: rgb(31, 34, 46),
            ink: rgb(237, 239, 249),
            muted: rgb(173, 181, 204),
            border: rgb(61, 66, 86),
            bg: rgb(18, 20, 30),
            light: rgb(39, 43, 58),
            accent: rgb(180, 167, 255),
            tint: rgb(54, 50, 89),
            ok: rgb(102, 222, 182),
            warn: rgb(255, 188, 116),
            bad: rgb(255, 143, 153),
            dot: rgb(53, 58, 77),
        }
    } else {
        Palette {
            surface: WHITE,
            ink: rgb(29, 34, 56),
            muted: rgb(84, 96, 122),
            border: rgb(218, 223, 235),
            bg: rgb(237, 240, 247),
            light: rgb(246, 248, 252),
            accent: rgb(83, 62, 205),
            tint: rgb(239, 237, 255),
            ok: rgb(12, 119, 92),
            warn: rgb(173, 84, 16),
            bad: rgb(187, 53, 70),
            dot: rgb(207, 213, 225),
        }
    }
}
pub fn strong(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("Semibold".into()))
}
pub fn bold(txt: impl Into<String>, size: f32) -> RichText {
    RichText::new(txt).font(strong(size))
}
pub fn muted(txt: impl Into<String>) -> RichText {
    RichText::new(txt).size(12.5).weak()
}
pub fn setup(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    let mut bold = fonts.families[&FontFamily::Proportional].clone();
    let dir = std::path::PathBuf::from(std::env::var_os("WINDIR").unwrap_or("C:\\Windows".into()))
        .join("Fonts");
    for (name, filename) in [("Segoe", "segoeui.ttf"), ("Medium", "seguisb.ttf")] {
        if let Ok(bytes) = std::fs::read(dir.join(filename)) {
            fonts
                .font_data
                .insert(name.into(), FontData::from_owned(bytes).into());
            if name == "Segoe" {
                fonts
                    .families
                    .get_mut(&FontFamily::Proportional)
                    .unwrap()
                    .insert(0, name.into());
            } else {
                bold.insert(0, name.into());
            }
        }
    }
    fonts
        .families
        .insert(FontFamily::Name("Semibold".into()), bold);
    if let Ok(data) = std::fs::read(dir.join("segmdl2.ttf")) {
        fonts
            .font_data
            .insert("SystemIcons".into(), FontData::from_owned(data).into());
        fonts
            .families
            .insert(FontFamily::Name("Icons".into()), vec!["SystemIcons".into()]);
    }
    ctx.set_fonts(fonts);
}

pub fn apply_theme(ctx: &Context, dark: bool) {
    let c = palette(dark);
    ctx.set_theme(if dark { Theme::Dark } else { Theme::Light });
    let mut v = if dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };
    v.weak_text_color = Some(c.muted);
    v.hyperlink_color = c.accent;
    v.widgets.noninteractive.fg_stroke = Stroke::new(1_f32, c.ink);
    v.panel_fill = c.surface;
    v.window_fill = c.surface;
    v.override_text_color = Some(c.ink);
    v.extreme_bg_color = c.surface;
    v.faint_bg_color = c.light;
    v.window_stroke = Stroke::new(1_f32, c.border);
    v.window_corner_radius = 14.into();
    v.selection.bg_fill = if dark {
        Color32::from_rgb(83, 66, 155)
    } else {
        Color32::from_rgb(203, 198, 255)
    };
    v.selection.stroke = Stroke::new(1_f32, c.ink);
    v.widgets.noninteractive.bg_stroke = Stroke::new(1_f32, c.border);
    v.widgets.inactive.weak_bg_fill = c.surface;
    v.widgets.inactive.bg_fill = c.light;
    v.widgets.inactive.bg_stroke = Stroke::new(1_f32, c.border);
    v.widgets.hovered.weak_bg_fill = c.tint;
    v.widgets.hovered.bg_fill = c.tint;
    v.widgets.hovered.bg_stroke = Stroke::new(1_f32, c.accent);
    v.widgets.active.bg_fill = c.tint;
    v.widgets.active.weak_bg_fill = c.tint;
    v.widgets.active.bg_stroke = Stroke::new(1_f32, c.accent);
    for w in [
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        w.corner_radius = 7.into();
        w.expansion = 0.;
        w.fg_stroke = Stroke::new(1.5_f32, c.ink);
    }
    ctx.set_visuals(v);
    ctx.style_mut(|s| {
        s.spacing.item_spacing = vec2(7., 7.);
        s.spacing.scroll.floating = false;
        s.spacing.scroll.bar_width = 5.;
        s.spacing.scroll.bar_inner_margin = 5.;
        s.spacing.button_padding = vec2(9., 5.);
        s.spacing.interact_size = vec2(28., 29.);
        s.spacing.text_edit_width = 105.;
        s.spacing.combo_width = 84.;
        s.spacing.slider_width = 95.;
        s.spacing.window_margin = 18.into();
        s.text_styles
            .insert(TextStyle::Body, FontId::proportional(14.));
        s.text_styles
            .insert(TextStyle::Button, FontId::proportional(14.));
        s.text_styles.insert(TextStyle::Heading, strong(19.));
        s.animation_time = 0.1;
    });
}
pub fn logo(p: &Painter, r: Rect) {
    p.rect_filled(r, 9, PURPLE);
    for i in 0..3 {
        let c = r.center() + vec2(0., (1 - i) as f32 * 5.);
        p.add(Shape::convex_polygon(
            vec![
                c - vec2(11., 0.),
                c - vec2(0., 5.5),
                c + vec2(11., 0.),
                c + vec2(0., 5.5),
            ],
            [
                Color32::from_rgb(122, 221, 202),
                Color32::from_rgb(195, 192, 255),
                WHITE,
            ][i],
            Stroke::new(1_f32, PURPLE),
        ));
    }
}
pub fn caption(ui: &Ui, icon: char, label: &str, size: f32, color: Color32) -> text::LayoutJob {
    let mut job = text::LayoutJob::default();
    let family = FontFamily::Name("Icons".into());
    if icon != ' ' && ui.fonts(|f| f.families().contains(&family)) {
        job.append(
            &icon.to_string(),
            0.,
            TextFormat::simple(FontId::new(size, family), color),
        );
    }
    let offset = if job.text.is_empty() { 0. } else { 8. };
    job.append(label, offset, TextFormat::simple(strong(size), color));
    job
}
pub fn heading(ui: &mut Ui, icon: char, label: &str) {
    let c = palette(ui.visuals().dark_mode);
    ui.label(caption(ui, icon, label, 17., c.ink));
}
pub fn button(ui: &mut Ui, name: &str, width: f32, h: f32, primary: bool) -> Response {
    let c = palette(ui.visuals().dark_mode);
    let (bg, fg, edge) = if primary {
        (PURPLE, WHITE, PURPLE)
    } else {
        (c.surface, c.ink, c.border)
    };
    let id = ui.next_auto_id();
    let down = ui.ctx().read_response(id).is_some_and(|v| v.hovered());
    let fill = if !down {
        bg
    } else if primary {
        Color32::from_rgb(68, 49, 190)
    } else {
        c.tint
    };
    ui.add_sized(
        [width, h],
        Button::new(caption(
            ui,
            match name {
                "Export files" => '\u{e896}',
                "Auto-arrange" => '\u{e80a}',
                "New" => '\u{e710}',
                "Open" => '\u{e8b7}',
                "Save" => '\u{e74e}',
                "Dark" => '\u{e708}',
                "Light" => '\u{e706}',
                "Choose folder and export" => '\u{e896}',
                _ => ' ',
            },
            name,
            13.5,
            fg,
        ))
        .fill(fill)
        .stroke(Stroke::new(
            1_f32,
            if down && !primary { c.accent } else { edge },
        )),
    )
    .on_hover_cursor(CursorIcon::PointingHand)
}
pub fn dual(ui: &mut Ui, options: [&str; 2], b: &mut bool) -> bool {
    let c = palette(ui.visuals().dark_mode);
    let prev = *b;
    let w = (ui.available_width() - 10.) / 2.;
    Frame::NONE
        .inner_margin(3)
        .corner_radius(9)
        .fill(c.bg)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.;
                for (i, s) in options.iter().enumerate() {
                    let on = *b == (i == 1);
                    if ui
                        .add_sized(
                            [w, 29.],
                            Button::new(bold(*s, 13.).color(if on { c.accent } else { c.muted }))
                                .fill(if on {
                                    if ui.visuals().dark_mode {
                                        c.tint
                                    } else {
                                        c.surface
                                    }
                                } else {
                                    c.bg
                                })
                                .stroke(Stroke::NONE)
                                .corner_radius(7),
                        )
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .clicked()
                    {
                        *b = i == 1
                    }
                }
            });
        });
    prev != *b
}
pub fn panel(c: Palette, pad: i8) -> Frame {
    Frame::NONE
        .fill(c.surface)
        .corner_radius(11)
        .inner_margin(pad)
        .stroke(Stroke::new(1_f32, c.border))
}
impl Unit {
    pub fn field(self, ui: &mut Ui, n: &mut i64, width: f32, max: f64, min: f64) -> bool {
        // Work in integral micrometers. A view change must never rewrite dimensions.
        let mut val = *n as f64;
        let r = ui
            .scope(|ui| {
                ui.spacing_mut().button_padding.x = 3.;
                ui.style_mut()
                    .text_styles
                    .insert(TextStyle::Button, FontId::proportional(13.5));
                ui.add_sized(
                    [width, 30.],
                    DragValue::new(&mut val)
                        .range(inch(min) as f64..=inch(max) as f64)
                        .clamp_existing_to_range(false)
                        .speed(if self == Self::Inches { 254. } else { 100. })
                        .update_while_editing(false)
                        .custom_formatter(move |v, _| self.number(v.round() as i64))
                        .custom_parser(move |s| self.parse(s).map(|n| n as f64))
                        .suffix(format!(" {}", self.suffix())),
                )
            })
            .inner
            .on_hover_text(format!(
                "{}   ·   {}\nType either unit, for example 1 m or 39 in.",
                self.text(*n),
                self.other().text(*n)
            ));
        if r.changed() && val.round() as i64 != *n {
            *n = val.round() as i64;
            return true;
        }
        false
    }
}
pub fn thumb(p: &Painter, r: Rect, tex: TextureId, clip: [f32; 4], turn: u8) {
    let mut mesh = Mesh::with_texture(tex);
    add_copy(&mut mesh, r, clip, turn);
    p.add(Shape::mesh(mesh));
}
pub fn add_copy(mesh: &mut Mesh, r: Rect, clip: [f32; 4], turn: u8) {
    let [l, t, w, h] = clip;
    let uv = Rect::from_min_size(pos2(l, t), vec2(w, h));
    let start = mesh.vertices.len();
    mesh.add_rect_with_uv(r, uv, WHITE);
    let pts = [
        r.left_top(),
        r.right_top(),
        r.right_bottom(),
        r.left_bottom(),
    ];
    for (v, i) in mesh.vertices[start..].iter_mut().zip([0, 1, 3, 2]) {
        v.pos = pts[(i + turn as usize) % 4]
    }
}
pub fn chip(ui: &mut Ui, text: &str, fg: Color32, fill: Color32) {
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), strong(11.5), fg);
    let (rect, _) = ui.allocate_exact_size(vec2(galley.size().x + 16., 23.), Sense::hover());
    ui.painter().rect_filled(rect, 6, fill);
    ui.painter()
        .galley(rect.center() - galley.size() / 2., galley, fg);
}
