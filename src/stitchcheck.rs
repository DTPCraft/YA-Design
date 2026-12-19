//! Stitch's review of a design (2026-12-16): what a machine or a digitizer would flag before
//! sewing it. Stitches too short (the thread only knots) or too long (it hangs loose and
//! snags), places with far too much thread, objects outside the hoop, and how much thread
//! covers each part of the cloth (the density map).

use crate::model::Rgba;
use crate::stitch::{Block, MM};
use kurbo::Point;
use std::collections::HashMap;
use std::sync::Arc;

/// What can be wrong.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Problem {
    /// Stitches too short to hold.
    Short,
    /// Stitches longer than a machine or the cloth likes.
    Long,
    /// Far too much thread in one place.
    Dense,
    /// Stitches outside the hoop.
    Outside,
    /// A thread so like the cloth that the stitches are lost on it.
    Blend,
}

impl Problem {
    pub fn name(self) -> &'static str {
        match self {
            Problem::Short => "Puntadas muy cortas",
            Problem::Long => "Puntadas muy largas",
            Problem::Dense => "Demasiado hilo",
            Problem::Outside => "Fuera del bastidor",
            Problem::Blend => "Hilo como la tela",
        }
    }
}

/// One problem of one object.
#[derive(Clone, Debug)]
pub struct Issue {
    pub problem: Problem,
    pub node: u64,
    /// How many stitches (or, for density, how many square millimetres).
    pub count: usize,
    /// Where the first one is (page units).
    pub at: Point,
    /// The worst: the shortest or longest stitch (mm), the densest cover.
    pub worst: f64,
}

/// What the review looks for (lengths in millimetres).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limits {
    pub min_len: f64,
    pub max_len: f64,
    /// Thread covering the cloth more than this many times over is too much.
    pub max_cover: f64,
    /// The cloth's colour (None: not asked), and how little a thread may differ from it (as
    /// the eye sees colours, L*a*b* distance) before it is lost on it.
    pub fabric: Option<Rgba>,
    pub blend: f64,
}

impl Default for Limits {
    fn default() -> Self {
        Limits { min_len: 0.3, max_len: 12.1, max_cover: 4.5, fabric: None, blend: 14.0 }
    }
}

/// The thread's width (mm), what a stitch's cover is measured with.
pub const THREAD_W: f64 = 0.4;

/// How much thread covers each square of the cloth: its length there times the thread's width
/// over the square's area (1: the cloth just covered once).
#[derive(Clone, Debug, Default)]
pub struct DensityMap {
    pub x0: f64,
    pub y0: f64,
    /// A square's side (page units).
    pub cell: f64,
    pub cols: usize,
    pub rows: usize,
    pub cover: Vec<f32>,
}

impl DensityMap {
    pub fn at(&self, i: usize, j: usize) -> f32 {
        self.cover.get(j * self.cols + i).copied().unwrap_or(0.0)
    }
}

/// Everything the review finds.
#[derive(Clone, Debug, Default)]
pub struct Review {
    pub issues: Vec<Issue>,
    pub map: DensityMap,
    /// The most cover anywhere.
    pub peak: f32,
    pub stitches: usize,
    /// The fills lying under another fill that leave no hole for it (see src/stitchknock.rs).
    pub overlaps: Vec<u64>,
}

/// The cell size of the map: about a square millimetre, coarser when the design is big.
fn cell_for(w: f64, h: f64) -> f64 {
    let mm = MM;
    ((w.max(h) / 360.0).max(mm)).min(4.0 * mm)
}

/// Reviews a page's stitches (each object's blocks, in sewing order) for a hoop `w` × `h` (page units).
pub fn review(blocks: &[(u64, Arc<Vec<Block>>)], hoop: (f64, f64), lim: &Limits) -> Review {
    let mut r = Review::default();
    // The map covers the hoop and anything sewn outside it.
    let (mut x0, mut y0, mut x1, mut y1) = (0.0f64, 0.0f64, hoop.0, hoop.1);
    for (_, bs) in blocks {
        for b in bs.iter() {
            for (p, _) in &b.pts {
                x0 = x0.min(p.x);
                y0 = y0.min(p.y);
                x1 = x1.max(p.x);
                y1 = y1.max(p.y);
            }
        }
    }
    let cell = cell_for(x1 - x0, y1 - y0);
    let (cols, rows) = ((((x1 - x0) / cell).ceil() as usize + 1).clamp(1, 1200), (((y1 - y0) / cell).ceil() as usize + 1).clamp(1, 1200));
    let mut len = vec![0.0f32; cols * rows];
    // Per object: what's wrong with it.
    #[derive(Default)]
    struct Acc {
        short: (usize, f64, Option<Point>),
        long: (usize, f64, Option<Point>),
        outside: (usize, Option<Point>),
        /// Stitches in a thread lost on the cloth, how little it differs (the least), where.
        blend: (usize, f64, Option<Point>),
    }
    let mut per: HashMap<u64, Acc> = HashMap::new();
    let mut order: Vec<u64> = vec![];
    let tol = 0.5 * MM;
    for (id, bs) in blocks {
        let acc = per.entry(*id).or_insert_with(|| {
            order.push(*id);
            Acc::default()
        });
        for b in bs.iter() {
            if let Some(f) = lim.fabric {
                let de = crate::stitchlib::ThreadChart::distance(b.color, f);
                if de < lim.blend && b.stitches() >= 12 {
                    acc.blend.0 += b.stitches();
                    acc.blend.1 = if acc.blend.2.is_none() { de } else { acc.blend.1.min(de) };
                    if acc.blend.2.is_none() {
                        acc.blend.2 = b.pts.first().map(|p| p.0);
                    }
                }
            }
            let mut prev: Option<Point> = None;
            for (p, jump) in &b.pts {
                if p.x < -tol || p.y < -tol || p.x > hoop.0 + tol || p.y > hoop.1 + tol {
                    acc.outside.0 += 1;
                    acc.outside.1.get_or_insert(*p);
                }
                if let (Some(q), false) = (prev, *jump) {
                    r.stitches += 1;
                    let d = q.distance(*p);
                    let mm = d / MM;
                    if mm < lim.min_len {
                        acc.short.0 += 1;
                        if acc.short.2.is_none() || mm < acc.short.1 {
                            acc.short.1 = mm;
                        }
                        acc.short.2.get_or_insert(*p);
                    }
                    if mm > lim.max_len {
                        acc.long.0 += 1;
                        acc.long.1 = acc.long.1.max(mm);
                        acc.long.2.get_or_insert(*p);
                    }
                    // Its thread spread over the squares it crosses.
                    let steps = ((d / (cell * 0.5)).ceil() as usize).max(1);
                    let part = (d / steps as f64) as f32;
                    for k in 0..steps {
                        let t = (k as f64 + 0.5) / steps as f64;
                        let (x, y) = (q.x + (p.x - q.x) * t, q.y + (p.y - q.y) * t);
                        let (i, j) = (((x - x0) / cell) as usize, ((y - y0) / cell) as usize);
                        if i < cols && j < rows {
                            len[j * cols + i] += part;
                        }
                    }
                }
                prev = Some(*p);
            }
        }
    }
    let area_mm2 = (cell / MM).powi(2);
    let cover: Vec<f32> = len.iter().map(|l| (*l as f64 / MM * THREAD_W / area_mm2) as f32).collect();
    r.peak = cover.iter().copied().fold(0.0, f32::max);
    r.map = DensityMap { x0, y0, cell, cols, rows, cover };
    // The objects that put thread in the cells that have too much.
    let dense: Vec<bool> = r.map.cover.iter().map(|c| *c as f64 > lim.max_cover).collect();
    if dense.iter().any(|d| *d) {
        for (id, bs) in blocks {
            let mut touched = vec![false; cols * rows];
            let mut count = 0usize;
            let mut at: Option<Point> = None;
            let mut worst = 0.0f32;
            for b in bs.iter() {
                for (p, _) in &b.pts {
                    let (i, j) = (((p.x - x0) / cell) as usize, ((p.y - y0) / cell) as usize);
                    if i < cols && j < rows && dense[j * cols + i] && !touched[j * cols + i] {
                        touched[j * cols + i] = true;
                        count += 1;
                        at.get_or_insert(*p);
                        worst = worst.max(r.map.cover[j * cols + i]);
                    }
                }
            }
            if count > 0 {
                let mm2 = (count as f64 * area_mm2).round() as usize;
                r.issues.push(Issue { problem: Problem::Dense, node: *id, count: mm2.max(1), at: at.unwrap_or(Point::ZERO), worst: worst as f64 });
            }
        }
    }
    for id in order {
        let Some(a) = per.get(&id) else { continue };
        if a.short.0 > 0 {
            r.issues.push(Issue { problem: Problem::Short, node: id, count: a.short.0, at: a.short.2.unwrap_or(Point::ZERO), worst: a.short.1 });
        }
        if a.long.0 > 0 {
            r.issues.push(Issue { problem: Problem::Long, node: id, count: a.long.0, at: a.long.2.unwrap_or(Point::ZERO), worst: a.long.1 });
        }
        if a.outside.0 > 0 {
            r.issues.push(Issue { problem: Problem::Outside, node: id, count: a.outside.0, at: a.outside.1.unwrap_or(Point::ZERO), worst: 0.0 });
        }
        if a.blend.0 > 0 {
            r.issues.push(Issue { problem: Problem::Blend, node: id, count: a.blend.0, at: a.blend.2.unwrap_or(Point::ZERO), worst: a.blend.1 });
        }
    }
    r
}

/// The colour of a cover level on the density map (None: nothing worth showing): green is a
/// cloth covered once or twice, yellow and orange more, red more than the review accepts.
pub fn level_color(cover: f32) -> Option<[u8; 4]> {
    match cover {
        c if c < 0.6 => None,
        c if c < 2.6 => Some([52, 199, 89, 70]),
        c if c < 3.4 => Some([255, 204, 0, 120]),
        c if c < 4.5 => Some([255, 149, 0, 150]),
        _ => Some([255, 59, 48, 175]),
    }
}
