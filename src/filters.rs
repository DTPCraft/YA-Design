//! Adjustments (as layers or applied to pixels) and filters: blurs, sharpening, noise, stylize,
//! distort, render. Adjustments work on straight colour; blurs on premultiplied pixels.

use crate::model::{Adj, Rgba};
use crate::raster::{luma, premul, put, sample, unpremul};
use tiny_skia::{Pixmap, PremultipliedColorU8};

fn rgb_to_hsl(c: [f32; 3]) -> [f32; 3] {
    let (r, g, b) = (c[0], c[1], c[2]);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) / 2.0;
    if max == min {
        return [0.0, 0.0, l];
    }
    let d = max - min;
    let s = if l > 0.5 { d / (2.0 - max - min) } else { d / (max + min) };
    let h = if max == r {
        ((g - b) / d + if g < b { 6.0 } else { 0.0 }) * 60.0
    } else if max == g {
        ((b - r) / d + 2.0) * 60.0
    } else {
        ((r - g) / d + 4.0) * 60.0
    };
    [h, s, l]
}

fn hsl_to_rgb(h: f32, s: f32, l: f32) -> [f32; 3] {
    if s <= 0.0 {
        return [l, l, l];
    }
    let q = if l < 0.5 { l * (1.0 + s) } else { l + s - l * s };
    let p = 2.0 * l - q;
    let hk = h.rem_euclid(360.0) / 360.0;
    let f = |t: f32| {
        let t = t.rem_euclid(1.0);
        if t < 1.0 / 6.0 {
            p + (q - p) * 6.0 * t
        } else if t < 0.5 {
            q
        } else if t < 2.0 / 3.0 {
            p + (q - p) * (2.0 / 3.0 - t) * 6.0
        } else {
            p
        }
    };
    [f(hk + 1.0 / 3.0), f(hk), f(hk - 1.0 / 3.0)]
}

/// Monotone cubic through curve points (x ascending, 0..1) into a 256-entry table.
pub fn curve_lut(points: &[[f32; 2]]) -> [f32; 256] {
    let mut pts: Vec<[f32; 2]> = points.to_vec();
    pts.sort_by(|a, b| a[0].partial_cmp(&b[0]).unwrap_or(std::cmp::Ordering::Equal));
    let mut lut = [0.0f32; 256];
    if pts.len() < 2 {
        for (i, v) in lut.iter_mut().enumerate() {
            *v = i as f32 / 255.0;
        }
        return lut;
    }
    let n = pts.len();
    let d: Vec<f32> = (0..n - 1).map(|i| (pts[i + 1][1] - pts[i][1]) / (pts[i + 1][0] - pts[i][0]).max(1e-6)).collect();
    let mut m = vec![0.0f32; n];
    m[0] = d[0];
    m[n - 1] = d[n - 2];
    for i in 1..n - 1 {
        m[i] = if d[i - 1] * d[i] <= 0.0 { 0.0 } else { (d[i - 1] + d[i]) / 2.0 };
    }
    for (i, v) in lut.iter_mut().enumerate() {
        let x = i as f32 / 255.0;
        if x <= pts[0][0] {
            *v = pts[0][1];
            continue;
        }
        if x >= pts[n - 1][0] {
            *v = pts[n - 1][1];
            continue;
        }
        let k = (0..n - 1).find(|&k| x <= pts[k + 1][0]).unwrap_or(n - 2);
        let (x0, x1) = (pts[k][0], pts[k + 1][0]);
        let h = (x1 - x0).max(1e-6);
        let t = ((x - x0) / h).clamp(0.0, 1.0);
        let (t2, t3) = (t * t, t * t * t);
        let y = (2.0 * t3 - 3.0 * t2 + 1.0) * pts[k][1] + (t3 - 2.0 * t2 + t) * h * m[k] + (-2.0 * t3 + 3.0 * t2) * pts[k + 1][1] + (t3 - t2) * h * m[k + 1];
        *v = y.clamp(0.0, 1.0);
    }
    lut
}

/// A colour function for an adjustment (straight RGB 0..1 in and out).
pub fn adj_fn(adj: &Adj) -> Box<dyn Fn([f32; 3]) -> [f32; 3] + Sync + Send> {
    match adj.clone() {
        Adj::BrightnessContrast { brightness, contrast } => {
            let b = brightness / 150.0;
            let c = (contrast / 100.0).clamp(-0.99, 0.99);
            let k = if c >= 0.0 { 1.0 / (1.0 - c) } else { 1.0 + c };
            Box::new(move |p| p.map(|x| (((x + b * (1.0 - x * 0.5)) - 0.5) * k + 0.5).clamp(0.0, 1.0)))
        }
        Adj::Levels { in_black, in_white, gamma, out_black, out_white } => Box::new(move |p| {
            p.map(|x| {
                let t = ((x - in_black) / (in_white - in_black).max(1e-4)).clamp(0.0, 1.0).powf(1.0 / gamma.max(0.01));
                out_black + t * (out_white - out_black)
            })
        }),
        Adj::Curves { points } => {
            let lut = curve_lut(&points);
            Box::new(move |p| p.map(|x| lut[(x.clamp(0.0, 1.0) * 255.0) as usize]))
        }
        Adj::Exposure { exposure, offset, gamma } => {
            let m = 2f32.powf(exposure);
            Box::new(move |p| p.map(|x| ((x * m + offset).max(0.0)).powf(1.0 / gamma.max(0.01)).clamp(0.0, 1.0)))
        }
        Adj::Vibrance { vibrance, saturation } => Box::new(move |p| {
            let l = luma(p);
            let sat = p[0].max(p[1]).max(p[2]) - p[0].min(p[1]).min(p[2]);
            let k = 1.0 + saturation / 100.0 + vibrance / 100.0 * (1.0 - sat);
            p.map(|x| (l + (x - l) * k).clamp(0.0, 1.0))
        }),
        Adj::HueSaturation { hue, saturation, lightness, colorize } => Box::new(move |p| {
            let [h, s, l] = rgb_to_hsl(p);
            let (h, s) = if colorize { (hue.rem_euclid(360.0), (saturation / 100.0 + 0.25).clamp(0.0, 1.0)) } else { (h + hue, (s * (1.0 + saturation / 100.0)).clamp(0.0, 1.0)) };
            let l = if lightness >= 0.0 { l + (1.0 - l) * lightness / 100.0 } else { l * (1.0 + lightness / 100.0) };
            hsl_to_rgb(h, s, l.clamp(0.0, 1.0))
        }),
        Adj::ColorBalance { shadows, midtones, highlights } => Box::new(move |p| {
            let l = luma(p);
            let ws = (1.0 - l * 2.0).clamp(0.0, 1.0);
            let wh = (l * 2.0 - 1.0).clamp(0.0, 1.0);
            let wm = 1.0 - ws - wh;
            let mut o = p;
            for i in 0..3 {
                o[i] = (p[i] + (shadows[i] * ws + midtones[i] * wm + highlights[i] * wh) / 200.0).clamp(0.0, 1.0);
            }
            o
        }),
        Adj::BlackWhite { reds, yellows, greens, cyans, blues, magentas } => Box::new(move |p| {
            let [h, s, l] = rgb_to_hsl(p);
            let w = [reds, yellows, greens, cyans, blues, magentas];
            let pos = h / 60.0;
            let i0 = pos.floor() as usize % 6;
            let i1 = (i0 + 1) % 6;
            let t = pos - pos.floor();
            let k = (w[i0] * (1.0 - t) + w[i1] * t) / 100.0;
            let g = (l + (k - 0.5) * s * 0.9).clamp(0.0, 1.0);
            [g, g, g]
        }),
        Adj::PhotoFilter { color, density } => Box::new(move |p| {
            let d = density / 100.0;
            let l = luma(p);
            let f = [p[0] * (1.0 - d) + p[0] * color.r * d * 1.6, p[1] * (1.0 - d) + p[1] * color.g * d * 1.6, p[2] * (1.0 - d) + p[2] * color.b * d * 1.6];
            let l2 = luma(f).max(1e-4);
            f.map(|x| (x * l / l2).clamp(0.0, 1.0))
        }),
        Adj::ChannelMixer { r, g, b } => Box::new(move |p| {
            let m = |w: [f32; 3]| ((p[0] * w[0] + p[1] * w[1] + p[2] * w[2]) / 100.0).clamp(0.0, 1.0);
            [m(r), m(g), m(b)]
        }),
        Adj::Invert => Box::new(|p| p.map(|x| 1.0 - x)),
        Adj::Posterize { levels } => {
            let n = levels.max(2) as f32 - 1.0;
            Box::new(move |p| p.map(|x| (x * n).round() / n))
        }
        Adj::Threshold { level } => Box::new(move |p| {
            let v = if luma(p) * 255.0 >= level { 1.0 } else { 0.0 };
            [v, v, v]
        }),
        Adj::GradientMap { gradient } => Box::new(move |p| {
            let c = gradient.color_at(luma(p));
            [c.r, c.g, c.b]
        }),
        Adj::ShadowsHighlights { shadows, highlights } => Box::new(move |p| {
            let l = luma(p);
            let lift = shadows / 100.0 * (1.0 - l).powi(3) * 0.6;
            let cut = highlights / 100.0 * l.powi(3) * 0.6;
            p.map(|x| (x + lift * (1.0 - x) - cut * x).clamp(0.0, 1.0))
        }),
        Adj::SelectiveColor { reds, greens, blues, neutrals } => Box::new(move |p| {
            let [h, s, l] = rgb_to_hsl(p);
            let hue_w = |center: f32| (1.0 - ((h - center + 540.0).rem_euclid(360.0) - 180.0).abs() / 60.0).clamp(0.0, 1.0) * s;
            let wn = (1.0 - s) * (1.0 - (l - 0.5).abs() * 2.0);
            let mut o = p;
            for (w, adj) in [(hue_w(0.0), reds), (hue_w(120.0), greens), (hue_w(240.0), blues), (wn, neutrals)] {
                for c in 0..3 {
                    o[c] = (o[c] - w * adj[c] / 100.0 * 0.5 - w * adj[3] / 100.0 * 0.3).clamp(0.0, 1.0);
                }
            }
            o
        }),
    }
}

/// Applies an adjustment to pixels, mixed by `amount` (0..1) and an optional coverage mask.
pub fn apply_adj(pm: &mut Pixmap, adj: &Adj, amount: f32, mask: Option<&[u8]>) {
    let f = adj_fn(adj);
    for (i, px) in pm.pixels_mut().iter_mut().enumerate() {
        if px.alpha() == 0 {
            continue;
        }
        let k = amount * mask.map(|m| m.get(i).copied().unwrap_or(0) as f32 / 255.0).unwrap_or(1.0);
        if k <= 0.0 {
            continue;
        }
        let c = unpremul(*px);
        let o = f([c[0], c[1], c[2]]);
        *px = premul([c[0] + (o[0] - c[0]) * k, c[1] + (o[1] - c[1]) * k, c[2] + (o[2] - c[2]) * k, c[3]]);
    }
}

/// Box blur of 4-channel data in both directions, `r` pixels.
fn box_blur(data: &mut [u8], w: usize, h: usize, r: usize) {
    if r == 0 || w == 0 || h == 0 {
        return;
    }
    let mut tmp = vec![0u8; data.len()];
    let div = (2 * r + 1) as i64;
    for y in 0..h {
        let row = y * w * 4;
        for c in 0..4 {
            let at = |x: i64| data[row + (x.clamp(0, w as i64 - 1) as usize) * 4 + c] as i64;
            let mut acc: i64 = (-(r as i64)..=r as i64).map(at).sum();
            for x in 0..w as i64 {
                tmp[row + x as usize * 4 + c] = (acc / div) as u8;
                acc += at(x + r as i64 + 1) - at(x - r as i64);
            }
        }
    }
    for x in 0..w {
        for c in 0..4 {
            let at = |y: i64| tmp[(y.clamp(0, h as i64 - 1) as usize * w + x) * 4 + c] as i64;
            let mut acc: i64 = (-(r as i64)..=r as i64).map(at).sum();
            for y in 0..h as i64 {
                data[(y as usize * w + x) * 4 + c] = (acc / div) as u8;
                acc += at(y + r as i64 + 1) - at(y - r as i64);
            }
        }
    }
}

fn box_radius(radius: f32) -> usize {
    let sigma = radius / 2.0;
    let wi = ((12.0 * sigma * sigma / 3.0 + 1.0).sqrt()).floor() as usize;
    (wi.max(1) / 2).max(1)
}

/// Gaussian blur (three box passes approximate it).
pub fn gaussian_blur(pm: &mut Pixmap, radius: f32) {
    if radius < 0.5 {
        return;
    }
    let (w, h) = (pm.width() as usize, pm.height() as usize);
    let r = box_radius(radius);
    let data = pm.data_mut();
    for _ in 0..3 {
        box_blur(data, w, h, r);
    }
}

/// Blur of a greyscale mask (feathering selections).
pub fn blur_mask(m: &mut [u8], w: usize, h: usize, radius: f32) {
    if radius < 0.5 {
        return;
    }
    let mut rgba: Vec<u8> = m.iter().flat_map(|&v| [v, v, v, v]).collect();
    let r = box_radius(radius);
    for _ in 0..3 {
        box_blur(&mut rgba, w, h, r);
    }
    for (i, v) in m.iter_mut().enumerate() {
        *v = rgba[i * 4];
    }
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Filter {
    GaussianBlur(f32),
    BoxBlur(f32),
    MotionBlur { angle: f32, distance: f32 },
    RadialBlur(f32),
    Sharpen(f32),
    UnsharpMask { amount: f32, radius: f32 },
    HighPass(f32),
    AddNoise { amount: f32, mono: bool },
    Median(u32),
    Mosaic(u32),
    Emboss(f32),
    FindEdges,
    Solarize,
    Twirl(f32),
    Pinch(f32),
    Spherize(f32),
    Ripple { amount: f32, size: f32 },
    Wave { amplitude: f32, wavelength: f32 },
    Offset { dx: i32, dy: i32 },
    Clouds,
    Vignette(f32),
    Maximum(u32),
    Minimum(u32),
    OilPaint(u32),
    Halftone(f32),
    // The newer filters: src/filters_more.rs lists them (submenu, settings to start with, the
    // filter window), src/filters_fx.rs does them.
    LensBlur { radius: f32, bloom: f32, threshold: f32 },
    SpinBlur { angle: f32, cx: f32, cy: f32 },
    SurfaceBlur { radius: f32, threshold: f32 },
    SmartBlur { radius: f32, threshold: f32, mode: crate::filters_more::SmartBlurMode },
    TiltShift { center: f32, focus: f32, transition: f32, radius: f32, angle: f32 },
    Average(f32),
    SmartSharpen { amount: f32, radius: f32, noise: f32 },
    MeanRemoval(f32),
    SharpenEdges { amount: f32, radius: f32, threshold: f32 },
    ReduceNoise { strength: f32, details: f32, color: f32 },
    DustScratches { radius: u32, threshold: f32 },
    GaussianNoise { amount: f32, mono: bool },
    RandomPick { amount: f32, repeat: u32 },
    Polar(crate::filters_more::PolarMode),
    Glass { distortion: f32, scale: f32, texture: crate::filters_more::GlassTexture },
    Turbulence { amount: f32, scale: f32, detail: u32 },
    LensDistort(f32),
    OceanRipple { size: f32, magnitude: f32 },
    ZigZag { amplitude: f32, wavelength: f32, damping: f32 },
    Tiles { count: u32, offset: f32, fill: crate::filters_more::TilesFill },
    Kaleidoscope { segments: u32, angle: f32 },
    ChromaticAberration { amount: f32, radial: bool },
    EmbossAngle { angle: f32, height: f32, amount: f32, color: bool },
    Edges { method: crate::filters_more::EdgeMethod, amount: f32, invert: bool },
    TraceContour { level: f32, upper: bool },
    Wind { kind: crate::filters_more::WindKind, from_left: bool, strength: f32 },
    Diffuse { mode: crate::filters_more::DiffuseMode, radius: f32 },
    Extrude { kind: crate::filters_more::ExtrudeKind, size: f32, depth: f32 },
    GlowingEdges { width: f32, brightness: f32, smooth: f32 },
    Crystallize(f32),
    Pointillize { cell: f32, bg: Rgba },
    Fragment(f32),
    MosaicTiles { tile: f32, grout: f32, light: f32 },
    StainedGlass { cell: f32, border: f32, light: f32 },
    Watercolor { brush: f32, shadow: f32, texture: f32 },
    ColoredPencil { width: f32, pressure: f32, paper: f32 },
    PencilSketch { radius: f32, contrast: f32, color: bool },
    InkComic { levels: u32, ink: f32, edges: f32 },
    Pastel { length: f32, detail: f32, texture: f32 },
    HalftoneGrid { size: f32, angle: f32, kind: crate::filters_more::HalftoneKind, color: bool },
    Engrave { height: f32, angle: f32, color: bool },
    Charcoal { thickness: f32, detail: f32, balance: f32 },
    Raindrops { size: f32, count: f32, fisheye: f32 },
    ColorToAlpha { color: Rgba, transparency: f32, opacity: f32 },
    MaxChannel(f32),
    MinChannel(f32),
    Normalize(f32),
    IndexedColors { colors: u32, dither: crate::filters_more::Dither },
    Sepia(f32),
    SplitTone { shadows: Rgba, highlights: Rgba, balance: f32, amount: f32 },
    SwapChannels(crate::filters_more::ChannelOrder),
    ToneSeparation { tones: u32, smooth: f32 },
    NormalMap { strength: f32, blur: f32, invert_y: bool },
    Seamless(f32),
    AmbientOcclusion { radius: f32, strength: f32, only_map: bool },
    DifferenceClouds { scale: f32, seed: u32 },
    FractalNoise { scale: f32, detail: u32, turbulent: bool, seed: u32 },
    Fibers { variance: f32, strength: f32, seed: u32 },
    Checkerboard(f32),
    Grid { spacing: f32, width: f32 },
    LensFlare { cx: f32, cy: f32, brightness: f32 },
    LightRays { cx: f32, cy: f32, length: f32, strength: f32, threshold: f32 },
    Lighting { angle: f32, altitude: f32, relief: f32, intensity: f32, ambient: f32 },
    // Layer styles as filters (Filtro ▸ Estilos de capa, src/layerstyles.rs).
    DropShadow { color: Rgba, blend: crate::model::Blend, opacity: f32, angle: f32, distance: f32, spread: f32, size: f32 },
    InnerShadow { color: Rgba, blend: crate::model::Blend, opacity: f32, angle: f32, distance: f32, choke: f32, size: f32 },
    OuterGlow { color: Rgba, color2: Rgba, gradient: bool, blend: crate::model::Blend, opacity: f32, spread: f32, size: f32, tech: crate::layerstyles::GlowTech },
    InnerGlow { color: Rgba, color2: Rgba, gradient: bool, blend: crate::model::Blend, opacity: f32, choke: f32, size: f32, tech: crate::layerstyles::GlowTech, center: bool },
    BevelEmboss {
        style: crate::layerstyles::BevelStyle,
        tech: crate::layerstyles::BevelTech,
        depth: f32,
        down: bool,
        size: f32,
        soften: f32,
        angle: f32,
        altitude: f32,
        contour: crate::layerstyles::Contour,
        hi_color: Rgba,
        hi_blend: crate::model::Blend,
        hi_opacity: f32,
        sh_color: Rgba,
        sh_blend: crate::model::Blend,
        sh_opacity: f32,
    },
    Satin { color: Rgba, blend: crate::model::Blend, opacity: f32, angle: f32, distance: f32, size: f32, invert: bool },
    ColorOverlay { color: Rgba, blend: crate::model::Blend, opacity: f32 },
    GradientOverlay { color: Rgba, color2: Rgba, style: crate::layerstyles::GradStyle, angle: f32, scale: f32, invert: bool, blend: crate::model::Blend, opacity: f32 },
    PatternOverlay { motif: crate::layerstyles::Motif, scale: f32, color: Rgba, color2: Rgba, blend: crate::model::Blend, opacity: f32 },
    Stroke { size: f32, position: crate::layerstyles::StrokePos, color: Rgba, blend: crate::model::Blend, opacity: f32 },
}

impl Filter {
    pub fn name(&self) -> &'static str {
        match self {
            Filter::GaussianBlur(_) => "Desenfoque gaussiano",
            Filter::BoxBlur(_) => "Desenfoque de rectángulo",
            Filter::MotionBlur { .. } => "Desenfoque de movimiento",
            Filter::RadialBlur(_) => "Desenfoque radial",
            Filter::Sharpen(_) => "Enfocar",
            Filter::UnsharpMask { .. } => "Máscara de enfoque",
            Filter::HighPass(_) => "Paso alto",
            Filter::AddNoise { .. } => "Añadir ruido",
            Filter::Median(_) => "Mediana",
            Filter::Mosaic(_) => "Mosaico",
            Filter::Emboss(_) => "Relieve",
            Filter::FindEdges => "Hallar bordes",
            Filter::Solarize => "Solarizar",
            Filter::Twirl(_) => "Molinete",
            Filter::Pinch(_) => "Encoger",
            Filter::Spherize(_) => "Esferizar",
            Filter::Ripple { .. } => "Rizo",
            Filter::Wave { .. } => "Onda",
            Filter::Offset { .. } => "Desplazamiento",
            Filter::Clouds => "Nubes",
            Filter::Vignette(_) => "Viñeta",
            Filter::Maximum(_) => "Máximo",
            Filter::Minimum(_) => "Mínimo",
            Filter::OilPaint(_) => "Pintura al óleo",
            Filter::Halftone(_) => "Semitono de color",
            Filter::LensBlur { .. } => "Desenfoque de lente",
            Filter::SpinBlur { .. } => "Desenfoque giratorio",
            Filter::SurfaceBlur { .. } => "Desenfoque de superficie",
            Filter::SmartBlur { .. } => "Desenfoque inteligente",
            Filter::TiltShift { .. } => "Efecto miniatura",
            Filter::Average(_) => "Promedio",
            Filter::SmartSharpen { .. } => "Enfoque inteligente",
            Filter::MeanRemoval(_) => "Eliminar media",
            Filter::SharpenEdges { .. } => "Enfocar bordes",
            Filter::ReduceNoise { .. } => "Reducir ruido",
            Filter::DustScratches { .. } => "Polvo y rasguños",
            Filter::GaussianNoise { .. } => "Ruido gaussiano",
            Filter::RandomPick { .. } => "Píxeles al azar",
            Filter::Polar(_) => "Coordenadas polares",
            Filter::Glass { .. } => "Cristal",
            Filter::Turbulence { .. } => "Turbulencia",
            Filter::LensDistort(_) => "Distorsión de lente",
            Filter::OceanRipple { .. } => "Rizo de océano",
            Filter::ZigZag { .. } => "Ondas concéntricas",
            Filter::Tiles { .. } => "Azulejos",
            Filter::Kaleidoscope { .. } => "Caleidoscopio",
            Filter::ChromaticAberration { .. } => "Aberración cromática",
            Filter::EmbossAngle { .. } => "Relieve con ángulo",
            Filter::Edges { .. } => "Detectar bordes",
            Filter::TraceContour { .. } => "Contornos",
            Filter::Wind { .. } => "Viento",
            Filter::Diffuse { .. } => "Difusión",
            Filter::Extrude { .. } => "Extrusión",
            Filter::GlowingEdges { .. } => "Bordes resplandecientes",
            Filter::Crystallize(_) => "Cristalizar",
            Filter::Pointillize { .. } => "Puntillista",
            Filter::Fragment(_) => "Fragmentar",
            Filter::MosaicTiles { .. } => "Mosaico de azulejos",
            Filter::StainedGlass { .. } => "Vidriera",
            Filter::Watercolor { .. } => "Acuarela",
            Filter::ColoredPencil { .. } => "Lápiz de color",
            Filter::PencilSketch { .. } => "Boceto a lápiz",
            Filter::InkComic { .. } => "Tinta y cómic",
            Filter::Pastel { .. } => "Pastel",
            Filter::HalftoneGrid { .. } => "Trama de semitono",
            Filter::Engrave { .. } => "Grabado",
            Filter::Charcoal { .. } => "Carboncillo",
            Filter::Raindrops { .. } => "Gotas de lluvia",
            Filter::ColorToAlpha { .. } => "Color a transparencia",
            Filter::MaxChannel(_) => "Maximizar canal",
            Filter::MinChannel(_) => "Minimizar canal",
            Filter::Normalize(_) => "Normalizar",
            Filter::IndexedColors { .. } => "Colores indexados",
            Filter::Sepia(_) => "Sepia",
            Filter::SplitTone { .. } => "Virado partido",
            Filter::SwapChannels(_) => "Intercambiar canales",
            Filter::ToneSeparation { .. } => "Separación de tonos",
            Filter::NormalMap { .. } => "Mapa de normales",
            Filter::Seamless(_) => "Mosaico sin costuras",
            Filter::AmbientOcclusion { .. } => "Oclusión ambiental",
            Filter::DifferenceClouds { .. } => "Nubes de diferencia",
            Filter::FractalNoise { .. } => "Ruido fractal",
            Filter::Fibers { .. } => "Fibras",
            Filter::Checkerboard(_) => "Tablero de ajedrez",
            Filter::Grid { .. } => "Rejilla",
            Filter::LensFlare { .. } => "Destello de lente",
            Filter::LightRays { .. } => "Rayos de luz",
            Filter::Lighting { .. } => "Efectos de iluminación",
            Filter::DropShadow { .. } => "Sombra paralela",
            Filter::InnerShadow { .. } => "Sombra interior",
            Filter::OuterGlow { .. } => "Resplandor exterior",
            Filter::InnerGlow { .. } => "Resplandor interior",
            Filter::BevelEmboss { .. } => "Bisel y relieve",
            Filter::Satin { .. } => "Satinado",
            Filter::ColorOverlay { .. } => "Superposición de color",
            Filter::GradientOverlay { .. } => "Superposición de degradado",
            Filter::PatternOverlay { .. } => "Superposición de motivo",
            Filter::Stroke { .. } => "Trazo",
        }
    }
}

/// Applies a filter; `fg`/`bg` are the current colours (clouds). The result is mixed in where
/// `mask` (selection coverage, layer pixels) allows.
pub fn apply_filter(pm: &mut Pixmap, f: Filter, fg: Rgba, bg: Rgba, mask: Option<&[u8]>) {
    let orig = pm.clone();
    let (w, h) = (pm.width() as usize, pm.height() as usize);
    match f {
        Filter::GaussianBlur(r) => gaussian_blur(pm, r),
        Filter::BoxBlur(r) => box_blur(pm.data_mut(), w, h, r.round().max(1.0) as usize),
        Filter::MotionBlur { angle, distance } => {
            let (dx, dy) = (angle.to_radians().cos(), -angle.to_radians().sin());
            let steps = (distance / 2.0).round().clamp(1.0, 60.0) as i32;
            for y in 0..h {
                for x in 0..w {
                    let mut acc = [0.0f32; 4];
                    for s in -steps..=steps {
                        let t = s as f32;
                        let v = sample(&orig, x as f32 + dx * t, y as f32 + dy * t);
                        for i in 0..4 {
                            acc[i] += v[i];
                        }
                    }
                    let n = (2 * steps + 1) as f32;
                    put(&mut pm.pixels_mut()[y * w + x], acc.map(|a| a / n));
                }
            }
        }
        Filter::RadialBlur(amount) => {
            let (cx, cy) = (w as f32 / 2.0, h as f32 / 2.0);
            let n = 14;
            for y in 0..h {
                for x in 0..w {
                    let mut acc = [0.0f32; 4];
                    for s in 0..n {
                        let k = 1.0 - amount / 100.0 * 0.2 * s as f32 / n as f32;
                        let v = sample(&orig, cx + (x as f32 - cx) * k, cy + (y as f32 - cy) * k);
                        for i in 0..4 {
                            acc[i] += v[i];
                        }
                    }
                    put(&mut pm.pixels_mut()[y * w + x], acc.map(|a| a / n as f32));
                }
            }
        }
        Filter::Sharpen(_) | Filter::UnsharpMask { .. } => {
            let (amount, radius) = match f {
                Filter::UnsharpMask { amount, radius } => (amount, radius),
                Filter::Sharpen(a) => (a, 1.5),
                _ => (50.0, 1.0),
            };
            let mut blur = orig.clone();
            gaussian_blur(&mut blur, radius);
            let k = amount / 100.0;
            let (o, b) = (orig.pixels(), blur.pixels());
            for (i, px) in pm.pixels_mut().iter_mut().enumerate() {
                let (oc, bc) = (o[i], b[i]);
                let v = [
                    oc.red() as f32 + (oc.red() as f32 - bc.red() as f32) * k,
                    oc.green() as f32 + (oc.green() as f32 - bc.green() as f32) * k,
                    oc.blue() as f32 + (oc.blue() as f32 - bc.blue() as f32) * k,
                    oc.alpha() as f32,
                ];
                put(px, v);
            }
        }
        Filter::HighPass(r) => {
            let mut blur = orig.clone();
            gaussian_blur(&mut blur, r);
            let (o, b) = (orig.pixels(), blur.pixels());
            for (i, px) in pm.pixels_mut().iter_mut().enumerate() {
                let (oc, bc) = (unpremul(o[i]), unpremul(b[i]));
                *px = premul([(oc[0] - bc[0] + 0.5).clamp(0.0, 1.0), (oc[1] - bc[1] + 0.5).clamp(0.0, 1.0), (oc[2] - bc[2] + 0.5).clamp(0.0, 1.0), oc[3]]);
            }
        }
        Filter::AddNoise { amount, mono } => {
            let k = amount / 100.0;
            let mut rng = fastrand::Rng::with_seed(7);
            for px in pm.pixels_mut() {
                let c = unpremul(*px);
                let n0 = (rng.f32() - 0.5) * 2.0 * k;
                let n = if mono { [n0; 3] } else { [n0, (rng.f32() - 0.5) * 2.0 * k, (rng.f32() - 0.5) * 2.0 * k] };
                *px = premul([c[0] + n[0], c[1] + n[1], c[2] + n[2], c[3]]);
            }
        }
        Filter::Median(r) => {
            let r = r.clamp(1, 8) as i32;
            let src = orig.pixels();
            let mut win: Vec<(u32, PremultipliedColorU8)> = Vec::new();
            for y in 0..h as i32 {
                for x in 0..w as i32 {
                    win.clear();
                    for yy in (y - r).max(0)..=(y + r).min(h as i32 - 1) {
                        for xx in (x - r).max(0)..=(x + r).min(w as i32 - 1) {
                            let p = src[(yy as usize) * w + xx as usize];
                            win.push((p.red() as u32 * 2 + p.green() as u32 * 5 + p.blue() as u32, p));
                        }
                    }
                    win.sort_by_key(|v| v.0);
                    pm.pixels_mut()[y as usize * w + x as usize] = win[win.len() / 2].1;
                }
            }
        }
        Filter::Mosaic(cell) => {
            let c = cell.max(2) as usize;
            for by in (0..h).step_by(c) {
                for bx in (0..w).step_by(c) {
                    let mut acc = [0u32; 4];
                    let mut n = 0u32;
                    for y in by..(by + c).min(h) {
                        for x in bx..(bx + c).min(w) {
                            let p = orig.pixels()[y * w + x];
                            acc[0] += p.red() as u32;
                            acc[1] += p.green() as u32;
                            acc[2] += p.blue() as u32;
                            acc[3] += p.alpha() as u32;
                            n += 1;
                        }
                    }
                    let v = acc.map(|a| (a / n.max(1)) as f32);
                    for y in by..(by + c).min(h) {
                        for x in bx..(bx + c).min(w) {
                            put(&mut pm.pixels_mut()[y * w + x], v);
                        }
                    }
                }
            }
        }
        Filter::Emboss(_) | Filter::FindEdges => {
            let emboss = matches!(f, Filter::Emboss(_));
            let k = if let Filter::Emboss(a) = f { a / 100.0 } else { 1.0 };
            let src = orig.pixels();
            let lum = |x: i32, y: i32| -> f32 {
                let p = src[(y.clamp(0, h as i32 - 1) as usize) * w + x.clamp(0, w as i32 - 1) as usize];
                let c = unpremul(p);
                luma([c[0], c[1], c[2]])
            };
            for y in 0..h as i32 {
                for x in 0..w as i32 {
                    let gx = lum(x + 1, y - 1) + 2.0 * lum(x + 1, y) + lum(x + 1, y + 1) - lum(x - 1, y - 1) - 2.0 * lum(x - 1, y) - lum(x - 1, y + 1);
                    let gy = lum(x - 1, y + 1) + 2.0 * lum(x, y + 1) + lum(x + 1, y + 1) - lum(x - 1, y - 1) - 2.0 * lum(x, y - 1) - lum(x + 1, y - 1);
                    let a = unpremul(src[y as usize * w + x as usize])[3];
                    let v = if emboss { (0.5 + (gx + gy) * 0.5 * k).clamp(0.0, 1.0) } else { 1.0 - (gx * gx + gy * gy).sqrt().clamp(0.0, 1.0) };
                    pm.pixels_mut()[y as usize * w + x as usize] = premul([v, v, v, a]);
                }
            }
        }
        Filter::Solarize => {
            for px in pm.pixels_mut() {
                let c = unpremul(*px);
                let s = |v: f32| if v > 0.5 { 1.0 - v } else { v };
                *px = premul([s(c[0]), s(c[1]), s(c[2]), c[3]]);
            }
        }
        Filter::Twirl(_) | Filter::Pinch(_) | Filter::Spherize(_) | Filter::Ripple { .. } | Filter::Wave { .. } | Filter::Offset { .. } => {
            let (cx, cy) = (w as f32 / 2.0, h as f32 / 2.0);
            let rmax = cx.min(cy);
            for y in 0..h {
                for x in 0..w {
                    let (dx, dy) = (x as f32 - cx, y as f32 - cy);
                    let d = (dx * dx + dy * dy).sqrt();
                    let (sx, sy) = match f {
                        Filter::Twirl(angle) if d < rmax => {
                            let a = angle.to_radians() * (1.0 - d / rmax);
                            let (s, c) = a.sin_cos();
                            (cx + dx * c - dy * s, cy + dx * s + dy * c)
                        }
                        Filter::Pinch(amount) | Filter::Spherize(amount) if d < rmax && d > 0.0 => {
                            let t = d / rmax;
                            let k = if matches!(f, Filter::Pinch(_)) { amount / 100.0 } else { -amount / 100.0 };
                            let nt = t.powf(1.0 + k * 0.8 * (1.0 - t));
                            (cx + dx / d * nt * rmax, cy + dy / d * nt * rmax)
                        }
                        Filter::Ripple { amount, size } => (x as f32 + (y as f32 / size.max(1.0)).sin() * amount / 10.0, y as f32 + (x as f32 / size.max(1.0)).sin() * amount / 10.0),
                        Filter::Wave { amplitude, wavelength } => (x as f32, y as f32 + (x as f32 / wavelength.max(1.0) * std::f32::consts::TAU).sin() * amplitude),
                        Filter::Offset { dx: ox, dy: oy } => (((x as i32 - ox).rem_euclid(w as i32)) as f32, ((y as i32 - oy).rem_euclid(h as i32)) as f32),
                        _ => (x as f32, y as f32),
                    };
                    let v = sample(&orig, sx, sy);
                    put(&mut pm.pixels_mut()[y * w + x], v);
                }
            }
        }
        Filter::Clouds => {
            let mut rng = fastrand::Rng::with_seed(11);
            let grid: Vec<f32> = (0..(66 * 66)).map(|_| rng.f32()).collect();
            let noise = |x: f32, y: f32| -> f32 {
                let (xi, yi) = (x.floor() as usize % 64, y.floor() as usize % 64);
                let (fx, fy) = (x - x.floor(), y - y.floor());
                let s = |t: f32| t * t * (3.0 - 2.0 * t);
                let g = |a: usize, b: usize| grid[(b % 65) * 66 + (a % 65)];
                let top = g(xi, yi) + (g(xi + 1, yi) - g(xi, yi)) * s(fx);
                let bot = g(xi, yi + 1) + (g(xi + 1, yi + 1) - g(xi, yi + 1)) * s(fx);
                top + (bot - top) * s(fy)
            };
            let base = 4.0 / w.max(h) as f32;
            for y in 0..h {
                for x in 0..w {
                    let mut v = 0.0;
                    let mut amp = 0.5;
                    let mut freq = base;
                    for _ in 0..6 {
                        v += noise(x as f32 * freq * 8.0, y as f32 * freq * 8.0) * amp;
                        amp *= 0.5;
                        freq *= 2.0;
                    }
                    let c = bg.lerp(fg, v.clamp(0.0, 1.0));
                    pm.pixels_mut()[y * w + x] = premul([c.r, c.g, c.b, 1.0]);
                }
            }
        }
        Filter::Vignette(amount) => {
            let (cx, cy) = (w as f32 / 2.0, h as f32 / 2.0);
            let rmax = (cx * cx + cy * cy).sqrt();
            for y in 0..h {
                for x in 0..w {
                    let d = (((x as f32 - cx).powi(2) + (y as f32 - cy).powi(2)).sqrt() / rmax).clamp(0.0, 1.0);
                    let k = 1.0 - amount / 100.0 * d.powf(2.2);
                    let px = &mut pm.pixels_mut()[y * w + x];
                    let c = unpremul(*px);
                    *px = premul([c[0] * k, c[1] * k, c[2] * k, c[3]]);
                }
            }
        }
        Filter::Maximum(r) | Filter::Minimum(r) => {
            let maxf = matches!(f, Filter::Maximum(_));
            let r = r.clamp(1, 16) as i32;
            let src = orig.pixels();
            for y in 0..h as i32 {
                for x in 0..w as i32 {
                    let mut best = src[y as usize * w + x as usize];
                    let mut bl = best.red() as u32 + best.green() as u32 + best.blue() as u32;
                    for yy in (y - r).max(0)..=(y + r).min(h as i32 - 1) {
                        for xx in (x - r).max(0)..=(x + r).min(w as i32 - 1) {
                            let p = src[yy as usize * w + xx as usize];
                            let l = p.red() as u32 + p.green() as u32 + p.blue() as u32;
                            if (maxf && l > bl) || (!maxf && l < bl) {
                                best = p;
                                bl = l;
                            }
                        }
                    }
                    pm.pixels_mut()[y as usize * w + x as usize] = best;
                }
            }
        }
        Filter::OilPaint(r) => {
            let r = r.clamp(1, 8) as i32;
            let src = orig.pixels();
            for y in 0..h as i32 {
                for x in 0..w as i32 {
                    let mut bins = [[0u32; 5]; 16];
                    for yy in (y - r).max(0)..=(y + r).min(h as i32 - 1) {
                        for xx in (x - r).max(0)..=(x + r).min(w as i32 - 1) {
                            let p = src[yy as usize * w + xx as usize];
                            let i = ((p.red() as u32 + p.green() as u32 + p.blue() as u32) / 3 * 16 / 256) as usize;
                            bins[i][0] += 1;
                            bins[i][1] += p.red() as u32;
                            bins[i][2] += p.green() as u32;
                            bins[i][3] += p.blue() as u32;
                            bins[i][4] += p.alpha() as u32;
                        }
                    }
                    let b = bins.iter().max_by_key(|b| b[0]).unwrap();
                    let n = b[0].max(1) as f32;
                    put(&mut pm.pixels_mut()[y as usize * w + x as usize], [b[1] as f32 / n, b[2] as f32 / n, b[3] as f32 / n, b[4] as f32 / n]);
                }
            }
        }
        Filter::Halftone(cell) => {
            let c = cell.max(3.0);
            for y in 0..h {
                for x in 0..w {
                    let (gx, gy) = ((x as f32 / c).floor() * c + c / 2.0, (y as f32 / c).floor() * c + c / 2.0);
                    let s = unpremul(orig.pixels()[(gy.min(h as f32 - 1.0) as usize) * w + gx.min(w as f32 - 1.0) as usize]);
                    let d = ((x as f32 - gx).powi(2) + (y as f32 - gy).powi(2)).sqrt() / (c * 0.72);
                    let mut o = [1.0f32; 3];
                    for i in 0..3 {
                        o[i] = if d < (1.0 - s[i]).max(0.0).sqrt() { 0.0 } else { 1.0 };
                    }
                    pm.pixels_mut()[y * w + x] = premul([o[0], o[1], o[2], s[3]]);
                }
            }
        }
        // The newer filters and the layer styles (src/filters_more.rs).
        Filter::LensBlur { .. } | Filter::SpinBlur { .. } | Filter::SurfaceBlur { .. } | Filter::SmartBlur { .. } | Filter::TiltShift { .. } | Filter::Average(_) | Filter::SmartSharpen { .. } | Filter::MeanRemoval(_) | Filter::SharpenEdges { .. }
        | Filter::ReduceNoise { .. } | Filter::DustScratches { .. } | Filter::GaussianNoise { .. } | Filter::RandomPick { .. } | Filter::Polar(_) | Filter::Glass { .. } | Filter::Turbulence { .. } | Filter::LensDistort(_) | Filter::OceanRipple { .. }
        | Filter::ZigZag { .. } | Filter::Tiles { .. } | Filter::Kaleidoscope { .. } | Filter::ChromaticAberration { .. } | Filter::EmbossAngle { .. } | Filter::Edges { .. } | Filter::TraceContour { .. } | Filter::Wind { .. } | Filter::Diffuse { .. }
        | Filter::Extrude { .. } | Filter::GlowingEdges { .. } | Filter::Crystallize(_) | Filter::Pointillize { .. } | Filter::Fragment(_) | Filter::MosaicTiles { .. } | Filter::StainedGlass { .. } | Filter::Watercolor { .. } | Filter::ColoredPencil { .. }
        | Filter::PencilSketch { .. } | Filter::InkComic { .. } | Filter::Pastel { .. } | Filter::HalftoneGrid { .. } | Filter::Engrave { .. } | Filter::Charcoal { .. } | Filter::Raindrops { .. } | Filter::ColorToAlpha { .. } | Filter::MaxChannel(_)
        | Filter::MinChannel(_) | Filter::Normalize(_) | Filter::IndexedColors { .. } | Filter::Sepia(_) | Filter::SplitTone { .. } | Filter::SwapChannels(_) | Filter::ToneSeparation { .. } | Filter::NormalMap { .. } | Filter::Seamless(_)
        | Filter::AmbientOcclusion { .. } | Filter::DifferenceClouds { .. } | Filter::FractalNoise { .. } | Filter::Fibers { .. } | Filter::Checkerboard(_) | Filter::Grid { .. } | Filter::LensFlare { .. } | Filter::LightRays { .. } | Filter::Lighting { .. }
        | Filter::DropShadow { .. } | Filter::InnerShadow { .. } | Filter::OuterGlow { .. } | Filter::InnerGlow { .. } | Filter::BevelEmboss { .. } | Filter::Satin { .. } | Filter::ColorOverlay { .. } | Filter::GradientOverlay { .. } | Filter::PatternOverlay { .. }
        | Filter::Stroke { .. } => crate::filters_more::apply(pm, &orig, f, fg, bg),
    }
    if let Some(m) = mask {
        mix_by_mask(pm, &orig, m);
    }
}

/// Keeps `orig` where the mask is 0 and the new pixels where it is 255.
pub fn mix_by_mask(pm: &mut Pixmap, orig: &Pixmap, m: &[u8]) {
    let o = orig.pixels();
    for (i, px) in pm.pixels_mut().iter_mut().enumerate() {
        let k = m.get(i).copied().unwrap_or(255) as u32;
        if k == 255 {
            continue;
        }
        let a = o[i];
        let mixc = |n: u8, o: u8| ((n as u32 * k + o as u32 * (255 - k)) / 255) as u8;
        let alpha = mixc(px.alpha(), a.alpha());
        let c = |n: u8, o: u8| mixc(n, o).min(alpha);
        *px = PremultipliedColorU8::from_rgba(c(px.red(), a.red()), c(px.green(), a.green()), c(px.blue(), a.blue()), alpha).unwrap_or(a);
    }
}
