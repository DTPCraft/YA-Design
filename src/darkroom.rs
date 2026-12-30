//! Cuarto oscuro (asked for on 2026-12-29): photos developed the way darkroom programs do, without
//! ever changing the picture itself.
//!
//! A picture's development is a stack of modules — Exposición, Balance de blancos, Color, Curvas,
//! Nitidez, Perspectiva, Reducción de ruido — kept with it in the order they were added (its
//! history), each one on or off, changed or taken away at any time; what shows, prints and is
//! exported is the picture developed (pixfx.rs `shown`). Developing works in 32-bit float on
//! linear light, from the file the picture came from when it is at hand (a camera's RAW, a 16-bit
//! TIFF: every value it has), else from the picture's own pixels; it goes out in sRGB for the
//! screen or in an RGB profile chosen for print, and the palette shows it as a printing condition
//! (CMYK) would print it. Photos come in from a RAW or TIFF file, from a camera or a memory card
//! plugged in (their DCIM folder), or from a folder watched for new photos (a camera tethered by
//! its own program writes there), each developed as the chosen picture is if asked. The palette
//! shows in Pixel only, right after Capas, opened from Imagen › Cuarto oscuro.
//!
//! The palette and importing are in darkroomui.rs.

use crate::model::*;
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use tiny_skia::Pixmap;

/// Cameras' RAW files (the system develops them as shot on macOS, iPadOS and iOS).
pub const RAW_EXTS: &[&str] = &["dng", "cr2", "cr3", "crw", "nef", "nrw", "arw", "srf", "sr2", "raf", "orf", "rw2", "rwl", "pef", "srw", "3fr", "fff", "iiq", "mos", "mrw", "x3f", "erf", "kdc", "dcr", "raw"];

fn ext_of(p: &Path) -> String {
    p.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase()
}

/// Whether `p` is a camera's RAW file.
pub fn is_raw(p: &Path) -> bool {
    RAW_EXTS.contains(&ext_of(p).as_str())
}

/// Whether `p` is a photo the Cuarto oscuro takes in (RAW, TIFF, JPEG, HEIF, PNG).
pub fn is_photo(p: &Path) -> bool {
    is_raw(p) || ["tif", "tiff", "jpg", "jpeg", "heic", "heif", "png"].contains(&ext_of(p).as_str())
}

// ---------------------------------------------------------------------------------------------
// What a picture keeps

/// A picture's development.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Darkroom {
    /// The modules, in the order they were added (its history); each one on or off.
    pub modules: Vec<Module>,
    /// The file it was developed from (a RAW, a TIFF): read again in 32-bit float when it's at
    /// hand and the picture's pixels are still the ones it gave (`negative`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    /// Which pixels the file gave (`negative_key`), to know they haven't been painted over.
    pub negative: u64,
    /// The RGB profile it goes out in (None: sRGB, as the screen shows pictures).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub output: Option<String>,
}

/// One module of the stack.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Module {
    #[serde(default = "yes")]
    pub on: bool,
    pub kind: ModKind,
}

fn yes() -> bool {
    true
}

/// What a module does, and its settings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ModKind {
    /// Stops of light (EV) and the black point (share of white).
    Exposure { ev: f64, black: f64 },
    /// The light's colour corrected for (kelvins; 6500 leaves it as it is) and its green–magenta
    /// tint.
    WhiteBalance { temp: f64, tint: f64 },
    /// Saturation and vibrance (the less saturated colours more), in percent.
    Color { saturation: f64, vibrance: f64 },
    /// A tone curve through points (in, out) from 0 to 1, on the values as they show.
    Curves { points: Vec<[f64; 2]> },
    /// An unsharp mask on the lightness: amount (percent) and radius (pixels).
    Sharpen { amount: f64, radius: f64 },
    /// Converging lines straightened up and down and across (percent), and a turn (degrees).
    Perspective { vertical: f64, horizontal: f64, rotate: f64 },
    /// Noise smoothed in the lightness and in the colour (percent each).
    Denoise { luma: f64, chroma: f64 },
}

impl ModKind {
    /// How many kinds there are (`new` makes each).
    pub const COUNT: usize = 7;

    /// Kind `i`, as it starts.
    pub fn new(i: usize) -> ModKind {
        match i {
            0 => ModKind::Exposure { ev: 0.0, black: 0.0 },
            1 => ModKind::WhiteBalance { temp: 6500.0, tint: 0.0 },
            2 => ModKind::Color { saturation: 0.0, vibrance: 15.0 },
            3 => ModKind::Curves { points: vec![[0.0, 0.0], [0.25, 0.21], [0.75, 0.8], [1.0, 1.0]] },
            4 => ModKind::Sharpen { amount: 60.0, radius: 1.0 },
            5 => ModKind::Perspective { vertical: 0.0, horizontal: 0.0, rotate: 0.0 },
            _ => ModKind::Denoise { luma: 30.0, chroma: 50.0 },
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            ModKind::Exposure { .. } => "Exposición",
            ModKind::WhiteBalance { .. } => "Balance de blancos",
            ModKind::Color { .. } => "Color",
            ModKind::Curves { .. } => "Curvas",
            ModKind::Sharpen { .. } => "Nitidez",
            ModKind::Perspective { .. } => "Perspectiva",
            ModKind::Denoise { .. } => "Reducción de ruido",
        }
    }

    pub fn tip(&self) -> &'static str {
        match self {
            ModKind::Exposure { .. } => "La luz en pasos (EV) y el punto negro",
            ModKind::WhiteBalance { .. } => "La temperatura de la luz que se corrige (6500 K la deja) y el tinte verde o magenta",
            ModKind::Color { .. } => "Saturación, y viveza: más a los colores apagados",
            ModKind::Curves { .. } => "La curva de tonos: arrastra sus puntos; doble clic añade uno; clic derecho lo quita",
            ModKind::Sharpen { .. } => "Más detalle en la luminosidad: cantidad y radio",
            ModKind::Perspective { .. } => "Endereza las líneas que convergen y gira la foto",
            ModKind::Denoise { .. } => "Suaviza el ruido de luminosidad y de color, cuidando los bordes",
        }
    }

    /// Where in the developing it works, whatever order it was added in (as darkroom programs
    /// keep their pipeline): noise first, then white balance, exposure, colour, perspective,
    /// curves and sharpening last.
    fn stage(&self) -> u8 {
        match self {
            ModKind::Denoise { .. } => 0,
            ModKind::WhiteBalance { .. } => 1,
            ModKind::Exposure { .. } => 2,
            ModKind::Color { .. } => 3,
            ModKind::Perspective { .. } => 4,
            ModKind::Curves { .. } => 5,
            ModKind::Sharpen { .. } => 6,
        }
    }

    /// Whether it leaves the picture as it is (nothing to work out).
    fn is_identity(&self) -> bool {
        match self {
            ModKind::Exposure { ev, black } => ev.abs() < 1e-9 && black.abs() < 1e-9,
            ModKind::WhiteBalance { temp, tint } => (temp - 6500.0).abs() < 0.5 && tint.abs() < 1e-9,
            ModKind::Color { saturation, vibrance } => saturation.abs() < 1e-9 && vibrance.abs() < 1e-9,
            ModKind::Curves { points } => points.iter().all(|p| (p[0] - p[1]).abs() < 1e-9),
            ModKind::Sharpen { amount, .. } => amount.abs() < 1e-9,
            ModKind::Perspective { vertical, horizontal, rotate } => vertical.abs() < 1e-9 && horizontal.abs() < 1e-9 && rotate.abs() < 1e-9,
            ModKind::Denoise { luma, chroma } => luma.abs() < 1e-9 && chroma.abs() < 1e-9,
        }
    }
}

impl Darkroom {
    /// Whether developing changes anything.
    pub fn changes(&self) -> bool {
        self.output.is_some() || self.modules.iter().any(|m| m.on && !m.kind.is_identity())
    }

    /// A development that starts with Exposición and Balance de blancos.
    pub fn basic() -> Darkroom {
        Darkroom { modules: vec![Module { on: true, kind: ModKind::new(0) }, Module { on: true, kind: ModKind::new(1) }], ..Default::default() }
    }
}

// ---------------------------------------------------------------------------------------------
// Pictures in 32-bit float

/// A picture in 32-bit float: linear light with sRGB's primaries (past 1 where the file has
/// highlights), alpha straight.
#[derive(Clone, Debug)]
pub struct FImg {
    pub w: u32,
    pub h: u32,
    pub px: Vec<[f32; 4]>,
}

/// sRGB's curve: its values to linear light and back (0..1), as tables read between entries.
struct SrgbTables {
    to_lin: Vec<f32>,
    to_enc: Vec<f32>,
}

const TABLE: usize = 4096;

fn tables() -> &'static SrgbTables {
    static C: OnceLock<SrgbTables> = OnceLock::new();
    C.get_or_init(|| {
        let lin = |v: f64| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
        let enc = |v: f64| if v <= 0.003_130_8 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 };
        SrgbTables { to_lin: (0..=TABLE).map(|i| lin(i as f64 / TABLE as f64) as f32).collect(), to_enc: (0..=TABLE).map(|i| enc(i as f64 / TABLE as f64) as f32).collect() }
    })
}

fn table_at(t: &[f32], v: f32) -> f32 {
    let x = v.clamp(0.0, 1.0) * TABLE as f32;
    let i = (x as usize).min(TABLE - 1);
    let f = x - i as f32;
    t[i] + (t[i + 1] - t[i]) * f
}

/// sRGB's value of linear light `v` (0..1, clipped).
pub fn enc(v: f32) -> f32 {
    table_at(&tables().to_enc, v)
}

/// Linear light of sRGB value `v` (0..1).
pub fn lin(v: f32) -> f32 {
    table_at(&tables().to_lin, v)
}

impl FImg {
    /// A picture's 8-bit pixels (premultiplied) in float.
    pub fn from_pixmap(pm: &Pixmap) -> FImg {
        let t = tables();
        let lut: Vec<f32> = (0..256).map(|i| table_at(&t.to_lin, i as f32 / 255.0)).collect();
        let px = pm
            .pixels()
            .iter()
            .map(|p| {
                let c = p.demultiply();
                [lut[c.red() as usize], lut[c.green() as usize], lut[c.blue() as usize], c.alpha() as f32 / 255.0]
            })
            .collect();
        FImg { w: pm.width(), h: pm.height(), px }
    }

    /// RGBA float values `w` × `h` (as imgformats::decode_linear gives them).
    pub fn from_values(w: u32, h: u32, v: Vec<f32>) -> FImg {
        FImg { w, h, px: v.chunks_exact(4).map(|c| [c[0], c[1], c[2], c[3]]).collect() }
    }

    /// It at a whole share of its size (each pixel the average of `k` × `k`).
    fn shrunk(&self, k: u32) -> FImg {
        if k <= 1 {
            return self.clone();
        }
        let (w, h) = ((self.w / k).max(1), (self.h / k).max(1));
        let mut px = vec![[0f32; 4]; (w * h) as usize];
        for y in 0..h {
            for x in 0..w {
                let mut s = [0f32; 4];
                let mut n = 0.0;
                for dy in 0..k {
                    for dx in 0..k {
                        let (sx, sy) = ((x * k + dx).min(self.w - 1), (y * k + dy).min(self.h - 1));
                        let p = self.px[(sy * self.w + sx) as usize];
                        for c in 0..4 {
                            s[c] += p[c];
                        }
                        n += 1.0;
                    }
                }
                px[(y * w + x) as usize] = [s[0] / n, s[1] / n, s[2] / n, s[3] / n];
            }
        }
        FImg { w, h, px }
    }
}

/// How many threads share the work.
fn threads() -> usize {
    std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).clamp(1, 16)
}

/// `f` on runs of whole rows of `data` (`w` items to a row), the runs shared among the cores; `f`
/// gets each run's first row.
fn par_rows<T: Send>(data: &mut [T], w: usize, f: impl Fn(usize, &mut [T]) + Sync) {
    let w = w.max(1);
    let rows = data.len() / w;
    if rows == 0 {
        return;
    }
    let per = rows.div_ceil(threads()).max(1);
    std::thread::scope(|s| {
        for (k, chunk) in data.chunks_mut(per * w).enumerate() {
            let f = &f;
            s.spawn(move || f(k * per, chunk));
        }
    });
}

/// `op` on every pixel, shared among the cores.
fn per_pixel(f: &mut FImg, op: impl Fn(&mut [f32; 4]) + Sync) {
    let w = f.w as usize;
    par_rows(&mut f.px, w, |_, chunk| {
        for p in chunk {
            op(p);
        }
    });
}

/// A row-major plane `w` × `h` turned on its side (`h` × `w`).
fn transposed(src: &[f32], w: usize, h: usize) -> Vec<f32> {
    let mut out = vec![0f32; w * h];
    par_rows(&mut out, h, |x0, chunk| {
        for (i, row) in chunk.chunks_mut(h).enumerate() {
            let x = x0 + i;
            for (y, v) in row.iter_mut().enumerate() {
                *v = src[y * w + x];
            }
        }
    });
    out
}

/// Each row's box average `r` pixels each way (the edges held).
fn box_rows(p: &mut [f32], w: usize, r: usize) {
    if w == 0 || r == 0 {
        return;
    }
    par_rows(p, w, |_, chunk| {
        let mut tmp = vec![0f32; w];
        let n = (2 * r + 1) as f32;
        for row in chunk.chunks_mut(w) {
            {
                let get = |i: isize| row[i.clamp(0, w as isize - 1) as usize];
                let mut acc = 0f32;
                for i in -(r as isize)..=(r as isize) {
                    acc += get(i);
                }
                for (x, t) in tmp.iter_mut().enumerate() {
                    *t = acc / n;
                    acc += get(x as isize + r as isize + 1) - get(x as isize - r as isize);
                }
            }
            row.copy_from_slice(&tmp);
        }
    });
}

/// A plane blurred about `radius` pixels (three box passes each way: nearly a Gaussian).
fn blurred(p: &[f32], w: usize, h: usize, radius: f32) -> Vec<f32> {
    let r = (radius.max(0.5) * 0.9).round().max(1.0) as usize;
    let mut a = p.to_vec();
    for _ in 0..3 {
        box_rows(&mut a, w, r);
    }
    let mut t = transposed(&a, w, h);
    for _ in 0..3 {
        box_rows(&mut t, h, r);
    }
    transposed(&t, h, w)
}

fn luma(p: &[f32; 4]) -> f32 {
    0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2]
}

// ---------------------------------------------------------------------------------------------
// The modules

/// A blackbody's colour at `temp` kelvins, linear, its brightest channel 1.
fn kelvin(temp: f64) -> [f64; 3] {
    let t = (temp / 100.0).clamp(10.0, 400.0);
    let r = if t <= 66.0 { 255.0 } else { 329.698_727_446 * (t - 60.0).powf(-0.133_204_759_2) };
    let g = if t <= 66.0 { 99.470_802_586_1 * t.ln() - 161.119_568_166_1 } else { 288.122_169_528_3 * (t - 60.0).powf(-0.075_514_849_2) };
    let b = if t >= 66.0 {
        255.0
    } else if t <= 19.0 {
        0.0
    } else {
        138.517_731_223_1 * (t - 10.0).ln() - 305.044_792_730_7
    };
    let l = |v: f64| lin((v.clamp(1.0, 255.0) / 255.0) as f32) as f64;
    let c = [l(r), l(g), l(b)];
    let m = c[0].max(c[1]).max(c[2]).max(1e-6);
    [c[0] / m, c[1] / m, c[2] / m]
}

/// What each channel is multiplied by to take light of `temp` kelvins (and `tint`) to daylight,
/// the lightness kept.
pub fn wb_gains(temp: f64, tint: f64) -> [f32; 3] {
    let (d, t) = (kelvin(6500.0), kelvin(temp));
    let mut g = [d[0] / t[0].max(1e-4), d[1] / t[1].max(1e-4), d[2] / t[2].max(1e-4)];
    g[1] *= 2f64.powf(-tint / 100.0);
    let y = 0.2126 * g[0] + 0.7152 * g[1] + 0.0722 * g[2];
    [(g[0] / y) as f32, (g[1] / y) as f32, (g[2] / y) as f32]
}

/// A tone curve as a table of 1024 steps (monotone cubic through its points, sorted).
pub fn curve_table(points: &[[f64; 2]]) -> Vec<f32> {
    let mut p: Vec<[f64; 2]> = points.iter().map(|q| [q[0].clamp(0.0, 1.0), q[1].clamp(0.0, 1.0)]).collect();
    p.sort_by(|a, b| a[0].total_cmp(&b[0]));
    p.dedup_by(|a, b| (a[0] - b[0]).abs() < 1e-6);
    if p.first().is_none_or(|q| q[0] > 0.0) {
        p.insert(0, [0.0, 0.0]);
    }
    if p.last().is_none_or(|q| q[0] < 1.0) {
        p.push([1.0, 1.0]);
    }
    let n = p.len();
    // Fritsch–Carlson slopes.
    let d: Vec<f64> = (0..n - 1).map(|i| (p[i + 1][1] - p[i][1]) / (p[i + 1][0] - p[i][0]).max(1e-9)).collect();
    let mut m = vec![0f64; n];
    m[0] = d[0];
    m[n - 1] = d[n - 2];
    for i in 1..n - 1 {
        m[i] = if d[i - 1] * d[i] <= 0.0 { 0.0 } else { (d[i - 1] + d[i]) / 2.0 };
    }
    for i in 0..n - 1 {
        if d[i].abs() < 1e-12 {
            m[i] = 0.0;
            m[i + 1] = 0.0;
        } else {
            let (a, b) = (m[i] / d[i], m[i + 1] / d[i]);
            let s = a * a + b * b;
            if s > 9.0 {
                let t = 3.0 / s.sqrt();
                m[i] = t * a * d[i];
                m[i + 1] = t * b * d[i];
            }
        }
    }
    (0..1024)
        .map(|k| {
            let x = k as f64 / 1023.0;
            let i = (0..n - 1).find(|&i| x <= p[i + 1][0]).unwrap_or(n - 2);
            let hgt = (p[i + 1][0] - p[i][0]).max(1e-9);
            let t = (x - p[i][0]) / hgt;
            let (t2, t3) = (t * t, t * t * t);
            let y = (2.0 * t3 - 3.0 * t2 + 1.0) * p[i][1] + (t3 - 2.0 * t2 + t) * hgt * m[i] + (-2.0 * t3 + 3.0 * t2) * p[i + 1][1] + (t3 - t2) * hgt * m[i + 1];
            y.clamp(0.0, 1.0) as f32
        })
        .collect()
}

fn exposure(f: &mut FImg, ev: f64, black: f64) {
    let k = 2f32.powf(ev as f32);
    let b = (black as f32).clamp(0.0, 0.9);
    let s = k / (1.0 - b);
    per_pixel(f, |p| {
        for v in &mut p[..3] {
            *v = (*v - b).max(0.0) * s;
        }
    });
}

fn white_balance(f: &mut FImg, temp: f64, tint: f64) {
    let g = wb_gains(temp, tint);
    per_pixel(f, |p| {
        for c in 0..3 {
            p[c] *= g[c];
        }
    });
}

fn color(f: &mut FImg, saturation: f64, vibrance: f64) {
    let (sat, vib) = (saturation as f32 / 100.0, vibrance as f32 / 100.0);
    per_pixel(f, |p| {
        let y = luma(p);
        let mx = p[0].max(p[1]).max(p[2]);
        let mn = p[0].min(p[1]).min(p[2]);
        let s = if mx > 1e-6 { (mx - mn) / mx } else { 0.0 };
        let k = ((1.0 + sat) * (1.0 + vib * (1.0 - s))).max(0.0);
        for v in &mut p[..3] {
            *v = (y + (*v - y) * k).max(0.0);
        }
    });
}

fn tone_curve(f: &mut FImg, points: &[[f64; 2]]) {
    let t = curve_table(points);
    let at = |v: f32| {
        let x = v.clamp(0.0, 1.0) * 1023.0;
        let i = (x as usize).min(1022);
        t[i] + (t[i + 1] - t[i]) * (x - i as f32)
    };
    per_pixel(f, |p| {
        for v in &mut p[..3] {
            *v = lin(at(enc(*v)));
        }
    });
}

fn sharpen(f: &mut FImg, amount: f64, radius: f64) {
    let (w, h) = (f.w as usize, f.h as usize);
    let l: Vec<f32> = f.px.iter().map(|p| enc(luma(p))).collect();
    let b = blurred(&l, w, h, radius as f32);
    let k = amount as f32 / 100.0;
    par_rows(&mut f.px, w, |y0, chunk| {
        for (i, p) in chunk.iter_mut().enumerate() {
            let at = y0 * w + i;
            let d = (l[at] - b[at]) * k;
            for v in &mut p[..3] {
                *v = lin((enc(*v) + d).clamp(0.0, 1.0));
            }
        }
    });
}

/// The homography taking the unit square ((0,0), (1,0), (1,1), (0,1)) to quad `q`.
fn square_to_quad(q: [(f64, f64); 4]) -> [f64; 9] {
    let [(x0, y0), (x1, y1), (x2, y2), (x3, y3)] = q;
    let (dx1, dx2, dx3) = (x1 - x2, x3 - x2, x0 - x1 + x2 - x3);
    let (dy1, dy2, dy3) = (y1 - y2, y3 - y2, y0 - y1 + y2 - y3);
    if dx3.abs() < 1e-12 && dy3.abs() < 1e-12 {
        return [x1 - x0, x3 - x0, x0, y1 - y0, y3 - y0, y0, 0.0, 0.0, 1.0];
    }
    let raw = dx1 * dy2 - dx2 * dy1;
    let det = if raw.abs() < 1e-12 { 1e-12f64.copysign(raw) } else { raw };
    let g = (dx3 * dy2 - dx2 * dy3) / det;
    let h = (dx1 * dy3 - dx3 * dy1) / det;
    [x1 - x0 + g * x1, x3 - x0 + h * x3, x0, y1 - y0 + g * y1, y3 - y0 + h * y3, y0, g, h, 1.0]
}

fn inverse3(m: [f64; 9]) -> Option<[f64; 9]> {
    let [a, b, c, d, e, f, g, h, i] = m;
    let det = a * (e * i - f * h) - b * (d * i - f * g) + c * (d * h - e * g);
    if det.abs() < 1e-15 {
        return None;
    }
    let k = 1.0 / det;
    Some([(e * i - f * h) * k, (c * h - b * i) * k, (b * f - c * e) * k, (f * g - d * i) * k, (a * i - c * g) * k, (c * d - a * f) * k, (d * h - e * g) * k, (b * g - a * h) * k, (a * e - b * d) * k])
}

/// Where the picture's corners go: converging lines straightened (`vertical` widens the top,
/// `horizontal` the left side, percent) and turned `rotate` degrees round its middle.
fn perspective_quad(w: f64, h: f64, vertical: f64, horizontal: f64, rotate: f64) -> [(f64, f64); 4] {
    let kv = vertical / 100.0 * 0.35 * w / 2.0;
    let kh = horizontal / 100.0 * 0.35 * h / 2.0;
    let mut q = [(-kv.max(0.0), -kh.max(0.0)), (w + kv.max(0.0), kh.min(0.0)), (w - kv.min(0.0), h - kh.min(0.0)), (kv.min(0.0), h + kh.max(0.0))];
    let (s, c) = rotate.to_radians().sin_cos();
    let (cx, cy) = (w / 2.0, h / 2.0);
    for p in &mut q {
        let (x, y) = (p.0 - cx, p.1 - cy);
        *p = (cx + x * c - y * s, cy + x * s + y * c);
    }
    q
}

fn perspective(f: &FImg, vertical: f64, horizontal: f64, rotate: f64) -> FImg {
    let (w, h) = (f.w as usize, f.h as usize);
    let q = perspective_quad(w as f64, h as f64, vertical, horizontal, rotate);
    let Some(inv) = inverse3(square_to_quad(q)) else { return f.clone() };
    let mut out = vec![[0f32; 4]; w * h];
    let src = &f.px;
    par_rows(&mut out, w, |y0, chunk| {
        for (i, o) in chunk.iter_mut().enumerate() {
            let at = y0 * w + i;
            let (x, y) = ((at % w) as f64 + 0.5, (at / w) as f64 + 0.5);
            let d = inv[6] * x + inv[7] * y + inv[8];
            if d.abs() < 1e-12 {
                continue;
            }
            let (u, v) = ((inv[0] * x + inv[1] * y + inv[2]) / d, (inv[3] * x + inv[4] * y + inv[5]) / d);
            let (sx, sy) = (u * w as f64 - 0.5, v * h as f64 - 0.5);
            if sx < -0.5 || sy < -0.5 || sx > w as f64 - 0.5 || sy > h as f64 - 0.5 {
                continue;
            }
            let (x0, y0) = (sx.floor().max(0.0) as usize, sy.floor().max(0.0) as usize);
            let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
            let (fx, fy) = ((sx - x0 as f64).clamp(0.0, 1.0) as f32, (sy - y0 as f64).clamp(0.0, 1.0) as f32);
            let (a, b, c, e) = (src[y0 * w + x0], src[y0 * w + x1], src[y1 * w + x0], src[y1 * w + x1]);
            for k in 0..4 {
                let top = a[k] + (b[k] - a[k]) * fx;
                let bot = c[k] + (e[k] - c[k]) * fx;
                o[k] = top + (bot - top) * fy;
            }
        }
    });
    FImg { w: f.w, h: f.h, px: out }
}

fn denoise(f: &mut FImg, luma_amt: f64, chroma_amt: f64) {
    let (w, h) = (f.w as usize, f.h as usize);
    let y: Vec<f32> = f.px.iter().map(luma).collect();
    let cr: Vec<f32> = f.px.iter().zip(&y).map(|(p, y)| p[0] - y).collect();
    let cb: Vec<f32> = f.px.iter().zip(&y).map(|(p, y)| p[2] - y).collect();
    let kc = (chroma_amt as f32 / 100.0).clamp(0.0, 1.0);
    let rc = 1.0 + chroma_amt as f32 / 20.0;
    let (bcr, bcb) = if kc > 0.0 { (blurred(&cr, w, h, rc), blurred(&cb, w, h, rc)) } else { (cr.clone(), cb.clone()) };
    let kl = (luma_amt as f32 / 100.0).clamp(0.0, 1.0);
    let ye: Vec<f32> = y.iter().map(|v| enc(*v)).collect();
    let by = if kl > 0.0 { blurred(&ye, w, h, 1.0 + luma_amt as f32 / 40.0) } else { ye.clone() };
    par_rows(&mut f.px, w, |y0, chunk| {
        for (i, p) in chunk.iter_mut().enumerate() {
            let at = y0 * w + i;
            // Lightness smoothed where the neighbours are alike (edges kept).
            let diff = (ye[at] - by[at]).abs() / 0.04;
            let wgt = kl * (-diff * diff).exp();
            let yn = lin(ye[at] + (by[at] - ye[at]) * wgt);
            let r = yn + cr[at] + (bcr[at] - cr[at]) * kc;
            let b = yn + cb[at] + (bcb[at] - cb[at]) * kc;
            let g = (yn - 0.2126 * r - 0.0722 * b) / 0.7152;
            p[0] = r.max(0.0);
            p[1] = g.max(0.0);
            p[2] = b.max(0.0);
        }
    });
}

/// `src` developed with `dr`'s modules that are on, in the developing's order (`ModKind::stage`;
/// several of one kind in the order they were added).
pub fn develop(src: &FImg, dr: &Darkroom) -> FImg {
    let mut mods: Vec<&ModKind> = dr.modules.iter().filter(|m| m.on && !m.kind.is_identity()).map(|m| &m.kind).collect();
    mods.sort_by_key(|m| m.stage());
    let mut f = src.clone();
    for m in mods {
        match m {
            ModKind::Exposure { ev, black } => exposure(&mut f, *ev, *black),
            ModKind::WhiteBalance { temp, tint } => white_balance(&mut f, *temp, *tint),
            ModKind::Color { saturation, vibrance } => color(&mut f, *saturation, *vibrance),
            ModKind::Curves { points } => tone_curve(&mut f, points),
            ModKind::Sharpen { amount, radius } => sharpen(&mut f, *amount, *radius),
            ModKind::Perspective { vertical, horizontal, rotate } => f = perspective(&f, *vertical, *horizontal, *rotate),
            ModKind::Denoise { luma, chroma } => denoise(&mut f, *luma, *chroma),
        }
    }
    f
}

/// The picture out of the float: in sRGB, or in RGB profile `output` (8 bits, premultiplied).
pub fn encoded(f: &FImg, output: Option<&str>) -> Option<Pixmap> {
    let mut pm = Pixmap::new(f.w.max(1), f.h.max(1))?;
    let mut rgb: Vec<u16> = Vec::with_capacity(f.px.len() * 3);
    for p in &f.px {
        for v in &p[..3] {
            rgb.push((enc(*v) * 65535.0 + 0.5) as u16);
        }
    }
    // Another RGB profile: from sRGB to it.
    if let Some(name) = output.filter(|n| *n != crate::icc::SRGB) {
        if let Some(dst) = crate::icc::load(name) {
            let srgb = moxcms::ColorProfile::new_srgb();
            let opts = moxcms::TransformOptions { rendering_intent: moxcms::RenderingIntent::Perceptual, ..Default::default() };
            if let Ok(t) = srgb.create_transform_16bit(moxcms::Layout::Rgb, &dst, moxcms::Layout::Rgb, opts) {
                let mut out = vec![0u16; rgb.len()];
                if t.transform(&rgb, &mut out).is_ok() {
                    rgb = out;
                }
            }
        }
    }
    for (i, px) in pm.pixels_mut().iter_mut().enumerate() {
        let a = (f.px[i][3].clamp(0.0, 1.0) * 255.0 + 0.5) as u32;
        let c = |k: usize| (((rgb[i * 3 + k] as u32 * a + 32767) / 65535) as u8).min(a as u8);
        *px = tiny_skia::PremultipliedColorU8::from_rgba(c(0), c(1), c(2), a as u8).unwrap_or(tiny_skia::PremultipliedColorU8::TRANSPARENT);
    }
    Some(pm)
}

/// Which pixels a picture has (a sample of them and its size): the file's negative or not.
pub fn negative_key(pm: &Pixmap) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (pm.width(), pm.height()).hash(&mut h);
    let d = pm.data();
    let step = (d.len() / 4 / 4096).max(1) * 4;
    let mut i = 0;
    while i + 4 <= d.len() {
        d[i..i + 4].hash(&mut h);
        i += step;
    }
    h.finish().max(1)
}

// ---------------------------------------------------------------------------------------------
// What shows: developed once, kept

/// While a setting is being dragged, the picture is developed smaller (and shown enlarged) so it
/// follows the pointer.
static DRAFT: AtomicBool = AtomicBool::new(false);

pub fn set_draft(on: bool) -> bool {
    DRAFT.swap(on, Ordering::Relaxed)
}

type Made = (u64, Arc<Pixmap>, Arc<Pixmap>);

fn made() -> &'static Mutex<Vec<Made>> {
    static M: OnceLock<Mutex<Vec<Made>>> = OnceLock::new();
    M.get_or_init(|| Mutex::new(vec![]))
}

fn sources() -> &'static Mutex<Vec<(String, Arc<FImg>)>> {
    static S: OnceLock<Mutex<Vec<(String, Arc<FImg>)>>> = OnceLock::new();
    S.get_or_init(|| Mutex::new(vec![]))
}

/// The file `path` in 32-bit float (kept for the next time: reading a RAW takes a moment).
pub fn source_image(path: &str) -> Option<Arc<FImg>> {
    if let Some(f) = sources().lock().ok()?.iter().find(|(p, _)| p == path).map(|(_, f)| f.clone()) {
        return Some(f);
    }
    let bytes = std::fs::read(path).ok()?;
    let (w, h, v) = crate::imgformats::decode_linear(&bytes).ok()?;
    let f = Arc::new(FImg::from_values(w, h, v));
    keep_source(path, f.clone());
    Some(f)
}

/// Keeps a file's float values (the two most recent).
pub fn keep_source(path: &str, f: Arc<FImg>) {
    if let Ok(mut s) = sources().lock() {
        s.retain(|(p, _)| p != path);
        s.push((path.to_string(), f));
        while s.len() > 2 {
            s.remove(0);
        }
    }
}

/// Picture `n`'s pixels developed in the Cuarto oscuro (its own pixels when it isn't).
pub fn developed(n: &Node, p: &PixelData) -> Arc<Pixmap> {
    let Some(dr) = n.pixfx.as_deref().and_then(|x| x.darkroom.as_deref()) else { return p.raster.0.clone() };
    if !dr.changes() {
        return p.raster.0.clone();
    }
    let draft = DRAFT.load(Ordering::Relaxed);
    let key = {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        serde_json::to_string(dr).unwrap_or_default().hash(&mut h);
        draft.hash(&mut h);
        h.finish()
    };
    if let Ok(m) = made().lock() {
        if let Some((_, _, out)) = m.iter().find(|(k, src, _)| *k == key && Arc::ptr_eq(src, &p.raster.0)) {
            return out.clone();
        }
    }
    let raster = &p.raster.0;
    // The file's own values when its pixels are still the ones it gave.
    let from_file = dr.source.as_deref().filter(|_| dr.negative != 0 && negative_key(raster) == dr.negative).and_then(source_image).filter(|f| f.w == raster.width() && f.h == raster.height());
    let input = from_file.map(|f| (*f).clone()).unwrap_or_else(|| FImg::from_pixmap(raster));
    let out = if draft {
        let k = (input.w.max(input.h) / 1400).max(1);
        let small = develop(&input.shrunk(k), dr);
        encoded(&small, dr.output.as_deref()).and_then(|pm| {
            let mut big = Pixmap::new(raster.width(), raster.height())?;
            let sx = raster.width() as f32 / pm.width() as f32;
            let sy = raster.height() as f32 / pm.height() as f32;
            big.draw_pixmap(0, 0, pm.as_ref(), &tiny_skia::PixmapPaint { quality: tiny_skia::FilterQuality::Bilinear, ..Default::default() }, tiny_skia::Transform::from_scale(sx, sy), None);
            Some(big)
        })
    } else {
        encoded(&develop(&input, dr), dr.output.as_deref())
    };
    let Some(out) = out.map(Arc::new) else { return p.raster.0.clone() };
    if let Ok(mut m) = made().lock() {
        m.push((key, p.raster.0.clone(), out.clone()));
        while m.len() > 6 {
            m.remove(0);
        }
    }
    out
}

/// The picture as the file gives it (as shot): its negative, 8 bits.
pub fn as_shot(f: &FImg) -> Option<Pixmap> {
    encoded(f, None)
}
