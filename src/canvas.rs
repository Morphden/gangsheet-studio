use crate::{app::Studio, model::*, style::*};
use eframe::egui::*;
impl Studio {
    fn step(&mut self, to: usize) {
        self.page = to;
        self.selected = None;
        self.zoom = 1.;
        self.pan = Vec2::ZERO;
    }
    fn page_cards(&mut self, ui: &mut Ui, heights: &[i64], c: Palette) {
        let n = heights.len();
        let locked = self.j.spots.iter().any(|s| s.locked);
        let slots = (((ui.available_width() - if locked { 100. } else { 0. }) / 119.).floor()
            as usize)
            .max(1)
            .min(n);
        let start = self.page.saturating_sub(slots / 2).min(n - slots);
        let mut pages = vec![Vec::new(); slots];
        for s in &self.j.spots {
            if (start..start + slots).contains(&s.page) {
                pages[s.page - start].push(s);
            }
        }
        let mut next = None;
        for (offset, spots) in pages.iter().enumerate() {
            let i = start + offset;
            let active = self.page == i;
            let (r, response) = ui.allocate_exact_size(vec2(112., 51.), Sense::click());
            let p = ui.painter();
            p.rect_filled(r, 8, if active { c.tint } else { c.surface });
            p.rect_stroke(
                r,
                8,
                Stroke::new(
                    if active { 1.5_f32 } else { 1_f32 },
                    if active || response.hovered() {
                        c.accent
                    } else {
                        c.border
                    },
                ),
                StrokeKind::Inside,
            );
            let physical = vec2(self.j.mat.width as f32, heights[i].max(1) as f32);
            let scale = (28. / physical.x).min(38. / physical.y);
            let paper = Rect::from_center_size(r.left_center() + vec2(22., 0.), physical * scale);
            p.rect_filled(
                paper,
                1,
                if self.dark_film {
                    Color32::from_rgb(34, 38, 50)
                } else {
                    WHITE
                },
            );
            p.rect_stroke(paper, 1, Stroke::new(1_f32, c.border), StrokeKind::Outside);
            let mut batches = std::collections::BTreeMap::new();
            for s in spots {
                let a = &self.j.arts[s.art];
                let (w, h) = a.size(s.turn);
                let rect = Rect::from_min_size(
                    paper.min + vec2(s.x as f32, s.y as f32) * scale,
                    vec2(w as f32, h as f32) * scale,
                );
                let mesh = batches
                    .entry(s.art)
                    .or_insert_with(|| Mesh::with_texture(self.texture(s.art)));
                add_copy(mesh, rect, a.src.clip(a.trim), s.turn);
            }
            for mesh in batches.into_values() {
                p.with_clip_rect(paper).add(Shape::mesh(mesh));
            }
            let label = if self.j.mat.roll { "Slice" } else { "Sheet" };
            let at = r.left_center() + vec2(43., -9.);
            p.text(
                at,
                Align2::LEFT_CENTER,
                format!("{label} {}", i + 1),
                strong(12.5),
                if active { c.accent } else { c.ink },
            );
            p.text(
                at + vec2(0., 18.),
                Align2::LEFT_CENTER,
                format!("{} pcs", spots.len()),
                FontId::proportional(12.),
                c.muted,
            );
            if response
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text(self.prefs.unit.dimensions(self.j.mat.width, heights[i]))
                .clicked()
            {
                next = Some(i);
            }
        }
        if let Some(i) = next {
            self.step(i);
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if locked {
                if ui.button("Unlock all").clicked() {
                    for p in &mut self.j.spots {
                        p.locked = false;
                    }
                    self.changed = true;
                    self.invalidate();
                }
            } else if ui.available_width() > 178. {
                ui.label(muted("Select a copy to edit it."));
            }
        });
    }
    pub fn workspace(&mut self, ctx: &Context) {
        let c = palette(self.prefs.dark);
        let unit = self.prefs.unit;
        CentralPanel::default()
            .frame(Frame::NONE.fill(c.bg))
            .show(ctx, |ui| self.render_sheet(ui, ctx, c, unit));
    }
    fn render_sheet(&mut self, ui: &mut Ui, ctx: &Context, c: Palette, unit: Unit) {
        let all = ui.max_rect();
        let header = Rect::from_min_size(all.min, vec2(all.width(), 53.));
        let footer_h = if self.j.spots.is_empty() { 54. } else { 71. };
        let footer = Rect::from_min_size(
            pos2(all.left(), all.bottom() - footer_h),
            vec2(all.width(), footer_h),
        );
        let nav = Rect::from_min_size(pos2(all.left(), all.top() + 53.), vec2(all.width(), 40.));
        let area = Rect::from_min_max(
            pos2(all.left(), nav.bottom()),
            pos2(all.right(), footer.top()),
        );
        let n = self.j.pages().max(1);
        self.page = self.page.min(n - 1);
        let m = &self.j.mat;
        let name = if m.roll { "Slice" } else { "Sheet" };
        let heights = self.j.heights();
        let height = heights
            .get(self.page)
            .copied()
            .filter(|v| *v > 0)
            .unwrap_or(m.cap().max(1));
        let w = m.width;
        let ratio = w as f32 / height as f32;
        let count = self.j.spots.iter().filter(|s| s.page == self.page).count();
        ui.painter().rect_filled(header, 0, c.light);
        ui.painter().hline(
            header.x_range(),
            header.bottom(),
            Stroke::new(1_f32, c.border),
        );
        ui.scope_builder(
            UiBuilder::new()
                .max_rect(header.shrink2(vec2(13., 0.)))
                .layout(Layout::left_to_right(Align::Center)),
            |ui| {
                if ui
                    .add_enabled(!self.history.is_empty(), Button::new("Undo"))
                    .on_hover_text("Ctrl+Z")
                    .clicked()
                {
                    self.undo(false);
                    self.textures(ctx);
                    return;
                }
                if ui
                    .add_enabled(!self.redo.is_empty(), Button::new("Redo"))
                    .on_hover_text("Ctrl+Y")
                    .clicked()
                {
                    self.undo(true);
                    self.textures(ctx);
                    return;
                }
                ui.add_space(2.);
                ui.separator();
                ui.checkbox(&mut self.dark_film, muted("Dark film"))
                    .on_hover_text(
                        "Preview white artwork against dark film. Export stays transparent.",
                    );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button("Fit").clicked() {
                        self.zoom = 1.;
                        self.pan = Vec2::ZERO;
                    }
                    if ui.button("+").clicked() {
                        self.zoom = (self.zoom * 1.25).min(15.)
                    }
                    ui.label(bold(format!("{:.0}%", 100. * self.zoom), 13.));
                    if ui.button("−").clicked() {
                        self.zoom = (self.zoom / 1.25).max(0.5);
                        self.pan *= 0.8
                    }
                });
            },
        );
        ui.scope_builder(
            UiBuilder::new()
                .max_rect(nav.shrink2(vec2(14., 0.)))
                .layout(Layout::left_to_right(Align::Center)),
            |ui| {
                if ui.add_enabled(self.page > 0, Button::new("‹")).clicked() {
                    self.step(self.page - 1)
                }
                ComboBox::from_id_salt("pages")
                    .selected_text(bold(format!("{} {} / {}", name, self.page + 1, n), 13.))
                    .width(117.)
                    .show_ui(ui, |ui| {
                        for i in 0..n {
                            if ui
                                .selectable_label(self.page == i, format!("{name} {}", i + 1))
                                .clicked()
                            {
                                self.step(i)
                            }
                        }
                    });
                if ui
                    .add_enabled(self.page + 1 < n, Button::new("›"))
                    .clicked()
                {
                    self.step(self.page + 1)
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(muted(format!(
                        "{}   ·   {count} pcs",
                        unit.dimensions(w, height)
                    )));
                });
            },
        );
        let resp = ui.interact(area, ui.id().with("paper"), Sense::click_and_drag());
        let painter = ui.painter_at(area);
        let mouse = ctx.input(|i| i.pointer.interact_pos());
        let inside = mouse.filter(|p| area.contains(*p));
        if resp.hovered() {
            let delta = ctx.input(|i| i.smooth_scroll_delta);
            if ctx.input(|i| i.modifiers.ctrl || i.modifiers.command) {
                self.zoom = (self.zoom * ctx.input(|i| i.zoom_delta())).clamp(0.5, 15.)
            } else {
                self.pan += delta;
            }
        }
        let fit = ((area.width() - 64.) / ratio)
            .min(area.height() - 39.)
            .max(10.);
        let size = vec2(fit * ratio, fit) * self.zoom;
        let lim = vec2(
            (size.x - area.width()).max(0.) / 2. + 30.,
            (size.y - area.height()).max(0.) / 2. + 30.,
        );
        self.pan = self.pan.clamp(-lim, lim);
        let sheet = Rect::from_center_size(area.center() + vec2(5., 4.) + self.pan, size);
        let k = sheet.width() / w.max(1) as f32;
        let m = &self.j.mat;
        let mut x = area.left() + 13.;
        while x < area.right() {
            let mut y = area.top() + 10.;
            while y < area.bottom() {
                painter.circle_filled(pos2(x, y), 0.8, c.dot);
                y += 18.;
            }
            x += 18.;
        }
        painter.rect_filled(
            sheet.translate(vec2(0., 3.)).expand(2.),
            3,
            Color32::from_black_alpha(13),
        );
        painter.rect_filled(
            sheet,
            0,
            if self.dark_film {
                Color32::from_rgb(34, 38, 50)
            } else {
                WHITE
            },
        );
        let line = Stroke::new(1_f32, Color32::from_rgb(176, 185, 205));
        painter.rect_stroke(sheet, 0, line, StrokeKind::Outside);
        let safe = Rect::from_min_max(
            sheet.min + vec2(m.left as f32, m.top as f32) * k,
            sheet.max - vec2(m.right as f32, m.bottom as f32) * k,
        );
        if safe.is_positive() {
            painter.rect_stroke(
                safe,
                0,
                Stroke::new(0.9_f32, Color32::from_rgb(143, 137, 224)),
                StrokeKind::Inside,
            );
        }
        // Adapt the ruler interval to the current zoom and display unit.
        let increment = [
            0.0001, 0.0002, 0.0005, 0.001, 0.002, 0.005, 0.01, 0.02, 0.05, 0.1, 0.2, 0.5, 1., 2.,
            5., 10., 20., 50., 100., 200., 500., 1000.,
        ]
        .into_iter()
        .map(|v| (v * unit.scale() as f64).round() as i64)
        .find(|&v| v as f32 * k >= 42.)
        .unwrap_or(100 * METER);
        for vertical in [false, true] {
            let length = if vertical { height } else { w };
            for i in 0..=(length * 5 / increment).min(1200) {
                let value = i * increment / 5;
                let at = value as f32 * k;
                let major = i % 5 == 0;
                let tick = if major { 5. } else { 2. };
                if vertical {
                    let (x, y) = (sheet.left() - 3., sheet.top() + at);
                    painter.hline(x - tick..=x, y, line);
                    if major {
                        painter.text(
                            pos2(x - 7., y),
                            Align2::RIGHT_CENTER,
                            unit.number(value),
                            FontId::proportional(10.5),
                            c.muted,
                        );
                    }
                } else {
                    let (x, y) = (sheet.left() + at, sheet.top() - 3.);
                    painter.vline(x, y - tick..=y, line);
                    if major {
                        painter.text(
                            pos2(x, y - 5.),
                            Align2::CENTER_BOTTOM,
                            unit.number(value),
                            FontId::proportional(10.5),
                            c.muted,
                        );
                    }
                }
            }
        }
        let mut hit = None;
        let mut selected_rect = None;
        let mut batches = std::collections::BTreeMap::new();
        let mut locks = Vec::new();
        let cp = painter.with_clip_rect(sheet.intersect(area));
        for (i, s) in self.j.spots.iter().enumerate() {
            if s.page != self.page {
                continue;
            }
            let a = &self.j.arts[s.art];
            let (aw, ah) = a.size(s.turn);
            let r = Rect::from_min_size(
                sheet.min + vec2(s.x as f32, s.y as f32) * k,
                vec2(aw as f32, ah as f32) * k,
            );
            if !r.intersects(area) {
                continue;
            }
            let clip = a.src.clip(a.trim);
            let mesh = batches
                .entry(s.art)
                .or_insert_with(|| Mesh::with_texture(self.texture(s.art)));
            add_copy(mesh, r, clip, s.turn);
            if s.locked {
                locks.push(r.right_top() + vec2(-6., 6.));
            }
            if let Some(pt) = inside.filter(|p| r.contains(*p)) {
                let uv = (pt - r.min) / r.size();
                let (u, v) = match s.turn {
                    1 => (uv.y, 1. - uv.x),
                    2 => (1. - uv.x, 1. - uv.y),
                    3 => (1. - uv.y, uv.x),
                    _ => (uv.x, uv.y),
                };
                let im = &a.src.preview;
                let xx = (((clip[0] + u * clip[2]) * im.width() as f32) as u32).min(im.width() - 1);
                let yy =
                    (((clip[1] + v * clip[3]) * im.height() as f32) as u32).min(im.height() - 1);
                if im.get_pixel(xx, yy)[3] > 0 || !a.trim {
                    hit = Some(i);
                }
            }
            if self.selected == Some(i) {
                selected_rect = Some(r)
            }
        }
        for mesh in batches.into_values() {
            cp.add(Shape::mesh(mesh));
        }
        for pos in locks {
            cp.rect_filled(Rect::from_center_size(pos, vec2(15., 15.)), 4, PURPLE);
            cp.rect_stroke(
                Rect::from_center_size(pos - vec2(0., 1.5), vec2(5., 6.)),
                2,
                Stroke::new(1.3_f32, WHITE),
                StrokeKind::Middle,
            );
            cp.rect_filled(
                Rect::from_center_size(pos + vec2(0., 1.8), vec2(8., 5.)),
                1,
                WHITE,
            );
        }
        if self.j.arts.is_empty() {
            painter.text(
                sheet.center() - vec2(0., 12.),
                Align2::CENTER_CENTER,
                "Drop artwork here",
                strong(17.),
                if self.dark_film { WHITE } else { PURPLE },
            );
            painter.text(
                sheet.center() + vec2(0., 14.),
                Align2::CENTER_CENTER,
                "or use Import artwork",
                FontId::proportional(13.),
                if self.dark_film {
                    WHITE
                } else {
                    Color32::from_gray(90)
                },
            );
        }
        if let Some(r) = selected_rect {
            let color = if self.error.is_empty() {
                c.accent
            } else {
                c.bad
            };
            let r = r.expand(m.border as f32 * k);
            painter.rect_stroke(r, 2, Stroke::new(2_f32, color), StrokeKind::Outside);
            for c in [r.min, r.max, r.left_bottom(), r.right_top()] {
                painter.circle_filled(c, 3.7, color);
                painter.circle_filled(c, 2.2, WHITE);
            }
        }
        if resp.hovered() && hit.is_some() {
            ctx.set_cursor_icon(CursorIcon::Grab)
        }
        if resp.clicked() || resp.drag_started() {
            self.selected = hit;
        }
        if resp.drag_started()
            && let Some(i) = hit
        {
            let s = &self.j.spots[i];
            if !s.locked {
                self.dragging = Some((i, s.x, s.y));
                self.remember(self.j.clone());
            }
        }
        if resp.dragged() {
            if let Some((i, x, y)) = self.dragging {
                ctx.set_cursor_icon(CursorIcon::Grabbing);
                let d = ctx.input(|i| {
                    i.pointer.interact_pos().unwrap_or_default()
                        - i.pointer.press_origin().unwrap_or_default()
                });
                if let Some(s) = self.j.spots.get_mut(i) {
                    s.x = x + (d.x / k).round() as i64;
                    s.y = y + (d.y / k).round() as i64;
                    self.message.clear();
                }
            } else if hit.is_none() && self.selected.is_none() {
                self.pan += resp.drag_delta();
            }
        }
        if resp.drag_stopped() && self.dragging.take().is_some() && !self.pending {
            self.check();
        }

        ui.painter().rect_filled(footer, 0, c.light);
        ui.painter()
            .hline(footer.x_range(), footer.top(), Stroke::new(1_f32, c.border));
        ui.scope_builder(
            UiBuilder::new()
                .max_rect(footer.shrink2(vec2(12., 0.)))
                .layout(Layout::left_to_right(Align::Center)),
            |ui| {
                let Some(idx) = self.selected.filter(|&i| i < self.j.spots.len()) else {
                    if heights.is_empty() {
                        ui.label(muted("Add your designs, then set sizes and quantities."));
                    } else {
                        self.page_cards(ui, &heights, c);
                    }
                    return;
                };
                let s = &mut self.j.spots[idx];
                let a = &self.j.arts[s.art];
                let coords = ui.available_width() >= 600.;
                ui.add_sized(
                    [
                        (ui.available_width() - if coords { 488. } else { 243. }).clamp(92., 280.),
                        30.,
                    ],
                    Label::new(bold(format!("{}  ·  #{}", a.name, s.copy + 1), 13.))
                        .halign(Align::Min)
                        .truncate(),
                )
                .on_hover_text(format!(
                    "X {}    Y {}    {}°",
                    unit.text(s.x),
                    unit.text(s.y),
                    s.turn as i32 * 90
                ));
                let mut update = false;
                if coords {
                    ui.add_enabled_ui(!s.locked, |ui| {
                        for (label, value) in [("X", &mut s.x), ("Y", &mut s.y)] {
                            ui.label(muted(label))
                                .on_hover_text("Position from the top left of the sheet");
                            update |= unit.field(ui, value, 96., inches(100 * METER), 0.);
                        }
                    });
                }
                if ui
                    .add_enabled(!s.locked, Button::new("Rotate 90°"))
                    .clicked()
                {
                    let (w, h) = a.size(s.turn);
                    s.turn = (s.turn + 1) % 4;
                    s.x += (w - h) / 2;
                    s.y += (h - w) / 2;
                    let m = &self.j.mat;
                    s.x =
                        s.x.min(m.width - m.right - m.border - h)
                            .max(m.left + m.border);
                    s.y =
                        s.y.min(m.cap() - m.bottom - m.border - w)
                            .max(m.top + m.border);
                    update = true;
                }
                if ui
                    .button(if s.locked { "Unlock" } else { "Lock" })
                    .clicked()
                {
                    s.locked = !s.locked;
                    update = true
                }
                if ui
                    .button("×")
                    .on_hover_text("Deselect and show all files")
                    .clicked()
                {
                    self.selected = None
                }
                if !s.locked
                    && !ctx.wants_keyboard_input()
                    && self.modal.is_none()
                    && self.work.is_none()
                {
                    let (dx, dy, step) = ctx.input(|i| {
                        (
                            i.key_pressed(Key::ArrowRight) as i64
                                - i.key_pressed(Key::ArrowLeft) as i64,
                            i.key_pressed(Key::ArrowDown) as i64
                                - i.key_pressed(Key::ArrowUp) as i64,
                            (if unit == Unit::Meters { 100 } else { 254 })
                                * if i.modifiers.shift { 10 } else { 1 },
                        )
                    });
                    if dx != 0 || dy != 0 {
                        s.x += dx * step;
                        s.y += dy * step;
                        update = true
                    }
                }
                if update {
                    self.changed = true;
                    if !self.pending {
                        self.check();
                    }
                }
            },
        );
    }
}
