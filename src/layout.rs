//! Search for printable placements, then check the result against the output grid.
//! The same checks run on manual edits, project loads and exports.
use crate::{
    art::{Columns, GRID},
    model::*,
};
use anyhow::{Result, bail, ensure};
use std::{
    collections::HashSet,
    sync::atomic::{AtomicBool, Ordering},
};

#[derive(Copy, Clone)]
struct BoxPx {
    x: i64,
    y: i64,
    w: i64,
    h: i64,
    idx: usize,
    r: u8,
}
struct Bed<'a> {
    j: &'a Job,
    left: i64,
    right: i64,
    top: i64,
    bottom: i64,
    pad: i64,
    ppi: u32,
    nest: bool,
}
impl<'a> Bed<'a> {
    fn new(j: &'a Job, nest: bool) -> Self {
        let m = &j.mat;
        let ppi = m.ppi;
        let c = |v| ceil_px(v, ppi);
        let b = c(m.border);
        Self {
            j,
            left: c(m.left) + b,
            top: c(m.top) + b,
            right: px(m.width, ppi) - c(m.right) - b,
            bottom: px(m.cap(), ppi) - c(m.bottom) - b,
            pad: c(m.gap) + 2 * b,
            ppi,
            nest,
        }
    }
    fn rect(&self, p: &Spot) -> BoxPx {
        let (w, h) = self.j.arts[p.art].size(p.turn);
        BoxPx {
            x: px(p.x, self.ppi),
            y: px(p.y, self.ppi),
            w: px(w, self.ppi),
            h: px(h, self.ppi),
            idx: p.art,
            r: p.turn,
        }
    }
    fn in_bounds(&self, r: BoxPx) -> bool {
        r.x >= self.left && r.y >= self.top && r.x + r.w <= self.right && r.y + r.h <= self.bottom
    }
    fn shape(&self, r: BoxPx) -> Option<&Columns> {
        let a = &self.j.arts[r.idx];
        let mask = &a.src.columns[r.r as usize];
        (self.nest && a.trim && !mask.is_empty()).then_some(mask)
    }
    // At a given horizontal offset, find a conservative clear vertical distance.
    // Only compare columns within the required clearance. Untrimmed canvases stay solid.
    fn below(&self, a: BoxPx, b: BoxPx) -> i64 {
        let (ca, cb) = (self.shape(a), self.shape(b));
        if ca.is_none() && cb.is_none() {
            return a.y + a.h + self.pad;
        }
        let n = GRID as i64;
        let mut low = i64::MIN;
        let mut k = 0;
        for i in 0..n {
            let ax = a.x + i * a.w / n;
            let ar = a.x + ((i + 1) * a.w + n - 1) / n;
            if ar + self.pad <= b.x {
                continue;
            }
            if b.x + b.w + self.pad <= ax {
                break;
            }
            while k < n && b.x + ((k + 1) * b.w + n - 1) / n + self.pad <= ax {
                k += 1
            }
            let bottom = ca.map_or(a.h, |c| (c[i as usize].1 as i64 * a.h + n - 1) / n);
            let mut t = k;
            while t < n && b.x + t * b.w / n < ar + self.pad {
                let top = cb.map_or(0, |c| c[t as usize].0 as i64 * b.h / n);
                low = low.max(a.y + bottom + self.pad - top);
                t += 1;
            }
        }
        low
    }
    fn conflict(&self, a: BoxPx, b: BoxPx) -> Option<i64> {
        if a.x + a.w + self.pad <= b.x
            || b.x + b.w + self.pad <= a.x
            || a.y + a.h + self.pad <= b.y
            || b.y + b.h + self.pad <= a.y
        {
            return None;
        }
        let y = self.below(a, b);
        if b.y >= y || a.y >= self.below(b, a) {
            None
        } else {
            Some(y)
        }
    }
    fn positions(&self, r: BoxPx, tight: bool) -> Vec<i64> {
        let mut xs = Vec::new();
        let span = self.right - self.left - r.w;
        if span < 0 {
            return xs;
        }
        let pitch = r.w + self.pad;
        let across = span / pitch + 1;
        if tight && self.shape(r).is_some() && across <= 100 && span * 100 >= pitch * across * 78 {
            for i in 0..=across {
                xs.push(self.left + span * i / across);
            }
        } else {
            for i in 0..across.min(10000) {
                xs.push(self.left + i * pitch);
            }
        }
        xs
    }
    fn find(&self, existing: &[BoxPx], mut r: BoxPx, tight: bool) -> Option<BoxPx> {
        let mut best = None;
        let mut xs = self.positions(r, tight);
        if !tight || self.shape(r).is_none() {
            for a in existing {
                let x = a.x + a.w + self.pad;
                if x + r.w <= self.right {
                    xs.push(x);
                }
                if self.nest {
                    let x2 = a.x - r.w - self.pad;
                    if x2 >= self.left {
                        xs.push(x2);
                    }
                    if a.x + r.w <= self.right {
                        xs.push(a.x)
                    }
                    if (self.shape(*a).is_some() || self.shape(r).is_some()) && a.idx != r.idx {
                        for x in [a.x + a.w / 2, a.x + a.w - r.w, self.right - r.w] {
                            if x >= self.left && x + r.w <= self.right {
                                xs.push(x)
                            }
                        }
                    }
                }
            }
            xs.sort_unstable();
            xs.dedup();
        }
        let mut min_y = self.bottom + 1;
        for x in xs {
            r.x = x;
            r.y = self.top;
            while r.y < min_y && r.y + r.h <= self.bottom {
                let mut next = r.y;
                for &a in existing {
                    if let Some(y) = self.conflict(a, r) {
                        next = next.max(y)
                    }
                }
                if next == r.y {
                    best = Some(r);
                    min_y = r.y;
                    break;
                }
                r.y = next;
            }
            if min_y == self.top {
                break;
            }
        }
        best
    }
}

pub fn validate(j: &Job) -> Result<()> {
    j.validate_order()?;
    ensure!(
        j.qty() == j.spots.len(),
        "Place every copy before exporting. Choose Auto-arrange."
    );
    let bed = Bed::new(j, j.mat.nest);
    let mut pages = vec![Vec::new(); j.spots.len()];
    let mut seen = HashSet::new();
    for s in &j.spots {
        let a = j
            .arts
            .get(s.art)
            .ok_or_else(|| anyhow::anyhow!("Missing artwork"))?;
        ensure!(
            s.page < pages.len() && s.turn < 4 && s.copy < a.qty && seen.insert((s.art, s.copy)),
            "Duplicate or invalid copy of {}. Arrange again.",
            a.name
        );
        ensure!(
            (0..=j.mat.width).contains(&s.x) && (0..=j.mat.cap()).contains(&s.y),
            "{} copy {} is outside the material.",
            a.name,
            s.copy + 1
        );
        let r = bed.rect(s);
        ensure!(
            bed.in_bounds(r),
            "{} copy {} crosses a reserved edge on part {}.",
            a.name,
            s.copy + 1,
            s.page + 1
        );
        for &other in &pages[s.page] {
            ensure!(
                bed.conflict(other, r).is_none(),
                "{} copy {} conflicts with another piece or its gap on part {}.",
                a.name,
                s.copy + 1,
                s.page + 1
            );
        }
        pages[s.page].push(r);
    }
    ensure!(
        pages.iter().take(j.pages()).all(|p| !p.is_empty()),
        "An empty part remains. Unlock later copies and arrange again."
    );
    Ok(())
}
fn attempt(j: &Job, tight: bool, cancel: &AtomicBool) -> Result<Vec<Spot>> {
    let bed = Bed::new(j, j.mat.nest);
    let mut pages: Vec<Vec<BoxPx>> = Vec::new();
    let mut out = Vec::with_capacity(j.qty());
    let mut taken = HashSet::new();
    for p in j.spots.iter().filter(|s| s.locked) {
        ensure!(
            p.art < j.arts.len() && p.page < j.qty() && p.turn < 4,
            "Unlock the affected copies before removing a sheet or design."
        );
        ensure!(
            p.copy < j.arts[p.art].qty,
            "Unlock copy {} of {} before lowering its quantity.",
            p.copy + 1,
            j.arts[p.art].name
        );
        if pages.len() <= p.page {
            pages.resize(p.page + 1, vec![])
        }
        let r = bed.rect(p);
        ensure!(
            bed.in_bounds(r) && pages[p.page].iter().all(|&a| bed.conflict(a, r).is_none()),
            "Locked {} copy {} conflicts with these settings. Restore settings or unlock it.",
            j.arts[p.art].name,
            p.copy + 1
        );
        taken.insert((p.art, p.copy));
        out.push(p.clone());
        pages[p.page].push(r);
    }
    let mut order = (0..j.arts.len()).collect::<Vec<_>>();
    order.sort_by_key(|&i| std::cmp::Reverse((j.arts[i].h, j.arts[i].w)));
    for i in order {
        let a = &j.arts[i];
        let mut start = 0;
        for copy in 0..a.qty {
            if cancel.load(Ordering::Relaxed) {
                bail!("Cancelled")
            }
            if taken.contains(&(i, copy)) {
                continue;
            }
            let mut s = Spot {
                art: i,
                copy,
                page: 0,
                x: 0,
                y: 0,
                turn: 0,
                locked: false,
            };
            let mut r = bed.rect(&s);
            if r.w > bed.right - bed.left || r.h > bed.bottom - bed.top {
                s.turn = 1;
                r = bed.rect(&s);
            }
            ensure!(
                r.w <= bed.right - bed.left && r.h <= bed.bottom - bed.top,
                "{} cannot fit inside the printable area. Check dimensions, borders and part length.",
                a.name
            );
            loop {
                if start == pages.len() {
                    pages.push(vec![]);
                }
                if let Some(p) = bed.find(&pages[start], r, tight) {
                    s.page = start;
                    s.x = um(p.x, bed.ppi);
                    s.y = um(p.y, bed.ppi);
                    pages[start].push(p);
                    out.push(s);
                    break;
                }
                start += 1;
            }
        }
    }
    ensure!(
        pages.iter().all(|p| !p.is_empty()),
        "Locked pieces leave an empty part. Unlock them and retry."
    );
    Ok(out)
}
pub fn arrange(j: &mut Job, cancel: &AtomicBool) -> Result<()> {
    j.validate_order()?;
    let base = attempt(j, false, cancel)?;
    let mut candidate = j.clone();
    candidate.spots = base;
    if j.mat.nest {
        let score = |job: &Job| {
            let pages = job.pages();
            let edge = job
                .spots
                .iter()
                .filter(|p| p.page + 1 == pages)
                .map(|p| p.y + job.arts[p.art].size(p.turn).1)
                .max()
                .unwrap_or(0);
            (job.length(), job.pages(), edge)
        };
        let mut other = j.clone();
        if let Ok(spots) = attempt(j, true, cancel) {
            other.spots = spots;
            if score(&other) < score(&candidate) {
                candidate = other
            }
        }
    }
    ensure!(!cancel.load(Ordering::Relaxed), "Cancelled");
    validate(&candidate)?;
    j.spots = candidate.spots;
    Ok(())
}
