//! Reading a picture of a formula or of a graph on this computer, without any outside service
//! (Math mode, «Leer una imagen»).
//!
//! Formulas: the picture's ink is found (the paper's brightness evened out, light signs on a
//! dark ground turned round, a slight tilt straightened) and split into connected pieces; pieces
//! that make one sign are joined (the dot of an i, the bars of =, the parts of ≤, ÷ or :), and
//! each sign is compared with signs drawn here from the fonts this computer has (digits, Latin
//! letters upright and italic, Greek, operators, big operators and delimiters, also the way the
//! Math mode draws them): a normalized picture of its shape, the directions of its edges, its
//! proportions and its holes; the nearest wins. The formula's structure comes from where the
//! signs are: fraction bars with what is above and below them, roots with what is under their
//! roof and their index, big operators with their limits, delimiters that grow (matrices inside
//! them), superscripts and subscripts from the line each sign sits on, accents, and function
//! names as words. It is written out in the LaTeX the Math mode's formulas keep.
//!
//! Graphs (plotread.rs): the axes, their ticks and numbers (read the same way) give the scale;
//! each curve is sampled and fitted with the usual functions.

use crate::text::{FaceInfo, FontData, FontDb};
use std::collections::HashSet;
use std::sync::{Arc, Mutex};

/// What was read in a picture.
#[derive(Clone, Debug)]
pub enum Reading {
    /// A formula: its LaTeX, the size of its letters in the picture (pixels per em), how many
    /// signs it has and how many of them were read with doubts.
    Formula { latex: String, em: f64, signs: usize, unsure: usize },
    /// A graph: its functions (as the Gráfica tab writes them, with their colour), its view,
    /// whether it has a grid, the size of its box in the picture (pixels) and what to tell.
    Graph { functions: Vec<(String, [u8; 4])>, x: [f64; 2], y: [f64; 2], grid: bool, size: (f64, f64), note: Option<String> },
    /// Nothing readable, and why.
    Nothing(String),
}

/// Reads a picture: a graph when it has axes, else a formula. `faces` are this computer's
/// fonts and `family` the formulas' family (the signs compared with are drawn from them).
pub fn read(pm: &tiny_skia::Pixmap, faces: &[FaceInfo], family: &str) -> Reading {
    if pm.width() < 4 || pm.height() < 4 {
        return Reading::Nothing("La imagen es demasiado pequeña para leerla.".into());
    }
    let tm = templates(faces, family);
    match crate::plotread::read_graph(pm, &tm) {
        Ok((g, true)) => g,
        // No numbers by its axes: perhaps a formula whose strokes looked like axes; the
        // formula wins when its signs were read without doubts.
        Ok((g, false)) => match read_formula(pm, &tm, false) {
            f @ Reading::Formula { signs, unsure, .. } if signs >= 2 && unsure * 5 <= signs => f,
            _ => g,
        },
        // A graph's axes and scale, but no curve read.
        Err(true) => Reading::Nothing("Parece una gráfica, pero no se pudieron seguir sus curvas: prueba con una imagen más nítida, recortada a la gráfica con sus ejes y sus números.".into()),
        Err(false) => read_formula(pm, &tm, true),
    }
}

// ---------------------------------------------------------------------------------------------
// Pictures as numbers

/// A grey picture: one value per pixel (ink 0 … 1, or a brightness).
#[derive(Clone, Debug)]
pub(crate) struct Gray {
    pub w: usize,
    pub h: usize,
    pub v: Vec<f32>,
}

impl Gray {
    pub fn new(w: usize, h: usize) -> Gray {
        Gray { w, h, v: vec![0.0; w * h] }
    }
    #[inline]
    pub fn at(&self, x: usize, y: usize) -> f32 {
        self.v[y * self.w + x]
    }
}

/// The picture's colours over white paper (a transparent picture is read as on paper), and
/// their brightness.
pub(crate) fn colours(pm: &tiny_skia::Pixmap) -> (Vec<[f32; 3]>, Gray) {
    let (w, h) = (pm.width() as usize, pm.height() as usize);
    let mut rgb = Vec::with_capacity(w * h);
    let mut lum = Gray::new(w, h);
    for (i, p) in pm.pixels().iter().enumerate() {
        let a = p.alpha() as f32;
        let f = |c: u8| ((c as f32 + 255.0 - a) / 255.0).clamp(0.0, 1.0);
        let c = [f(p.red()), f(p.green()), f(p.blue())];
        lum.v[i] = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
        rgb.push(c);
    }
    (rgb, lum)
}

/// The largest value in a window `k` wide sliding along a line (a monotonic queue).
fn running_max(src: &[f32], k: usize, out: &mut [f32]) {
    let n = src.len();
    let r = k / 2;
    let mut q: std::collections::VecDeque<usize> = std::collections::VecDeque::new();
    let mut next = 0;
    for i in 0..n {
        let hi = (i + r).min(n - 1);
        while next <= hi {
            while q.back().is_some_and(|&j| src[j] <= src[next]) {
                q.pop_back();
            }
            q.push_back(next);
            next += 1;
        }
        let lo = i.saturating_sub(r);
        while q.front().is_some_and(|&j| j < lo) {
            q.pop_front();
        }
        out[i] = q.front().map(|&j| src[j]).unwrap_or(src[i]);
    }
}

fn max_filter(g: &Gray, k: usize) -> Gray {
    let mut tmp = Gray::new(g.w, g.h);
    for y in 0..g.h {
        running_max(&g.v[y * g.w..(y + 1) * g.w], k, &mut tmp.v[y * g.w..(y + 1) * g.w]);
    }
    let mut out = Gray::new(g.w, g.h);
    let (mut col, mut res) = (vec![0.0; g.h], vec![0.0; g.h]);
    for x in 0..g.w {
        for y in 0..g.h {
            col[y] = tmp.v[y * g.w + x];
        }
        running_max(&col, k, &mut res);
        for y in 0..g.h {
            out.v[y * g.w + x] = res[y];
        }
    }
    out
}

/// A box blur `k` wide (running sums, edges clamped).
fn box_blur(g: &Gray, k: usize) -> Gray {
    let r = (k / 2) as isize;
    let pass = |src: &[f32], out: &mut [f32]| {
        let n = src.len() as isize;
        let at = |i: isize| src[i.clamp(0, n - 1) as usize];
        let mut s: f32 = (-r..=r).map(at).sum();
        for i in 0..n {
            out[i as usize] = s / (2 * r + 1) as f32;
            s += at(i + r + 1) - at(i - r);
        }
    };
    let mut tmp = Gray::new(g.w, g.h);
    for y in 0..g.h {
        pass(&g.v[y * g.w..(y + 1) * g.w], &mut tmp.v[y * g.w..(y + 1) * g.w]);
    }
    let mut out = Gray::new(g.w, g.h);
    let (mut col, mut res) = (vec![0.0; g.h], vec![0.0; g.h]);
    for x in 0..g.w {
        for y in 0..g.h {
            col[y] = tmp.v[y * g.w + x];
        }
        pass(&col, &mut res);
        for y in 0..g.h {
            out.v[y * g.w + x] = res[y];
        }
    }
    out
}

/// Whether the picture is light signs on a dark ground (most of it is dark).
pub(crate) fn dark_ground(lum: &Gray) -> bool {
    let step = (lum.v.len() / 20000).max(1);
    let mut s: Vec<f32> = lum.v.iter().step_by(step).copied().collect();
    s.sort_by(f32::total_cmp);
    s.get(s.len() / 2).is_some_and(|m| *m < 0.45)
}

/// How much ink each pixel holds (0 … 1): the paper's own brightness, measured around each
/// pixel, is taken away (shadows, a tinted page), and light signs on a dark ground are turned
/// round first. Ink as dark as the darkest of the picture counts as full.
pub(crate) fn ink_of(lum: &Gray) -> Gray {
    let (w, h) = (lum.w, lum.h);
    let l = if dark_ground(lum) { Gray { w, h, v: lum.v.iter().map(|v| 1.0 - v).collect() } } else { lum.clone() };
    let k = (w.min(h) / 6).clamp(15, 121) | 1;
    let bg = box_blur(&max_filter(&l, k), k);
    let ratio: Vec<f32> = l.v.iter().zip(&bg.v).map(|(v, b)| (v / b.max(0.05)).min(1.0)).collect();
    let mut dark: Vec<f32> = ratio.iter().copied().filter(|r| *r < 0.8).collect();
    if dark.is_empty() {
        return Gray::new(w, h);
    }
    dark.sort_by(f32::total_cmp);
    let level = dark[dark.len() / 50];
    let span = (1.0 - level).max(0.15);
    Gray { w, h, v: ratio.iter().map(|r| ((1.0 - r) / span).clamp(0.0, 1.0)).collect() }
}

/// Ink above this counts as part of a sign.
pub(crate) const INK: f32 = 0.35;

/// A tuning value: fixed in the program; the tests may try others (MATHOCR_<NAME>=value).
#[cfg(test)]
pub(crate) fn knob(name: &str, v: f32) -> f32 {
    std::env::var(format!("MATHOCR_{name}")).ok().and_then(|s| s.parse().ok()).unwrap_or(v)
}
#[cfg(not(test))]
#[inline]
pub(crate) fn knob(_name: &str, v: f32) -> f32 {
    v
}

/// Small type's faint strokes made plain: a stroke thinner than a pixel is light grey (a
/// fraction bar, a bar of =, the thin parts of a small 0), and would be lost as paper. Where the
/// darkest ink around a pixel (its 3 × 3) is light, it counts against that: ink half as dark as
/// its neighbourhood's darkest is ink, the paper between two faint strokes stays paper, and the
/// paper's own speckle (below `floor`) is never raised to ink.
fn lift_faint(ink: &Gray, rel: f32, floor: f32) -> Gray {
    let peak = max_filter(ink, 3);
    let mut out = ink.clone();
    for (v, p) in out.v.iter_mut().zip(&peak.v) {
        let thr = (rel * p).clamp(floor, INK);
        if thr < INK {
            *v = (*v * INK / thr).min(1.0);
        }
    }
    out
}

// ---------------------------------------------------------------------------------------------
// Straightening

/// The tilt (degrees) that lines the ink up best with the rows: the one whose rows' ink is
/// most uneven (signs on lines, paper between them); and how much better than level it does.
fn skew(mask: &[bool], w: usize, h: usize) -> (f32, f64) {
    let mut pts: Vec<(f32, f32)> = vec![];
    let total = mask.iter().filter(|m| **m).count();
    let step = (total / 40000).max(1);
    let mut k = 0usize;
    for y in 0..h {
        for x in 0..w {
            if mask[y * w + x] {
                if k % step == 0 {
                    pts.push((x as f32, y as f32));
                }
                k += 1;
            }
        }
    }
    if pts.len() < 50 {
        return (0.0, 1.0);
    }
    let n = (w + h) * 2 + 4;
    let score = |deg: f32| -> f64 {
        let (s, c) = deg.to_radians().sin_cos();
        let mut hist = vec![0u32; n];
        for &(x, y) in &pts {
            let r = (y * c - x * s + w as f32 + 1.0).round();
            if r >= 0.0 && (r as usize) < n {
                hist[r as usize] += 1;
            }
        }
        hist.iter().map(|&v| (v as f64) * (v as f64)).sum()
    };
    let base = score(0.0);
    let mut best = (0.0f32, base);
    let mut a = -6.0f32;
    while a <= 6.0 {
        let s = score(a);
        if s > best.1 {
            best = (a, s);
        }
        a += 0.25;
    }
    let mut a = best.0 - 0.25;
    while a <= best.0 + 0.25 {
        let s = score(a);
        if s > best.1 {
            best = (a, s);
        }
        a += 0.05;
    }
    (best.0, best.1 / base.max(1.0))
}

/// The tilt (degrees, a line going down to the right is positive) of a formula's picture. Its
/// bars (=, −, fraction bars, arrows) tell it best: the direction of each (from how its ink
/// spreads), the longer ones counting more. Without bars, the rows of ink tell it, when they line
/// up clearly better turned (a formula's few signs on several heights line up a little better at
/// some angle by chance).
fn tilt(ink: &Gray, mask: &[bool], comps: &[Comp]) -> f32 {
    let mut hs: Vec<f32> = comps.iter().filter(|c| c.bx.h() >= 3.0 && c.px.len() >= 4).map(|c| c.bx.h()).collect();
    hs.sort_by(f32::total_cmp);
    let typical = hs.get(hs.len() / 2).copied().unwrap_or(10.0);
    let mut bars: Vec<(f32, f32)> = vec![];
    for c in comps {
        // A root's roof is a bar too.
        if let Some((_, slope, len)) = roof_fit(c, ink.w) {
            bars.push((slope.atan().to_degrees(), len));
            continue;
        }
        if c.px.len() < 8 || c.bx.w() < (0.8 * typical).max(10.0) || c.bx.h() > 0.5 * c.bx.w() {
            continue;
        }
        let at = |p: u32| ((p as usize % ink.w) as f64, (p as usize / ink.w) as f64, ink.v[p as usize] as f64);
        let (mut sw, mut sx, mut sy) = (0.0f64, 0.0f64, 0.0f64);
        for &p in &c.px {
            let (x, y, v) = at(p);
            (sw, sx, sy) = (sw + v, sx + v * x, sy + v * y);
        }
        let (mx, my) = (sx / sw, sy / sw);
        let (mut xx, mut yy, mut xy) = (0.0f64, 0.0f64, 0.0f64);
        for &p in &c.px {
            let (x, y, v) = at(p);
            (xx, yy, xy) = (xx + v * (x - mx) * (x - mx), yy + v * (y - my) * (y - my), xy + v * (x - mx) * (y - my));
        }
        let (xx, yy, xy) = (xx / sw, yy / sw, xy / sw);
        let d = ((xx - yy) * (xx - yy) / 4.0 + xy * xy).sqrt();
        let (l1, l2) = ((xx + yy) / 2.0 + d, ((xx + yy) / 2.0 - d).max(1e-3));
        // A bar: at least five times as long as thick, nearly level.
        let deg = (0.5 * (2.0 * xy).atan2(xx - yy)).to_degrees() as f32;
        if l1 / l2 < 25.0 || deg.abs() > 10.0 {
            continue;
        }
        // Straight: all its ink close to its middle line (not a tick joined to a long stroke).
        let (sn, cs) = (deg as f64).to_radians().sin_cos();
        let half = (12.0 * l2).sqrt() / 2.0 + 1.5;
        if c.px.iter().any(|&p| {
            let (x, y, _) = at(p);
            ((y - my) * cs - (x - mx) * sn).abs() > half
        }) {
            continue;
        }
        bars.push((deg, (12.0 * l1).sqrt() as f32));
    }
    let a = if bars.is_empty() {
        let (a, gain) = skew(mask, ink.w, ink.h);
        if gain >= knob("SKEWMIN", 1.25) as f64 {
            a
        } else {
            0.0
        }
    } else {
        // The middle angle, by length.
        bars.sort_by(|p, q| p.0.total_cmp(&q.0));
        let half = bars.iter().map(|b| b.1).sum::<f32>() / 2.0;
        let mut acc = 0.0;
        bars.iter()
            .find(|b| {
                acc += b.1;
                acc >= half
            })
            .map(|b| b.0)
            .unwrap_or(0.0)
    };
    #[cfg(test)]
    if std::env::var("MATHOCR_DEBUG").is_ok() {
        println!("inclinación: {a:.2}° ({} barras)", bars.len());
    }
    if a.abs() < 0.3 {
        0.0
    } else {
        a
    }
}

/// The picture turned by `deg` degrees about its middle (bilinear, on a canvas that holds it).
fn rotate(g: &Gray, deg: f32) -> Gray {
    let (s, c) = deg.to_radians().sin_cos();
    let (w, h) = (g.w as f32, g.h as f32);
    let nw = (w * c.abs() + h * s.abs()).ceil() as usize + 2;
    let nh = (w * s.abs() + h * c.abs()).ceil() as usize + 2;
    let mut out = Gray::new(nw, nh);
    let (cx, cy, ncx, ncy) = (w / 2.0, h / 2.0, nw as f32 / 2.0, nh as f32 / 2.0);
    let px = |xx: f32, yy: f32| -> f32 {
        if xx < 0.0 || yy < 0.0 || xx >= w || yy >= h {
            0.0
        } else {
            g.at(xx as usize, yy as usize)
        }
    };
    for y in 0..nh {
        for x in 0..nw {
            let (dx, dy) = (x as f32 + 0.5 - ncx, y as f32 + 0.5 - ncy);
            let sx = dx * c - dy * s + cx - 0.5;
            let sy = dx * s + dy * c + cy - 0.5;
            if sx < -1.0 || sy < -1.0 || sx > w || sy > h {
                continue;
            }
            let (x0, y0) = (sx.floor(), sy.floor());
            let (fx, fy) = (sx - x0, sy - y0);
            out.v[y * nw + x] = px(x0, y0) * (1.0 - fx) * (1.0 - fy) + px(x0 + 1.0, y0) * fx * (1.0 - fy) + px(x0, y0 + 1.0) * (1.0 - fx) * fy + px(x0 + 1.0, y0 + 1.0) * fx * fy;
        }
    }
    out
}

// ---------------------------------------------------------------------------------------------
// Connected pieces

/// A box in pixels: x0, y0 inclusive, x1, y1 exclusive.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Bx {
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
}

impl Bx {
    pub fn w(&self) -> f32 {
        self.x1 - self.x0
    }
    pub fn h(&self) -> f32 {
        self.y1 - self.y0
    }
    pub fn cx(&self) -> f32 {
        (self.x0 + self.x1) / 2.0
    }
    pub fn cy(&self) -> f32 {
        (self.y0 + self.y1) / 2.0
    }
    pub fn union(&self, o: &Bx) -> Bx {
        Bx { x0: self.x0.min(o.x0), y0: self.y0.min(o.y0), x1: self.x1.max(o.x1), y1: self.y1.max(o.y1) }
    }
    /// How much two boxes share across (pixels; negative: the gap between them).
    pub fn x_overlap(&self, o: &Bx) -> f32 {
        self.x1.min(o.x1) - self.x0.max(o.x0)
    }
    pub fn y_overlap(&self, o: &Bx) -> f32 {
        self.y1.min(o.y1) - self.y0.max(o.y0)
    }
}

/// A connected piece of ink: its box and its pixels (indices into the picture).
#[derive(Clone, Debug)]
pub(crate) struct Comp {
    pub bx: Bx,
    pub px: Vec<u32>,
}

/// The connected pieces (8 neighbours) of a mask, and each pixel's piece (number + 1; 0 none).
pub(crate) fn components(mask: &[bool], w: usize, h: usize) -> (Vec<Comp>, Vec<u32>) {
    let mut label = vec![0u32; w * h];
    let mut out = vec![];
    let mut stack: Vec<usize> = vec![];
    for start in 0..w * h {
        if !mask[start] || label[start] != 0 {
            continue;
        }
        let id = out.len() as u32 + 1;
        label[start] = id;
        stack.push(start);
        let mut px = vec![];
        let (mut x0, mut y0, mut x1, mut y1) = (usize::MAX, usize::MAX, 0, 0);
        while let Some(i) = stack.pop() {
            px.push(i as u32);
            let (x, y) = (i % w, i / w);
            x0 = x0.min(x);
            y0 = y0.min(y);
            x1 = x1.max(x);
            y1 = y1.max(y);
            for dy in -1i32..=1 {
                for dx in -1i32..=1 {
                    let (nx, ny) = (x as i32 + dx, y as i32 + dy);
                    if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 {
                        continue;
                    }
                    let j = ny as usize * w + nx as usize;
                    if mask[j] && label[j] == 0 {
                        label[j] = id;
                        stack.push(j);
                    }
                }
            }
        }
        out.push(Comp { bx: Bx { x0: x0 as f32, y0: y0 as f32, x1: x1 as f32 + 1.0, y1: y1 as f32 + 1.0 }, px });
    }
    (out, label)
}

/// A sign's own ink cut out of the picture: its pieces' pixels and their soft edge (pixels
/// beside them too light to count, which no other piece holds), in its box with a margin of 1.
pub(crate) fn cut_out(ink: &Gray, label: &[u32], comps: &[Comp], ids: &[usize]) -> (Gray, Bx) {
    let mut b = comps[ids[0]].bx;
    for &i in &ids[1..] {
        b = b.union(&comps[i].bx);
    }
    let (ox, oy) = (b.x0 as isize - 1, b.y0 as isize - 1);
    let (cw, ch) = (b.w() as usize + 2, b.h() as usize + 2);
    let mut g = Gray::new(cw, ch);
    let mine: HashSet<u32> = ids.iter().map(|i| *i as u32 + 1).collect();
    let inside = |x: isize, y: isize| x >= 0 && y >= 0 && x < ink.w as isize && y < ink.h as isize;
    for y in 0..ch {
        for x in 0..cw {
            let (px, py) = (ox + x as isize, oy + y as isize);
            if !inside(px, py) {
                continue;
            }
            let i = py as usize * ink.w + px as usize;
            let l = label[i];
            let take = if l != 0 {
                mine.contains(&l)
            } else {
                // The soft edge: beside one of its pixels.
                (-1isize..=1).any(|dy| (-1isize..=1).any(|dx| inside(px + dx, py + dy) && mine.contains(&label[(py + dy) as usize * ink.w + (px + dx) as usize])))
            };
            if take {
                g.v[y * cw + x] = ink.v[i];
            }
        }
    }
    (g, Bx { x0: 1.0, y0: 1.0, x1: 1.0 + b.w(), y1: 1.0 + b.h() })
}

// ---------------------------------------------------------------------------------------------
// What a sign looks like

/// Side of the normalized picture of a sign.
const N: usize = 32;
const IMG: usize = 256;
const DIR: usize = 128;

/// A sign's features: its shape normalized to a square (16 × 16), the directions of its edges
/// in 4 × 4 zones (8 directions), its proportions and its holes.
#[derive(Clone, Debug)]
pub(crate) struct Feat {
    img: [f32; IMG],
    dir: [f32; DIR],
    aspect: f32,
    holes: u8,
}

/// The features of the ink in `g` within box `b` (continuous pixel coordinates).
pub(crate) fn features(g: &Gray, b: Bx) -> Feat {
    let (bw, bh) = (b.w().max(1.0), b.h().max(1.0));
    // Summed-area table of g: the integral over any rectangle, also between pixels.
    let (w, h) = (g.w, g.h);
    let mut sat = vec![0.0f64; (w + 1) * (h + 1)];
    for y in 0..h {
        let mut row = 0.0f64;
        for x in 0..w {
            row += g.v[y * w + x] as f64;
            sat[(y + 1) * (w + 1) + x + 1] = sat[y * (w + 1) + x + 1] + row;
        }
    }
    let integral = |x: f32, y: f32| -> f64 {
        let x = x.clamp(0.0, w as f32) as f64;
        let y = y.clamp(0.0, h as f32) as f64;
        let (xi, yi) = ((x.floor() as usize).min(w), (y.floor() as usize).min(h));
        let (xj, yj) = ((xi + 1).min(w), (yi + 1).min(h));
        let (fx, fy) = (x - xi as f64, y - yi as f64);
        let s = |xx: usize, yy: usize| sat[yy * (w + 1) + xx];
        s(xi, yi) * (1.0 - fx) * (1.0 - fy) + s(xj, yi) * fx * (1.0 - fy) + s(xi, yj) * (1.0 - fx) * fy + s(xj, yj) * fx * fy
    };
    // Aspect-adaptive normalization: the long side fills the square, the short one by the root
    // of the proportion (a bar stays a bar, a dot a dot).
    let long = bw.max(bh);
    let r = bw.min(bh) / long;
    let side = (N - 4) as f32;
    let short = (side * r.sqrt()).max(2.0);
    let (tw, th) = if bw >= bh { (side, short) } else { (short, side) };
    let (sx, sy) = (tw / bw, th / bh);
    let (offx, offy) = ((N as f32 - tw) / 2.0, (N as f32 - th) / 2.0);
    let mut img = [0.0f32; N * N];
    for j in 0..N {
        for i in 0..N {
            let (ax, bx2) = (b.x0 + (i as f32 - offx) / sx, b.x0 + (i as f32 + 1.0 - offx) / sx);
            let (ay, by2) = (b.y0 + (j as f32 - offy) / sy, b.y0 + (j as f32 + 1.0 - offy) / sy);
            let area = ((bx2 - ax) * (by2 - ay)) as f64;
            if area <= 0.0 {
                continue;
            }
            let v = integral(bx2, by2) - integral(ax, by2) - integral(bx2, ay) + integral(ax, ay);
            img[j * N + i] = (v / area).clamp(0.0, 1.0) as f32;
        }
    }
    // A soft blur, so small shifts and stroke weights matter less.
    let k = [0.12f32, 0.23, 0.30, 0.23, 0.12];
    let mut tmp = [0.0f32; N * N];
    for j in 0..N {
        for i in 0..N {
            let mut s = 0.0;
            for (t, kk) in k.iter().enumerate() {
                let ii = i as isize + t as isize - 2;
                if ii >= 0 && ii < N as isize {
                    s += kk * img[j * N + ii as usize];
                }
            }
            tmp[j * N + i] = s;
        }
    }
    let mut sm = [0.0f32; N * N];
    for j in 0..N {
        for i in 0..N {
            let mut s = 0.0;
            for (t, kk) in k.iter().enumerate() {
                let jj = j as isize + t as isize - 2;
                if jj >= 0 && jj < N as isize {
                    s += kk * tmp[jj as usize * N + i];
                }
            }
            sm[j * N + i] = s;
        }
    }
    let mut f = Feat { img: [0.0; IMG], dir: [0.0; DIR], aspect: (bh / bw).ln().clamp(-3.0, 3.0), holes: 0 };
    for j in 0..16 {
        for i in 0..16 {
            f.img[j * 16 + i] = (sm[(2 * j) * N + 2 * i] + sm[(2 * j) * N + 2 * i + 1] + sm[(2 * j + 1) * N + 2 * i] + sm[(2 * j + 1) * N + 2 * i + 1]) / 4.0;
        }
    }
    // Edge directions (Sobel), 8 of them, pooled in 4 × 4 zones with soft borders.
    for y in 1..N - 1 {
        for x in 1..N - 1 {
            let p = |dx: isize, dy: isize| sm[(y as isize + dy) as usize * N + (x as isize + dx) as usize];
            let gx = (p(1, -1) + 2.0 * p(1, 0) + p(1, 1)) - (p(-1, -1) + 2.0 * p(-1, 0) + p(-1, 1));
            let gy = (p(-1, 1) + 2.0 * p(0, 1) + p(1, 1)) - (p(-1, -1) + 2.0 * p(0, -1) + p(1, -1));
            let m = (gx * gx + gy * gy).sqrt();
            if m < 1e-4 {
                continue;
            }
            let a = gy.atan2(gx).rem_euclid(std::f32::consts::TAU) / (std::f32::consts::TAU / 8.0);
            let b0 = a.floor() as usize % 8;
            let fb = a - a.floor();
            let zx = (x as f32 + 0.5) / 8.0 - 0.5;
            let zy = (y as f32 + 0.5) / 8.0 - 0.5;
            let (zx0, zy0) = (zx.floor(), zy.floor());
            let (fx, fy) = (zx - zx0, zy - zy0);
            for (ddx, wx) in [(0.0, 1.0 - fx), (1.0, fx)] {
                for (ddy, wy) in [(0.0, 1.0 - fy), (1.0, fy)] {
                    let (cx, cy) = (zx0 + ddx, zy0 + ddy);
                    if !(0.0..4.0).contains(&cx) || !(0.0..4.0).contains(&cy) {
                        continue;
                    }
                    let z = (cy as usize * 4 + cx as usize) * 8;
                    f.dir[z + b0] += m * wx * wy * (1.0 - fb);
                    f.dir[z + (b0 + 1) % 8] += m * wx * wy * fb;
                }
            }
        }
    }
    for v in f.dir.iter_mut() {
        *v = v.sqrt();
    }
    let norm = |v: &mut [f32]| {
        let n = v.iter().map(|x| x * x).sum::<f32>().sqrt();
        if n > 1e-6 {
            for x in v.iter_mut() {
                *x /= n;
            }
        }
    };
    norm(&mut f.img);
    norm(&mut f.dir);
    f.holes = holes(g, b);
    f
}

/// How many closed holes the sign's ink has (up to 3), small specks of paper left out.
fn holes(g: &Gray, b: Bx) -> u8 {
    let (x0, y0) = (b.x0.floor().max(0.0) as usize, b.y0.floor().max(0.0) as usize);
    let (x1, y1) = ((b.x1.ceil() as usize).min(g.w), (b.y1.ceil() as usize).min(g.h));
    if x1 <= x0 + 2 || y1 <= y0 + 2 {
        return 0;
    }
    let (w, h) = (x1 - x0 + 2, y1 - y0 + 2);
    let ink = |x: usize, y: usize| x >= 1 && y >= 1 && x - 1 + x0 < x1 && y - 1 + y0 < y1 && g.at(x - 1 + x0, y - 1 + y0) >= INK;
    let mut seen = vec![false; w * h];
    let flood = |sx: usize, sy: usize, seen: &mut Vec<bool>| -> usize {
        let mut st = vec![(sx, sy)];
        seen[sy * w + sx] = true;
        let mut n = 0;
        while let Some((x, y)) = st.pop() {
            n += 1;
            for (dx, dy) in [(1isize, 0isize), (-1, 0), (0, 1), (0, -1)] {
                let (nx, ny) = (x as isize + dx, y as isize + dy);
                if nx < 0 || ny < 0 || nx >= w as isize || ny >= h as isize {
                    continue;
                }
                let (nx, ny) = (nx as usize, ny as usize);
                if !seen[ny * w + nx] && !ink(nx, ny) {
                    seen[ny * w + nx] = true;
                    st.push((nx, ny));
                }
            }
        }
        n
    };
    flood(0, 0, &mut seen);
    let least = ((b.w() * b.h()) * 0.004).max(1.0) as usize;
    let mut n = 0u8;
    for y in 0..h {
        for x in 0..w {
            if !seen[y * w + x] && !ink(x, y) {
                let size = flood(x, y, &mut seen);
                if size >= least {
                    n += 1;
                }
            }
        }
    }
    n.min(3)
}

/// (None once it is past `limit`: a template farther than the best one so far is left early.)
fn feat_distance(a: &Feat, b: &Feat, limit: f32) -> Option<f32> {
    let da = a.aspect - b.aspect;
    let mut total = 0.25 * da * da + 0.08 * (a.holes as f32 - b.holes as f32).abs();
    for (x, y) in a.img.chunks_exact(64).zip(b.img.chunks_exact(64)).chain(a.dir.chunks_exact(64).zip(b.dir.chunks_exact(64))) {
        if total >= limit {
            return None;
        }
        // Eight sums side by side (the processor adds them at once).
        let mut acc = [0.0f32; 8];
        for (x, y) in x.chunks_exact(8).zip(y.chunks_exact(8)) {
            for k in 0..8 {
                let t = x[k] - y[k];
                acc[k] += t * t;
            }
        }
        total += acc.iter().sum::<f32>();
    }
    (total < limit).then_some(total)
}

// ---------------------------------------------------------------------------------------------
// The signs known

/// What a sign is, for the formula's structure.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum K {
    Digit,
    Lower,
    Upper,
    Greek,
    GreekUp,
    /// Binary operators (+, ×, ±…), centred on the math axis.
    Bin,
    /// Relations (=, <, →, ∈…), centred on the math axis.
    Rel,
    Open,
    Close,
    /// | and ‖, opening or closing.
    Fence,
    /// . , ; ! ?
    Punct,
    Prime,
    /// Other symbols (∞, ∂, ∇, %…).
    Ord,
    /// ∑, ∏, ∫…
    Big,
    Root,
    /// A horizontal bar: minus, fraction bar, overline.
    Minus,
    /// Small signs that go over others (^ over a, ~ over n).
    Accent,
}

#[derive(Clone, Debug)]
pub(crate) struct Class {
    pub ch: char,
    pub tex: String,
    pub kind: K,
    /// Added to the distance: rare signs must look more alike to win.
    pub prior: f32,
}

/// Every sign the reader knows.
pub(crate) fn classes() -> &'static [Class] {
    static TABLE: std::sync::OnceLock<Vec<Class>> = std::sync::OnceLock::new();
    TABLE.get_or_init(|| {
        let mut v = vec![];
        let mut add = |ch: char, tex: &str, kind: K, prior: f32| v.push(Class { ch, tex: tex.to_string(), kind, prior });
        for c in '0'..='9' {
            add(c, &c.to_string(), K::Digit, 0.0);
        }
        for c in 'a'..='z' {
            add(c, &c.to_string(), K::Lower, 0.0);
        }
        for c in 'A'..='Z' {
            add(c, &c.to_string(), K::Upper, 0.01);
        }
        for (c, t, p) in [
            ('α', "\\alpha", 0.02),
            ('β', "\\beta", 0.02),
            ('γ', "\\gamma", 0.03),
            ('δ', "\\delta", 0.03),
            ('ϵ', "\\epsilon", 0.05),
            ('ε', "\\varepsilon", 0.05),
            ('ζ', "\\zeta", 0.06),
            ('η', "\\eta", 0.05),
            ('θ', "\\theta", 0.02),
            ('κ', "\\kappa", 0.07),
            ('λ', "\\lambda", 0.02),
            ('μ', "\\mu", 0.03),
            ('ν', "\\nu", 0.08),
            ('ξ', "\\xi", 0.06),
            ('π', "\\pi", 0.01),
            ('ρ', "\\rho", 0.05),
            ('σ', "\\sigma", 0.03),
            ('τ', "\\tau", 0.05),
            ('φ', "\\varphi", 0.04),
            ('ϕ', "\\phi", 0.04),
            ('χ', "\\chi", 0.07),
            ('ψ', "\\psi", 0.05),
            ('ω', "\\omega", 0.03),
        ] {
            add(c, t, K::Greek, p);
        }
        for (c, t, p) in [('Γ', "\\Gamma", 0.04), ('Δ', "\\Delta", 0.02), ('Θ', "\\Theta", 0.04), ('Λ', "\\Lambda", 0.05), ('Ξ', "\\Xi", 0.08), ('Π', "\\Pi", 0.04), ('Σ', "\\Sigma", 0.04), ('Φ', "\\Phi", 0.04), ('Ψ', "\\Psi", 0.05), ('Ω', "\\Omega", 0.03)] {
            add(c, t, K::GreekUp, p);
        }
        for (c, t, p) in [('+', "+", 0.0), ('×', "\\times", 0.02), ('÷', "\\div", 0.03), ('±', "\\pm", 0.02), ('∓', "\\mp", 0.06), ('∗', "\\ast", 0.08), ('∘', "\\circ", 0.08), ('∪', "\\cup", 0.06), ('∩', "\\cap", 0.06), ('∧', "\\wedge", 0.08), ('∨', "\\vee", 0.08), ('⊕', "\\oplus", 0.08), ('⊗', "\\otimes", 0.08)] {
            add(c, t, K::Bin, p);
        }
        for (c, t, p) in [
            ('=', "=", 0.0),
            ('≠', "\\neq", 0.02),
            ('<', "<", 0.01),
            ('>', ">", 0.01),
            ('≤', "\\leq", 0.02),
            ('≥', "\\geq", 0.02),
            ('≈', "\\approx", 0.03),
            ('≡', "\\equiv", 0.04),
            ('∼', "\\sim", 0.05),
            ('∝', "\\propto", 0.08),
            ('→', "\\to", 0.01),
            ('←', "\\leftarrow", 0.06),
            ('↔', "\\leftrightarrow", 0.08),
            ('⇒', "\\Rightarrow", 0.04),
            ('⇔', "\\Leftrightarrow", 0.05),
            ('∈', "\\in", 0.03),
            ('∉', "\\notin", 0.06),
            ('⊂', "\\subset", 0.05),
            ('⊆', "\\subseteq", 0.06),
            ('⊃', "\\supset", 0.07),
            ('⊥', "\\perp", 0.08),
            ('∥', "\\parallel", 0.08),
            (':', ":", 0.02),
        ] {
            add(c, t, K::Rel, p);
        }
        for (c, t, k, p) in [('(', "(", K::Open, 0.0), (')', ")", K::Close, 0.0), ('[', "[", K::Open, 0.01), (']', "]", K::Close, 0.01), ('{', "\\{", K::Open, 0.02), ('}', "\\}", K::Close, 0.02), ('⟨', "\\langle", K::Open, 0.06), ('⟩', "\\rangle", K::Close, 0.06), ('⌊', "\\lfloor", K::Open, 0.08), ('⌋', "\\rfloor", K::Close, 0.08), ('⌈', "\\lceil", K::Open, 0.08), ('⌉', "\\rceil", K::Close, 0.08), ('|', "|", K::Fence, 0.01), ('‖', "\\|", K::Fence, 0.06)] {
            add(c, t, k, p);
        }
        for (c, t, p) in [(',', ",", 0.0), ('.', ".", 0.0), (';', ";", 0.02), ('!', "!", 0.02), ('?', "?", 0.06)] {
            add(c, t, K::Punct, p);
        }
        add('′', "'", K::Prime, 0.02);
        // Two or three primes close enough to touch.
        add('″', "''", K::Prime, 0.05);
        add('‴', "'''", K::Prime, 0.08);
        for (c, t, p) in [('∞', "\\infty", 0.01), ('∂', "\\partial", 0.01), ('∇', "\\nabla", 0.03), ('∀', "\\forall", 0.05), ('∃', "\\exists", 0.05), ('∅', "\\emptyset", 0.06), ('ℓ', "\\ell", 0.06), ('ℏ', "\\hbar", 0.07), ('%', "\\%", 0.03), ('/', "/", 0.01), ('°', "^{\\circ}", 0.06), ('∠', "\\angle", 0.08), ('¬', "\\neg", 0.08), ('ℝ', "\\mathbb{R}", 0.04), ('ℕ', "\\mathbb{N}", 0.05), ('ℤ', "\\mathbb{Z}", 0.05), ('ℚ', "\\mathbb{Q}", 0.06), ('ℂ', "\\mathbb{C}", 0.06)] {
            add(c, t, K::Ord, p);
        }
        for (c, t, p) in [('∑', "\\sum", 0.0), ('∏', "\\prod", 0.02), ('∫', "\\int", 0.0), ('∬', "\\iint", 0.03), ('∭', "\\iiint", 0.05), ('∮', "\\oint", 0.03), ('⋃', "\\bigcup", 0.06), ('⋂', "\\bigcap", 0.06)] {
            add(c, t, K::Big, p);
        }
        add('√', "\\sqrt", K::Root, 0.0);
        add('−', "-", K::Minus, 0.0);
        add('^', "\\hat", K::Accent, 0.06);
        add('~', "\\tilde", K::Accent, 0.08);
        v
    })
}

/// The class of a character, if the reader knows it.
pub(crate) fn class_of(c: char) -> Option<usize> {
    classes().iter().position(|k| k.ch == c)
}

/// A sign drawn from a font, to compare with.
struct Tmpl {
    class: u16,
    upright: bool,
    parts: u8,
    f: Feat,
}

/// The signs to compare with, and each sign's height above and below the baseline (em).
pub(crate) struct Templates {
    list: Vec<Tmpl>,
    /// (ink above the baseline, ink below it) in em, per class; (0, 0) when unknown.
    pub metrics: Vec<(f32, f32)>,
    /// Height of the math axis (the middle of + and of fraction bars) above the baseline, em.
    pub axis: f32,
}

static CACHE: Mutex<Option<(String, Arc<Templates>)>> = Mutex::new(None);

/// The signs to compare with, drawn once (and kept) from these fonts.
pub(crate) fn templates(faces: &[FaceInfo], family: &str) -> Arc<Templates> {
    let key = format!("{family}|{}", faces.len());
    if let Some((k, t)) = CACHE.lock().ok().and_then(|c| c.clone()) {
        if k == key {
            return t;
        }
    }
    // Drawn on several threads at once (each its own fonts), the signs shared out among them.
    let parts = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1).clamp(1, 8);
    let done: Vec<(Vec<Tmpl>, Vec<Vec<(f32, f32)>>)> = std::thread::scope(|s| {
        let work: Vec<_> = (0..parts)
            .map(|part| {
                s.spawn(move || {
                    let mut db = FontDb::new();
                    db.set_faces(faces.to_vec());
                    build_templates(&db, family, part, parts)
                })
            })
            .collect();
        work.into_iter().filter_map(|h| h.join().ok()).collect()
    });
    let mut list = vec![];
    let mut ext: Vec<Vec<(f32, f32)>> = vec![vec![]; classes().len()];
    for (l, e) in done {
        list.extend(l);
        for (all, mine) in ext.iter_mut().zip(e) {
            all.extend(mine);
        }
    }
    let t = Arc::new(finish_templates(list, ext));
    if let Ok(mut c) = CACHE.lock() {
        *c = Some((key, t.clone()));
    }
    t
}

/// A path's ink as coverage (0 … 1), `scale` pixels per unit, with a margin of 3 pixels.
fn raster(path: &tiny_skia::Path, scale: f32, rule: tiny_skia::FillRule) -> Option<Gray> {
    let b = path.bounds();
    let (w, h) = ((b.width() * scale).ceil() as usize + 6, (b.height() * scale).ceil() as usize + 6);
    if w > 2000 || h > 2000 {
        return None;
    }
    let mut pm = tiny_skia::Pixmap::new(w as u32, h as u32)?;
    let tr = tiny_skia::Transform::from_row(scale, 0.0, 0.0, scale, 3.0 - b.left() * scale, 3.0 - b.top() * scale);
    let mut paint = tiny_skia::Paint { anti_alias: true, ..Default::default() };
    paint.set_color_rgba8(0, 0, 0, 255);
    pm.fill_path(path, &paint, rule, tr, None);
    Some(Gray { w, h, v: pm.pixels().iter().map(|p| p.alpha() as f32 / 255.0).collect() })
}

/// The pieces of a drawn sign (specks left out) and its features (all its ink together).
fn drawn_features(cov: &Gray) -> Option<(Feat, u8)> {
    let mask: Vec<bool> = cov.v.iter().map(|v| *v >= INK).collect();
    let (comps, label) = components(&mask, cov.w, cov.h);
    let big = comps.iter().map(|c| c.bx.w().max(c.bx.h())).fold(0.0f32, f32::max);
    let ids: Vec<usize> = (0..comps.len()).filter(|&i| comps[i].bx.w().max(comps[i].bx.h()) >= (big * 0.06).max(1.0) && comps[i].px.len() >= 2).collect();
    if ids.is_empty() {
        return None;
    }
    let (g, b) = cut_out(cov, &label, &comps, &ids);
    Some((features(&g, b), ids.len().min(4) as u8))
}

/// The drawings of the signs whose class is `part` modulo `parts` (with the grown delimiters
/// in part 0), and the signs' extents above and below the baseline.
fn build_templates(db: &FontDb, family: &str, part: usize, parts: usize) -> (Vec<Tmpl>, Vec<Vec<(f32, f32)>>) {
    let table = classes();
    let mut list = vec![];
    let mut ext: Vec<Vec<(f32, f32)>> = vec![vec![]; table.len()];
    // The faces: the formulas' family as the Math mode sets it (missing signs from the fonts it
    // falls back on), then other common serif, math and sans families of this computer.
    struct Face {
        fd: Arc<FontData>,
        italic: bool,
        own: bool,
    }
    let mut faces: Vec<Face> = vec![];
    let mut seen: HashSet<usize> = HashSet::new();
    let mut add = |fam: &str, styles: &[(&str, bool)], own: bool, faces: &mut Vec<Face>| {
        if !db.has_family(fam) {
            return false;
        }
        for (st, italic) in styles {
            if let Some(fd) = db.face(fam, st) {
                if seen.insert(fd.id) {
                    faces.push(Face { fd, italic: *italic, own });
                }
            }
        }
        true
    };
    let all = [("Regular", false), ("Italic", true), ("Bold", false), ("Bold Italic", true)];
    let two = [("Regular", false), ("Italic", true)];
    add(family, &all, true, &mut faces);
    let mut serif = 0;
    for f in ["Times New Roman", "Latin Modern Roman", "CMU Serif", "STIX Two Text", "Cambria", "Palatino", "Georgia", "DejaVu Serif", "Noto Serif", "Liberation Serif", "Times"] {
        if serif < 3 && f != family && add(f, &two, false, &mut faces) {
            serif += 1;
        }
    }
    for f in ["STIX Two Math", "Latin Modern Math", "Cambria Math", "Noto Sans Math", "DejaVu Math TeX Gyre"] {
        if add(f, &[("Regular", false)], false, &mut faces) {
            break;
        }
    }
    for f in ["Helvetica Neue", "Arial", "Roboto", "Noto Sans", "DejaVu Sans", "Liberation Sans", "Helvetica"] {
        if add(f, &two, false, &mut faces) {
            break;
        }
    }
    let has_own = faces.iter().any(|f| f.own);
    let ink_height = |fd: &FontData, c: char| -> f32 { fd.shape(&c.to_string()).first().and_then(|g| fd.glyph_path(g.gid)).map(|p| p.bounds().height()).unwrap_or(0.0) };
    for face in &faces {
        // Old-style figures (a 0 as small as an o) are no digits a formula sets.
        let old_style = !face.own && ink_height(&face.fd, '0') < 1.15 * ink_height(&face.fd, 'o');
        for (ci, class) in table.iter().enumerate() {
            let letter = matches!(class.kind, K::Lower | K::Upper | K::Greek | K::GreekUp);
            // Italic faces draw only letters (digits and signs are upright in formulas).
            if ci % parts != part || (face.italic && !letter) || (old_style && class.kind == K::Digit) {
                continue;
            }
            if class.kind == K::Minus {
                continue;
            }
            let fd = if face.fd.has_char(class.ch) {
                face.fd.clone()
            } else if face.own && !face.italic {
                match db.fallback_for(class.ch) {
                    Some(f) => f,
                    None => continue,
                }
            } else {
                continue;
            };
            let s = class.ch.to_string();
            let Some(gid) = fd.shape(&s).first().map(|g| g.gid).filter(|g| *g != 0) else { continue };
            let Some(path) = fd.glyph_path(gid) else { continue };
            let b = path.bounds();
            if b.width() <= 0.0 || b.height() <= 0.0 {
                continue;
            }
            if face.own || !has_own {
                ext[ci].push((-b.top(), b.bottom()));
            }
            for scale in [64.0f32, 20.0] {
                if let Some(mut cov) = raster(&path, scale, tiny_skia::FillRule::Winding) {
                    if let Some((f, parts)) = drawn_features(&cov) {
                        list.push(Tmpl { class: ci as u16, upright: !face.italic, parts, f });
                    }
                    // An italic f leans over the next sign and touches it («f(»): also as it
                    // is when cut from it, the end of its hook gone.
                    if face.italic && class.ch == 'f' {
                        for keep in [0.8f32, 0.68] {
                            let cut = 3 + ((cov.w - 6) as f32 * keep) as usize;
                            for y in 0..cov.h {
                                for x in cut..cov.w {
                                    cov.v[y * cov.w + x] = 0.0;
                                }
                            }
                            if let Some((f, parts)) = drawn_features(&cov) {
                                list.push(Tmpl { class: ci as u16, upright: false, parts, f });
                            }
                        }
                    }
                }
            }
        }
    }
    // The classic look of typeset math (most formulas in pictures have it): its letters, signs,
    // big operators and delimiters of each size.
    for s in classic_signs().iter().filter(|_| knob("CLASSIC", 1.0) > 0.5) {
        let Some(ci) = class_of(s.ch) else { continue };
        if ci % parts != part || table[ci].kind == K::Minus {
            continue;
        }
        for scale in [64.0f32, 20.0] {
            let Some(mut cov) = raster(&s.path, scale, tiny_skia::FillRule::Winding) else { continue };
            if let Some((f, parts)) = drawn_features(&cov) {
                list.push(Tmpl { class: ci as u16, upright: !s.italic, parts, f });
            }
            if s.italic && s.ch == 'f' {
                for keep in [0.8f32, 0.68] {
                    let cut = 3 + ((cov.w - 6) as f32 * keep) as usize;
                    for y in 0..cov.h {
                        for x in cut..cov.w {
                            cov.v[y * cov.w + x] = 0.0;
                        }
                    }
                    if let Some((f, parts)) = drawn_features(&cov) {
                        list.push(Tmpl { class: ci as u16, upright: false, parts, f });
                    }
                }
            }
        }
    }
    // Delimiters as the Math mode draws them when they grow.
    let formula_path = |src: &str| -> Option<tiny_skia::Path> {
        let mut f = crate::mathobj::Formula::new(src, 20.0, db);
        f.family = family.to_string();
        let b = f.build(db);
        if b.error.is_some() {
            return None;
        }
        crate::render::to_skia_path(&b.path)
    };
    let delims: [(&str, char); 14] = [("(", '('), (")", ')'), ("[", '['), ("]", ']'), ("\\{", '{'), ("\\}", '}'), ("|", '|'), ("\\|", '‖'), ("\\langle", '⟨'), ("\\rangle", '⟩'), ("\\lfloor", '⌊'), ("\\rfloor", '⌋'), ("\\lceil", '⌈'), ("\\rceil", '⌉')];
    for (d, ch) in delims {
        let Some(ci) = class_of(ch).filter(|_| part == 0) else { continue };
        let open = matches!(table[ci].kind, K::Open | K::Fence);
        let mut sources: Vec<String> = ["\\big", "\\Big", "\\bigg", "\\Bigg"].iter().map(|s| format!("{s}{d}")).collect();
        let tall = "\\vphantom{\\begin{matrix}a\\\\b\\\\c\\\\d\\end{matrix}}";
        sources.push(if open { format!("\\left{d} {tall} \\right.") } else { format!("\\left. {tall} \\right{d}") });
        for src in sources {
            if let Some(path) = formula_path(&src) {
                if let Some(cov) = raster(&path, 3.0, tiny_skia::FillRule::EvenOdd) {
                    if let Some((f, parts)) = drawn_features(&cov) {
                        list.push(Tmpl { class: ci as u16, upright: true, parts, f });
                    }
                }
            }
        }
    }
    (list, ext)
}

// ---------------------------------------------------------------------------------------------
// The classic look of typeset math

/// Signs as most typeset formulas draw them (web pages, papers, textbooks: thin serifs, the
/// curly math italic, the big operators and delimiters of each size): outlines taken from Latin
/// Modern Math (GUST Font License: assets/mathocr/GUST-FONT-LICENSE.txt), only the signs the
/// reader knows, packed. Used only to recognize signs, never to draw a formula.
static CLASSIC_LOOK: &[u8] = include_bytes!("../assets/mathocr/latin-modern-math-signs.bin");

/// A sign in the classic look: its class's character, italic or upright, its size (0 the text
/// size; 1, 2… the larger ones of big operators, roots and delimiters) and its outline (em, y
/// down).
pub(crate) struct ClassicSign {
    pub ch: char,
    pub italic: bool,
    pub size: u8,
    pub path: tiny_skia::Path,
}

/// The signs in the classic look, unpacked once.
pub(crate) fn classic_signs() -> &'static [ClassicSign] {
    static SIGNS: std::sync::OnceLock<Vec<ClassicSign>> = std::sync::OnceLock::new();
    SIGNS.get_or_init(|| unpack_signs(CLASSIC_LOOK).unwrap_or_default())
}

/// The packed outlines: zlib of a text line (what they are, where they come from) ended by 0,
/// then the units per em (u16), the number of signs (u32) and each sign: its character (u32),
/// italic (u8), size (u8), its number of steps (u16) and each step (u8: 0 move, 1 line, 2 quad,
/// 3 cubic, 4 close) with its points (i16 pairs, font units, y up). Little-endian.
fn unpack_signs(packed: &[u8]) -> Option<Vec<ClassicSign>> {
    let data = miniz_oxide::inflate::decompress_to_vec_zlib(packed).ok()?;
    let mut at = data.iter().position(|b| *b == 0)? + 1;
    let mut take = |n: usize| -> Option<&[u8]> {
        let s = data.get(at..at + n)?;
        at += n;
        Some(s)
    };
    let upem = u16::from_le_bytes(take(2)?.try_into().ok()?) as f32;
    let count = u32::from_le_bytes(take(4)?.try_into().ok()?) as usize;
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        let ch = char::from_u32(u32::from_le_bytes(take(4)?.try_into().ok()?))?;
        let italic = take(1)?[0] != 0;
        let size = take(1)?[0];
        let steps = u16::from_le_bytes(take(2)?.try_into().ok()?) as usize;
        let mut pb = tiny_skia::PathBuilder::new();
        for _ in 0..steps {
            let tag = take(1)?[0];
            let n = match tag {
                0 | 1 => 1,
                2 => 2,
                3 => 3,
                _ => 0,
            };
            let mut p = [0.0f32; 6];
            for k in 0..n * 2 {
                let v = i16::from_le_bytes(take(2)?.try_into().ok()?) as f32 / upem;
                p[k] = if k % 2 == 1 { -v } else { v };
            }
            match tag {
                0 => pb.move_to(p[0], p[1]),
                1 => pb.line_to(p[0], p[1]),
                2 => pb.quad_to(p[0], p[1], p[2], p[3]),
                3 => pb.cubic_to(p[0], p[1], p[2], p[3], p[4], p[5]),
                _ => pb.close(),
            }
        }
        if let Some(path) = pb.finish() {
            out.push(ClassicSign { ch, italic, size, path });
        }
    }
    Some(out)
}

/// The templates from all the drawings: each sign's usual extents, and the math axis.
fn finish_templates(list: Vec<Tmpl>, ext: Vec<Vec<(f32, f32)>>) -> Templates {
    let metrics: Vec<(f32, f32)> = ext
        .iter()
        .map(|v| {
            if v.is_empty() {
                return (0.0, 0.0);
            }
            let mut a: Vec<f32> = v.iter().map(|e| e.0).collect();
            let mut b: Vec<f32> = v.iter().map(|e| e.1).collect();
            a.sort_by(f32::total_cmp);
            b.sort_by(f32::total_cmp);
            (a[a.len() / 2], b[b.len() / 2])
        })
        .collect();
    let axis = class_of('+').map(|i| metrics[i]).filter(|m| m.0 > 0.2).map(|m| (m.0 - m.1) / 2.0).unwrap_or(0.25).clamp(0.18, 0.4);
    Templates { list, metrics, axis }
}

impl Templates {
    /// The nearest classes for a sign of `parts` pieces (one per class, nearest first), with
    /// whether the nearest drawing of each was upright; `keep` limits the classes.
    pub(crate) fn classify(&self, f: &Feat, parts: u8, keep: &dyn Fn(usize) -> bool) -> Vec<(usize, f32, bool)> {
        let table = classes();
        let mut best: Vec<(f32, bool)> = vec![(f32::INFINITY, true); table.len()];
        for t in &self.list {
            if t.parts != parts.min(4) {
                continue;
            }
            let c = t.class as usize;
            if (t.f.aspect - f.aspect).abs() > 1.3 || !keep(c) {
                continue;
            }
            if let Some(d) = feat_distance(f, &t.f, best[c].0) {
                best[c] = (d, t.upright);
            }
        }
        let mut out: Vec<(usize, f32, bool)> = best.iter().enumerate().filter(|(_, b)| b.0.is_finite()).map(|(c, b)| (c, b.0 + table[c].prior, b.1)).collect();
        out.sort_by(|a, b| a.1.total_cmp(&b.1));
        out.truncate(8);
        out
    }

    /// Ink height of a class in em (0 when unknown).
    fn height(&self, c: usize) -> f32 {
        let m = self.metrics[c];
        m.0 + m.1
    }
}

// ---------------------------------------------------------------------------------------------
// Signs from the pieces

/// A sign read in the picture.
#[derive(Clone, Debug)]
pub(crate) struct Sign {
    pub bx: Bx,
    pub class: usize,
    /// How far it is from the nearest drawn sign (lower: surer).
    pub dist: f32,
    /// The candidates, nearest first (the chosen one included).
    pub alts: Vec<(usize, f32, bool)>,
    pub upright: bool,
    /// A root sign drawn with its roof: where the roof starts (x).
    pub roof: Option<f32>,
}

/// The ink of the picture, straightened, as signs; and a typical letter size (pixels per em).
pub(crate) struct Page {
    pub signs: Vec<Sign>,
    pub em: f32,
}

/// Whether a piece is a filled horizontal bar: its height hardly more than its stroke (soft
/// rows above and below it allowed; a long thin one may waver by a row in a photo, a flat one
/// may have a speck of the photo's noise on its edge).
pub(crate) fn is_bar(c: &Comp) -> bool {
    let (w, h) = (c.bx.w(), c.bx.h());
    let stroke = c.px.len() as f32 / w.max(1.0);
    w >= 2.4 * h && w >= 4.0 && (h <= 1.35 * stroke + 0.8 || (w >= 12.0 * h && h <= stroke + 2.0) || (w >= 5.0 * h && h <= 1.35 * stroke + 1.6))
}

/// A flat piece with a head at one end, too small to stand out of the bar (small type: the arrow
/// of a vector): its end heavier with ink, column by column, than the rest along it. → or ←.
fn arrow_head(ink: &Gray, c: &Comp) -> Option<char> {
    let (x0, bw) = (c.bx.x0 as usize, c.bx.w() as usize);
    if bw < 10 {
        return None;
    }
    let mut cols = vec![0.0f32; bw];
    for &p in &c.px {
        cols[p as usize % ink.w - x0] += ink.v[p as usize];
    }
    let mut mid: Vec<f32> = cols[bw / 4..bw - bw / 4].to_vec();
    mid.sort_by(f32::total_cmp);
    let m = mid[mid.len() / 2].max(0.5);
    // Each end's second heaviest column (one speck of noise is no head).
    let end = |r: std::ops::Range<usize>| {
        let mut v: Vec<f32> = cols[r].to_vec();
        v.sort_by(|a, b| b.total_cmp(a));
        v.get(1).copied().unwrap_or(0.0) / m
    };
    let (left, right) = (end(0..bw * 3 / 10), end(bw - bw * 3 / 10..bw));
    let head = knob("HEAD", 1.6);
    match (left >= head, right >= head) {
        (false, true) if left < 1.25 => Some('→'),
        (true, false) if right < 1.25 => Some('←'),
        _ => None,
    }
}

/// Where a root sign's roof starts, when the piece is a root drawn with its roof (√ and a bar
/// to the right along its top, nothing under the bar).
fn roof_of(c: &Comp, w: usize) -> Option<f32> {
    roof_fit(c, w).map(|r| r.0)
}

/// A root sign drawn with its roof: where the roof starts (x), its slope (rows per column: a
/// picture a little askew tilts it) and its length.
fn roof_fit(c: &Comp, w: usize) -> Option<(f32, f32, f32)> {
    let (x0, y0) = (c.bx.x0 as usize, c.bx.y0 as usize);
    let (bw, bh) = (c.bx.w() as usize, c.bx.h() as usize);
    if bw < 6 || bh < 6 {
        return None;
    }
    let mut top = vec![usize::MAX; bw];
    let mut bottom = vec![0usize; bw];
    for &p in &c.px {
        let (x, y) = (p as usize % w - x0, p as usize / w - y0);
        top[x] = top[x].min(y);
        bottom[x] = bottom[x].max(y);
    }
    let band = ((bh as f32 * 0.14).ceil() as usize).max(2);
    // Roof columns: ink only in the top band.
    let roof = |x: usize| top[x] != usize::MAX && top[x] <= band && bottom[x] <= band + 1;
    let mut xv = bw;
    while xv > 0 && roof(xv - 1) {
        xv -= 1;
    }
    if bw - xv < bw / 4 || xv < 3 || bw - xv < 4 {
        return None;
    }
    // The roof is straight and even (not the curl at the top of an integral) past where the
    // stroke joins it: its top close to a line, nearly level, its thickness even.
    let xs: Vec<usize> = ((xv + (bw - xv) * 3 / 10).max(xv + 1)..(bw - 1)).collect();
    if xs.len() < 2 {
        return None;
    }
    let n = xs.len() as f32;
    let (mx, my) = (xs.iter().map(|&x| x as f32).sum::<f32>() / n, xs.iter().map(|&x| top[x] as f32).sum::<f32>() / n);
    let sxx: f32 = xs.iter().map(|&x| (x as f32 - mx).powi(2)).sum();
    let slope = if sxx > 0.0 { xs.iter().map(|&x| (x as f32 - mx) * (top[x] as f32 - my)).sum::<f32>() / sxx } else { 0.0 };
    let off: Vec<f32> = xs.iter().map(|&x| top[x] as f32 - my - slope * (x as f32 - mx)).collect();
    let off_spread = off.iter().copied().fold(f32::MIN, f32::max) - off.iter().copied().fold(f32::MAX, f32::min);
    let thick: Vec<usize> = xs.iter().map(|&x| bottom[x] - top[x]).collect();
    let slack = 1 + bh / 40;
    if slope.abs() > 0.08 || off_spread > slack as f32 + 0.5 || thick.iter().max().unwrap_or(&0) - thick.iter().min().unwrap_or(&0) > slack {
        return None;
    }
    // The tick: the leftmost columns have ink low, not in the top band.
    let left: Vec<usize> = (0..(xv / 4).max(1)).filter(|&x| top[x] != usize::MAX).collect();
    if left.is_empty() || left.iter().any(|&x| top[x] <= band) || left.iter().all(|&x| bottom[x] < bh / 3) {
        return None;
    }
    // The foot reaches the bottom, right of the tick.
    let foot: Vec<usize> = (0..xv).filter(|&x| top[x] != usize::MAX && bottom[x] + 2 >= bh).collect();
    if foot.is_empty() || foot[0] < xv / 6 {
        return None;
    }
    // The stroke up to the roof: the columns just left of it reach the top.
    if !(xv.saturating_sub(3)..xv).any(|x| top[x] <= band) {
        return None;
    }
    Some((c.bx.x0 + xv as f32, slope, (bw - xv) as f32))
}

/// Some pixels' ink cut out of the picture, with the soft edge beside them that no piece holds:
/// that picture, their box in it and their box in the page.
fn cut_pixels(ink: &Gray, label: &[u32], px: &[u32]) -> (Gray, Bx, Bx) {
    let w = ink.w;
    let (mut x0, mut y0, mut x1, mut y1) = (usize::MAX, usize::MAX, 0usize, 0usize);
    for &p in px {
        let (x, y) = (p as usize % w, p as usize / w);
        (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
    }
    let (cw, ch) = (x1 - x0 + 3, y1 - y0 + 3);
    let mut g = Gray::new(cw, ch);
    let mut own = vec![false; cw * ch];
    for &p in px {
        let i = (p as usize / w - y0 + 1) * cw + p as usize % w - x0 + 1;
        own[i] = true;
        g.v[i] = ink.v[p as usize];
    }
    for y in 0..ch {
        for x in 0..cw {
            let (gx, gy) = ((x0 + x) as isize - 1, (y0 + y) as isize - 1);
            if own[y * cw + x] || gx < 0 || gy < 0 || gx >= w as isize || gy >= ink.h as isize {
                continue;
            }
            let i = gy as usize * w + gx as usize;
            if label[i] == 0 && (y.saturating_sub(1)..(y + 2).min(ch)).any(|yy| (x.saturating_sub(1)..(x + 2).min(cw)).any(|xx| own[yy * cw + xx])) {
                g.v[y * cw + x] = ink.v[i];
            }
        }
    }
    let inner = Bx { x0: 1.0, y0: 1.0, x1: (x1 - x0 + 2) as f32, y1: (y1 - y0 + 2) as f32 };
    (g, inner, Bx { x0: x0 as f32, y0: y0 as f32, x1: x1 as f32 + 1.0, y1: y1 as f32 + 1.0 })
}

/// Signs that touch (italic letters as «mx» or «dx», «f(»): the piece cut where a straight or
/// slanted cut crosses the least ink, its parts cut again (up to four); the parts when they read
/// clearly better than the whole (`whole`: its distance), else None.
/// (`budget`: how many more parts may be read while cutting, for the whole picture: a picture
/// with many blobs, a photo's or a drawing's, would take minutes.)
fn split(ink: &Gray, label: &[u32], px: &[u32], tm: &Templates, em: f32, whole: f32, depth: u8, budget: &std::cell::Cell<u32>) -> Option<Vec<Sign>> {
    let w = ink.w;
    let (mut x0, mut y0, mut x1, mut y1) = (usize::MAX, usize::MAX, 0usize, 0usize);
    for &p in px {
        let (x, y) = (p as usize % w, p as usize / w);
        (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
    }
    let (cw, ch) = (x1 - x0 + 1, y1 - y0 + 1);
    let (bw, bh) = (cw as f32, ch as f32);
    // (Far larger than a few signs: a curve or a frame, not signs that touch.)
    if depth > 2 || bw < (if depth == 0 { 0.45 } else { 0.75 }) * em || bw < 0.6 * bh || px.len() < 16 || bw > 10.0 * em || bh > 3.0 * em {
        return None;
    }
    let mut m = vec![false; cw * ch];
    for &p in px {
        m[(p as usize / w - y0) * cw + p as usize % w - x0] = true;
    }
    let ink_at = |x: usize, y: usize| if m[y * cw + x] { 1.0f32 } else { 0.0 };
    let (lo, hi) = ((0.18 * bw).max(2.0) as usize, ((0.82 * bw) as usize).min(cw - 1));
    if hi <= lo + 1 {
        return None;
    }
    // The cheapest of some costs (lowest in their neighbourhood), a little apart.
    let cheapest = |costs: &[f32]| -> Vec<usize> {
        let least = costs.iter().copied().fold(f32::INFINITY, f32::min);
        let mut order: Vec<usize> = (0..costs.len()).filter(|&i| costs[i] <= least + 2.5 + bh / 8.0 && (i == 0 || costs[i] <= costs[i - 1]) && (i + 1 == costs.len() || costs[i] <= costs[i + 1])).collect();
        order.sort_by(|a, b| costs[*a].total_cmp(&costs[*b]));
        let mut picked: Vec<usize> = vec![];
        for i in order {
            if picked.len() < 3 && picked.iter().all(|&j| (i as f32 - j as f32).abs() >= 0.08 * em) {
                picked.push(i);
            }
        }
        picked
    };
    // Cuts: where each crosses each row. Straight ones, upright or leaning like italics…
    let mut cuts: Vec<Vec<f32>> = vec![];
    for slant in [0.0f32, 0.22] {
        let at = |xm: f32, y: usize| xm + slant * (bh / 2.0 - y as f32 - 0.5);
        let costs: Vec<f32> = (lo..=hi).map(|x| (0..ch).map(|y| at(x as f32 + 0.5, y)).enumerate().filter(|(_, c)| *c >= 0.0 && (*c as usize) < cw).map(|(y, c)| ink_at(c as usize, y)).sum()).collect();
        for i in cheapest(&costs) {
            cuts.push((0..ch).map(|y| at((lo + i) as f32 + 0.5, y)).collect());
        }
    }
    // …and ones that bend round the signs: the paths through the least ink, the cheapest for
    // each place they end at the bottom and for each place they start at the top (where the
    // signs touch, the cut may go through either).
    for up in [false, true] {
        let row = |y: usize| if up { ch - 1 - y } else { y };
        let mut acc = vec![f32::INFINITY; cw * ch];
        let mut from = vec![0usize; cw * ch];
        for x in lo..=hi {
            acc[x] = ink_at(x, row(0));
        }
        for y in 1..ch {
            for x in lo..=hi {
                let mut b = (f32::INFINITY, x);
                for p in x.saturating_sub(1).max(lo)..=(x + 1).min(hi) {
                    let v = acc[(y - 1) * cw + p] + if p == x { 0.0 } else { 0.05 };
                    if v < b.0 {
                        b = (v, p);
                    }
                }
                acc[y * cw + x] = b.0 + ink_at(x, row(y));
                from[y * cw + x] = b.1;
            }
        }
        let ends: Vec<f32> = (lo..=hi).map(|x| acc[(ch - 1) * cw + x]).collect();
        for i in cheapest(&ends) {
            let mut xs = vec![0.0f32; ch];
            let mut x = lo + i;
            for y in (0..ch).rev() {
                xs[row(y)] = x as f32;
                x = from[y * cw + x];
            }
            cuts.push(xs);
        }
    }
    let any = |_c: usize| true;
    let mut best: Option<(f32, Vec<Sign>)> = None;
    let mut seen: Vec<usize> = vec![];
    for cut in cuts {
        let (mut left, mut right): (Vec<u32>, Vec<u32>) = (vec![], vec![]);
        for &p in px {
            let (x, y) = (p as usize % w - x0, p as usize / w - y0);
            if (x as f32 + 0.5) < cut[y] {
                left.push(p);
            } else {
                right.push(p);
            }
        }
        // The same cut found twice.
        if seen.contains(&left.len()) {
            continue;
        }
        seen.push(left.len());
        let mut parts: Vec<Sign> = vec![];
        for side in [left, right] {
            if side.len() < 6 {
                parts.clear();
                break;
            }
            if budget.get() == 0 {
                return None;
            }
            budget.set(budget.get() - 1);
            let (g, inner, page) = cut_pixels(ink, label, &side);
            // Slivers are no signs (a bar, tall, may be thin: the | of «|x»).
            if page.w() < 0.12 * em && page.h() < 0.6 * em {
                parts.clear();
                break;
            }
            let mut c = tm.classify(&features(&g, inner), 1, &any);
            // A stem with its dot joined to it by grey (small type: the i of «iπ»).
            if c.first().is_some_and(|f| f.1 > 0.15 && "l1I]|′".contains(classes()[f.0].ch)) {
                if let Some(d) = fused_dot(ink, label, &side, tm).filter(|d| d[0].1 < c[0].1 + 0.15) {
                    c = d;
                }
            }
            let Some(&(class, dist, upright)) = c.first() else {
                parts.clear();
                break;
            };
            match if dist > 0.18 { split(ink, label, &side, tm, em, dist, depth + 1, budget) } else { None } {
                Some(more) => parts.extend(more),
                None => parts.push(Sign { bx: page, class, dist, alts: c, upright, roof: None }),
            }
        }
        if parts.len() < 2 {
            continue;
        }
        // Each extra part must earn its place.
        let mean = parts.iter().map(|s| s.dist).sum::<f32>() / parts.len() as f32 + 0.03 * (parts.len() - 1) as f32;
        let worst = parts.iter().map(|s| s.dist).fold(0.0f32, f32::max);
        if worst < 0.4 && best.as_ref().is_none_or(|b| mean < b.0) {
            best = Some((mean, parts));
        }
    }
    best.filter(|b| b.0 < whole - 0.1 && b.0 < 0.6 * whole).map(|b| b.1)
}

/// A big operator whose limits touch it (an integral's upper limit at the end of its hook,
/// small type): the piece's thin joins worn away (`r` pixels from its edge; with `darker`, only
/// its ink at least that dark counts: a dot joined to its stem by grey), the parts that remain,
/// each grown back with the ink nearest to it, the largest first (parts other than the largest
/// that touch each other are one). None when it stays one piece.
fn peel(px: &[u32], w: usize, r: usize, darker: Option<(&Gray, f32)>) -> Option<Vec<Vec<u32>>> {
    let (mut x0, mut y0, mut x1, mut y1) = (usize::MAX, usize::MAX, 0usize, 0usize);
    for &p in px {
        let (x, y) = (p as usize % w, p as usize / w);
        (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
    }
    let (bw, bh) = (x1 - x0 + 1, y1 - y0 + 1);
    let mut m = vec![false; bw * bh];
    for &p in px {
        m[(p as usize / w - y0) * bw + p as usize % w - x0] = true;
    }
    let near = |i: usize| -> Vec<usize> {
        let (x, y) = ((i % bw) as isize, (i / bw) as isize);
        let mut v = Vec::with_capacity(8);
        for dy in -1isize..=1 {
            for dx in -1isize..=1 {
                let (xx, yy) = (x + dx, y + dy);
                if (dx != 0 || dy != 0) && xx >= 0 && yy >= 0 && (xx as usize) < bw && (yy as usize) < bh {
                    v.push(yy as usize * bw + xx as usize);
                }
            }
        }
        v
    };
    let mut e = m.clone();
    if let Some((ink, level)) = darker {
        for &p in px {
            if ink.v[p as usize] < level {
                e[(p as usize / w - y0) * bw + p as usize % w - x0] = false;
            }
        }
    }
    for _ in 0..r {
        let prev = e.clone();
        for i in 0..bw * bh {
            e[i] = prev[i] && near(i).len() == 8 && near(i).iter().all(|&j| prev[j]);
        }
    }
    let (cs, lab) = components(&e, bw, bh);
    if cs.len() < 2 {
        return None;
    }
    // Grown back through the ink, each pixel from the nearest part.
    let mut owner = lab;
    let mut queue: std::collections::VecDeque<usize> = (0..bw * bh).filter(|&i| owner[i] != 0).collect();
    while let Some(i) = queue.pop_front() {
        for j in near(i) {
            if m[j] && owner[j] == 0 {
                owner[j] = owner[i];
                queue.push_back(j);
            }
        }
    }
    let mut size = vec![0usize; cs.len() + 1];
    for &o in &owner {
        size[o as usize] += 1;
    }
    let big = (1..=cs.len()).max_by_key(|&o| size[o]).unwrap_or(1) as u32;
    // The other parts that touch are one (a limit worn into pieces).
    let mut parent: Vec<u32> = (0..=cs.len() as u32).collect();
    fn top(p: &mut [u32], mut i: u32) -> u32 {
        while p[i as usize] != i {
            i = p[i as usize];
        }
        i
    }
    for i in 0..bw * bh {
        if owner[i] == 0 || owner[i] == big {
            continue;
        }
        for j in near(i) {
            if owner[j] != 0 && owner[j] != big && owner[j] != owner[i] {
                let (a, b) = (top(&mut parent, owner[i]), top(&mut parent, owner[j]));
                parent[a as usize] = b;
            }
        }
    }
    let mut parts: std::collections::BTreeMap<u32, Vec<u32>> = std::collections::BTreeMap::new();
    for &p in px {
        let o = owner[(p as usize / w - y0) * bw + p as usize % w - x0];
        if o != 0 {
            let t = if o == big { big } else { top(&mut parent, o) };
            parts.entry(t).or_default().push(p);
        }
    }
    let mut out: Vec<Vec<u32>> = parts.into_values().collect();
    out.sort_by_key(|p| std::cmp::Reverse(p.len()));
    (out.len() >= 2).then_some(out)
}

/// A dot joined to its stem by grey (small type, the paper between them blurred: i, j, !): the
/// readings of the piece as the sign of two pieces it is, when its darker ink shows a dot right
/// above or below a stem at least twice as tall as wide.
fn fused_dot(ink: &Gray, label: &[u32], px: &[u32], tm: &Templates) -> Option<Vec<(usize, f32, bool)>> {
    let table = classes();
    let (g, inner, whole) = cut_pixels(ink, label, px);
    if whole.h() < 2.0 * whole.w() || knob("DOTS", 1.0) < 0.5 {
        return None;
    }
    [0.5f32, 0.62].iter().find_map(|&level| {
        let parts = peel(px, ink.w, 0, Some((ink, level)))?;
        let bxs: Vec<Bx> = parts.iter().map(|p| cut_pixels(ink, label, p).2).collect();
        let (stem, dot) = (bxs[0], *bxs.get(1)?);
        let apart = dot.y1 <= stem.y0 + 2.0 || dot.y0 >= stem.y1 - 2.0;
        let centred = dot.cx() > stem.x0 && dot.cx() < stem.x1;
        if parts.len() != 2 || dot.h() > 0.45 * stem.h() || dot.w() > 2.0 * stem.w() || !apart || !centred {
            return None;
        }
        let c = tm.classify(&features(&g, inner), 2, &|_| true);
        c.first().filter(|f| "ij!?;".contains(table[f.0].ch) && f.1 < knob("DOTMAX", 0.5)).map(|_| c.clone())
    })
}

/// The ink above INK and the fainter ink (above `low`) that reaches it: the thin strokes of
/// small type stay whole.
fn joined_ink(ink: &Gray, low: f32) -> Vec<bool> {
    let (w, h) = (ink.w, ink.h);
    let mut mask: Vec<bool> = ink.v.iter().map(|v| *v >= INK).collect();
    let mut stack: Vec<usize> = (0..w * h).filter(|&i| mask[i]).collect();
    while let Some(i) = stack.pop() {
        let (x, y) = (i % w, i / w);
        for (dx, dy) in [(1isize, 0isize), (-1, 0), (0, 1), (0, -1)] {
            let (nx, ny) = (x as isize + dx, y as isize + dy);
            if nx < 0 || ny < 0 || nx >= w as isize || ny >= h as isize {
                continue;
            }
            let j = ny as usize * w + nx as usize;
            if !mask[j] && ink.v[j] >= low {
                mask[j] = true;
                stack.push(j);
            }
        }
    }
    mask
}

/// Small type: pieces that fainter ink joins straight to each other are one piece (the thin
/// strokes that broke), but not a dot or a bar over or under another (i, !, =, ≤ keep theirs).
fn join_strokes(ink: &Gray, comps: Vec<Comp>, label: Vec<u32>, em: f32) -> (Vec<Comp>, Vec<u32>) {
    let (w, h) = (ink.w, ink.h);
    // The faint ink shared out among the pieces (each from the nearest), and where two meet.
    let mut owner = label.clone();
    let mut queue: std::collections::VecDeque<usize> = (0..w * h).filter(|&i| owner[i] != 0).collect();
    let mut meet: HashSet<(u32, u32)> = HashSet::new();
    while let Some(i) = queue.pop_front() {
        let (x, y) = (i % w, i / w);
        for (dx, dy) in [(1isize, 0isize), (-1, 0), (0, 1), (0, -1)] {
            let (nx, ny) = (x as isize + dx, y as isize + dy);
            if nx < 0 || ny < 0 || nx >= w as isize || ny >= h as isize {
                continue;
            }
            let j = ny as usize * w + nx as usize;
            if owner[j] == 0 {
                if ink.v[j] >= knob("JOIN", 0.18) {
                    owner[j] = owner[i];
                    queue.push_back(j);
                }
            } else if owner[j] != owner[i] {
                meet.insert((owner[i].min(owner[j]), owner[i].max(owner[j])));
            }
        }
    }
    let mut parent: Vec<usize> = (0..comps.len()).collect();
    fn root(p: &mut [usize], mut i: usize) -> usize {
        while p[i] != i {
            p[i] = p[p[i]];
            i = p[i];
        }
        i
    }
    let small = |c: &Comp| c.bx.w().max(c.bx.h()) <= 0.34 * em;
    for (a, b) in meet {
        let (ca, cb) = (&comps[a as usize - 1], &comps[b as usize - 1]);
        let stacked = ca.bx.x_overlap(&cb.bx) > 0.3 * ca.bx.w().min(cb.bx.w()) && ca.bx.y_overlap(&cb.bx) <= 0.0;
        if stacked && (small(ca) || small(cb) || is_bar(ca) || is_bar(cb)) {
            continue;
        }
        let (ra, rb) = (root(&mut parent, a as usize - 1), root(&mut parent, b as usize - 1));
        parent[ra] = rb;
    }
    let mut id = vec![usize::MAX; comps.len()];
    let mut out: Vec<Comp> = vec![];
    for i in 0..comps.len() {
        let r = root(&mut parent, i);
        if id[r] == usize::MAX {
            id[r] = out.len();
            out.push(Comp { bx: comps[i].bx, px: vec![] });
        }
        let o = &mut out[id[r]];
        o.bx = o.bx.union(&comps[i].bx);
        o.px.extend_from_slice(&comps[i].px);
    }
    let label = label.iter().map(|&l| if l == 0 { 0 } else { id[root(&mut parent, l as usize - 1)] as u32 + 1 }).collect();
    (out, label)
}

/// Small type's strokes so thin they are only light grey all along (a fraction bar, a bar of =,
/// a small index or limit): their faint ink that touches no darker piece makes a piece of its
/// own, darkened like the rest, unless it is a speck.
fn rescue_faint(ink: &mut Gray, comps: &mut Vec<Comp>, label: &mut [u32]) {
    let low = knob("FAINT", 0.18);
    let mask: Vec<bool> = ink.v.iter().map(|v| *v >= low).collect();
    let (weak, _) = components(&mask, ink.w, ink.h);
    let mut hs: Vec<f32> = comps.iter().filter(|c| c.bx.h() >= 3.0 && c.px.len() >= 4).map(|c| c.bx.h()).collect();
    hs.sort_by(f32::total_cmp);
    let typical = hs.get(hs.len() / 2).copied().unwrap_or(10.0);
    for c in weak {
        if c.px.len() < 12 || c.bx.w().max(c.bx.h()) < knob("FAINTSIZE", 0.3) * typical || c.px.iter().any(|&p| label[p as usize] != 0) {
            continue;
        }
        let peak = c.px.iter().map(|&p| ink.v[p as usize]).fold(0.0f32, f32::max);
        let k = 1.0 / (0.8 * peak).max(low);
        let id = comps.len() as u32 + 1;
        for &p in &c.px {
            ink.v[p as usize] = (ink.v[p as usize] * k).min(1.0);
            label[p as usize] = id;
        }
        comps.push(Comp { bx: c.bx, px: c.px });
    }
}

/// The signs of a formula's picture (`small_type`: small type read larger).
pub(crate) fn signs_of(ink: &Gray, tm: &Templates, small_type: bool) -> Option<Page> {
    #[cfg(test)]
    let t0 = std::time::Instant::now();
    let mut ink = ink.clone();
    let mask: Vec<bool> = ink.v.iter().map(|v| *v >= INK).collect();
    let (mut comps, mut label) = components(&mask, ink.w, ink.h);
    if comps.is_empty() {
        return None;
    }
    let a = tilt(&ink, &mask, &comps);
    if a != 0.0 {
        ink = rotate(&ink, a);
        let mask: Vec<bool> = ink.v.iter().map(|v| *v >= INK).collect();
        (comps, label) = components(&mask, ink.w, ink.h);
    }
    if small_type && knob("RESCUE", 1.0) > 0.5 {
        rescue_faint(&mut ink, &mut comps, &mut label);
    }
    if small_type && knob("JOINON", 1.0) > 0.5 {
        let mut hs: Vec<f32> = comps.iter().filter(|c| c.bx.h() >= 3.0 && c.px.len() >= 4).map(|c| c.bx.h()).collect();
        hs.sort_by(f32::total_cmp);
        if let Some(t) = hs.get(hs.len() / 2) {
            (comps, label) = join_strokes(&ink, comps, label, t / 0.6);
        }
    }
    // A typical letter's height, for what counts as a speck.
    let mut hs: Vec<f32> = comps.iter().filter(|c| c.bx.h() >= 3.0 && c.px.len() >= 4).map(|c| c.bx.h()).collect();
    if hs.is_empty() {
        return None;
    }
    hs.sort_by(f32::total_cmp);
    let typical = hs[hs.len() / 2];
    // (Nor a piece far larger than any sign both ways, or far taller: a frame, a drawing.)
    let em = typical / 0.6;
    let keep: Vec<usize> = (0..comps.len())
        .filter(|&i| {
            let c = &comps[i];
            let huge = ((c.bx.w() > 6.0 * em && c.bx.h() > 6.0 * em) || c.bx.h() > 12.0 * em) && knob("HUGE", 1.0) > 0.5;
            c.px.len() >= 2 && c.bx.w().max(c.bx.h()) >= (typical * 0.1).max(1.5) && !huge
        })
        .collect();
    // (Far more pieces than any formula has: a page of text, a photo's grain, a drawing.)
    if keep.is_empty() || keep.len() > knob("PIECES", 500.0) as usize {
        return None;
    }
    let em0 = typical / 0.6;

    #[cfg(test)]
    if std::env::var("MATHOCR_TIME").is_ok() { println!("T {} {:?}", "keep", t0.elapsed()); }
    let table = classes();
    let minus = class_of('−').unwrap_or(0);
    let root = class_of('√').unwrap_or(0);
    let any = |_c: usize| true;
    // Each piece alone.
    let mut alone: Vec<Vec<(usize, f32, bool)>> = vec![];
    let mut roofs: Vec<Option<f32>> = vec![];
    for &i in &keep {
        let mut roof = roof_of(&comps[i], ink.w);
        let cands = if is_bar(&comps[i]) {
            match arrow_head(&ink, &comps[i]).and_then(class_of) {
                Some(arrow) => vec![(arrow, 0.1, true), (minus, 0.2, true)],
                None => vec![(minus, 0.0, true)],
            }
        } else {
            let (g, b) = cut_out(&ink, &label, &comps, &[i]);
            let c = tm.classify(&features(&g, b), 1, &any);
            // Shaped like a root with its roof, unless it plainly is a big operator.
            if c.first().is_some_and(|f| f.1 < 0.15 && table[f.0].kind == K::Big) {
                roof = None;
            }
            if roof.is_some() {
                vec![(root, 0.1, true)]
            } else {
                c
            }
        };
        alone.push(cands);
        roofs.push(roof);
    }
    let n = keep.len();

    #[cfg(test)]
    if std::env::var("MATHOCR_TIME").is_ok() { println!("T {} {:?}", "alone", t0.elapsed()); }
    // The letters' size from the pieces read clearly (the typical height misleads when tall
    // signs are many, or small ones: scripts, arrows over letters).
    let mut ems: Vec<f32> = (0..n)
        .filter_map(|k| alone[k].first().filter(|b| b.1 < 0.3 && matches!(table[b.0].kind, K::Digit | K::Lower | K::Upper | K::Greek | K::GreekUp)).map(|b| (k, b.0)))
        .filter_map(|(k, c)| {
            let h = tm.height(c);
            (h > 0.3).then(|| comps[keep[k]].bx.h() / h)
        })
        .collect();
    ems.sort_by(f32::total_cmp);
    let em1 = if ems.is_empty() { em0 } else { ems[(ems.len() * 7 / 10).min(ems.len() - 1)] };
    // Pieces that may make one sign: one above the other (or crossing), close, at least one of
    // them small or a bar; or pieces of one stroke, joined by fainter ink (small type).
    let small = |i: usize| comps[keep[i]].bx.w().max(comps[keep[i]].bx.h()) <= 0.34 * em1;
    let barish = |i: usize| is_bar(&comps[keep[i]]);
    let (_, faint) = components(&joined_ink(&ink, knob("JOIN", 0.18)), ink.w, ink.h);
    let stroke = |i: usize| faint[comps[keep[i]].px[0] as usize];
    // A piece far larger than any sign (a curve, a frame, a long rule) is no sign's part.
    let huge = |i: usize| comps[keep[i]].bx.w().max(comps[keep[i]].bx.h()) > 4.0 * em1;
    let mut pairs: Vec<Vec<usize>> = vec![vec![]; n];
    for i in 0..n {
        if huge(i) {
            continue;
        }
        for j in i + 1..n {
            if huge(j) {
                continue;
            }
            let (a, b) = (&comps[keep[i]].bx, &comps[keep[j]].bx);
            let ov = a.x_overlap(b);
            let narrow = a.w().min(b.w());
            let across = ov >= 0.25 * narrow || (a.cx() - b.cx()).abs() <= 0.5 * a.w().max(b.w()) + 0.08 * em1;
            let gap = -a.y_overlap(b);
            let crossing = a.x_overlap(b) > 0.0 && a.y_overlap(b) > 0.0;
            let joined = stroke(i) == stroke(j);
            if !((across && gap <= 0.45 * em1) || crossing || joined) {
                continue;
            }
            if !(small(i) || small(j) || barish(i) || barish(j) || crossing || joined) {
                continue;
            }
            if roofs[i].is_some() || roofs[j].is_some() {
                continue;
            }
            // A big operator is one piece: what is small beside it is its limit.
            let tall = |k: usize| comps[keep[k]].bx.h() > 1.3 * em1;
            if (tall(i) && small(j)) || (tall(j) && small(i)) {
                continue;
            }
            pairs[i].push(j);
            pairs[j].push(i);
        }
    }
    // Candidate groups of two and three pieces, judged as one sign.

    #[cfg(test)]
    if std::env::var("MATHOCR_TIME").is_ok() { println!("T {} {:?}", "pairs", t0.elapsed()); }
    let mut groups: Vec<(Vec<usize>, Vec<(usize, f32, bool)>)> = vec![];
    let mut tried: HashSet<Vec<usize>> = HashSet::new();
    for i in 0..n {
        for &j in &pairs[i] {
            let mut g2 = vec![i, j];
            g2.sort();
            let mut sets = vec![g2];
            // (Threes only among few neighbours: a crowd of pieces is no sign.)
            for &k in pairs[i].iter().chain(pairs[j].iter()).filter(|_| pairs[i].len() + pairs[j].len() <= 24) {
                if k != i && k != j {
                    let mut g3 = vec![i, j, k];
                    g3.sort();
                    sets.push(g3);
                }
            }
            for g in sets {
                if !tried.insert(g.clone()) {
                    continue;
                }
                // Bars together must be alike (= and ≡), not a minus over a fraction bar.
                let bars: Vec<&Bx> = g.iter().filter(|&&k| barish(k)).map(|&k| &comps[keep[k]].bx).collect();
                if bars.len() >= 2 && bars.iter().any(|b| (b.w() / bars[0].w() - 1.0).abs() > 0.3 || (b.x0 - bars[0].x0).abs() > 0.25 * bars[0].w()) {
                    continue;
                }
                // Two or three alike bars close one above the other: = and ≡.
                if bars.len() == g.len() {
                    let mut ys = bars.clone();
                    ys.sort_by(|a, b| a.y0.total_cmp(&b.y0));
                    if g.len() <= 3 && ys.windows(2).all(|p| p[1].y0 - p[0].y1 < 0.4 * em1 && p[1].y0 > p[0].y1 - 0.5) {
                        if let Some(c) = class_of(if g.len() == 2 { '=' } else { '≡' }) {
                            groups.push((g, vec![(c, 0.02, true)]));
                        }
                    }
                    continue;
                }
                let ids: Vec<usize> = g.iter().map(|&k| keep[k]).collect();
                let (gg, b) = cut_out(&ink, &label, &comps, &ids);
                let f = features(&gg, b);
                let mut c = tm.classify(&f, g.len() as u8, &any);
                // Pieces of one stroke are also judged as one piece.
                let mut strokes: Vec<u32> = g.iter().map(|&k| stroke(k)).collect();
                strokes.sort();
                strokes.dedup();
                if strokes.len() < g.len() {
                    let c1 = tm.classify(&f, strokes.len() as u8, &any);
                    if c1.first().is_some_and(|a| c.first().is_none_or(|b| a.1 < b.1)) {
                        c = c1;
                    }
                }
                if let Some(best) = c.first() {
                    let parts_best: f32 = g.iter().map(|&k| alone[k].first().map(|x| x.1).unwrap_or(1.0)).sum::<f32>() / g.len() as f32;
                    #[cfg(test)]
                    if std::env::var("MATHOCR_DEBUG").is_ok() {
                        let alts: Vec<String> = c.iter().take(3).map(|a| format!("{} {:.2}", table[a.0].ch, a.1)).collect();
                        println!("grupo {:?}: {} (partes {parts_best:.2})", g.iter().map(|&k| comps[keep[k]].bx).map(|b| (b.x0, b.y0)).collect::<Vec<_>>(), alts.join(" | "));
                    }
                    if best.1 < 0.42 && best.1 < parts_best + 0.12 {
                        groups.push((g, c));
                    }
                }
            }
        }
    }
    groups.sort_by(|a, b| b.0.len().cmp(&a.0.len()).then(a.1[0].1.total_cmp(&b.1[0].1)));
    let mut taken = vec![false; n];
    let budget = std::cell::Cell::new(knob("BUDGET", 3000.0) as u32);

    #[cfg(test)]
    if std::env::var("MATHOCR_TIME").is_ok() { println!("T {} {:?}", "groups", t0.elapsed()); }
    let mut signs = vec![];
    for (g, c) in groups {
        if g.iter().any(|&k| taken[k]) {
            continue;
        }
        for &k in &g {
            taken[k] = true;
        }
        let mut bx = comps[keep[g[0]]].bx;
        for &k in &g[1..] {
            bx = bx.union(&comps[keep[k]].bx);
        }
        signs.push(Sign { bx, class: c[0].0, dist: c[0].1, upright: c[0].2, alts: c, roof: None });
    }
    for k in 0..n {
        if taken[k] {
            continue;
        }
        let c = &alone[k];
        let Some(best) = c.first() else { continue };
        // A lone speck that looks like nothing is noise.
        if best.1 > 0.9 && small(k) && comps[keep[k]].px.len() < 12 {
            continue;
        }
        // Small type: a dot joined to its stem by grey (the paper between them blurred), read
        // as the sign of two pieces it is (i, j, !).
        let pb = comps[keep[k]].bx;
        if small_type && best.1 > 0.15 && pb.h() < 1.2 * em1 {
            if let Some(c) = fused_dot(&ink, &label, &comps[keep[k]].px, tm).filter(|c| c[0].1 < best.1 + 0.15) {
                signs.push(Sign { bx: pb, class: c[0].0, dist: c[0].1, upright: c[0].2, alts: c, roof: None });
                continue;
            }
        }
        // A big operator with its limits touching it, peeled apart (the operator reads clearly
        // better alone, each limit as a sign).
        // Its thin joins worn away, or (small type, the paper between blurred) only its darker
        // ink kept.
        let cores: &[(usize, Option<f32>)] = if small_type { &[(2, None), (0, Some(0.6)), (1, Some(0.6)), (0, Some(0.75))] } else { &[(1, None), (0, Some(0.6))] };
        let operator = (roofs[k].is_none() && !barish(k) && best.1 > 0.2 && comps[keep[k]].bx.h() > 1.3 * em1 && !huge(k) && knob("PEEL", 1.0) > 0.5)
            .then(|| {
                cores.iter().find_map(|&(r, level)| {
                    let mut parts = peel(&comps[keep[k]].px, ink.w, r, level.map(|l| (&ink, l)))?;
                    // Crumbs worn off the operator go back to it.
                    let mut i = 1;
                    while i < parts.len() {
                        let (mut lo, mut hi) = ((u32::MAX, u32::MAX), (0u32, 0u32));
                        for &p in &parts[i] {
                            let (x, y) = (p % ink.w as u32, p / ink.w as u32);
                            (lo, hi) = ((lo.0.min(x), lo.1.min(y)), (hi.0.max(x), hi.1.max(y)));
                        }
                        if ((hi.0 - lo.0).max(hi.1 - lo.1) as f32) < 0.15 * em1 {
                            let crumb = parts.remove(i);
                            parts[0].extend(crumb);
                        } else {
                            i += 1;
                        }
                    }
                    let read: Vec<Sign> = parts
                        .iter()
                        .filter_map(|p| {
                            let (g, inner, page) = cut_pixels(&ink, &label, p);
                            let cands = tm.classify(&features(&g, inner), 1, &any);
                            cands.first().copied().map(|(class, dist, upright)| Sign { bx: page, class, dist, alts: cands, upright, roof: None })
                        })
                        .collect();
                    let op = read.first().filter(|s| (table[s.class].kind == K::Big || table[s.class].ch == 'f') && s.dist < best.1 - 0.05);
                    #[cfg(test)]
                    if std::env::var("MATHOCR_DEBUG").is_ok() {
                        let rd: Vec<String> = read.iter().map(|s| format!("{} {:.2}", table[s.class].ch, s.dist)).collect();
                        println!("operador pelado ({r}, {level:?}): {}", rd.join(" | "));
                    }
                    (read.len() == parts.len() && read.len() >= 2 && op.is_some() && read[1..].iter().all(|s| s.dist < 0.45)).then_some(read)
                })
            })
            .flatten();
        if let Some(read) = operator {
            signs.extend(read);
            continue;
        }
        // Signs that touch, cut apart.
        if roofs[k].is_none() && !barish(k) && best.1 > 0.18 {
            if let Some(parts) = split(&ink, &label, &comps[keep[k]].px, tm, em1, best.1, 0, &budget) {
                signs.extend(parts);
                continue;
            }
        }
        signs.push(Sign { bx: comps[keep[k]].bx, class: best.0, dist: best.1, upright: best.2, alts: c.clone(), roof: roofs[k] });
    }
    // A dot over a stem read on its own (the stem cut from the letter it touched: «in» of

    #[cfg(test)]
    if std::env::var("MATHOCR_TIME").is_ok() { println!("T {} {:?}", "chosen", t0.elapsed()); }
    // «sin»): an i, or a j when the stem was read as one with a hook.
    if let (Some(ci), Some(cj)) = (class_of('i'), class_of('j')) {
        let mut gone = vec![];
        for d in 0..signs.len() {
            let db = signs[d].bx;
            if table[signs[d].class].ch != '.' || db.w().max(db.h()) > 0.3 * em1 {
                continue;
            }
            let stem = (0..signs.len()).find(|&s| {
                let sb = signs[s].bx;
                s != d && !gone.contains(&s) && "l1Iı|′ι]J".contains(table[signs[s].class].ch) && sb.y0 >= db.y1 - 1.0 && sb.y0 - db.y1 < 0.3 * em1 && sb.x_overlap(&db) >= 0.5 * db.w() && sb.h() < 0.75 * em1
            });
            if let Some(s) = stem {
                signs[s].class = if "]J".contains(table[signs[s].class].ch) { cj } else { ci };
                signs[s].bx = signs[s].bx.union(&db);
                gone.push(d);
                continue;
            }
            // Over the first stem of an m: an i touching an n («sin» in small type).
            let m = (0..signs.len()).find(|&s| {
                let sb = signs[s].bx;
                s != d && !gone.contains(&s) && table[signs[s].class].ch == 'm' && sb.y0 >= db.y1 - 1.0 && sb.y0 - db.y1 < 0.3 * em1 && db.cx() > sb.x0 && db.cx() < sb.x0 + 0.3 * sb.w()
            });
            if let (Some(s), Some(cn)) = (m, class_of('n')) {
                let sb = signs[s].bx;
                let cut = db.x1 + 0.3 * db.w();
                let mut n = signs[s].clone();
                (n.class, n.bx) = (cn, Bx { x0: cut, ..sb });
                (signs[s].class, signs[s].bx) = (ci, Bx { x1: cut, ..sb }.union(&db));
                signs.push(n);
                gone.push(d);
            }
        }
        let mut k = 0;
        signs.retain(|_| {
            k += 1;
            !gone.contains(&(k - 1))
        });
    }
    // The letters' size: from signs whose height in em is known.
    let mut ems: Vec<f32> = signs
        .iter()
        .filter(|s| matches!(table[s.class].kind, K::Digit | K::Lower | K::Upper | K::Greek | K::GreekUp) && s.dist < 0.5)
        .filter_map(|s| {
            let h = tm.height(s.class);
            (h > 0.3).then(|| s.bx.h() / h)
        })
        .collect();
    ems.sort_by(f32::total_cmp);
    let em = if ems.is_empty() { em0 } else { ems[(ems.len() * 7 / 10).min(ems.len() - 1)] };
    // An upright letter alone (letters alone are italic; upright ones make words as «lim») that
    // looks almost as much like a digit is the digit: l and 1, O and 0, θ and 0.
    let letter = |s: &Sign| matches!(table[s.class].kind, K::Lower | K::Upper);
    // Where a sign stands (its baseline: a g's tail hangs below it); the upright letters beside
    // it on that line make a word with it.
    let foot = |s: &Sign| s.bx.y1 - tm.metrics[s.class].1 * em;
    let digits: Vec<(usize, (usize, f32, bool))> = (0..signs.len())
        .filter(|&i| signs[i].upright && (letter(&signs[i]) || table[signs[i].class].kind == K::Greek))
        .filter(|&i| !signs.iter().enumerate().any(|(j, o)| j != i && letter(o) && o.upright && (foot(o) - foot(&signs[i])).abs() < 0.12 * em && (o.bx.x0 - signs[i].bx.x1).max(signs[i].bx.x0 - o.bx.x1) < 0.35 * em))
        .filter_map(|i| {
            // l, I, O, S, Z alone are hardly ever letters in a formula (an upright capital
            // letter alone even less): digits drawn alike win more easily.
            let twin = "lIOoSZ".contains(table[signs[i].class].ch);
            let margin = if twin { knob("TWIN", 0.2) } else if letter(&signs[i]) { 0.12 } else { 0.06 };
            // An upright o alone is an old-style 0.
            let zero = (table[signs[i].class].ch == 'o').then(|| class_of('0')).flatten().map(|z| (i, (z, signs[i].dist, true)));
            signs[i].alts.iter().find(|a| table[a.0].kind == K::Digit && a.1 < signs[i].dist + margin).map(|a| (i, *a)).or(zero)
        })
        .collect();
    for (i, (class, dist, upright)) in digits {
        (signs[i].class, signs[i].dist, signs[i].upright) = (class, dist, upright);
    }
    // Greek among Greek: a formula with other Greek letters read clearly (α + β = γ) has an α
    // rather than an a that looks almost the same (and ν, ω, ρ, κ… rather than v, w, p, k).
    let greek = |s: &Sign| matches!(table[s.class].kind, K::Greek) && table[s.class].ch != 'π';
    for i in 0..signs.len() {
        // Only italic letters (upright ones make words: cos, sin), among two Greek letters at
        // least (|x − a| < δ keeps its a).
        if signs[i].upright || !matches!(table[signs[i].class].kind, K::Lower) || signs.iter().enumerate().filter(|(j, o)| *j != i && greek(o) && o.dist < 0.3).count() < 2 {
            continue;
        }
        let near = signs[i].alts.iter().find(|a| table[a.0].kind == K::Greek && a.1 < signs[i].dist + knob("GREEK", 0.1)).copied();
        if let Some((class, dist, upright)) = near {
            (signs[i].class, signs[i].dist, signs[i].upright) = (class, dist, upright);
        }
    }
    // Bars round something (|x|, |x − a|): two tall strokes alike on one line, read as l, I, 1,
    // [ or ] but looking almost as much like |, with signs between them, are both bars.
    if let Some(bar) = class_of('|') {
        // One of the two at least looks almost as much like a bar (a speck of noise on the
        // other may make it read as a bracket).
        let like = |s: &Sign| table[s.class].ch == '|' || ("lI1[]⌊⌋⌈⌉".contains(table[s.class].ch) && s.alts.iter().any(|a| a.0 == bar && a.1 < s.dist + knob("BARALT", 0.15)));
        let stroke = |s: &Sign| like(s) || "lI1[]⌊⌋⌈⌉".contains(table[s.class].ch);
        let mut tall: Vec<usize> = (0..signs.len()).filter(|&i| stroke(&signs[i]) && signs[i].bx.h() > 2.5 * signs[i].bx.w() && signs[i].bx.h() > 0.6 * em).collect();
        tall.sort_by(|a, b| signs[*a].bx.x0.total_cmp(&signs[*b].bx.x0));
        let mut pairs: Vec<(usize, usize)> = vec![];
        for (k, &a) in tall.iter().enumerate() {
            let pa = signs[a].bx;
            let Some(&b) = tall[k + 1..].iter().find(|&&b| (signs[b].bx.y0 - pa.y0).abs() < 0.12 * em && (signs[b].bx.y1 - pa.y1).abs() < 0.12 * em) else { continue };
            let pb = signs[b].bx;
            if (like(&signs[a]) || like(&signs[b])) && signs.iter().any(|o| o.bx.x0 >= pa.x1 - 1.0 && o.bx.x1 <= pb.x0 + 1.0 && o.bx.cy() > pa.y0 && o.bx.cy() < pa.y1) {
                pairs.push((a, b));
            }
        }
        for (a, b) in pairs {
            for i in [a, b] {
                if table[signs[i].class].ch != '|' {
                    let d = signs[i].alts.iter().find(|x| x.0 == bar).map(|x| x.1).unwrap_or(signs[i].dist);
                    (signs[i].class, signs[i].dist, signs[i].upright) = (bar, d, true);
                }
            }
        }
    }
    Some(Page { signs, em })
}

// ---------------------------------------------------------------------------------------------
// The formula's structure

#[derive(Clone, Debug)]
enum Atom {
    Sign(usize),
    Frac(Vec<Item>, Vec<Item>),
    /// A root: index, body, and whether it still has to take the sign after it (a √ drawn
    /// without a roof).
    Root(Vec<Item>, Vec<Item>, bool),
    /// A big operator with its limits (below, above).
    Big(usize, Vec<Item>, Vec<Item>),
    Fence(Option<usize>, Option<usize>, Vec<Item>),
    Matrix(String, Vec<Vec<Vec<Item>>>),
    /// A function name (\sin, \lim…) and its limit below.
    Word(String, Vec<Item>),
    Accent(&'static str, Vec<Item>),
}

#[derive(Clone, Debug)]
struct Item {
    atom: Atom,
    bx: Bx,
    /// Its baseline and type size (pixels) when its shape tells them (letters, digits…).
    line: Option<(f32, f32)>,
    sub: Vec<Item>,
    sup: Vec<Item>,
    /// A dot raised to the math axis (·) rather than on the line (.).
    raised: bool,
}

impl Item {
    fn new(atom: Atom, bx: Bx) -> Item {
        Item { atom, bx, line: None, sub: vec![], sup: vec![], raised: false }
    }
    /// Whether scripts sit by it as by a letter (from the baseline), not by its box.
    fn char_like(&self) -> bool {
        matches!(self.atom, Atom::Sign(_) | Atom::Word(..)) && self.line.is_some()
    }
}

struct Ctx<'a> {
    signs: &'a [Sign],
    tm: &'a Templates,
}

impl Ctx<'_> {
    fn kind(&self, s: usize) -> K {
        classes()[self.signs[s].class].kind
    }
    fn ch(&self, s: usize) -> char {
        classes()[self.signs[s].class].ch
    }
    /// A sign's baseline and size, when its class tells them.
    fn line_of(&self, s: usize) -> Option<(f32, f32)> {
        let sg = &self.signs[s];
        let k = self.kind(s);
        if !matches!(k, K::Digit | K::Lower | K::Upper | K::Greek | K::GreekUp | K::Ord | K::Open | K::Close | K::Fence) && !matches!(self.ch(s), '!' | '?' | ';') {
            return None;
        }
        let (a, b) = self.tm.metrics[sg.class];
        if a + b < 0.3 {
            return None;
        }
        let em = sg.bx.h() / (a + b);
        Some((sg.bx.y1 - b * em, em))
    }
    /// The type size of a region: from its letters and digits (the larger ones: scripts are
    /// smaller).
    fn em_of(&self, ids: &[usize], fallback: f32) -> f32 {
        let mut ems: Vec<f32> = ids
            .iter()
            .filter(|&&s| matches!(self.kind(s), K::Digit | K::Lower | K::Upper | K::Greek | K::GreekUp) && self.signs[s].dist < 0.55)
            .filter_map(|&s| self.line_of(s).map(|l| l.1))
            .collect();
        if ems.is_empty() {
            return fallback;
        }
        ems.sort_by(f32::total_cmp);
        ems[(ems.len() * 7 / 10).min(ems.len() - 1)]
    }
    fn bx_of(&self, ids: &[usize]) -> Bx {
        let mut b = self.signs[ids[0]].bx;
        for &i in &ids[1..] {
            b = b.union(&self.signs[i].bx);
        }
        b
    }
}

/// The rows of a region: compound signs (fences and matrices, fractions, roots, big operators,
/// words, accents) first, then the signs side by side with their scripts.
fn parse(cx: &Ctx, ids: Vec<usize>, em_hint: f32) -> Vec<Item> {
    if ids.is_empty() {
        return vec![];
    }
    let em = cx.em_of(&ids, em_hint);
    let mut free: Vec<usize> = ids;
    let mut items: Vec<Item> = vec![];
    let sg = |s: usize| &cx.signs[s];
    // Fences first: delimiters taller than a line, paired.
    {
        let mut tall: Vec<usize> = free.iter().copied().filter(|&s| matches!(cx.kind(s), K::Open | K::Close | K::Fence) && sg(s).bx.h() > 1.4 * em).collect();
        tall.sort_by(|a, b| sg(*a).bx.x0.total_cmp(&sg(*b).bx.x0));
        let mut stack: Vec<usize> = vec![];
        let mut pairs: Vec<(Option<usize>, Option<usize>)> = vec![];
        for &d in &tall {
            let k = cx.kind(d);
            let alike = |o: usize| (sg(o).bx.h() / sg(d).bx.h() - 1.0).abs() < 0.3 && sg(o).bx.y_overlap(&sg(d).bx) > 0.6 * sg(d).bx.h();
            let closes = match k {
                K::Close => stack.last().is_some_and(|&o| alike(o)),
                K::Fence => stack.last().is_some_and(|&o| cx.kind(o) == K::Fence && cx.ch(o) == cx.ch(d) && alike(o)),
                _ => false,
            };
            if closes {
                let o = stack.pop();
                pairs.push((o, Some(d)));
            } else if k == K::Close {
                pairs.push((None, Some(d)));
            } else {
                stack.push(d);
            }
        }
        for o in stack {
            pairs.push((Some(o), None));
        }
        // Outer fences first (wider), so inner ones go inside them.
        let span = |p: &(Option<usize>, Option<usize>)| p.1.map(|r| sg(r).bx.x1).unwrap_or(1e9) - p.0.map(|l| sg(l).bx.x0).unwrap_or(-1e9);
        pairs.sort_by(|a, b| span(b).total_cmp(&span(a)));
        for (l, r) in pairs {
            if l.is_some_and(|l| !free.contains(&l)) || r.is_some_and(|r| !free.contains(&r)) {
                continue;
            }
            let lb = l.map(|l| sg(l).bx);
            let rb = r.map(|r| sg(r).bx);
            let (top, bottom) = match (lb, rb) {
                (Some(a), Some(b)) => (a.y0.min(b.y0), a.y1.max(b.y1)),
                (Some(a), None) | (None, Some(a)) => (a.y0, a.y1),
                _ => continue,
            };
            let x0 = lb.map(|b| b.x1).unwrap_or(-1e9);
            let x1 = rb.map(|b| b.x0).unwrap_or(1e9);
            let inside: Vec<usize> = free
                .iter()
                .copied()
                .filter(|&s| Some(s) != l && Some(s) != r && sg(s).bx.cx() > x0 && sg(s).bx.cx() < x1 && sg(s).bx.cy() > top && sg(s).bx.cy() < bottom && sg(s).bx.y0 >= top - 0.2 * em && sg(s).bx.y1 <= bottom + 0.2 * em)
                .collect();
            if inside.is_empty() && (l.is_none() || r.is_none()) {
                continue;
            }
            free.retain(|s| Some(*s) != l && Some(*s) != r && !inside.contains(s));
            let mut bx = lb.or(rb).unwrap_or_default();
            if let Some(b) = rb {
                bx = bx.union(&b);
            }
            let it = fence_or_matrix(cx, l, r, inside, em);
            items.push(Item { bx, ..it });
        }
    }
    // Fraction bars and roots, the widest first (the outer one holds the inner ones: a root over
    // a fraction, a fraction with a root above or below its bar). A bar takes what is above and
    // below it, centred; a root what is under its roof, and the index on its left arm.
    {
        // A √ glyph with its roof as a separate bar along its top right.
        let roof_bar = |r: usize, free: &Vec<usize>| -> Option<usize> {
            let rb = sg(r).bx;
            free.iter().copied().filter(|&s| cx.kind(s) == K::Minus && (sg(s).bx.x0 - rb.x1).abs() < 0.3 * em && (sg(s).bx.cy() - rb.y0).abs() < 0.2 * em + sg(s).bx.h()).max_by(|a, b| sg(*a).bx.w().total_cmp(&sg(*b).bx.w()))
        };
        // A bar a little ahead of a root as wide (a root in a numerator spans it all).
        let width = |s: usize| -> f32 {
            if cx.kind(s) == K::Minus {
                sg(s).bx.w() + 0.3 * em
            } else if sg(s).roof.is_none() {
                roof_bar(s, &free).map(|b| sg(s).bx.union(&sg(b).bx).w()).unwrap_or(sg(s).bx.w())
            } else {
                sg(s).bx.w()
            }
        };
        let mut order: Vec<(usize, f32)> = free.iter().copied().filter(|&s| matches!(cx.kind(s), K::Minus | K::Root)).map(|s| (s, width(s))).collect();
        order.sort_by(|a, b| b.1.total_cmp(&a.1));
        for (s, _) in order {
            if !free.contains(&s) {
                continue;
            }
            if cx.kind(s) == K::Root {
                let r = s;
                let mut rb = sg(r).bx;
                let mut start = sg(r).roof;
                if start.is_none() {
                    if let Some(bar) = roof_bar(r, &free) {
                        start = Some(rb.x1 - 0.15 * rb.w());
                        rb = rb.union(&sg(bar).bx);
                        free.retain(|s| *s != bar);
                    }
                }
                let Some(xv) = start else {
                    free.retain(|s| *s != r);
                    items.push(Item::new(Atom::Root(vec![], vec![], true), rb));
                    continue;
                };
                let body: Vec<usize> = free.iter().copied().filter(|&s| s != r && sg(s).bx.cx() > xv - 0.05 * em && sg(s).bx.cx() < rb.x1 && sg(s).bx.x1 <= rb.x1 + 0.2 * em && sg(s).bx.cy() > rb.y0 && sg(s).bx.y0 >= rb.y0 - 0.1 * em && sg(s).bx.y1 <= rb.y1 + 0.25 * em).collect();
                // The index reaches into the sign's left arm (what ends before the sign is not
                // its index).
                let index: Vec<usize> = free.iter().copied().filter(|&s| s != r && !body.contains(&s) && sg(s).bx.cx() < xv && sg(s).bx.x1 <= xv + 0.1 * em && sg(s).bx.x1 >= rb.x0 + 0.2 * (xv - rb.x0) && sg(s).bx.x0 >= rb.x0 - 1.5 * em && sg(s).bx.y1 <= rb.y0 + 0.62 * rb.h() && sg(s).bx.y1 >= rb.y0 - 0.6 * em && sg(s).bx.h() < 0.62 * rb.h()).collect();
                free.retain(|s| *s != r && !body.contains(s) && !index.contains(s));
                let mut bx = rb;
                for &s in index.iter().chain(body.iter()) {
                    bx = bx.union(&sg(s).bx);
                }
                let body_items = parse(cx, body, em);
                let index_items = parse(cx, index, em * 0.5);
                items.push(Item::new(Atom::Root(index_items, body_items, false), bx));
                continue;
            }
            let b = s;
            let Some((up, down)) = fraction_of(cx, b, &free, em) else { continue };
            free.retain(|s| *s != b && !up.contains(s) && !down.contains(s));
            let bx = sg(b).bx.union(&cx.bx_of(&up)).union(&cx.bx_of(&down));
            let num = parse(cx, up, em);
            let den = parse(cx, down, em);
            items.push(Item::new(Atom::Frac(num, den), bx));
        }
    }
    // Big operators and their limits (above and below; integrals' at their right).
    {
        let mut bigs: Vec<usize> = free
            .iter()
            .copied()
            .filter(|&s| {
                let k = cx.kind(s);
                let ch = cx.ch(s);
                (k == K::Big && (sg(s).bx.h() > 0.95 * em || matches!(ch, '∫' | '∬' | '∭' | '∮'))) || (matches!(ch, 'Σ' | 'Π') && sg(s).bx.h() > 1.15 * em) || (ch == 'f' && sg(s).bx.h() > 1.45 * em)
            })
            .collect();
        bigs.sort_by(|a, b| sg(*b).bx.h().total_cmp(&sg(*a).bx.h()));
        let all_bigs = bigs.clone();
        for o in bigs {
            if !free.contains(&o) {
                continue;
            }
            let ob = sg(o).bx;
            let integral = matches!(cx.ch(o), '∫' | '∬' | '∭' | '∮' | 'f');
            // Limits side by side (∑∑): each goes with the operator nearest to it.
            let mine = |s: usize| all_bigs.iter().all(|&p| p == o || (sg(p).bx.cx() - sg(s).bx.cx()).abs() >= (ob.cx() - sg(s).bx.cx()).abs());
            let grow = |seed: Vec<usize>, free: &Vec<usize>, ok: &dyn Fn(usize) -> bool| -> Vec<usize> {
                let mut set: Vec<usize> = seed.into_iter().filter(|&s| mine(s)).collect();
                loop {
                    if set.is_empty() {
                        break;
                    }
                    let b = cx.bx_of(&set);
                    let more: Vec<usize> = free.iter().copied().filter(|&s| s != o && !set.contains(&s) && ok(s) && mine(s) && sg(s).bx.y_overlap(&b) > 0.4 * sg(s).bx.h().min(b.h()) && (sg(s).bx.x0 - b.x1).max(b.x0 - sg(s).bx.x1) < 0.45 * em).collect();
                    if more.is_empty() {
                        break;
                    }
                    set.extend(more);
                }
                set
            };
            let (lo, hi) = if integral {
                let side = |s: usize| sg(s).bx.x0 >= ob.x0 + 0.2 * ob.w() && sg(s).bx.x0 <= ob.x1 + 0.5 * em && sg(s).bx.h() < 0.6 * ob.h();
                let up_ok = |s: usize| sg(s).bx.y1 <= ob.cy() - 0.05 * ob.h() && sg(s).bx.y0 >= ob.y0 - 0.6 * em && sg(s).bx.h() < 0.6 * ob.h();
                let down_ok = |s: usize| sg(s).bx.y0 >= ob.cy() + 0.05 * ob.h() && sg(s).bx.y1 <= ob.y1 + 0.6 * em && sg(s).bx.h() < 0.6 * ob.h();
                let hi0: Vec<usize> = free.iter().copied().filter(|&s| s != o && side(s) && up_ok(s)).collect();
                let lo0: Vec<usize> = free.iter().copied().filter(|&s| s != o && side(s) && down_ok(s)).collect();
                (grow(lo0, &free, &down_ok), grow(hi0, &free, &up_ok))
            } else {
                let col = |s: usize| sg(s).bx.cx() >= ob.x0 - 0.3 * ob.w() && sg(s).bx.cx() <= ob.x1 + 0.3 * ob.w();
                let up_ok = |s: usize| sg(s).bx.y1 <= ob.y0 + 0.08 * ob.h() && ob.y0 - sg(s).bx.y1 < 0.9 * em;
                let down_ok = |s: usize| sg(s).bx.y0 >= ob.y1 - 0.08 * ob.h() && sg(s).bx.y0 - ob.y1 < 0.9 * em;
                let hi0: Vec<usize> = free.iter().copied().filter(|&s| s != o && col(s) && up_ok(s)).collect();
                let lo0: Vec<usize> = free.iter().copied().filter(|&s| s != o && col(s) && down_ok(s)).collect();
                (grow(lo0, &free, &|s| sg(s).bx.y0 >= ob.y1 - 0.08 * ob.h()), grow(hi0, &free, &|s| sg(s).bx.y1 <= ob.y0 + 0.08 * ob.h()))
            };
            free.retain(|s| *s != o && !lo.contains(s) && !hi.contains(s));
            let mut bx = ob;
            for &s in lo.iter().chain(hi.iter()) {
                bx = bx.union(&sg(s).bx);
            }
            let lo_items = parse(cx, lo, em * 0.7);
            let hi_items = parse(cx, hi, em * 0.7);
            let mut it = Item::new(Atom::Big(o, lo_items, hi_items), bx);
            // Scripts after it go by the operator's own height.
            it.bx = Bx { y0: ob.y0, y1: ob.y1, ..bx };
            items.push(it);
        }
    }
    // The rest are signs.
    for &s in &free {
        let mut it = Item::new(Atom::Sign(s), sg(s).bx);
        it.line = cx.line_of(s);
        items.push(it);
    }
    words(cx, &mut items, em);
    accents(cx, &mut items, em);
    walk(cx, items, em)
}

/// What a bar has above and below it, stacked close to it and centred on it: a fraction's
/// numerator and denominator, when it has both.
fn fraction_of(cx: &Ctx, b: usize, free: &[usize], em: f32) -> Option<(Vec<usize>, Vec<usize>)> {
    let sg = |s: usize| &cx.signs[s];
    let bb = sg(b).bx;
    let tol = 0.12 * em + 1.0;
    let within = |s: usize| sg(s).bx.x0 >= bb.x0 - tol && sg(s).bx.x1 <= bb.x1 + tol;
    let pick = |above: bool| -> Vec<usize> {
        let mut c: Vec<usize> = free.iter().copied().filter(|&s| s != b && within(s) && if above { sg(s).bx.y1 <= bb.cy() } else { sg(s).bx.y0 >= bb.cy() }).collect();
        // Only what is stacked close to the bar.
        c.sort_by(|p, q| if above { sg(*q).bx.y1.total_cmp(&sg(*p).bx.y1) } else { sg(*p).bx.y0.total_cmp(&sg(*q).bx.y0) });
        let mut out = vec![];
        let mut edge = if above { bb.y0 } else { bb.y1 };
        for s in c {
            let gap = if above { edge - sg(s).bx.y1 } else { sg(s).bx.y0 - edge };
            if gap > 0.9 * em {
                break;
            }
            edge = if above { edge.min(sg(s).bx.y0) } else { edge.max(sg(s).bx.y1) };
            out.push(s);
        }
        out
    };
    let (up, down) = (pick(true), pick(false));
    if up.is_empty() || down.is_empty() {
        return None;
    }
    let (ub, db) = (cx.bx_of(&up), cx.bx_of(&down));
    if (ub.cx() - bb.cx()).abs() > 0.3 * bb.w() + 0.15 * em || (db.cx() - bb.cx()).abs() > 0.3 * bb.w() + 0.15 * em {
        return None;
    }
    Some((up, down))
}

/// A fence's content: a matrix when it is rows and columns, else a row.
fn fence_or_matrix(cx: &Ctx, l: Option<usize>, r: Option<usize>, inside: Vec<usize>, em: f32) -> Item {
    let plain = |inside: Vec<usize>| Item::new(Atom::Fence(l, r, parse(cx, inside, em)), Bx::default());
    if inside.is_empty() {
        return plain(inside);
    }
    // Rows: bands of ink across, apart; a band made of bars only (fraction bars) joins the
    // bands around it.
    // A fraction inside (its bar close between what is above and below it) is one piece: its
    // numerator and denominator are not rows.
    let mut unit: std::collections::HashMap<usize, Bx> = inside.iter().map(|&s| (s, cx.signs[s].bx)).collect();
    let mut bars: Vec<usize> = inside.iter().copied().filter(|&s| cx.kind(s) == K::Minus).collect();
    bars.sort_by(|a, b| cx.signs[*b].bx.w().total_cmp(&cx.signs[*a].bx.w()));
    for b in bars {
        let Some((up, down)) = fraction_of(cx, b, &inside, em) else { continue };
        let bb = cx.signs[b].bx;
        if bb.y0 - cx.bx_of(&up).y1 > 0.6 * em || cx.bx_of(&down).y0 - bb.y1 > 0.6 * em {
            continue;
        }
        let all: Vec<usize> = up.iter().chain(down.iter()).copied().chain([b]).collect();
        let u = cx.bx_of(&all);
        for s in all {
            if let Some(e) = unit.get_mut(&s) {
                *e = e.union(&u);
            }
        }
    }
    let mut order = inside.clone();
    order.sort_by(|a, b| unit[a].y0.total_cmp(&unit[b].y0));
    let mut bands: Vec<(f32, f32, Vec<usize>)> = vec![];
    for s in order {
        let b = unit[&s];
        match bands.last_mut() {
            Some(last) if b.y0 < last.1 - 0.05 * em => {
                last.1 = last.1.max(b.y1);
                last.2.push(s);
            }
            _ => bands.push((b.y0, b.y1, vec![s])),
        }
    }
    let only_bars = |b: &(f32, f32, Vec<usize>)| b.2.iter().all(|&s| cx.kind(s) == K::Minus);
    let mut rows: Vec<(f32, f32, Vec<usize>)> = vec![];
    let mut i = 0;
    while i < bands.len() {
        if only_bars(&bands[i]) && i + 1 < bands.len() && !rows.is_empty() {
            let more: Vec<usize> = bands[i].2.iter().chain(bands[i + 1].2.iter()).copied().collect();
            let end = bands[i + 1].1;
            if let Some(last) = rows.last_mut() {
                last.1 = end;
                last.2.extend(more);
            }
            i += 2;
            continue;
        }
        rows.push(bands[i].clone());
        i += 1;
    }
    if rows.len() < 2 || rows.windows(2).any(|w| w[1].0 - w[0].1 < 0.15 * em) {
        return plain(inside);
    }
    // Columns: gaps across that every row shares.
    let all = cx.bx_of(&inside);
    let width = (all.w().ceil() as usize).max(1);
    let mut used = vec![false; width + 1];
    for &s in &inside {
        let b = cx.signs[s].bx;
        for x in ((b.x0 - all.x0).max(0.0) as usize)..((b.x1 - all.x0).ceil() as usize).min(width) {
            used[x] = true;
        }
    }
    let mut cuts: Vec<f32> = vec![];
    let mut x = 0;
    while x < width {
        if !used[x] {
            let start = x;
            while x < width && !used[x] {
                x += 1;
            }
            if (x - start) as f32 >= 0.7 * em {
                cuts.push(all.x0 + (start + x) as f32 / 2.0);
            }
        } else {
            x += 1;
        }
    }
    let ncols = cuts.len() + 1;
    let mut cells: Vec<Vec<Vec<Item>>> = vec![];
    for row in &rows {
        let mut parts: Vec<Vec<usize>> = vec![vec![]; ncols];
        for &s in &row.2 {
            let c = cuts.iter().filter(|&&cut| cx.signs[s].bx.cx() > cut).count();
            parts[c].push(s);
        }
        cells.push(parts.into_iter().map(|p| parse(cx, p, em)).collect());
    }
    let env = match (l.map(|s| cx.ch(s)), r.map(|s| cx.ch(s))) {
        (Some('('), _) => "pmatrix",
        (Some('['), _) => "bmatrix",
        (Some('|'), _) => "vmatrix",
        (Some('‖'), _) => "Vmatrix",
        (Some('{'), None) => "cases",
        (Some('{'), _) => "Bmatrix",
        _ => "matrix",
    };
    Item::new(Atom::Matrix(env.to_string(), cells), Bx::default())
}

/// Function names written as words (sin, log, lim…), with the limit under lim, max, min.
fn words(cx: &Ctx, items: &mut Vec<Item>, em: f32) {
    const NAMES: [&str; 28] = ["arcsin", "arccos", "arctan", "sinh", "cosh", "tanh", "sin", "cos", "tan", "cot", "sec", "csc", "log", "ln", "exp", "lim", "max", "min", "sup", "inf", "det", "gcd", "deg", "dim", "ker", "arg", "lg", "Pr"];
    items.sort_by(|a, b| a.bx.x0.total_cmp(&b.bx.x0));
    // The letters a sign may be: its own; also (`exact` false) letters it looks almost as much
    // like, upright ones (a small l read as 1, I or ], the i of «sin» as ı).
    let could = |it: &Item, exact: bool| -> Vec<char> {
        let Atom::Sign(s) = it.atom else { return vec![] };
        let mut v = vec![];
        if matches!(cx.kind(s), K::Lower | K::Upper) {
            v.push(cx.ch(s));
        }
        if !exact && cx.signs[s].upright {
            let sg = &cx.signs[s];
            for a in &sg.alts {
                let k = &classes()[a.0];
                if a.2 && a.1 < sg.dist + knob("WORDALT", 0.15) && matches!(k.kind, K::Lower | K::Upper) && !v.contains(&k.ch) {
                    v.push(k.ch);
                }
            }
        }
        v
    };
    let letter = |it: &Item| -> Option<char> { could(it, true).first().copied() };
    let mut i = 0;
    while i < items.len() {
        // A run of letters side by side on one line (what is wholly above or below the line
        // between them, as the limit under lim, does not break it).
        let mut run: Vec<usize> = vec![];
        let mut j = i;
        while j < items.len() {
            let Some(&p) = run.last() else {
                if could(&items[j], false).is_empty() {
                    break;
                }
                run.push(j);
                j += 1;
                continue;
            };
            let (a, b): (&Item, &Item) = (&items[p], &items[j]);
            let a_em = a.line.map(|l| l.1).unwrap_or(em);
            if b.bx.x0 - a.bx.x1 > 0.3 * a_em {
                break;
            }
            // A small c, o, s… read as a capital seems of a smaller type.
            let twin = |it: &Item| letter(it).is_some_and(|c| "COSVWXZ".contains(c));
            let (lo, hi) = if twin(a) || twin(b) { (0.55, 1.8) } else { (0.7, 1.43) };
            let same = match (a.line, b.line) {
                // A sign that may be a letter has the line of what it was read as: by its foot.
                _ if letter(a).is_none() || letter(b).is_none() => (a.bx.y1 - b.bx.y1).abs() < 0.15 * a_em && (b.bx.h() / a.bx.h()) > 0.5 && (b.bx.h() / a.bx.h()) < 2.0,
                (Some(la), Some(lb)) => (la.0 - lb.0).abs() < 0.18 * la.1.max(lb.1) && (lb.1 / la.1) > lo && (lb.1 / la.1) < hi,
                _ => false,
            };
            if !could(b, false).is_empty() && same {
                run.push(j);
            } else if !a.line.is_some_and(|la| b.bx.y0 >= la.0 - 0.1 * la.1 || b.bx.y1 <= la.0 - 0.8 * la.1) {
                break;
            }
            j += 1;
        }
        if run.len() < 2 {
            i += 1;
            continue;
        }
        // Upright c, o, s, x… look the same as capitals: names are matched either way. A name
        // read with one letter by its look-alike counts when all its letters are upright.
        let fits = |k: usize, ch: char, exact: bool| could(&items[k], exact).iter().any(|&c| c == ch || c.to_ascii_lowercase() == ch);
        let upright = |k: usize| matches!(items[k].atom, Atom::Sign(s) if cx.signs[s].upright);
        let mut found = None;
        'look: for exact in [true, false] {
            for start in 0..run.len() {
                for name in NAMES {
                    let chars: Vec<char> = name.chars().collect();
                    if start + chars.len() > run.len() || !chars.iter().enumerate().all(|(k, &ch)| fits(run[start + k], ch, exact)) {
                        continue;
                    }
                    if !exact && (chars.iter().enumerate().filter(|(k, &ch)| !fits(run[start + k], ch, true)).count() > 1 || !(0..chars.len()).all(|k| upright(run[start + k]))) {
                        continue;
                    }
                    found = Some((start, name));
                    break 'look;
                }
            }
        }
        let Some((start, name)) = found else {
            i += 1;
            continue;
        };
        let members: Vec<usize> = run[start..start + name.len()].to_vec();
        let mut bx = items[members[0]].bx;
        for &k in &members[1..] {
            bx = bx.union(&items[k].bx);
        }
        let ls: Vec<(f32, f32)> = members.iter().filter_map(|&k| items[k].line).collect();
        let word_line = (!ls.is_empty()).then(|| (ls.iter().map(|l| l.0).sum::<f32>() / ls.len() as f32, ls.iter().map(|l| l.1).sum::<f32>() / ls.len() as f32));
        for &k in members.iter().rev() {
            items.remove(k);
        }
        let mut it = Item::new(Atom::Word(format!("\\{name}"), vec![]), bx);
        it.line = word_line;
        // lim, max, min…: what is right under the word is its limit.
        if matches!(name, "lim" | "max" | "min" | "sup" | "inf") {
            let wem = word_line.map(|l| l.1).unwrap_or(em);
            let under: Vec<usize> = (0..items.len()).filter(|&k| items[k].bx.y0 >= bx.y1 - 0.05 * wem && items[k].bx.y0 - bx.y1 < 0.8 * wem && items[k].bx.cx() > bx.x0 - 0.6 * wem && items[k].bx.cx() < bx.x1 + 0.6 * wem).collect();
            if !under.is_empty() {
                let mut lim = vec![];
                for k in under.iter().rev() {
                    lim.push(items.remove(*k));
                }
                lim.reverse();
                it.atom = Atom::Word(format!("\\{name}"), walk(cx, lim, wem * 0.7));
            }
        }
        let at = items.iter().position(|x| x.bx.x0 > bx.x0).unwrap_or(items.len());
        items.insert(at, it);
        i = at + 1;
    }
}

/// Small signs right over another (a bar, an arrow, a hat, a dot, a tilde): accents.
fn accents(cx: &Ctx, items: &mut Vec<Item>, em: f32) {
    let mut k = 0;
    while k < items.len() {
        let Atom::Sign(s) = items[k].atom else {
            k += 1;
            continue;
        };
        let ch = cx.ch(s);
        let a = items[k].bx;
        let accent = match ch {
            '−' => Some("\\bar"),
            '→' => Some("\\vec"),
            '^' => Some("\\hat"),
            '~' | '∼' => Some("\\tilde"),
            '.' => Some("\\dot"),
            _ => None,
        };
        let Some(mut name) = accent else {
            k += 1;
            continue;
        };
        if a.h() > 0.35 * em {
            k += 1;
            continue;
        }
        // What is under it, close: one sign under its middle, or all under a bar.
        let under: Vec<usize> = (0..items.len())
            .filter(|&j| {
                let b = items[j].bx;
                let close = j != k && b.y0 >= a.cy() && b.y0 - a.y1 < 0.4 * em && !matches!(items[j].atom, Atom::Sign(t) if cx.kind(t) == K::Minus);
                if ch == '−' {
                    close && b.cx() > a.x0 && b.cx() < a.x1
                } else {
                    close && a.cx() > b.x0 - 0.05 * em && a.cx() < b.x1 + 0.05 * em
                }
            })
            .collect();
        if under.is_empty() {
            k += 1;
            continue;
        }
        if ch == '.' && (under.len() != 1 || a.y1 > items[under[0]].bx.y0 + 0.05 * em) {
            k += 1;
            continue;
        }
        if ch == '−' && (under.len() > 1 || a.w() > 1.6 * items[under[0]].bx.w()) {
            name = "\\overline";
        }
        let mut body: Vec<Item> = under.iter().map(|&j| items[j].clone()).collect();
        body.sort_by(|p, q| p.bx.x0.total_cmp(&q.bx.x0));
        let mut bx = a;
        for b in &body {
            bx = bx.union(&b.bx);
        }
        let line = body.iter().find_map(|b| b.line);
        let mut remove: Vec<usize> = under.clone();
        remove.push(k);
        remove.sort();
        for j in remove.iter().rev() {
            items.remove(*j);
        }
        let mut it = Item::new(Atom::Accent(name, walk(cx, body, em)), bx);
        it.line = line;
        items.push(it);
        items.sort_by(|p, q| p.bx.x0.total_cmp(&q.bx.x0));
        k = 0;
    }
}

/// The type size of an item's letters, when it has some (a sign's own; a fraction's, a root's,
/// a fence's: the largest inside).
fn item_em(it: &Item) -> Option<f32> {
    if it.char_like() {
        return it.line.map(|l| l.1);
    }
    let inner: Vec<&Item> = match &it.atom {
        Atom::Frac(n, d) => n.iter().chain(d.iter()).collect(),
        Atom::Root(_, b, _) | Atom::Fence(_, _, b) | Atom::Accent(_, b) => b.iter().collect(),
        Atom::Matrix(_, rows) => rows.iter().flatten().flatten().collect(),
        _ => vec![],
    };
    inner.into_iter().filter_map(item_em).reduce(f32::max)
}

#[derive(PartialEq, Eq, Clone, Copy, Debug)]
enum Rel {
    Right,
    Sup,
    Sub,
}

/// Where `n` goes from the item before it, `c`, on a line (baseline, size).
fn relation(cx: &Ctx, c: &Item, n: &Item, line: (f32, f32)) -> Rel {
    let (base, em) = line;
    let axis = base - cx.tm.axis * em;
    // Smaller type: by its letters (a fraction in an exponent is tall, its letters small).
    let n_small = match n.line {
        Some(l) => l.1 < 0.86 * em,
        None => item_em(n).map_or(n.bx.h() < 0.62 * em, |e| e < 0.86 * em),
    };
    let accent = matches!(c.atom, Atom::Accent(..));
    if !c.char_like() || accent {
        // A fraction, a fence, a root, a big operator: scripts by its box.
        let h = c.bx.h();
        if n_small && n.bx.y1 <= c.bx.cy() + 0.05 * h && n.bx.cy() < c.bx.y0 + 0.42 * h && n.bx.cy() < axis - 0.2 * em {
            return Rel::Sup;
        }
        if n_small && n.bx.y0 >= c.bx.cy() - 0.05 * h && n.bx.cy() > c.bx.y1 - 0.42 * h && n.bx.cy() > base - 0.1 * em {
            return Rel::Sub;
        }
        return Rel::Right;
    }
    if let (Some((b, e)), true) = (n.line, n.char_like()) {
        let dy = (b - base) / em;
        let r = e / em;
        if dy < -0.22 && (r < 0.9 || dy < -0.42) {
            return Rel::Sup;
        }
        if (dy > 0.09 && r < 0.88) || dy > 0.32 {
            return Rel::Sub;
        }
        return Rel::Right;
    }
    // Only its middle tells: operators, bars, dots, primes.
    if let Atom::Sign(s) = n.atom {
        match cx.kind(s) {
            K::Prime => return Rel::Sup,
            K::Punct if matches!(cx.ch(s), ',' | '.') => {
                return if n.bx.y1 < base - 0.45 * em { Rel::Sup } else { Rel::Right };
            }
            _ => {}
        }
    }
    let d = (n.bx.cy() - axis) / em;
    // A fraction or a root in an exponent: small letters, all of it above the line.
    let raised = !matches!(n.atom, Atom::Sign(_)) && d < -0.25 && n.bx.y1 < base - 0.05 * em;
    if (d < -0.33 || raised) && n_small {
        Rel::Sup
    } else if d > 0.3 && n_small {
        Rel::Sub
    } else {
        Rel::Right
    }
}

/// Signs side by side with their scripts: each goes right on the line, or above or below the
/// one before it.
fn walk(cx: &Ctx, mut items: Vec<Item>, em_hint: f32) -> Vec<Item> {
    if items.is_empty() {
        return items;
    }
    items.sort_by(|a, b| a.bx.x0.total_cmp(&b.bx.x0).then(a.bx.y0.total_cmp(&b.bx.y0)));
    // The main line: from the largest letters.
    let ems: Vec<f32> = items.iter().filter(|i| i.char_like()).filter_map(|i| i.line.map(|l| l.1)).collect();
    let big = ems.iter().copied().fold(0.0f32, f32::max);
    // Only small letters beside tall things (a fence or a fraction and its power): they are
    // scripts, the line goes through the middle of the tall ones.
    let tall: Vec<&Item> = items.iter().filter(|i| !i.char_like() && i.bx.h() >= 0.9 * em_hint).collect();
    let scripts_only = big > 0.0 && big < 0.8 * em_hint && !tall.is_empty();
    let em_main = if big > 0.0 && !scripts_only {
        let mut e: Vec<f32> = ems.iter().copied().filter(|e| *e > 0.78 * big).collect();
        e.sort_by(f32::total_cmp);
        e[e.len() / 2]
    } else {
        em_hint
    };
    let start_line = if scripts_only { None } else { items.iter().find(|i| i.char_like() && i.line.is_some_and(|l| l.1 > 0.8 * em_main)).and_then(|i| i.line) };
    let mut line: (f32, f32) = match start_line {
        Some(l) => l,
        None => {
            let mid: Vec<&Item> = if scripts_only { tall } else { items.iter().collect() };
            let cy = mid.iter().map(|i| i.bx.cy()).sum::<f32>() / mid.len() as f32;
            (cy + cx.tm.axis * em_main, em_main)
        }
    };
    let mut out: Vec<Item> = vec![];
    // Which script of the last item was added to last (true: above).
    let mut open: Option<bool> = None;
    for n in items {
        let Some(c) = out.last_mut() else {
            out.push(n);
            continue;
        };
        // A script goes on while the next sign sits on its line rather than on the main one.
        if let Some(up) = open {
            let list = if up { &c.sup } else { &c.sub };
            if let Some(last) = list.last() {
                let s_em = last.line.map(|l| l.1).unwrap_or(line.1 * 0.7);
                if n.bx.x0 - last.bx.x1 < 0.6 * s_em.max(0.5 * line.1) {
                    let s_line = list.iter().rev().find(|i| i.char_like()).and_then(|i| i.line).unwrap_or((last.bx.cy() + cx.tm.axis * s_em, s_em));
                    let fit = |l: (f32, f32)| -> f32 {
                        match (n.line, n.char_like()) {
                            (Some((b, _)), true) => (b - l.0).abs() / l.1,
                            _ => (n.bx.cy() - (l.0 - cx.tm.axis * l.1)).abs() / l.1,
                        }
                    };
                    if fit(s_line) < fit(line) {
                        if up {
                            c.sup.push(n);
                        } else {
                            c.sub.push(n);
                        }
                        continue;
                    }
                }
            }
        }
        let rel = relation(cx, c, &n, line);
        #[cfg(test)]
        if std::env::var("MATHOCR_DEBUG").is_ok() {
            println!("  {:?} → {:?} (línea {:.0} em {:.1}; su línea {:?})", n.atom, rel, line.0, line.1, n.line);
        }
        match rel {
            Rel::Sup => {
                c.sup.push(n);
                open = Some(true);
            }
            Rel::Sub => {
                c.sub.push(n);
                open = Some(false);
            }
            Rel::Right => {
                open = None;
                if n.char_like() {
                    if let Some((b, e)) = n.line {
                        if e > 0.8 * line.1 && e < 1.3 * line.1 {
                            line = (b, 0.75 * line.1 + 0.25 * e);
                        }
                    }
                }
                let mut n = n;
                if let Atom::Sign(s) = n.atom {
                    if cx.ch(s) == '.' {
                        let axis = line.0 - cx.tm.axis * line.1;
                        n.raised = (n.bx.cy() - axis).abs() < (n.bx.cy() - line.0).abs();
                    }
                }
                out.push(n);
            }
        }
    }
    // Scripts get their own structure; a root drawn without a roof takes the sign after it.
    let mut i = 0;
    while i < out.len() {
        let sub = std::mem::take(&mut out[i].sub);
        let sup = std::mem::take(&mut out[i].sup);
        out[i].sub = walk(cx, sub, line.1 * 0.7);
        out[i].sup = walk(cx, sup, line.1 * 0.7);
        if matches!(out[i].atom, Atom::Root(_, _, true)) && i + 1 < out.len() {
            let next = out.remove(i + 1);
            if let Atom::Root(idx, _, _) = &out[i].atom {
                out[i].atom = Atom::Root(idx.clone(), vec![next], false);
            }
        }
        i += 1;
    }
    out
}

// ---------------------------------------------------------------------------------------------
// Writing it out

/// Adds `s` to the LaTeX being written, with a space where a command's name would run on.
fn push_tex(out: &mut String, s: &str) {
    if s.is_empty() {
        return;
    }
    let ends_cmd = {
        let t = out.trim_end_matches(|c: char| c.is_ascii_alphabetic());
        t.len() < out.len() && t.ends_with('\\')
    };
    if ends_cmd && s.starts_with(|c: char| c.is_ascii_alphabetic()) {
        out.push(' ');
    }
    out.push_str(s);
}

/// A script: one letter or digit bare, anything else in braces.
fn script_tex(body: &str) -> String {
    let b = body.trim();
    if b.chars().count() == 1 && b.chars().all(|c| c.is_ascii_alphanumeric()) {
        b.to_string()
    } else {
        format!("{{{b}}}")
    }
}

/// The LaTeX of a row.
fn tex_row(cx: &Ctx, items: &[Item]) -> String {
    let mut out = String::new();
    for (i, it) in items.iter().enumerate() {
        let prev = i.checked_sub(1).map(|p| &items[p]);
        let next = items.get(i + 1);
        // The thin space before the d of a differential (dx), when the picture shows it.
        if let (Some(p), Some(n), Atom::Sign(s), Some((_, em))) = (prev, next, &it.atom, it.line) {
            let right = right_edge(p);
            if cx.ch(*s) == 'd' && matches!(n.atom, Atom::Sign(t) if matches!(cx.kind(t), K::Lower | K::Greek)) && it.bx.x0 - right > 0.15 * em {
                push_tex(&mut out, "\\,");
                out.push(' ');
            }
        }
        push_tex(&mut out, &tex_item(cx, it, prev, next));
    }
    // Spaces once, none at the ends.
    let mut clean = String::new();
    for c in out.trim().chars() {
        if c == ' ' && clean.ends_with(' ') {
            continue;
        }
        clean.push(c);
    }
    clean.replace("( ", "(").replace(" )", ")")
}

/// Where an item ends on the right, its scripts (and theirs) included.
fn right_edge(it: &Item) -> f32 {
    it.sub.iter().chain(it.sup.iter()).map(right_edge).fold(it.bx.x1, f32::max)
}

fn digit_item(cx: &Ctx, it: Option<&Item>) -> bool {
    matches!(it.map(|i| &i.atom), Some(Atom::Sign(s)) if cx.kind(*s) == K::Digit)
}

/// One item and its scripts.
fn tex_item(cx: &Ctx, it: &Item, prev: Option<&Item>, next: Option<&Item>) -> String {
    let table = classes();
    let mut s = match &it.atom {
        Atom::Sign(k) => {
            let class = &table[cx.signs[*k].class];
            // A minus or a sign at the start (or after another operator) is not set apart.
            let unary = match prev.map(|p| &p.atom) {
                None => true,
                Some(Atom::Sign(p)) => matches!(cx.kind(*p), K::Bin | K::Rel | K::Open | K::Minus | K::Punct) && !matches!(cx.ch(*p), '!' | '?'),
                _ => false,
            };
            match (class.kind, class.ch) {
                (K::Punct, '.') if it.raised => " \\cdot ".to_string(),
                (K::Punct, ',') if digit_item(cx, prev) && digit_item(cx, next) => "{,}".to_string(),
                (K::Punct, ',' | ';') => format!("{} ", class.tex),
                (K::Minus, _) | (K::Bin, _) if unary => class.tex.clone(),
                (K::Minus, _) | (K::Bin, _) | (K::Rel, _) => format!(" {} ", class.tex),
                (K::Prime, _) => class.tex.clone(),
                _ => class.tex.clone(),
            }
        }
        Atom::Frac(n, d) => format!("\\frac{{{}}}{{{}}}", tex_row(cx, n), tex_row(cx, d)),
        Atom::Root(i, b, _) => {
            if i.is_empty() {
                format!("\\sqrt{{{}}}", tex_row(cx, b))
            } else {
                format!("\\sqrt[{}]{{{}}}", tex_row(cx, i), tex_row(cx, b))
            }
        }
        Atom::Big(o, lo, hi) => {
            let mut t = table[cx.signs[*o].class].tex.clone();
            // A tall Σ, Π or f read as a letter: the operator.
            match cx.ch(*o) {
                'Σ' => t = "\\sum".into(),
                'Π' => t = "\\prod".into(),
                'f' => t = "\\int".into(),
                _ => {}
            }
            if !lo.is_empty() {
                t.push_str(&format!("_{}", script_tex(&tex_row(cx, lo))));
            }
            if !hi.is_empty() {
                t.push_str(&format!("^{}", script_tex(&tex_row(cx, hi))));
            }
            t.push(' ');
            t
        }
        Atom::Fence(l, r, body) => {
            let d = |s: &Option<usize>| s.map(|s| table[cx.signs[s].class].tex.clone()).unwrap_or_else(|| ".".into());
            format!("\\left{} {} \\right{}", d(l), tex_row(cx, body), d(r))
        }
        Atom::Matrix(env, rows) => {
            let body: Vec<String> = rows.iter().map(|r| r.iter().map(|c| tex_row(cx, c)).collect::<Vec<_>>().join(" & ")).collect();
            format!("\\begin{{{env}}} {} \\end{{{env}}}", body.join(" \\\\ "))
        }
        Atom::Word(name, lim) => {
            if lim.is_empty() {
                format!("{name} ")
            } else {
                format!("{name}_{} ", script_tex(&tex_row(cx, lim)))
            }
        }
        Atom::Accent(name, body) => format!("{name}{{{}}}", tex_row(cx, body)),
    };
    // Scripts: primes right after the sign, a degree sign as ^{\circ}.
    let trailing = s.len() - s.trim_end().len();
    let tail = s[s.len() - trailing..].to_string();
    s.truncate(s.len() - trailing);
    let mut sup: &[Item] = &it.sup;
    while let Some(Atom::Sign(p)) = sup.first().map(|i| &i.atom) {
        if cx.kind(*p) != K::Prime {
            break;
        }
        s.push_str(&table[cx.signs[*p].class].tex);
        sup = &sup[1..];
    }
    if !it.sub.is_empty() {
        s.push_str(&format!("_{}", script_tex(&tex_row(cx, &it.sub))));
    }
    if !sup.is_empty() {
        let degree = matches!(sup, [Item { atom: Atom::Sign(d), .. }] if cx.ch(*d) == '°' || cx.ch(*d) == '∘');
        if degree {
            s.push_str("^{\\circ}");
        } else {
            s.push_str(&format!("^{}", script_tex(&tex_row(cx, sup))));
        }
    }
    s.push_str(&tail);
    s
}

/// Reads a picture as a formula.
/// (`both`: a photo is read both ways, see below; else only the first.)
fn read_formula(pm: &tiny_skia::Pixmap, tm: &Templates, both: bool) -> Reading {
    // A photo's: read with only its paper's grain taken out, and with its faint ink taken as
    // paper too (letters blurred together come apart, thin strokes may break); the surer
    // reading wins (fewer doubtful signs; scripts not stacked deep).
    let (_, lum) = colours(pm);
    let ink = ink_of(&lum);
    let doubt = |r: &Reading| match r {
        Reading::Formula { latex, signs, unsure, .. } => *unsure as f32 / (*signs).max(1) as f32 + if script_depth(latex) >= 3 { 0.15 } else { 0.0 },
        _ => f32::INFINITY,
    };
    let mut best: Option<(f32, Reading)> = None;
    for strong in [false, true].into_iter().take(if both { 2 } else { 1 }) {
        let Some(ink) = degrained(&ink, strong) else {
            if strong {
                break;
            }
            return read_formula_ink(enlarged(ink.clone()), tm);
        };
        let r = read_formula_ink(enlarged(ink), tm);
        let d = doubt(&r);
        if best.as_ref().is_none_or(|b| d < b.0) {
            best = Some((d, r));
        }
    }
    best.map(|b| b.1).unwrap_or_else(|| Reading::Nothing("No se encontró nada escrito en la imagen.".into()))
}

/// Reads a formula's prepared ink (see `prepared_ink`).
fn read_formula_ink((ink, zoom): (Gray, f32), tm: &Templates) -> Reading {
    // (Tests: MATHOCR_INKPNG=file saves the ink read, black on white.)
    #[cfg(test)]
    if let Ok(path) = std::env::var("MATHOCR_INKPNG") {
        if let Some(mut out) = tiny_skia::Pixmap::new(ink.w as u32, ink.h as u32) {
            for (d, v) in out.data_mut().chunks_exact_mut(4).zip(&ink.v) {
                let g = ((1.0 - v.clamp(0.0, 1.0)) * 255.0) as u8;
                d.copy_from_slice(&[g, g, g, 255]);
            }
            let _ = out.save_png(path);
        }
    }
    let nothing = || Reading::Nothing("No se pudo leer ninguna fórmula: la imagen es poco nítida o no parece una fórmula. Prueba con una imagen más grande, recortada a la fórmula.".into());
    let Some(page) = signs_of(&ink, tm, zoom > 1.0) else {
        let inked = ink.v.iter().any(|v| *v >= INK);
        return Reading::Nothing(if inked { "No se encontró ninguna fórmula legible: la imagen tiene demasiados trazos sueltos (una página entera, el grano de una foto, un dibujo). Recórtala a la fórmula." } else { "No se encontró nada escrito en la imagen." }.into());
    };
    if page.signs.is_empty() {
        return Reading::Nothing("No se encontró nada escrito en la imagen.".into());
    }
    let cx = Ctx { signs: &page.signs, tm };
    // A formula among lines of text (a page, a screenshot): the band most like a formula, its
    // number at the right, as «(3)», left out.
    let ids = if knob("BANDS", 1.0) > 0.5 { formula_band(&cx, page.em) } else { (0..page.signs.len()).collect() };
    if ids.is_empty() {
        return Reading::Nothing("La imagen parece solo texto: no se encontró ninguna fórmula en ella.".into());
    }
    let unsure = ids.iter().filter(|&&s| page.signs[s].dist > 0.45).count();
    #[cfg(test)]
    if std::env::var("MATHOCR_DEBUG").is_ok() {
        let show = |s: &Sign| format!("{}@{:.0},{:.0}/{:.0}{}", classes()[s.class].ch, s.bx.x0, s.bx.y0, s.bx.h(), if s.dist > 0.45 { "?" } else { "" });
        println!("fórmula: {} signos (em {:.1}), banda {}, dudosos {unsure}: {}", page.signs.len(), page.em, ids.len(), ids.iter().map(|&s| show(&page.signs[s])).collect::<Vec<_>>().join(" "));
    }
    // A picture of something else (a photo, a drawing): most of its pieces look like no sign.
    if ids.len() >= 3 && unsure * 10 > ids.len() * 7 {
        return nothing();
    }
    // Or many of its pieces are specks (dots, commas, marks), or doubtful, among many: a
    // drawing's pieces or a photo's grain.
    let specks = ids.iter().filter(|&&s| matches!(classes()[page.signs[s].class].kind, K::Punct | K::Prime | K::Accent)).count();
    if ids.len() >= 12 && (unsure * 5 > ids.len() * 2 || specks * 10 > ids.len() * 3) && knob("JUNK", 1.0) > 0.5 {
        return nothing();
    }
    let n = ids.len();
    let items = parse(&cx, ids, page.em);
    let latex = tex_row(&cx, &items);
    // (Scripts four deep: pieces of a drawing taken for signs, not a formula.)
    if latex.trim().is_empty() || (script_depth(&latex) >= 4 && knob("DEEP", 1.0) > 0.5) {
        return nothing();
    }
    Reading::Formula { latex, em: (page.em / zoom) as f64, signs: n, unsure }
}

/// How deep scripts go in some LaTeX (x^2: 1; e^{x^2}: 2).
fn script_depth(latex: &str) -> usize {
    let cs: Vec<char> = latex.chars().collect();
    // Each open brace: whether it holds a script.
    let mut open: Vec<bool> = vec![];
    let mut deepest = 0;
    let mut i = 0;
    while i < cs.len() {
        let inside = open.iter().filter(|s| **s).count();
        match cs[i] {
            '\\' => i += 1,
            '^' | '_' if cs.get(i + 1) == Some(&'{') => {
                open.push(true);
                deepest = deepest.max(inside + 1);
                i += 1;
            }
            '^' | '_' => deepest = deepest.max(inside + 1),
            '{' => open.push(false),
            '}' => {
                open.pop();
            }
            _ => {}
        }
        i += 1;
    }
    deepest
}

/// The LaTeX of a short formula in some ink (a label by a graph's curve), when its signs read
/// clearly.
pub(crate) fn read_ink(ink: &Gray, tm: &Templates) -> Option<String> {
    let mut g = ink.clone();
    let mut small = false;
    if let Some(t) = typical_height(&g) {
        if t < 16.0 {
            g = upscale_cubic(&g, if t < 9.0 { 3 } else { 2 });
            small = true;
        }
    }
    let page = signs_of(&g, tm, small)?;
    let n = page.signs.len();
    if n == 0 || page.signs.iter().filter(|s| s.dist > 0.45).count() * 4 > n {
        return None;
    }
    let cx = Ctx { signs: &page.signs, tm };
    let items = parse(&cx, (0..n).collect(), page.em);
    let latex = tex_row(&cx, &items);
    (!latex.trim().is_empty()).then_some(latex)
}

/// The signs of the formula in a picture: all of them, or, when the picture has several bands
/// of signs one under another (lines of text and a formula set apart from them), those of the
/// band most like a formula; without an equation's number at its right. Empty when every band is
/// text.
fn formula_band(cx: &Ctx, em: f32) -> Vec<usize> {
    let signs = cx.signs;
    // Bands: signs one under another with at least half a line of paper between them.
    let mut order: Vec<usize> = (0..signs.len()).collect();
    order.sort_by(|a, b| signs[*a].bx.y0.total_cmp(&signs[*b].bx.y0));
    let mut bands: Vec<(f32, Vec<usize>)> = vec![];
    for i in order {
        let b = signs[i].bx;
        match bands.last_mut() {
            Some((end, list)) if b.y0 < *end + 0.5 * em => {
                *end = end.max(b.y1);
                list.push(i);
            }
            _ => bands.push((b.y1, vec![i])),
        }
    }
    let kind = |s: usize| classes()[signs[s].class].kind;
    // How much a band looks like a formula (relations, operators, fraction bars, big operators,
    // roots, Greek letters, digits), and whether it is a line of text (nearly all letters).
    let judge = |ids: &[usize]| -> (f32, bool) {
        let n = ids.len() as f32;
        let count = |f: &dyn Fn(usize) -> bool| ids.iter().filter(|&&s| f(s)).count() as f32;
        let letters = count(&|s| matches!(kind(s), K::Lower | K::Upper));
        let rel = count(&|s| kind(s) == K::Rel && classes()[signs[s].class].ch != ':');
        let big = count(&|s| matches!(kind(s), K::Big | K::Root));
        let bars = count(&|s| kind(s) == K::Minus && signs[s].bx.w() > 1.2 * em);
        let ops = count(&|s| matches!(kind(s), K::Bin | K::Minus));
        let greek = count(&|s| matches!(kind(s), K::Greek | K::GreekUp));
        let digits = count(&|s| kind(s) == K::Digit);
        // (A sign or two misread in a long line of text does not make it a formula.)
        let text = n >= 6.0 && ((letters >= 0.75 * n && rel + big + bars == 0.0) || (n >= 10.0 && letters >= 0.65 * n && rel + big + bars + ops <= n / 15.0 && knob("PROSE", 1.0) > 0.5));
        (3.0 * rel.min(3.0) + 2.0 * (big + bars).min(4.0) + ops.min(4.0) + greek.min(3.0) + 0.3 * digits.min(6.0) + 0.2 * n.min(30.0), text)
    };
    let mut ids: Vec<usize> = if bands.len() > 1 {
        let judged: Vec<(f32, bool, Vec<usize>)> = bands.into_iter().map(|(_, b)| {
            let (score, text) = judge(&b);
            (score, text, b)
        }).collect();
        match judged.iter().filter(|j| !j.1).max_by(|a, b| a.0.total_cmp(&b.0)) {
            Some(best) => best.2.clone(),
            None => return vec![],
        }
    } else {
        (0..signs.len()).collect()
    };
    // An equation's number at the right: «(3)» or «(2.1)», far from the formula.
    ids.sort_by(|a, b| signs[*a].bx.x0.total_cmp(&signs[*b].bx.x0));
    let ch = |s: usize| classes()[signs[s].class].ch;
    if ids.len() >= 4 && ch(ids[ids.len() - 1]) == ')' {
        if let Some(open) = (0..ids.len() - 1).rev().find(|&k| ch(ids[k]) == '(') {
            let inner = &ids[open + 1..ids.len() - 1];
            let number = !inner.is_empty() && inner.iter().all(|&s| kind(s) == K::Digit || ch(s) == '.');
            let before = ids[..open].iter().map(|&s| signs[s].bx.x1).fold(f32::MIN, f32::max);
            if number && open > 0 && signs[ids[open]].bx.x0 - before > 1.5 * em {
                ids.truncate(open);
            }
        }
    }
    ids
}

/// A formula's ink, small type read larger (its pieces come apart better, its faint strokes
/// kept): the ink and how many times larger it is.
pub(crate) fn prepared_ink(pm: &tiny_skia::Pixmap) -> (Gray, f32) {
    let (_, lum) = colours(pm);
    let ink = ink_of(&lum);
    enlarged(degrained(&ink, false).unwrap_or(ink))
}

/// Ink of small type read larger (see `prepared_ink`).
fn enlarged(mut ink: Gray) -> (Gray, f32) {
    let mut zoom = 1.0f32;
    if let Some(t) = typical_height(&ink) {
        // (Not beyond a million and a half pixels: a large picture with small type is a page or a
        // drawing, slow to read larger.)
        let k = if t < knob("K3", 9.0) { 3 } else { 2 };
        let k = if ink.w * ink.h * k * k > 1_500_000 { 2 } else { k };
        if t < knob("SMALL", 16.0) && ink.w * ink.h * k * k <= 1_500_000 {
            if knob("LIFT", 0.0) > 0.0 {
                ink = lift_faint(&ink, knob("LIFT", 0.0), knob("FLOOR", 0.15));
            }
            ink = if knob("CUBIC", 1.0) > 0.5 { upscale_cubic(&ink, k) } else { upscale(&ink, k) };
            zoom = k as f32;
        }
    }
    (ink, zoom)
}

/// The paper's grain (a photo's, a scan's) taken out of the ink: what is no darker than most of
/// the paper and its usual spread counts as paper (`strong`: the ink above that made lighter
/// too, so only firm ink stays). None for a clean picture.
fn degrained(ink: &Gray, strong: bool) -> Option<Gray> {
    let mut s: Vec<f32> = ink.v.iter().step_by(5).copied().collect();
    if s.len() < 100 || knob("DEGRAIN", 1.0) < 0.5 {
        return None;
    }
    let mid = s.len() / 2;
    let m = *s.select_nth_unstable_by(mid, f32::total_cmp).1;
    let mut dev: Vec<f32> = s.iter().map(|v| (v - m).abs()).collect();
    let d = *dev.select_nth_unstable_by(mid, f32::total_cmp).1;
    let floor = m + knob("GRAINK", 5.0) * d;
    if floor < 0.04 {
        return None;
    }
    let mut ink = ink.clone();
    for v in ink.v.iter_mut() {
        if *v < floor {
            *v = 0.0;
        } else if strong {
            *v = ((*v - floor) / (1.0 - floor).max(0.2)).min(1.0);
        }
    }
    Some(ink)
}

/// The usual height of the ink's pieces (pixels), when it has some.
fn typical_height(ink: &Gray) -> Option<f32> {
    let mask: Vec<bool> = ink.v.iter().map(|v| *v >= INK).collect();
    let (comps, _) = components(&mask, ink.w, ink.h);
    let mut hs: Vec<f32> = comps.iter().filter(|c| c.bx.h() >= 3.0 && c.px.len() >= 4).map(|c| c.bx.h()).collect();
    if hs.is_empty() {
        return None;
    }
    hs.sort_by(f32::total_cmp);
    Some(hs[hs.len() / 2])
}

/// The picture `k` times larger (bilinear).
pub(crate) fn upscale(g: &Gray, k: usize) -> Gray {
    let (w, h) = (g.w * k, g.h * k);
    let mut out = Gray::new(w, h);
    for y in 0..h {
        let sy = ((y as f32 + 0.5) / k as f32 - 0.5).clamp(0.0, (g.h - 1) as f32);
        let (y0, fy) = (sy.floor() as usize, sy - sy.floor());
        let y1 = (y0 + 1).min(g.h - 1);
        for x in 0..w {
            let sx = ((x as f32 + 0.5) / k as f32 - 0.5).clamp(0.0, (g.w - 1) as f32);
            let (x0, fx) = (sx.floor() as usize, sx - sx.floor());
            let x1 = (x0 + 1).min(g.w - 1);
            out.v[y * w + x] = g.at(x0, y0) * (1.0 - fx) * (1.0 - fy) + g.at(x1, y0) * fx * (1.0 - fy) + g.at(x0, y1) * (1.0 - fx) * fy + g.at(x1, y1) * fx * fy;
        }
    }
    out
}

/// The picture `k` times larger, by a smooth curve through four pixels each way (Catmull-Rom):
/// edges stay sharper than with straight lines, and the paper between close strokes stays
/// lighter.
pub(crate) fn upscale_cubic(g: &Gray, k: usize) -> Gray {
    // For each new column (or row): its four old ones and their weights.
    let taps = |n_old: usize| -> Vec<([usize; 4], [f32; 4])> {
        (0..n_old * k)
            .map(|x| {
                let s = (x as f32 + 0.5) / k as f32 - 0.5;
                let i = s.floor();
                let t = s - i;
                let w = [(-t * t * t + 2.0 * t * t - t) / 2.0, (3.0 * t * t * t - 5.0 * t * t + 2.0) / 2.0, (-3.0 * t * t * t + 4.0 * t * t + t) / 2.0, (t * t * t - t * t) / 2.0];
                let at = |d: isize| (i as isize + d).clamp(0, n_old as isize - 1) as usize;
                ([at(-1), at(0), at(1), at(2)], w)
            })
            .collect()
    };
    let (tx, ty) = (taps(g.w), taps(g.h));
    let w = g.w * k;
    let mut rows = Gray::new(w, g.h);
    for y in 0..g.h {
        for (x, (i, wt)) in tx.iter().enumerate() {
            rows.v[y * w + x] = (0..4).map(|j| wt[j] * g.v[y * g.w + i[j]]).sum();
        }
    }
    let mut out = Gray::new(w, g.h * k);
    for (y, (i, wt)) in ty.iter().enumerate() {
        for x in 0..w {
            out.v[y * w + x] = (0..4).map(|j| wt[j] * rows.v[i[j] * w + x]).sum::<f32>().clamp(0.0, 1.0);
        }
    }
    out
}

/// Pictures of formulas and graphs made here, to check the reader with (the checks, the tests
/// and the screenshots).
pub(crate) mod samples {
    use super::*;
    use crate::text::FontDb;
    use tiny_skia::{Color, FillRule, Paint, Pixmap, Transform};

    pub(crate) fn system_fonts() -> (Vec<FaceInfo>, FontDb) {
        let faces = crate::text::scan_system();
        let mut db = FontDb::new();
        db.set_faces(faces.clone());
        (faces, db)
    }

    /// A small, steady random source.
    pub(crate) struct Rng(u64);
    impl Rng {
        pub(crate) fn next(&mut self) -> f32 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            (self.0 >> 40) as f32 / (1u64 << 24) as f32
        }
    }

    /// What a picture loses as a JPEG photo of a page: a little blur, noise, 8 × 8 blocks a
    /// shade apart, and the shades rounded.
    pub(crate) fn jpeg_like(pm: &mut Pixmap, seed: u64) {
        let (w, h) = (pm.width() as usize, pm.height() as usize);
        let mut rng = Rng(seed.max(1).wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let src: Vec<[f32; 3]> = pm.pixels().iter().map(|p| [p.red() as f32, p.green() as f32, p.blue() as f32]).collect();
        let blocks: Vec<f32> = (0..(w / 8 + 1) * (h / 8 + 1)).map(|_| (rng.next() - 0.5) * 8.0).collect();
        let data = pm.data_mut();
        for y in 0..h {
            for x in 0..w {
                let mut c = [0.0f32; 3];
                let mut n = 0.0;
                for (dx, dy, k) in [(0i32, 0i32, 4.0f32), (1, 0, 1.0), (-1, 0, 1.0), (0, 1, 1.0), (0, -1, 1.0)] {
                    let (xx, yy) = (x as i32 + dx, y as i32 + dy);
                    if xx < 0 || yy < 0 || xx >= w as i32 || yy >= h as i32 {
                        continue;
                    }
                    let s = src[yy as usize * w + xx as usize];
                    for i in 0..3 {
                        c[i] += s[i] * k;
                    }
                    n += k;
                }
                let b = blocks[(y / 8) * (w / 8 + 1) + x / 8];
                let noise = (rng.next() + rng.next() - 1.0) * 14.0;
                for i in 0..3 {
                    let v = c[i] / n + b + noise;
                    data[(y * w + x) * 4 + i] = ((v / 6.0).round() * 6.0).clamp(0.0, 255.0) as u8;
                }
                data[(y * w + x) * 4 + 3] = 255;
            }
        }
    }

    /// A formula drawn by the Math mode, `px` pixels per point, black on white.
    pub(crate) fn render_formula(db: &FontDb, src: &str, family: Option<&str>, px: f32) -> Option<Pixmap> {
        let mut f = crate::mathobj::Formula::new(src, 24.0, db);
        if let Some(fam) = family {
            f.family = fam.to_string();
        }
        let b = f.build(db);
        if b.error.is_some() {
            return None;
        }
        let path = crate::render::to_skia_path(&b.path)?;
        let m = 10.0;
        let mut pm = Pixmap::new((b.w as f32 * px + 2.0 * m).ceil() as u32, (b.h as f32 * px + 2.0 * m).ceil() as u32)?;
        pm.fill(Color::WHITE);
        let mut paint = Paint { anti_alias: true, ..Default::default() };
        paint.set_color_rgba8(0, 0, 0, 255);
        pm.fill_path(&path, &paint, FillRule::Winding, Transform::from_row(px, 0.0, 0.0, px, m, m), None);
        Some(pm)
    }

    /// A picture turned by `deg` degrees (a page photographed a little askew), on white.
    pub(crate) fn tilted(pm: &Pixmap, deg: f32) -> Option<Pixmap> {
        let (w, h) = (pm.width() as f32, pm.height() as f32);
        let (s, c) = deg.to_radians().sin_cos();
        let (nw, nh) = ((w * c.abs() + h * s.abs()).ceil() + 4.0, (w * s.abs() + h * c.abs()).ceil() + 4.0);
        let mut out = Pixmap::new(nw as u32, nh as u32)?;
        out.fill(Color::WHITE);
        let tr = Transform::from_translate(-w / 2.0, -h / 2.0).post_rotate(deg).post_translate(nw / 2.0, nh / 2.0);
        out.draw_pixmap(0, 0, pm.as_ref(), &tiny_skia::PixmapPaint { quality: tiny_skia::FilterQuality::Bicubic, ..Default::default() }, tr, None);
        Some(out)
    }

    /// A graph as the Gráfica tab draws it (plot.rs), `px` pixels per point, its numbers in the
    /// interface's family.
    pub(crate) fn graph_picture(db: &FontDb, p: &crate::plot::Plot, px: f32) -> Option<Pixmap> {
        let prims = crate::plot::build(p);
        let mut pm = Pixmap::new((p.w as f32 * px).ceil() as u32, (p.h as f32 * px).ceil() as u32)?;
        pm.fill(Color::WHITE);
        let tr = Transform::from_scale(px, px);
        let paint = |c: [u8; 4]| {
            let mut pt = Paint { anti_alias: true, ..Default::default() };
            pt.set_color_rgba8(c[0], c[1], c[2], c[3]);
            pt
        };
        for (path, col) in &prims.fills {
            if let Some(sp) = crate::render::to_skia_path(path) {
                pm.fill_path(&sp, &paint(*col), FillRule::Winding, tr, None);
            }
        }
        for (path, col, width, dashed) in &prims.lines {
            if let Some(sp) = crate::render::to_skia_path(path) {
                let mut st = tiny_skia::Stroke { width: *width as f32, line_cap: tiny_skia::LineCap::Round, line_join: tiny_skia::LineJoin::Round, ..Default::default() };
                if *dashed {
                    st.dash = tiny_skia::StrokeDash::new(vec![4.0, 3.0], 0.0);
                }
                pm.stroke_path(&sp, &paint(*col), &st, tr, None);
            }
        }
        let face = db.face(&crate::text::sans_family(db), "Regular")?;
        for t in &prims.texts {
            let glyphs = face.shape(&t.text);
            let width: f64 = glyphs.iter().map(|g| g.adv).sum::<f64>() * t.size;
            let mut x = match t.align {
                crate::plot::Align::Left => t.at.x,
                crate::plot::Align::Center => t.at.x - width / 2.0,
                crate::plot::Align::Right => t.at.x - width,
            };
            for g in glyphs.iter() {
                if let Some(gp) = face.glyph_path(g.gid) {
                    let s = t.size as f32;
                    let at = tr.pre_concat(Transform::from_row(s, 0.0, 0.0, s, (x + g.dx * t.size) as f32, (t.at.y - g.dy * t.size) as f32));
                    pm.fill_path(&gp, &paint(t.color), FillRule::Winding, at, None);
                }
                x += g.adv * t.size;
            }
        }
        Some(pm)
    }

    /// LaTeX compared loosely: no spaces, one-character scripts without braces.
    pub(crate) fn loose(s: &str) -> String {
        let cs: Vec<char> = s.chars().filter(|c| !c.is_whitespace()).collect();
        let mut out = String::new();
        let mut i = 0;
        while i < cs.len() {
            if (cs[i] == '^' || cs[i] == '_') && cs.get(i + 1) == Some(&'{') && cs.get(i + 3) == Some(&'}') && cs[i + 2].is_ascii_alphanumeric() {
                out.push(cs[i]);
                out.push(cs[i + 2]);
                i += 4;
                continue;
            }
            out.push(cs[i]);
            i += 1;
        }
        out
    }

    /// How far a function read is from the one drawn, across the view (share of its height).
    pub(crate) fn gap(expr: &str, truth: &str, x: [f64; 2], y: [f64; 2]) -> f64 {
        let (Ok(e), Ok(t)) = (crate::plot::parse(expr), crate::plot::parse(truth)) else { return f64::INFINITY };
        let mut worst: f64 = 0.0;
        for i in 0..=200 {
            let xv = x[0] + (x[1] - x[0]) * i as f64 / 200.0;
            let tv = crate::plot::eval(&t, xv, 0.0, xv);
            if !tv.is_finite() || tv < y[0] || tv > y[1] {
                continue;
            }
            let v = crate::plot::eval(&e, xv, 0.0, xv);
            worst = worst.max(if v.is_finite() { (v - tv).abs() / (y[1] - y[0]) } else { 1.0 });
        }
        worst
    }

    /// The self-test's checks: formulas drawn by the Math mode (one as a noisy photo) and a
    /// graph drawn by the Gráfica tab, read back.
    pub(crate) fn checks() -> Vec<(String, bool)> {
        let (faces, db) = system_fonts();
        let family = crate::mathobj::default_family(&db);
        let mut out = vec![];
        for (src, px, noise) in [("x = \\frac{-b \\pm \\sqrt{b^2 - 4ac}}{2a}", 2.0f32, false), ("\\sum_{i=1}^{n} i^2 = \\frac{n(n + 1)(2n + 1)}{6}", 1.2, true), ("\\int_0^{\\pi} \\sin x \\, dx = 2", 1.5, false)] {
            let got = render_formula(&db, src, None, px)
                .map(|mut pm| {
                    if noise {
                        jpeg_like(&mut pm, 3);
                    }
                    match read(&pm, &faces, &family) {
                        Reading::Formula { latex, .. } => latex,
                        other => format!("{other:?}"),
                    }
                })
                .unwrap_or_default();
            out.push((format!("Math: leer la fórmula de una imagen{} («{got}»)", if noise { " fotografiada" } else { "" }), loose(&got) == loose(src)));
        }
        let f = |e: &str, c: usize| crate::plot::PlotFn { expr: e.into(), color: crate::plot::COLORS[c], ..Default::default() };
        let p = crate::plot::Plot { functions: vec![f("x^2 − 2", 0), f("2sin(x)", 1)], x: [-4.0, 4.0], y: [-3.0, 6.0], ..Default::default() };
        let (desc, ok) = match graph_picture(&db, &p, 2.0).map(|pm| read(&pm, &faces, &family)) {
            Some(Reading::Graph { functions, x, y, .. }) => {
                let near = |truth: &str| functions.iter().any(|(e, _)| gap(e, truth, p.x, p.y) < 0.03);
                let view = (x[0] - p.x[0]).abs() < 0.2 && (x[1] - p.x[1]).abs() < 0.2 && (y[0] - p.y[0]).abs() < 0.2 && (y[1] - p.y[1]).abs() < 0.2;
                (functions.iter().map(|f| f.0.clone()).collect::<Vec<_>>().join("; "), functions.len() == 2 && near("x^2 − 2") && near("2sin(x)") && view)
            }
            other => (format!("{other:?}"), false),
        };
        out.push((format!("Math: leer una gráfica de una imagen (escala, funciones: {desc})"), ok));
        out
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::samples::*;
    use super::*;

    pub(crate) const FORMULAS: [&str; 26] = [
        "x^2 + y^2 = r^2",
        "\\frac{a + b}{c}",
        "x = \\frac{-b \\pm \\sqrt{b^2 - 4ac}}{2a}",
        "\\sum_{i=1}^{n} i^2",
        "\\int_0^1 x^2 dx",
        "e^{i\\pi} + 1 = 0",
        "\\alpha + \\beta = \\gamma",
        "\\sqrt{x + 1}",
        "\\sqrt[3]{8} = 2",
        "a_n = a_1 + (n - 1)d",
        "\\sin^2 x + \\cos^2 x = 1",
        "\\lim_{x \\to 0} \\frac{\\sin x}{x} = 1",
        "f(x) = 3x^2 - 2x + 1",
        "\\left( \\frac{a}{b} \\right)^2",
        "\\Delta y = m \\Delta x",
        "\\frac{\\partial f}{\\partial x}",
        "A = \\pi r^2",
        "\\begin{pmatrix} a & b \\\\ c & d \\end{pmatrix}",
        "a \\neq b",
        "\\prod_{k=1}^{n} k = n!",
        "y = mx + b",
        "E = mc^2",
        "\\frac{1}{2} + \\frac{1}{3} = \\frac{5}{6}",
        "x \\leq 2y",
        "\\theta = 2\\pi",
        "\\log_2 8 = 3",
    ];

    /// Harder ones: longer, nested fractions and roots, sums and integrals with both limits,
    /// matrices and cases, Greek, scripts with both indexes, primes, absolute values,
    /// derivatives and limits.
    pub(crate) const HARD: [&str; 30] = [
        "\\frac{d}{dx} x^n = nx^{n - 1}",
        "\\int_0^{\\infty} e^{-x^2} dx = \\frac{\\sqrt{\\pi}}{2}",
        "\\sum_{k=0}^{\\infty} \\frac{x^k}{k!} = e^x",
        "\\lim_{n \\to \\infty} \\left(1 + \\frac{1}{n}\\right)^n = e",
        "\\sqrt{1 + \\sqrt{x}}",
        "\\frac{1}{1 + \\frac{1}{x}}",
        "\\begin{bmatrix} 1 & 0 & 0 \\\\ 0 & 1 & 0 \\\\ 0 & 0 & 1 \\end{bmatrix}",
        "|x - a| < \\delta",
        "f'(x) = 2x",
        "x_i^2 + y_j^2 = 1",
        "\\sigma = \\sqrt{\\frac{1}{N} \\sum_{i=1}^{N} (x_i - \\mu)^2}",
        "\\cos(\\alpha + \\beta) = \\cos\\alpha \\cos\\beta - \\sin\\alpha \\sin\\beta",
        "\\frac{\\partial^2 u}{\\partial t^2} = c^2 \\frac{\\partial^2 u}{\\partial x^2}",
        "a^2 - b^2 = (a + b)(a - b)",
        "\\det(A - \\lambda I) = 0",
        "\\int_a^b f(x) \\, dx = F(b) - F(a)",
        "e^{i\\theta} = \\cos\\theta + i\\sin\\theta",
        "\\Gamma(n) = (n - 1)!",
        "\\lim_{x \\to 0} \\frac{1 - \\cos x}{x^2} = \\frac{1}{2}",
        "y'' + \\omega^2 y = 0",
        "\\begin{vmatrix} a & b \\\\ c & d \\end{vmatrix} = ad - bc",
        "\\sqrt[n]{a^m} = a^{\\frac{m}{n}}",
        "\\log_b x = \\frac{\\ln x}{\\ln b}",
        "\\tan\\theta = \\frac{\\sin\\theta}{\\cos\\theta}",
        "\\int_0^{2\\pi} \\sin^2 t \\, dt = \\pi",
        "\\sum_{i=1}^{n} \\sum_{j=1}^{m} a_{ij}",
        "\\lambda^2 - 3\\lambda + 2 = 0",
        "\\frac{a}{b} \\cdot \\frac{c}{d} = \\frac{ac}{bd}",
        "|x| = \\begin{cases} x & x \\geq 0 \\\\ -x & x < 0 \\end{cases}",
        "\\vec{F} = m\\vec{a}",
    ];

    /// Reads each formula of a list at a size (and with noise, in a family); returns how many
    /// were read exactly, how many were tried, what went wrong and the slowest reading (ms).
    pub(crate) fn formula_round(faces: &[FaceInfo], db: &FontDb, family: &str, list: &[&str], render_family: Option<&str>, px: f32, noise: bool, tilt: f32) -> (usize, usize, Vec<String>, u128) {
        let mut ok = 0;
        let mut n = 0;
        let mut wrong = vec![];
        let mut slowest = 0;
        for (i, src) in list.iter().enumerate() {
            let Some(mut pm) = render_formula(db, src, render_family, px) else {
                wrong.push(format!("  ? {src}: no se pudo dibujar"));
                continue;
            };
            if tilt != 0.0 {
                // Turned one way and the other.
                let Some(t) = tilted(&pm, if i % 2 == 0 { tilt } else { -tilt }) else { continue };
                pm = t;
            }
            if noise {
                jpeg_like(&mut pm, i as u64 + 7);
            }
            n += 1;
            let t = std::time::Instant::now();
            let got = match read(&pm, faces, family) {
                Reading::Formula { latex, .. } => latex,
                other => format!("{other:?}"),
            };
            let dt = t.elapsed().as_millis();
            slowest = slowest.max(dt);
            if loose(&got) == loose(src) {
                ok += 1;
            } else {
                wrong.push(format!("  ✗ [{px} px/pt{}{}{}] {src}  →  {got}   ({dt} ms)", if noise { ", ruido" } else { "" }, if tilt != 0.0 { format!(", girada {tilt}°") } else { String::new() }, render_family.map(|f| format!(", {f}")).unwrap_or_default()));
            }
        }
        (ok, n, wrong, slowest)
    }

    /// The report's rounds: (name, list, family drawn in, pixels per point, noise). ROUNDS
    /// (names apart by commas, or their starts) keeps some.
    fn rounds(db: &FontDb) -> Vec<(String, &'static [&'static str], Option<&'static str>, f32, bool, f32)> {
        let mut out = vec![];
        let sets: [(&str, &'static [&'static str]); 2] = [("b", &FORMULAS), ("h", &HARD)];
        for (set, list) in sets {
            for (px, noise, tilt) in [(1.0f32, false, 0.0f32), (2.0, false, 0.0), (0.6, false, 0.0), (1.5, true, 0.0), (0.8, true, 0.0), (0.5, false, 0.0), (1.5, false, 3.0), (1.2, true, 1.5)] {
                out.push((format!("{set}{px}{}{}", if noise { "n" } else { "" }, if tilt != 0.0 { format!("t{tilt}") } else { String::new() }), list, None, px, noise, tilt));
            }
            for other in ["Georgia", "Palatino", "Helvetica Neue", "Baskerville", "Charter", "Iowan Old Style", "Hoefler Text"] {
                if db.has_family(other) {
                    out.push((format!("{set}-{other}"), list, Some(other), 1.5, false, 0.0));
                }
            }
        }
        let keep = std::env::var("ROUNDS").unwrap_or_default();
        if !keep.is_empty() {
            out.retain(|r| keep.split(',').any(|k| r.0.starts_with(k.trim())));
        }
        out
    }

    #[test]
    #[ignore]
    fn formulas_report() {
        let (faces, db) = system_fonts();
        let family = crate::mathobj::default_family(&db);
        let t = std::time::Instant::now();
        let tm = templates(&faces, &family);
        println!("familia: {family}; {} dibujos de signos en {} ms", tm.list.len(), t.elapsed().as_millis());
        // How long a reading takes, one after another.
        if std::env::var("NOTIME").is_err() {
            let t = std::time::Instant::now();
            let (_, n, _, slowest) = formula_round(&faces, &db, &family, &HARD, None, 1.5, false, 0.0);
            println!("tiempo: {} ms por fórmula (la más lenta {slowest} ms)", t.elapsed().as_millis() / n.max(1) as u128);
        }
        // The rounds side by side, each with its own fonts.
        let all = rounds(&db);
        let results: Vec<(usize, usize, Vec<String>, u128)> = std::thread::scope(|s| {
            let work: Vec<_> = all
                .iter()
                .map(|(_, list, fam, px, noise, tilt)| {
                    let (faces, family) = (&faces, &family);
                    s.spawn(move || {
                        let mut db = FontDb::new();
                        db.set_faces(faces.to_vec());
                        formula_round(faces, &db, family, list, *fam, *px, *noise, *tilt)
                    })
                })
                .collect();
            work.into_iter().map(|h| h.join().unwrap()).collect()
        });
        let quiet = std::env::var("QUIET").is_ok();
        for ((name, ..), (_, _, wrong, _)) in all.iter().zip(&results) {
            if !quiet && !wrong.is_empty() {
                println!("— {name}");
                for w in wrong {
                    println!("{w}");
                }
            }
        }
        let mut total = (0, 0);
        for ((name, ..), (ok, n, _, slowest)) in all.iter().zip(&results) {
            println!("{name:<20} {ok:>2}/{n}   ({slowest} ms)");
            total = (total.0 + ok, total.1 + n);
        }
        println!("total {}/{}", total.0, total.1);
    }

    /// Packs the outlines of the signs in the classic look (assets/mathocr/latin-modern-math-
    /// signs.bin) from Latin Modern Math (LMM: the font file's path): the signs the reader knows,
    /// letters upright and in math italic, and the larger sizes of big operators, roots and
    /// delimiters (from the font's math table).
    #[test]
    #[ignore]
    fn pack_classic_signs() {
        struct Rec(Vec<u8>, u16);
        impl Rec {
            fn pt(&mut self, x: f32, y: f32) {
                self.0.extend_from_slice(&(x.round().clamp(-32768.0, 32767.0) as i16).to_le_bytes());
                self.0.extend_from_slice(&(y.round().clamp(-32768.0, 32767.0) as i16).to_le_bytes());
            }
        }
        impl ttf_parser::OutlineBuilder for Rec {
            fn move_to(&mut self, x: f32, y: f32) {
                self.0.push(0);
                self.pt(x, y);
                self.1 += 1;
            }
            fn line_to(&mut self, x: f32, y: f32) {
                self.0.push(1);
                self.pt(x, y);
                self.1 += 1;
            }
            fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
                self.0.push(2);
                self.pt(x1, y1);
                self.pt(x, y);
                self.1 += 1;
            }
            fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
                self.0.push(3);
                self.pt(x1, y1);
                self.pt(x2, y2);
                self.pt(x, y);
                self.1 += 1;
            }
            fn close(&mut self) {
                self.0.push(4);
                self.1 += 1;
            }
        }
        let bytes = std::fs::read(std::env::var("LMM").expect("LMM: la ruta de Latin Modern Math")).unwrap();
        let face = ttf_parser::Face::parse(&bytes, 0).unwrap();
        let italic_of = |c: char| -> Option<char> {
            match c {
                'h' => Some('\u{210E}'),
                'a'..='z' => char::from_u32(0x1D44E + (c as u32 - 'a' as u32)),
                'A'..='Z' => char::from_u32(0x1D434 + (c as u32 - 'A' as u32)),
                'ϵ' => Some('\u{1D716}'),
                'ϕ' => Some('\u{1D719}'),
                '∂' => Some('\u{1D715}'),
                'α'..='ω' => char::from_u32(0x1D6FC + (c as u32 - 'α' as u32)),
                _ => None,
            }
        };
        let math = face.tables().math;
        let (mut body, mut count) = (vec![], 0u32);
        let mut put = |ch: char, italic: bool, size: u8, gid: ttf_parser::GlyphId| {
            let mut r = Rec(vec![], 0);
            if face.outline_glyph(gid, &mut r).is_some() {
                body.extend_from_slice(&(ch as u32).to_le_bytes());
                body.extend_from_slice(&[italic as u8, size]);
                body.extend_from_slice(&r.1.to_le_bytes());
                body.extend_from_slice(&r.0);
                count += 1;
            }
        };
        let mut chars: Vec<char> = classes().iter().map(|c| c.ch).filter(|c| *c != '−').collect();
        chars.dedup();
        for c in chars {
            let kind = classes()[class_of(c).unwrap()].kind;
            let up = face.glyph_index(c);
            if let Some(g) = up {
                put(c, false, 0, g);
            }
            if matches!(kind, K::Lower | K::Upper | K::Greek) || c == '∂' {
                if let Some(g) = italic_of(c).and_then(|i| face.glyph_index(i)) {
                    put(c, true, 0, g);
                }
            }
            if matches!(kind, K::Big | K::Root | K::Open | K::Close | K::Fence) {
                if let (Some(g), Some(v)) = (up, math.and_then(|m| m.variants)) {
                    if let Some(cons) = v.vertical_constructions.get(g) {
                        let mut size = 1u8;
                        for var in cons.variants {
                            if var.variant_glyph != g && size <= 4 {
                                put(c, false, size, var.variant_glyph);
                                size += 1;
                            }
                        }
                    }
                }
            }
        }
        let mut data: Vec<u8> = "Contornos de signos de Latin Modern Math 1.959 (GUST Font License; ver GUST-FONT-LICENSE.txt), solo para reconocer signos al leer fórmulas en imágenes. No es la fuente original ni sirve como fuente.".as_bytes().to_vec();
        data.push(0);
        data.extend_from_slice(&face.units_per_em().to_le_bytes());
        data.extend_from_slice(&count.to_le_bytes());
        data.extend_from_slice(&body);
        let packed = miniz_oxide::deflate::compress_to_vec_zlib(&data, 10);
        std::fs::write(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/mathocr/latin-modern-math-signs.bin"), &packed).unwrap();
        println!("{count} signos, {} bytes", packed.len());
    }

    /// The signs found in formulas (FORMULA: sources apart by «;;», each «@px» and «!» for
    /// noise at its end, «#family» to draw it in another family). DUMP=x0,y0,x1,y1 prints the
    /// ink of that part of the (enlarged) picture.
    #[test]
    #[ignore]
    fn formula_signs() {
        let (faces, db) = system_fonts();
        let family = crate::mathobj::default_family(&db);
        let tm = templates(&faces, &family);
        let all = std::env::var("FORMULA").unwrap_or_else(|_| "y = mx + b@1".into());
        for (n, one) in all.split(";;").enumerate() {
            let (one, fam) = match one.split_once('#') {
                Some((a, b)) => (a, Some(b.trim())),
                None => (one, None),
            };
            let (one, tilt) = match one.split_once('%') {
                Some((a, b)) => (a, b.trim().parse().unwrap_or(0.0f32)),
                None => (one, 0.0),
            };
            let noise = one.ends_with('!');
            let one = one.trim_end_matches('!');
            let (src, px) = one.rsplit_once('@').map(|(s, p)| (s.trim(), p.parse().unwrap_or(1.0))).unwrap_or((one.trim(), 1.0f32));
            let Some(mut pm) = render_formula(&db, src, fam, px) else { continue };
            if tilt != 0.0 {
                let Some(t) = tilted(&pm, tilt) else { continue };
                pm = t;
            }
            if noise {
                jpeg_like(&mut pm, std::env::var("SEED").ok().and_then(|s| s.parse().ok()).unwrap_or(7));
            }
            let _ = pm.save_png(format!("/tmp/mathocr-signs-{n}.png"));
            let (ink, zoom) = prepared_ink(&pm);
            if let Ok(d) = std::env::var("DUMP") {
                let v: Vec<usize> = d.split(',').filter_map(|x| x.trim().parse().ok()).collect();
                if v.len() == 4 {
                    for y in v[1]..v[3].min(ink.h) {
                        let row: String = (v[0]..v[2].min(ink.w)).map(|x| {
                            let a = ink.at(x, y);
                            // DIGITS: the ink in tenths.
                            if std::env::var("DIGITS").is_ok() {
                                if a < 0.08 { ' ' } else { char::from_digit(((a * 10.0) as u32).min(9), 10).unwrap_or('9') }
                            } else if a >= INK { '#' } else if a >= 0.18 { '+' } else if a >= 0.08 { '.' } else { ' ' }
                        }).collect();
                        println!("{y:>4} {row}");
                    }
                }
            }
            let page = signs_of(&ink, &tm, zoom > 1.0).unwrap();
            println!("— {src} @{px}{}: ×{zoom}, em {}", if noise { " ruido" } else { "" }, page.em);
            for s in &page.signs {
                let alts: Vec<String> = s.alts.iter().take(4).map(|a| format!("{}{} {:.2}", classes()[a.0].ch, if a.2 { "" } else { "ᵢ" }, a.1)).collect();
                println!("{:>6.1} {:>6.1} {:>5.1}×{:<5.1} {}  {}", s.bx.x0, s.bx.y0, s.bx.w(), s.bx.h(), classes()[s.class].ch, alts.join(" | "));
            }
            println!("  →  {:?}", read(&pm, &faces, &family));
        }
    }
}

#[cfg(test)]
mod graph_tests {
    use super::samples::*;
    use super::*;
    use crate::plot::{Plot, PlotFn, COLORS};

    /// (functions drawn, x, y, grid, in black, pixels per point)
    pub(crate) fn cases() -> Vec<(Vec<&'static str>, [f64; 2], [f64; 2], bool, bool, f32)> {
        vec![
            (vec!["x^2 − 2"], [-4.0, 4.0], [-3.0, 6.0], true, false, 2.0),
            (vec!["2sin(x)"], [-6.0, 6.0], [-3.0, 3.0], false, true, 2.0),
            (vec!["0,5x + 1"], [-6.0, 6.0], [-4.0, 4.0], true, false, 1.5),
            (vec!["e^(0,5x)"], [-4.0, 4.0], [-1.0, 8.0], true, false, 2.0),
            (vec!["ln(x)"], [0.0, 8.0], [-3.0, 3.0], false, false, 2.0),
            (vec!["√x"], [-1.0, 9.0], [-1.0, 4.0], true, true, 2.0),
            (vec!["x^3 − 3x"], [-3.0, 3.0], [-4.0, 4.0], false, true, 1.0),
            (vec!["3/x"], [-6.0, 6.0], [-6.0, 6.0], true, false, 2.0),
            (vec!["cos(2x) + 1"], [-4.0, 4.0], [-1.0, 3.0], true, false, 2.0),
            (vec!["x^2", "2x + 1"], [-4.0, 4.0], [-2.0, 10.0], true, false, 2.0),
            (vec!["−0,5x^2 + 3"], [-5.0, 5.0], [-6.0, 4.0], false, true, 1.5),
        ]
    }

    #[test]
    #[ignore]
    fn graphs_report() {
        let (faces, db) = system_fonts();
        let family = crate::mathobj::default_family(&db);
        let mut good = 0;
        let all = cases();
        for (k, (fns, x, y, grid, black, px)) in all.iter().enumerate() {
            let functions = fns.iter().enumerate().map(|(i, e)| PlotFn { expr: e.to_string(), color: if *black { [0x1D, 0x1D, 0x1F, 255] } else { COLORS[i % 6] }, ..Default::default() }).collect();
            let p = Plot { functions, x: *x, y: *y, grid: *grid, ..Default::default() };
            let Some(mut pm) = graph_picture(&db, &p, *px) else { continue };
            if k % 3 == 2 {
                jpeg_like(&mut pm, k as u64 + 3);
            }
            if std::env::var("PLOTREAD_DEBUG").is_ok() {
                let _ = pm.save_png(format!("/tmp/plotread-{k}.png"));
            }
            let t = std::time::Instant::now();
            let r = read(&pm, &faces, &family);
            let dt = t.elapsed().as_millis();
            match r {
                Reading::Graph { functions, x: rx, y: ry, grid: g, note, .. } => {
                    let mut ok = functions.len() == fns.len() && g == *grid;
                    let mut gaps = vec![];
                    for f in fns {
                        let best = functions.iter().map(|(e, _)| gap(e, f, *x, *y)).fold(f64::INFINITY, f64::min);
                        gaps.push(format!("{:.3}", best));
                        ok &= best < 0.03;
                    }
                    let view = (rx[0] - x[0]).abs().max((rx[1] - x[1]).abs()) / (x[1] - x[0]) + (ry[0] - y[0]).abs().max((ry[1] - y[1]).abs()) / (y[1] - y[0]);
                    ok &= view < 0.05;
                    if ok {
                        good += 1;
                    }
                    println!("{} {fns:?} → {:?}  vista x {rx:.2?} y {ry:.2?} rejilla {g}  huecos {gaps:?} {note:?} ({dt} ms)", if ok { "✓" } else { "✗" }, functions.iter().map(|f| f.0.clone()).collect::<Vec<_>>());
                }
                other => println!("✗ {fns:?} → {other:?} ({dt} ms)"),
            }
        }
        println!("gráficas: {good}/{}", all.len());
    }
}

/// Reading realistic pictures made outside this program (REAL_DIR, /tmp/math3-real by default):
/// formulas typeset by web pages (classic math fonts), word processors and other math fonts, and
/// graphs drawn in the styles of spreadsheets, plotting tools and textbooks; each as it is, as a
/// JPEG, smaller, and as a photo of a page (askew, uneven light, blur, noise, JPEG).
#[cfg(test)]
pub(crate) mod real_tests {
    use super::samples::*;
    use super::*;
    use tiny_skia::Pixmap;

    /// A small, steady random source.
    pub(crate) struct R(pub u64);
    impl R {
        pub(crate) fn next(&mut self) -> f32 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            (self.0 >> 40) as f32 / (1u64 << 24) as f32
        }
    }

    pub(crate) fn real_dir() -> String {
        std::env::var("REAL_DIR").unwrap_or_else(|_| "/tmp/math3-real".into())
    }

    pub(crate) fn pixmap_of(p: &crate::imgformats::Picture) -> Option<Pixmap> {
        let mut pm = Pixmap::new(p.w, p.h)?;
        for (d, s) in pm.data_mut().chunks_exact_mut(4).zip(p.rgba.chunks_exact(4)) {
            let a = s[3] as u32;
            for k in 0..3 {
                d[k] = ((s[k] as u32 * a + 127) / 255) as u8;
            }
            d[3] = s[3];
        }
        Some(pm)
    }

    fn px(pm: &Pixmap, x: usize, y: usize) -> [u8; 3] {
        let i = (y * pm.width() as usize + x) * 4;
        let d = pm.data();
        [d[i], d[i + 1], d[i + 2]]
    }

    /// Part of a picture (outside it: `bg`).
    pub(crate) fn crop(pm: &Pixmap, x0: i64, y0: i64, w: u32, h: u32, bg: [u8; 3]) -> Option<Pixmap> {
        let mut out = Pixmap::new(w.max(1), h.max(1))?;
        let (pw, ph) = (pm.width() as i64, pm.height() as i64);
        let src = pm.data().to_vec();
        let data = out.data_mut();
        for y in 0..h as i64 {
            for x in 0..w as i64 {
                let (sx, sy) = (x0 + x, y0 + y);
                let o = ((y * w as i64 + x) * 4) as usize;
                if sx >= 0 && sy >= 0 && sx < pw && sy < ph {
                    let i = ((sy * pw + sx) * 4) as usize;
                    data[o..o + 4].copy_from_slice(&src[i..i + 4]);
                } else {
                    data[o..o + 4].copy_from_slice(&[bg[0], bg[1], bg[2], 255]);
                }
            }
        }
        Some(out)
    }

    /// The box of what differs from the ground colour in a part of the picture.
    pub(crate) fn content_box(pm: &Pixmap, y0: usize, y1: usize, bg: [u8; 3]) -> Option<(usize, usize, usize, usize)> {
        let (mut a, mut b, mut c, mut d) = (usize::MAX, usize::MAX, 0, 0);
        for y in y0..y1.min(pm.height() as usize) {
            for x in 0..pm.width() as usize {
                let p = px(pm, x, y);
                if (0..3).any(|k| (p[k] as i32 - bg[k] as i32).abs() > 48) {
                    (a, b, c, d) = (a.min(x), b.min(y), c.max(x), d.max(y));
                }
            }
        }
        (a != usize::MAX).then_some((a, b, c + 1, d + 1))
    }

    pub(crate) fn hex(s: &str) -> [u8; 3] {
        let s = s.trim_start_matches('#');
        let v: Vec<u8> = if s.len() == 3 { s.chars().map(|c| (c.to_digit(16).unwrap_or(0) * 17) as u8).collect() } else { (0..3).map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).unwrap_or(0)).collect() };
        [v[0], v[1], v[2]]
    }

    /// A real JPEG of the picture, read back.
    pub(crate) fn jpeg(pm: &Pixmap, q: u8) -> Pixmap {
        let pic = crate::imgformats::Picture::from_pixmap(pm);
        crate::imgformats::encode_jpeg(&pic, 72.0, q).ok().and_then(|b| crate::imgformats::decode(&b, "jpg").ok()).and_then(|p| pixmap_of(&p)).unwrap_or_else(|| pm.clone())
    }

    /// The picture `k` times its size (a box filter down, straight lines up).
    pub(crate) fn resized(pm: &Pixmap, k: f32) -> Pixmap {
        let (w, h) = (((pm.width() as f32 * k).round() as u32).max(2), ((pm.height() as f32 * k).round() as u32).max(2));
        let mut out = Pixmap::new(w, h).unwrap();
        let paint = tiny_skia::PixmapPaint { quality: tiny_skia::FilterQuality::Bilinear, ..Default::default() };
        if k < 1.0 {
            // Averaged first, so nothing thin is skipped.
            let r = (1.0 / k).round().max(1.0) as usize;
            let (sw, sh) = (pm.width() as usize, pm.height() as usize);
            let mut avg = Pixmap::new(sw as u32, sh as u32).unwrap();
            {
                let src = pm.data();
                let dst = avg.data_mut();
                for y in 0..sh {
                    for x in 0..sw {
                        let mut s = [0u32; 4];
                        let mut n = 0;
                        for yy in y.saturating_sub(r / 2)..(y + (r + 1) / 2).min(sh) {
                            for xx in x.saturating_sub(r / 2)..(x + (r + 1) / 2).min(sw) {
                                for c in 0..4 {
                                    s[c] += src[(yy * sw + xx) * 4 + c] as u32;
                                }
                                n += 1;
                            }
                        }
                        for c in 0..4 {
                            dst[(y * sw + x) * 4 + c] = (s[c] / n.max(1)) as u8;
                        }
                    }
                }
            }
            out.draw_pixmap(0, 0, avg.as_ref(), &paint, tiny_skia::Transform::from_scale(k, k), None);
        } else {
            out.draw_pixmap(0, 0, pm.as_ref(), &paint, tiny_skia::Transform::from_scale(k, k), None);
        }
        out
    }

    /// A photo of the page: a little askew, light uneven across it and a little warm, a soft
    /// blur, grain, saved as a JPEG.
    pub(crate) fn photo(pm: &Pixmap, seed: u64) -> Pixmap {
        let mut rng = R(seed.max(1).wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let corner = px(pm, 0, 0);
        let deg = (rng.next() - 0.5) * 5.0;
        let (w, h) = (pm.width() as f32, pm.height() as f32);
        let (s, c) = deg.to_radians().sin_cos();
        let (nw, nh) = ((w * c.abs() + h * s.abs()).ceil() + 8.0, (w * s.abs() + h * c.abs()).ceil() + 8.0);
        let mut out = Pixmap::new(nw as u32, nh as u32).unwrap();
        out.fill(tiny_skia::Color::from_rgba8(corner[0], corner[1], corner[2], 255));
        let tr = tiny_skia::Transform::from_translate(-w / 2.0, -h / 2.0).post_rotate(deg).post_translate(nw / 2.0, nh / 2.0);
        out.draw_pixmap(0, 0, pm.as_ref(), &tiny_skia::PixmapPaint { quality: tiny_skia::FilterQuality::Bicubic, ..Default::default() }, tr, None);
        let (ow, oh) = (out.width() as usize, out.height() as usize);
        let src: Vec<u8> = out.data().to_vec();
        let (gx, gy) = (rng.next() - 0.5, rng.next() - 0.5);
        let dark = 0.12 + 0.18 * rng.next();
        let data = out.data_mut();
        for y in 0..oh {
            for x in 0..ow {
                let mut v = [0.0f32; 3];
                for (dx, dy, k) in [(0i32, 0i32, 4.0f32), (1, 0, 2.0), (-1, 0, 2.0), (0, 1, 2.0), (0, -1, 2.0), (1, 1, 1.0), (-1, -1, 1.0), (1, -1, 1.0), (-1, 1, 1.0)] {
                    let (xx, yy) = ((x as i32 + dx).clamp(0, ow as i32 - 1) as usize, (y as i32 + dy).clamp(0, oh as i32 - 1) as usize);
                    for c in 0..3 {
                        v[c] += src[(yy * ow + xx) * 4 + c] as f32 * k / 16.0;
                    }
                }
                let (u, t) = (x as f32 / ow as f32 - 0.5, y as f32 / oh as f32 - 0.5);
                let light = 1.0 - dark * (0.5 + gx * u * 2.0 + gy * t * 2.0).clamp(0.0, 1.0);
                let warm = [1.0, 0.97, 0.9];
                let noise = (rng.next() + rng.next() + rng.next() - 1.5) * 16.0;
                for c in 0..3 {
                    data[(y * ow + x) * 4 + c] = (v[c] * light * warm[c] + noise).clamp(0.0, 255.0) as u8;
                }
                data[(y * ow + x) * 4 + 3] = 255;
            }
        }
        jpeg(&out, 70)
    }

    /// LaTeX as tokens, written one way: no spaces, \left and \right, spacing or sizes; braces
    /// round one token gone; the same sign written two ways made one.
    pub(crate) fn canon(s: &str) -> Vec<String> {
        let cs: Vec<char> = s.chars().collect();
        let mut toks: Vec<String> = vec![];
        let mut i = 0;
        while i < cs.len() {
            let c = cs[i];
            if c.is_whitespace() {
                i += 1;
                continue;
            }
            if c == '\\' && i + 1 < cs.len() {
                if cs[i + 1].is_ascii_alphabetic() {
                    let mut j = i + 1;
                    while j < cs.len() && cs[j].is_ascii_alphabetic() {
                        j += 1;
                    }
                    toks.push(cs[i..j].iter().collect());
                    i = j;
                } else {
                    toks.push(cs[i..i + 2].iter().collect());
                    i += 2;
                }
                continue;
            }
            toks.push(c.to_string());
            i += 1;
        }
        let drop = ["\\left", "\\right", "\\big", "\\Big", "\\bigg", "\\Bigg", "\\,", "\\;", "\\!", "\\:", "\\ ", "\\quad", "\\qquad", "\\displaystyle", "\\textstyle", "\\limits", "\\nolimits", "\\mathrm", "\\mathit", "\\operatorname"];
        let mut out: Vec<String> = vec![];
        for t in toks {
            if drop.contains(&t.as_str()) {
                continue;
            }
            let t = match t.as_str() {
                "\\dfrac" | "\\tfrac" => "\\frac",
                "\\le" => "\\leq",
                "\\ge" => "\\geq",
                "\\ne" => "\\neq",
                "\\rightarrow" => "\\to",
                "\\lvert" | "\\rvert" | "\\vert" | "\\mid" => "|",
                "\\lbrace" => "\\{",
                "\\rbrace" => "\\}",
                "\\ast" => "*",
                "−" => "-",
                "\\cdotp" => "\\cdot",
                "\\prime" => "'",
                "\\epsilon" => "\\varepsilon",
                other => other,
            }
            .to_string();
            out.push(t);
        }
        // Braces round a single token (scripts, {,}, a lone argument) left out.
        loop {
            let mut changed = false;
            let mut i = 0;
            while i + 2 < out.len() {
                if out[i] == "{" && out[i + 2] == "}" && out[i + 1] != "{" && out[i + 1] != "}" {
                    out.remove(i + 2);
                    out.remove(i);
                    changed = true;
                } else {
                    i += 1;
                }
            }
            if !changed {
                break;
            }
        }
        out
    }

    /// How many token edits make `a` into `b`.
    pub(crate) fn edits(a: &[String], b: &[String]) -> usize {
        let mut prev: Vec<usize> = (0..=b.len()).collect();
        for i in 1..=a.len() {
            let mut cur = vec![i; b.len() + 1];
            for j in 1..=b.len() {
                cur[j] = (prev[j] + 1).min(cur[j - 1] + 1).min(prev[j - 1] + if a[i - 1] == b[j - 1] { 0 } else { 1 });
            }
            prev = cur;
        }
        prev[b.len()]
    }

    /// The test pictures of formulas: (style, formula index, picture, truth).
    pub(crate) fn formula_pictures() -> Vec<(String, usize, Pixmap, String, String)> {
        let dir = real_dir();
        let Ok(m) = std::fs::read_to_string(format!("{dir}/formulas/manifest.json")) else { return vec![] };
        let Ok(list) = serde_json::from_str::<Vec<serde_json::Value>>(&m) else { return vec![] };
        let truths: Vec<String> = std::fs::read_to_string(std::env::var("REAL_LIST").unwrap_or_else(|_| "/tmp/math3-gen/formulas.txt".into())).unwrap_or_default().lines().filter(|l| !l.trim().is_empty()).map(|l| l.to_string()).collect();
        let keep_style = std::env::var("STYLES").unwrap_or_default();
        let step: usize = std::env::var("STEP").ok().and_then(|s| s.parse().ok()).unwrap_or(1);
        let only: Option<usize> = std::env::var("ONLY").ok().and_then(|s| s.parse().ok());
        let mut out = vec![];
        for st in list {
            let name = st["name"].as_str().unwrap_or("").to_string();
            if !keep_style.is_empty() && !keep_style.split(',').any(|k| name.starts_with(k.trim())) {
                continue;
            }
            let Ok(pic) = crate::imgformats::load(std::path::Path::new(st["png"].as_str().unwrap_or(""))) else { continue };
            let Some(pm) = pixmap_of(&pic) else { continue };
            let row = st["row"].as_u64().unwrap_or(100) as usize;
            let bg = hex(st["bg"].as_str().unwrap_or("#fff"));
            for (i, truth) in truths.iter().enumerate() {
                if i % step != 0 || only.is_some_and(|o| o != i) {
                    continue;
                }
                let Some((x0, y0, x1, y1)) = content_box(&pm, i * row, (i + 1) * row, bg) else { continue };
                // A margin as a screenshot or a cut-out leaves it.
                let m = 6 + (i * 37 % 41) as i64;
                let Some(c) = crop(&pm, x0 as i64 - m, y0 as i64 - m, (x1 - x0) as u32 + 2 * m as u32, (y1 - y0) as u32 + 2 * m as u32, bg) else { continue };
                out.push((name.clone(), i, c, truth.clone(), st["bg"].as_str().unwrap_or("#fff").to_string()));
            }
        }
        out
    }

    /// A picture's own seed (the same whichever pictures are read with it).
    pub(crate) fn seed_of(style: &str, idx: usize) -> u64 {
        style.bytes().fold(idx as u64 + 1, |s, b| s.wrapping_mul(131).wrapping_add(b as u64)) % 1_000_003
    }

    /// The variants each picture is read in.
    pub(crate) fn variants() -> Vec<&'static str> {
        let all = ["clean", "jpeg", "small", "photo"];
        let keep = std::env::var("VARIANTS").unwrap_or_default();
        all.into_iter().filter(|v| keep.is_empty() || keep.split(',').any(|k| k.trim() == *v)).collect()
    }

    pub(crate) fn variant(pm: &Pixmap, v: &str, seed: u64) -> Pixmap {
        match v {
            "jpeg" => jpeg(pm, 45),
            "small" => jpeg(&resized(pm, 0.6), 80),
            "photo" => photo(pm, seed),
            _ => pm.clone(),
        }
    }

    #[test]
    #[ignore]
    fn real_formulas_report() {
        let (faces, db) = system_fonts();
        let family = crate::mathobj::default_family(&db);
        let _ = templates(&faces, &family);
        let pics = formula_pictures();
        assert!(!pics.is_empty(), "no hay imágenes de prueba en {}", real_dir());
        let vars = variants();
        let jobs: Vec<(usize, &str)> = (0..pics.len()).flat_map(|i| vars.iter().map(move |v| (i, *v))).collect();
        let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).min(10);
        let results: Vec<(usize, &str, String, u128)> = std::thread::scope(|s| {
            let chunks: Vec<Vec<(usize, &str)>> = (0..threads).map(|t| jobs.iter().skip(t).step_by(threads).copied().collect()).collect();
            let work: Vec<_> = chunks
                .into_iter()
                .map(|chunk| {
                    let (faces, family, pics) = (&faces, &family, &pics);
                    s.spawn(move || {
                        chunk
                            .into_iter()
                            .map(|(i, v)| {
                                let pm = variant(&pics[i].2, v, seed_of(&pics[i].0, pics[i].1) * 31 + v.len() as u64);
                                if std::env::var("SAVE").is_ok() {
                                    let _ = pm.save_png(format!("/tmp/math3-real/out-{}-{}-{v}.png", pics[i].0, pics[i].1));
                                }
                                let t = std::time::Instant::now();
                                let got = match read(&pm, faces, family) {
                                    Reading::Formula { latex, .. } => latex,
                                    Reading::Graph { functions, .. } => format!("GRÁFICA {functions:?}"),
                                    Reading::Nothing(why) => format!("NADA: {why}"),
                                };
                                (i, v, got, t.elapsed().as_millis())
                            })
                            .collect::<Vec<_>>()
                    })
                })
                .collect();
            work.into_iter().flat_map(|h| h.join().unwrap()).collect()
        });
        let mut by: std::collections::BTreeMap<(String, String), (usize, usize, f64)> = std::collections::BTreeMap::new();
        let (mut ok, mut n, mut acc, mut ms) = (0usize, 0usize, 0.0f64, 0u128);
        let mut wrong: Vec<String> = vec![];
        for (i, v, got, dt) in &results {
            let (style, idx, _, truth, _) = &pics[*i];
            let (a, b) = (canon(got), canon(truth));
            let exact = a == b;
            let sym = 1.0 - (edits(&a, &b) as f64 / b.len().max(1) as f64).min(1.0);
            let e = by.entry((style.clone(), v.to_string())).or_default();
            e.0 += exact as usize;
            e.1 += 1;
            e.2 += sym;
            ok += exact as usize;
            n += 1;
            acc += sym;
            ms += dt;
            if !exact {
                wrong.push(format!("  ✗ {style} {v} #{idx}: {truth}  →  {got}"));
            }
        }
        if std::env::var("QUIET").is_err() {
            wrong.sort();
            for w in &wrong {
                println!("{w}");
            }
        }
        for ((style, v), (k, m, s)) in &by {
            println!("{style:<16} {v:<6} {k:>2}/{m:<3} exactas, signos {:.1} %", 100.0 * s / *m as f64);
        }
        println!("TOTAL fórmulas: {ok}/{n} exactas ({:.1} %), signos {:.1} %, {} ms de media", 100.0 * ok as f64 / n.max(1) as f64, 100.0 * acc / n.max(1) as f64, ms / n.max(1) as u128);
    }

    /// The test pictures of graphs: (style, case, picture, functions drawn, x, y).
    pub(crate) fn graph_pictures() -> Vec<(String, usize, Pixmap, Vec<String>, [f64; 2], [f64; 2])> {
        let dir = real_dir();
        let Ok(m) = std::fs::read_to_string(format!("{dir}/graphs/manifest.json")) else { return vec![] };
        let Ok(list) = serde_json::from_str::<Vec<serde_json::Value>>(&m) else { return vec![] };
        let keep_style = std::env::var("STYLES").unwrap_or_default();
        let only: Option<usize> = std::env::var("ONLY").ok().and_then(|s| s.parse().ok());
        let mut out = vec![];
        for st in list {
            let name = st["name"].as_str().unwrap_or("").to_string();
            if !keep_style.is_empty() && !keep_style.split(',').any(|k| name.starts_with(k.trim())) {
                continue;
            }
            let Ok(pic) = crate::imgformats::load(std::path::Path::new(st["png"].as_str().unwrap_or(""))) else { continue };
            let Some(pm) = pixmap_of(&pic) else { continue };
            let g = |k: &str| st[k].as_f64().unwrap_or(0.0);
            let (w, h, dpr, cols, gap) = (g("w"), g("h"), g("dpr"), g("cols") as usize, g("gap"));
            for (i, c) in st["cases"].as_array().cloned().unwrap_or_default().iter().enumerate() {
                if only.is_some_and(|o| o != i) {
                    continue;
                }
                let (x0, y0) = (((i % cols) as f64 * (w + gap)) * dpr, ((i / cols) as f64 * (h + gap)) * dpr);
                let Some(cell) = crop(&pm, x0 as i64, y0 as i64, (w * dpr) as u32, (h * dpr) as u32, [255, 255, 255]) else { continue };
                let fns: Vec<String> = c["fns"].as_array().map(|a| a.iter().filter_map(|v| v.as_str().map(|s| s.to_string())).collect()).unwrap_or_default();
                let r = |k: &str| [c[k][0].as_f64().unwrap_or(0.0), c[k][1].as_f64().unwrap_or(1.0)];
                out.push((name.clone(), i, cell, fns, r("x"), r("y")));
            }
        }
        out
    }

    #[test]
    #[ignore]
    fn real_graphs_report() {
        let (faces, db) = system_fonts();
        let family = crate::mathobj::default_family(&db);
        let _ = templates(&faces, &family);
        let pics = graph_pictures();
        assert!(!pics.is_empty(), "no hay gráficas de prueba en {}", real_dir());
        let vars: Vec<&str> = variants().into_iter().filter(|v| *v != "small").collect();
        let jobs: Vec<(usize, &str)> = (0..pics.len()).flat_map(|i| vars.iter().map(move |v| (i, *v))).collect();
        let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).min(10);
        let results: Vec<(usize, &str, Reading, u128)> = std::thread::scope(|s| {
            let chunks: Vec<Vec<(usize, &str)>> = (0..threads).map(|t| jobs.iter().skip(t).step_by(threads).copied().collect()).collect();
            let work: Vec<_> = chunks
                .into_iter()
                .map(|chunk| {
                    let (faces, family, pics) = (&faces, &family, &pics);
                    s.spawn(move || {
                        chunk
                            .into_iter()
                            .map(|(i, v)| {
                                let pm = variant(&pics[i].2, v, seed_of(&pics[i].0, pics[i].1) * 17 + v.len() as u64);
                                if std::env::var("SAVE").is_ok() {
                                    let _ = pm.save_png(format!("/tmp/math3-real/out-g-{}-{}-{v}.png", pics[i].0, pics[i].1));
                                }
                                let t = std::time::Instant::now();
                                let r = read(&pm, faces, family);
                                (i, v, r, t.elapsed().as_millis())
                            })
                            .collect::<Vec<_>>()
                    })
                })
                .collect();
            work.into_iter().flat_map(|h| h.join().unwrap()).collect()
        });
        let mut by: std::collections::BTreeMap<(String, String), (usize, usize, usize)> = std::collections::BTreeMap::new();
        let (mut ok, mut n, mut views, mut ms) = (0usize, 0usize, 0usize, 0u128);
        let mut lines: Vec<String> = vec![];
        for (i, v, r, dt) in &results {
            let (style, idx, _, fns, x, y) = &pics[*i];
            let (good, view_ok, desc) = match r {
                Reading::Graph { functions, x: rx, y: ry, .. } => {
                    let mut good = functions.len() == fns.len();
                    let mut gaps = vec![];
                    for f in fns {
                        let best = functions.iter().map(|(e, _)| gap(e, f, *x, *y)).fold(f64::INFINITY, f64::min);
                        gaps.push(format!("{best:.3}"));
                        good &= best < 0.03;
                    }
                    let view = (rx[0] - x[0]).abs().max((rx[1] - x[1]).abs()) / (x[1] - x[0]) + (ry[0] - y[0]).abs().max((ry[1] - y[1]).abs()) / (y[1] - y[0]);
                    (good, view < 0.1, format!("{:?} vista x {rx:.2?} y {ry:.2?} huecos {gaps:?}", functions.iter().map(|f| f.0.clone()).collect::<Vec<_>>()))
                }
                Reading::Formula { latex, .. } => (false, false, format!("FÓRMULA {latex}")),
                Reading::Nothing(why) => (false, false, format!("NADA: {why}")),
            };
            let e = by.entry((style.clone(), v.to_string())).or_default();
            e.0 += good as usize;
            e.1 += 1;
            e.2 += view_ok as usize;
            ok += good as usize;
            views += view_ok as usize;
            n += 1;
            ms += dt;
            lines.push(format!("  {} {style} {v} #{idx} {fns:?} → {desc} ({dt} ms)", if good { "✓" } else { "✗" }));
        }
        if std::env::var("QUIET").is_err() {
            lines.sort();
            for l in &lines {
                println!("{l}");
            }
        }
        for ((style, v), (k, m, vw)) in &by {
            println!("{style:<12} {v:<6} {k:>2}/{m:<3} funciones bien, vista bien {vw}/{m}");
        }
        println!("TOTAL gráficas: {ok}/{n} con sus funciones ({:.1} %), vista bien {views}/{n}, {} ms de media", 100.0 * ok as f64 / n.max(1) as f64, ms / n.max(1) as u128);
    }
}
