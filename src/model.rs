//! Physical dimensions use integer micrometers. Only layout and rendering round to pixels.
//! Display units and the pricing basis are independent.
use crate::art::Source;
use anyhow::{Result, ensure};
use rust_decimal::{Decimal, prelude::ToPrimitive};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

pub const IN: i64 = 25400;
pub const METER: i64 = 1_000_000;

#[derive(Default, Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum Unit {
    #[default]
    Inches,
    Meters,
}
impl Unit {
    pub fn scale(self) -> i64 {
        match self {
            Self::Inches => IN,
            Self::Meters => METER,
        }
    }
    pub fn suffix(self) -> &'static str {
        match self {
            Self::Inches => "in",
            Self::Meters => "m",
        }
    }
    pub fn other(self) -> Self {
        match self {
            Self::Inches => Self::Meters,
            Self::Meters => Self::Inches,
        }
    }
    pub fn number(self, um: i64) -> String {
        let precision = if self == Self::Meters { 6 } else { 5 };
        format!("{:.*}", precision, um as f64 / self.scale() as f64)
            .trim_end_matches('0')
            .trim_end_matches('.')
            .to_owned()
    }
    pub fn text(self, um: i64) -> String {
        format!("{} {}", self.number(um), self.suffix())
    }
    pub fn dimensions(self, w: i64, h: i64) -> String {
        format!("{} × {}", self.number(w), self.text(h))
    }
    pub fn parse(self, input: &str) -> Option<i64> {
        let lower = input.trim().to_ascii_lowercase();
        let (number, unit) =
            if let Some(n) = lower.strip_suffix("in").or_else(|| lower.strip_suffix('"')) {
                (n, Self::Inches)
            } else if let Some(n) = lower.strip_suffix('m') {
                (n, Self::Meters)
            } else {
                (lower.as_str(), self)
            };
        let val = number.trim().replace(',', ".").parse::<f64>().ok()?;
        (val.is_finite() && val >= 0.).then(|| (val * unit.scale() as f64).round() as i64)
    }
}

#[derive(Default, Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum Slice {
    #[default]
    Fit,
    Full,
    TrimLast,
}
impl Slice {
    pub fn label(self) -> &'static str {
        match self {
            Self::Fit => "Trim each file",
            Self::Full => "Exact length",
            Self::TrimLast => "Trim last file",
        }
    }
    pub fn hint(self) -> &'static str {
        match self {
            Self::Fit => "Trim unused film at the end of every file.",
            Self::Full => "Keep every file at the slice length, including the last one.",
            Self::TrimLast => "Keep full slices and trim unused film from the last file only.",
        }
    }
}
pub fn inch(n: f64) -> i64 {
    (n * IN as f64).round() as i64
}
pub fn inches(n: i64) -> f64 {
    n as f64 / IN as f64
}
pub fn px(n: i64, ppi: u32) -> i64 {
    (inches(n) * ppi as f64).round() as i64
}
pub fn ceil_px(n: i64, ppi: u32) -> i64 {
    (n * ppi as i64 + IN - 1) / IN
}
pub fn um(n: i64, ppi: u32) -> i64 {
    inch(n as f64 / ppi as f64)
}
pub fn fmt(n: f64) -> String {
    format!("{n:.6}")
        .trim_end_matches('0')
        .trim_end_matches('.')
        .to_string()
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum Format {
    Png,
    Tiff,
    Pdf,
}
impl Format {
    pub fn ext(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Tiff => "tif",
            Self::Pdf => "pdf",
        }
    }
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum Basis {
    Sheet,
    Meter,
    Inch,
    Material,
    Design,
}
impl Basis {
    pub fn label(self) -> &'static str {
        match self {
            Self::Meter => "Per meter",
            Self::Inch => "Per inch",
            Self::Sheet => "Per sheet",
            Self::Material => "Material area",
            Self::Design => "Design area",
        }
    }
}
#[derive(Clone, Serialize, Deserialize, PartialEq)]
pub struct Pricing {
    pub basis: Basis,
    pub rate: f64,
    pub step: f64,
    pub minimum: f64,
    pub currency: String,
    pub area: usize,
}
impl Pricing {
    pub fn unit(&self) -> &'static str {
        match self.basis {
            Basis::Meter => "m",
            Basis::Inch => "in",
            Basis::Sheet => "sheet",
            _ => ["in²", "cm²", "m²", "ft²"][self.area.min(3)],
        }
    }
}
impl Default for Pricing {
    fn default() -> Self {
        Self {
            basis: Basis::Sheet,
            rate: 250.,
            minimum: 0.,
            step: 0.,
            currency: "₱".into(),
            area: 0,
        }
    }
}
#[derive(Clone, Serialize, Deserialize, PartialEq)]
pub struct Material {
    pub name: String,
    pub width: i64,
    pub height: i64,
    pub roll: bool,
    pub limit: i64,
    #[serde(default)]
    pub slice: Slice,
    pub left: i64,
    pub right: i64,
    pub top: i64,
    pub bottom: i64,
    pub gap: i64,
    pub border: i64,
    pub nest: bool,
    pub ppi: u32,
    pub format: Format,
    pub pricing: Pricing,
    pub profile: Arc<Vec<u8>>,
    pub profile_name: String,
}
impl Default for Material {
    fn default() -> Self {
        Self {
            name: "DTF Film".into(),
            width: 22 * IN,
            height: 39 * IN,
            roll: false,
            limit: 2_000_000,
            slice: Slice::Fit,
            left: 6350,
            right: 6350,
            top: 6350,
            bottom: 6350,
            gap: 2540,
            border: 0,
            nest: false,
            ppi: 300,
            format: Format::Png,
            pricing: Pricing::default(),
            profile: Default::default(),
            profile_name: String::new(),
        }
    }
}
impl Material {
    pub fn cap(&self) -> i64 {
        let w = px(self.width, self.ppi).max(1);
        let limit = match self.format {
            Format::Tiff => um(
                (4_260_000_000i64 - 2 * self.profile.len() as i64) / (4 * w + 32),
                self.ppi.max(1),
            ),
            Format::Pdf => 200 * IN,
            Format::Png => um(2_000_000, self.ppi.max(1)),
        };
        if self.roll {
            self.limit.min(limit)
        } else {
            self.height
        }
    }
    pub fn validate(&self) -> Result<()> {
        ensure!(
            (36..=2400).contains(&self.ppi),
            "Choose a resolution from 36 to 2400 PPI."
        );
        ensure!(
            [self.width, self.height, self.limit]
                .into_iter()
                .all(|a| (1000..=100_000_000).contains(&a)),
            "Invalid media dimensions."
        );
        ensure!(
            [
                self.left,
                self.right,
                self.top,
                self.bottom,
                self.gap,
                self.border
            ]
            .into_iter()
            .all(|a| (0..=10_000_000).contains(&a)),
            "Invalid clearance."
        );
        ensure!(
            self.width > self.left + self.right + self.border * 2
                && self.cap() > self.top + self.bottom + 2 * self.border,
            "The margins or borders leave no printable space."
        );
        ensure!(
            px(self.width, self.ppi) <= 200_000,
            "Sheet too wide at this PPI."
        );
        ensure!(
            self.profile.len() <= 16 * 1024 * 1024,
            "ICC file exceeds 16 MiB."
        );
        ensure!(
            self.format != Format::Pdf || self.width <= 200 * IN && self.cap() <= 200 * IN,
            "PDF exceeds 200 inches. Shorten the sheet or switch to roll mode."
        );
        ensure!(
            !self.roll || self.slice == Slice::Fit || self.limit <= self.cap(),
            "Slice length exceeds this format’s limit. Use shorter slices, lower the PPI or change format."
        );
        if !self.roll && self.format == Format::Tiff {
            let mut m = self.clone();
            m.roll = true;
            m.limit = self.height;
            ensure!(
                self.height <= m.cap(),
                "Sheet exceeds classic TIFF capacity. Choose shorter sheets, roll mode or another format."
            );
        }
        let p = &self.pricing;
        ensure!(
            p.area <= 3
                && [p.rate, p.minimum, p.step]
                    .iter()
                    .all(|n| n.is_finite() && (0.0..=1e9).contains(n)),
            "Check rates, rounding and minimum charge."
        );
        Ok(())
    }
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Art {
    pub name: String,
    pub w: i64,
    pub h: i64,
    pub qty: usize,
    pub trim: bool,
    pub ratio: bool,
    #[serde(skip)]
    pub src: Arc<Source>,
}
impl Art {
    pub fn apply_aspect_ratio(&mut self, keep_height: bool) {
        if !self.ratio {
            return;
        }
        let (_, _, w, h) = self.src.bounds(self.trim);
        if keep_height {
            self.w = (self.h * w as i64 / h as i64).max(1);
        } else {
            self.h = (self.w * h as i64 / w as i64).max(1);
        }
    }

    pub fn size(&self, turn: u8) -> (i64, i64) {
        if turn % 2 == 1 {
            (self.h, self.w)
        } else {
            (self.w, self.h)
        }
    }
    pub fn ppi(&self) -> Option<u32> {
        if self.src.svg {
            return None;
        }
        let (_, _, w, h) = self.src.bounds(self.trim);
        Some(
            (w as f64 / inches(self.w))
                .min(h as f64 / inches(self.h))
                .floor() as u32,
        )
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Spot {
    pub art: usize,
    pub copy: usize,
    pub page: usize,
    pub x: i64,
    pub y: i64,
    pub turn: u8,
    pub locked: bool,
}
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Job {
    pub title: String,
    pub arts: Vec<Art>,
    pub mat: Material,
    pub spots: Vec<Spot>,
    pub original_quote: Option<String>,
}
#[derive(Default, Debug)]
pub struct Quote {
    pub raw: f64,
    pub billed: f64,
    pub price: f64,
    pub min_used: bool,
}
impl Job {
    pub fn blank() -> Self {
        Self {
            title: "Untitled order".into(),
            ..Self::default()
        }
    }
    pub fn qty(&self) -> usize {
        self.arts.iter().map(|a| a.qty).sum()
    }
    pub fn pages(&self) -> usize {
        self.spots.iter().map(|p| p.page + 1).max().unwrap_or(0)
    }
    pub fn heights(&self) -> Vec<i64> {
        let m = &self.mat;
        let pages = self.pages();
        if !m.roll {
            return vec![m.height; pages];
        }
        if m.slice == Slice::Full {
            return vec![m.limit; pages];
        }
        let mut heights = vec![0; pages];
        let mut start = 0;
        if m.slice == Slice::TrimLast {
            start = pages.saturating_sub(1);
            heights[..start].fill(m.limit);
        }
        let cap = m.cap();
        let reserved = ceil_px(m.border, m.ppi) + ceil_px(m.bottom, m.ppi);
        for p in self.spots.iter().filter(|p| p.page >= start) {
            let design_height = self.arts[p.art].size(p.turn).1;
            let y = p.y + design_height + m.bottom + m.border;
            let grid = um(px(p.y, m.ppi) + px(design_height, m.ppi) + reserved, m.ppi);
            heights[p.page] = heights[p.page].max(grid.max(y).min(cap));
        }
        heights
    }
    pub fn length(&self) -> i64 {
        self.heights().into_iter().sum()
    }
    pub fn quote(&self) -> Quote {
        let m = &self.mat;
        let p = &m.pricing;
        let d = |n: f64| Decimal::from_str_exact(&format!("{n:.8}")).unwrap_or_default();
        let length = Decimal::from(self.length());
        let raw = match p.basis {
            Basis::Sheet => Decimal::from(self.pages()),
            Basis::Meter => length / Decimal::from(METER),
            Basis::Inch => length / Decimal::from(IN),
            Basis::Material | Basis::Design => {
                let a = if p.basis == Basis::Design {
                    self.arts
                        .iter()
                        .map(|a| Decimal::from(a.w) * Decimal::from(a.h) * Decimal::from(a.qty))
                        .sum()
                } else {
                    Decimal::from(m.width) * length
                };
                let unit = Decimal::from([IN, 10000, 1000000, IN * 12][p.area.min(3)]);
                a / (unit * unit)
            }
        };
        let step = d(p.step);
        let billed = if step > Decimal::ZERO {
            (raw / step).ceil() * step
        } else {
            raw
        };
        let price = (billed * d(p.rate)).round_dp(2);
        let minimum = if self.spots.is_empty() {
            Decimal::ZERO
        } else {
            d(p.minimum)
        };
        Quote {
            raw: raw.to_f64().unwrap_or(0.),
            billed: billed.to_f64().unwrap_or(0.),
            price: price.max(minimum).to_f64().unwrap_or(0.),
            min_used: price < minimum,
        }
    }
    pub fn price_text(&self) -> String {
        format!("{} {:.2}", self.mat.pricing.currency, self.quote().price)
    }
    pub fn validate_order(&self) -> Result<()> {
        self.mat.validate()?;
        ensure!(self.arts.len() <= 2000, "Too many distinct designs.");
        for a in &self.arts {
            ensure!(
                (1..=50000).contains(&a.qty)
                    && (1..=100_000_000).contains(&a.w)
                    && (1..=100_000_000).contains(&a.h),
                "Check the quantity and print size of {}.",
                a.name
            );
            ensure!(
                px(a.w, self.mat.ppi) > 0 && px(a.h, self.mat.ppi) > 0,
                "{} is smaller than one pixel.",
                a.name
            );
        }
        ensure!(
            self.qty() <= 50000,
            "Split this order into jobs of 50,000 copies or fewer."
        );
        Ok(())
    }
}
