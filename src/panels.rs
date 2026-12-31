use crate::{
    app::{Dialog, Studio, files},
    model::*,
    style::*,
};
use eframe::egui::*;

fn side(c: Palette, compact: bool) -> Frame {
    Frame::NONE
        .fill(c.surface)
        .stroke(Stroke::new(1_f32, c.border))
        .inner_margin(Margin::symmetric(16, if compact { 9 } else { 14 }))
}
fn split(
    unit: Unit,
    ui: &mut Ui,
    a: &mut i64,
    b: &mut i64,
    names: [&str; 2],
    max: f64,
    min: f64,
) -> bool {
    let mut edit = false;
    ui.columns(2, |cols| {
        for (i, v) in [a, b].into_iter().enumerate() {
            let c = &mut cols[i];
            c.label(muted(names[i]));
            edit |= unit.field(c, v, c.available_width(), max, min);
        }
    });
    edit
}
fn artwork_dimensions(ui: &mut Ui, unit: Unit, art: &mut Art) -> bool {
    let mut edited = false;
    ui.horizontal(|ui| {
        let width = (ui.available_width() - 14. - 55.) / 2.;
        for height in [false, true] {
            ui.vertical(|ui| {
                ui.set_width(width);
                let (label, dimension, max) = if height {
                    ("Height", &mut art.h, 2000.)
                } else {
                    ("Width", &mut art.w, 1000.)
                };
                ui.label(muted(label));
                if unit.field(ui, dimension, width, max, 0.01) {
                    art.apply_aspect_ratio(height);
                    edited = true;
                }
            });
        }
        ui.vertical(|ui| {
            ui.set_width(55.);
            ui.label(muted("Qty"));
            edited |= ui
                .add_sized(
                    [55., 29.],
                    DragValue::new(&mut art.qty).range(1..=50000).speed(0.3),
                )
                .changed();
        });
    });
    edited
}

/// All slicing controls share the same material settings in the sidebar and export dialog.
pub fn slice_controls(ui: &mut Ui, m: &mut Material, unit: Unit, show_length: bool) -> bool {
    let c = palette(ui.visuals().dark_mode);
    let mut edit = false;
    if show_length {
        edit |= dual(ui, ["Fixed sheets", "Slice roll"], &mut m.roll);
        if !m.roll {
            ui.label(muted(format!(
                "One file per {} sheet.",
                unit.dimensions(m.width, m.height)
            )));
            return edit;
        }
    }
    ui.horizontal(|ui| {
        ui.label(bold(if m.roll { "Slice at" } else { "Slice roll at" }, 13.));
        if show_length {
            edit |= unit.field(ui, &mut m.limit, 118., inches(100 * METER), inches(1000));
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            for (size, label) in [(39 * IN, "39 in"), (METER, "1 m")] {
                let on = m.roll && m.limit == size;
                let active = if on { c.accent } else { c.ink };
                if ui
                    .add_sized(
                        [64., 28.],
                        Button::new(bold(label, 13.).color(active))
                            .stroke(Stroke::new(1_f32, if on { c.accent } else { c.border }))
                            .fill(if on { c.tint } else { c.surface }),
                    )
                    .on_hover_text(format!(
                        "{} = {}\nArrange whole copies into numbered roll files.",
                        Unit::Inches.text(size),
                        Unit::Meters.text(size)
                    ))
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .clicked()
                {
                    if !m.roll || m.slice == Slice::Fit {
                        m.slice = Slice::Full;
                    }
                    m.roll = true;
                    m.limit = size;
                    edit = true;
                }
            }
        });
    });
    if m.roll {
        ui.horizontal(|ui| {
            ui.label(muted("File length"));
            ComboBox::from_id_salt("trim")
                .width(ui.available_width())
                .selected_text(bold(m.slice.label(), 13.))
                .show_ui(ui, |ui| {
                    for s in [Slice::Full, Slice::TrimLast, Slice::Fit] {
                        edit |= ui
                            .selectable_value(&mut m.slice, s, s.label())
                            .on_hover_text(s.hint())
                            .changed();
                    }
                })
                .response
                .on_hover_text(m.slice.hint());
        });
        if m.cap() < m.limit {
            ui.label(muted(format!("Format limit   {}", unit.text(m.cap()))).color(c.warn));
        } else if show_length {
            ui.label(muted(format!(
                "{}   ·   {}\nWhole designs only. {}",
                unit.text(m.limit),
                unit.other().text(m.limit),
                m.slice.hint()
            )));
        }
    }
    edit
}
impl Studio {
    pub fn left(&mut self, ctx: &Context) {
        let c = palette(self.prefs.dark);
        let unit = self.prefs.unit;
        let compact = ctx.content_rect().height() < 785.;
        SidePanel::left("art")
            .show_separator_line(false)
            .exact_width(308.)
            .resizable(false)
            .frame(side(c, compact))
            .show(ctx, |ui| {
                if compact {
                    ui.spacing_mut().item_spacing.y = 3.5;
                }
                ui.horizontal(|ui| {
                    heading(ui, '\u{e91b}', "Artwork");
                    chip(ui, &self.j.arts.len().to_string(), c.accent, c.tint);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(muted(format!("{} pieces", self.j.qty())));
                    });
                });
                ui.add_space(5.);
                let r = ui.add_sized(
                    [ui.available_width(), 40.],
                    Button::new(caption(ui, '\u{e898}', "Import artwork", 14., c.accent))
                        .fill(c.tint)
                        .stroke(Stroke::new(1_f32, c.accent.gamma_multiply(0.35)))
                        .corner_radius(9),
                );
                if r.on_hover_text(if self.sample {
                    "Import replaces the sample order"
                } else {
                    "PNG, JPG, TIFF, WebP and SVG"
                })
                .clicked()
                    && let Some(paths) = files()
                        .add_filter(
                            "Artwork",
                            &["png", "jpg", "jpeg", "webp", "tif", "tiff", "svg"],
                        )
                        .pick_files()
                {
                    self.import(paths)
                }
                ui.vertical_centered(|ui| {
                    ui.label(muted(if self.sample {
                        "Drop files to replace this sample"
                    } else {
                        "PNG   JPG   WebP   TIFF   SVG"
                    }));
                });
                ui.add_space(3.);
                let mut remove = None;
                let height = (ui.available_height() - if compact { 131. } else { 156. }).max(140.);
                ui.allocate_ui(vec2(ui.available_width(), height), |ui| {
                    ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .id_salt("artscroll")
                        .show(ui, |ui| {
                            if self.j.arts.is_empty() {
                                ui.add_space(40.);
                                ui.vertical_centered(|ui| {
                                    ui.label(bold("Drop artwork here", 16.));
                                    ui.label(muted(
                                        "Set the print size and quantity for each design.",
                                    ));
                                });
                            }
                            let mut counts = vec![0; self.j.arts.len()];
                            for s in &self.j.spots {
                                counts[s.art] += 1;
                            }
                            for (i, &placed) in counts.iter().enumerate() {
                                let texture = self.texture(i);
                                let selected = self
                                    .selected
                                    .and_then(|id| self.j.spots.get(id))
                                    .is_some_and(|p| p.art == i);

                                let a = &mut self.j.arts[i];
                                let mut edited = false;
                                let mut locate = false;
                                ui.push_id(i, |ui| {
                                    panel(c, if compact { 8 } else { 10 })
                                        .fill(if selected { c.tint } else { c.light })
                                        .stroke(Stroke::new(
                                            if selected { 1.5 } else { 1_f32 },
                                            if selected { c.accent } else { c.border },
                                        ))
                                        .show(ui, |ui| {
                                            ui.set_width(ui.available_width());
                                            ui.horizontal(|ui| {
                                                let (r, resp) = ui.allocate_exact_size(
                                                    vec2(45., 48.),
                                                    Sense::click(),
                                                );
                                                ui.painter().rect_filled(r, 6, c.surface);
                                                let ratio = a.w as f32 / a.h as f32;
                                                let size = vec2(
                                                    (42. * ratio).min(39.),
                                                    (39. / ratio).min(42.),
                                                );
                                                thumb(
                                                    ui.painter(),
                                                    Rect::from_center_size(r.center(), size),
                                                    texture,
                                                    a.src.clip(a.trim),
                                                    0,
                                                );
                                                locate = resp
                                                    .on_hover_text("Find on sheet")
                                                    .on_hover_cursor(CursorIcon::PointingHand)
                                                    .clicked();
                                                ui.vertical(|ui| {
                                                    ui.set_width(
                                                        (ui.available_width() - 34.).max(70.),
                                                    );
                                                    if ui
                                                        .add(
                                                            Label::new(bold(&a.name, 14.))
                                                                .truncate()
                                                                .sense(Sense::click()),
                                                        )
                                                        .on_hover_text("Find on sheet")
                                                        .clicked()
                                                    {
                                                        locate = true
                                                    }
                                                    let ppi = a.ppi();
                                                    let info = match ppi {
                                                        None => "Vector".into(),
                                                        Some(n) => format!("{n} PPI"),
                                                    };
                                                    let color = if ppi
                                                        .is_some_and(|n| n < self.j.mat.ppi)
                                                    {
                                                        c.warn
                                                    } else {
                                                        c.ok
                                                    };
                                                    ui.label(
                                                        muted(format!(
                                                            "{info}    ·    {placed} placed"
                                                        ))
                                                        .color(color),
                                                    )
                                                    .on_hover_text(
                                                        "Effective resolution at this print size",
                                                    );
                                                });
                                                if ui
                                                    .small_button("×")
                                                    .on_hover_text("Remove design")
                                                    .clicked()
                                                {
                                                    remove = Some(i);
                                                }
                                            });
                                            ui.add_space(1.);
                                            edited |= artwork_dimensions(ui, unit, a);
                                            ui.horizontal(|ui| {
                                                if ui
                                                    .checkbox(&mut a.ratio, muted("Link size"))
                                                    .on_hover_text("Keep original proportions")
                                                    .changed()
                                                {
                                                    self.changed = true;
                                                }
                                                if ui
                                                    .checkbox(&mut a.trim, muted("Trim edges"))
                                                    .on_hover_text(
                                                        "Uncheck to restore transparent padding",
                                                    )
                                                    .changed()
                                                {
                                                    a.apply_aspect_ratio(false);
                                                    edited = true;
                                                }
                                            });
                                            if !a.src.warning.is_empty() {
                                                ui.add(
                                                    Label::new(muted(&a.src.warning).color(c.warn))
                                                        .truncate(),
                                                )
                                                .on_hover_text(&a.src.warning);
                                            }
                                        });
                                });
                                if locate
                                    && let Some((idx, p)) =
                                        self.j.spots.iter().enumerate().find(|(_, p)| p.art == i)
                                {
                                    self.selected = Some(idx);
                                    self.page = p.page;
                                    self.pan = Vec2::ZERO;
                                    self.zoom = 1.;
                                }
                                if edited {
                                    self.invalidate()
                                }
                                ui.add_space(3.);
                            }
                        });
                });
                if let Some(i) = remove {
                    self.j.arts.remove(i);
                    self.j.spots.retain(|s| s.art != i);
                    for p in &mut self.j.spots {
                        if p.art > i {
                            p.art -= 1
                        }
                    }
                    self.selected = None;
                    self.invalidate();
                }
                ui.separator();
                ui.horizontal(|ui| {
                    heading(ui, '\u{e8ec}', "Order quote");
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.link("Edit rates").clicked() {
                            self.modal = Some(Dialog::Rates)
                        }
                    });
                });
                if self.ready() || self.work.is_some() && !self.pending && !self.j.spots.is_empty()
                {
                    let p = &self.j.mat.pricing;
                    let q = self.j.quote();
                    ui.horizontal(|ui| {
                        ui.label(bold(self.j.price_text(), 26.).color(c.accent));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            chip(
                                ui,
                                if p.basis == Basis::Sheet && self.j.mat.roll {
                                    "Per file"
                                } else {
                                    p.basis.label()
                                },
                                c.accent,
                                c.tint,
                            );
                        });
                    });
                    let unit = if p.basis == Basis::Sheet && self.j.mat.roll {
                        "file"
                    } else {
                        p.unit()
                    };
                    let plural = if p.basis == Basis::Sheet && q.billed != 1. {
                        "s"
                    } else {
                        ""
                    };
                    ui.label(muted(format!(
                        "{} {}{}  ×  {} {}",
                        fmt(q.billed),
                        unit,
                        plural,
                        p.currency,
                        fmt(p.rate)
                    )));
                    ui.label(muted(if q.min_used {
                        "Minimum charge applied".into()
                    } else if q.raw != q.billed {
                        format!("Rounded from {} {}", fmt(q.raw), unit)
                    } else {
                        format!(
                            "Material used   {}   /   {}",
                            self.prefs.unit.text(self.j.length()),
                            self.prefs.unit.other().text(self.j.length())
                        )
                    }));
                } else {
                    ui.label(muted("The price updates after layout checks."));
                }
            });
    }
    pub fn right(&mut self, ctx: &Context) {
        let c = palette(self.prefs.dark);
        let unit = self.prefs.unit;
        let compact = ctx.content_rect().height() < 785.;
        SidePanel::right("setup")
            .show_separator_line(false)
            .resizable(false)
            .exact_width(298.)
            .frame(side(c, compact))
            .show(ctx, |ui| {
                if compact {
                    ui.spacing_mut().item_spacing.y = 3.5;
                }
                let height = (ui.available_height() - if compact { 49. } else { 58. }).max(100.);
                ui.allocate_ui(vec2(ui.available_width(), height), |ui| {
                    ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .id_salt("settings")
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                heading(ui, '\u{e9e9}', "Sheet setup");
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if ui.link("Save preset").clicked() {
                                        self.new_name = self.j.mat.name.clone();
                                        self.modal = Some(Dialog::Presets)
                                    }
                                });
                            });
                            if !compact {
                                ui.add_space(4.);
                            }
                            let m = &mut self.j.mat;
                            let mut edit = false;
                            ComboBox::from_id_salt("media")
                                .width(ui.available_width())
                                .height(180.)
                                .selected_text(bold(&m.name, 14.))
                                .show_ui(ui, |ui| {
                                    for p in &self.presets {
                                        if ui.selectable_label(*p == *m, &p.name).clicked() {
                                            *m = p.clone();
                                            edit = true
                                        }
                                    }
                                });
                            edit |= dual(ui, ["Fixed sheets", "Slice roll"], &mut m.roll);
                            if m.roll {
                                edit |= split(
                                    unit,
                                    ui,
                                    &mut m.width,
                                    &mut m.limit,
                                    ["Roll width", "Slice length"],
                                    inches(100 * METER),
                                    inches(1000),
                                );
                            } else {
                                edit |= split(
                                    unit,
                                    ui,
                                    &mut m.width,
                                    &mut m.height,
                                    ["Width", "Height"],
                                    inches(100 * METER),
                                    inches(1000),
                                );
                            }
                            edit |= slice_controls(ui, m, unit, false);
                            if !compact {
                                ui.add_space(4.);
                            }
                            ui.separator();
                            ui.label(bold("Arrangement", 15.));
                            edit |= dual(ui, ["Straight rows", "Shape-aware"], &mut m.nest);
                            edit |= split(
                                unit,
                                ui,
                                &mut m.gap,
                                &mut m.border,
                                ["Design gap", "Sticker border"],
                                25.,
                                0.,
                            );
                            if !compact {
                                ui.add_space(4.);
                            }
                            ui.separator();
                            ui.horizontal(|ui| {
                                ui.label(bold("Reserved margins", 15.)).on_hover_text(
                                    "Keep these edges clear for color bars and guides.",
                                );
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if ui
                                        .link("Match left")
                                        .on_hover_text("Copy the left margin to all four edges")
                                        .clicked()
                                    {
                                        m.right = m.left;
                                        m.top = m.left;
                                        m.bottom = m.left;
                                        edit = true;
                                    }
                                });
                            });
                            edit |= split(
                                unit,
                                ui,
                                &mut m.left,
                                &mut m.right,
                                ["Left", "Right"],
                                100.,
                                0.,
                            );
                            edit |= split(
                                unit,
                                ui,
                                &mut m.top,
                                &mut m.bottom,
                                ["Top", "Bottom"],
                                100.,
                                0.,
                            );
                            if !compact {
                                ui.add_space(4.);
                            }
                            if !compact || ui.available_height() > 76. {
                                ui.separator();
                                ui.horizontal(|ui| {
                                    ui.label(bold("Output", 15.));
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if ui.link("Edit output").clicked() {
                                            self.modal = Some(Dialog::Export);
                                        }
                                    });
                                });
                                ui.label(muted(format!(
                                    "{}    ·    {} PPI    ·    {}",
                                    m.format.ext().to_uppercase(),
                                    m.ppi,
                                    if m.profile.is_empty() {
                                        "Auto RGB"
                                    } else {
                                        "Custom ICC"
                                    }
                                )));
                            }
                            if edit {
                                self.invalidate()
                            }
                            if !self.error.is_empty() {
                                ui.colored_label(c.bad, &self.error);
                            }
                        });
                });
                if button(ui, "Auto-arrange", ui.available_width(), 42., true)
                    .on_hover_text("Rebuild around locked copies")
                    .clicked()
                {
                    self.arrange()
                }
            });
    }
}
