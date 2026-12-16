//! The Filtro menu's newer filters (Pixel): their submenus, their settings to start with and in
//! the filter window, the self test that runs every filter on a sample picture, and the captures'
//! steps (YADESIGN_TEST=filtros…). What each one does is in src/filters_fx.rs; the layer styles
//! (Filtro ▸ Estilos de capa) are in src/layerstyles.rs. Filters are kept in documents, so every
//! setting is a plain value.

use crate::filters::Filter;
use crate::menus::{FilterKind, MItem};
use crate::model::{Blend, Rgba};
use crate::theme::Tip;
use eframe::egui::{self, RichText};
use std::ops::RangeInclusive;
use tiny_skia::Pixmap;

/// «Coordenadas polares»: which way.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum PolarMode {
    ToPolar,
    ToRect,
}

/// «Cristal»: the glass' texture.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum GlassTexture {
    Frost,
    Blocks,
    Lenses,
    Waves,
}

/// «Azulejos»: what shows between the tiles.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum TilesFill {
    Background,
    Transparent,
    Inverse,
}

/// «Detectar bordes»: the operator.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum EdgeMethod {
    Sobel,
    Prewitt,
    Scharr,
    Roberts,
    Laplace,
}

/// «Viento»: how strong and how it ends.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum WindKind {
    Wind,
    Blast,
    Stagger,
}

/// «Difusión»: which pixels move.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum DiffuseMode {
    Normal,
    Darken,
    Lighten,
    Anisotropic,
}

/// «Extrusión»: blocks or pyramids.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum ExtrudeKind {
    Blocks,
    Pyramids,
}

/// «Trama de semitono»: dots, lines or rings.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum HalftoneKind {
    Dots,
    Lines,
    Circles,
}

/// «Colores indexados»: how the colours between the palette's are made up.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Dither {
    Off,
    FloydSteinberg,
    Atkinson,
    Ordered,
}

/// «Intercambiar canales»: the new order of red, green and blue.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum ChannelOrder {
    Rbg,
    Grb,
    Bgr,
    Gbr,
    Brg,
}

/// «Desenfoque inteligente»: the result.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum SmartBlurMode {
    Normal,
    EdgesOnly,
    Overlay,
}

/// The Filtro menu's submenus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Blur,
    Sharpen,
    Noise,
    Distort,
    Stylize,
    Pixelate,
    Artistic,
    Color,
    Map,
    Render,
    Other,
    Styles,
}

impl Group {
    pub const MENU: [Group; 12] = [Group::Blur, Group::Sharpen, Group::Noise, Group::Distort, Group::Stylize, Group::Pixelate, Group::Artistic, Group::Color, Group::Map, Group::Render, Group::Other, Group::Styles];
    pub fn title(self) -> &'static str {
        match self {
            Group::Blur => "Desenfocar",
            Group::Sharpen => "Enfocar",
            Group::Noise => "Ruido",
            Group::Distort => "Distorsionar",
            Group::Stylize => "Estilizar",
            Group::Pixelate => "Pixelizar",
            Group::Artistic => "Artístico",
            Group::Color => "Color",
            Group::Map => "Mapa",
            Group::Render => "Interpretar",
            Group::Other => "Otro",
            Group::Styles => "Estilos de capa",
        }
    }
}

/// What a filter should do to the sample picture (the self test).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Expect {
    /// Some pixels change.
    Changes,
    /// Colours change, the transparency stays as it was.
    KeepsAlpha,
    /// Some pixels become (more) transparent, none less.
    Transparency,
    /// Every pixel ends opaque.
    Opaque,
    /// It draws on the transparent pixels around the shape.
    Outside,
    /// It changes the shape's colours and nothing around it.
    Inside,
}

/// The filters before these (their menu entries, their kind, their submenu).
pub const OLD: [(&str, FilterKind, Group); 25] = [
    ("Desenfoque gaussiano…", FilterKind::Gaussian, Group::Blur),
    ("Desenfoque de rectángulo…", FilterKind::BoxBlur, Group::Blur),
    ("Desenfoque de movimiento…", FilterKind::Motion, Group::Blur),
    ("Desenfoque radial…", FilterKind::Radial, Group::Blur),
    ("Enfocar…", FilterKind::Sharpen, Group::Sharpen),
    ("Máscara de enfoque…", FilterKind::Unsharp, Group::Sharpen),
    ("Paso alto…", FilterKind::HighPass, Group::Sharpen),
    ("Añadir ruido…", FilterKind::Noise, Group::Noise),
    ("Mediana…", FilterKind::Median, Group::Noise),
    ("Molinete…", FilterKind::Twirl, Group::Distort),
    ("Encoger…", FilterKind::Pinch, Group::Distort),
    ("Esferizar…", FilterKind::Spherize, Group::Distort),
    ("Rizo…", FilterKind::Ripple, Group::Distort),
    ("Onda…", FilterKind::Wave, Group::Distort),
    ("Desplazamiento…", FilterKind::Offset, Group::Distort),
    ("Relieve…", FilterKind::Emboss, Group::Stylize),
    ("Hallar bordes", FilterKind::Edges, Group::Stylize),
    ("Solarizar", FilterKind::Solarize, Group::Stylize),
    ("Pintura al óleo…", FilterKind::OilPaint, Group::Stylize),
    ("Mosaico…", FilterKind::Mosaic, Group::Pixelate),
    ("Semitono de color…", FilterKind::Halftone, Group::Pixelate),
    ("Nubes", FilterKind::Clouds, Group::Render),
    ("Viñeta…", FilterKind::Vignette, Group::Render),
    ("Máximo…", FilterKind::Maximum, Group::Other),
    ("Mínimo…", FilterKind::Minimum, Group::Other),
];

/// Every newer filter and layer style: its submenu, what it does to the sample picture, and its
/// settings to start with. `FilterKind::More(i)` is the i-th.
pub fn all() -> Vec<(Group, Expect, Filter)> {
    use crate::layerstyles::{BevelStyle, BevelTech, Contour, GlowTech, GradStyle, Motif, StrokePos};
    use Expect as E;
    use Filter as F;
    use Group as G;
    let (white, black) = (Rgba::WHITE, Rgba::BLACK);
    vec![
        (G::Blur, E::Changes, F::LensBlur { radius: 12.0, bloom: 40.0, threshold: 75.0 }),
        (G::Blur, E::Changes, F::SpinBlur { angle: 10.0, cx: 50.0, cy: 50.0 }),
        (G::Blur, E::Changes, F::SurfaceBlur { radius: 6.0, threshold: 20.0 }),
        (G::Blur, E::Changes, F::SmartBlur { radius: 4.0, threshold: 25.0, mode: SmartBlurMode::Normal }),
        (G::Blur, E::Changes, F::TiltShift { center: 55.0, focus: 15.0, transition: 25.0, radius: 12.0, angle: 0.0 }),
        (G::Blur, E::KeepsAlpha, F::Average(100.0)),
        (G::Sharpen, E::Changes, F::SmartSharpen { amount: 120.0, radius: 1.5, noise: 10.0 }),
        (G::Sharpen, E::Changes, F::MeanRemoval(100.0)),
        (G::Sharpen, E::Changes, F::SharpenEdges { amount: 120.0, radius: 1.5, threshold: 8.0 }),
        (G::Noise, E::Changes, F::ReduceNoise { strength: 5.0, details: 40.0, color: 50.0 }),
        (G::Noise, E::Changes, F::DustScratches { radius: 2, threshold: 12.0 }),
        (G::Noise, E::KeepsAlpha, F::GaussianNoise { amount: 12.0, mono: true }),
        (G::Noise, E::Changes, F::RandomPick { amount: 50.0, repeat: 1 }),
        (G::Distort, E::Changes, F::Polar(PolarMode::ToPolar)),
        (G::Distort, E::Changes, F::Glass { distortion: 6.0, scale: 100.0, texture: GlassTexture::Frost }),
        (G::Distort, E::Changes, F::Turbulence { amount: 12.0, scale: 40.0, detail: 3 }),
        (G::Distort, E::Changes, F::LensDistort(30.0)),
        (G::Distort, E::Changes, F::OceanRipple { size: 8.0, magnitude: 6.0 }),
        (G::Distort, E::Changes, F::ZigZag { amplitude: 8.0, wavelength: 30.0, damping: 50.0 }),
        (G::Distort, E::Changes, F::Tiles { count: 8, offset: 12.0, fill: TilesFill::Background }),
        (G::Distort, E::Changes, F::Kaleidoscope { segments: 6, angle: 0.0 }),
        (G::Distort, E::Changes, F::ChromaticAberration { amount: 4.0, radial: true }),
        (G::Stylize, E::Changes, F::EmbossAngle { angle: 135.0, height: 2.0, amount: 150.0, color: false }),
        (G::Stylize, E::Changes, F::Edges { method: EdgeMethod::Sobel, amount: 300.0, invert: false }),
        (G::Stylize, E::Changes, F::TraceContour { level: 128.0, upper: true }),
        (G::Stylize, E::Changes, F::Wind { kind: WindKind::Wind, from_left: true, strength: 50.0 }),
        (G::Stylize, E::Changes, F::Diffuse { mode: DiffuseMode::Normal, radius: 2.0 }),
        (G::Stylize, E::Changes, F::Extrude { kind: ExtrudeKind::Blocks, size: 30.0, depth: 30.0 }),
        (G::Stylize, E::Changes, F::GlowingEdges { width: 2.0, brightness: 6.0, smooth: 5.0 }),
        (G::Pixelate, E::Changes, F::Crystallize(18.0)),
        (G::Pixelate, E::Changes, F::Pointillize { cell: 10.0, bg: white }),
        (G::Pixelate, E::Changes, F::Fragment(4.0)),
        (G::Pixelate, E::Changes, F::MosaicTiles { tile: 16.0, grout: 2.0, light: 40.0 }),
        (G::Pixelate, E::Changes, F::StainedGlass { cell: 24.0, border: 3.0, light: 30.0 }),
        (G::Artistic, E::Changes, F::Watercolor { brush: 4.0, shadow: 50.0, texture: 40.0 }),
        (G::Artistic, E::Changes, F::ColoredPencil { width: 4.0, pressure: 60.0, paper: 70.0 }),
        (G::Artistic, E::Changes, F::PencilSketch { radius: 8.0, contrast: 100.0, color: false }),
        (G::Artistic, E::Changes, F::InkComic { levels: 5, ink: 2.0, edges: 50.0 }),
        (G::Artistic, E::Changes, F::Pastel { length: 8.0, detail: 50.0, texture: 50.0 }),
        (G::Artistic, E::Changes, F::HalftoneGrid { size: 8.0, angle: 45.0, kind: HalftoneKind::Dots, color: false }),
        (G::Artistic, E::Changes, F::Engrave { height: 6.0, angle: 0.0, color: false }),
        (G::Artistic, E::Changes, F::Charcoal { thickness: 2.0, detail: 50.0, balance: 50.0 }),
        (G::Artistic, E::Changes, F::Raindrops { size: 30.0, count: 40.0, fisheye: 50.0 }),
        (G::Color, E::Transparency, F::ColorToAlpha { color: white, transparency: 0.0, opacity: 100.0 }),
        (G::Color, E::KeepsAlpha, F::MaxChannel(100.0)),
        (G::Color, E::KeepsAlpha, F::MinChannel(100.0)),
        (G::Color, E::KeepsAlpha, F::Normalize(100.0)),
        (G::Color, E::KeepsAlpha, F::IndexedColors { colors: 16, dither: Dither::FloydSteinberg }),
        (G::Color, E::KeepsAlpha, F::Sepia(100.0)),
        (G::Color, E::KeepsAlpha, F::SplitTone { shadows: Rgba::hex(0x1F4E8C), highlights: Rgba::hex(0xF2B25C), balance: 0.0, amount: 70.0 }),
        (G::Color, E::KeepsAlpha, F::SwapChannels(ChannelOrder::Bgr)),
        (G::Color, E::KeepsAlpha, F::ToneSeparation { tones: 4, smooth: 2.0 }),
        (G::Map, E::KeepsAlpha, F::NormalMap { strength: 4.0, blur: 1.0, invert_y: false }),
        (G::Map, E::Changes, F::Seamless(25.0)),
        (G::Map, E::KeepsAlpha, F::AmbientOcclusion { radius: 12.0, strength: 100.0, only_map: false }),
        (G::Render, E::KeepsAlpha, F::DifferenceClouds { scale: 100.0, seed: 1 }),
        (G::Render, E::Opaque, F::FractalNoise { scale: 120.0, detail: 6, turbulent: false, seed: 1 }),
        (G::Render, E::Opaque, F::Fibers { variance: 16.0, strength: 4.0, seed: 1 }),
        (G::Render, E::Opaque, F::Checkerboard(32.0)),
        (G::Render, E::Changes, F::Grid { spacing: 32.0, width: 1.0 }),
        (G::Render, E::KeepsAlpha, F::LensFlare { cx: 30.0, cy: 30.0, brightness: 100.0 }),
        (G::Render, E::KeepsAlpha, F::LightRays { cx: 50.0, cy: 30.0, length: 50.0, strength: 80.0, threshold: 70.0 }),
        (G::Render, E::KeepsAlpha, F::Lighting { angle: 120.0, altitude: 45.0, relief: 30.0, intensity: 100.0, ambient: 30.0 }),
        (G::Styles, E::Outside, F::DropShadow { color: black, blend: Blend::Multiply, opacity: 75.0, angle: 120.0, distance: 10.0, spread: 0.0, size: 12.0 }),
        (G::Styles, E::Inside, F::InnerShadow { color: black, blend: Blend::Multiply, opacity: 75.0, angle: 120.0, distance: 6.0, choke: 0.0, size: 10.0 }),
        (G::Styles, E::Outside, F::OuterGlow { color: Rgba::hex(0xFFE9A0), color2: Rgba::hex(0xFF7A00), gradient: false, blend: Blend::Screen, opacity: 75.0, spread: 0.0, size: 18.0, tech: GlowTech::Soft }),
        (G::Styles, E::Inside, F::InnerGlow { color: Rgba::hex(0xFFE9A0), color2: Rgba::hex(0xFF7A00), gradient: false, blend: Blend::Screen, opacity: 75.0, choke: 0.0, size: 14.0, tech: GlowTech::Soft, center: false }),
        (
            G::Styles,
            E::Inside,
            F::BevelEmboss { style: BevelStyle::Inner, tech: BevelTech::Smooth, depth: 100.0, down: false, size: 12.0, soften: 0.0, angle: 120.0, altitude: 30.0, contour: Contour::Linear, hi_color: white, hi_blend: Blend::Screen, hi_opacity: 75.0, sh_color: black, sh_blend: Blend::Multiply, sh_opacity: 75.0 },
        ),
        (G::Styles, E::Inside, F::Satin { color: black, blend: Blend::Multiply, opacity: 50.0, angle: 19.0, distance: 11.0, size: 14.0, invert: true }),
        (G::Styles, E::Inside, F::ColorOverlay { color: Rgba::hex(0xE0453A), blend: Blend::Normal, opacity: 100.0 }),
        (G::Styles, E::Inside, F::GradientOverlay { color: Rgba::hex(0xFF9F0A), color2: Rgba::hex(0x7A3FE0), style: GradStyle::Linear, angle: 90.0, scale: 100.0, invert: false, blend: Blend::Normal, opacity: 100.0 }),
        (G::Styles, E::Inside, F::PatternOverlay { motif: Motif::Dots, scale: 100.0, color: Rgba::hex(0x1D1D1F), color2: white, blend: Blend::Multiply, opacity: 100.0 }),
        (G::Styles, E::Outside, F::Stroke { size: 4.0, position: StrokePos::Outside, color: black, blend: Blend::Normal, opacity: 100.0 }),
    ]
}

/// The settings `FilterKind::More(i)` starts with.
pub fn make(i: u16) -> Filter {
    all().get(i as usize).map(|e| e.2).unwrap_or(Filter::GaussianBlur(6.0))
}

/// Whether `f` is a layer style (it works on the picture's shape).
pub fn is_style(f: Filter) -> bool {
    matches!(
        f,
        Filter::DropShadow { .. } | Filter::InnerShadow { .. } | Filter::OuterGlow { .. } | Filter::InnerGlow { .. } | Filter::BevelEmboss { .. } | Filter::Satin { .. } | Filter::ColorOverlay { .. } | Filter::GradientOverlay { .. } | Filter::PatternOverlay { .. } | Filter::Stroke { .. }
    )
}

/// A name to sort and look up by: small letters without accents, only letters, digits and
/// spaces.
fn fold(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'ä' | 'â' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            'ñ' => 'n',
            c => c,
        })
        .filter(|c| c.is_alphanumeric() || *c == ' ')
        .collect()
}

/// The Filtro menu's submenus (after «Último filtro»): in each, the filters before these and the
/// new ones in alphabetical order; then «Estilos de capa» in the usual order of layer styles.
pub fn menu_items() -> Vec<MItem> {
    use crate::menus::{a, sub, Action};
    let new = all();
    let mut out = vec![];
    for g in Group::MENU {
        let mut items: Vec<(String, Action)> = OLD.iter().filter(|o| o.2 == g).map(|(label, k, _)| (label.to_string(), Action::Filter(*k))).collect();
        items.extend(new.iter().enumerate().filter(|(_, e)| e.0 == g).map(|(i, e)| (format!("{}…", e.2.name()), Action::Filter(FilterKind::More(i as u16)))));
        if g == Group::Styles {
            out.push(crate::menus::S());
        } else {
            items.sort_by_key(|(label, _)| fold(label));
        }
        out.push(sub(g.title(), items.into_iter().map(|(label, act)| a(&label, act, None)).collect()));
    }
    out
}

/// Applies one of the newer filters or a layer style (`orig`: the picture before it; `fg` and
/// `bg` the current colours, which the render filters paint with).
pub fn apply(pm: &mut Pixmap, orig: &Pixmap, f: Filter, fg: Rgba, bg: Rgba) {
    use crate::filters_fx as fx;
    match f {
        Filter::LensBlur { radius, bloom, threshold } => fx::lens_blur(pm, orig, radius, bloom, threshold),
        Filter::SpinBlur { angle, cx, cy } => fx::spin_blur(pm, orig, angle, cx, cy),
        Filter::SurfaceBlur { radius, threshold } => fx::surface_blur(pm, orig, radius, threshold),
        Filter::SmartBlur { radius, threshold, mode } => fx::smart_blur(pm, orig, radius, threshold, mode),
        Filter::TiltShift { center, focus, transition, radius, angle } => fx::tilt_shift(pm, orig, center, focus, transition, radius, angle),
        Filter::Average(a) => fx::average(pm, a),
        Filter::SmartSharpen { amount, radius, noise } => fx::smart_sharpen(pm, orig, amount, radius, noise),
        Filter::MeanRemoval(a) => fx::mean_removal(pm, orig, a),
        Filter::SharpenEdges { amount, radius, threshold } => fx::sharpen_edges(pm, orig, amount, radius, threshold),
        Filter::ReduceNoise { strength, details, color } => fx::reduce_noise(pm, orig, strength, details, color),
        Filter::DustScratches { radius, threshold } => fx::dust_scratches(pm, orig, radius, threshold),
        Filter::GaussianNoise { amount, mono } => fx::gaussian_noise(pm, amount, mono),
        Filter::RandomPick { amount, repeat } => fx::random_pick(pm, amount, repeat),
        Filter::Polar(mode) => fx::polar(pm, orig, mode),
        Filter::Glass { distortion, scale, texture } => fx::glass(pm, orig, distortion, scale, texture),
        Filter::Turbulence { amount, scale, detail } => fx::turbulence(pm, orig, amount, scale, detail),
        Filter::LensDistort(a) => fx::lens_distort(pm, orig, a),
        Filter::OceanRipple { size, magnitude } => fx::ocean_ripple(pm, orig, size, magnitude),
        Filter::ZigZag { amplitude, wavelength, damping } => fx::zigzag(pm, orig, amplitude, wavelength, damping),
        Filter::Tiles { count, offset, fill } => fx::tiles(pm, orig, count, offset, fill, bg),
        Filter::Kaleidoscope { segments, angle } => fx::kaleidoscope(pm, orig, segments, angle),
        Filter::ChromaticAberration { amount, radial } => fx::chromatic(pm, orig, amount, radial),
        Filter::EmbossAngle { angle, height, amount, color } => fx::emboss_angle(pm, orig, angle, height, amount, color),
        Filter::Edges { method, amount, invert } => fx::edges(pm, orig, method, amount, invert),
        Filter::TraceContour { level, upper } => fx::trace_contour(pm, orig, level, upper),
        Filter::Wind { kind, from_left, strength } => fx::wind(pm, orig, kind, from_left, strength),
        Filter::Diffuse { mode, radius } => fx::diffuse(pm, orig, mode, radius),
        Filter::Extrude { kind, size, depth } => fx::extrude(pm, orig, kind, size, depth),
        Filter::GlowingEdges { width, brightness, smooth } => fx::glowing_edges(pm, orig, width, brightness, smooth),
        Filter::Crystallize(c) => fx::crystallize(pm, orig, c),
        Filter::Pointillize { cell, bg: back } => fx::pointillize(pm, orig, cell, back),
        Filter::Fragment(d) => fx::fragment(pm, orig, d),
        Filter::MosaicTiles { tile, grout, light } => fx::mosaic_tiles(pm, orig, tile, grout, light),
        Filter::StainedGlass { cell, border, light } => fx::stained_glass(pm, orig, cell, border, light),
        Filter::Watercolor { brush, shadow, texture } => fx::watercolor(pm, orig, brush, shadow, texture),
        Filter::ColoredPencil { width, pressure, paper } => fx::colored_pencil(pm, orig, width, pressure, paper),
        Filter::PencilSketch { radius, contrast, color } => fx::pencil_sketch(pm, orig, radius, contrast, color),
        Filter::InkComic { levels, ink, edges } => fx::ink_comic(pm, orig, levels, ink, edges),
        Filter::Pastel { length, detail, texture } => fx::pastel(pm, orig, length, detail, texture),
        Filter::HalftoneGrid { size, angle, kind, color } => fx::halftone_grid(pm, orig, size, angle, kind, color),
        Filter::Engrave { height, angle, color } => fx::engrave(pm, orig, height, angle, color),
        Filter::Charcoal { thickness, detail, balance } => fx::charcoal(pm, orig, thickness, detail, balance),
        Filter::Raindrops { size, count, fisheye } => fx::raindrops(pm, orig, size, count, fisheye),
        Filter::ColorToAlpha { color, transparency, opacity } => fx::color_to_alpha(pm, color, transparency, opacity),
        Filter::MaxChannel(a) => fx::extreme_channel(pm, true, a),
        Filter::MinChannel(a) => fx::extreme_channel(pm, false, a),
        Filter::Normalize(a) => fx::normalize(pm, a),
        Filter::IndexedColors { colors, dither } => fx::indexed_colors(pm, colors, dither),
        Filter::Sepia(a) => fx::sepia(pm, a),
        Filter::SplitTone { shadows, highlights, balance, amount } => fx::split_tone(pm, shadows, highlights, balance, amount),
        Filter::SwapChannels(o) => fx::swap_channels(pm, o),
        Filter::ToneSeparation { tones, smooth } => fx::tone_separation(pm, orig, tones, smooth),
        Filter::NormalMap { strength, blur, invert_y } => fx::normal_map(pm, orig, strength, blur, invert_y),
        Filter::Seamless(m) => fx::seamless(pm, orig, m),
        Filter::AmbientOcclusion { radius, strength, only_map } => fx::ambient_occlusion(pm, orig, radius, strength, only_map),
        Filter::DifferenceClouds { scale, seed } => fx::difference_clouds(pm, scale, seed, fg, bg),
        Filter::FractalNoise { scale, detail, turbulent, seed } => fx::fractal_noise(pm, scale, detail, turbulent, seed, fg, bg),
        Filter::Fibers { variance, strength, seed } => fx::fibers(pm, variance, strength, seed, fg, bg),
        Filter::Checkerboard(s) => fx::checkerboard(pm, s, fg, bg),
        Filter::Grid { spacing, width } => fx::grid(pm, spacing, width, fg),
        Filter::LensFlare { cx, cy, brightness } => fx::lens_flare(pm, cx, cy, brightness),
        Filter::LightRays { cx, cy, length, strength, threshold } => fx::light_rays(pm, orig, cx, cy, length, strength, threshold),
        Filter::Lighting { angle, altitude, relief, intensity, ambient } => fx::lighting(pm, orig, angle, altitude, relief, intensity, ambient),
        _ => crate::layerstyles::apply(pm, orig, f),
    }
}

// ---------------------------------------------------------------------------------------------
// The settings in the filter window

/// A slider with its value (to a tenth).
pub(crate) fn sl(ui: &mut egui::Ui, label: &str, v: &mut f32, r: RangeInclusive<f32>, suffix: &str) -> bool {
    crate::theme::slider(ui, label, v, r, suffix).changed()
}

/// A slider of whole numbers (pixels, degrees, levels).
fn int(ui: &mut egui::Ui, label: &str, v: &mut f32, r: RangeInclusive<f32>, suffix: &str) -> bool {
    crate::theme::pslider(ui, label, v, r, suffix, 0, false).changed()
}

/// `int` with a pop-up help.
fn int_tip(ui: &mut egui::Ui, label: &str, v: &mut f32, r: RangeInclusive<f32>, suffix: &str, tip: &str) -> bool {
    crate::theme::pslider(ui, label, v, r, suffix, 0, false).tip(tip).changed()
}

/// A slider of a percentage (whole numbers).
pub(crate) fn pct(ui: &mut egui::Ui, label: &str, v: &mut f32, r: RangeInclusive<f32>) -> bool {
    crate::theme::pslider(ui, label, v, r, " %", 0, false).changed()
}

fn pct_tip(ui: &mut egui::Ui, label: &str, v: &mut f32, r: RangeInclusive<f32>, tip: &str) -> bool {
    crate::theme::pslider(ui, label, v, r, " %", 0, false).tip(tip).changed()
}

/// A slider of a count.
fn count(ui: &mut egui::Ui, label: &str, v: &mut u32, r: RangeInclusive<u32>, suffix: &str) -> bool {
    crate::theme::pslider(ui, label, v, r, suffix, 0, false).changed()
}

fn count_tip(ui: &mut egui::Ui, label: &str, v: &mut u32, r: RangeInclusive<u32>, suffix: &str, tip: &str) -> bool {
    crate::theme::pslider(ui, label, v, r, suffix, 0, false).tip(tip).changed()
}

/// The app's checkbox.
pub(crate) fn check(ui: &mut egui::Ui, v: &mut bool, label: &str) -> bool {
    crate::theme::checkbox(ui, v, RichText::new(label).size(12.0)).changed()
}

fn check_tip(ui: &mut egui::Ui, v: &mut bool, label: &str, tip: &str) -> bool {
    crate::theme::checkbox(ui, v, RichText::new(label).size(12.0)).tip(tip).changed()
}

/// One of a few choices: side by side (three short ones at most), else a list.
pub(crate) fn choice<T: Copy + PartialEq>(ui: &mut egui::Ui, label: &str, v: &mut T, opts: &[(T, &str)]) -> bool {
    let pal = crate::theme::Pal::new(ui.visuals().dark_mode);
    let w = ui.available_width();
    let mut changed = false;
    if opts.len() <= 3 && opts.iter().all(|o| o.1.chars().count() <= 12) {
        ui.label(RichText::new(label).size(12.0));
        changed = crate::theme::segmented(ui, &pal, v, opts, w);
    } else {
        ui.horizontal(|ui| {
            ui.label(RichText::new(label).size(12.0));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let shown = opts.iter().find(|o| o.0 == *v).map(|o| o.1).unwrap_or("");
                crate::theme::combo(("fx-choice", label)).width((w * 0.58).clamp(110.0, 230.0)).wrap_mode(egui::TextWrapMode::Truncate).selected_text(shown).show_ui(ui, |ui| {
                    for (val, name) in opts {
                        if ui.selectable_value(v, *val, *name).changed() {
                            changed = true;
                        }
                    }
                });
            });
        });
    }
    changed
}

/// A colour: its chip at the right of its name; a click shows its sliders below it (the
/// windows of filters cover the Color palette).
pub(crate) fn color_row(ui: &mut egui::Ui, label: &str, c: &mut Rgba) -> bool {
    let key = egui::Id::unique("fx-color-open");
    let me = ui.scope_id().with(("fx-color", label));
    let open = ui.data(|d| d.get_temp::<egui::Id>(key)) == Some(me);
    let pal = crate::theme::Pal::new(ui.visuals().dark_mode);
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).size(12.0));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let (r, resp) = ui.allocate_exact_size(egui::vec2(44.0, 20.0), egui::Sense::click());
            crate::theme::paint_chip(ui.painter(), r, &crate::model::Paint::Solid(*c), 4.0);
            ui.painter().rect_stroke(r, 4.0, egui::Stroke::new(1.0, pal.line), egui::StrokeKind::Inside);
            if open {
                ui.painter().rect_stroke(r.expand(2.0), 5.0, egui::Stroke::new(2.0, pal.accent), egui::StrokeKind::Outside);
            }
            if resp.tip(if open { "Clic: ocultar el color" } else { "Clic: cambiar este color" }).clicked() {
                ui.data_mut(|d| {
                    if open {
                        d.remove::<egui::Id>(key);
                    } else {
                        d.insert_temp(key, me);
                    }
                });
            }
        });
    });
    if open {
        if let Some(n) = crate::colorui::sliders(ui, &pal, *c, crate::colorui::ColorModel::Rgb) {
            *c = n;
            changed = true;
        }
        ui.add_space(4.0);
    }
    changed
}

/// A blend mode, from a list.
pub(crate) fn blend_row(ui: &mut egui::Ui, label: &str, b: &mut Blend) -> bool {
    let opts: Vec<(Blend, &str)> = Blend::ALL.iter().map(|m| (*m, m.name())).collect();
    choice(ui, label, b, &opts)
}

/// The settings of a newer filter or a layer style (`filter_editor` in src/dialogs.rs calls it),
/// scrolling when the window is shorter than they are; true when one changed.
pub fn editor(ui: &mut egui::Ui, f: &mut Filter) -> bool {
    let max_h = (ui.ctx().content_rect().height() - 250.0).max(160.0);
    egui::ScrollArea::vertical().id_salt("fx-settings").max_height(max_h).auto_shrink([false, true]).show(ui, |ui| editor_body(ui, f)).inner
}

fn editor_body(ui: &mut egui::Ui, f: &mut Filter) -> bool {
    use Filter as F;
    let mut c = false;
    let center = |ui: &mut egui::Ui, cx: &mut f32, cy: &mut f32| pct(ui, "Centro horizontal", cx, 0.0..=100.0) | pct(ui, "Centro vertical", cy, 0.0..=100.0);
    let variation = |ui: &mut egui::Ui, seed: &mut u32| count_tip(ui, "Variación", seed, 1..=99, "", "Otra disposición al azar");
    let colors_tip = "Con los colores de primer plano y de fondo";
    match f {
        // Desenfocar
        F::LensBlur { radius, bloom, threshold } => {
            c |= int(ui, "Radio", radius, 1.0..=100.0, " px");
            c |= pct_tip(ui, "Brillo de las luces", bloom, 0.0..=100.0, "Cuánto se abren las luces en discos brillantes");
            c |= pct_tip(ui, "Umbral de las luces", threshold, 0.0..=100.0, "Desde qué claridad un punto cuenta como luz");
        }
        F::SpinBlur { angle, cx, cy } => {
            c |= int(ui, "Ángulo", angle, 1.0..=180.0, "°");
            c |= center(ui, cx, cy);
        }
        F::SurfaceBlur { radius, threshold } => {
            c |= int(ui, "Radio", radius, 1.0..=60.0, " px");
            c |= int_tip(ui, "Umbral", threshold, 2.0..=255.0, " niveles", "Cuánto pueden diferir los colores que se mezclan:\nlos bordes más marcados se conservan");
        }
        F::SmartBlur { radius, threshold, mode } => {
            c |= sl(ui, "Radio", radius, 0.5..=100.0, " px");
            c |= int_tip(ui, "Umbral", threshold, 1.0..=255.0, " niveles", "Desde qué contraste algo cuenta como borde (no se desenfoca)");
            c |= choice(ui, "Modo", mode, &[(SmartBlurMode::Normal, "Normal"), (SmartBlurMode::EdgesOnly, "Solo bordes"), (SmartBlurMode::Overlay, "Superponer")]);
        }
        F::TiltShift { center: mid, focus, transition, radius, angle } => {
            c |= pct_tip(ui, "Posición", mid, 0.0..=100.0, "Dónde está la franja nítida, de arriba abajo");
            c |= pct(ui, "Franja nítida", focus, 0.0..=100.0);
            c |= pct(ui, "Transición", transition, 1.0..=100.0);
            c |= int(ui, "Desenfoque", radius, 1.0..=100.0, " px");
            c |= int(ui, "Ángulo", angle, -90.0..=90.0, "°");
        }
        F::Average(a) => c |= pct(ui, "Cantidad", a, 0.0..=100.0),
        // Enfocar
        F::SmartSharpen { amount, radius, noise } => {
            c |= pct(ui, "Cantidad", amount, 1.0..=500.0);
            c |= sl(ui, "Radio", radius, 0.3..=64.0, " px");
            c |= pct_tip(ui, "Reducir ruido", noise, 0.0..=100.0, "Deja sin enfocar las diferencias más débiles (el grano)");
        }
        F::MeanRemoval(a) => c |= pct(ui, "Cantidad", a, 1.0..=200.0),
        F::SharpenEdges { amount, radius, threshold } => {
            c |= pct(ui, "Cantidad", amount, 1.0..=500.0);
            c |= sl(ui, "Radio", radius, 0.3..=20.0, " px");
            c |= int_tip(ui, "Umbral", threshold, 0.0..=128.0, " niveles", "Solo se enfoca donde el contraste pasa de este nivel");
        }
        // Ruido
        F::ReduceNoise { strength, details, color } => {
            c |= sl(ui, "Intensidad", strength, 0.0..=10.0, "");
            c |= pct(ui, "Conservar detalles", details, 0.0..=100.0);
            c |= pct_tip(ui, "Reducir ruido de color", color, 0.0..=100.0, "Quita las manchas de color sin tocar la claridad");
        }
        F::DustScratches { radius, threshold } => {
            c |= count(ui, "Radio", radius, 1..=8, " px");
            c |= int_tip(ui, "Umbral", threshold, 0.0..=255.0, " niveles", "Solo cambian las motas que difieren de su entorno más que esto");
        }
        F::GaussianNoise { amount, mono } => {
            c |= pct(ui, "Cantidad", amount, 0.0..=100.0);
            c |= check(ui, mono, "Monocromático");
        }
        F::RandomPick { amount, repeat } => {
            c |= pct_tip(ui, "Aleatoriedad", amount, 1.0..=100.0, "Qué parte de los píxeles toma el lugar de un vecino");
            c |= count(ui, "Repetir", repeat, 1..=10, " veces");
        }
        // Distorsionar
        F::Polar(mode) => c |= choice(ui, "Conversión", mode, &[(PolarMode::ToPolar, "Rectangular a polar"), (PolarMode::ToRect, "Polar a rectangular")]),
        F::Glass { distortion, scale, texture } => {
            c |= sl(ui, "Distorsión", distortion, 0.0..=20.0, "");
            c |= pct(ui, "Escala", scale, 20.0..=300.0);
            c |= choice(ui, "Textura", texture, &[(GlassTexture::Frost, "Escarcha"), (GlassTexture::Blocks, "Bloques"), (GlassTexture::Lenses, "Lentes"), (GlassTexture::Waves, "Ondas")]);
        }
        F::Turbulence { amount, scale, detail } => {
            c |= int(ui, "Cantidad", amount, 0.0..=100.0, " px");
            c |= int(ui, "Escala", scale, 2.0..=400.0, " px");
            c |= count(ui, "Detalle", detail, 1..=8, "");
        }
        F::LensDistort(a) => c |= pct_tip(ui, "Cantidad", a, -100.0..=100.0, "Positiva: el centro se abomba (barril)\nNegativa: se hunde (cojín)"),
        F::OceanRipple { size, magnitude } => {
            c |= int(ui, "Tamaño", size, 1.0..=40.0, "");
            c |= int(ui, "Intensidad", magnitude, 0.0..=20.0, "");
        }
        F::ZigZag { amplitude, wavelength, damping } => {
            c |= int(ui, "Amplitud", amplitude, 0.0..=100.0, " px");
            c |= int(ui, "Longitud de onda", wavelength, 2.0..=300.0, " px");
            c |= pct_tip(ui, "Atenuación", damping, 0.0..=100.0, "Cuánto se debilitan las ondas hacia los bordes");
        }
        F::Tiles { count: n, offset, fill } => {
            c |= count(ui, "Azulejos por fila", n, 2..=100, "");
            c |= pct_tip(ui, "Desplazamiento máximo", offset, 0.0..=100.0, "Cuánto se mueve cada azulejo, en parte de su tamaño");
            c |= choice(ui, "Entre los azulejos", fill, &[(TilesFill::Background, "Fondo"), (TilesFill::Transparent, "Transparente"), (TilesFill::Inverse, "Invertida")]);
        }
        F::Kaleidoscope { segments, angle } => {
            c |= count(ui, "Segmentos", segments, 2..=48, "");
            c |= int(ui, "Ángulo", angle, -180.0..=180.0, "°");
        }
        F::ChromaticAberration { amount, radial } => {
            c |= sl(ui, "Desplazamiento", amount, 0.0..=40.0, " px");
            c |= choice(ui, "Dirección", radial, &[(true, "Radial"), (false, "Horizontal")]);
        }
        // Estilizar
        F::EmbossAngle { angle, height, amount, color } => {
            c |= int(ui, "Ángulo", angle, -180.0..=180.0, "°");
            c |= sl(ui, "Altura", height, 1.0..=10.0, " px");
            c |= pct(ui, "Cantidad", amount, 1.0..=500.0);
            c |= check(ui, color, "Conservar los colores");
        }
        F::Edges { method, amount, invert } => {
            c |= choice(ui, "Método", method, &[(EdgeMethod::Sobel, "Sobel"), (EdgeMethod::Prewitt, "Prewitt"), (EdgeMethod::Scharr, "Scharr"), (EdgeMethod::Roberts, "Roberts"), (EdgeMethod::Laplace, "Laplace")]);
            c |= pct(ui, "Cantidad", amount, 10.0..=500.0);
            c |= check_tip(ui, invert, "Invertir", "Bordes oscuros sobre blanco");
        }
        F::TraceContour { level, upper } => {
            c |= int_tip(ui, "Nivel", level, 0.0..=255.0, "", "La claridad por la que pasan las líneas");
            c |= choice(ui, "Borde", upper, &[(true, "Superior"), (false, "Inferior")]);
        }
        F::Wind { kind, from_left, strength } => {
            c |= choice(ui, "Método", kind, &[(WindKind::Wind, "Viento"), (WindKind::Blast, "Ráfaga"), (WindKind::Stagger, "Escalonado")]);
            c |= choice(ui, "Desde", from_left, &[(true, "Izquierda"), (false, "Derecha")]);
            c |= pct(ui, "Intensidad", strength, 0.0..=100.0);
        }
        F::Diffuse { mode, radius } => {
            c |= choice(ui, "Modo", mode, &[(DiffuseMode::Normal, "Normal"), (DiffuseMode::Darken, "Solo oscurecer"), (DiffuseMode::Lighten, "Solo aclarar"), (DiffuseMode::Anisotropic, "Anisotrópico")]);
            c |= sl(ui, "Radio", radius, 1.0..=20.0, " px");
        }
        F::Extrude { kind, size, depth } => {
            c |= choice(ui, "Tipo", kind, &[(ExtrudeKind::Blocks, "Bloques"), (ExtrudeKind::Pyramids, "Pirámides")]);
            c |= int(ui, "Tamaño", size, 2.0..=255.0, " px");
            c |= int(ui, "Profundidad", depth, 1.0..=255.0, " px");
        }
        F::GlowingEdges { width, brightness, smooth } => {
            c |= int(ui, "Anchura", width, 1.0..=14.0, " px");
            c |= int(ui, "Brillo", brightness, 0.0..=20.0, "");
            c |= int(ui, "Suavizado", smooth, 1.0..=15.0, "");
        }
        // Pixelizar
        F::Crystallize(cell) => c |= int(ui, "Tamaño de celda", cell, 3.0..=300.0, " px"),
        F::Pointillize { cell, bg } => {
            c |= int(ui, "Tamaño de celda", cell, 3.0..=300.0, " px");
            c |= color_row(ui, "Fondo", bg);
        }
        F::Fragment(d) => c |= sl(ui, "Distancia", d, 1.0..=50.0, " px"),
        F::MosaicTiles { tile, grout, light } => {
            c |= int(ui, "Tamaño del azulejo", tile, 4.0..=100.0, " px");
            c |= sl(ui, "Junta", grout, 1.0..=15.0, " px");
            c |= pct(ui, "Claridad de la junta", light, 0.0..=100.0);
        }
        F::StainedGlass { cell, border, light } => {
            c |= int(ui, "Tamaño de celda", cell, 5.0..=200.0, " px");
            c |= sl(ui, "Grosor del plomo", border, 1.0..=20.0, " px");
            c |= pct(ui, "Luz", light, 0.0..=100.0);
        }
        // Artístico
        F::Watercolor { brush, shadow, texture } => {
            c |= int(ui, "Pincel", brush, 1.0..=20.0, " px");
            c |= pct_tip(ui, "Bordes", shadow, 0.0..=100.0, "Cuánto pigmento se acumula en el borde de cada mancha");
            c |= pct(ui, "Textura", texture, 0.0..=100.0);
        }
        F::ColoredPencil { width, pressure, paper } => {
            c |= sl(ui, "Grosor del lápiz", width, 1.0..=10.0, " px");
            c |= pct(ui, "Presión", pressure, 0.0..=100.0);
            c |= pct(ui, "Claridad del papel", paper, 0.0..=100.0);
        }
        F::PencilSketch { radius, contrast, color } => {
            c |= int(ui, "Grosor del trazo", radius, 1.0..=50.0, " px");
            c |= pct(ui, "Contraste", contrast, 0.0..=200.0);
            c |= check(ui, color, "Con color");
        }
        F::InkComic { levels, ink, edges } => {
            c |= count(ui, "Tonos", levels, 2..=16, "");
            c |= sl(ui, "Grosor de la tinta", ink, 0.5..=6.0, " px");
            c |= pct_tip(ui, "Detalle de la tinta", edges, 0.0..=100.0, "Más alto: también se entintan los bordes suaves");
        }
        F::Pastel { length, detail, texture } => {
            c |= int(ui, "Longitud del trazo", length, 2.0..=40.0, " px");
            c |= pct(ui, "Detalle", detail, 0.0..=100.0);
            c |= pct(ui, "Textura", texture, 0.0..=100.0);
        }
        F::HalftoneGrid { size, angle, kind, color } => {
            c |= int(ui, "Tamaño", size, 3.0..=60.0, " px");
            c |= int(ui, "Ángulo", angle, -90.0..=90.0, "°");
            c |= choice(ui, "Forma", kind, &[(HalftoneKind::Dots, "Puntos"), (HalftoneKind::Lines, "Líneas"), (HalftoneKind::Circles, "Círculos")]);
            c |= check(ui, color, "Con color");
        }
        F::Engrave { height, angle, color } => {
            c |= int(ui, "Separación de líneas", height, 2.0..=30.0, " px");
            c |= int(ui, "Ángulo", angle, -90.0..=90.0, "°");
            c |= check(ui, color, "Con color");
        }
        F::Charcoal { thickness, detail, balance } => {
            c |= sl(ui, "Grosor", thickness, 1.0..=7.0, " px");
            c |= pct(ui, "Detalle", detail, 0.0..=100.0);
            c |= pct_tip(ui, "Equilibrio", balance, 0.0..=100.0, "Más alto: más zonas cubiertas de carbón");
        }
        F::Raindrops { size, count: n, fisheye } => {
            c |= int(ui, "Tamaño", size, 4.0..=100.0, " px");
            c |= pct(ui, "Cantidad", n, 1.0..=100.0);
            c |= pct_tip(ui, "Efecto lupa", fisheye, 0.0..=100.0, "Cuánto agranda cada gota lo que hay debajo");
        }
        // Color
        F::ColorToAlpha { color, transparency, opacity } => {
            c |= color_row(ui, "Color", color);
            c |= pct_tip(ui, "Umbral de transparencia", transparency, 0.0..=100.0, "Lo que se parece al color al menos tanto\nqueda del todo transparente");
            c |= pct_tip(ui, "Umbral de opacidad", opacity, 0.0..=100.0, "Lo que difiere del color al menos tanto\nqueda del todo opaco");
        }
        F::MaxChannel(a) | F::MinChannel(a) | F::Normalize(a) | F::Sepia(a) => c |= pct(ui, "Cantidad", a, 0.0..=100.0),
        F::IndexedColors { colors, dither } => {
            c |= count(ui, "Colores", colors, 2..=256, "");
            c |= choice(ui, "Tramado", dither, &[(Dither::Off, "Sin tramado"), (Dither::FloydSteinberg, "Floyd-Steinberg"), (Dither::Atkinson, "Atkinson"), (Dither::Ordered, "Ordenado")]);
        }
        F::SplitTone { shadows, highlights, balance, amount } => {
            c |= color_row(ui, "Sombras", shadows);
            c |= color_row(ui, "Luces", highlights);
            c |= int_tip(ui, "Equilibrio", balance, -100.0..=100.0, "", "Hacia dónde pasa de un color al otro");
            c |= pct(ui, "Cantidad", amount, 0.0..=100.0);
        }
        F::SwapChannels(order) => {
            c |= choice(
                ui,
                "Canales",
                order,
                &[
                    (ChannelOrder::Grb, "Rojo y verde intercambiados"),
                    (ChannelOrder::Bgr, "Rojo y azul intercambiados"),
                    (ChannelOrder::Rbg, "Verde y azul intercambiados"),
                    (ChannelOrder::Gbr, "Girados: verde, azul, rojo"),
                    (ChannelOrder::Brg, "Girados: azul, rojo, verde"),
                ],
            )
        }
        F::ToneSeparation { tones, smooth } => {
            c |= count(ui, "Tonos", tones, 2..=32, "");
            c |= sl(ui, "Suavizado", smooth, 0.0..=20.0, " px");
        }
        // Mapa
        F::NormalMap { strength, blur, invert_y } => {
            c |= sl(ui, "Intensidad", strength, 0.1..=20.0, "");
            c |= sl(ui, "Suavizado", blur, 0.0..=10.0, " px");
            c |= check_tip(ui, invert_y, "Invertir el eje vertical", "Para los programas 3D que leen el verde al revés");
        }
        F::Seamless(m) => c |= pct_tip(ui, "Anchura de la mezcla", m, 2.0..=50.0, "Qué parte de cada borde se funde con el opuesto"),
        F::AmbientOcclusion { radius, strength, only_map } => {
            c |= int(ui, "Radio", radius, 1.0..=100.0, " px");
            c |= pct(ui, "Intensidad", strength, 0.0..=200.0);
            c |= check_tip(ui, only_map, "Solo el mapa", "Las sombras en gris, sin la imagen");
        }
        // Interpretar
        F::DifferenceClouds { scale, seed } => {
            c |= pct_tip(ui, "Escala", scale, 10.0..=400.0, colors_tip);
            c |= variation(ui, seed);
        }
        F::FractalNoise { scale, detail, turbulent, seed } => {
            c |= int_tip(ui, "Escala", scale, 4.0..=800.0, " px", colors_tip);
            c |= count(ui, "Detalle", detail, 1..=10, "");
            c |= check(ui, turbulent, "Turbulento");
            c |= variation(ui, seed);
        }
        F::Fibers { variance, strength, seed } => {
            c |= int_tip(ui, "Varianza", variance, 1.0..=64.0, "", colors_tip);
            c |= int(ui, "Intensidad", strength, 1.0..=64.0, "");
            c |= variation(ui, seed);
        }
        F::Checkerboard(s) => c |= int_tip(ui, "Tamaño de casilla", s, 2.0..=400.0, " px", colors_tip),
        F::Grid { spacing, width } => {
            c |= int_tip(ui, "Separación", spacing, 4.0..=400.0, " px", "Líneas del color de primer plano");
            c |= sl(ui, "Grosor", width, 1.0..=20.0, " px");
        }
        F::LensFlare { cx, cy, brightness } => {
            c |= center(ui, cx, cy);
            c |= pct(ui, "Brillo", brightness, 10.0..=300.0);
        }
        F::LightRays { cx, cy, length, strength, threshold } => {
            c |= center(ui, cx, cy);
            c |= pct(ui, "Longitud", length, 1.0..=100.0);
            c |= pct(ui, "Intensidad", strength, 0.0..=200.0);
            c |= pct_tip(ui, "Umbral", threshold, 0.0..=100.0, "Solo lo más claro que esto echa rayos");
        }
        F::Lighting { angle, altitude, relief, intensity, ambient } => {
            c |= int(ui, "Ángulo", angle, -180.0..=180.0, "°");
            c |= int(ui, "Altitud", altitude, 5.0..=90.0, "°");
            c |= pct_tip(ui, "Relieve", relief, 0.0..=100.0, "La claridad de la imagen se lee como altura");
            c |= pct(ui, "Intensidad", intensity, 0.0..=200.0);
            c |= pct(ui, "Luz ambiente", ambient, 0.0..=100.0);
        }
        // Estilos de capa
        _ => c |= crate::layerstyles::editor(ui, f),
    }
    c
}

// ---------------------------------------------------------------------------------------------
// Self test

/// The self test's picture: a landscape in a rounded rectangle, transparent around it.
fn sample_shape(w: u32, h: u32) -> Pixmap {
    let (w, h) = (w.max(1), h.max(1));
    let mut pm = crate::raster::landscape(w, h, true);
    let (fw, fh) = (w as f32, h as f32);
    let r = (fw.min(fh) * 0.12).max(1.0);
    let (hx, hy) = ((fw * 0.32 - r).max(0.0), (fh * 0.32 - r).max(0.0));
    for (i, px) in pm.pixels_mut().iter_mut().enumerate() {
        let (x, y) = ((i as u32 % w) as f32 + 0.5, (i as u32 / w) as f32 + 0.5);
        let (qx, qy) = (((x - fw / 2.0).abs() - hx).max(0.0), ((y - fh / 2.0).abs() - hy).max(0.0));
        let k = (r + 0.5 - (qx * qx + qy * qy).sqrt()).clamp(0.0, 1.0);
        if k < 1.0 {
            let s = |v: u8| (v as f32 * k).round() as u8;
            *px = tiny_skia::PremultipliedColorU8::from_rgba(s(px.red()), s(px.green()), s(px.blue()), s(px.alpha())).unwrap_or(tiny_skia::PremultipliedColorU8::TRANSPARENT);
        }
    }
    pm
}

/// `f` on a copy of `pm` (None when it fails).
fn run(pm: &Pixmap, f: Filter, mask: Option<&[u8]>) -> Option<Pixmap> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut out = pm.clone();
        crate::filters::apply_filter(&mut out, f, Rgba::hex(0x5A22B8), Rgba::WHITE, mask);
        out
    }))
    .ok()
}

/// Whether `after` is what `e` says of `before`.
fn meets(e: Expect, before: &Pixmap, after: &Pixmap) -> bool {
    if (before.width(), before.height()) != (after.width(), after.height()) {
        return false;
    }
    let (b, a) = (before.pixels(), after.pixels());
    let changed = before.data() != after.data();
    let same_alpha = || b.iter().zip(a).all(|(p, q)| p.alpha() == q.alpha());
    match e {
        Expect::Changes => changed,
        Expect::KeepsAlpha | Expect::Inside => changed && same_alpha(),
        Expect::Transparency => b.iter().zip(a).any(|(p, q)| q.alpha() < p.alpha()) && b.iter().zip(a).all(|(p, q)| q.alpha() <= p.alpha()),
        Expect::Opaque => a.iter().all(|q| q.alpha() == 255),
        Expect::Outside => b.iter().zip(a).any(|(p, q)| p.alpha() == 0 && q.alpha() > 0),
    }
}

/// Every filter, old and new: its submenu, what it should do, its settings to start with.
fn every_filter() -> Vec<(Group, Expect, Filter)> {
    let mut v: Vec<(Group, Expect, Filter)> = OLD.iter().map(|(_, k, g)| (*g, if *k == FilterKind::Clouds { Expect::Opaque } else { Expect::Changes }, crate::dialogs::default_filter(*k))).collect();
    v.extend(all());
    v
}

fn failed(fails: &[&str]) -> String {
    if fails.is_empty() {
        String::new()
    } else {
        format!(": falla {}", fails.join(", "))
    }
}

/// The checks of `--selftest` (src/selftest.rs): every filter on a sample picture (by submenu),
/// on tiny, empty and partly selected pictures, the same result every time, kept in documents,
/// the menu, and what two layer styles draw.
pub fn selftest_checks() -> Vec<(String, bool)> {
    let mut out = vec![];
    let sample = sample_shape(96, 72);
    let every = every_filter();
    for g in Group::MENU {
        let mine: Vec<&(Group, Expect, Filter)> = every.iter().filter(|e| e.0 == g).collect();
        let fails: Vec<&str> = mine.iter().filter(|(_, e, f)| !run(&sample, *f, None).is_some_and(|r| meets(*e, &sample, &r))).map(|(_, _, f)| f.name()).collect();
        out.push((format!("filtros de {} ({}): sin fallos y con el cambio esperado{}", g.title(), mine.len(), failed(&fails)), fails.is_empty()));
    }
    // Tiny, empty and partly selected pictures: no failure, the same size, nothing changed where
    // the selection doesn't reach.
    {
        let mut odd: Vec<Pixmap> = [(1, 1), (2, 1), (1, 3), (5, 4)].iter().map(|&(w, h)| crate::raster::landscape(w, h, false)).collect();
        odd.extend(Pixmap::new(8, 8));
        let half: Vec<u8> = (0..96 * 72).map(|i| if i % 96 < 48 { 0 } else { 255 }).collect();
        let mut fails = vec![];
        for (_, _, f) in &every {
            let sized = odd.iter().all(|pm| run(pm, *f, None).is_some_and(|r| (r.width(), r.height()) == (pm.width(), pm.height())));
            let masked = run(&sample, *f, Some(&half)).is_some_and(|r| (0..96 * 72).filter(|i| i % 96 < 48).all(|i| r.pixels()[i] == sample.pixels()[i]));
            if !(sized && masked) {
                fails.push(f.name());
            }
        }
        out.push((format!("filtros en imágenes diminutas, vacías y con selección: sin fallos, del mismo tamaño y sin cambios fuera de la selección{}", failed(&fails)), fails.is_empty()));
    }
    // The same result every time (a filter kept live in a document is drawn again and again).
    {
        let fails: Vec<&str> = every.iter().filter(|(_, _, f)| run(&sample, *f, None).map(|p| p.data().to_vec()) != run(&sample, *f, None).map(|p| p.data().to_vec())).map(|(_, _, f)| f.name()).collect();
        out.push((format!("filtros: el mismo resultado cada vez{}", failed(&fails)), fails.is_empty()));
    }
    // Saved and read back with their settings.
    {
        let fails: Vec<&str> = every.iter().filter(|(_, _, f)| serde_json::to_string(f).ok().and_then(|s| serde_json::from_str::<Filter>(&s).ok()) != Some(*f)).map(|(_, _, f)| f.name()).collect();
        out.push((format!("filtros guardados y leídos con sus ajustes{}", failed(&fails)), fails.is_empty()));
    }
    // The menu: a submenu each, every filter once (by its own kind), no two names alike.
    {
        let items = menu_items();
        let mut kinds: Vec<FilterKind> = vec![];
        let mut subs = 0;
        for it in &items {
            if let MItem::Sub { items, .. } = it {
                subs += 1;
                for i in items {
                    if let MItem::Act { act: crate::menus::Action::Filter(k), .. } = i {
                        kinds.push(*k);
                    }
                }
            }
        }
        let new = all();
        let n = OLD.len() + new.len();
        let once = kinds.len() == n && (0..new.len()).all(|i| kinds.contains(&FilterKind::More(i as u16)) && make(i as u16) == new[i].2) && OLD.iter().all(|o| kinds.contains(&o.1));
        let mut names: Vec<String> = every.iter().map(|e| fold(e.2.name())).collect();
        names.sort();
        names.dedup();
        // Pixel's own: dimmed in other modes and with no picture chosen (src/picture.rs).
        let pixel = kinds.iter().all(|k| crate::picture::pixel_only(&crate::menus::Action::Filter(*k)));
        out.push((format!("menú Filtro: {subs} submenús, {} filtros y estilos de capa, cada uno una vez, con su propio nombre y solo en Pixel", kinds.len()), subs == Group::MENU.len() && once && names.len() == n && pixel));
    }
    // A drop shadow falls away from the light; an outside stroke is as wide as it says.
    {
        use crate::layerstyles::StrokePos;
        let mut shape = Pixmap::new(80, 80).unwrap_or_else(|| sample.clone());
        for y in 30..50 {
            for x in 30..50 {
                shape.pixels_mut()[y * 80 + x] = tiny_skia::PremultipliedColorU8::from_rgba(200, 40, 40, 255).unwrap_or(tiny_skia::PremultipliedColorU8::TRANSPARENT);
            }
        }
        let a = |pm: &Pixmap, x: usize, y: usize| pm.pixels()[y * 80 + x].alpha();
        let shadow = run(&shape, Filter::DropShadow { color: Rgba::BLACK, blend: Blend::Multiply, opacity: 100.0, angle: 135.0, distance: 8.0, spread: 100.0, size: 2.0 }, None);
        let falls = shadow.as_ref().is_some_and(|s| a(s, 55, 55) > 200 && a(s, 25, 25) == 0 && a(s, 40, 40) == 255);
        let stroke = run(&shape, Filter::Stroke { size: 4.0, position: StrokePos::Outside, color: Rgba::BLACK, blend: Blend::Normal, opacity: 100.0 }, None);
        let wide = stroke.as_ref().is_some_and(|s| a(s, 40, 27) == 255 && a(s, 40, 23) == 0 && a(s, 52, 40) == 255 && a(s, 56, 40) == 0 && s.pixels()[40 * 80 + 40].red() == 200);
        out.push(("estilos de capa: la sombra cae al lado contrario de la luz y el trazo exterior tiene su grosor".to_string(), falls && wide));
    }
    // YADESIGN_FXBENCH: how long each filter takes on a 2000 × 1500 photo (printed).
    if std::env::var_os("YADESIGN_FXBENCH").is_some() {
        let big = crate::raster::landscape(2000, 1500, true);
        for (g, _, f) in &every {
            let t = std::time::Instant::now();
            let _ = run(&big, *f, None);
            eprintln!("{:>16} · {:<28} {:>6} ms", g.title(), f.name(), t.elapsed().as_millis());
        }
    }
    // YADESIGN_FXSHEETS=<folder>: a picture of every filter of each submenu (to look at them).
    if let Some(dir) = std::env::var_os("YADESIGN_FXSHEETS") {
        write_sheets(std::path::Path::new(&dir));
    }
    out
}

/// Each submenu's filters side by side (the original first) as `<folder>/<n>-<submenu>.png`.
fn write_sheets(dir: &std::path::Path) {
    let _ = std::fs::create_dir_all(dir);
    let every = every_filter();
    let (tw, th, cols) = (360u32, 240u32, 4u32);
    for (gi, g) in Group::MENU.iter().enumerate() {
        let src = if *g == Group::Styles { styles_picture(tw, th) } else { crate::raster::landscape(tw, th, true) };
        let mut list = vec![src.clone()];
        list.extend(every.iter().filter(|e| e.0 == *g).filter_map(|e| run(&src, e.2, None)));
        let rows = (list.len() as u32).div_ceil(cols);
        let Some(mut sheet) = Pixmap::new(cols * (tw + 8) + 8, rows * (th + 8) + 8) else { continue };
        sheet.fill(tiny_skia::Color::from_rgba8(128, 128, 128, 255));
        let sw = sheet.width();
        for (i, pm) in list.iter().enumerate() {
            let (x, y) = (8 + (i as u32 % cols) * (tw + 8), 8 + (i as u32 / cols) * (th + 8));
            // A checkerboard behind it (what is transparent shows).
            for yy in 0..th {
                for xx in 0..tw {
                    let v = if (xx / 12 + yy / 12) % 2 == 0 { 235 } else { 205 };
                    sheet.pixels_mut()[((y + yy) * sw + x + xx) as usize] = tiny_skia::PremultipliedColorU8::from_rgba(v, v, v, 255).unwrap_or(tiny_skia::PremultipliedColorU8::TRANSPARENT);
                }
            }
            sheet.draw_pixmap(x as i32, y as i32, pm.as_ref(), &tiny_skia::PixmapPaint::default(), tiny_skia::Transform::identity(), None);
        }
        let _ = sheet.save_png(dir.join(format!("{:02}-{}.png", gi + 1, fold(g.title()).replace(' ', "-"))));
    }
}

// ---------------------------------------------------------------------------------------------
// Captures

/// Shapes to try the layer styles on: a rounded rectangle and a circle in two gradients,
/// transparent around them.
fn styles_picture(w: u32, h: u32) -> Pixmap {
    let Some(mut pm) = Pixmap::new(w.max(1), h.max(1)) else { return sample_shape(w, h) };
    let (fw, fh) = (w as f64, h as f64);
    let shapes = [
        (kurbo::Shape::to_path(&kurbo::RoundedRect::new(fw * 0.1, fh * 0.22, fw * 0.6, fh * 0.78, fh * 0.12), 0.1), (0x0A84FF, 0x5E5CE6), fh * 0.22, fh * 0.78),
        (kurbo::Shape::to_path(&kurbo::Circle::new((fw * 0.78, fh * 0.5), fh * 0.22), 0.1), (0xFF9F0A, 0xFF375F), fh * 0.28, fh * 0.72),
    ];
    for (path, (c0, c1), y0, y1) in shapes {
        let Some(p) = crate::render::to_skia_path(&path) else { continue };
        let stop = |t: f32, c: u32| tiny_skia::GradientStop::new(t, crate::render::skia_color(Rgba::hex(c)));
        let shader = tiny_skia::LinearGradient::new(tiny_skia::Point::from_xy(0.0, y0 as f32), tiny_skia::Point::from_xy(0.0, y1 as f32), vec![stop(0.0, c0), stop(1.0, c1)], tiny_skia::SpreadMode::Pad, tiny_skia::Transform::identity());
        let Some(shader) = shader else { continue };
        let paint = tiny_skia::Paint { shader, anti_alias: true, ..Default::default() };
        pm.fill_path(&p, &paint, tiny_skia::FillRule::Winding, tiny_skia::Transform::identity(), None);
    }
    pm
}

/// The filter whose name (folded, without spaces) is `key`, or holds it: its menu kind and its
/// settings to start with.
fn find(key: &str) -> Option<(FilterKind, Filter)> {
    let key = fold(key).replace(' ', "");
    let mut list: Vec<(FilterKind, Filter)> = all().iter().enumerate().map(|(i, e)| (FilterKind::More(i as u16), e.2)).collect();
    list.extend(OLD.iter().map(|o| (o.1, crate::dialogs::default_filter(o.1))));
    let name = |f: &Filter| fold(f.name()).replace(' ', "");
    list.iter().find(|(_, f)| name(f) == key).or_else(|| list.iter().find(|(_, f)| name(f).contains(&key))).copied()
}

/// The picture named `name` on a Lienzo chosen (and no pixel selection left over).
fn choose_picture(app: &mut crate::app::App, name: &str) {
    if let Some(t) = app.tab_mut() {
        let pic = t.doc.pages.iter().flat_map(|p| p.layers.iter()).flat_map(|l| l.children.iter()).find(|n| n.name == name).map(|n| n.id);
        if let Some(id) = pic {
            t.sel = vec![id];
        }
        t.psel = None;
    }
}

impl crate::app::App {
    /// YADESIGN_TEST=picfiltro:<filtro> (`--studio pixel`; src/picture.rs places the photo
    /// «Retrato» at frame 20, and names starting with «pic» keep the scripted drawing session
    /// away): the photo chosen, then that filter applied with its settings to start with (its
    /// name in small letters without accents or spaces, or part of it: =picfiltro:cristalizar,
    /// =picfiltro:polares; a layer style goes on two shapes over the photo);
    /// =picfiltro:dlg:<filtro> its window open instead, its preview shown; =picfiltro:estilos the
    /// shapes with «Bisel y relieve» and «Sombra paralela»; =picfiltromenu:<submenu> the Filtro
    /// menu open in a menu bar drawn over the Lienzo (as the window's own on other systems), that
    /// submenu shown. (Not «picfx…»: those are src/pixfx.rs's.)
    pub fn filters_test_step(&mut self, ctx: &egui::Context) {
        let Ok(test) = std::env::var("YADESIGN_TEST") else { return };
        let frame = self.frame_no;
        if let Some(rest) = test.strip_prefix("picfiltromenu") {
            self.filters_menu_test(ctx, rest.trim_start_matches(':'));
            return;
        }
        let Some(what) = test.strip_prefix("picfiltro:") else { return };
        let (dialog, what) = match what.strip_prefix("dlg:") {
            Some(w) => (true, w),
            None => (false, what),
        };
        let styles = what == "estilos";
        let found = if styles { None } else { find(what) };
        let shape = styles || found.is_some_and(|(_, f)| is_style(f));
        let name = if shape { "Formas" } else { "Retrato" };
        let now = ctx.input(|i| i.time);
        let (fg, bg) = (self.fg, self.bg);
        match frame {
            // The shapes alone on the Lienzo (the photos behind them hidden).
            25 if shape => {
                let page = self.tab().map(|t| t.page).unwrap_or(0);
                if let Some(t) = self.tab_mut() {
                    t.sel.clear();
                    for p in &mut t.doc.pages {
                        for l in &mut p.layers {
                            for n in l.children.iter_mut().filter(|n| matches!(n.name.as_str(), "Retrato" | "Fondo")) {
                                n.visible = false;
                            }
                        }
                    }
                }
                self.add_picture(page, styles_picture(760, 500), None, name);
            }
            // Seen at its own size.
            45 => self.action(crate::menus::Action::ActualSize, ctx),
            30 => choose_picture(self, name),
            40 => {
                if styles {
                    use crate::layerstyles::{BevelStyle, BevelTech, Contour};
                    let bevel = Filter::BevelEmboss { style: BevelStyle::Inner, tech: BevelTech::Smooth, depth: 120.0, down: false, size: 22.0, soften: 2.0, angle: 120.0, altitude: 32.0, contour: Contour::Linear, hi_color: Rgba::WHITE, hi_blend: Blend::Screen, hi_opacity: 80.0, sh_color: Rgba::BLACK, sh_blend: Blend::Multiply, sh_opacity: 70.0 };
                    let shadow = Filter::DropShadow { color: Rgba::BLACK, blend: Blend::Multiply, opacity: 55.0, angle: 120.0, distance: 16.0, spread: 0.0, size: 20.0 };
                    for f in [bevel, shadow] {
                        self.pixel_op(f.name(), now, &move |pm| crate::filters::apply_filter(pm, f, fg, bg, None));
                    }
                } else if let Some((kind, f)) = found {
                    if dialog {
                        self.action(crate::menus::Action::Filter(kind), ctx);
                    } else {
                        self.pixel_op(f.name(), now, &move |pm| crate::filters::apply_filter(pm, f, fg, bg, None));
                    }
                }
            }
            // The window's preview, as a change of one of its settings shows it.
            41 if dialog => {
                if let Some(crate::dialogs::Dialog::Filter { layer, filter, orig, .. }) = &self.dialog {
                    let (id, f) = (*layer, *filter);
                    let mut pm = (*orig.0).clone();
                    crate::filters::apply_filter(&mut pm, f, fg, bg, None);
                    if let Some(t) = self.tab_mut() {
                        if let Some(crate::model::Node { kind: crate::model::Kind::Pixel(p), .. }) = t.doc.get_mut(id) {
                            p.raster = crate::model::Raster(std::sync::Arc::new(pm));
                            t.touch();
                        }
                    }
                }
            }
            _ => {}
        }
    }

    /// =picfiltromenu:<submenu>: the menu bar as the window draws it where the system has none
    /// (src/menus.rs `egui_menu_bar`), over the Lienzo; a click on «Filtro», then the pointer on
    /// that submenu (its title folded, or part of it). What is chosen in it is not done.
    fn filters_menu_test(&mut self, ctx: &egui::Context, which: &str) {
        let frame = self.frame_no;
        if frame == 30 {
            choose_picture(self, "Retrato");
        }
        if frame < 100 {
            return;
        }
        let (bar_key, sub_key) = (egui::Id::unique("fx-menu-bar"), egui::Id::unique("fx-menu-sub"));
        let want = fold(which).replace(' ', "");
        let model = self.menu_model();
        let mut chosen: Option<crate::menus::Action> = None;
        let pal = self.pal;
        egui::Area::new(egui::Id::unique("fx-menu-area")).fixed_pos(egui::pos2(372.0, 52.0)).order(egui::Order::Foreground).show(ctx, |ui| {
            egui::Frame::NONE.fill(pal.panel).corner_radius(6).inner_margin(egui::Margin::symmetric(6, 2)).show(ui, |ui| {
                egui::MenuBar::new().ui(ui, |ui| {
                    for (title, items) in &model {
                        if title != "Filtro" {
                            ui.menu_button(title, |ui| crate::menus::draw_menu_items(ui, items, &mut chosen));
                            continue;
                        }
                        // As src/menus.rs draws a menu, noting where the submenu to show is.
                        let r = ui.menu_button(title, |ui| {
                            for it in items {
                                match it {
                                    MItem::Sep => {
                                        ui.separator();
                                    }
                                    MItem::Sub { label, items } => {
                                        let (resp, _) = egui::containers::menu::SubMenuButton::from_button(egui::Button::new(label.as_str()).right_text("›")).ui(ui, |ui| crate::menus::draw_menu_items(ui, items, &mut chosen));
                                        if !want.is_empty() && fold(label).replace(' ', "").contains(&want) {
                                            ui.ctx().data_mut(|d| d.insert_temp(sub_key, resp.rect));
                                        }
                                    }
                                    MItem::Act { label, key, enabled, .. } => {
                                        let mut b = egui::Button::new(label.as_str());
                                        if let Some(k) = key {
                                            b = b.shortcut_text(crate::menus::pretty_key(k));
                                        }
                                        ui.add_enabled(*enabled, b);
                                    }
                                }
                            }
                        });
                        ui.ctx().data_mut(|d| d.insert_temp(bar_key, r.response.rect));
                    }
                });
            });
        });
        let press = |pos: egui::Pos2, down: bool| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: down, modifiers: egui::Modifiers::NONE };
        let bar = ctx.data(|d| d.get_temp::<egui::Rect>(bar_key)).map(|r| r.center());
        let sub = ctx.data(|d| d.get_temp::<egui::Rect>(sub_key)).map(|r| r.center());
        match (frame, bar, sub) {
            (200, Some(b), _) => self.pending_events.push(egui::Event::PointerMoved(b)),
            (202, Some(b), _) => self.pending_events.push(press(b, true)),
            (203, Some(b), _) => self.pending_events.push(press(b, false)),
            (215 | 225, _, Some(s)) => self.pending_events.push(egui::Event::PointerMoved(s + egui::vec2(if frame == 215 { 0.0 } else { 1.0 }, 0.0))),
            _ => {}
        }
    }
}
