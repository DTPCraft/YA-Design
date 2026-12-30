//! The five kinds of motif along a line («Motivo a lo largo del trazado») the motif editor
//! (src/motifedit.rs) makes and edits: Caligrafía (a pen whose angle, roundness and size can
//! vary), Difusión (copies scattered along the line, each one's size, spacing, distance and turn
//! fixed or random), Arte (one copy stretched along the whole line), Pincel (a bristle brush:
//! many thin see-through strokes) and Mosaico (tiles one after another, with tiles of their own
//! for the outer and inner corners, the start and the end). Here are their settings and how each
//! is laid along a line, as filled areas: src/motifbend.rs hands them to the Lienzo, the exported
//! pictures and print; export.rs and pdfwrite.rs write them to SVG and PDF. Older motifs (without
//! these settings) are still laid out by src/motifbend.rs as before; the editor reads them as
//! Difusión (scattered), Arte (stretched) or Mosaico (repeated).

use crate::model::*;
use crate::motifbend::{Bend, MotifPiece};
use crate::strokes::Track;
use kurbo::{Affine, BezPath, PathEl, Point, Shape as _, Vec2};
use serde::{Deserialize, Serialize};

/// The kinds of motif along a line.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum MotifKind {
    /// A calligraphic pen: the line's width changes with its way.
    #[default]
    Calligraphy,
    /// Copies scattered along the line.
    Scatter,
    /// One copy stretched along the whole line.
    Art,
    /// A bristle brush: many thin see-through strokes.
    Bristle,
    /// Tiles one after another, with their own corners, start and end.
    Tiles,
}

impl MotifKind {
    pub const ALL: [MotifKind; 5] = [MotifKind::Calligraphy, MotifKind::Scatter, MotifKind::Art, MotifKind::Bristle, MotifKind::Tiles];
    pub fn name(self) -> &'static str {
        match self {
            MotifKind::Calligraphy => "Caligrafía",
            MotifKind::Scatter => "Difusión",
            MotifKind::Art => "Arte",
            MotifKind::Bristle => "Pincel",
            MotifKind::Tiles => "Mosaico",
        }
    }
    pub fn icon(self) -> &'static str {
        match self {
            MotifKind::Calligraphy => "feather",
            MotifKind::Scatter => "spray-can",
            MotifKind::Art => "spline",
            MotifKind::Bristle => "paintbrush",
            MotifKind::Tiles => "grid-3x3",
        }
    }
    pub fn tip(self) -> &'static str {
        match self {
            MotifKind::Calligraphy => "Una plumilla: el grosor cambia con la dirección del trazo",
            MotifKind::Scatter => "Copias de los objetos esparcidas a lo largo del trazado",
            MotifKind::Art => "Los objetos estirados a lo largo de todo el trazado",
            MotifKind::Bristle => "Un pincel de cerdas: muchas líneas finas y translúcidas",
            MotifKind::Tiles => "Mosaicos uno tras otro, con sus esquinas, su inicio y su final",
        }
    }
    /// Whether it is made from objects chosen on the Lienzo (Caligrafía and Pincel aren't).
    pub fn needs_objects(self) -> bool {
        matches!(self, MotifKind::Scatter | MotifKind::Art | MotifKind::Tiles)
    }
}

/// How a value of a motif varies.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum VaryMode {
    #[default]
    Fixed,
    /// Random: Difusión, for each copy (between two values); Caligrafía, for each line (± a
    /// variation).
    Random,
    /// With the pen's pressure along the line (Caligrafía).
    Pressure,
}

impl VaryMode {
    pub fn name(self) -> &'static str {
        match self {
            VaryMode::Fixed => "Fija",
            VaryMode::Random => "Aleatoria",
            VaryMode::Pressure => "Presión",
        }
    }
}

/// A value that is fixed, random or follows the pen's pressure. Difusión: from `a` to `b`
/// (fixed: `a`); Caligrafía: `a` ± `b`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Vary {
    pub mode: VaryMode,
    pub a: f64,
    pub b: f64,
}

impl Vary {
    /// Fixed at `v` (Difusión: from `v` to `v`).
    pub const fn fixed(v: f64) -> Vary {
        Vary { mode: VaryMode::Fixed, a: v, b: v }
    }
    /// Random from `a` to `b` (Difusión).
    pub const fn random(a: f64, b: f64) -> Vary {
        Vary { mode: VaryMode::Random, a, b }
    }
    /// Caligrafía's fixed value `v`, with no variation.
    pub const fn pen(v: f64) -> Vary {
        Vary { mode: VaryMode::Fixed, a: v, b: 0.0 }
    }
    /// A value for one copy (Difusión): fixed, or random between `a` and `b`.
    fn between(&self, rng: &mut Rng) -> f64 {
        match self.mode {
            VaryMode::Random => {
                let (lo, hi) = (self.a.min(self.b), self.a.max(self.b));
                lo + (hi - lo) * rng.next()
            }
            _ => self.a,
        }
    }
}

/// Caligrafía: the pen's angle (degrees), roundness (%: 100 a round pen, little a thin one) and
/// size (% of the line's width), each `a` ± `b`: fixed, random for each line, or following the
/// pen's pressure along it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PenSet {
    pub angle: Vary,
    pub round: Vary,
    pub size: Vary,
}

impl Default for PenSet {
    fn default() -> Self {
        PenSet { angle: Vary::pen(40.0), round: Vary::pen(20.0), size: Vary::pen(100.0) }
    }
}

/// How a motif takes the line's colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Colorize {
    /// Its own colours.
    #[default]
    None,
    /// Black becomes the line's colour, white stays, the rest lighter tints of it.
    Tints,
    /// Black and white stay; the rest goes from black through the line's colour to white.
    TintsShades,
    /// Its key colour becomes the line's colour, the others turn their hue as much.
    HueShift,
}

impl Colorize {
    pub const ALL: [Colorize; 4] = [Colorize::None, Colorize::Tints, Colorize::TintsShades, Colorize::HueShift];
    pub fn name(self) -> &'static str {
        match self {
            Colorize::None => "Ninguno",
            Colorize::Tints => "Tintes",
            Colorize::TintsShades => "Tintes y sombras",
            Colorize::HueShift => "Desplazamiento de tono",
        }
    }
    pub fn tip(self) -> &'static str {
        match self {
            Colorize::None => "El motivo conserva sus colores",
            Colorize::Tints => "El negro toma el color del trazado, el blanco queda blanco y el resto, tintes de ese color",
            Colorize::TintsShades => "El negro y el blanco quedan; el resto va del negro al blanco pasando por el color del trazado",
            Colorize::HueShift => "El color clave toma el color del trazado y los demás giran su tono lo mismo (los grises quedan)",
        }
    }
}

/// Difusión: copies scattered along the line.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SpraySet {
    /// The copies' height (% of the line's width).
    pub size: Vary,
    /// From one copy to the next (% of a copy's length: 100, end to end).
    pub spacing: Vary,
    /// How far from the line (% of a copy's height; negative, to the other side).
    pub scatter: Vary,
    /// Their turn (degrees).
    pub rotation: Vary,
    /// Turned from the line's way (else from the Lienzo's).
    pub to_path: bool,
    pub colorize: Colorize,
    /// The key colour of «Desplazamiento de tono» (None: the motif's first).
    pub key: Option<Rgba>,
}

impl Default for SpraySet {
    fn default() -> Self {
        SpraySet { size: Vary::fixed(300.0), spacing: Vary::fixed(100.0), scatter: Vary::fixed(0.0), rotation: Vary::fixed(0.0), to_path: true, colorize: Colorize::None, key: None }
    }
}

/// Arte: how the art fits the line.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ArtFit {
    /// As long as the line, as high as «Ancho» says.
    #[default]
    Stretch,
    /// As long as the line, its proportions kept.
    Proportional,
    /// Only the part between the guides stretches.
    Guides,
}

impl ArtFit {
    pub const ALL: [ArtFit; 3] = [ArtFit::Proportional, ArtFit::Stretch, ArtFit::Guides];
    pub fn name(self) -> &'static str {
        match self {
            ArtFit::Proportional => "Escalar proporcionalmente",
            ArtFit::Stretch => "Estirar para encajar en la longitud del trazado",
            ArtFit::Guides => "Estirar entre guías",
        }
    }
}

/// Which way the art goes along the line (from its left, right, top or bottom).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ArtDir {
    #[default]
    Right,
    Left,
    Down,
    Up,
}

/// Arte: one copy stretched along the whole line.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ArtSet {
    pub fit: ArtFit,
    /// «Estirar entre guías»: where the two guides are along the art (0..1 of its length as it
    /// goes along the line); only the part between them stretches.
    pub guides: [f64; 2],
    pub dir: ArtDir,
    pub flip_along: bool,
    pub flip_across: bool,
    pub colorize: Colorize,
    pub key: Option<Rgba>,
    /// Corners and tight turns are eased so the art doesn't fold over itself.
    pub ease: bool,
}

impl Default for ArtSet {
    fn default() -> Self {
        ArtSet { fit: ArtFit::Stretch, guides: [0.25, 0.75], dir: ArtDir::Right, flip_along: false, flip_across: false, colorize: Colorize::None, key: None, ease: true }
    }
}

/// Pincel: the shape of the brush.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum BristleShape {
    #[default]
    RoundPoint,
    RoundBlunt,
    RoundCurve,
    RoundAngle,
    FlatPoint,
    FlatBlunt,
    FlatCurve,
    FlatAngle,
    Fan,
    CatTongue,
}

impl BristleShape {
    pub const ALL: [BristleShape; 10] = [
        BristleShape::RoundPoint,
        BristleShape::RoundBlunt,
        BristleShape::RoundCurve,
        BristleShape::RoundAngle,
        BristleShape::FlatPoint,
        BristleShape::FlatBlunt,
        BristleShape::FlatCurve,
        BristleShape::FlatAngle,
        BristleShape::Fan,
        BristleShape::CatTongue,
    ];
    pub fn name(self) -> &'static str {
        match self {
            BristleShape::RoundPoint => "Punta redonda",
            BristleShape::RoundBlunt => "Redonda roma",
            BristleShape::RoundCurve => "Redonda curva",
            BristleShape::RoundAngle => "Redonda en ángulo",
            BristleShape::FlatPoint => "Punta plana",
            BristleShape::FlatBlunt => "Plana roma",
            BristleShape::FlatCurve => "Plana curva",
            BristleShape::FlatAngle => "Plana en ángulo",
            BristleShape::Fan => "Abanico",
            BristleShape::CatTongue => "Lengua de gato",
        }
    }
}

/// Pincel: a bristle brush.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BristleSet {
    pub shape: BristleShape,
    /// The brush's width (% of the line's width).
    pub size: f64,
    /// How long the bristles are (25 to 300 %): longer ones trail further at the ends.
    pub length: f64,
    /// How many bristles (1 to 100 %).
    pub density: f64,
    /// How thick each bristle is (1 to 100 %).
    pub thickness: f64,
    /// How opaque the paint is (1 to 100 %).
    pub opacity: f64,
    /// How stiff the bristles are (1 to 100 %): soft ones wander.
    pub stiffness: f64,
}

impl Default for BristleSet {
    fn default() -> Self {
        BristleSet { shape: BristleShape::RoundPoint, size: 100.0, length: 100.0, density: 50.0, thickness: 40.0, opacity: 75.0, stiffness: 50.0 }
    }
}

/// A tile of a Mosaico: shapes in its own `w` × `h` box.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tile {
    pub name: String,
    pub shapes: Vec<MotifShape>,
    pub w: f64,
    pub h: f64,
}

/// Mosaico: how the side tiles fill the line between corners.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum TileFit {
    /// Whole tiles, stretched or squeezed a little to fill it.
    #[default]
    Stretch,
    /// Whole tiles as they are, the room left shared between them.
    AddSpace,
    /// Whole tiles as they are, centred (the line may show a little at its ends).
    Approximate,
}

impl TileFit {
    pub const ALL: [TileFit; 3] = [TileFit::Stretch, TileFit::AddSpace, TileFit::Approximate];
    pub fn name(self) -> &'static str {
        match self {
            TileFit::Stretch => "Estirar para encajar",
            TileFit::AddSpace => "Añadir espacio para encajar",
            TileFit::Approximate => "Aproximar al trazado",
        }
    }
    pub fn tip(self) -> &'static str {
        match self {
            TileFit::Stretch => "Los mosaicos se alargan o se encogen un poco para llenar cada tramo",
            TileFit::AddSpace => "Los mosaicos conservan su largo y el espacio que sobra se reparte entre ellos",
            TileFit::Approximate => "Los mosaicos conservan su largo y se centran en cada tramo",
        }
    }
}

/// Mosaico: tiles one after another, and their own tiles at corners and ends.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TileSet {
    /// Mosaico lateral: along the line.
    pub side: Option<Tile>,
    /// Mosaico de esquina exterior and interior (none: the side tiles meet on the corner's
    /// mitre).
    pub outer: Option<Tile>,
    pub inner: Option<Tile>,
    /// Mosaico inicial and final (open lines).
    pub start: Option<Tile>,
    pub end: Option<Tile>,
    /// The gap between side tiles (% of a tile's length).
    pub spacing: f64,
    pub flip_along: bool,
    pub flip_across: bool,
    pub fit: TileFit,
    pub colorize: Colorize,
    pub key: Option<Rgba>,
}

impl Default for TileSet {
    fn default() -> Self {
        TileSet { side: None, outer: None, inner: None, start: None, end: None, spacing: 0.0, flip_along: false, flip_across: false, fit: TileFit::Stretch, colorize: Colorize::None, key: None }
    }
}

/// The slots of a Mosaico, in the editor's order.
pub const SLOT_NAMES: [&str; 5] = ["Mosaico de esquina exterior", "Mosaico lateral", "Mosaico de esquina interior", "Mosaico inicial", "Mosaico final"];
/// Their short names (under each slot).
pub const SLOT_SHORT: [&str; 5] = ["Esquina exterior", "Lateral", "Esquina interior", "Inicial", "Final"];

impl TileSet {
    pub fn slot(&self, i: usize) -> &Option<Tile> {
        match i {
            0 => &self.outer,
            1 => &self.side,
            2 => &self.inner,
            3 => &self.start,
            _ => &self.end,
        }
    }
    pub fn slot_mut(&mut self, i: usize) -> &mut Option<Tile> {
        match i {
            0 => &mut self.outer,
            1 => &mut self.side,
            2 => &mut self.inner,
            3 => &mut self.start,
            _ => &mut self.end,
        }
    }
    /// Its tiles, in the editor's order.
    pub fn tiles(&self) -> impl Iterator<Item = &Tile> {
        (0..5).filter_map(move |i| self.slot(i).as_ref())
    }
    /// The tile the others' size and the motif's own picture follow: the side one, else the
    /// first there is.
    pub fn reference(&self) -> Option<&Tile> {
        self.side.as_ref().or(self.start.as_ref()).or(self.end.as_ref()).or(self.outer.as_ref()).or(self.inner.as_ref())
    }
}

/// A motif's kind and its settings (made in the motif editor).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum MotifKit {
    Pen(PenSet),
    Spray(SpraySet),
    Art(ArtSet),
    Bristle(BristleSet),
    Tiles(TileSet),
}

/// A Mosaico's reference tile as the motif's own shapes and box (for anything that shows a
/// motif's shapes, and for a motif read by an older version).
pub fn sync_tiles(m: &mut Motif) {
    if let Some(MotifKit::Tiles(ts)) = &m.kit {
        if let Some(t) = ts.reference() {
            (m.shapes, m.w, m.h) = (t.shapes.clone(), t.w, t.h);
        }
    }
}

/// What kind of motif it is: its settings', or an older motif's way of going along the line.
pub fn kind_of(m: &Motif) -> MotifKind {
    match &m.kit {
        Some(MotifKit::Pen(_)) => MotifKind::Calligraphy,
        Some(MotifKit::Spray(_)) => MotifKind::Scatter,
        Some(MotifKit::Art(_)) => MotifKind::Art,
        Some(MotifKit::Bristle(_)) => MotifKind::Bristle,
        Some(MotifKit::Tiles(_)) => MotifKind::Tiles,
        None => match m.mode {
            MotifMode::Repeat => MotifKind::Tiles,
            MotifMode::Stretch => MotifKind::Art,
            MotifMode::Scatter => MotifKind::Scatter,
        },
    }
}

// ---------------------------------------------------------------------------------------------
// Settings read from older motifs (and the line's pen)

/// Caligrafía's settings: the motif's own, or the line's pen.
pub fn pen_of(m: Option<&Motif>, nib: Option<Nib>) -> PenSet {
    if let Some(Some(MotifKit::Pen(p))) = m.map(|m| &m.kit) {
        return p.clone();
    }
    let mut p = PenSet::default();
    if let Some(n) = nib {
        p.angle.a = n.angle;
        p.round.a = (n.thin * 100.0).clamp(2.0, 100.0);
    }
    p
}

/// Difusión's settings: the motif's own, or an older one's scatter read as ranges.
pub fn spray_of(m: &Motif) -> SpraySet {
    if let Some(MotifKit::Spray(s)) = &m.kit {
        return s.clone();
    }
    let j = m.jitter.clamp(0.0, 1.0);
    let h = m.size.max(0.02) * 100.0;
    let range = |a: f64, b: f64| if (b - a).abs() < 1e-9 { Vary::fixed(a) } else { Vary::random(a, b) };
    SpraySet {
        size: range(h * (1.0 - 0.6 * j), h * (1.0 + 0.6 * j)),
        spacing: if m.mode == MotifMode::Scatter { Vary::random((1.0 + m.spacing) * 60.0, (1.0 + m.spacing) * 140.0) } else { Vary::fixed((1.0 + m.spacing) * 100.0) },
        scatter: range(-m.scatter * 100.0, m.scatter * 100.0),
        rotation: range(-90.0 * j, 90.0 * j),
        to_path: m.rotate,
        colorize: if m.tint { Colorize::TintsShades } else { Colorize::None },
        key: None,
    }
}

/// Arte's settings: the motif's own, or an older stretched one's.
pub fn art_of(m: &Motif) -> ArtSet {
    if let Some(MotifKit::Art(a)) = &m.kit {
        return a.clone();
    }
    let w = m.w.max(1e-6);
    let colorize = if m.tint { Colorize::TintsShades } else { Colorize::None };
    match m.keep_ends {
        Some([g0, g1]) if g1 > g0 => ArtSet { fit: ArtFit::Guides, guides: [(g0 / w).clamp(0.0, 1.0), (g1 / w).clamp(0.0, 1.0)], colorize, ..ArtSet::default() },
        _ => ArtSet { colorize, ..ArtSet::default() },
    }
}

/// Pincel's settings (the defaults for a motif that isn't one).
pub fn bristle_of(m: &Motif) -> BristleSet {
    match &m.kit {
        Some(MotifKit::Bristle(b)) => b.clone(),
        _ => BristleSet::default(),
    }
}

/// Mosaico's settings: the motif's own, or an older repeated one's tile as its side tile.
pub fn tiles_of(m: &Motif) -> TileSet {
    if let Some(MotifKit::Tiles(t)) = &m.kit {
        return t.clone();
    }
    let side = (!m.shapes.is_empty()).then(|| Tile { name: m.name.clone(), shapes: m.shapes.clone(), w: m.w.max(1e-6), h: m.h.max(1e-6) });
    TileSet { side, spacing: m.spacing * 100.0, fit: if m.spacing.abs() < 1e-6 { TileFit::Stretch } else { TileFit::AddSpace }, colorize: if m.tint { Colorize::TintsShades } else { Colorize::None }, ..TileSet::default() }
}

// ---------------------------------------------------------------------------------------------
// Colours

fn lum(c: Rgba) -> f32 {
    0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b
}

/// A colour of a motif as `how` colours it with the line's colour `ink` (`key`: the key colour of
/// «Desplazamiento de tono»).
pub fn recolour(c: Rgba, how: Colorize, ink: Rgba, key: Rgba) -> Rgba {
    let out = match how {
        Colorize::None => return c,
        Colorize::Tints => ink.lerp(Rgba::WHITE, lum(c).clamp(0.0, 1.0)),
        Colorize::TintsShades => {
            let l = lum(c).clamp(0.0, 1.0);
            if l < 0.5 {
                Rgba::BLACK.lerp(ink, l * 2.0)
            } else {
                ink.lerp(Rgba::WHITE, (l - 0.5) * 2.0)
            }
        }
        Colorize::HueShift => {
            let near = (c.r - key.r).abs() + (c.g - key.g).abs() + (c.b - key.b).abs() < 0.02;
            let [h, s, v] = c.to_hsv();
            if near {
                ink
            } else if s < 0.04 {
                c
            } else {
                let turn = ink.to_hsv()[0] - key.to_hsv()[0];
                Rgba::from_hsv(h + turn, s, v)
            }
        }
    };
    Rgba { a: c.a * ink.a, ..out }
}

/// A paint coloured as `how` says (solid colours and gradients; other paints stay).
fn recolour_paint(p: &Paint, how: Colorize, ink: Rgba, key: Rgba) -> Paint {
    let g = |g: &Gradient| Gradient { stops: g.stops.iter().map(|(t, c)| (*t, recolour(*c, how, ink, key))).collect(), ..g.clone() };
    match p {
        Paint::Solid(c) => Paint::Solid(recolour(*c, how, ink, key)),
        Paint::Linear(x) => Paint::Linear(g(x)),
        Paint::Radial(x) => Paint::Radial(g(x)),
        Paint::Conical(x) => Paint::Conical(g(x)),
        Paint::Square(x) => Paint::Square(g(x)),
        Paint::Shaped(x) => Paint::Shaped(g(x)),
        other => other.clone(),
    }
}

/// The first colour of some shapes (the key colour when none is chosen).
pub fn first_colour(shapes: &[MotifShape]) -> Option<Rgba> {
    shapes.iter().find_map(|s| match &s.fill {
        Paint::Solid(c) => Some(*c),
        p if !p.is_none() => p.main_color(),
        _ => s.stroke.as_ref().and_then(|(p, _)| p.main_color()),
    })
}

/// Every solid colour of some shapes, once each (at most `max`).
pub fn colours_of(shapes: &[MotifShape], max: usize) -> Vec<Rgba> {
    let mut out: Vec<Rgba> = vec![];
    for s in shapes {
        for p in [Some(&s.fill), s.stroke.as_ref().map(|x| &x.0)].into_iter().flatten() {
            if let Paint::Solid(c) = p {
                if !out.contains(c) && out.len() < max {
                    out.push(*c);
                }
            }
        }
    }
    out
}

/// Each shape's fill and outline paints, coloured with the line's colour as `how` says.
fn paints(shapes: &[MotifShape], how: Colorize, ink: Option<Rgba>, key: Option<Rgba>) -> Vec<(Paint, Option<Paint>)> {
    let key = key.or_else(|| first_colour(shapes)).unwrap_or(Rgba::BLACK);
    shapes
        .iter()
        .map(|s| match ink.filter(|_| how != Colorize::None) {
            Some(ink) => (recolour_paint(&s.fill, how, ink, key), s.stroke.as_ref().map(|(p, _)| recolour_paint(p, how, ink, key))),
            None => (s.fill.clone(), s.stroke.as_ref().map(|(p, _)| p.clone())),
        })
        .collect()
}

// ---------------------------------------------------------------------------------------------
// Laying motifs along a line

/// A small random number maker (the same numbers for the same seed).
struct Rng(u32);

impl Rng {
    fn new(seed: u32) -> Rng {
        Rng(seed.wrapping_mul(2654435761).max(1))
    }
    /// 0..1.
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 % 10_000) as f64 / 10_000.0
    }
}

/// A seed of a line's own (from its first nodes), so each line gets its own random values that
/// stay as they are when it's moved.
fn line_seed(local: &BezPath, seed: u32) -> u32 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325 ^ seed as u64;
    for el in local.elements().iter().take(8) {
        let p = match el {
            PathEl::MoveTo(p) | PathEl::LineTo(p) | PathEl::QuadTo(_, p) | PathEl::CurveTo(_, _, p) => *p,
            PathEl::ClosePath => Point::ZERO,
        };
        for v in [p.x, p.y] {
            h ^= (v * 64.0).round() as i64 as u64;
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
    }
    (h ^ (h >> 32)) as u32
}

/// The pieces of a motif made in the editor along `local` (the line's own units), bent shapes
/// within `tol`; None for an older motif (laid out by src/motifbend.rs as before).
pub fn pieces(local: &BezPath, st: &StrokeStyle, m: &Motif, tol: f64) -> Option<Vec<MotifPiece>> {
    let kit = m.kit.as_ref()?;
    Some(match kit {
        MotifKit::Pen(p) => pen_pieces(local, st, p, m.seed),
        MotifKit::Spray(s) => spray_pieces(local, st, s, m, tol),
        MotifKit::Art(a) => art_pieces(local, st, a, m, tol),
        MotifKit::Bristle(b) => bristle_pieces(local, st, b, m.seed),
        MotifKit::Tiles(t) => tile_pieces(local, st, t, m, tol),
    })
}

/// How far a line's motif reaches from it (for the room it takes on the Lienzo).
pub fn reach(m: &Motif, st: &StrokeStyle, path: &BezPath) -> f64 {
    let w = st.width.max(0.05);
    let (mw, mh) = (m.w.max(1e-6), m.h.max(1e-6));
    let long = (mw / mh).max(1.0);
    match &m.kit {
        Some(MotifKit::Pen(p)) => w * (p.size.a + p.size.b.abs()).max(1.0) / 100.0 * 0.5,
        Some(MotifKit::Spray(s)) => {
            let h = w * s.size.a.max(s.size.b).max(1.0) / 100.0;
            h * (0.75 * long + s.scatter.a.abs().max(s.scatter.b.abs()) / 100.0)
        }
        Some(MotifKit::Art(a)) => {
            let h = if a.fit == ArtFit::Proportional {
                let len: f64 = path.segments().map(|s| kurbo::ParamCurveArclen::arclen(&s, 0.5)).sum();
                let (aw, ah) = if matches!(a.dir, ArtDir::Down | ArtDir::Up) { (mh, mw) } else { (mw, mh) };
                len * ah / aw
            } else {
                m.size * w
            };
            h * 0.75
        }
        Some(MotifKit::Bristle(b)) => w * b.size / 100.0 * 0.8,
        Some(MotifKit::Tiles(_)) => m.size * w * 0.8,
        None => {
            let h = m.size * w;
            match m.mode {
                MotifMode::Scatter => h * (0.75 * long * (1.0 + m.jitter) + m.scatter),
                _ => h * 0.75 * if m.rotate { 1.0 } else { long },
            }
        }
    }
}

/// Each shape's fill and outline as areas in its own units (curves kept), with their paints and
/// whether they fill by winding (outlines) or even-odd (fills).
fn shape_areas(shapes: &[MotifShape], paints: &[(Paint, Option<Paint>)], tol: f64) -> Vec<(BezPath, Paint, bool)> {
    let mut out = vec![];
    for (s, (fill, line)) in shapes.iter().zip(paints) {
        let path = s.path.to_bez();
        if !fill.is_none() {
            out.push((path.clone(), fill.clone(), false));
        }
        if let (Some((_, sw)), Some(lp)) = (&s.stroke, line) {
            if *sw > 0.0 && !lp.is_none() {
                let pen = kurbo::Stroke::new(*sw).with_caps(kurbo::Cap::Butt).with_join(kurbo::Join::Miter).with_miter_limit(4.0);
                let area = kurbo::stroke(path.elements().iter().copied(), &pen, &kurbo::StrokeOpts::default(), tol.max(1e-6));
                out.push((area, lp.clone(), true));
            }
        }
    }
    out
}

/// Areas as polygons, each with its paint and fill rule.
type Flat = Vec<(Vec<Vec<Point>>, Paint, bool)>;

/// Areas as polygons within `tol`, each straight piece cut into steps no longer than `step` (so
/// they bend with the line).
fn flatten(areas: &[(BezPath, Paint, bool)], tol: f64, step: f64) -> Flat {
    let step = step.max(1e-9);
    areas
        .iter()
        .map(|(b, p, nz)| {
            let mut polys: Vec<Vec<Point>> = vec![];
            kurbo::flatten(b.elements().iter().copied(), tol.max(1e-7), |el| match el {
                PathEl::MoveTo(q) => polys.push(vec![q]),
                PathEl::LineTo(q) => {
                    if let Some(v) = polys.last_mut() {
                        let from = *v.last().unwrap_or(&q);
                        let n = ((from.x - q.x).abs().max((from.y - q.y).abs()) / step).ceil().clamp(1.0, 4000.0) as usize;
                        for j in 1..=n {
                            v.push(from.lerp(q, j as f64 / n as f64));
                        }
                    }
                }
                _ => {}
            });
            polys.retain(|v| v.len() >= 3);
            (polys, p.clone(), *nz)
        })
        .collect()
}

/// Flattened areas moved by `map` (each point), as pieces.
fn bend_out(out: &mut Vec<MotifPiece>, flat: &Flat, map: &dyn Fn(Point) -> Point) {
    for (polys, paint, nz) in flat {
        let mut b = BezPath::new();
        for poly in polys {
            for (i, q) in poly.iter().enumerate() {
                let p = map(*q);
                if i == 0 {
                    b.move_to(p);
                } else {
                    b.line_to(p);
                }
            }
            b.close_path();
        }
        if !b.elements().is_empty() {
            out.push(MotifPiece::Area(b, paint.clone(), *nz));
        }
    }
}

fn is_closed(t: &Track) -> bool {
    t.pts.len() > 2 && t.pts[0].distance(t.pts[t.pts.len() - 1]) < 1e-6
}

/// Caligrafía: the line drawn with the pen (its angle and roundness the line's own pen, as
/// adjusted on the Lienzo; when one varies, at random or with the pressure, it changes along the
/// line).
fn pen_pieces(local: &BezPath, st: &StrokeStyle, p: &PenSet, seed: u32) -> Vec<MotifPiece> {
    let base = st.nib.unwrap_or(Nib { angle: p.angle.a, thin: p.round.a / 100.0 });
    let closed = local.elements().iter().any(|e| matches!(e, PathEl::ClosePath));
    let varies = [p.angle, p.round, p.size].iter().any(|v| v.mode != VaryMode::Fixed);
    let area = if varies {
        varying_outline(local, st, base, p, line_seed(local, seed))
    } else {
        let pen = StrokeStyle { nib: Some(Nib { angle: base.angle, thin: base.thin.clamp(0.02, 1.0) }), width: st.width * p.size.a.max(1.0) / 100.0, align: StrokeAlign::Center, motif: None, ..st.clone() };
        crate::strokes::stroke_area(local, &pen, 4.0, closed)
    };
    area.map(|a| vec![MotifPiece::Area(a, st.paint.clone(), true)]).unwrap_or_default()
}

/// A smooth random number along a line: a new value at each whole `x`, blended between them
/// (-1..1; the same for the same seed).
fn noise(seed: u32, x: f64) -> f64 {
    let at = |k: i64| {
        let mut h = (seed as u64 ^ 0x5851_f42d_4c95_7f2d).wrapping_add((k as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15));
        h ^= h >> 33;
        h = h.wrapping_mul(0xff51_afd7_ed55_8ccd);
        h ^= h >> 33;
        (h % 20_001) as f64 / 10_000.0 - 1.0
    };
    let (i, f) = (x.floor(), x - x.floor());
    let s = f * f * (3.0 - 2.0 * f);
    at(i as i64) * (1.0 - s) + at(i as i64 + 1) * s
}

/// How hard the pen pressed along the line (0..1): its pressure as the line keeps it in its
/// variable width (the widest point the hardest); 0.5 all along without one.
fn pressure_at(points: Option<&[WidthPoint]>, t: f64) -> f64 {
    match points {
        Some(v) if !v.is_empty() => {
            let peak = v.iter().map(|p| p.w).fold(0.0, f64::max);
            if peak > 1e-9 {
                (width_at(v, t) / peak).clamp(0.0, 1.0)
            } else {
                0.5
            }
        }
        _ => 0.5,
    }
}

/// The pen's outline when its angle, roundness or size vary along the line (at random, or with
/// the pressure): the line is sampled all along (straight stretches too) and each place has its
/// own pen. Corners keep the width, as the line's own pen does.
fn varying_outline(local: &BezPath, st: &StrokeStyle, base: Nib, p: &PenSet, seed: u32) -> Option<BezPath> {
    let points = st.width_points();
    let pressure = [p.angle, p.round, p.size].iter().any(|v| v.mode == VaryMode::Pressure);
    // Random values change about every three line widths.
    let period = (st.width * 3.0).max(0.5);
    let tol = (st.width * 0.05).clamp(0.05, 0.5);
    let val = |v: &Vary, at: f64, salt: u32, s: f64, t: f64| match v.mode {
        VaryMode::Fixed => at,
        VaryMode::Pressure => at + v.b * (2.0 * pressure_at(points.as_deref(), t) - 1.0),
        VaryMode::Random => at + v.b * noise(seed ^ salt, s / period),
    };
    let mut out = BezPath::new();
    for t in Track::of(local, tol) {
        let closed = is_closed(&t);
        let total = t.len().max(1e-9);
        // The points, with more along the straight stretches.
        let step = (period / 6.0).max(tol);
        let (mut pts, mut at) = (vec![t.pts[0]], vec![0.0]);
        for i in 1..t.pts.len() {
            let k = (t.pts[i - 1].distance(t.pts[i]) / step).ceil().max(1.0) as usize;
            for j in 1..=k {
                let f = j as f64 / k as f64;
                pts.push(t.pts[i - 1].lerp(t.pts[i], f));
                at.push(t.at[i - 1] + (t.at[i] - t.at[i - 1]) * f);
            }
        }
        if closed {
            pts.pop();
            at.pop();
        }
        let n = pts.len();
        if n < 2 {
            continue;
        }
        let dir = |i: usize, j: usize| {
            let d = pts[j] - pts[i];
            if d.hypot() > 1e-12 {
                d.normalize()
            } else {
                Vec2::new(1.0, 0.0)
            }
        };
        // The pen's width across the line at point `i`, the line going `d`.
        let width_at_pt = |i: usize, d: Vec2| {
            let (s, tt) = (at[i], at[i] / total);
            let ang = val(&p.angle, base.angle, 1, s, tt).to_radians();
            let r = (val(&p.round, base.thin * 100.0, 2, s, tt) / 100.0).clamp(0.02, 1.0);
            let k = (val(&p.size, p.size.a, 3, s, tt) / 100.0).max(0.01);
            let profile = if pressure { 1.0 } else { points.as_deref().map(|v| width_at(v, tt)).unwrap_or(1.0) };
            st.width * k * profile.max(0.0) * (r + (1.0 - r) * (d.y.atan2(d.x) - ang).sin().abs())
        };
        let (mut left, mut right) = (vec![], vec![]);
        for i in 0..n {
            let prev = if i > 0 { Some(i - 1) } else if closed { Some(n - 1) } else { None };
            let next = if i + 1 < n { Some(i + 1) } else if closed { Some(0) } else { None };
            let c = pts[i];
            match (prev.map(|q| dir(q, i)), next.map(|q| dir(i, q))) {
                (Some(a), Some(b)) => {
                    let (na, nb) = (Vec2::new(-a.y, a.x), Vec2::new(-b.y, b.x));
                    let mid = a + b;
                    let w = width_at_pt(i, if mid.hypot() > 1e-9 { mid.normalize() } else { b });
                    let m = na + nb;
                    let ml = m.hypot();
                    let cos_half = if ml > 1e-9 { (m / ml).dot(na) } else { 0.0 };
                    if cos_half > 0.3 {
                        let off = m / ml * (w / 2.0 / cos_half);
                        left.push(c + off);
                        right.push(c - off);
                    } else {
                        // Very sharp: bevelled.
                        left.push(c + na * (w / 2.0));
                        left.push(c + nb * (w / 2.0));
                        right.push(c - na * (w / 2.0));
                        right.push(c - nb * (w / 2.0));
                    }
                }
                (Some(a), None) | (None, Some(a)) => {
                    let nn = Vec2::new(-a.y, a.x);
                    let w = width_at_pt(i, a);
                    left.push(c + nn * (w / 2.0));
                    right.push(c - nn * (w / 2.0));
                }
                (None, None) => {}
            }
        }
        if left.is_empty() {
            continue;
        }
        let mut ring = |v: &[Point]| {
            for (k, q) in v.iter().enumerate() {
                if k == 0 {
                    out.move_to(*q);
                } else {
                    out.line_to(*q);
                }
            }
            out.close_path();
        };
        if closed {
            // Two rings, one each way round: the band between them is the line (non-zero).
            ring(&left);
            right.reverse();
            ring(&right);
        } else {
            right.reverse();
            left.extend(right);
            ring(&left);
        }
    }
    (!out.elements().is_empty()).then_some(out)
}

/// Difusión: copies along the line, each one's size, distance to the next, distance from the
/// line and turn fixed or random.
fn spray_pieces(local: &BezPath, st: &StrokeStyle, s: &SpraySet, m: &Motif, tol: f64) -> Vec<MotifPiece> {
    let w = st.width.max(0.05);
    let (mw0, mh0) = (m.w.max(1e-6), m.h.max(1e-6));
    let ink = st.paint.main_color();
    let own = paints(&m.shapes, s.colorize, ink, s.key);
    // The shapes' areas once, fine enough for the largest copy.
    let largest = w * s.size.a.max(s.size.b).max(1.0) / 100.0 / mh0;
    let areas = shape_areas(&m.shapes, &own, tol / largest.max(1e-9));
    let mut rng = Rng::new(line_seed(local, m.seed));
    let mut out = vec![];
    for t in Track::of(local, (w * 0.05).clamp(0.02, 0.5)) {
        let l = t.len();
        let mut at = -1.0;
        let mut guard = 0;
        while guard < 20_000 {
            guard += 1;
            let h = (w * s.size.between(&mut rng) / 100.0).max(0.01);
            let len = h * mw0 / mh0;
            if at < 0.0 {
                at = len / 2.0;
            }
            if at > l {
                break;
            }
            let (p, d) = t.point(at);
            let across = s.scatter.between(&mut rng) / 100.0 * h;
            let turn = s.rotation.between(&mut rng).to_radians() + if s.to_path { d.y.atan2(d.x) } else { 0.0 };
            let nrm = Vec2::new(-d.y, d.x);
            let xf = Affine::translate((p + nrm * across).to_vec2()) * Affine::rotate(turn) * Affine::scale(h / mh0) * Affine::translate((-mw0 / 2.0, -mh0 / 2.0));
            if m.image.is_some() {
                out.push(MotifPiece::Copy(xf));
            }
            for (b, paint, nz) in &areas {
                let mut b = b.clone();
                b.apply_affine(xf);
                out.push(MotifPiece::Area(b, paint.clone(), *nz));
            }
            at += (s.spacing.between(&mut rng) / 100.0 * len).max(len * 0.05).max(0.2);
        }
    }
    out
}

/// The art as it goes along the line: from its own units to its turned and flipped ones, and its
/// box there (along, across).
pub fn art_frame(w: f64, h: f64, a: &ArtSet) -> (Affine, f64, f64) {
    let (turn, aw, ah) = match a.dir {
        ArtDir::Right => (Affine::IDENTITY, w, h),
        ArtDir::Left => (Affine::new([-1.0, 0.0, 0.0, -1.0, w, h]), w, h),
        ArtDir::Down => (Affine::new([0.0, -1.0, 1.0, 0.0, 0.0, w]), h, w),
        ArtDir::Up => (Affine::new([0.0, 1.0, -1.0, 0.0, h, 0.0]), h, w),
    };
    let fa = if a.flip_along { Affine::new([-1.0, 0.0, 0.0, 1.0, aw, 0.0]) } else { Affine::IDENTITY };
    let fc = if a.flip_across { Affine::new([1.0, 0.0, 0.0, -1.0, 0.0, ah]) } else { Affine::IDENTITY };
    (fc * fa * turn, aw, ah)
}

/// Arte: the art bent along the whole line (each part of it), as long as it; its height as
/// «Ancho» says, or kept in proportion; between guides only the middle stretches.
fn art_pieces(local: &BezPath, st: &StrokeStyle, a: &ArtSet, m: &Motif, tol: f64) -> Vec<MotifPiece> {
    let w = st.width.max(0.05);
    let ink = st.paint.main_color();
    let own = paints(&m.shapes, a.colorize, ink, a.key);
    let (turn, aw, ah) = art_frame(m.w.max(1e-6), m.h.max(1e-6), a);
    let mut out = vec![];
    for t in Track::of(local, (w * 0.05).clamp(0.02, 0.5)) {
        let l = t.len();
        if l < 1e-6 {
            continue;
        }
        let h = if a.fit == ArtFit::Proportional { l * ah / aw } else { m.size.max(0.02) * w };
        let k = h / ah;
        let fine = (tol / k).max(aw * 1e-5);
        let mut areas = shape_areas(&m.shapes, &own, fine);
        for (b, ..) in &mut areas {
            b.apply_affine(turn);
        }
        let flat = flatten(&areas, fine, aw / 64.0);
        let [g0, g1] = [a.guides[0].min(a.guides[1]) * aw, a.guides[0].max(a.guides[1]) * aw];
        let guided = a.fit == ArtFit::Guides && g1 - g0 > aw * 0.01 && (g0 + (aw - g1)) * k < l * 0.9;
        let along = |x: f64| -> f64 {
            if guided {
                let (head, tail) = (g0 * k, (aw - g1) * k);
                if x <= g0 {
                    x * k
                } else if x >= g1 {
                    l - (aw - x) * k
                } else {
                    head + (x - g0) / (g1 - g0) * (l - head - tail)
                }
            } else {
                x / aw * l
            }
        };
        let b = Bend::new(&t, 0.0, l, if a.ease { h * 0.5 } else { h * 0.04 }, is_closed(&t));
        bend_out(&mut out, &flat, &|q| b.place(along(q.x), (q.y - ah / 2.0) * k));
    }
    out
}

/// Where a bristle sits across the brush (in brush widths from its middle) for `u` (-1..1 across
/// it), and how far back from the line's start and end it begins and stops (in shares of the
/// bristles' trail), as the brush's shape has it.
fn bristle_place(shape: BristleShape, u: f64, rng: &mut Rng) -> (f64, f64, f64) {
    let j = rng.next() * 0.3;
    let a = u.abs();
    let round = |u: f64| 0.5 * u.signum() * u.abs().powf(1.5);
    let curve = 1.0 - (1.0 - a * a).max(0.0).sqrt();
    match shape {
        BristleShape::RoundPoint => (round(u), a.powf(0.8) + j, a.powf(0.8) + j),
        BristleShape::RoundBlunt => (round(u), j * 0.4, j * 0.4),
        BristleShape::RoundCurve => (round(u), curve + j, curve + j),
        BristleShape::RoundAngle => (round(u), (u + 1.0) / 2.0 + j, (1.0 - u) / 2.0 + j),
        BristleShape::FlatPoint => (0.5 * u, a.powf(0.8) + j, a.powf(0.8) + j),
        BristleShape::FlatBlunt => (0.5 * u, j * 0.4, j * 0.4),
        BristleShape::FlatCurve => (0.5 * u, curve + j, curve + j),
        BristleShape::FlatAngle => (0.5 * u, (u + 1.0) / 2.0 + j, (1.0 - u) / 2.0 + j),
        BristleShape::Fan => (0.75 * u, curve * 0.6 + j, curve * 0.6 + j),
        BristleShape::CatTongue => (0.45 * u.signum() * a.powf(1.2), a.powf(1.5) * 1.2 + j, a.powf(1.5) * 1.2 + j),
    }
}

/// Pincel: many thin see-through strokes along the line, as a bristle brush leaves them: spread
/// across it as its shape has them, starting and stopping by the brush's tip, wandering as
/// soft as they are.
fn bristle_pieces(local: &BezPath, st: &StrokeStyle, b: &BristleSet, seed: u32) -> Vec<MotifPiece> {
    let ink = st.paint.main_color().unwrap_or(Rgba::BLACK);
    let diam = (st.width * b.size / 100.0).max(0.1);
    let fan = b.shape == BristleShape::Fan;
    let n = ((5.0 + b.density.clamp(1.0, 100.0) / 100.0 * 55.0) * if fan { 0.6 } else { 1.0 }).round() as usize;
    let thick = diam * (0.015 + b.thickness.clamp(1.0, 100.0) / 100.0 * 0.16);
    let opacity = (b.opacity.clamp(1.0, 100.0) / 100.0) as f32;
    let soft = 1.0 - b.stiffness.clamp(1.0, 100.0) / 100.0;
    let trail = diam * b.length.clamp(25.0, 300.0) / 100.0 * 0.6;
    let mut rng = Rng::new(line_seed(local, seed));
    let taper = [WidthPoint::new(0.0, 0.25), WidthPoint::new(0.1, 1.0), WidthPoint::new(0.9, 1.0), WidthPoint::new(1.0, 0.25)];
    let mut out = vec![];
    for t in Track::of(local, (diam * 0.04).clamp(0.05, 0.5)) {
        let l = t.len();
        if l < 1e-6 {
            continue;
        }
        let closed = is_closed(&t);
        let bend = Bend::new(&t, 0.0, l, diam * 0.35, closed);
        for i in 0..n {
            let u = ((i as f64 + 0.5) / n as f64 * 2.0 - 1.0 + (rng.next() - 0.5) * 1.6 / n as f64).clamp(-1.0, 1.0);
            let (o, cut0, cut1) = bristle_place(b.shape, u, &mut rng);
            // The trail never takes more than a third of a short line.
            let tr = trail.min(l / 3.0);
            let (s0, s1) = if closed { (0.0, l) } else { (cut0 * tr, l - cut1 * tr) };
            if s1 - s0 < diam * 0.15 {
                continue;
            }
            let step = (diam / 6.0).clamp(0.3, 4.0);
            let k = ((s1 - s0) / step).ceil().clamp(2.0, 20_000.0) as usize;
            let amp = diam * 0.14 * soft * (0.3 + rng.next());
            let wave = diam * (1.2 + 2.5 * rng.next());
            let phase = rng.next() * std::f64::consts::TAU;
            let mut poly = BezPath::new();
            for q in 0..=k {
                let s = s0 + (s1 - s0) * q as f64 / k as f64;
                let across = o * diam + amp * (s / wave * std::f64::consts::TAU + phase).sin();
                let p = bend.place(s, across);
                if q == 0 {
                    poly.move_to(p);
                } else {
                    poly.line_to(p);
                }
            }
            let width = thick * (0.6 + 0.8 * rng.next());
            let area = crate::strokes::variable_outline(&poly, width, Some(&taper), None);
            let alpha = (ink.a * opacity * (0.45 + 0.55 * rng.next() as f32)).clamp(0.02, 1.0);
            out.push(MotifPiece::Area(area, Paint::Solid(ink.with_a(alpha)), true));
        }
    }
    out
}

/// A tile ready to lay: its areas in its own units (coloured, flipped), as polygons fine enough to
/// bend, and its box.
struct Laid {
    w: f64,
    h: f64,
    flat: Flat,
}

/// A sharp turn of a line: where along it, where it is, and the ways in and out.
struct Corner {
    s: f64,
    at: Point,
    d0: Vec2,
    d1: Vec2,
}

impl Corner {
    /// Turning to the tiles' bottom side: the tiles' top runs round its outside.
    fn outer(&self) -> bool {
        self.d0.cross(self.d1) > 0.0
    }
    fn turn(&self) -> f64 {
        self.d0.cross(self.d1).atan2(self.d0.dot(self.d1))
    }
}

/// A track's sharp turns (a closed one's start too).
fn corners_of(t: &Track) -> Vec<Corner> {
    let unit = |v: Vec2| if v.hypot() > 1e-9 { Some(v.normalize()) } else { None };
    let n = t.pts.len();
    let mut out = vec![];
    if is_closed(t) && n > 3 {
        if let (Some(d0), Some(d1)) = (unit(t.pts[n - 1] - t.pts[n - 2]), unit(t.pts[1] - t.pts[0])) {
            if d0.dot(d1) < 0.9 {
                out.push(Corner { s: 0.0, at: t.pts[0], d0, d1 });
            }
        }
    }
    for i in 1..n.saturating_sub(1) {
        if let (Some(d0), Some(d1)) = (unit(t.pts[i] - t.pts[i - 1]), unit(t.pts[i + 1] - t.pts[i])) {
            if d0.dot(d1) < 0.9 {
                out.push(Corner { s: t.at[i], at: t.pts[i], d0, d1 });
            }
        }
    }
    out
}

/// A closed track started over at its first sharp turn (so a corner tile can go there).
fn from_corner(t: Track) -> Track {
    if !is_closed(&t) {
        return t;
    }
    let cs = corners_of(&t);
    if cs.is_empty() || cs[0].s <= 1e-9 {
        return t;
    }
    let Some(i) = t.at.iter().position(|a| (*a - cs[0].s).abs() < 1e-9) else { return t };
    let n = t.pts.len();
    let mut pts: Vec<Point> = t.pts[i..n - 1].to_vec();
    pts.extend_from_slice(&t.pts[..=i]);
    let mut at = vec![0.0];
    for k in 1..pts.len() {
        at.push(at[k - 1] + pts[k - 1].distance(pts[k]));
    }
    Track { pts, at }
}

/// How the side tiles end at a corner with its own tile, so the corner tile fills exactly what's
/// left at any angle (asked for on 2026-12-29: the corners didn't fit): the incoming tiles' end
/// and the outgoing ones' start stay square to the line on the corner's outer side, half the
/// band's height from the corner, and on its inner side reach where the band's inner edges meet
/// (its inner mitre). How much further along the line the incoming tiles' inner end goes, how much
/// the outgoing ones' inner start does (each at most `room` back), and the inner side's sign
/// (+1: across the line's left, as `bend.place` measures it).
fn corner_ends(c: &Corner, h2: f64, room: f64) -> (f64, f64, f64) {
    let (d0, d1) = (c.d0, c.d1);
    let (n0, n1) = (Vec2::new(-d0.y, d0.x), Vec2::new(-d1.y, d1.x));
    let sg = if c.outer() { 1.0 } else { -1.0 };
    // p + sg·h2·n0 + t0·d0 = p + sg·h2·n1 + t1·d1.
    let r = (n1 - n0) * (sg * h2);
    let det = -d0.x * d1.y + d1.x * d0.y;
    if det.abs() < 1e-9 {
        return (0.0, 0.0, sg);
    }
    let t0 = (-r.x * d1.y + d1.x * r.y) / det;
    let t1 = (d0.x * r.y - d0.y * r.x) / det;
    // A tile is squeezed at most `room` on its inner side (sharp corners); it stretches toward the
    // corner at most the band's height (gentle ones need less than half of it).
    let room = room.max(0.0);
    ((t0 + h2).clamp(-room, 2.0 * h2), (t1 - h2).clamp(-2.0 * h2, room), sg)
}

/// For the checks: at a corner turning `turn_deg` degrees (positive: an outer corner), how far
/// apart the incoming tiles' inner end and the outgoing ones' inner start are, and how far the
/// corner tile's inner corner is from them (both 0 when they fit edge to edge).
pub(crate) fn corner_fit(turn_deg: f64) -> (f64, f64) {
    let a = turn_deg.to_radians();
    let c = Corner { s: 10.0, at: Point::new(5.0, 7.0), d0: Vec2::new(1.0, 0.0), d1: Vec2::new(a.cos(), a.sin()) };
    let h2 = 1.5;
    let ends = corner_ends(&c, h2, 100.0);
    let (din, dout, sg) = ends;
    let (n0, n1) = (Vec2::new(0.0, 1.0), Vec2::new(-c.d1.y, c.d1.x));
    let e_in = c.at + c.d0 * (-h2 + din) + n0 * (sg * h2);
    let e_out = c.at + c.d1 * (h2 + dout) + n1 * (sg * h2);
    let q = corner_quad(&c, h2, ends);
    let inner = if c.outer() { q[2] } else { q[0] };
    (e_in.distance(e_out), inner.distance(e_in))
}

/// Where a corner tile's box goes round a corner: its top-left, top-right, bottom-left and
/// bottom-right, the incoming tiles meeting its left side and the outgoing ones its bottom side
/// (outer corners) or its top side (inner ones). `h2`: half the tiles' height; `ends`: how the
/// side tiles end there (`corner_ends`), whose inner ends it meets.
fn corner_quad(c: &Corner, h2: f64, ends: (f64, f64, f64)) -> [Point; 4] {
    let (d0, d1) = (c.d0, c.d1);
    let (n0, n1) = (Vec2::new(-d0.y, d0.x), Vec2::new(-d1.y, d1.x));
    let p = c.at;
    let (din, dout, sg) = ends;
    // Where the incoming tiles' inner end and the outgoing ones' inner start are (the same point
    // unless one was held back).
    let inner = (p + d0 * (-h2 + din) + n0 * (sg * h2)).midpoint(p + d1 * (h2 + dout) + n1 * (sg * h2));
    let mitre = |sign: f64| {
        let s = n0 + n1;
        let d = 1.0 + n0.dot(n1);
        if d > 0.25 {
            p + s * (sign * h2 / d)
        } else if s.hypot() > 1e-6 {
            p + s.normalize() * (sign * h2 * 2.0)
        } else {
            p + d0 * (h2 * 2.0)
        }
    };
    if c.outer() {
        let p00 = p - d0 * h2 - n0 * h2;
        let p11 = p + d1 * h2 - n1 * h2;
        [p00, mitre(-1.0), inner, p11]
    } else {
        let p01 = p - d0 * h2 + n0 * h2;
        let p10 = p + d1 * h2 + n1 * h2;
        [inner, p10, p01, mitre(1.0)]
    }
}

/// Mosaico: along each stretch between corners, side tiles one after another, bent along it (as
/// «Encaje» says); the corner tiles in the corners (without one, the side tiles meet on the
/// corner's mitre); the start and end tiles at an open line's ends.
fn tile_pieces(local: &BezPath, st: &StrokeStyle, ts: &TileSet, m: &Motif, tol: f64) -> Vec<MotifPiece> {
    let w = st.width.max(0.05);
    let Some(reference) = ts.reference() else { return vec![] };
    // The band's height, and tile units to the line's (the same for every tile).
    let big_h = m.size.max(0.02) * w;
    let k = big_h / reference.h.max(1e-6);
    let ink = st.paint.main_color();
    let key = ts.key.or_else(|| ts.tiles().find_map(|t| first_colour(&t.shapes)));
    let ready = |tile: &Tile, flips: bool, corner: bool| -> Laid {
        let (tw, th) = (tile.w.max(1e-6), tile.h.max(1e-6));
        let own = paints(&tile.shapes, ts.colorize, ink, key);
        let fine = (tol / k).max(tw.max(th) * 1e-5);
        let mut areas = shape_areas(&tile.shapes, &own, fine);
        if flips && (ts.flip_along || ts.flip_across) {
            let (fx, fy) = (if ts.flip_along { -1.0 } else { 1.0 }, if ts.flip_across { -1.0 } else { 1.0 });
            let f = Affine::new([fx, 0.0, 0.0, fy, if ts.flip_along { tw } else { 0.0 }, if ts.flip_across { th } else { 0.0 }]);
            for (b, ..) in &mut areas {
                b.apply_affine(f);
            }
        }
        let step = if corner { tw.min(th) / 16.0 } else { tw / 48.0 };
        Laid { w: tw, h: th, flat: flatten(&areas, fine, step) }
    };
    let side = ts.side.as_ref().map(|t| ready(t, true, false));
    let start = ts.start.as_ref().map(|t| ready(t, true, false));
    let end = ts.end.as_ref().map(|t| ready(t, true, false));
    let outer = ts.outer.as_ref().map(|t| ready(t, false, true));
    let inner = ts.inner.as_ref().map(|t| ready(t, false, true));
    let mut out = vec![];
    let mut corner_out = vec![];
    for t in Track::of(local, (w * 0.05).clamp(0.02, 0.5)) {
        let t = from_corner(t);
        let l = t.len();
        if l < 1e-6 {
            continue;
        }
        let closed = is_closed(&t);
        let corners = corners_of(&t);
        let at_start = corners.iter().find(|c| c.s <= 1e-6);
        let between: Vec<&Corner> = corners.iter().filter(|c| c.s > 1e-6 && c.s < l - 1e-6).collect();
        let tile_at = |c: &Corner| if c.outer() { outer.as_ref() } else { inner.as_ref() };
        let mut bounds = vec![0.0];
        bounds.extend(between.iter().map(|c| c.s));
        bounds.push(l);
        let n = bounds.len() - 1;
        let whole = closed && corners.is_empty();
        for si in 0..n {
            let (a, b) = (bounds[si], bounds[si + 1]);
            let span = b - a;
            if span < 1e-6 {
                continue;
            }
            let c0 = if si == 0 { at_start.filter(|_| closed) } else { Some(between[si - 1]) };
            let c1 = if si + 1 == n { at_start.filter(|_| closed) } else { Some(between[si]) };
            let (t0, t1) = (c0.and_then(tile_at), c1.and_then(tile_at));
            let mut s0 = a + if t0.is_some() { big_h / 2.0 } else { 0.0 };
            let mut s1 = b - if t1.is_some() { big_h / 2.0 } else { 0.0 };
            let bend = Bend::new(&t, a, b, big_h * 0.5, whole);
            // At a corner without its tile the tiles meet on its mitre: a place across the line
            // slides along it there, less and less over about a tile.
            let half_tan = |x: f64| (x / 2.0).tan().clamp(-2.5, 2.5);
            let m0 = match (c0, t0) {
                (Some(c), None) => half_tan(c.turn()),
                _ => 0.0,
            };
            let m1 = match (c1, t1) {
                (Some(c), None) => -half_tan(c.turn()),
                _ => 0.0,
            };
            let one = side.as_ref().map(|s| s.w * k).unwrap_or(big_h);
            let fade = |mm: f64| one.max(1.5 * big_h * mm.abs()).min(span * 0.5).max(1e-9);
            let (f0, f1) = (fade(m0), fade(m1));
            // At a corner with its own tile the side tiles end slanted, square on its outer side
            // and out to the band's inner mitre on its inner one (`corner_ends`), less and less
            // over the tile next to it.
            let h2 = big_h / 2.0;
            let room = 0.9 * one.min(span * 0.5);
            let start_end = match (c0, t0) {
                (Some(c), Some(_)) => {
                    let (_, dout, sg) = corner_ends(c, h2, room);
                    (dout, sg)
                }
                _ => (0.0, 0.0),
            };
            let end_end = match (c1, t1) {
                (Some(c), Some(_)) => {
                    let (din, _, sg) = corner_ends(c, h2, room);
                    (din, sg)
                }
                _ => (0.0, 0.0),
            };
            let (from, to) = (s0 - a, s1 - a);
            let fl = one.min(span * 0.5).max(1e-9);
            let lay = |out: &mut Vec<MotifPiece>, tile: &Laid, p0: f64, p1: f64| {
                bend_out(out, &tile.flat, &|q| {
                    let s = p0 - a + q.x / tile.w * (p1 - p0);
                    let across = (q.y - tile.h / 2.0) * k;
                    let slide = across * (m0 * (1.0 - s / f0).max(0.0) + m1 * (1.0 - (span - s) / f1).max(0.0));
                    // How far toward the inner side a place is (0 on the outer edge, 1 on the inner).
                    let inward = |sg: f64| ((sg * across / h2.max(1e-9)) + 1.0) / 2.0;
                    let slant = start_end.0 * inward(start_end.1).clamp(0.0, 1.0) * (1.0 - (s - from) / fl).clamp(0.0, 1.0) + end_end.0 * inward(end_end.1).clamp(0.0, 1.0) * (1.0 - (to - s) / fl).clamp(0.0, 1.0);
                    bend.place(s + slide + slant, across)
                });
            };
            if !closed && si == 0 {
                if let Some(tile) = &start {
                    let len = tile.w * k;
                    lay(&mut out, tile, s0, s0 + len);
                    s0 += len;
                }
            }
            if !closed && si + 1 == n {
                if let Some(tile) = &end {
                    let len = tile.w * k;
                    lay(&mut out, tile, s1 - len, s1);
                    s1 -= len;
                }
            }
            let Some(tile) = &side else { continue };
            let room = s1 - s0;
            if room <= 1e-6 {
                continue;
            }
            let len = tile.w * k;
            let gap = len * ts.spacing / 100.0;
            let unit = (len + gap).max(len * 0.05).max(1e-6);
            let count = |x: f64| x.clamp(0.0, 50_000.0) as usize;
            let arcs: Vec<(f64, f64)> = match ts.fit {
                TileFit::Stretch => {
                    let n = count(((room + gap) / unit).round()).max(1);
                    let f = room / (n as f64 * unit - gap).max(1e-9);
                    (0..n).map(|i| (s0 + i as f64 * unit * f, s0 + i as f64 * unit * f + len * f)).collect()
                }
                TileFit::AddSpace => {
                    let n = count(((room + gap) / unit).floor());
                    match n {
                        0 => vec![],
                        1 => vec![(s0 + (room - len) / 2.0, s0 + (room + len) / 2.0)],
                        _ => {
                            let g = (room - n as f64 * len) / (n - 1) as f64;
                            (0..n).map(|i| (s0 + i as f64 * (len + g), s0 + i as f64 * (len + g) + len)).collect()
                        }
                    }
                }
                TileFit::Approximate => {
                    let n = count(((room + gap) / unit).round()).max(1);
                    let from = s0 + (room - (n as f64 * unit - gap)) / 2.0;
                    (0..n).map(|i| (from + i as f64 * unit, from + i as f64 * unit + len)).collect()
                }
            };
            for (p0, p1) in arcs {
                lay(&mut out, tile, p0, p1);
            }
        }
        // The corner tiles, over the side tiles, meeting their ends (as `corner_ends` made them,
        // held back as far as on the shorter of the two stretches beside the corner).
        let one = side.as_ref().map(|s| s.w * k).unwrap_or(big_h);
        let stretch_around = |c: &Corner| {
            let i = bounds.iter().position(|b| (*b - c.s).abs() < 1e-9);
            let before = i.filter(|&i| i > 0).map(|i| bounds[i] - bounds[i - 1]).unwrap_or_else(|| bounds.last().copied().unwrap_or(0.0) - bounds[bounds.len().saturating_sub(2)]);
            let after = i.filter(|&i| i + 1 < bounds.len()).map(|i| bounds[i + 1] - bounds[i]).unwrap_or(bounds.get(1).copied().unwrap_or(0.0));
            (before, after)
        };
        for c in &corners {
            let Some(tile) = tile_at(c) else { continue };
            let (before, after) = stretch_around(c);
            let h2 = big_h / 2.0;
            let din = corner_ends(c, h2, 0.9 * one.min(before * 0.5)).0;
            let dout = corner_ends(c, h2, 0.9 * one.min(after * 0.5)).1;
            let sg = if c.outer() { 1.0 } else { -1.0 };
            let [p00, p10, p01, p11] = corner_quad(c, h2, (din, dout, sg));
            bend_out(&mut corner_out, &tile.flat, &|q| {
                let (u, v) = ((q.x / tile.w).clamp(-0.5, 1.5), (q.y / tile.h).clamp(-0.5, 1.5));
                p00.lerp(p10, u).lerp(p01.lerp(p11, u), v)
            });
        }
    }
    out.extend(corner_out);
    out
}

// ---------------------------------------------------------------------------------------------
// The motifs offered

/// A rosette in a 1 × 1 box (the outer corner tile of «Marco de cuentas»).
fn rosette() -> Vec<MotifShape> {
    let mut petals = BezPath::new();
    for i in 0..8 {
        let a = i as f64 * std::f64::consts::FRAC_PI_4;
        petals.extend(kurbo::Ellipse::new((0.5 + 0.22 * a.cos(), 0.5 + 0.22 * a.sin()), (0.2, 0.09), a).to_path(0.002));
    }
    vec![
        MotifShape { path: VPath::from_bez(&kurbo::Rect::new(0.04, 0.04, 0.96, 0.96).to_path(0.01)), fill: Paint::Solid(Rgba::hex(0xF3E3C3)), stroke: Some((Paint::Solid(Rgba::hex(0x8C5A2B)), 0.04)) },
        MotifShape { path: VPath::from_bez(&petals), fill: Paint::Solid(Rgba::hex(0xC0392B)), stroke: None },
        MotifShape { path: VPath::from_bez(&kurbo::Circle::new((0.5, 0.5), 0.1).to_path(0.002)), fill: Paint::Solid(Rgba::hex(0xF1C40F)), stroke: None },
    ]
}

/// A bead between two bands in a 1 × 1 box (the side tile of «Marco de cuentas»).
fn bead() -> Vec<MotifShape> {
    let band = |y: f64| MotifShape { path: VPath::from_bez(&kurbo::Rect::new(0.0, y, 1.0, y + 0.08).to_path(0.01)), fill: Paint::Solid(Rgba::hex(0x8C5A2B)), stroke: None };
    vec![band(0.1), band(0.82), MotifShape { path: VPath::from_bez(&kurbo::Ellipse::new((0.5, 0.5), (0.32, 0.22), 0.0).to_path(0.002)), fill: Paint::Solid(Rgba::hex(0x2E86C1)), stroke: Some((Paint::Solid(Rgba::hex(0x1B4F72)), 0.03)) }]
}

/// A small square knot in a 1 × 1 box (the inner corner tile of «Marco de cuentas»).
fn knot() -> Vec<MotifShape> {
    vec![
        MotifShape { path: VPath::from_bez(&kurbo::Rect::new(0.1, 0.1, 0.9, 0.9).to_path(0.01)), fill: Paint::Solid(Rgba::hex(0x8C5A2B)), stroke: None },
        MotifShape { path: VPath::from_bez(&kurbo::Rect::new(0.32, 0.32, 0.68, 0.68).to_path(0.01)), fill: Paint::Solid(Rgba::hex(0xF1C40F)), stroke: None },
    ]
}

/// A rounded cap in a 0.6 × 1 box, open to the right (the start tile of «Marco de cuentas»; the
/// end tile is it mirrored).
fn cap(mirror: bool) -> Vec<MotifShape> {
    let b = BezPath::from_svg("M0.6 0.1 L0.45 0.1 C0.12 0.1 0.0 0.3 0.0 0.5 C0.0 0.7 0.12 0.9 0.45 0.9 L0.6 0.9 Z").unwrap_or_default();
    let b = if mirror { Affine::new([-1.0, 0.0, 0.0, 1.0, 0.6, 0.0]) * b } else { b };
    vec![MotifShape { path: VPath::from_bez(&b), fill: Paint::Solid(Rgba::hex(0x8C5A2B)), stroke: None }]
}

/// The motifs offered besides the older built-in ones: the calligraphic pen, three bristle
/// brushes and a Mosaico with its own corners, start and end.
pub fn more_builtins() -> Vec<Motif> {
    let pen = Motif { name: "Caligrafía (Plumilla)".into(), kit: Some(MotifKit::Pen(PenSet::default())), keep_line: false, tint: false, ..Motif::default() };
    let brush = |name: &str, shape: BristleShape, density: f64, opacity: f64| Motif { name: name.into(), kit: Some(MotifKit::Bristle(BristleSet { shape, density, opacity, ..BristleSet::default() })), tint: false, ..Motif::default() };
    let tile = |name: &str, shapes: Vec<MotifShape>, w: f64| Some(Tile { name: name.into(), shapes, w, h: 1.0 });
    let frame = TileSet { side: tile("Cuenta", bead(), 1.0), outer: tile("Roseta", rosette(), 1.0), inner: tile("Nudo", knot(), 1.0), start: tile("Remate", cap(false), 0.6), end: tile("Remate final", cap(true), 0.6), ..TileSet::default() };
    let mut frame = Motif { name: "Marco de cuentas".into(), kit: Some(MotifKit::Tiles(frame)), size: 5.0, tint: false, ..Motif::default() };
    sync_tiles(&mut frame);
    vec![pen, brush("Cerdas redondas", BristleShape::RoundPoint, 55.0, 70.0), brush("Cerdas planas", BristleShape::FlatBlunt, 70.0, 60.0), brush("Abanico seco", BristleShape::Fan, 40.0, 45.0), frame]
}

/// Every motif the list offers: the built-in ones (those the document changed, as it keeps them)
/// and then the document's own.
pub fn all_motifs(lib: &StrokeLibrary) -> Vec<Motif> {
    let mut out: Vec<Motif> = builtin_motifs().into_iter().chain(more_builtins()).collect();
    for m in &mut out {
        if let Some(own) = lib.motifs.iter().find(|x| x.name == m.name) {
            *m = own.clone();
        }
    }
    for own in &lib.motifs {
        if !out.iter().any(|m| m.name == own.name) {
            out.push(own.clone());
        }
    }
    out
}

/// The line's motif as the list shows it: its own, or the calligraphic pen it has without one.
pub fn shown_motif(st: &StrokeStyle) -> Option<Motif> {
    match (&st.motif, st.nib) {
        (Some(m), _) => Some(m.clone()),
        (None, Some(n)) => {
            let mut m = more_builtins().into_iter().next()?;
            m.kit = Some(MotifKit::Pen(pen_of(None, Some(n))));
            Some(m)
        }
        _ => None,
    }
}

/// A line with `m` along it (None: without a motif). Caligrafía puts its pen on the line; leaving
/// it (or a line's pen without a motif) takes the pen off.
pub fn put_motif(st: &mut StrokeStyle, m: Option<Motif>) {
    let was_pen = st.motif.is_none() || matches!(st.motif.as_ref().and_then(|m| m.kit.as_ref()), Some(MotifKit::Pen(_)));
    match m {
        Some(m) => {
            if let Some(MotifKit::Pen(p)) = &m.kit {
                st.nib = Some(Nib { angle: p.angle.a, thin: (p.round.a / 100.0).clamp(0.02, 1.0) });
            } else if was_pen {
                st.nib = None;
            }
            st.motif = Some(m);
        }
        None => {
            if was_pen {
                st.nib = None;
            }
            st.motif = None;
        }
    }
}

/// A line whose pen was taken off (a brush, a width or «Uniforme» chosen in «Pinceles») keeps no
/// Caligrafía motif.
pub fn drop_idle_pen(st: &mut StrokeStyle) {
    if st.nib.is_none() && matches!(st.motif.as_ref().and_then(|m| m.kit.as_ref()), Some(MotifKit::Pen(_))) {
        st.motif = None;
    }
}

/// Whether a line's motif follows the document's motif named `name`: it has that name and isn't
/// a copy of its own, changed for that line alone.
pub fn follows(m: &Motif, name: &str) -> bool {
    m.name == name && !m.own
}

/// `m` as a line's own copy: the changes made to the document's motif of that name don't reach it.
pub fn own_copy(m: &Motif) -> Motif {
    Motif { own: true, ..m.clone() }
}

/// A copy of `m` for the document's list: named «<nombre> copia» (with a number after it when that
/// name is taken), never a line's own copy.
pub fn copy_of(m: &Motif, taken: &[String]) -> Motif {
    let name = if m.name.trim().is_empty() { kind_of(m).name().to_string() } else { m.name.trim().to_string() };
    let base = format!("{name} copia");
    let name = if taken.contains(&base) { (2..).map(|i| format!("{base} {i}")).find(|n| !taken.contains(n)).unwrap_or_else(|| base.clone()) } else { base };
    Motif { name, own: false, ..m.clone() }
}

/// Every line of the document drawn with the motif named `name` takes `m` instead (its pen too,
/// for Caligrafía): shapes', texts' and their added strokes. Those with a copy of their own,
/// changed for that line alone, keep it. How many changed.
pub fn replace_motif(doc: &mut Document, name: &str, m: &Motif) -> usize {
    let mut count = 0;
    let m = Motif { own: false, ..m.clone() };
    let mut fix = |st: &mut StrokeStyle| {
        if st.motif.as_ref().is_some_and(|x| follows(x, name)) {
            put_motif(st, Some(m.clone()));
            count += 1;
        }
    };
    let mut visit = |n: &mut Node| {
        match &mut n.kind {
            Kind::Shape(s) => fix(&mut s.stroke),
            Kind::Text(t) => fix(&mut t.stroke),
            _ => {}
        }
        for a in &mut n.appearance {
            if let Appearance::Stroke(st) = a {
                fix(st);
            }
        }
    };
    for pg in doc.pages.iter_mut().chain(doc.masters.iter_mut()) {
        for l in &mut pg.layers {
            l.walk_mut(&mut visit);
        }
    }
    count
}
