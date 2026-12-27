//! Pixel work (the Pixel studio): the brush engine (paint, erase, clone, blur, sharpen, smudge,
//! dodge, burn, sponge) with a per-stroke buffer so opacity caps a whole stroke as in photo
//! editors, flood fill and magic wand, pixel selections (marquees, lasso, feather, grow, shrink,
//! invert) and their marching-ants outline, histograms, resampling, rotating and flipping.
//! Adjustments and filters are in `filters.rs`.

use crate::model::{Gradient, Rgba};
use tiny_skia::{Pixmap, PremultipliedColorU8};

#[inline]
pub fn unpremul(p: PremultipliedColorU8) -> [f32; 4] {
    let a = p.alpha() as f32 / 255.0;
    if a <= 0.0 {
        return [0.0, 0.0, 0.0, 0.0];
    }
    [p.red() as f32 / 255.0 / a, p.green() as f32 / 255.0 / a, p.blue() as f32 / 255.0 / a, a]
}

#[inline]
pub fn premul(c: [f32; 4]) -> PremultipliedColorU8 {
    // A separation's plate being printed sees spot inks apart (src/spot.rs); otherwise as is.
    let f = crate::spot::filter(crate::model::Rgba { r: c[0], g: c[1], b: c[2], a: c[3] });
    let c = [f.r, f.g, f.b, f.a];
    let a = c[3].clamp(0.0, 1.0);
    let q = |x: f32| (x.clamp(0.0, 1.0) * a * 255.0 + 0.5) as u8;
    PremultipliedColorU8::from_rgba(q(c[0]), q(c[1]), q(c[2]), (a * 255.0 + 0.5) as u8).unwrap_or(PremultipliedColorU8::TRANSPARENT)
}

pub fn luma(c: [f32; 3]) -> f32 {
    0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}

/// Bilinear sample of premultiplied channels (0..255) at a pixel position.
pub fn sample(pm: &Pixmap, x: f32, y: f32) -> [f32; 4] {
    let (w, h) = (pm.width() as i32, pm.height() as i32);
    let px = pm.pixels();
    let x0 = x.floor() as i32;
    let y0 = y.floor() as i32;
    let (fx, fy) = (x - x0 as f32, y - y0 as f32);
    let get = |xx: i32, yy: i32| -> [f32; 4] {
        if xx < 0 || yy < 0 || xx >= w || yy >= h {
            return [0.0; 4];
        }
        let p = px[(yy * w + xx) as usize];
        [p.red() as f32, p.green() as f32, p.blue() as f32, p.alpha() as f32]
    };
    let (a, b, c, d) = (get(x0, y0), get(x0 + 1, y0), get(x0, y0 + 1), get(x0 + 1, y0 + 1));
    let mut o = [0.0; 4];
    for i in 0..4 {
        o[i] = a[i] * (1.0 - fx) * (1.0 - fy) + b[i] * fx * (1.0 - fy) + c[i] * (1.0 - fx) * fy + d[i] * fx * fy;
    }
    o
}

/// Writes premultiplied channels (0..255), keeping colour within alpha.
pub fn put(px: &mut PremultipliedColorU8, v: [f32; 4]) {
    let a = v[3].clamp(0.0, 255.0);
    let c = |x: f32| x.clamp(0.0, a) as u8;
    *px = PremultipliedColorU8::from_rgba(c(v[0]), c(v[1]), c(v[2]), a as u8).unwrap_or(PremultipliedColorU8::TRANSPARENT);
}

// ---------------------------------------------------------------------------------------------
// Brushes

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BrushMode {
    Paint,
    Erase,
    Clone,
    Blur,
    Sharpen,
    Smudge,
    Dodge,
    Burn,
    Sponge,
    /// Covers spots with the colour around the dab, keeping the fine grain.
    Heal,
    /// Inverts the light tones where it paints.
    Solarize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BrushParams {
    /// Diameter in layer pixels.
    pub size: f32,
    pub hardness: f32,
    pub opacity: f32,
    pub flow: f32,
    /// Distance between dabs, fraction of the diameter.
    pub spacing: f32,
    pub color: Rgba,
    pub mode: BrushMode,
    pub strength: f32,
    /// Pen pressure (src/pressure.rs): the dabs' size and opacity along this run; None, as the
    /// brush says.
    pub pen: Option<PenRun>,
    /// The paper's grain showing through (0..1): chalk, charcoal, pastel, dry brush.
    pub grain: f32,
    /// How far each dab strays from the line, a share of the size (0..1): spray, dry brush.
    pub scatter: f32,
}

/// A number in 0..1 from two whole numbers, always the same for them.
fn hash01(a: i32, b: i32) -> f32 {
    let mut x = (a as u32 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (b as u32 as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
    x ^= x >> 31;
    x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^= x >> 29;
    (x >> 40) as f32 / (1u64 << 24) as f32
}

/// The paper's grain at a layer pixel (0..1): fine tooth over a coarser one, fixed to the picture,
/// so dabs that overlap show the same grain, as chalk on paper does.
fn paper(px: i32, py: i32) -> f32 {
    let fine = hash01(px, py);
    let coarse = {
        // Smoothly between the coarse grid's corners.
        let (gx, gy) = (px.div_euclid(3), py.div_euclid(3));
        let (fx, fy) = ((px.rem_euclid(3)) as f32 / 3.0, (py.rem_euclid(3)) as f32 / 3.0);
        let (a, b, c, d) = (hash01(gx, gy), hash01(gx + 1, gy), hash01(gx, gy + 1), hash01(gx + 1, gy + 1));
        let top = a + (b - a) * fx;
        let bottom = c + (d - c) * fx;
        top + (bottom - top) * fy
    };
    (0.4 * fine + 0.6 * coarse).clamp(0.0, 1.0)
}

/// A run of dabs under pen pressure: their size and opacity (fractions of the brush's) at the last
/// point and at the new one; each dab between takes its share.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PenRun {
    pub from: [f32; 2],
    pub to: [f32; 2],
}

impl PenRun {
    /// Size and opacity `u` of the way along the run (0: the last point, 1: the new one).
    pub fn at(&self, u: f32) -> [f32; 2] {
        let u = u.clamp(0.0, 1.0);
        [self.from[0] + (self.to[0] - self.from[0]) * u, self.from[1] + (self.to[1] - self.from[1]) * u]
    }
}

const COVER_TILE: usize = 64;

/// A stroke's coverage (0..1) per pixel, in tiles of 64 × 64 that exist only where the stroke has
/// reached: a stroke on a big picture takes memory for what it touches, not for the whole picture.
pub struct Cover {
    cols: usize,
    tiles: Vec<Option<Box<[f32; COVER_TILE * COVER_TILE]>>>,
}

impl Cover {
    pub fn new(w: u32, h: u32) -> Cover {
        let (cols, rows) = ((w as usize).div_ceil(COVER_TILE), (h as usize).div_ceil(COVER_TILE));
        Cover { cols, tiles: (0..cols * rows).map(|_| None).collect() }
    }
    /// The coverage at pixel (x, y).
    #[inline]
    pub fn get(&self, x: usize, y: usize) -> f32 {
        match &self.tiles[(y / COVER_TILE) * self.cols + x / COVER_TILE] {
            Some(t) => t[(y % COVER_TILE) * COVER_TILE + x % COVER_TILE],
            None => 0.0,
        }
    }
    /// The coverage at pixel (x, y), to change (its tile is made when it's the first there).
    #[inline]
    pub fn at(&mut self, x: usize, y: usize) -> &mut f32 {
        let t = self.tiles[(y / COVER_TILE) * self.cols + x / COVER_TILE].get_or_insert_with(|| Box::new([0.0; COVER_TILE * COVER_TILE]));
        &mut t[(y % COVER_TILE) * COVER_TILE + x % COVER_TILE]
    }
}

/// One stroke in progress on a pixel layer.
pub struct StrokeBuf {
    /// The layer as it was when the stroke began: shared with the step to undo, not copied.
    pub base: std::sync::Arc<Pixmap>,
    /// Coverage of the stroke so far (0..1) per pixel.
    pub cover: Cover,
    pub last: Option<(f32, f32)>,
    pub residue: f32,
    /// Clone source offset (source = destination + offset).
    pub clone_offset: (f32, f32),
    pub smudge: Option<[f32; 4]>,
    pub dirty: Option<(i32, i32, i32, i32)>,
}

impl StrokeBuf {
    pub fn new(base: Pixmap) -> StrokeBuf {
        StrokeBuf::shared(std::sync::Arc::new(base))
    }
    /// A stroke on a layer whose pixels `base` already holds (no copy is made of them).
    pub fn shared(base: std::sync::Arc<Pixmap>) -> StrokeBuf {
        let cover = Cover::new(base.width(), base.height());
        StrokeBuf { base, cover, last: None, residue: 0.0, clone_offset: (0.0, 0.0), smudge: None, dirty: None }
    }
}

fn dab_alpha(d: f32, hardness: f32) -> f32 {
    if d >= 1.0 {
        return 0.0;
    }
    let h = hardness.clamp(0.0, 0.99);
    if d <= h {
        1.0
    } else {
        let t = (d - h) / (1.0 - h);
        let s = 1.0 - t;
        s * s * (3.0 - 2.0 * s)
    }
}

/// Paints the dabs from the last point to (x, y). `sel` gives the selection coverage (0..1) of a
/// layer pixel.
pub fn stroke_to(layer: &mut Pixmap, sb: &mut StrokeBuf, x: f32, y: f32, bp: &BrushParams, sel: &dyn Fn(i32, i32) -> f32) {
    let step = (bp.size * bp.spacing.max(0.02)).max(0.5);
    // Each dab: where, and its size and opacity (fractions of the brush's; 1 without a pen).
    let mut pts = vec![];
    match (sb.last, bp.pen) {
        (None, pen) => {
            let f = pen.map(|r| r.to).unwrap_or([1.0, 1.0]);
            pts.push((x, y, f[0], f[1]));
        }
        (Some((lx, ly)), None) => {
            let d = ((x - lx).powi(2) + (y - ly).powi(2)).sqrt();
            let mut t = step - sb.residue;
            while t <= d {
                pts.push((lx + (x - lx) * t / d, ly + (y - ly) * t / d, 1.0, 1.0));
                t += step;
            }
            sb.residue = d - (t - step);
        }
        // Pen pressure: each dab as big and as opaque as the pressure where it falls, spaced by
        // its own size.
        (Some((lx, ly)), Some(run)) => {
            let d = ((x - lx).powi(2) + (y - ly).powi(2)).sqrt();
            if d > 1e-6 {
                let step_at = |s: f32| (bp.size * s * bp.spacing.max(0.02)).max(0.5);
                let mut last = -sb.residue;
                loop {
                    let t = last + step_at(run.at(last.max(0.0) / d)[0]);
                    if t > d {
                        break;
                    }
                    let f = run.at(t / d);
                    pts.push((lx + (x - lx) * t / d, ly + (y - ly) * t / d, f[0], f[1]));
                    last = t;
                }
                sb.residue = d - last;
            }
        }
    }
    sb.last = Some((x, y));
    let (w, h) = (layer.width() as i32, layer.height() as i32);
    for (cx, cy, size_k, opacity_k) in pts {
        // A scattering brush: each dab strays from the line a little, always the same way for the
        // same place (spray, dry brush).
        let (cx, cy) = if bp.scatter > 0.0 {
            let (ka, kb) = ((cx * 16.0).round() as i32, (cy * 16.0).round() as i32);
            let (rx, ry) = (hash01(ka, kb) * 2.0 - 1.0, hash01(kb ^ 0x5bd1, ka) * 2.0 - 1.0);
            let reach = bp.scatter.clamp(0.0, 1.0) * bp.size * size_k;
            (cx + rx * reach, cy + ry * reach)
        } else {
            (cx, cy)
        };
        let radius = (bp.size * size_k / 2.0).max(0.5);
        let (x0, y0) = (((cx - radius).floor() as i32).max(0), ((cy - radius).floor() as i32).max(0));
        let (x1, y1) = (((cx + radius).ceil() as i32).min(w - 1), ((cy + radius).ceil() as i32).min(h - 1));
        if x1 < x0 || y1 < y0 {
            continue;
        }
        sb.dirty = Some(match sb.dirty {
            None => (x0, y0, x1, y1),
            Some((a, b, c, d)) => (a.min(x0), b.min(y0), c.max(x1), d.max(y1)),
        });
        // Healing: the average colour of a ring just outside the dab, from the stroke's start.
        let ring = if bp.mode == BrushMode::Heal {
            let mut acc = [0.0f32; 4];
            for k in 0..16 {
                let t = k as f32 / 16.0 * std::f32::consts::TAU;
                let s = sample(&sb.base, cx + radius * 1.2 * t.cos(), cy + radius * 1.2 * t.sin());
                for j in 0..4 {
                    acc[j] += s[j] / 16.0;
                }
            }
            acc
        } else {
            [0.0; 4]
        };
        if bp.mode == BrushMode::Smudge {
            let here = sample(layer, cx, cy);
            sb.smudge = Some(match sb.smudge {
                None => here,
                Some(s) => {
                    let k = bp.strength.clamp(0.0, 1.0);
                    [s[0] * k + here[0] * (1.0 - k), s[1] * k + here[1] * (1.0 - k), s[2] * k + here[2] * (1.0 - k), s[3] * k + here[3] * (1.0 - k)]
                }
            });
        }
        for py in y0..=y1 {
            for px in x0..=x1 {
                let d = (((px as f32 + 0.5 - cx).powi(2) + (py as f32 + 0.5 - cy).powi(2)).sqrt()) / radius;
                let mut a = dab_alpha(d, bp.hardness) * bp.flow;
                if a <= 0.0 {
                    continue;
                }
                a *= sel(px, py);
                if a <= 0.0 {
                    continue;
                }
                let i = (py * w + px) as usize;
                // The paper's grain: how much paint this pixel can take at most.
                let grain_cap = if bp.grain > 0.0 { 1.0 - bp.grain.clamp(0.0, 1.0) * paper(px, py) } else { 1.0 };
                // The retouching brushes under a pen: its opacity is their strength there; their
                // own opacity and the grain scale what they do too.
                if !matches!(bp.mode, BrushMode::Paint | BrushMode::Erase | BrushMode::Clone) {
                    if opacity_k < 1.0 {
                        a *= opacity_k.max(0.0);
                    }
                    a *= bp.opacity.clamp(0.0, 1.0) * grain_cap;
                }
                match bp.mode {
                    // A lighter press of the pen builds the stroke up to its own opacity there,
                    // no further (and never lightens what a firmer one painted); the grain keeps
                    // its hollows lighter.
                    BrushMode::Paint | BrushMode::Erase | BrushMode::Clone => {
                        let cap = (opacity_k.min(1.0) * grain_cap).max(0.0);
                        let c = sb.cover.at(px as usize, py as usize);
                        if cap < 1.0 {
                            if *c < cap {
                                *c = (*c + (cap - *c) * a).min(cap);
                            }
                        } else {
                            *c = (*c + (1.0 - *c) * a).min(1.0);
                        }
                    }
                    BrushMode::Blur | BrushMode::Sharpen => {
                        let mut acc = [0.0f32; 4];
                        let mut n = 0.0;
                        for (ox, oy) in [(-1, 0), (1, 0), (0, -1), (0, 1), (0, 0), (-1, -1), (1, 1), (-1, 1), (1, -1)] {
                            let (sx, sy) = ((px + ox).clamp(0, w - 1), (py + oy).clamp(0, h - 1));
                            let p = layer.pixels()[(sy * w + sx) as usize];
                            acc[0] += p.red() as f32;
                            acc[1] += p.green() as f32;
                            acc[2] += p.blue() as f32;
                            acc[3] += p.alpha() as f32;
                            n += 1.0;
                        }
                        let avg = acc.map(|v| v / n);
                        let p = layer.pixels()[i];
                        let cur = [p.red() as f32, p.green() as f32, p.blue() as f32, p.alpha() as f32];
                        let k = a * bp.strength * 0.5;
                        let mut o = [0.0; 4];
                        for j in 0..4 {
                            o[j] = if bp.mode == BrushMode::Blur { cur[j] + (avg[j] - cur[j]) * k } else { cur[j] + (cur[j] - avg[j]) * k };
                        }
                        o[3] = cur[3];
                        put(&mut layer.pixels_mut()[i], o);
                    }
                    BrushMode::Smudge => {
                        if let Some(s) = sb.smudge {
                            let p = layer.pixels()[i];
                            let cur = [p.red() as f32, p.green() as f32, p.blue() as f32, p.alpha() as f32];
                            let k = a * 0.6;
                            let o = [cur[0] + (s[0] - cur[0]) * k, cur[1] + (s[1] - cur[1]) * k, cur[2] + (s[2] - cur[2]) * k, cur[3] + (s[3] - cur[3]) * k];
                            put(&mut layer.pixels_mut()[i], o);
                        }
                    }
                    BrushMode::Heal => {
                        let mut avg = [0.0f32; 4];
                        for (ox, oy) in [(-1, 0), (1, 0), (0, -1), (0, 1), (0, 0), (-1, -1), (1, 1), (-1, 1), (1, -1)] {
                            let (sx, sy) = ((px + ox).clamp(0, w - 1), (py + oy).clamp(0, h - 1));
                            let p = layer.pixels()[(sy * w + sx) as usize];
                            avg[0] += p.red() as f32 / 9.0;
                            avg[1] += p.green() as f32 / 9.0;
                            avg[2] += p.blue() as f32 / 9.0;
                            avg[3] += p.alpha() as f32 / 9.0;
                        }
                        let p = layer.pixels()[i];
                        let cur = [p.red() as f32, p.green() as f32, p.blue() as f32, p.alpha() as f32];
                        let k = (a * 0.9).min(1.0);
                        let mut o = [0.0; 4];
                        for j in 0..3 {
                            let target = ring[j] + (cur[j] - avg[j]) * 0.5;
                            o[j] = cur[j] + (target - cur[j]) * k;
                        }
                        o[3] = cur[3];
                        put(&mut layer.pixels_mut()[i], o);
                    }
                    BrushMode::Solarize => {
                        let c = unpremul(layer.pixels()[i]);
                        if c[3] <= 0.0 {
                            continue;
                        }
                        let k = (a * bp.strength).clamp(0.0, 1.0);
                        let s = |v: f32| if v > 0.5 { 1.0 - v } else { v };
                        let o = [c[0] + (s(c[0]) - c[0]) * k, c[1] + (s(c[1]) - c[1]) * k, c[2] + (s(c[2]) - c[2]) * k];
                        layer.pixels_mut()[i] = premul([o[0], o[1], o[2], c[3]]);
                    }
                    BrushMode::Dodge | BrushMode::Burn | BrushMode::Sponge => {
                        let c = unpremul(layer.pixels()[i]);
                        if c[3] <= 0.0 {
                            continue;
                        }
                        let k = a * bp.strength * 0.25;
                        let o = match bp.mode {
                            BrushMode::Dodge => [c[0] + (1.0 - c[0]) * k, c[1] + (1.0 - c[1]) * k, c[2] + (1.0 - c[2]) * k],
                            BrushMode::Burn => [c[0] * (1.0 - k), c[1] * (1.0 - k), c[2] * (1.0 - k)],
                            _ => {
                                let l = luma([c[0], c[1], c[2]]);
                                [c[0] + (l - c[0]) * k, c[1] + (l - c[1]) * k, c[2] + (l - c[2]) * k]
                            }
                        };
                        layer.pixels_mut()[i] = premul([o[0], o[1], o[2], c[3]]);
                    }
                }
            }
        }
    }
    // Re-composite the stroke from its base (paint, erase, clone) in the touched area.
    if matches!(bp.mode, BrushMode::Paint | BrushMode::Erase | BrushMode::Clone) {
        if let Some((x0, y0, x1, y1)) = sb.dirty {
            let col = [bp.color.r, bp.color.g, bp.color.b];
            for py in y0..=y1 {
                for px in x0..=x1 {
                    let i = (py * w + px) as usize;
                    let m = sb.cover.get(px as usize, py as usize) * bp.opacity;
                    if m <= 0.0 {
                        continue;
                    }
                    let b = sb.base.pixels()[i];
                    let base = [b.red() as f32, b.green() as f32, b.blue() as f32, b.alpha() as f32];
                    let o = match bp.mode {
                        BrushMode::Erase => base.map(|v| v * (1.0 - m)),
                        BrushMode::Clone => {
                            let s = sample(&sb.base, px as f32 + sb.clone_offset.0, py as f32 + sb.clone_offset.1);
                            [base[0] + (s[0] - base[0]) * m, base[1] + (s[1] - base[1]) * m, base[2] + (s[2] - base[2]) * m, base[3] + (s[3] - base[3]) * m]
                        }
                        _ => {
                            let sa = m * bp.color.a * 255.0;
                            let src = [col[0] * sa, col[1] * sa, col[2] * sa, sa];
                            let k = 1.0 - sa / 255.0;
                            [src[0] + base[0] * k, src[1] + base[1] * k, src[2] + base[2] * k, src[3] + base[3] * k]
                        }
                    };
                    put(&mut layer.pixels_mut()[i], o);
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Flood fill and magic wand

/// Pixels similar to the one at (x, y): within `tolerance` (0..255), touching it when `contiguous`.
pub fn flood_mask(pm: &Pixmap, x: i32, y: i32, tolerance: f32, contiguous: bool) -> Vec<u8> {
    let (w, h) = (pm.width() as i32, pm.height() as i32);
    let mut out = vec![0u8; (w * h) as usize];
    if x < 0 || y < 0 || x >= w || y >= h {
        return out;
    }
    let px = pm.pixels();
    let seed = px[(y * w + x) as usize];
    let near = |p: PremultipliedColorU8| -> bool {
        let d = (p.red() as f32 - seed.red() as f32)
            .abs()
            .max((p.green() as f32 - seed.green() as f32).abs())
            .max((p.blue() as f32 - seed.blue() as f32).abs())
            .max((p.alpha() as f32 - seed.alpha() as f32).abs());
        d <= tolerance
    };
    if !contiguous {
        for (i, p) in px.iter().enumerate() {
            if near(*p) {
                out[i] = 255;
            }
        }
        return out;
    }
    let mut stack = vec![(x, y)];
    while let Some((sx, sy)) = stack.pop() {
        let mut lx = sx;
        while lx > 0 && out[(sy * w + lx - 1) as usize] == 0 && near(px[(sy * w + lx - 1) as usize]) {
            lx -= 1;
        }
        let mut rx = sx;
        while rx < w - 1 && out[(sy * w + rx + 1) as usize] == 0 && near(px[(sy * w + rx + 1) as usize]) {
            rx += 1;
        }
        for xx in lx..=rx {
            let i = (sy * w + xx) as usize;
            if out[i] != 0 || !near(px[i]) {
                continue;
            }
            out[i] = 255;
            for ny in [sy - 1, sy + 1] {
                if ny >= 0 && ny < h {
                    let j = (ny * w + xx) as usize;
                    if out[j] == 0 && near(px[j]) {
                        stack.push((xx, ny));
                    }
                }
            }
        }
    }
    out
}

/// Fills where `mask` says with a colour (straight RGBA), mixing by opacity.
pub fn fill_mask(pm: &mut Pixmap, mask: &[u8], color: Rgba, opacity: f32) {
    for (i, px) in pm.pixels_mut().iter_mut().enumerate() {
        let m = mask[i] as f32 / 255.0 * opacity * color.a;
        if m <= 0.0 {
            continue;
        }
        let b = [px.red() as f32, px.green() as f32, px.blue() as f32, px.alpha() as f32];
        let sa = m * 255.0;
        let k = 1.0 - m;
        put(px, [color.r * sa + b[0] * k, color.g * sa + b[1] * k, color.b * sa + b[2] * k, sa + b[3] * k]);
    }
}

/// Fills with a gradient from p0 to p1 (radial when `radial`), where `cover` allows.
pub fn fill_gradient(pm: &mut Pixmap, g: &Gradient, p0: (f32, f32), p1: (f32, f32), radial: bool, opacity: f32, cover: &dyn Fn(i32, i32) -> f32) {
    let (w, h) = (pm.width() as i32, pm.height() as i32);
    let (dx, dy) = (p1.0 - p0.0, p1.1 - p0.1);
    let len2 = (dx * dx + dy * dy).max(1e-4);
    for y in 0..h {
        for x in 0..w {
            let k = cover(x, y) * opacity;
            if k <= 0.0 {
                continue;
            }
            let (vx, vy) = (x as f32 + 0.5 - p0.0, y as f32 + 0.5 - p0.1);
            let t = if radial { ((vx * vx + vy * vy) / len2).sqrt() } else { ((vx * dx + vy * dy) / len2).clamp(0.0, 1.0) };
            let c = g.color_at(t.clamp(0.0, 1.0));
            let px = &mut pm.pixels_mut()[(y * w + x) as usize];
            let b = [px.red() as f32, px.green() as f32, px.blue() as f32, px.alpha() as f32];
            let sa = k * c.a * 255.0;
            let kk = 1.0 - sa / 255.0;
            put(px, [c.r * sa + b[0] * kk, c.g * sa + b[1] * kk, c.b * sa + b[2] * kk, sa + b[3] * kk]);
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Pixel selections

/// A pixel selection over a page, at the document's resolution.
#[derive(Clone, Debug, PartialEq)]
pub struct Selection {
    pub page: usize,
    pub w: u32,
    pub h: u32,
    /// Pixels per point.
    pub scale: f64,
    pub data: Vec<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelOp {
    New,
    Add,
    Subtract,
    Intersect,
}

impl Selection {
    pub fn empty(page: usize, w_pt: f64, h_pt: f64, scale: f64) -> Selection {
        let (w, h) = (((w_pt * scale).ceil() as u32).max(1), ((h_pt * scale).ceil() as u32).max(1));
        Selection { page, w, h, scale, data: vec![0; (w * h) as usize] }
    }
    pub fn is_empty(&self) -> bool {
        !self.data.iter().any(|&v| v > 0)
    }
    /// Coverage (0..1) at a page point.
    pub fn at_pt(&self, x: f64, y: f64) -> f32 {
        let (px, py) = ((x * self.scale).floor() as i64, (y * self.scale).floor() as i64);
        if px < 0 || py < 0 || px >= self.w as i64 || py >= self.h as i64 {
            return 0.0;
        }
        self.data[(py as u32 * self.w + px as u32) as usize] as f32 / 255.0
    }
    pub fn combine(&mut self, shape: &[u8], op: SelOp) {
        for (d, &s) in self.data.iter_mut().zip(shape) {
            *d = match op {
                SelOp::New => s,
                SelOp::Add => (*d).max(s),
                SelOp::Subtract => ((*d as u32 * (255 - s as u32)) / 255) as u8,
                SelOp::Intersect => ((*d as u32 * s as u32) / 255) as u8,
            };
        }
    }
    /// A shape (page coordinates) as coverage over this selection's grid.
    pub fn rasterize(&self, path: &kurbo::BezPath) -> Vec<u8> {
        let mut mask = tiny_skia::Mask::new(self.w, self.h).unwrap();
        if let Some(p) = crate::render::to_skia_path(path) {
            let s = self.scale as f32;
            mask.fill_path(&p, tiny_skia::FillRule::EvenOdd, true, tiny_skia::Transform::from_scale(s, s));
        }
        mask.data().to_vec()
    }
    pub fn invert(&mut self) {
        for v in &mut self.data {
            *v = 255 - *v;
        }
    }
    pub fn feather(&mut self, radius_px: f32) {
        crate::filters::blur_mask(&mut self.data, self.w as usize, self.h as usize, radius_px);
    }
    /// Grows (or with negative `r`, shrinks) by `r` pixels.
    pub fn grow(&mut self, r: i32) {
        let (w, h) = (self.w as i32, self.h as i32);
        let src = self.data.clone();
        let rr = r.abs().min(64);
        for y in 0..h {
            for x in 0..w {
                let mut v = src[(y * w + x) as usize];
                for oy in -rr..=rr {
                    for ox in -rr..=rr {
                        if ox * ox + oy * oy > rr * rr {
                            continue;
                        }
                        let (sx, sy) = (x + ox, y + oy);
                        let s = if sx < 0 || sy < 0 || sx >= w || sy >= h { 0 } else { src[(sy * w + sx) as usize] };
                        v = if r > 0 { v.max(s) } else { v.min(s) };
                    }
                }
                self.data[(y * w + x) as usize] = v;
            }
        }
    }
    pub fn bounds_px(&self) -> Option<(u32, u32, u32, u32)> {
        let (mut x0, mut y0, mut x1, mut y1) = (u32::MAX, u32::MAX, 0, 0);
        for y in 0..self.h {
            for x in 0..self.w {
                if self.data[(y * self.w + x) as usize] > 0 {
                    x0 = x0.min(x);
                    y0 = y0.min(y);
                    x1 = x1.max(x);
                    y1 = y1.max(y);
                }
            }
        }
        (x0 != u32::MAX).then_some((x0, y0, x1 + 1, y1 + 1))
    }
    /// The edge between selected and unselected pixels as segments (page points), for the
    /// marching ants.
    pub fn outline(&self) -> Vec<((f64, f64), (f64, f64))> {
        let (w, h) = (self.w as i32, self.h as i32);
        let on = |x: i32, y: i32| x >= 0 && y >= 0 && x < w && y < h && self.data[(y * w + x) as usize] >= 128;
        let s = 1.0 / self.scale;
        let mut segs = vec![];
        for y in 0..=h {
            let mut run: Option<i32> = None;
            for x in 0..=w {
                let edge = x < w && on(x, y) != on(x, y - 1);
                match (edge, run) {
                    (true, None) => run = Some(x),
                    (false, Some(x0)) => {
                        segs.push(((x0 as f64 * s, y as f64 * s), (x as f64 * s, y as f64 * s)));
                        run = None;
                    }
                    _ => {}
                }
            }
        }
        for x in 0..=w {
            let mut run: Option<i32> = None;
            for y in 0..=h {
                let edge = y < h && on(x, y) != on(x - 1, y);
                match (edge, run) {
                    (true, None) => run = Some(y),
                    (false, Some(y0)) => {
                        segs.push(((x as f64 * s, y0 as f64 * s), (x as f64 * s, y as f64 * s)));
                        run = None;
                    }
                    _ => {}
                }
            }
        }
        segs
    }
}

// ---------------------------------------------------------------------------------------------
// Whole-image operations

pub fn histogram(pm: &Pixmap) -> [[u32; 256]; 4] {
    let mut hst = [[0u32; 256]; 4];
    let step = ((pm.width() * pm.height()) as usize / 400_000).max(1);
    for p in pm.pixels().iter().step_by(step) {
        if p.alpha() == 0 {
            continue;
        }
        let c = unpremul(*p);
        let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0) as usize;
        hst[0][b(c[0])] += 1;
        hst[1][b(c[1])] += 1;
        hst[2][b(c[2])] += 1;
        hst[3][b(luma([c[0], c[1], c[2]]))] += 1;
    }
    hst
}

/// Auto levels (per channel, or together when `link`), clipping 0.5 % at each end.
pub fn auto_levels(pm: &mut Pixmap, link: bool) {
    let h = histogram(pm);
    let total: u32 = h[3].iter().sum();
    if total == 0 {
        return;
    }
    let clip = total / 200;
    let ends = |ch: &[u32; 256]| {
        let (mut lo, mut acc) = (0usize, 0u32);
        while lo < 255 && acc + ch[lo] <= clip {
            acc += ch[lo];
            lo += 1;
        }
        let (mut hi, mut acc2) = (255usize, 0u32);
        while hi > 0 && acc2 + ch[hi] <= clip {
            acc2 += ch[hi];
            hi -= 1;
        }
        (lo as f32 / 255.0, (hi as f32 / 255.0).max(lo as f32 / 255.0 + 0.02))
    };
    let e = if link {
        let l = ends(&h[3]);
        [l, l, l]
    } else {
        [ends(&h[0]), ends(&h[1]), ends(&h[2])]
    };
    for px in pm.pixels_mut() {
        let c = unpremul(*px);
        let mut o = [0.0; 4];
        for i in 0..3 {
            o[i] = ((c[i] - e[i].0) / (e[i].1 - e[i].0)).clamp(0.0, 1.0);
        }
        o[3] = c[3];
        *px = premul(o);
    }
}

pub fn equalize(pm: &mut Pixmap) {
    let h = histogram(pm);
    let total: u32 = h[3].iter().sum::<u32>().max(1);
    let mut cdf = [0.0f32; 256];
    let mut acc = 0u32;
    for i in 0..256 {
        acc += h[3][i];
        cdf[i] = acc as f32 / total as f32;
    }
    for px in pm.pixels_mut() {
        let c = unpremul(*px);
        let l = luma([c[0], c[1], c[2]]).max(1e-4);
        let nl = cdf[(l * 255.0).clamp(0.0, 255.0) as usize];
        let k = nl / l;
        *px = premul([c[0] * k, c[1] * k, c[2] * k, c[3]]);
    }
}

pub fn resample(pm: &Pixmap, w: u32, h: u32) -> Pixmap {
    let mut out = Pixmap::new(w.max(1), h.max(1)).unwrap();
    let sx = w as f32 / pm.width() as f32;
    let sy = h as f32 / pm.height() as f32;
    out.draw_pixmap(0, 0, pm.as_ref(), &tiny_skia::PixmapPaint { quality: tiny_skia::FilterQuality::Bicubic, ..Default::default() }, tiny_skia::Transform::from_scale(sx, sy), None);
    out
}

pub fn desaturate(pm: &mut Pixmap) {
    for px in pm.pixels_mut() {
        let c = unpremul(*px);
        let l = luma([c[0], c[1], c[2]]);
        *px = premul([l, l, l, c[3]]);
    }
}

/// A procedural photograph-like picture (sky, sun, hills, water) for the sample document and
/// placeholders, so nothing copyrighted is needed.
pub fn landscape(w: u32, h: u32, warm: bool) -> Pixmap {
    let mut pm = Pixmap::new(w, h).unwrap();
    let mut rng = fastrand::Rng::with_seed(3);
    let (sky_top, sky_bot) = if warm { (Rgba::hex(0x2B3A8C), Rgba::hex(0xF7A35C)) } else { (Rgba::hex(0x1F6FB2), Rgba::hex(0xBFE3F5)) };
    let sun = if warm { Rgba::hex(0xFFE0A3) } else { Rgba::hex(0xFFFDF0) };
    let (sx, sy, sr) = (w as f32 * 0.68, h as f32 * 0.42, h as f32 * 0.09);
    let hill = |x: f32, base: f32, amp: f32, f1: f32, f2: f32| base + (x * f1).sin() * amp + (x * f2 + 1.3).sin() * amp * 0.5;
    // What only changes along a row or a column is worked out once for it (the same numbers as
    // per pixel, so the same picture, sooner).
    let hills: Vec<(f32, f32)> = (0..w)
        .map(|x| {
            let fx = x as f32;
            (hill(fx / w as f32 * 6.0, h as f32 * 0.60, h as f32 * 0.05, 1.7, 3.9), hill(fx / w as f32 * 6.0, h as f32 * 0.68, h as f32 * 0.04, 2.3, 5.1))
        })
        .collect();
    let px = pm.pixels_mut();
    for y in 0..h {
        let fy = y as f32;
        let t = fy / h as f32;
        let sky = sky_top.lerp(sky_bot, (t / 0.62).clamp(0.0, 1.0));
        let dy2 = (fy - sy).powi(2);
        let k = (t - 0.78) / 0.22;
        let water = (t > 0.78).then(|| {
            let refl = sky_bot.lerp(sky_top, k * 0.8);
            let ripple = ((fy * 0.9).sin() * 0.5 + 0.5) * 0.08;
            refl.lerp(Rgba::hex(0x0E2238), 0.35 + ripple)
        });
        let glint = (fy * 1.7).sin() > 0.2;
        for x in 0..w {
            let fx = x as f32;
            let mut c = sky;
            let d = ((fx - sx).powi(2) + dy2).sqrt();
            if d < sr * 4.0 {
                let glow = (1.0 - d / (sr * 4.0)).powi(2) * 0.55;
                c = c.lerp(sun, glow);
            }
            if d < sr {
                c = sun;
            }
            let (h1, h2) = hills[x as usize];
            if fy > h1 {
                c = if warm { Rgba::hex(0x5B3A6E) } else { Rgba::hex(0x3E6F57) }.lerp(Rgba::hex(0x202838), ((fy - h1) / (h as f32 * 0.2)).clamp(0.0, 1.0) * 0.4);
            }
            if fy > h2 {
                c = if warm { Rgba::hex(0x3A2546) } else { Rgba::hex(0x2C5240) };
            }
            if let Some(wc) = water {
                c = wc;
                if (fx - sx).abs() < sr * (1.2 + k) && glint {
                    c = c.lerp(sun, 0.5 * (1.0 - k));
                }
            }
            let n = (rng.f32() - 0.5) * 0.025;
            px[(y * w + x) as usize] = premul([c.r + n, c.g + n, c.b + n, 1.0]);
        }
    }
    pm
}
