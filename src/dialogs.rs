use crate::{
    app::{Dialog, Msg, Studio, files},
    art, export,
    model::*,
    style::*,
};
use eframe::egui::*;
fn money(ui: &mut Ui, label: &str, value: &mut f64) -> bool {
    ui.horizontal(|ui| {
        ui.add_sized([192., 27.], Label::new(label).halign(Align::Min));
        ui.add_sized(
            [167., 30.],
            DragValue::new(value)
                .range(0.0..=1e9)
                .speed(0.05)
                .max_decimals(6),
        )
        .changed()
    })
    .inner
}
impl Studio {
    pub fn dialogs(&mut self, ctx: &Context) {
        let c = palette(self.prefs.dark);
        if let Some(w) = &self.work {
            Modal::new("progress".into()).show(ctx, |ui| {
                ui.set_width(340.);
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(bold(&w.label, 16.));
                });
                if w.cancellable && ui.button("Cancel").clicked() {
                    w.cancel.store(true, std::sync::atomic::Ordering::Relaxed);
                }
            });
            return;
        }
        let Some(d) = self.modal else { return };
        let response = Modal::new("options".into())
            .frame(panel(c, 18))
            .show(ctx, |ui| self.dialog_body(ui, ctx, d));
        if response.should_close() {
            self.modal = None;
        }
    }
    fn dialog_body(&mut self, ui: &mut Ui, ctx: &Context, d: Dialog) {
        let c = palette(self.prefs.dark);
        ui.set_width(442.);
        ui.spacing_mut().item_spacing.y = if ctx.content_rect().height() < 700. {
            4.
        } else {
            8.
        };
        ui.horizontal(|ui| {
            ui.label(bold(
                match d {
                    Dialog::Export => "Export files",
                    Dialog::Done => "Export complete",
                    Dialog::Rates => "Pricing",
                    Dialog::Presets => "Save material preset",
                    _ => "Unsaved changes",
                },
                20.,
            ));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button("×").clicked() {
                    self.modal = None;
                }
            });
        });
        ui.separator();
        match d {
            Dialog::Rates => self.rates_dialog(ui, c),
            Dialog::Export => self.export_dialog(ui, ctx, c),
            Dialog::Presets => {
                ui.label("Material name");
                ui.add(
                    TextEdit::singleline(&mut self.new_name)
                        .desired_width(380.)
                        .char_limit(40),
                );
                ui.label(muted("Save dimensions, spacing, layout strategy, pricing, resolution, format and color settings beside the app."));
                let exists = self.presets.iter().any(|p| p.name == self.new_name.trim());
                if button(
                    ui,
                    if exists {
                        "Update existing preset"
                    } else {
                        "Save new preset"
                    },
                    ui.available_width(),
                    36.,
                    true,
                )
                .clicked()
                {
                    match self.write_presets() {
                        Ok(()) => {
                            self.modal = None;
                            self.changed = true
                        }
                        Err(e) => self.message = format!("Preset error: {e:#}"),
                    }
                }
                if self.message.starts_with("Preset error") {
                    ui.colored_label(c.bad, &self.message);
                }
            }
            Dialog::Done => {
                if let Some(out) = &self.out {
                    ui.label(bold(format!("{} files saved", self.j.pages()), 16.));
                    ui.label(out.display().to_string());
                    if button(ui, "Show export folder", ui.available_width(), 36., true).clicked() {
                        let _ = std::process::Command::new("explorer.exe").arg(out).spawn();
                        self.modal = None
                    }
                }
            }
            _ => {
                ui.label("This project has unsaved edits. Save a copy before continuing if you want to keep them.");
                ui.horizontal(|ui| {
                    if button(ui, "Keep editing", 144., 34., true).clicked() {
                        self.modal = None;
                    }
                    if button(ui, "Discard edits", 153., 34., false).clicked() {
                        self.dirty = false;
                        self.modal = None;
                        self.command(d, ctx);
                        if d == Dialog::Open {
                            self.dirty = true;
                        }
                    }
                });
            }
        }
    }

    fn rates_dialog(&mut self, ui: &mut Ui, c: Palette) {
        let p = &mut self.j.mat.pricing;
        ui.horizontal(|ui| {
            ui.label("Price by");
            ComboBox::from_id_salt("price")
                .selected_text(p.basis.label())
                .width(158.)
                .show_ui(ui, |ui| {
                    for item in [
                        Basis::Sheet,
                        Basis::Meter,
                        Basis::Inch,
                        Basis::Material,
                        Basis::Design,
                    ] {
                        self.changed |= ui
                            .selectable_value(&mut p.basis, item, item.label())
                            .changed()
                    }
                });
            if matches!(p.basis, Basis::Material | Basis::Design) {
                ComboBox::from_id_salt("unit")
                    .selected_text(p.unit())
                    .show_ui(ui, |ui| {
                        for (idx, s) in ["in²", "cm²", "m²", "ft²"].iter().enumerate() {
                            self.changed |= ui.selectable_value(&mut p.area, idx, *s).changed()
                        }
                    });
            }
        });
        ui.label(muted(match p.basis {
            Basis::Meter | Basis::Inch => {
                "Use the exported length, including margins and any blank film."
            }
            Basis::Sheet => "Charge for each fixed sheet or exported roll part.",
            Basis::Material => "Use the entire sheet or roll width × exported length.",
            Basis::Design => "Sum the width × height × quantity of each design.",
        }));
        ui.horizontal(|ui| {
            ui.add_sized([192., 27.], Label::new("Currency").halign(Align::Min));
            self.changed |= ui
                .add(
                    TextEdit::singleline(&mut p.currency)
                        .char_limit(8)
                        .desired_width(90.),
                )
                .changed();
        });
        let unit = p.unit();
        self.changed |= money(ui, &format!("Rate per {unit}"), &mut p.rate);
        self.changed |= money(ui, &format!("Round up by ({unit})"), &mut p.step);
        self.changed |= money(ui, "Minimum charge", &mut p.minimum);
        ui.label(muted(
            "Use 0 for no rounding or minimum. Rules apply once per order.",
        ));
        if self.ready() {
            let q = self.j.quote();
            ui.separator();
            ui.label(bold(
                format!(
                    "Measured   {} {}    /    Billed   {}",
                    fmt(q.raw),
                    unit,
                    fmt(q.billed)
                ),
                14.,
            ));
            ui.label(bold(self.j.price_text(), 22.).color(c.accent));
            if let Some(last) = &self.j.original_quote {
                ui.label(muted(format!("Last saved quote   {last}")));
            }
        }
        if button(ui, "Done", ui.available_width(), 35., true).clicked() {
            self.modal = None
        }
    }
    fn export_dialog(&mut self, ui: &mut Ui, ctx: &Context, c: Palette) {
        let unit = self.prefs.unit;
        let m = &mut self.j.mat;
        let mut edit = false;
        let initial = (m.roll, m.limit, m.slice);
        let mut reflow = false;
        ScrollArea::vertical()
            .id_salt("export_settings")
            .max_height(
                (ctx.content_rect().height()
                    - if ctx.content_rect().height() < 700. {
                        227.
                    } else {
                        253.
                    })
                .max(236.),
            )
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                reflow = crate::panels::slice_controls(ui, m, unit, true);
                ui.separator();
                ui.label(bold("File format", 14.));
                ui.horizontal(|ui| {
                    for f in [Format::Png, Format::Tiff, Format::Pdf] {
                        let selected = m.format == f;
                        if button(
                            ui,
                            match f {
                                Format::Png => "PNG",
                                Format::Tiff => "TIFF",
                                Format::Pdf => "PDF",
                            },
                            (ui.max_rect().width() - 14.) / 3.,
                            34.,
                            selected,
                        )
                        .clicked()
                            && !selected
                        {
                            m.format = f;
                            edit = true
                        }
                    }
                });
                ui.label(muted(match m.format {
                    Format::Png => {
                        "Transparent PNG. Check the imported size in your print software."
                    }
                    Format::Tiff => "Uncompressed TIFF with a separate transparency channel.",
                    Format::Pdf => {
                        "PDF keeps copies separate. Add cut lines in your shop software."
                    }
                }));
                ui.label(bold("Raster resolution", 14.));
                ui.horizontal(|ui| {
                    for p in [150, 300, 600] {
                        if ui
                            .selectable_label(m.ppi == p, format!("{p} PPI"))
                            .clicked()
                            && m.ppi != p
                        {
                            m.ppi = p;
                            edit = true
                        }
                    }
                    edit |= ui
                        .add_sized(
                            [126., 29.],
                            DragValue::new(&mut m.ppi).range(36..=2400).suffix(" PPI"),
                        )
                        .changed();
                });
                ui.label(bold("RGB color profile", 14.));
                ui.horizontal(|ui| {
                    if ui
                        .selectable_label(m.profile.is_empty(), "Automatic")
                        .clicked()
                    {
                        m.profile = Default::default();
                        m.profile_name.clear();
                        edit = true;
                        self.message.clear()
                    }
                    if ui.button("Select ICC…").clicked()
                        && let Some(path) = files()
                            .add_filter("RGB profile", &["icc", "icm"])
                            .pick_file()
                    {
                        match std::fs::read(&path)
                            .map_err(anyhow::Error::from)
                            .and_then(|v| {
                                anyhow::ensure!(
                                    !v.is_empty() && v.len() <= 16 * 1024 * 1024,
                                    "Invalid profile size"
                                );
                                art::profile(&v)?;
                                Ok(v)
                            }) {
                            Ok(bytes) => {
                                m.profile = bytes.into();
                                m.profile_name = path
                                    .file_name()
                                    .unwrap_or_default()
                                    .to_string_lossy()
                                    .to_string();
                                edit = true;
                                self.message.clear()
                            }
                            Err(e) => self.message = format!("ICC error: {e:#}"),
                        }
                    }
                });
                if self.message.starts_with("ICC error") {
                    ui.colored_label(c.bad, &self.message);
                }
                let mixed = self.j.arts.windows(2).any(|p| p[0].src.icc != p[1].src.icc);
                ui.label(muted(if m.profile.is_empty() {
                    if mixed {
                        "Mixed profiles will convert to sRGB. Some colors may shift.".into()
                    } else if self.j.arts.first().is_some_and(|a| !a.src.icc.is_empty()) {
                        "Keep the shared embedded RGB profile.".into()
                    } else {
                        "Use sRGB for untagged artwork.".into()
                    }
                } else {
                    format!(
                        "Convert to {}. PDF uses rasterized SVGs with custom color.",
                        m.profile_name
                    )
                }));
                let low = self
                    .j
                    .arts
                    .iter()
                    .filter(|a| a.ppi().is_some_and(|n| n < m.ppi))
                    .count();
                if low > 0 {
                    ui.colored_label(
                        c.warn,
                        format!(
                            "{low} design(s) below {} PPI. Check sharpness before production.",
                            m.ppi
                        ),
                    );
                }
            });
        // Padding changes can preserve every placement.
        if reflow && initial == (m.roll, m.limit, m.slice) {
            reflow = false;
        }
        if reflow && initial.0 == m.roll && initial.1 == m.limit {
            edit = true;
            reflow = false;
        }
        if reflow {
            self.invalidate()
        } else if edit {
            self.changed = true;
            if crate::layout::validate(&self.j).is_err() {
                self.invalidate()
            } else if !self.pending {
                self.check()
            }
        }
        ui.separator();
        if self.pending {
            if !self.error.is_empty() {
                ui.add(Label::new(muted(&self.error).color(c.bad)).truncate())
                    .on_hover_text(&self.error);
            } else {
                ui.label(muted(
                    "Updating the layout may move unlocked copies. Check the new price.",
                ));
            }
            if button(ui, "Update layout", ui.available_width(), 38., true).clicked() {
                self.arrange()
            }
        } else if self.ready() {
            let heights = self.j.heights();
            let m = &self.j.mat;
            ui.horizontal(|ui| {
                ui.label(bold(
                    format!(
                        "{} files   ·   {} pieces   ·   {}",
                        heights.len(),
                        self.j.qty(),
                        unit.text(self.j.length())
                    ),
                    15.,
                ));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(bold(self.j.price_text(), 16.).color(c.accent));
                });
            });
            let all_same = heights.iter().all(|&h| h == heights[0]);
            ui.label(muted(format!(
                "{}    {}    /    {} × {} px",
                if all_same { "Each file" } else { "First file" },
                unit.dimensions(m.width, heights[0]),
                px(m.width, m.ppi),
                px(heights[0], m.ppi)
            )));
            if !all_same {
                ui.label(muted(format!(
                    "Last file    {}",
                    unit.dimensions(m.width, *heights.last().unwrap())
                )));
            }
            if button(
                ui,
                "Choose folder and export",
                ui.available_width(),
                38.,
                true,
            )
            .clicked()
                && let Some(dir) = files()
                    .set_title("Choose parent folder for the numbered files")
                    .pick_folder()
            {
                let j = self.j.clone();
                self.modal = None;
                self.begin("Preparing export", true, move |tx, c| {
                    let out = export::run(&j, &dir, &c, |i, n| {
                        let _ = tx.send(Msg::Progress(format!("Exporting file {} of {n}", i + 1)));
                    })?;
                    Ok(Msg::Exported(out))
                })
            }
        } else {
            ui.colored_label(
                c.bad,
                if self.error.is_empty() {
                    "Add designs before exporting."
                } else {
                    &self.error
                },
            );
        }
    }
}
