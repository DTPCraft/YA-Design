//! What the Filtro menu's newer filters do (src/filters_more.rs lists them, with their menu and
//! their settings): blurs, sharpening, noise, distortions, stylize, pixelate, artistic, colour,
//! maps and render; and the pieces the layer styles share (src/layerstyles.rs): Gaussian blurs of
//! planes, distance fields of a picture's shape, blend modes. Every filter works on the whole
//! picture in bands of rows on every core, so a large photo stays quick. Colours are worked on
//! straight (unpremultiplied); blurs and resampling on premultiplied pixels.

use crate::filters_more::{ChannelOrder, DiffuseMode, Dither, EdgeMethod, ExtrudeKind, GlassTexture, HalftoneKind, PolarMode, SmartBlurMode, TilesFill, WindKind};
use crate::model::{Blend, Rgba};
use std::f32::consts::{PI, TAU};
use tiny_skia::{Pixmap, PremultipliedColorU8};

/// A pixel's four channels, 0..1 (straight or premultiplied, as each function says).
pub(crate) type Px = [f32; 4];

// ---------------------------------------------------------------------------------------------
// Work in bands of rows

pub(crate) fn threads() -> usize {
    std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).clamp(1, 32)
}

/// Runs `f(y, row)` for every row of `out` (`w` items each), in bands of rows on several threads.
pub(crate) fn par_rows<T: Send>(out: &mut [T], w: usize, f: impl Fn(usize, &mut [T]) + Sync) {
    if w == 0 || out.len() < w {
        return;
    }
    let h = out.len() / w;
    let n = threads().min(h);
    if n <= 1 || out.len() < 32_768 {
        for (y, row) in out.chunks_mut(w).enumerate() {
            f(y, row);
        }
        return;
    }
    let band = h.div_ceil(n);
    let f = &f;
    std::thread::scope(|s| {
        for (b, chunk) in out.chunks_mut(band * w).enumerate() {
            s.spawn(move || {
                for (k, row) in chunk.chunks_mut(w).enumerate() {
                    f(b * band + k, row);
                }
            });
        }
    });
}

fn dims(pm: &Pixmap) -> (usize, usize) {
    (pm.width() as usize, pm.height() as usize)
}

// ---------------------------------------------------------------------------------------------
// Pixels

/// Straight colour of a pixel.
#[inline]
pub(crate) fn un(p: PremultipliedColorU8) -> Px {
    let a = p.alpha();
    if a == 0 {
        return [0.0; 4];
    }
    let k = 1.0 / a as f32;
    [p.red() as f32 * k, p.green() as f32 * k, p.blue() as f32 * k, a as f32 / 255.0]
}

/// Premultiplied colour of a pixel.
#[inline]
pub(crate) fn pm1(p: PremultipliedColorU8) -> Px {
    [p.red() as f32 / 255.0, p.green() as f32 / 255.0, p.blue() as f32 / 255.0, p.alpha() as f32 / 255.0]
}

/// A straight colour as a pixel.
#[inline]
pub(crate) fn pack(c: Px) -> PremultipliedColorU8 {
    let a = if c[3].is_finite() { c[3].clamp(0.0, 1.0) } else { 0.0 };
    let au = (a * 255.0 + 0.5) as u8;
    let q = |x: f32| ((if x.is_finite() { x.clamp(0.0, 1.0) } else { 0.0 } * a * 255.0 + 0.5) as u8).min(au);
    PremultipliedColorU8::from_rgba(q(c[0]), q(c[1]), q(c[2]), au).unwrap_or(PremultipliedColorU8::TRANSPARENT)
}

/// A premultiplied colour as a pixel.
#[inline]
pub(crate) fn pack_pm(c: Px) -> PremultipliedColorU8 {
    let a = if c[3].is_finite() { c[3].clamp(0.0, 1.0) } else { 0.0 };
    let au = (a * 255.0 + 0.5) as u8;
    let q = |x: f32| ((if x.is_finite() { x.clamp(0.0, 1.0) } else { 0.0 } * 255.0 + 0.5) as u8).min(au);
    PremultipliedColorU8::from_rgba(q(c[0]), q(c[1]), q(c[2]), au).unwrap_or(PremultipliedColorU8::TRANSPARENT)
}

pub(crate) fn straight(pm: &Pixmap) -> Vec<Px> {
    pm.pixels().iter().map(|p| un(*p)).collect()
}

pub(crate) fn premuls(pm: &Pixmap) -> Vec<Px> {
    pm.pixels().iter().map(|p| pm1(*p)).collect()
}

pub(crate) fn put_premul(pm: &mut Pixmap, src: &[Px]) {
    let w = pm.width() as usize;
    par_rows(pm.pixels_mut(), w, |y, row| {
        for (x, p) in row.iter_mut().enumerate() {
            *p = pack_pm(src[y * w + x]);
        }
    });
}

pub(crate) fn put_straight(pm: &mut Pixmap, src: &[Px]) {
    let w = pm.width() as usize;
    par_rows(pm.pixels_mut(), w, |y, row| {
        for (x, p) in row.iter_mut().enumerate() {
            *p = pack(src[y * w + x]);
        }
    });
}

/// Every visible pixel's straight colour through `f(x, y, colour)`.
pub(crate) fn map_px(pm: &mut Pixmap, f: impl Fn(usize, usize, Px) -> Px + Sync) {
    let w = pm.width() as usize;
    par_rows(pm.pixels_mut(), w, |y, row| {
        for (x, p) in row.iter_mut().enumerate() {
            if p.alpha() > 0 {
                *p = pack(f(x, y, un(*p)));
            }
        }
    });
}

#[inline]
pub(crate) fn luma(c: Px) -> f32 {
    0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}

#[inline]
pub(crate) fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

#[inline]
pub(crate) fn mix(a: Px, b: Px, t: f32) -> Px {
    [lerp(a[0], b[0], t), lerp(a[1], b[1], t), lerp(a[2], b[2], t), lerp(a[3], b[3], t)]
}

/// 0 below `e0`, 1 past `e1`, smooth between (`e1` may be below `e0`: then it falls).
#[inline]
pub(crate) fn smooth(e0: f32, e1: f32, x: f32) -> f32 {
    let d = e1 - e0;
    let t = if d.abs() < 1e-9 {
        if x >= e1 {
            1.0
        } else {
            0.0
        }
    } else {
        ((x - e0) / d).clamp(0.0, 1.0)
    };
    t * t * (3.0 - 2.0 * t)
}

pub(crate) fn rgba(c: Rgba) -> Px {
    [c.r, c.g, c.b, c.a]
}

// ---------------------------------------------------------------------------------------------
// Blurs

/// What a blur adds up: one channel or four.
pub(crate) trait Lane: Copy + Send + Sync + Default {
    fn add(self, o: Self) -> Self;
    fn sub(self, o: Self) -> Self;
    fn scale(self, k: f32) -> Self;
}

impl Lane for f32 {
    #[inline]
    fn add(self, o: f32) -> f32 {
        self + o
    }
    #[inline]
    fn sub(self, o: f32) -> f32 {
        self - o
    }
    #[inline]
    fn scale(self, k: f32) -> f32 {
        self * k
    }
}

impl Lane for [f32; 4] {
    #[inline]
    fn add(self, o: Self) -> Self {
        [self[0] + o[0], self[1] + o[1], self[2] + o[2], self[3] + o[3]]
    }
    #[inline]
    fn sub(self, o: Self) -> Self {
        [self[0] - o[0], self[1] - o[1], self[2] - o[2], self[3] - o[3]]
    }
    #[inline]
    fn scale(self, k: f32) -> Self {
        [self[0] * k, self[1] * k, self[2] * k, self[3] * k]
    }
}

/// The radii of three box blurs that together blur like a Gaussian of `sigma`.
fn box_radii(sigma: f32) -> [usize; 3] {
    let n = 3.0f32;
    let ideal = (12.0 * sigma * sigma / n + 1.0).sqrt();
    let mut wl = ideal.floor() as i64;
    if wl % 2 == 0 {
        wl -= 1;
    }
    let wl = wl.max(1);
    let wu = wl + 2;
    let m = ((12.0 * sigma * sigma - n * (wl * wl) as f32 - 4.0 * n * wl as f32 - 3.0 * n) / (-4.0 * wl as f32 - 4.0)).round() as i64;
    let r = |i: i64| (((if i < m { wl } else { wu }) - 1).max(0) / 2) as usize;
    [r(0), r(1), r(2)]
}

fn box_line<T: Lane>(src: &[T], dst: &mut [T], r: usize) {
    let n = src.len();
    if n == 0 {
        return;
    }
    if r == 0 {
        dst.copy_from_slice(src);
        return;
    }
    let last = n as isize - 1;
    let at = |i: isize| src[i.clamp(0, last) as usize];
    let rr = r as isize;
    let mut acc = T::default();
    for i in -rr..=rr {
        acc = acc.add(at(i));
    }
    let k = 1.0 / (2 * r + 1) as f32;
    for (i, d) in dst.iter_mut().enumerate() {
        *d = acc.scale(k);
        let i = i as isize;
        acc = acc.add(at(i + rr + 1)).sub(at(i - rr));
    }
}

pub(crate) fn transpose<T: Lane>(src: &[T], w: usize, h: usize) -> Vec<T> {
    let mut out = vec![T::default(); w * h];
    par_rows(&mut out, h, |x, col| {
        for (y, v) in col.iter_mut().enumerate() {
            *v = src[y * w + x];
        }
    });
    out
}

/// Gaussian blur of `sigma` pixels (three box passes each way), the edges repeated.
pub(crate) fn blur<T: Lane>(data: &mut Vec<T>, w: usize, h: usize, sigma: f32) {
    if sigma < 0.25 || w == 0 || h == 0 || data.len() != w * h {
        return;
    }
    let radii = box_radii(sigma);
    let mut a = std::mem::take(data);
    let mut b = vec![T::default(); a.len()];
    for r in radii {
        if r > 0 {
            par_rows(&mut b, w, |y, row| box_line(&a[y * w..(y + 1) * w], row, r));
            std::mem::swap(&mut a, &mut b);
        }
    }
    let mut t = transpose(&a, w, h);
    for r in radii {
        if r > 0 {
            par_rows(&mut b, h, |x, col| box_line(&t[x * h..(x + 1) * h], col, r));
            std::mem::swap(&mut t, &mut b);
        }
    }
    *data = transpose(&t, h, w);
}

/// A plane blurred as if it went on past the picture's edges with the value `pad`.
pub(crate) fn blur_padded(plane: &[f32], w: usize, h: usize, sigma: f32, pad: f32) -> Vec<f32> {
    if sigma < 0.25 {
        return plane.to_vec();
    }
    let p = (sigma * 3.0).ceil() as usize + 2;
    let (pw, ph) = (w + 2 * p, h + 2 * p);
    let mut big = vec![pad; pw * ph];
    for y in 0..h {
        big[(y + p) * pw + p..(y + p) * pw + p + w].copy_from_slice(&plane[y * w..(y + 1) * w]);
    }
    blur(&mut big, pw, ph, sigma);
    let mut out = vec![0.0; w * h];
    for y in 0..h {
        out[y * w..(y + 1) * w].copy_from_slice(&big[(y + p) * pw + p..(y + p) * pw + p + w]);
    }
    out
}

/// Bilinear sample of a plane; `outside` beyond its edges (None: the edge repeated).
#[inline]
pub(crate) fn sample1(p: &[f32], w: usize, h: usize, x: f32, y: f32, outside: Option<f32>) -> f32 {
    if !(x.is_finite() && y.is_finite()) {
        return outside.unwrap_or(0.0);
    }
    let x = x.clamp(-1.0e6, 1.0e6);
    let y = y.clamp(-1.0e6, 1.0e6);
    let (x0, y0) = (x.floor(), y.floor());
    let (fx, fy) = (x - x0, y - y0);
    let (ix, iy) = (x0 as i64, y0 as i64);
    let (wi, hi) = (w as i64, h as i64);
    let get = |xx: i64, yy: i64| -> f32 {
        match outside {
            Some(v) if xx < 0 || yy < 0 || xx >= wi || yy >= hi => v,
            _ => p[(yy.clamp(0, hi - 1) * wi + xx.clamp(0, wi - 1)) as usize],
        }
    };
    let (a, b, c, d) = (get(ix, iy), get(ix + 1, iy), get(ix, iy + 1), get(ix + 1, iy + 1));
    (a * (1.0 - fx) + b * fx) * (1.0 - fy) + (c * (1.0 - fx) + d * fx) * fy
}

/// What a sample beyond the picture's edge takes.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Edge {
    /// The nearest edge pixel.
    Clamp,
    /// Around across, the edge repeated down.
    WrapX,
}

#[inline]
pub(crate) fn fetch(src: &[Px], w: usize, h: usize, x: i64, y: i64, e: Edge) -> Px {
    let (wi, hi) = (w as i64, h as i64);
    let (x, y) = match e {
        Edge::Clamp => (x.clamp(0, wi - 1), y.clamp(0, hi - 1)),
        Edge::WrapX => (x.rem_euclid(wi), y.clamp(0, hi - 1)),
    };
    src[(y * wi + x) as usize]
}

/// Bilinear sample of pixels.
#[inline]
pub(crate) fn sample(src: &[Px], w: usize, h: usize, x: f32, y: f32, e: Edge) -> Px {
    if !(x.is_finite() && y.is_finite()) {
        return [0.0; 4];
    }
    let x = x.clamp(-1.0e6, 1.0e6);
    let y = y.clamp(-1.0e6, 1.0e6);
    let (x0, y0) = (x.floor(), y.floor());
    let (fx, fy) = (x - x0, y - y0);
    let (ix, iy) = (x0 as i64, y0 as i64);
    let (a, b, c, d) = (fetch(src, w, h, ix, iy, e), fetch(src, w, h, ix + 1, iy, e), fetch(src, w, h, ix, iy + 1, e), fetch(src, w, h, ix + 1, iy + 1, e));
    let mut o = [0.0; 4];
    for i in 0..4 {
        o[i] = (a[i] * (1.0 - fx) + b[i] * fx) * (1.0 - fy) + (c[i] * (1.0 - fx) + d[i] * fx) * fy;
    }
    o
}

/// Each pixel taken from where `map(x, y)` says in the original.
pub(crate) fn warp(pm: &mut Pixmap, orig: &Pixmap, e: Edge, map: impl Fn(f32, f32) -> (f32, f32) + Sync) {
    let (w, h) = dims(orig);
    let src = premuls(orig);
    par_rows(pm.pixels_mut(), w, |y, row| {
        for (x, p) in row.iter_mut().enumerate() {
            let (sx, sy) = map(x as f32, y as f32);
            *p = pack_pm(sample(&src, w, h, sx, sy, e));
        }
    });
}

/// Gradient magnitude of a plane (Sobel, a step of 1 gives about 1).
pub(crate) fn sobel(p: &[f32], w: usize, h: usize) -> Vec<f32> {
    let mut out = vec![0f32; w * h];
    let (wi, hi) = (w as i64, h as i64);
    par_rows(&mut out, w, |y, row| {
        let at = |x: i64, y: i64| p[(y.clamp(0, hi - 1) * wi + x.clamp(0, wi - 1)) as usize];
        let y = y as i64;
        for (x, o) in row.iter_mut().enumerate() {
            let x = x as i64;
            let gx = at(x + 1, y - 1) + 2.0 * at(x + 1, y) + at(x + 1, y + 1) - at(x - 1, y - 1) - 2.0 * at(x - 1, y) - at(x - 1, y + 1);
            let gy = at(x - 1, y + 1) + 2.0 * at(x, y + 1) + at(x + 1, y + 1) - at(x - 1, y - 1) - 2.0 * at(x, y - 1) - at(x + 1, y - 1);
            *o = (gx * gx + gy * gy).sqrt() / 4.0;
        }
    });
    out
}

/// Average of a plane along a line through each pixel (`len` pixels at `angle`°).
fn line_blur(p: &[f32], w: usize, h: usize, angle: f32, len: f32) -> Vec<f32> {
    let n = (len / 1.5).round().clamp(1.0, 40.0) as i32;
    let (dx, dy) = (angle.to_radians().cos() * len / (2 * n) as f32, -angle.to_radians().sin() * len / (2 * n) as f32);
    let mut out = vec![0f32; w * h];
    par_rows(&mut out, w, |y, row| {
        for (x, o) in row.iter_mut().enumerate() {
            let mut acc = 0.0;
            for k in -n..=n {
                acc += sample1(p, w, h, x as f32 + dx * k as f32, y as f32 + dy * k as f32, None);
            }
            *o = acc / (2 * n + 1) as f32;
        }
    });
    out
}

// ---------------------------------------------------------------------------------------------
// Distance fields

const FAR: f64 = 1.0e20;

/// One line of the exact squared distance transform (lower envelope of parabolas).
fn dt_line(f: &[f64], d: &mut [f64], v: &mut [usize], z: &mut [f64]) {
    let n = f.len();
    if n == 0 {
        return;
    }
    let mut k = 0usize;
    v[0] = 0;
    z[0] = f64::NEG_INFINITY;
    z[1] = f64::INFINITY;
    for q in 1..n {
        let fq = f[q] + (q * q) as f64;
        let mut s;
        loop {
            let p = v[k];
            s = (fq - (f[p] + (p * p) as f64)) / (2.0 * (q - p) as f64);
            if s <= z[k] && k > 0 {
                k -= 1;
            } else {
                break;
            }
        }
        k += 1;
        v[k] = q;
        z[k] = s;
        z[k + 1] = f64::INFINITY;
    }
    k = 0;
    for (q, dq) in d.iter_mut().enumerate().take(n) {
        while z[k + 1] < q as f64 {
            k += 1;
        }
        let p = v[k];
        let t = q as f64 - p as f64;
        *dq = t * t + f[p];
    }
}

fn dt_run(f: &[f64], out: &mut [f32]) {
    let n = f.len();
    let (mut d, mut v, mut z) = (vec![0.0f64; n], vec![0usize; n], vec![0.0f64; n + 1]);
    dt_line(f, &mut d, &mut v, &mut z);
    for (o, x) in out.iter_mut().zip(d) {
        *o = x as f32;
    }
}

/// Squared distance from every pixel to the nearest pixel where `seed` is true.
pub(crate) fn edt_sq(seed: &[bool], w: usize, h: usize) -> Vec<f32> {
    let mut cols = vec![0f32; w * h];
    par_rows(&mut cols, h, |x, col| {
        let f: Vec<f64> = (0..h).map(|y| if seed[y * w + x] { 0.0 } else { FAR }).collect();
        dt_run(&f, col);
    });
    let mut out = vec![0f32; w * h];
    par_rows(&mut out, w, |y, row| {
        let f: Vec<f64> = (0..w).map(|x| cols[x * h + y] as f64).collect();
        dt_run(&f, row);
    });
    out
}

/// Distances (pixels) from every pixel to the nearest one inside `plane`'s shape (≥ ½) and to
/// the nearest one outside it. Beyond the picture's edge counts as outside (as inside with
/// `ring_inside`).
pub(crate) fn distances(plane: &[f32], w: usize, h: usize, ring_inside: bool) -> (Vec<f32>, Vec<f32>) {
    let (pw, ph) = (w + 2, h + 2);
    let mut inside = vec![ring_inside; pw * ph];
    for y in 0..h {
        for x in 0..w {
            inside[(y + 1) * pw + x + 1] = plane[y * w + x] >= 0.5;
        }
    }
    let outside: Vec<bool> = inside.iter().map(|b| !*b).collect();
    let (a, b) = (edt_sq(&inside, pw, ph), edt_sq(&outside, pw, ph));
    let crop = |d: &[f32]| -> Vec<f32> {
        let mut o = vec![0f32; w * h];
        for y in 0..h {
            for x in 0..w {
                o[y * w + x] = d[(y + 1) * pw + x + 1].sqrt();
            }
        }
        o
    };
    (crop(&a), crop(&b))
}

/// How far each pixel is from the shape's edge: positive inside, negative outside (the
/// partly covered edge pixels by how much they are).
pub(crate) fn signed(alpha: &[f32], d_in: &[f32], d_out: &[f32]) -> Vec<f32> {
    alpha
        .iter()
        .enumerate()
        .map(|(i, &a)| {
            let s = if a >= 0.5 { d_out[i] - 0.5 } else { -(d_in[i] - 0.5) };
            if a > 0.0 && a < 1.0 && s.abs() < 1.0 {
                a - 0.5
            } else {
                s
            }
        })
        .collect()
}

// ---------------------------------------------------------------------------------------------
// Noise

#[inline]
pub(crate) fn hash(x: i32, y: i32, s: u32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x8da6_b343) ^ (y as u32).wrapping_mul(0xd816_3841) ^ s.wrapping_mul(0xcb1a_b31f) ^ 0x9e37_79b9;
    h ^= h >> 16;
    h = h.wrapping_mul(0x7feb_352d);
    h ^= h >> 15;
    h = h.wrapping_mul(0x846c_a68b);
    h ^= h >> 16;
    h
}

/// A number 0..1 for a grid point (the same every time).
#[inline]
pub(crate) fn rnd(x: i32, y: i32, s: u32) -> f32 {
    (hash(x, y, s) >> 8) as f32 / 16_777_216.0
}

/// Smooth noise 0..1 (values on a grid, eased between).
pub(crate) fn value_noise(x: f32, y: f32, s: u32) -> f32 {
    let (x0, y0) = (x.floor(), y.floor());
    let (ix, iy) = (x0 as i32, y0 as i32);
    let (fx, fy) = (x - x0, y - y0);
    let sm = |t: f32| t * t * (3.0 - 2.0 * t);
    let (u, v) = (sm(fx), sm(fy));
    let top = lerp(rnd(ix, iy, s), rnd(ix + 1, iy, s), u);
    let bot = lerp(rnd(ix, iy + 1, s), rnd(ix + 1, iy + 1, s), u);
    lerp(top, bot, v)
}

const GRAD: [(f32, f32); 8] = [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0), (0.7071, 0.7071), (-0.7071, 0.7071), (0.7071, -0.7071), (-0.7071, -0.7071)];

/// Gradient noise, about −0.7..0.7.
pub(crate) fn perlin(x: f32, y: f32, s: u32) -> f32 {
    let (x0, y0) = (x.floor(), y.floor());
    let (ix, iy) = (x0 as i32, y0 as i32);
    let (fx, fy) = (x - x0, y - y0);
    let g = |cx: i32, cy: i32, dx: f32, dy: f32| {
        let (gx, gy) = GRAD[(hash(cx, cy, s) & 7) as usize];
        gx * dx + gy * dy
    };
    let fade = |t: f32| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    let (u, v) = (fade(fx), fade(fy));
    let a = lerp(g(ix, iy, fx, fy), g(ix + 1, iy, fx - 1.0, fy), u);
    let b = lerp(g(ix, iy + 1, fx, fy - 1.0), g(ix + 1, iy + 1, fx - 1.0, fy - 1.0), u);
    lerp(a, b, v)
}

/// Fractal noise 0..1: `octaves` layers, each twice as fine and half as strong; `turbulent`
/// folds them (billowy).
pub(crate) fn fbm(x: f32, y: f32, octaves: u32, s: u32, turbulent: bool) -> f32 {
    let (mut sum, mut amp, mut f, mut norm) = (0.0f32, 1.0f32, 1.0f32, 0.0f32);
    for o in 0..octaves.clamp(1, 12) {
        let n = perlin(x * f + o as f32 * 17.31, y * f - o as f32 * 9.13, s.wrapping_add(o.wrapping_mul(7919)));
        sum += if turbulent { n.abs() * 2.0 } else { n } * amp;
        norm += amp;
        amp *= 0.5;
        f *= 2.0;
    }
    let v = sum / norm.max(1e-6);
    if turbulent {
        (v * 1.2).clamp(0.0, 1.0)
    } else {
        (v * 0.85 + 0.5).clamp(0.0, 1.0)
    }
}

fn row_rng(seed: u64, y: usize) -> fastrand::Rng {
    fastrand::Rng::with_seed(seed ^ (y as u64 + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15))
}

/// A normally distributed number (mean 0, deviation 1).
fn gauss(rng: &mut fastrand::Rng) -> f32 {
    let u1 = rng.f32().max(1e-7);
    let u2 = rng.f32();
    (-2.0 * u1.ln()).sqrt() * (TAU * u2).cos()
}

// ---------------------------------------------------------------------------------------------
// Blend modes (the layer styles and the colour filters)

#[inline]
fn soft_light(cb: f32, cs: f32) -> f32 {
    if cs <= 0.5 {
        cb - (1.0 - 2.0 * cs) * cb * (1.0 - cb)
    } else {
        let d = if cb <= 0.25 { ((16.0 * cb - 12.0) * cb + 4.0) * cb } else { cb.sqrt() };
        cb + (2.0 * cs - 1.0) * (d - cb)
    }
}

#[inline]
fn blend_ch(mode: Blend, cb: f32, cs: f32) -> f32 {
    match mode {
        Blend::Multiply => cb * cs,
        Blend::Screen => cb + cs - cb * cs,
        Blend::Overlay => {
            if cb <= 0.5 {
                2.0 * cb * cs
            } else {
                1.0 - 2.0 * (1.0 - cb) * (1.0 - cs)
            }
        }
        Blend::Darken => cb.min(cs),
        Blend::Lighten => cb.max(cs),
        Blend::ColorDodge => {
            if cb <= 0.0 {
                0.0
            } else if cs >= 1.0 {
                1.0
            } else {
                (cb / (1.0 - cs)).min(1.0)
            }
        }
        Blend::ColorBurn => {
            if cb >= 1.0 {
                1.0
            } else if cs <= 0.0 {
                0.0
            } else {
                1.0 - ((1.0 - cb) / cs).min(1.0)
            }
        }
        Blend::HardLight => {
            if cs <= 0.5 {
                2.0 * cb * cs
            } else {
                1.0 - 2.0 * (1.0 - cb) * (1.0 - cs)
            }
        }
        Blend::SoftLight => soft_light(cb, cs),
        Blend::Difference => (cb - cs).abs(),
        Blend::Exclusion => cb + cs - 2.0 * cb * cs,
        Blend::Add => (cb + cs).min(1.0),
        _ => cs,
    }
}

#[inline]
fn lum3(c: [f32; 3]) -> f32 {
    0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2]
}

fn clip_color(c: [f32; 3]) -> [f32; 3] {
    let l = lum3(c);
    let n = c[0].min(c[1]).min(c[2]);
    let x = c[0].max(c[1]).max(c[2]);
    let mut o = c;
    if n < 0.0 {
        for v in &mut o {
            *v = l + (*v - l) * l / (l - n).max(1e-6);
        }
    }
    if x > 1.0 {
        for v in &mut o {
            *v = l + (*v - l) * (1.0 - l) / (x - l).max(1e-6);
        }
    }
    o
}

/// `c` with the lightness `l` (its hue and saturation kept).
pub(crate) fn set_lum(c: [f32; 3], l: f32) -> [f32; 3] {
    let d = l - lum3(c);
    clip_color([c[0] + d, c[1] + d, c[2] + d])
}

fn sat3(c: [f32; 3]) -> f32 {
    c[0].max(c[1]).max(c[2]) - c[0].min(c[1]).min(c[2])
}

fn set_sat(c: [f32; 3], s: f32) -> [f32; 3] {
    let mx = c[0].max(c[1]).max(c[2]);
    let mn = c[0].min(c[1]).min(c[2]);
    if mx - mn <= 1e-6 {
        return [0.0; 3];
    }
    c.map(|v| (v - mn) * s / (mx - mn))
}

/// Backdrop `cb` and source `cs` (straight colours) through a blend mode.
pub(crate) fn blend_rgb(mode: Blend, cb: [f32; 3], cs: [f32; 3]) -> [f32; 3] {
    match mode {
        Blend::Hue => set_lum(set_sat(cs, sat3(cb)), lum3(cb)),
        Blend::Saturation => set_lum(set_sat(cb, sat3(cs)), lum3(cb)),
        Blend::Color => set_lum(cs, lum3(cb)),
        Blend::Luminosity => set_lum(cb, lum3(cs)),
        _ => [blend_ch(mode, cb[0], cs[0]), blend_ch(mode, cb[1], cs[1]), blend_ch(mode, cb[2], cs[2])],
    }
}

/// Colour `cs` with opacity `a` drawn over the premultiplied pixel `b` with a blend mode.
#[inline]
pub(crate) fn over(b: Px, cs: [f32; 3], a: f32, mode: Blend) -> Px {
    let a = a.clamp(0.0, 1.0);
    if a <= 0.0 {
        return b;
    }
    let ab = b[3];
    let cb = if ab > 0.0 { [b[0] / ab, b[1] / ab, b[2] / ab] } else { [0.0; 3] };
    let bl = blend_rgb(mode, cb, cs);
    let mut o = [0.0; 4];
    for i in 0..3 {
        o[i] = (1.0 - a) * b[i] + a * ((1.0 - ab) * cs[i] + ab * bl[i]);
    }
    o[3] = a + ab * (1.0 - a);
    o
}

/// Colour `cs` mixed `k` into the premultiplied pixel `b` with a blend mode, its opacity kept
/// (effects inside a shape).
#[inline]
pub(crate) fn inside(b: Px, cs: [f32; 3], k: f32, mode: Blend) -> Px {
    let k = k.clamp(0.0, 1.0);
    let ab = b[3];
    if k <= 0.0 || ab <= 0.0 {
        return b;
    }
    let cb = [b[0] / ab, b[1] / ab, b[2] / ab];
    let bl = blend_rgb(mode, cb, cs);
    [lerp(cb[0], bl[0], k) * ab, lerp(cb[1], bl[1], k) * ab, lerp(cb[2], bl[2], k) * ab, ab]
}

// ---------------------------------------------------------------------------------------------
// Edge-preserving smoothing (surface blur, watercolour, comic)

/// Each pixel the average of its neighbours within `r` whose colour is near its own (straight
/// or premultiplied, as given); `t` how near (0..1). Across, then down (two passes of a line
/// each instead of a whole square: much quicker, and alike to the eye).
fn edge_preserving(src: &[Px], w: usize, h: usize, r: i64, t: f32) -> Vec<Px> {
    let step = (r / 12).max(1);
    let reach = (r / step) * step;
    let t = t.max(1e-3);
    let pass = |src: &[Px], across: bool| -> Vec<Px> {
        let mut out = vec![[0f32; 4]; w * h];
        par_rows(&mut out, w, |y, row| {
            for (x, o) in row.iter_mut().enumerate() {
                let c = src[y * w + x];
                let (mut acc, mut ws) = ([0f32; 4], 0f32);
                let mut k = -reach;
                while k <= reach {
                    let q = if across { fetch(src, w, h, x as i64 + k, y as i64, Edge::Clamp) } else { fetch(src, w, h, x as i64, y as i64 + k, Edge::Clamp) };
                    let d = (q[0] - c[0]).abs().max((q[1] - c[1]).abs()).max((q[2] - c[2]).abs()).max((q[3] - c[3]).abs());
                    let wgt = 1.0 - d / t;
                    if wgt > 0.0 {
                        for i in 0..4 {
                            acc[i] += q[i] * wgt;
                        }
                        ws += wgt;
                    }
                    k += step;
                }
                *o = if ws > 0.0 { acc.map(|v| v / ws) } else { c };
            }
        });
        out
    };
    let a = pass(src, true);
    pass(&a, false)
}

// ---------------------------------------------------------------------------------------------
// Desenfocar

/// «Desenfoque de lente»: each pixel the average of a disc (a lens' out-of-focus spot); bright
/// pixels weigh more, so highlights open into round spots.
pub(crate) fn lens_blur(pm: &mut Pixmap, orig: &Pixmap, radius: f32, bloom: f32, threshold: f32) {
    let (w, h) = dims(orig);
    let r = radius.round().clamp(1.0, 100.0) as i32;
    let thr = (threshold / 100.0).clamp(0.0, 0.99);
    let boost = bloom.max(0.0) / 100.0 * 12.0;
    let src: Vec<[f32; 5]> = orig
        .pixels()
        .iter()
        .map(|p| {
            let (c, s) = (pm1(*p), un(*p));
            let l = luma(s);
            let k = if l > thr { ((l - thr) / (1.0 - thr)).powi(2) } else { 0.0 };
            let wgt = 1.0 + boost * k * c[3];
            [c[0] * wgt, c[1] * wgt, c[2] * wgt, c[3] * wgt, wgt]
        })
        .collect();
    // Each row's running sums: a span of a row is a difference of two of them.
    let mut pre = vec![[0f32; 5]; (w + 1) * h];
    par_rows(&mut pre, w + 1, |y, row| {
        let mut acc = [0f32; 5];
        row[0] = acc;
        for x in 0..w {
            let s = src[y * w + x];
            for i in 0..5 {
                acc[i] += s[i];
            }
            row[x + 1] = acc;
        }
    });
    drop(src);
    let spans: Vec<i32> = (-r..=r).map(|dy| (((r * r - dy * dy) as f32).sqrt() + 0.5).floor() as i32).collect();
    par_rows(pm.pixels_mut(), w, |y, row| {
        for (x, p) in row.iter_mut().enumerate() {
            let mut acc = [0f32; 5];
            for (k, dy) in (-r..=r).enumerate() {
                let yy = (y as i32 + dy).clamp(0, h as i32 - 1) as usize;
                let hw = spans[k];
                let x0 = (x as i32 - hw).max(0) as usize;
                let x1 = (x as i32 + hw + 1).min(w as i32) as usize;
                let (a, b) = (pre[yy * (w + 1) + x0], pre[yy * (w + 1) + x1]);
                for i in 0..5 {
                    acc[i] += b[i] - a[i];
                }
            }
            let n = acc[4].max(1e-6);
            *p = pack_pm([acc[0] / n, acc[1] / n, acc[2] / n, acc[3] / n]);
        }
    });
}

/// «Desenfoque giratorio»: along arcs round a centre. A few passes of eight turned copies, each
/// pass turning eight times as far as the one before, average the whole arc (as many samples
/// as pixels along the longest arc, without one turn worked out per pixel).
pub(crate) fn spin_blur(pm: &mut Pixmap, orig: &Pixmap, angle: f32, cx: f32, cy: f32) {
    let (w, h) = dims(orig);
    let (ox, oy) = (cx / 100.0 * w as f32, cy / 100.0 * h as f32);
    let a = angle.abs().to_radians().min(TAU);
    // The farthest corner's arc, in pixels: enough passes that the finest step is a pixel.
    let far = [(0.0, 0.0), (w as f32, 0.0), (0.0, h as f32), (w as f32, h as f32)].iter().map(|(x, y)| ((x - ox).powi(2) + (y - oy).powi(2)).sqrt()).fold(0.0f32, f32::max);
    let arc = far * a;
    if arc < 1.0 {
        return;
    }
    let passes = (arc.ln() / 8f32.ln()).ceil().clamp(1.0, 5.0) as i32;
    let mut cur = premuls(orig);
    for p in 0..passes {
        let span = a / 8f32.powi(passes - 1 - p);
        let turns: Vec<(f32, f32)> = (0..8).map(|k| (span * ((k as f32 + 0.5) / 8.0 - 0.5)).sin_cos()).collect();
        let src = std::mem::take(&mut cur);
        cur = vec![[0f32; 4]; w * h];
        par_rows(&mut cur, w, |y, row| {
            for (x, o) in row.iter_mut().enumerate() {
                let (dx, dy) = (x as f32 - ox, y as f32 - oy);
                if (dx * dx + dy * dy).sqrt() * span < 0.5 {
                    *o = src[y * w + x];
                    continue;
                }
                let mut acc = [0f32; 4];
                for &(s, c) in &turns {
                    let q = sample(&src, w, h, ox + dx * c - dy * s, oy + dx * s + dy * c, Edge::Clamp);
                    for i in 0..4 {
                        acc[i] += q[i];
                    }
                }
                *o = acc.map(|v| v / 8.0);
            }
        });
    }
    put_premul(pm, &cur);
}

/// «Desenfoque de superficie»: blurs inside areas of like colour, keeping their edges.
pub(crate) fn surface_blur(pm: &mut Pixmap, orig: &Pixmap, radius: f32, threshold: f32) {
    let (w, h) = dims(orig);
    let src = premuls(orig);
    let out = edge_preserving(&src, w, h, radius.round().clamp(1.0, 60.0) as i64, threshold / 255.0 * 2.5);
    put_premul(pm, &out);
}

/// «Desenfoque inteligente»: smooth areas blurred, their edges left sharp (or shown alone, or
/// drawn over the picture).
pub(crate) fn smart_blur(pm: &mut Pixmap, orig: &Pixmap, radius: f32, threshold: f32, mode: SmartBlurMode) {
    let (w, h) = dims(orig);
    let p = premuls(orig);
    let l: Vec<f32> = p.iter().map(|c| luma(*c)).collect();
    let thr = threshold / 255.0;
    let edges: Vec<f32> = sobel(&l, w, h).iter().map(|m| smooth(thr * 0.8, thr * 1.25 + 0.002, *m)).collect();
    match mode {
        SmartBlurMode::Normal => {
            let mut b = p.clone();
            blur(&mut b, w, h, radius / 2.0);
            let mut near = edges.clone();
            blur(&mut near, w, h, (radius / 3.0).max(0.8));
            let out: Vec<Px> = (0..w * h).map(|i| mix(b[i], p[i], (near[i] * 3.0).min(1.0))).collect();
            put_premul(pm, &out);
        }
        SmartBlurMode::EdgesOnly => {
            let out: Vec<Px> = (0..w * h).map(|i| [edges[i], edges[i], edges[i], p[i][3]]).collect();
            put_straight(pm, &out);
        }
        SmartBlurMode::Overlay => {
            let s = straight(orig);
            let out: Vec<Px> = (0..w * h).map(|i| mix(s[i], [1.0, 1.0, 1.0, s[i][3]], edges[i])).collect();
            put_straight(pm, &out);
        }
    }
}

/// «Efecto miniatura»: a sharp band (at `center` % down, `angle`° across), more blur
/// the farther from it, as a miniature.
#[allow(clippy::too_many_arguments)]
pub(crate) fn tilt_shift(pm: &mut Pixmap, orig: &Pixmap, center: f32, focus: f32, transition: f32, radius: f32, angle: f32) {
    let (w, h) = dims(orig);
    let p0 = premuls(orig);
    let mut levels: Vec<Vec<PremultipliedColorU8>> = vec![orig.pixels().to_vec()];
    for k in 1..=3 {
        let mut b = p0.clone();
        blur(&mut b, w, h, radius / 2.0 * k as f32 / 3.0);
        levels.push(b.iter().map(|c| pack_pm(*c)).collect());
    }
    drop(p0);
    let (cy, a) = (center / 100.0 * h as f32, angle.to_radians());
    let (nx, ny) = (-a.sin(), a.cos());
    let half = focus / 100.0 * h as f32 / 2.0;
    let tr = (transition / 100.0 * h as f32).max(1.0);
    let cx = w as f32 / 2.0;
    par_rows(pm.pixels_mut(), w, |y, row| {
        for (x, p) in row.iter_mut().enumerate() {
            let d = ((x as f32 - cx) * nx + (y as f32 - cy) * ny).abs();
            let t = smooth(0.0, 1.0, (d - half) / tr) * 3.0;
            let i = (t.floor() as usize).min(2);
            let f = t - i as f32;
            let k = y * w + x;
            *p = pack_pm(mix(pm1(levels[i][k]), pm1(levels[i + 1][k]), f));
        }
    });
}

/// «Promedio»: the picture's average colour (its transparency kept).
pub(crate) fn average(pm: &mut Pixmap, amount: f32) {
    let (mut acc, mut ws) = ([0f64; 3], 0f64);
    for p in pm.pixels() {
        let c = un(*p);
        for i in 0..3 {
            acc[i] += (c[i] * c[3]) as f64;
        }
        ws += c[3] as f64;
    }
    if ws <= 0.0 {
        return;
    }
    let avg = acc.map(|v| (v / ws) as f32);
    let k = amount / 100.0;
    map_px(pm, |_, _, c| [lerp(c[0], avg[0], k), lerp(c[1], avg[1], k), lerp(c[2], avg[2], k), c[3]]);
}

// ---------------------------------------------------------------------------------------------
// Enfocar

/// «Enfoque inteligente»: sharpens lightness only, leaves faint noise alone and keeps halos
/// within the local light and dark.
pub(crate) fn smart_sharpen(pm: &mut Pixmap, orig: &Pixmap, amount: f32, radius: f32, noise: f32) {
    let (w, h) = dims(orig);
    let s = straight(orig);
    let l: Vec<f32> = s.iter().map(|c| luma(*c)).collect();
    let mut b = l.clone();
    blur(&mut b, w, h, radius.max(0.3));
    let n = noise / 100.0 * 0.05;
    let k = amount / 100.0;
    let (wi, hi) = (w as i64, h as i64);
    par_rows(pm.pixels_mut(), w, |y, row| {
        for (x, p) in row.iter_mut().enumerate() {
            let i = y * w + x;
            let c = s[i];
            if c[3] <= 0.0 {
                continue;
            }
            let d = l[i] - b[i];
            let d = d.signum() * (d.abs() - n).max(0.0);
            let (mut lo, mut top) = (1.0f32, 0.0f32);
            for dy in -1..=1i64 {
                for dx in -1..=1i64 {
                    let v = l[((y as i64 + dy).clamp(0, hi - 1) * wi + (x as i64 + dx).clamp(0, wi - 1)) as usize];
                    lo = lo.min(v);
                    top = top.max(v);
                }
            }
            let nl = (l[i] + k * d).clamp(lo - 0.05, top + 0.05);
            let dl = nl - l[i];
            *p = pack([c[0] + dl, c[1] + dl, c[2] + dl, c[3]]);
        }
    });
}

/// «Eliminar media»: each pixel minus the average of its eight neighbours (strong sharpening).
pub(crate) fn mean_removal(pm: &mut Pixmap, orig: &Pixmap, amount: f32) {
    let (w, h) = dims(orig);
    let src = premuls(orig);
    let k = amount / 100.0;
    par_rows(pm.pixels_mut(), w, |y, row| {
        for (x, p) in row.iter_mut().enumerate() {
            let c = src[y * w + x];
            let mut s = [0f32; 3];
            for dy in -1..=1i64 {
                for dx in -1..=1i64 {
                    if dx != 0 || dy != 0 {
                        let q = fetch(&src, w, h, x as i64 + dx, y as i64 + dy, Edge::Clamp);
                        for i in 0..3 {
                            s[i] += q[i];
                        }
                    }
                }
            }
            let mut o = c;
            for i in 0..3 {
                o[i] = c[i] + (8.0 * c[i] - s[i]) * k;
            }
            *p = pack_pm(o);
        }
    });
}

/// «Enfocar bordes»: an unsharp mask that only acts where there is an edge.
pub(crate) fn sharpen_edges(pm: &mut Pixmap, orig: &Pixmap, amount: f32, radius: f32, threshold: f32) {
    let (w, h) = dims(orig);
    let s = straight(orig);
    let mut b = s.clone();
    blur(&mut b, w, h, radius.max(0.3));
    let (k, t) = (amount / 100.0, threshold / 255.0);
    par_rows(pm.pixels_mut(), w, |y, row| {
        for (x, p) in row.iter_mut().enumerate() {
            let i = y * w + x;
            let c = s[i];
            if c[3] <= 0.0 {
                continue;
            }
            let d = [c[0] - b[i][0], c[1] - b[i][1], c[2] - b[i][2]];
            let m = d[0].abs().max(d[1].abs()).max(d[2].abs());
            let wgt = smooth(t, t * 2.0 + 0.01, m);
            *p = pack([c[0] + d[0] * k * wgt, c[1] + d[1] * k * wgt, c[2] + d[2] * k * wgt, c[3]]);
        }
    });
}

// ---------------------------------------------------------------------------------------------
// Ruido

/// «Reducir ruido»: lightness smoothed where neighbours are alike, colour blotches blurred away.
pub(crate) fn reduce_noise(pm: &mut Pixmap, orig: &Pixmap, strength: f32, details: f32, color: f32) {
    let (w, h) = dims(orig);
    let s = straight(orig);
    let y0: Vec<f32> = s.iter().map(|c| luma(*c)).collect();
    let mut cb: Vec<f32> = s.iter().zip(&y0).map(|(c, l)| c[2] - l).collect();
    let mut cr: Vec<f32> = s.iter().zip(&y0).map(|(c, l)| c[0] - l).collect();
    let sc = color / 100.0 * 5.0;
    blur(&mut cb, w, h, sc);
    blur(&mut cr, w, h, sc);
    let st = strength.clamp(0.0, 10.0);
    let ss = 0.6 + st * 0.35;
    let rad = (ss * 2.0).ceil() as i64;
    let step = if rad > 4 { 2 } else { 1 };
    let sr = 0.012 + st * 0.01;
    let range: Vec<f32> = (0..1024).map(|i| (-((i as f32 / 1023.0).powi(2)) / (2.0 * sr * sr)).exp()).collect();
    let side = (2 * rad + 1) as usize;
    let near: Vec<f32> = (0..side * side).map(|k| (-(((k / side) as i64 - rad).pow(2) + ((k % side) as i64 - rad).pow(2)) as f32 / (2.0 * ss * ss)).exp()).collect();
    let keep = details / 100.0 * 0.7;
    let (wi, hi) = (w as i64, h as i64);
    par_rows(pm.pixels_mut(), w, |y, row| {
        for (x, p) in row.iter_mut().enumerate() {
            let i = y * w + x;
            if s[i][3] <= 0.0 {
                continue;
            }
            let c = y0[i];
            let (mut acc, mut ws) = (0f32, 0f32);
            let mut dy = -rad;
            while dy <= rad {
                let mut dx = -rad;
                while dx <= rad {
                    let q = y0[((y as i64 + dy).clamp(0, hi - 1) * wi + (x as i64 + dx).clamp(0, wi - 1)) as usize];
                    let wgt = near[((dy + rad) as usize) * side + (dx + rad) as usize] * range[((q - c).abs().min(1.0) * 1023.0) as usize];
                    acc += q * wgt;
                    ws += wgt;
                    dx += step;
                }
                dy += step;
            }
            let ly = lerp(acc / ws.max(1e-6), c, keep);
            let r = ly + cr[i];
            let b = ly + cb[i];
            let g = (ly - 0.2126 * r - 0.0722 * b) / 0.7152;
            *p = pack([r, g, b, s[i][3]]);
        }
    });
}

/// «Polvo y rasguños»: specks unlike their surroundings (by more than `threshold` levels) take
/// the middle value of their neighbourhood.
pub(crate) fn dust_scratches(pm: &mut Pixmap, orig: &Pixmap, radius: u32, threshold: f32) {
    let (w, h) = dims(orig);
    let src = orig.pixels();
    let r = radius.clamp(1, 8) as i64;
    let t = threshold.clamp(0.0, 255.0) as i32;
    let (wi, hi) = (w as i64, h as i64);
    par_rows(pm.pixels_mut(), w, |y, row| {
        let mut win: Vec<(u16, u32)> = Vec::with_capacity(((2 * r + 1) * (2 * r + 1)) as usize);
        let y = y as i64;
        for x in 0..wi {
            win.clear();
            for yy in (y - r).max(0)..=(y + r).min(hi - 1) {
                for xx in (x - r).max(0)..=(x + r).min(wi - 1) {
                    let k = (yy * wi + xx) as u32;
                    let p = src[k as usize];
                    win.push(((p.red() as u16 * 54 + p.green() as u16 * 183 + p.blue() as u16 * 19) >> 8, k));
                }
            }
            let mid = win.len() / 2;
            win.select_nth_unstable_by_key(mid, |e| e.0);
            let m = src[win[mid].1 as usize];
            let c = src[(y * wi + x) as usize];
            let d = (m.red() as i32 - c.red() as i32).abs().max((m.green() as i32 - c.green() as i32).abs()).max((m.blue() as i32 - c.blue() as i32).abs()).max((m.alpha() as i32 - c.alpha() as i32).abs());
            row[x as usize] = if d > t { m } else { c };
        }
    });
}

/// «Ruido gaussiano»: grain with a normal spread (finer and more natural than even noise).
pub(crate) fn gaussian_noise(pm: &mut Pixmap, amount: f32, mono: bool) {
    let w = pm.width() as usize;
    let sigma = amount / 100.0 * 0.4;
    par_rows(pm.pixels_mut(), w, |y, row| {
        let mut rng = row_rng(0x6a09_e667, y);
        for p in row.iter_mut() {
            if p.alpha() == 0 {
                continue;
            }
            let c = un(*p);
            let n0 = gauss(&mut rng) * sigma;
            let n = if mono { [n0; 3] } else { [n0, gauss(&mut rng) * sigma, gauss(&mut rng) * sigma] };
            *p = pack([c[0] + n[0], c[1] + n[1], c[2] + n[2], c[3]]);
        }
    });
}

/// «Píxeles al azar»: some pixels (`amount` %) take a neighbour's place, `repeat` times.
pub(crate) fn random_pick(pm: &mut Pixmap, amount: f32, repeat: u32) {
    let (w, h) = dims(pm);
    let p = amount / 100.0;
    for it in 0..repeat.clamp(1, 10) {
        let src = pm.pixels().to_vec();
        par_rows(pm.pixels_mut(), w, |y, row| {
            let mut rng = row_rng(0xbb67_ae85 + it as u64 * 977, y);
            for (x, o) in row.iter_mut().enumerate() {
                if rng.f32() < p {
                    let xx = (x as i64 + rng.i64(-1..=1)).clamp(0, w as i64 - 1) as usize;
                    let yy = (y as i64 + rng.i64(-1..=1)).clamp(0, h as i64 - 1) as usize;
                    *o = src[yy * w + xx];
                }
            }
        });
    }
}

// ---------------------------------------------------------------------------------------------
// Distorsionar

/// «Coordenadas polares»: the picture rolled round its centre (its top in the middle), or
/// unrolled back.
pub(crate) fn polar(pm: &mut Pixmap, orig: &Pixmap, mode: PolarMode) {
    let (w, h) = dims(orig);
    let (fw, fh) = (w as f32, h as f32);
    let (cx, cy) = (fw / 2.0, fh / 2.0);
    match mode {
        PolarMode::ToPolar => warp(pm, orig, Edge::WrapX, move |x, y| {
            let u = (x + 0.5 - cx) / cx;
            let v = (y + 0.5 - cy) / cy;
            let r = (u * u + v * v).sqrt();
            let th = u.atan2(-v);
            ((th / TAU).rem_euclid(1.0) * fw - 0.5, r * fh - 0.5)
        }),
        PolarMode::ToRect => warp(pm, orig, Edge::Clamp, move |x, y| {
            let th = (x + 0.5) / fw * TAU;
            let r = (y + 0.5) / fh;
            (cx + r * th.sin() * cx - 0.5, cy - r * th.cos() * cy - 0.5)
        }),
    }
}

/// «Cristal»: as seen through textured glass (frosted, blocks, small lenses or waves).
pub(crate) fn glass(pm: &mut Pixmap, orig: &Pixmap, distortion: f32, scale: f32, texture: GlassTexture) {
    let s = (24.0 * scale / 100.0).max(2.0);
    let height = move |x: f32, y: f32| -> f32 {
        match texture {
            GlassTexture::Frost => fbm(x / s * 1.6, y / s * 1.6, 3, 7, false),
            GlassTexture::Blocks => {
                let (fx, fy) = ((x / s).rem_euclid(1.0), (y / s).rem_euclid(1.0));
                (fx.min(1.0 - fx).min(fy).min(1.0 - fy) * 4.0).min(1.0)
            }
            GlassTexture::Lenses => {
                let (fx, fy) = ((x / s).rem_euclid(1.0) - 0.5, (y / s).rem_euclid(1.0) - 0.5);
                (1.0 - (fx * fx + fy * fy) * 4.0).max(0.0).sqrt()
            }
            GlassTexture::Waves => 0.5 + 0.25 * ((x / s * TAU).sin() + (y / s * TAU * 0.8).sin()),
        }
    };
    let k = distortion * s / 4.0;
    warp(pm, orig, Edge::Clamp, move |x, y| {
        let gx = height(x + 1.0, y) - height(x - 1.0, y);
        let gy = height(x, y + 1.0) - height(x, y - 1.0);
        (x + gx * k, y + gy * k)
    });
}

/// «Turbulencia»: each pixel pushed by smooth fractal noise.
pub(crate) fn turbulence(pm: &mut Pixmap, orig: &Pixmap, amount: f32, scale: f32, detail: u32) {
    let sc = scale.max(1.0);
    warp(pm, orig, Edge::Clamp, move |x, y| {
        let nx = fbm(x / sc, y / sc, detail, 11, false) * 2.0 - 1.0;
        let ny = fbm(x / sc + 31.7, y / sc - 12.9, detail, 23, false) * 2.0 - 1.0;
        (x + nx * amount, y + ny * amount)
    });
}

/// «Distorsión de lente»: barrel (positive) or pincushion (negative), the corners kept in place.
pub(crate) fn lens_distort(pm: &mut Pixmap, orig: &Pixmap, amount: f32) {
    let (w, h) = dims(orig);
    let k = (amount / 100.0 * 0.5).clamp(-0.45, 0.5);
    let (cx, cy) = (w as f32 / 2.0, h as f32 / 2.0);
    let rmax = (cx * cx + cy * cy).sqrt().max(1.0);
    warp(pm, orig, Edge::Clamp, move |x, y| {
        let (dx, dy) = ((x - cx) / rmax, (y - cy) / rmax);
        let f = (1.0 + k * (dx * dx + dy * dy)) / (1.0 + k);
        (cx + dx * f * rmax, cy + dy * f * rmax)
    });
}

/// «Rizo de océano»: as seen under rippled water.
pub(crate) fn ocean_ripple(pm: &mut Pixmap, orig: &Pixmap, size: f32, magnitude: f32) {
    let s = size.max(1.0) * 1.5;
    let n = move |x: f32, y: f32| perlin(x / s, y / s, 5) + 0.5 * perlin(x / s * 2.0, y / s * 2.0, 6);
    let k = magnitude * s * 0.5;
    warp(pm, orig, Edge::Clamp, move |x, y| {
        let gx = n(x + 1.0, y) - n(x - 1.0, y);
        let gy = n(x, y + 1.0) - n(x, y - 1.0);
        (x + gx * k, y + gy * k)
    });
}

/// «Ondas concéntricas»: rings like a stone dropped in a pond, weaker towards the edges.
pub(crate) fn zigzag(pm: &mut Pixmap, orig: &Pixmap, amplitude: f32, wavelength: f32, damping: f32) {
    let (w, h) = dims(orig);
    let (cx, cy) = (w as f32 / 2.0, h as f32 / 2.0);
    let rmax = (cx * cx + cy * cy).sqrt().max(1.0);
    let lam = wavelength.max(2.0);
    let damp = damping / 100.0;
    warp(pm, orig, Edge::Clamp, move |x, y| {
        let (dx, dy) = (x - cx, y - cy);
        let r = (dx * dx + dy * dy).sqrt();
        if r < 1e-3 {
            return (x, y);
        }
        let dr = amplitude * (r / lam * TAU).sin() * (1.0 - damp * r / rmax);
        let k = (r + dr) / r;
        (cx + dx * k, cy + dy * k)
    });
}

/// «Azulejos»: the picture cut into squares, each moved a little; the gaps show the background
/// colour, nothing, or the picture inverted.
pub(crate) fn tiles(pm: &mut Pixmap, orig: &Pixmap, count: u32, offset: f32, fill: TilesFill, bg: Rgba) {
    let (w, h) = dims(orig);
    let n = count.clamp(2, 400) as f32;
    let s = (w as f32 / n).max(2.0);
    let (cols, rows) = ((w as f32 / s).ceil() as i32, (h as f32 / s).ceil() as i32);
    let max = offset / 100.0 * s;
    let src = orig.pixels();
    let base: Vec<PremultipliedColorU8> = match fill {
        TilesFill::Background => vec![pack(rgba(bg)); w * h],
        TilesFill::Transparent => vec![PremultipliedColorU8::TRANSPARENT; w * h],
        TilesFill::Inverse => src
            .iter()
            .map(|p| {
                let c = un(*p);
                pack([1.0 - c[0], 1.0 - c[1], 1.0 - c[2], c[3]])
            })
            .collect(),
    };
    let out = pm.pixels_mut();
    out.copy_from_slice(&base);
    let (wi, hi) = (w as i32, h as i32);
    for ty in 0..rows {
        for tx in 0..cols {
            let (x0, y0) = ((tx as f32 * s).round() as i32, (ty as f32 * s).round() as i32);
            let (x1, y1) = ((((tx + 1) as f32) * s).round() as i32, (((ty + 1) as f32) * s).round() as i32);
            let ox = ((rnd(tx, ty, 3) * 2.0 - 1.0) * max).round() as i32;
            let oy = ((rnd(tx, ty, 4) * 2.0 - 1.0) * max).round() as i32;
            for y in y0.max(0)..y1.min(hi) {
                let yy = y + oy;
                if yy < 0 || yy >= hi {
                    continue;
                }
                for x in x0.max(0)..x1.min(wi) {
                    let xx = x + ox;
                    if xx >= 0 && xx < wi {
                        out[(yy * wi + xx) as usize] = src[(y * wi + x) as usize];
                    }
                }
            }
        }
    }
}

/// «Caleidoscopio»: one wedge mirrored round the centre `segments` times.
pub(crate) fn kaleidoscope(pm: &mut Pixmap, orig: &Pixmap, segments: u32, angle: f32) {
    let (w, h) = dims(orig);
    let seg = TAU / segments.clamp(2, 48) as f32;
    let a0 = angle.to_radians();
    let (cx, cy) = (w as f32 / 2.0, h as f32 / 2.0);
    warp(pm, orig, Edge::Clamp, move |x, y| {
        let (dx, dy) = (x - cx, y - cy);
        let r = (dx * dx + dy * dy).sqrt();
        let mut t = (dy.atan2(dx) - a0).rem_euclid(seg);
        if t > seg / 2.0 {
            t = seg - t;
        }
        let th = t + a0;
        (cx + r * th.cos(), cy + r * th.sin())
    });
}

/// «Aberración cromática»: red and blue drawn apart (from the centre outwards, or sideways).
pub(crate) fn chromatic(pm: &mut Pixmap, orig: &Pixmap, amount: f32, radial: bool) {
    let (w, h) = dims(orig);
    let src = premuls(orig);
    let (cx, cy) = (w as f32 / 2.0, h as f32 / 2.0);
    let k = amount / (w.max(h) as f32 / 2.0).max(1.0);
    par_rows(pm.pixels_mut(), w, |y, row| {
        for (x, p) in row.iter_mut().enumerate() {
            let (fx, fy) = (x as f32, y as f32);
            let (rx, ry, bx, by) = if radial { (cx + (fx - cx) * (1.0 - k), cy + (fy - cy) * (1.0 - k), cx + (fx - cx) * (1.0 + k), cy + (fy - cy) * (1.0 + k)) } else { (fx - amount, fy, fx + amount, fy) };
            let r = sample(&src, w, h, rx, ry, Edge::Clamp);
            let g = src[y * w + x];
            let b = sample(&src, w, h, bx, by, Edge::Clamp);
            *p = pack_pm([r[0], g[1], b[2], r[3].max(g[3]).max(b[3])]);
        }
    });
}

// ---------------------------------------------------------------------------------------------
// Estilizar

/// «Relieve con ángulo»: lightness as relief lit from `angle`°, `height` pixels deep; grey, or
/// over the picture's colours.
pub(crate) fn emboss_angle(pm: &mut Pixmap, orig: &Pixmap, angle: f32, height: f32, amount: f32, color: bool) {
    let (w, h) = dims(orig);
    let s = straight(orig);
    let l: Vec<f32> = s.iter().map(|c| luma(*c) * c[3]).collect();
    let (dx, dy) = (angle.to_radians().cos() * height, -angle.to_radians().sin() * height);
    let k = amount / 100.0;
    par_rows(pm.pixels_mut(), w, |y, row| {
        for (x, p) in row.iter_mut().enumerate() {
            let c = s[y * w + x];
            if c[3] <= 0.0 {
                continue;
            }
            let (fx, fy) = (x as f32, y as f32);
            let v = (sample1(&l, w, h, fx - dx, fy - dy, None) - sample1(&l, w, h, fx + dx, fy + dy, None)) * k;
            *p = pack(if color { [c[0] + v, c[1] + v, c[2] + v, c[3]] } else { [0.5 + v, 0.5 + v, 0.5 + v, c[3]] });
        }
    });
}

/// «Detectar bordes»: each colour's edges by a classic operator, bright on black (or dark on
/// white).
pub(crate) fn edges(pm: &mut Pixmap, orig: &Pixmap, method: EdgeMethod, amount: f32, invert: bool) {
    let (w, h) = dims(orig);
    let p = premuls(orig);
    let k = amount / 100.0;
    par_rows(pm.pixels_mut(), w, |y, row| {
        let yi = y as i64;
        for (x, o) in row.iter_mut().enumerate() {
            let a = p[y * w + x][3];
            if a <= 0.0 {
                continue;
            }
            let xi = x as i64;
            let mut v = [0f32; 3];
            for (c, vc) in v.iter_mut().enumerate() {
                let g = |dx: i64, dy: i64| fetch(&p, w, h, xi + dx, yi + dy, Edge::Clamp)[c];
                let m = match method {
                    EdgeMethod::Sobel | EdgeMethod::Prewitt | EdgeMethod::Scharr => {
                        let (side, mid, norm) = match method {
                            EdgeMethod::Sobel => (1.0, 2.0, 4.0),
                            EdgeMethod::Prewitt => (1.0, 1.0, 3.0),
                            _ => (3.0, 10.0, 16.0),
                        };
                        let gx = side * (g(1, -1) + g(1, 1) - g(-1, -1) - g(-1, 1)) + mid * (g(1, 0) - g(-1, 0));
                        let gy = side * (g(-1, 1) + g(1, 1) - g(-1, -1) - g(1, -1)) + mid * (g(0, 1) - g(0, -1));
                        (gx * gx + gy * gy).sqrt() / norm
                    }
                    EdgeMethod::Roberts => {
                        let (d1, d2) = (g(0, 0) - g(1, 1), g(1, 0) - g(0, 1));
                        (d1 * d1 + d2 * d2).sqrt()
                    }
                    EdgeMethod::Laplace => (4.0 * g(0, 0) - g(1, 0) - g(-1, 0) - g(0, 1) - g(0, -1)).abs(),
                };
                let e = (m * k).clamp(0.0, 1.0);
                *vc = if invert { 1.0 - e } else { e };
            }
            *o = pack([v[0], v[1], v[2], a]);
        }
    });
}

/// «Contornos»: thin lines where each colour crosses `level` (on white).
pub(crate) fn trace_contour(pm: &mut Pixmap, orig: &Pixmap, level: f32, upper: bool) {
    let (w, h) = dims(orig);
    let s = straight(orig);
    let t = level / 255.0;
    par_rows(pm.pixels_mut(), w, |y, row| {
        for (x, p) in row.iter_mut().enumerate() {
            let c = s[y * w + x];
            if c[3] <= 0.0 {
                continue;
            }
            let mut o = [1.0f32; 3];
            for (ch, oc) in o.iter_mut().enumerate() {
                let me = c[ch] >= t;
                if me != upper {
                    continue;
                }
                let crosses = [(1i64, 0i64), (0, 1), (-1, 0), (0, -1)].iter().any(|(dx, dy)| (fetch(&s, w, h, x as i64 + dx, y as i64 + dy, Edge::Clamp)[ch] >= t) != me);
                if crosses {
                    *oc = 0.0;
                }
            }
            *p = pack([o[0], o[1], o[2], c[3]]);
        }
    });
}

/// «Viento»: streaks blown from the edges (wind, blast, or staggered).
pub(crate) fn wind(pm: &mut Pixmap, orig: &Pixmap, kind: WindKind, from_left: bool, strength: f32) {
    let (w, _) = dims(orig);
    let s = straight(orig);
    let k = strength / 100.0;
    let (lmin, lmax) = match kind {
        WindKind::Wind => (4.0, 26.0),
        WindKind::Blast => (20.0, 70.0),
        WindKind::Stagger => (6.0, 40.0),
    };
    let dir: i64 = if from_left { 1 } else { -1 };
    par_rows(pm.pixels_mut(), w, |y, row| {
        let line = &s[y * w..(y + 1) * w];
        let mut out = line.to_vec();
        let mut rng = row_rng(0x3c6e_f372, y);
        for i in 1..w as i64 {
            let x = if from_left { i } else { w as i64 - 1 - i };
            let prev = x - dir;
            let (a, b) = (line[prev as usize], line[x as usize]);
            if (luma(a) * a[3] - luma(b) * b[3]).abs() > 0.06 && rng.f32() < 0.55 + 0.4 * k {
                let len = (lmin + rng.f32() * (lmax - lmin)) * (0.3 + k);
                let src = if luma(a) * a[3] >= luma(b) * b[3] { a } else { b };
                for j in 0..len as i64 {
                    let xx = x + j * dir;
                    if xx < 0 || xx >= w as i64 {
                        break;
                    }
                    let t = if kind == WindKind::Stagger { 0.8 } else { (1.0 - j as f32 / len) * 0.85 };
                    out[xx as usize] = mix(out[xx as usize], src, t);
                }
            }
        }
        for (o, c) in row.iter_mut().zip(out) {
            *o = pack(c);
        }
    });
}

/// «Difusión»: pixels scattered within `radius` (all, only darker ones, only lighter ones, or
/// along like colours).
pub(crate) fn diffuse(pm: &mut Pixmap, orig: &Pixmap, mode: DiffuseMode, radius: f32) {
    let (w, h) = dims(orig);
    let p = premuls(orig);
    let r = radius.max(1.0);
    par_rows(pm.pixels_mut(), w, |y, row| {
        let mut rng = row_rng(0xa54f_f53a, y);
        for (x, o) in row.iter_mut().enumerate() {
            let c = p[y * w + x];
            let pick = |rng: &mut fastrand::Rng| {
                let a = rng.f32() * TAU;
                let d = rng.f32().sqrt() * r;
                fetch(&p, w, h, (x as f32 + a.cos() * d).round() as i64, (y as f32 + a.sin() * d).round() as i64, Edge::Clamp)
            };
            let v = match mode {
                DiffuseMode::Normal => pick(&mut rng),
                DiffuseMode::Darken => {
                    let q = pick(&mut rng);
                    if luma(q) < luma(c) {
                        q
                    } else {
                        c
                    }
                }
                DiffuseMode::Lighten => {
                    let q = pick(&mut rng);
                    if luma(q) > luma(c) {
                        q
                    } else {
                        c
                    }
                }
                DiffuseMode::Anisotropic => {
                    let mut best = c;
                    let mut bd = f32::MAX;
                    for _ in 0..4 {
                        let q = pick(&mut rng);
                        let d = (q[0] - c[0]).abs() + (q[1] - c[1]).abs() + (q[2] - c[2]).abs() + (q[3] - c[3]).abs();
                        if d < bd {
                            bd = d;
                            best = q;
                        }
                    }
                    best
                }
            };
            *o = pack_pm(v);
        }
    });
}

/// «Extrusión»: the picture as blocks rising towards the viewer (each face showing its square of
/// the picture), or as pyramids shaded by a light from the upper left.
pub(crate) fn extrude(pm: &mut Pixmap, orig: &Pixmap, kind: ExtrudeKind, size: f32, depth: f32) {
    let (w, h) = dims(orig);
    let s = size.clamp(2.0, 2000.0);
    let (cols, rows) = ((w as f32 / s).ceil() as i32, (h as f32 / s).ceil() as i32);
    let st = straight(orig);
    let avg = |x0: usize, y0: usize, x1: usize, y1: usize| -> Px {
        let (mut acc, mut n) = ([0f32; 4], 0f32);
        for y in y0..y1 {
            for x in x0..x1 {
                let c = st[y * w + x];
                for i in 0..3 {
                    acc[i] += c[i] * c[3];
                }
                acc[3] += c[3];
                n += 1.0;
            }
        }
        if acc[3] <= 0.0 {
            return [0.0; 4];
        }
        [acc[0] / acc[3], acc[1] / acc[3], acc[2] / acc[3], acc[3] / n.max(1.0)]
    };
    let shade = |c: Px, k: f32, add: f32| [c[0] * k + add, c[1] * k + add, c[2] * k + add, c[3]];
    match kind {
        ExtrudeKind::Pyramids => {
            let out = pm.pixels_mut();
            for ty in 0..rows {
                for tx in 0..cols {
                    let (x0, y0) = ((tx as f32 * s) as usize, (ty as f32 * s) as usize);
                    let (x1, y1) = ((((tx + 1) as f32 * s) as usize).min(w), (((ty + 1) as f32 * s) as usize).min(h));
                    if x1 <= x0 || y1 <= y0 {
                        continue;
                    }
                    let c = avg(x0, y0, x1, y1);
                    let (tw, th) = ((x1 - x0) as f32, (y1 - y0) as f32);
                    for y in y0..y1 {
                        for x in x0..x1 {
                            let (u, v) = (((x - x0) as f32 + 0.5) / tw, ((y - y0) as f32 + 0.5) / th);
                            let face = if v < u && v < 1.0 - u {
                                shade(c, 1.15, 0.08)
                            } else if v > u && v > 1.0 - u {
                                shade(c, 0.6, 0.0)
                            } else if u < v && u < 1.0 - v {
                                shade(c, 1.05, 0.03)
                            } else {
                                shade(c, 0.78, 0.0)
                            };
                            out[y * w + x] = pack(face);
                        }
                    }
                }
            }
        }
        ExtrudeKind::Blocks => {
            let (cx, cy) = (w as f32 / 2.0, h as f32 / 2.0);
            let focal = w.max(h) as f32 * 1.1;
            let mut blocks: Vec<(f32, i32, i32)> = vec![];
            for ty in 0..rows {
                for tx in 0..cols {
                    blocks.push((depth.max(0.0) * (0.25 + 0.75 * rnd(tx, ty, 31)), tx, ty));
                }
            }
            blocks.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
            let pt = |x: f32, y: f32, f: f32| (cx + (x - cx) * f, cy + (y - cy) * f);
            for (d, tx, ty) in blocks {
                let (x0, y0) = (tx as f32 * s, ty as f32 * s);
                let (x1, y1) = (((tx + 1) as f32 * s).min(w as f32), ((ty + 1) as f32 * s).min(h as f32));
                if x1 <= x0 || y1 <= y0 {
                    continue;
                }
                let f = 1.0 + d / focal;
                let c = avg(x0 as usize, y0 as usize, (x1.ceil() as usize).clamp(x0 as usize + 1, w), (y1.ceil() as usize).clamp(y0 as usize + 1, h));
                let base = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)];
                let front: Vec<(f32, f32)> = base.iter().map(|&(x, y)| pt(x, y, f)).collect();
                // The sides (top, right, bottom, left), then the front with its square of the picture.
                for (i, k) in [(0usize, 1.15f32), (1, 0.75), (2, 0.55), (3, 0.95)] {
                    let j = (i + 1) % 4;
                    let mut pb = tiny_skia::PathBuilder::new();
                    pb.move_to(base[i].0, base[i].1);
                    pb.line_to(base[j].0, base[j].1);
                    pb.line_to(front[j].0, front[j].1);
                    pb.line_to(front[i].0, front[i].1);
                    pb.close();
                    if let Some(path) = pb.finish() {
                        let sc = shade(c, k, 0.0);
                        let mut paint = tiny_skia::Paint { anti_alias: true, ..Default::default() };
                        paint.set_color(tiny_skia::Color::from_rgba(sc[0].clamp(0.0, 1.0), sc[1].clamp(0.0, 1.0), sc[2].clamp(0.0, 1.0), c[3].clamp(0.0, 1.0)).unwrap_or(tiny_skia::Color::BLACK));
                        pm.fill_path(&path, &paint, tiny_skia::FillRule::Winding, tiny_skia::Transform::identity(), None);
                    }
                }
                if let Some(r) = tiny_skia::Rect::from_ltrb(front[0].0, front[0].1, front[2].0, front[2].1) {
                    let xf = tiny_skia::Transform::from_translate(cx, cy).pre_scale(f, f).pre_translate(-cx, -cy);
                    let paint = tiny_skia::Paint { shader: tiny_skia::Pattern::new(orig.as_ref(), tiny_skia::SpreadMode::Pad, tiny_skia::FilterQuality::Bilinear, 1.0, xf), anti_alias: true, ..Default::default() };
                    pm.fill_rect(r, &paint, tiny_skia::Transform::identity(), None);
                }
            }
        }
    }
}

/// «Bordes resplandecientes»: the edges glowing in their colours on black.
pub(crate) fn glowing_edges(pm: &mut Pixmap, orig: &Pixmap, width: f32, brightness: f32, smoothness: f32) {
    let (w, h) = dims(orig);
    let alpha: Vec<f32> = orig.pixels().iter().map(|p| p.alpha() as f32 / 255.0).collect();
    let mut s = straight(orig);
    blur(&mut s, w, h, smoothness / 3.0);
    let gain = 1.0 + brightness * 0.9;
    let mut e: Vec<Px> = vec![[0f32; 4]; w * h];
    for ch in 0..3 {
        let plane: Vec<f32> = s.iter().map(|c| c[ch]).collect();
        for (o, m) in e.iter_mut().zip(sobel(&plane, w, h)) {
            o[ch] = (m * gain).min(1.0).powf(0.8);
        }
    }
    let r = (width / 2.0).round() as i64;
    if r > 0 {
        // The edges made `width` thick (the brightest around each pixel).
        let src = e.clone();
        let mut tmp = vec![[0f32; 4]; w * h];
        par_rows(&mut tmp, w, |y, row| {
            for (x, o) in row.iter_mut().enumerate() {
                let mut m = [0f32; 4];
                for dx in -r..=r {
                    let q = fetch(&src, w, h, x as i64 + dx, y as i64, Edge::Clamp);
                    for i in 0..3 {
                        m[i] = m[i].max(q[i]);
                    }
                }
                *o = m;
            }
        });
        par_rows(&mut e, w, |y, row| {
            for (x, o) in row.iter_mut().enumerate() {
                let mut m = [0f32; 4];
                for dy in -r..=r {
                    let q = fetch(&tmp, w, h, x as i64, y as i64 + dy, Edge::Clamp);
                    for i in 0..3 {
                        m[i] = m[i].max(q[i]);
                    }
                }
                *o = m;
            }
        });
    }
    let out: Vec<Px> = e.iter().zip(&alpha).map(|(c, a)| [c[0], c[1], c[2], *a]).collect();
    put_straight(pm, &out);
}

// ---------------------------------------------------------------------------------------------
// Pixelizar

/// Seeds scattered over a grid of `cell` pixels (one per square, never on its edge): the cells
/// of Cristalizar, Puntillista and Vidriera.
pub(crate) struct Cells {
    gw: i64,
    gh: i64,
    cell: f32,
    seeds: Vec<(f32, f32)>,
}

impl Cells {
    fn new(w: usize, h: usize, cell: f32, seed: u32) -> Cells {
        let cell = cell.max(2.0);
        let (gw, gh) = ((w as f32 / cell).ceil() as i64 + 1, (h as f32 / cell).ceil() as i64 + 1);
        let mut seeds = Vec::with_capacity((gw * gh) as usize);
        for j in 0..gh {
            for i in 0..gw {
                seeds.push(((i as f32 + 0.1 + 0.8 * rnd(i as i32, j as i32, seed)) * cell, (j as f32 + 0.1 + 0.8 * rnd(i as i32, j as i32, seed + 1)) * cell));
            }
        }
        Cells { gw, gh, cell, seeds }
    }

    /// The nearest seed and its squared distance; the second nearest and its own.
    fn nearest(&self, x: f32, y: f32, reach: i64) -> (usize, f32, usize, f32) {
        let (ci, cj) = ((x / self.cell).floor() as i64, (y / self.cell).floor() as i64);
        let (mut b1, mut d1, mut b2, mut d2) = (0usize, f32::MAX, 0usize, f32::MAX);
        for j in (cj - reach).max(0)..=(cj + reach).min(self.gh - 1) {
            for i in (ci - reach).max(0)..=(ci + reach).min(self.gw - 1) {
                let k = (j * self.gw + i) as usize;
                let (sx, sy) = self.seeds[k];
                let d = (sx - x) * (sx - x) + (sy - y) * (sy - y);
                if d < d1 {
                    (b2, d2) = (b1, d1);
                    (b1, d1) = (k, d);
                } else if d < d2 {
                    (b2, d2) = (k, d);
                }
            }
        }
        (b1, d1, b2, d2)
    }

    /// Each pixel's nearest seed, and each seed's average colour (premultiplied).
    fn assign(&self, orig: &Pixmap) -> (Vec<u32>, Vec<Px>) {
        let (w, _) = dims(orig);
        let mut idx = vec![0u32; orig.pixels().len()];
        par_rows(&mut idx, w, |y, row| {
            for (x, o) in row.iter_mut().enumerate() {
                *o = self.nearest(x as f32 + 0.5, y as f32 + 0.5, 1).0 as u32;
            }
        });
        let mut acc = vec![[0f64; 5]; self.seeds.len()];
        for (i, p) in orig.pixels().iter().enumerate() {
            let c = pm1(*p);
            let a = &mut acc[idx[i] as usize];
            for k in 0..4 {
                a[k] += c[k] as f64;
            }
            a[4] += 1.0;
        }
        let cols = acc.iter().map(|a| if a[4] > 0.0 { [(a[0] / a[4]) as f32, (a[1] / a[4]) as f32, (a[2] / a[4]) as f32, (a[3] / a[4]) as f32] } else { [0.0; 4] }).collect();
        (idx, cols)
    }
}

/// «Cristalizar»: cells of one colour each, of irregular shape.
pub(crate) fn crystallize(pm: &mut Pixmap, orig: &Pixmap, cell: f32) {
    let (w, h) = dims(orig);
    let cells = Cells::new(w, h, cell, 17);
    let (idx, cols) = cells.assign(orig);
    par_rows(pm.pixels_mut(), w, |y, row| {
        for (x, p) in row.iter_mut().enumerate() {
            *p = pack_pm(cols[idx[y * w + x] as usize]);
        }
    });
}

/// «Puntillista»: round dots of the picture's colours over the background colour.
pub(crate) fn pointillize(pm: &mut Pixmap, orig: &Pixmap, cell: f32, bg: Rgba) {
    let (w, h) = dims(orig);
    let cells = Cells::new(w, h, cell, 29);
    let mut soft = premuls(orig);
    blur(&mut soft, w, h, cell / 4.0);
    let dots: Vec<(Px, f32)> = cells
        .seeds
        .iter()
        .enumerate()
        .map(|(k, &(sx, sy))| {
            let c = sample(&soft, w, h, sx, sy, Edge::Clamp);
            let a = c[3].max(1e-6);
            let v = 1.0 + (rnd(k as i32, 0, 5) - 0.5) * 0.18;
            ([c[0] / a * v, c[1] / a * v, c[2] / a * v, c[3]], cells.cell * (0.5 + 0.25 * rnd(k as i32, 1, 5)))
        })
        .collect();
    let back = rgba(bg);
    par_rows(pm.pixels_mut(), w, |y, row| {
        for (x, p) in row.iter_mut().enumerate() {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            let (ci, cj) = ((fx / cells.cell).floor() as i64, (fy / cells.cell).floor() as i64);
            let mut out = back;
            let mut best = f32::MAX;
            for j in (cj - 1).max(0)..=(cj + 1).min(cells.gh - 1) {
                for i in (ci - 1).max(0)..=(ci + 1).min(cells.gw - 1) {
                    let k = (j * cells.gw + i) as usize;
                    let (sx, sy) = cells.seeds[k];
                    let (col, rad) = dots[k];
                    let d = ((sx - fx).powi(2) + (sy - fy).powi(2)).sqrt();
                    let cov = (rad - d + 0.5).clamp(0.0, 1.0);
                    if cov > 0.0 && d / rad < best {
                        best = d / rad;
                        out = mix(back, col, cov);
                    }
                }
            }
            *p = pack(out);
        }
    });
}

/// «Fragmentar»: four copies, each moved `dist` pixels, averaged.
pub(crate) fn fragment(pm: &mut Pixmap, orig: &Pixmap, dist: f32) {
    let (w, h) = dims(orig);
    let src = premuls(orig);
    par_rows(pm.pixels_mut(), w, |y, row| {
        for (x, p) in row.iter_mut().enumerate() {
            let mut acc = [0f32; 4];
            for (dx, dy) in [(-dist, -dist), (dist, -dist), (-dist, dist), (dist, dist)] {
                let s = sample(&src, w, h, x as f32 + dx, y as f32 + dy, Edge::Clamp);
                for i in 0..4 {
                    acc[i] += s[i] / 4.0;
                }
            }
            *p = pack_pm(acc);
        }
    });
}

/// «Mosaico de azulejos»: small square tiles with bevelled edges and grout between.
pub(crate) fn mosaic_tiles(pm: &mut Pixmap, orig: &Pixmap, tile: f32, grout: f32, light: f32) {
    let (w, _) = dims(orig);
    let s = straight(orig);
    let t = tile.max(3.0);
    let g = grout.clamp(0.5, t / 2.0);
    let bev = (t / 6.0).max(1.0);
    let l = light / 100.0;
    par_rows(pm.pixels_mut(), w, |y, row| {
        for (x, p) in row.iter_mut().enumerate() {
            let c = s[y * w + x];
            if c[3] <= 0.0 {
                continue;
            }
            let (tx, ty) = ((x as f32 / t).floor(), (y as f32 / t).floor());
            let (u, v) = (x as f32 - tx * t, y as f32 - ty * t);
            let o = if u < g || v < g {
                let base = [c[0] * 0.35, c[1] * 0.35, c[2] * 0.35];
                [lerp(base[0], 0.82, l), lerp(base[1], 0.8, l), lerp(base[2], 0.78, l), c[3]]
            } else {
                let lt = 1.0 - smooth(0.0, bev, (u - g).min(v - g));
                let rb = 1.0 - smooth(0.0, bev, (t - 1.0 - u).min(t - 1.0 - v));
                let j = (rnd(tx as i32, ty as i32, 9) - 0.5) * 0.12;
                let k = 0.22 * lt - 0.25 * rb + j;
                [c[0] + k, c[1] + k, c[2] + k, c[3]]
            };
            *p = pack(o);
        }
    });
}

/// «Vidriera»: cells of one colour each, lit from their middle, joined by dark lead.
pub(crate) fn stained_glass(pm: &mut Pixmap, orig: &Pixmap, cell: f32, border: f32, light: f32) {
    let (w, h) = dims(orig);
    let cells = Cells::new(w, h, cell, 41);
    let (_, cols) = cells.assign(orig);
    let half = border.max(0.5) / 2.0;
    let k = light / 100.0;
    par_rows(pm.pixels_mut(), w, |y, row| {
        for (x, p) in row.iter_mut().enumerate() {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            let (i1, d1, i2, d2) = cells.nearest(fx, fy, 2);
            let c = cols[i1];
            let a = c[3].max(1e-6);
            let mut s = [c[0] / a, c[1] / a, c[2] / a, c[3]];
            let l = luma(s);
            let glow = 1.0 + k * 0.5 * (1.0 - d1.sqrt() / (cells.cell * 0.75)).max(0.0);
            for v in s.iter_mut().take(3) {
                *v = (l + (*v - l) * 1.2) * glow;
            }
            let (a1, a2) = (cells.seeds[i1], cells.seeds[i2]);
            let gap = ((a2.0 - a1.0).powi(2) + (a2.1 - a1.1).powi(2)).sqrt().max(1e-3);
            let b = (d2 - d1) / (2.0 * gap);
            let lead = (half - b + 0.5).clamp(0.0, 1.0);
            *p = pack(mix(s, [0.06, 0.06, 0.07, 1.0], lead));
        }
    });
}

// ---------------------------------------------------------------------------------------------
// Artístico

/// «Acuarela»: flat washes of colour, pigment gathered at their edges, paper grain.
pub(crate) fn watercolor(pm: &mut Pixmap, orig: &Pixmap, brush: f32, shadow: f32, texture: f32) {
    let (w, h) = dims(orig);
    let s = straight(orig);
    let mut flat = edge_preserving(&s, w, h, brush.round().clamp(1.0, 20.0) as i64, 0.16);
    blur(&mut flat, w, h, 0.8);
    let l: Vec<f32> = flat.iter().map(|c| luma(*c)).collect();
    let e = sobel(&l, w, h);
    let (sh, tx) = (shadow / 100.0, texture / 100.0);
    par_rows(pm.pixels_mut(), w, |y, row| {
        for (x, p) in row.iter_mut().enumerate() {
            let i = y * w + x;
            let c = flat[i];
            if s[i][3] <= 0.0 {
                continue;
            }
            let (fx, fy) = (x as f32, y as f32);
            let wash = fbm(fx / 40.0, fy / 40.0, 3, 41, false) - 0.5;
            let grain = value_noise(fx / 2.2, fy / 2.2, 43);
            let edge = (e[i] * 3.0).min(1.0) * sh * 0.6;
            let mut o = [0f32; 4];
            for k in 0..3 {
                let v = 1.0 - (1.0 - c[k]) * (0.88 + wash * 0.5 * tx);
                o[k] = (v * (1.0 - edge) * (1.0 - tx * 0.12 * grain)) * 0.94 + 0.06;
            }
            o[3] = s[i][3];
            *p = pack(o);
        }
    });
}

/// «Lápiz de color»: pencil strokes in the picture's colours on light paper, one way where it is
/// light and crossed where it is dark, the paper's grain showing through.
pub(crate) fn colored_pencil(pm: &mut Pixmap, orig: &Pixmap, width: f32, pressure: f32, paper: f32) {
    let (w, h) = dims(orig);
    let mut s = straight(orig);
    blur(&mut s, w, h, 0.8);
    let pw = width.max(1.0);
    let d = std::f32::consts::FRAC_1_SQRT_2;
    let pr = 0.55 + pressure / 100.0 * 0.9;
    let pc = 0.86 + paper / 100.0 * 0.14;
    par_rows(pm.pixels_mut(), w, |y, row| {
        for (x, p) in row.iter_mut().enumerate() {
            let c = s[y * w + x];
            if c[3] <= 0.0 {
                continue;
            }
            let (fx, fy) = (x as f32, y as f32);
            let tone = ((1.0 - luma(c)) * pr).min(1.0);
            // Each stroke's own weight: thin across, long along it.
            let t1 = value_noise((fx + fy) * d / pw, (fy - fx) * d / (pw * 14.0), 3);
            let t2 = value_noise((fx - fy) * d / pw, (fx + fy) * d / (pw * 14.0), 4);
            let s1 = (tone * (0.3 + 1.2 * t1)).clamp(0.0, 1.0);
            let s2 = ((tone - 0.45).max(0.0) * 1.8 * (0.3 + 1.2 * t2)).clamp(0.0, 1.0);
            let grain = value_noise(fx * 0.9, fy * 0.9, 9);
            let cov = (s1 + s2 - s1 * s2) * (0.8 + 0.2 * grain);
            let l = luma(c);
            let ink = [(l + (c[0] - l) * 1.25) * 0.82, (l + (c[1] - l) * 1.25) * 0.82, (l + (c[2] - l) * 1.25) * 0.82];
            let back = [pc, pc, pc * 0.97];
            *p = pack([lerp(back[0], ink[0], cov), lerp(back[1], ink[1], cov), lerp(back[2], ink[2], cov), c[3]]);
        }
    });
}

/// «Boceto a lápiz»: lines from the picture's lightness (a colour dodge of its blurred
/// negative), grey or tinted with its colours.
pub(crate) fn pencil_sketch(pm: &mut Pixmap, orig: &Pixmap, radius: f32, contrast: f32, color: bool) {
    let (w, h) = dims(orig);
    let s = straight(orig);
    let g: Vec<f32> = s.iter().map(|c| luma(*c)).collect();
    let mut inv: Vec<f32> = g.iter().map(|v| 1.0 - v).collect();
    blur(&mut inv, w, h, radius.max(0.5) / 2.0);
    let k = contrast / 100.0;
    par_rows(pm.pixels_mut(), w, |y, row| {
        for (x, p) in row.iter_mut().enumerate() {
            let i = y * w + x;
            let c = s[i];
            if c[3] <= 0.0 {
                continue;
            }
            let base = (g[i] / (1.0 - inv[i]).max(0.02)).min(1.0);
            let sk = (1.0 - (1.0 - base) * k * 1.4).clamp(0.0, 1.0).powf(1.0 + k * 0.5);
            *p = pack(if color {
                let soft = |v: f32| 1.0 - (1.0 - v) * 0.65;
                [soft(c[0]) * sk, soft(c[1]) * sk, soft(c[2]) * sk, c[3]]
            } else {
                [sk, sk, sk, c[3]]
            });
        }
    });
}

/// «Tinta y cómic»: flat colours in a few tones, inked outlines.
pub(crate) fn ink_comic(pm: &mut Pixmap, orig: &Pixmap, levels: u32, ink: f32, edges: f32) {
    let (w, h) = dims(orig);
    let s = straight(orig);
    let flat = edge_preserving(&s, w, h, 3, 0.11);
    let l: Vec<f32> = s.iter().map(|c| luma(*c)).collect();
    let sig = ink.max(0.3) * 0.6;
    let (mut g1, mut g2) = (l.clone(), l);
    blur(&mut g1, w, h, sig);
    blur(&mut g2, w, h, sig * 1.6);
    let eps = (1.0 - edges / 100.0) * 0.025 + 0.003;
    let n = levels.clamp(2, 16) as f32;
    par_rows(pm.pixels_mut(), w, |y, row| {
        for (x, p) in row.iter_mut().enumerate() {
            let i = y * w + x;
            if s[i][3] <= 0.0 {
                continue;
            }
            let c = flat[i];
            let y0 = luma(c).max(1e-3);
            let yq = (((y0 * n).floor() + 0.5) / n).clamp(0.0, 1.0);
            let mut o = set_lum([c[0], c[1], c[2]], yq);
            let ly = luma([o[0], o[1], o[2], 1.0]);
            for v in o.iter_mut() {
                *v = ly + (*v - ly) * 1.2;
            }
            let d = g1[i] - g2[i];
            let line = ((-d - eps) / eps).clamp(0.0, 1.0);
            *p = pack([o[0] * (1.0 - line), o[1] * (1.0 - line), o[2] * (1.0 - line), s[i][3]]);
        }
    });
}

/// «Pastel»: chalky diagonal strokes on a grainy paper.
pub(crate) fn pastel(pm: &mut Pixmap, orig: &Pixmap, length: f32, detail: f32, texture: f32) {
    let (w, h) = dims(orig);
    let orig_s = straight(orig);
    let mut s = orig_s.clone();
    blur(&mut s, w, h, 1.2);
    let n = (length / 1.5).round().clamp(2.0, 30.0) as i32;
    let step = length / (2 * n) as f32;
    let (dx, dy) = (0.8f32 * step, -0.6f32 * step);
    let keep = detail / 100.0 * 0.6;
    let tx = texture / 100.0;
    par_rows(pm.pixels_mut(), w, |y, row| {
        for (x, p) in row.iter_mut().enumerate() {
            let a = orig_s[y * w + x][3];
            if a <= 0.0 {
                continue;
            }
            let (fx, fy) = (x as f32, y as f32);
            let wob = (value_noise(fx / 9.0, fy / 9.0, 61) - 0.5) * 0.8;
            let (ddx, ddy) = (dx * (1.0 + wob), dy * (1.0 - wob));
            let mut acc = [0f32; 4];
            for k in -n..=n {
                let q = sample(&s, w, h, fx + ddx * k as f32, fy + ddy * k as f32, Edge::Clamp);
                for i in 0..4 {
                    acc[i] += q[i];
                }
            }
            let sm = acc.map(|v| v / (2 * n + 1) as f32);
            let c = mix(sm, orig_s[y * w + x], keep);
            // The paper's grain, lit from the upper left.
            let bump = fbm(fx / 3.5 + 0.3, fy / 3.5, 2, 67, false) - fbm(fx / 3.5 - 0.3, fy / 3.5 - 0.3, 2, 67, false);
            let shade = bump * tx * 0.5;
            *p = pack([c[0] * 0.86 + 0.14 + shade, c[1] * 0.86 + 0.14 + shade, c[2] * 0.86 + 0.14 + shade, a]);
        }
    });
}

/// «Trama de semitono»: printing dots, lines or rings that grow where the picture is darker.
pub(crate) fn halftone_grid(pm: &mut Pixmap, orig: &Pixmap, size: f32, angle: f32, kind: HalftoneKind, color: bool) {
    let (w, h) = dims(orig);
    let mut s = straight(orig);
    let sz = size.max(2.0);
    blur(&mut s, w, h, sz / 3.0);
    let a = angle.to_radians();
    let (ca, sa) = (a.cos(), a.sin());
    let (cx, cy) = (w as f32 / 2.0, h as f32 / 2.0);
    let alpha: Vec<f32> = orig.pixels().iter().map(|p| p.alpha() as f32 / 255.0).collect();
    par_rows(pm.pixels_mut(), w, |y, row| {
        for (x, p) in row.iter_mut().enumerate() {
            let i = y * w + x;
            if alpha[i] <= 0.0 {
                continue;
            }
            let c = s[i];
            let dark = (1.0 - luma(c)).clamp(0.0, 1.0);
            let (fx, fy) = (x as f32 - cx, y as f32 - cy);
            let (u, v) = (fx * ca + fy * sa, -fx * sa + fy * ca);
            let ink = match kind {
                HalftoneKind::Dots => {
                    let (fu, fv) = ((u / sz).rem_euclid(1.0) - 0.5, (v / sz).rem_euclid(1.0) - 0.5);
                    let d = (fu * fu + fv * fv).sqrt() * sz;
                    let r = dark.sqrt() * sz * 0.64;
                    smooth(r + 0.6, r - 0.6, d)
                }
                HalftoneKind::Lines => {
                    let d = ((v / sz).rem_euclid(1.0) - 0.5).abs() * sz;
                    let half = dark * sz / 2.0;
                    smooth(half + 0.6, half - 0.6, d)
                }
                HalftoneKind::Circles => {
                    let r = (fx * fx + fy * fy).sqrt();
                    let d = ((r / sz).rem_euclid(1.0) - 0.5).abs() * sz;
                    let half = dark * sz / 2.0;
                    smooth(half + 0.6, half - 0.6, d)
                }
            };
            let inkc = if color { [c[0] * 0.75, c[1] * 0.75, c[2] * 0.75] } else { [0.08, 0.08, 0.09] };
            *p = pack([lerp(1.0, inkc[0], ink), lerp(1.0, inkc[1], ink), lerp(1.0, inkc[2], ink), alpha[i]]);
        }
    });
}

/// «Grabado»: wavy parallel lines, thicker where it's darker, bent by the picture's light.
pub(crate) fn engrave(pm: &mut Pixmap, orig: &Pixmap, height: f32, angle: f32, color: bool) {
    let (w, h) = dims(orig);
    let mut s = straight(orig);
    let lh = height.max(2.0);
    blur(&mut s, w, h, lh / 3.0);
    let a = angle.to_radians();
    let (ca, sa) = (a.cos(), a.sin());
    let alpha: Vec<f32> = orig.pixels().iter().map(|p| p.alpha() as f32 / 255.0).collect();
    par_rows(pm.pixels_mut(), w, |y, row| {
        for (x, p) in row.iter_mut().enumerate() {
            let i = y * w + x;
            if alpha[i] <= 0.0 {
                continue;
            }
            let c = s[i];
            let l = luma(c);
            let dark = (1.0 - l).clamp(0.0, 1.0);
            let (fx, fy) = (x as f32, y as f32);
            let along = fx * ca + fy * sa;
            let v = -fx * sa + fy * ca + (along / (lh * 4.0)).sin() * lh * 0.3 + l * lh * 1.5;
            let d = ((v / lh).rem_euclid(1.0) - 0.5).abs() * lh;
            let half = dark * lh * 0.55;
            let ink = smooth(half + 0.5, half - 0.5, d);
            let inkc = if color { [c[0] * 0.55, c[1] * 0.55, c[2] * 0.55] } else { [0.07, 0.07, 0.08] };
            *p = pack([lerp(0.98, inkc[0], ink), lerp(0.97, inkc[1], ink), lerp(0.95, inkc[2], ink), alpha[i]]);
        }
    });
}

/// «Carboncillo»: dark smudged strokes and edges in charcoal on paper.
pub(crate) fn charcoal(pm: &mut Pixmap, orig: &Pixmap, thickness: f32, detail: f32, balance: f32) {
    let (w, h) = dims(orig);
    let s = straight(orig);
    let mut l: Vec<f32> = s.iter().map(|c| luma(*c)).collect();
    blur(&mut l, w, h, 1.0);
    let e = sobel(&l, w, h);
    let dark: Vec<f32> = l.iter().map(|v| 1.0 - v).collect();
    let sm = line_blur(&dark, w, h, 35.0, thickness.max(1.0) * 4.0);
    let b = 1.0 - balance / 100.0;
    let de = 1.0 + detail / 100.0 * 4.0;
    par_rows(pm.pixels_mut(), w, |y, row| {
        for (x, p) in row.iter_mut().enumerate() {
            let i = y * w + x;
            if s[i][3] <= 0.0 {
                continue;
            }
            let (fx, fy) = (x as f32, y as f32);
            let grain = value_noise((fx * 0.82 + fy * 0.57) * 0.9, (-fx * 0.57 + fy * 0.82) * 0.18, 71);
            let tone = smooth(b - 0.25, b + 0.25, sm[i]);
            let ch = ((e[i] * de * 2.0).min(1.0) + tone * (0.55 + 0.45 * grain)).min(1.0);
            let v = 0.95 * (1.0 - ch) + 0.08 * ch;
            *p = pack([v, v, v * 0.98, s[i][3]]);
        }
    });
}

/// «Gotas de lluvia»: water drops on the picture, each one a little lens.
pub(crate) fn raindrops(pm: &mut Pixmap, orig: &Pixmap, size: f32, count: f32, fisheye: f32) {
    let (w, h) = dims(orig);
    let src = premuls(orig);
    let sz = size.max(3.0);
    let n = ((w * h) as f32 / (sz * sz) * count / 100.0 * 0.5).round().clamp(1.0, 50_000.0) as usize;
    let mut rng = fastrand::Rng::with_seed(71);
    let fe = fisheye / 100.0;
    let out = pm.pixels_mut();
    for _ in 0..n {
        let (cx, cy) = (rng.f32() * w as f32, rng.f32() * h as f32);
        let r = sz * (0.25 + 0.3 * rng.f32());
        let (y0, y1) = ((cy - r).floor().max(0.0) as usize, ((cy + r).ceil() as usize).min(h.saturating_sub(1)));
        let (x0, x1) = ((cx - r).floor().max(0.0) as usize, ((cx + r).ceil() as usize).min(w.saturating_sub(1)));
        for y in y0..=y1 {
            for x in x0..=x1 {
                let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
                let d = (dx * dx + dy * dy).sqrt() / r;
                if d >= 1.0 {
                    continue;
                }
                let m = 1.0 - fe * 0.8 * (1.0 - d * d).sqrt();
                let mut c = sample(&src, w, h, cx + dx * m, cy + dy * m, Edge::Clamp);
                let lit = ((-dx - dy) / (r * std::f32::consts::SQRT_2)).clamp(-1.0, 1.0);
                let rim = smooth(0.65, 1.0, d);
                let k = 1.0 + 0.3 * lit * rim - 0.15 * rim * (1.0 - lit);
                let spec = (-((dx / r + 0.35).powi(2) + (dy / r + 0.35).powi(2)) / 0.012).exp() * 0.8;
                for i in 0..3 {
                    c[i] = c[i] * k + spec * c[3];
                }
                let aa = smooth(1.0, 1.0 - 1.5 / r, d);
                let i = y * w + x;
                out[i] = pack_pm(mix(pm1(out[i]), c, aa));
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Color

/// «Color a transparencia»: `color` taken out of the picture (it becomes transparency, what's left keeps
/// its look over it).
pub(crate) fn color_to_alpha(pm: &mut Pixmap, color: Rgba, transparency: f32, opacity: f32) {
    let c = [color.r, color.g, color.b];
    let t0 = (transparency / 100.0).clamp(0.0, 0.999);
    let t1 = (opacity / 100.0).max(t0 + 0.001);
    map_px(pm, |_, _, p| {
        let mut a = 0f32;
        for i in 0..3 {
            let d = if p[i] > c[i] {
                (p[i] - c[i]) / (1.0 - c[i]).max(1e-6)
            } else if p[i] < c[i] {
                (c[i] - p[i]) / c[i].max(1e-6)
            } else {
                0.0
            };
            a = a.max(d);
        }
        let a = ((a - t0) / (t1 - t0)).clamp(0.0, 1.0);
        if a <= 0.0 {
            return [0.0; 4];
        }
        [(c[0] + (p[0] - c[0]) / a).clamp(0.0, 1.0), (c[1] + (p[1] - c[1]) / a).clamp(0.0, 1.0), (c[2] + (p[2] - c[2]) / a).clamp(0.0, 1.0), a * p[3]]
    });
}

/// «Maximizar canal» (only the strongest of red, green and blue kept) and «Minimizar canal»
/// (only the weakest).
pub(crate) fn extreme_channel(pm: &mut Pixmap, max: bool, amount: f32) {
    let k = amount / 100.0;
    map_px(pm, |_, _, c| {
        let m = if max { c[0].max(c[1]).max(c[2]) } else { c[0].min(c[1]).min(c[2]) };
        let keep = |v: f32| if (v - m).abs() < 1e-6 { v } else { 0.0 };
        [lerp(c[0], keep(c[0]), k), lerp(c[1], keep(c[1]), k), lerp(c[2], keep(c[2]), k), c[3]]
    });
}

/// «Normalizar»: the darkest colour made black and the lightest white (all channels together).
pub(crate) fn normalize(pm: &mut Pixmap, amount: f32) {
    let (mut lo, mut hi) = (1.0f32, 0.0f32);
    for p in pm.pixels() {
        if p.alpha() > 0 {
            let c = un(*p);
            for v in &c[..3] {
                lo = lo.min(*v);
                hi = hi.max(*v);
            }
        }
    }
    if hi - lo < 1e-4 {
        return;
    }
    let k = amount / 100.0;
    map_px(pm, |_, _, c| {
        let f = |v: f32| lerp(v, (v - lo) / (hi - lo), k);
        [f(c[0]), f(c[1]), f(c[2]), c[3]]
    });
}

/// The colours a picture is made of, `k` of them (median cut on a sample of its pixels).
fn median_cut(samples: Vec<[f32; 3]>, k: usize) -> Vec<[f32; 3]> {
    let mut boxes: Vec<Vec<[f32; 3]>> = vec![samples];
    while boxes.len() < k {
        let mut pick: Option<(usize, usize, f32)> = None;
        for (i, b) in boxes.iter().enumerate() {
            if b.len() < 2 {
                continue;
            }
            for ch in 0..3 {
                let (mut lo, mut hi) = (f32::MAX, f32::MIN);
                for c in b {
                    lo = lo.min(c[ch]);
                    hi = hi.max(c[ch]);
                }
                let score = (hi - lo) * (b.len() as f32).sqrt();
                if hi > lo && pick.is_none_or(|p| score > p.2) {
                    pick = Some((i, ch, score));
                }
            }
        }
        let Some((i, ch, _)) = pick else { break };
        let mut b = boxes.swap_remove(i);
        b.sort_by(|p, q| p[ch].partial_cmp(&q[ch]).unwrap_or(std::cmp::Ordering::Equal));
        let hi = b.split_off(b.len() / 2);
        boxes.push(b);
        boxes.push(hi);
    }
    boxes
        .iter()
        .filter(|b| !b.is_empty())
        .map(|b| {
            let mut a = [0f32; 3];
            for c in b {
                for i in 0..3 {
                    a[i] += c[i];
                }
            }
            a.map(|v| v / b.len() as f32)
        })
        .collect()
}

const BAYER8: [[u8; 8]; 8] = [
    [0, 32, 8, 40, 2, 34, 10, 42],
    [48, 16, 56, 24, 50, 18, 58, 26],
    [12, 44, 4, 36, 14, 46, 6, 38],
    [60, 28, 52, 20, 62, 30, 54, 22],
    [3, 35, 11, 43, 1, 33, 9, 41],
    [51, 19, 59, 27, 49, 17, 57, 25],
    [15, 47, 7, 39, 13, 45, 5, 37],
    [63, 31, 55, 23, 61, 29, 53, 21],
];

/// «Colores indexados»: the picture in `colors` colours of its own, dithered or not.
pub(crate) fn indexed_colors(pm: &mut Pixmap, colors: u32, dither: Dither) {
    let (w, h) = dims(pm);
    let s = straight(pm);
    let opaque: Vec<usize> = (0..w * h).filter(|&i| s[i][3] >= 0.5).collect();
    if opaque.is_empty() {
        return;
    }
    let step = (opaque.len() / 80_000).max(1);
    let samples: Vec<[f32; 3]> = opaque.iter().step_by(step).map(|&i| [s[i][0], s[i][1], s[i][2]]).collect();
    let pal = median_cut(samples, colors.clamp(2, 256) as usize);
    if pal.is_empty() {
        return;
    }
    // The nearest palette colour of every colour at 5 bits a channel.
    let mut lut = vec![0u16; 32 * 32 * 32];
    par_rows(&mut lut, 32 * 32, |r, row| {
        for (i, o) in row.iter_mut().enumerate() {
            let c = [(r as f32 + 0.5) / 32.0, ((i / 32) as f32 + 0.5) / 32.0, ((i % 32) as f32 + 0.5) / 32.0];
            let mut best = (0usize, f32::MAX);
            for (k, p) in pal.iter().enumerate() {
                let d = (p[0] - c[0]).powi(2) * 0.3 + (p[1] - c[1]).powi(2) * 0.59 + (p[2] - c[2]).powi(2) * 0.11;
                if d < best.1 {
                    best = (k, d);
                }
            }
            *o = best.0 as u16;
        }
    });
    let q = |v: f32| ((v.clamp(0.0, 1.0) * 31.999) as usize).min(31);
    let nearest = |c: [f32; 3]| pal[lut[(q(c[0]) << 10) | (q(c[1]) << 5) | q(c[2])] as usize];
    let mut out = s.clone();
    match dither {
        Dither::Off | Dither::Ordered => {
            let spread = if dither == Dither::Ordered { 0.9 / (pal.len() as f32).cbrt() } else { 0.0 };
            for y in 0..h {
                for x in 0..w {
                    let i = y * w + x;
                    if s[i][3] <= 0.0 {
                        continue;
                    }
                    let o = (BAYER8[y % 8][x % 8] as f32 + 0.5) / 64.0 - 0.5;
                    let c = nearest([s[i][0] + o * spread, s[i][1] + o * spread, s[i][2] + o * spread]);
                    out[i] = [c[0], c[1], c[2], s[i][3]];
                }
            }
        }
        Dither::FloydSteinberg | Dither::Atkinson => {
            let mut work: Vec<[f32; 3]> = s.iter().map(|c| [c[0], c[1], c[2]]).collect();
            let fs: &[(i64, i64, f32)] = &[(1, 0, 7.0 / 16.0), (-1, 1, 3.0 / 16.0), (0, 1, 5.0 / 16.0), (1, 1, 1.0 / 16.0)];
            let at: &[(i64, i64, f32)] = &[(1, 0, 0.125), (2, 0, 0.125), (-1, 1, 0.125), (0, 1, 0.125), (1, 1, 0.125), (0, 2, 0.125)];
            let spread = if dither == Dither::Atkinson { at } else { fs };
            for y in 0..h {
                // Back and forth (no streaks running one way).
                let back = dither == Dither::FloydSteinberg && y % 2 == 1;
                for k in 0..w {
                    let x = if back { w - 1 - k } else { k };
                    let i = y * w + x;
                    if s[i][3] <= 0.0 {
                        continue;
                    }
                    // Kept within the colours there are (a debt carried too far streaks).
                    let old = work[i].map(|v| v.clamp(0.0, 1.0));
                    let new = nearest(old);
                    out[i] = [new[0], new[1], new[2], s[i][3]];
                    let err = [old[0] - new[0], old[1] - new[1], old[2] - new[2]];
                    for &(dx, dy, f) in spread {
                        let dx = if back { -dx } else { dx };
                        let (xx, yy) = (x as i64 + dx, y as i64 + dy);
                        if xx >= 0 && xx < w as i64 && yy < h as i64 {
                            let j = yy as usize * w + xx as usize;
                            for c in 0..3 {
                                work[j][c] += err[c] * f;
                            }
                        }
                    }
                }
            }
        }
    }
    put_straight(pm, &out);
}

/// «Sepia»: old-photograph browns.
pub(crate) fn sepia(pm: &mut Pixmap, amount: f32) {
    let k = amount / 100.0;
    map_px(pm, |_, _, c| {
        let r = 0.393 * c[0] + 0.769 * c[1] + 0.189 * c[2];
        let g = 0.349 * c[0] + 0.686 * c[1] + 0.168 * c[2];
        let b = 0.272 * c[0] + 0.534 * c[1] + 0.131 * c[2];
        [lerp(c[0], r, k), lerp(c[1], g, k), lerp(c[2], b, k), c[3]]
    });
}

/// «Virado partido»: one colour in the shadows and another in the light, the lightness kept.
pub(crate) fn split_tone(pm: &mut Pixmap, shadows: Rgba, highlights: Rgba, balance: f32, amount: f32) {
    let pivot = 0.5 + balance / 100.0 * 0.35;
    let k = amount / 100.0;
    map_px(pm, |_, _, c| {
        let y = luma(c);
        let t = smooth(pivot - 0.35, pivot + 0.35, y);
        let tone = [lerp(shadows.r, highlights.r, t), lerp(shadows.g, highlights.g, t), lerp(shadows.b, highlights.b, t)];
        let target = set_lum(tone, y);
        [lerp(c[0], target[0], k), lerp(c[1], target[1], k), lerp(c[2], target[2], k), c[3]]
    });
}

/// «Intercambiar canales»: red, green and blue in another order.
pub(crate) fn swap_channels(pm: &mut Pixmap, order: ChannelOrder) {
    map_px(pm, |_, _, c| match order {
        ChannelOrder::Rbg => [c[0], c[2], c[1], c[3]],
        ChannelOrder::Grb => [c[1], c[0], c[2], c[3]],
        ChannelOrder::Bgr => [c[2], c[1], c[0], c[3]],
        ChannelOrder::Gbr => [c[1], c[2], c[0], c[3]],
        ChannelOrder::Brg => [c[2], c[0], c[1], c[3]],
    });
}

/// «Separación de tonos»: the lightness in `tones` steps (from a smoothed copy), each colour's
/// hue and saturation kept.
pub(crate) fn tone_separation(pm: &mut Pixmap, orig: &Pixmap, tones: u32, smoothness: f32) {
    let (w, h) = dims(orig);
    let s = straight(orig);
    let mut sm = s.clone();
    blur(&mut sm, w, h, smoothness / 2.0);
    let n = tones.clamp(2, 32) as f32;
    par_rows(pm.pixels_mut(), w, |y, row| {
        for (x, p) in row.iter_mut().enumerate() {
            let i = y * w + x;
            let c = s[i];
            if c[3] <= 0.0 {
                continue;
            }
            let l = luma(sm[i]).clamp(0.0, 1.0);
            let q = (l * n).floor().min(n - 1.0) / (n - 1.0);
            let o = set_lum([c[0], c[1], c[2]], q);
            *p = pack([o[0], o[1], o[2], c[3]]);
        }
    });
}

// ---------------------------------------------------------------------------------------------
// Mapa

/// «Mapa de normales»: the picture's lightness read as height, turned into the colours of a normal
/// map (red across, green up, blue out).
pub(crate) fn normal_map(pm: &mut Pixmap, orig: &Pixmap, strength: f32, softness: f32, invert_y: bool) {
    let (w, h) = dims(orig);
    let s = straight(orig);
    let mut hg: Vec<f32> = s.iter().map(|c| luma(*c) * c[3]).collect();
    blur(&mut hg, w, h, softness);
    let (wi, hi) = (w as i64, h as i64);
    par_rows(pm.pixels_mut(), w, |y, row| {
        let at = |x: i64, y: i64| hg[(y.clamp(0, hi - 1) * wi + x.clamp(0, wi - 1)) as usize];
        let yi = y as i64;
        for (x, p) in row.iter_mut().enumerate() {
            let a = s[y * w + x][3];
            if a <= 0.0 {
                continue;
            }
            let xi = x as i64;
            let dx = (at(xi + 1, yi - 1) + 2.0 * at(xi + 1, yi) + at(xi + 1, yi + 1) - at(xi - 1, yi - 1) - 2.0 * at(xi - 1, yi) - at(xi - 1, yi + 1)) / 8.0;
            let dy = (at(xi - 1, yi + 1) + 2.0 * at(xi, yi + 1) + at(xi + 1, yi + 1) - at(xi - 1, yi - 1) - 2.0 * at(xi, yi - 1) - at(xi + 1, yi - 1)) / 8.0;
            let (nx, ny) = (-dx * strength, if invert_y { -dy * strength } else { dy * strength });
            let len = (nx * nx + ny * ny + 1.0).sqrt();
            *p = pack([nx / len * 0.5 + 0.5, ny / len * 0.5 + 0.5, 1.0 / len * 0.5 + 0.5, a]);
        }
    });
}

/// «Mosaico sin costuras»: the picture blended with itself moved by half, so it tiles without
/// seams.
pub(crate) fn seamless(pm: &mut Pixmap, orig: &Pixmap, mixw: f32) {
    let (w, h) = dims(orig);
    let src = premuls(orig);
    let m = (mixw / 100.0).clamp(0.02, 0.5);
    par_rows(pm.pixels_mut(), w, |y, row| {
        for (x, p) in row.iter_mut().enumerate() {
            let ax = smooth(0.0, 1.0, (x.min(w - 1 - x) as f32 + 0.5) / (m * w as f32));
            let ay = smooth(0.0, 1.0, (y.min(h - 1 - y) as f32 + 0.5) / (m * h as f32));
            let o = src[((y + h / 2) % h) * w + (x + w / 2) % w];
            *p = pack_pm(mix(o, src[y * w + x], ax * ay));
        }
    });
}

/// «Oclusión ambiental»: hollows (darker than around them) shaded, or that shading alone.
pub(crate) fn ambient_occlusion(pm: &mut Pixmap, orig: &Pixmap, radius: f32, strength: f32, only_map: bool) {
    let (w, h) = dims(orig);
    let s = straight(orig);
    let hg: Vec<f32> = s.iter().map(|c| luma(*c)).collect();
    let mut hb = hg.clone();
    blur(&mut hb, w, h, radius.max(0.5) / 2.0);
    let k = strength / 100.0 * 4.0;
    par_rows(pm.pixels_mut(), w, |y, row| {
        for (x, p) in row.iter_mut().enumerate() {
            let i = y * w + x;
            let c = s[i];
            if c[3] <= 0.0 {
                continue;
            }
            let ao = 1.0 - ((hb[i] - hg[i]) * k).clamp(0.0, 1.0);
            *p = pack(if only_map { [ao, ao, ao, c[3]] } else { [c[0] * ao, c[1] * ao, c[2] * ao, c[3]] });
        }
    });
}

// ---------------------------------------------------------------------------------------------
// Interpretar

fn paint_noise(pm: &mut Pixmap, fg: Rgba, bg: Rgba, value: impl Fn(f32, f32) -> f32 + Sync) {
    let w = pm.width() as usize;
    par_rows(pm.pixels_mut(), w, |y, row| {
        for (x, p) in row.iter_mut().enumerate() {
            let c = bg.lerp(fg, value(x as f32, y as f32).clamp(0.0, 1.0));
            *p = pack([c.r, c.g, c.b, 1.0]);
        }
    });
}

/// «Nubes de diferencia»: clouds in the two current colours, mixed with the picture by
/// difference.
pub(crate) fn difference_clouds(pm: &mut Pixmap, scale: f32, seed: u32, fg: Rgba, bg: Rgba) {
    let (w, h) = dims(pm);
    let f = 3.0 / w.max(h) as f32 / (scale / 100.0).max(0.05);
    map_px(pm, |x, y, c| {
        let v = fbm(x as f32 * f, y as f32 * f, 7, seed, false);
        let k = bg.lerp(fg, v);
        [(c[0] - k.r).abs(), (c[1] - k.g).abs(), (c[2] - k.b).abs(), c[3]]
    });
}

/// «Ruido fractal»: fractal noise (smooth, or turbulent) in the two current colours.
pub(crate) fn fractal_noise(pm: &mut Pixmap, scale: f32, detail: u32, turbulent: bool, seed: u32, fg: Rgba, bg: Rgba) {
    let sc = scale.max(1.0);
    paint_noise(pm, fg, bg, |x, y| {
        let v = fbm(x / sc, y / sc, detail, seed, turbulent);
        if turbulent {
            v
        } else {
            (v - 0.5) * 1.6 + 0.5
        }
    });
}

/// «Fibras»: long vertical fibres in the two current colours.
pub(crate) fn fibers(pm: &mut Pixmap, variance: f32, strength: f32, seed: u32, fg: Rgba, bg: Rgba) {
    let across = 1.0 + 40.0 / variance.max(1.0);
    let along = strength.max(1.0) * 12.0;
    paint_noise(pm, fg, bg, |x, y| {
        let v = fbm(x / across, y / along, 4, seed, false);
        let fine = value_noise(x * 0.9, y / along * 6.0, seed.wrapping_add(5));
        ((v - 0.5) * 1.8 + 0.5) * 0.85 + fine * 0.15
    });
}

/// «Tablero de ajedrez»: squares of the two current colours.
pub(crate) fn checkerboard(pm: &mut Pixmap, size: f32, fg: Rgba, bg: Rgba) {
    let s = size.max(1.0);
    paint_noise(pm, fg, bg, |x, y| (((x / s).floor() + (y / s).floor()) as i64).rem_euclid(2) as f32);
}

/// «Rejilla»: lines of the current colour every `spacing` pixels over the picture.
pub(crate) fn grid(pm: &mut Pixmap, spacing: f32, width: f32, fg: Rgba) {
    let w = pm.width() as usize;
    let s = spacing.max(2.0);
    let lw = width.clamp(0.5, s);
    let ink = pack(rgba(fg));
    par_rows(pm.pixels_mut(), w, |y, row| {
        let on_row = (y as f32).rem_euclid(s) < lw;
        for (x, p) in row.iter_mut().enumerate() {
            if on_row || (x as f32).rem_euclid(s) < lw {
                *p = ink;
            }
        }
    });
}

/// «Destello de lente»: a lens flare at (`cx`, `cy`) % of the picture, with its rays, ring and ghosts.
pub(crate) fn lens_flare(pm: &mut Pixmap, cx: f32, cy: f32, brightness: f32) {
    let (w, h) = dims(pm);
    let (fx, fy) = (cx / 100.0 * w as f32, cy / 100.0 * h as f32);
    let diag = ((w * w + h * h) as f32).sqrt().max(1.0);
    let b = brightness / 100.0;
    let (mx, my) = (w as f32 / 2.0, h as f32 / 2.0);
    let ghosts: [(f32, f32, [f32; 3], f32); 5] = [(0.5, 0.022, [0.3, 1.0, 0.5], 0.22), (0.8, 0.06, [0.4, 0.6, 1.0], 0.14), (1.2, 0.035, [1.0, 0.6, 0.3], 0.18), (1.5, 0.09, [0.6, 0.4, 1.0], 0.1), (1.85, 0.02, [1.0, 0.9, 0.5], 0.28)];
    map_px(pm, |x, y, c| {
        let (dx, dy) = (x as f32 - fx, y as f32 - fy);
        let d = (dx * dx + dy * dy).sqrt() / diag;
        let core = (-(d / 0.012).powi(2)).exp() * 1.2;
        let glow = (-d / 0.07).exp() * 0.55;
        let th = dy.atan2(dx);
        let rays = ((th * 6.0).cos().abs().powi(40) + 0.6 * (th * 9.0 + 0.5).cos().abs().powi(60)) * (-d / 0.18).exp() * 0.5;
        let ring = (-((d - 0.11) / 0.006).powi(2)).exp() * 0.18;
        let mut add = [core + glow + rays + ring * 0.8, core + glow * 0.85 + rays + ring, core + glow * 0.6 + rays * 0.9 + ring * 1.2];
        for (t, r, col, k) in ghosts {
            let (gx, gy) = (fx + (mx - fx) * t, fy + (my - fy) * t);
            let dd = ((x as f32 - gx).powi(2) + (y as f32 - gy).powi(2)).sqrt() / diag;
            let disc = smooth(r, r * 0.8, dd) * k;
            for i in 0..3 {
                add[i] += col[i] * disc;
            }
        }
        let scr = |c: f32, a: f32| 1.0 - (1.0 - c) * (1.0 - (a * b).min(1.0));
        [scr(c[0], add[0]), scr(c[1], add[1]), scr(c[2], add[2]), c[3]]
    });
}

/// «Rayos de luz»: the light parts of the picture streaming out from (`cx`, `cy`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn light_rays(pm: &mut Pixmap, orig: &Pixmap, cx: f32, cy: f32, length: f32, strength: f32, threshold: f32) {
    let (w, h) = dims(orig);
    let s = straight(orig);
    let thr = (threshold / 100.0).clamp(0.0, 0.99);
    let mut rays: Vec<Px> = s
        .iter()
        .map(|c| {
            let k = ((luma(*c) - thr) / (1.0 - thr)).max(0.0) * c[3];
            [c[0] * k, c[1] * k, c[2] * k, 0.0]
        })
        .collect();
    let (ox, oy) = (cx / 100.0 * w as f32, cy / 100.0 * h as f32);
    let len = (length / 100.0).clamp(0.0, 1.0);
    // Three passes of eight samples each, each one reaching eight times farther.
    for pass in 0..3 {
        let span = len / 8f32.powi(2 - pass);
        let src = rays.clone();
        par_rows(&mut rays, w, |y, row| {
            for (x, o) in row.iter_mut().enumerate() {
                let (dx, dy) = (x as f32 - ox, y as f32 - oy);
                let (mut acc, mut ws) = ([0f32; 4], 0f32);
                for k in 0..8 {
                    let f = 1.0 - span * k as f32 / 8.0;
                    let wgt = 0.92f32.powi(k);
                    let q = sample(&src, w, h, ox + dx * f, oy + dy * f, Edge::Clamp);
                    for i in 0..3 {
                        acc[i] += q[i] * wgt;
                    }
                    ws += wgt;
                }
                *o = acc.map(|v| v / ws);
            }
        });
    }
    let k = strength / 100.0 * 2.0;
    par_rows(pm.pixels_mut(), w, |y, row| {
        for (x, p) in row.iter_mut().enumerate() {
            let i = y * w + x;
            let c = s[i];
            if c[3] <= 0.0 {
                continue;
            }
            let scr = |a: f32, b: f32| 1.0 - (1.0 - a) * (1.0 - (b * k).min(1.0));
            *p = pack([scr(c[0], rays[i][0]), scr(c[1], rays[i][1]), scr(c[2], rays[i][2]), c[3]]);
        }
    });
}

/// «Efectos de iluminación»: the picture lit from `angle`° at `altitude`°, its lightness read as
/// relief.
#[allow(clippy::too_many_arguments)]
pub(crate) fn lighting(pm: &mut Pixmap, orig: &Pixmap, angle: f32, altitude: f32, relief: f32, intensity: f32, ambient: f32) {
    let (w, h) = dims(orig);
    let s = straight(orig);
    let mut hg: Vec<f32> = s.iter().map(|c| luma(*c) * c[3]).collect();
    blur(&mut hg, w, h, 1.0);
    let (a, e) = (angle.to_radians(), altitude.to_radians().clamp(0.05, PI / 2.0));
    let l = [e.cos() * a.cos(), -e.cos() * a.sin(), e.sin()];
    let hl = {
        let v = [l[0], l[1], l[2] + 1.0];
        let n = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        [v[0] / n, v[1] / n, v[2] / n]
    };
    let k = relief / 100.0 * 12.0;
    let (amb, int) = (ambient / 100.0, intensity / 100.0);
    let (wi, hi) = (w as i64, h as i64);
    par_rows(pm.pixels_mut(), w, |y, row| {
        let at = |x: i64, y: i64| hg[(y.clamp(0, hi - 1) * wi + x.clamp(0, wi - 1)) as usize];
        let yi = y as i64;
        for (x, p) in row.iter_mut().enumerate() {
            let c = s[y * w + x];
            if c[3] <= 0.0 {
                continue;
            }
            let xi = x as i64;
            let gx = (at(xi + 1, yi) - at(xi - 1, yi)) / 2.0 * k;
            let gy = (at(xi, yi + 1) - at(xi, yi - 1)) / 2.0 * k;
            let len = (gx * gx + gy * gy + 1.0).sqrt();
            let n = [-gx / len, -gy / len, 1.0 / len];
            let diff = (n[0] * l[0] + n[1] * l[1] + n[2] * l[2]).max(0.0) / l[2];
            let spec = (n[0] * hl[0] + n[1] * hl[1] + n[2] * hl[2]).max(0.0).powi(24) * 0.35 * (relief / 100.0).min(1.0);
            let f = (amb + (1.0 - amb) * diff) * int;
            *p = pack([c[0] * f + spec * int, c[1] * f + spec * int, c[2] * f + spec * int, c[3]]);
        }
    });
}
