//! Chart's finish («Acabado»): what makes a chart look its best beyond its colours — bars,
//! slices, stages and tiles lighter towards their end (areas fading towards their base), a soft
//! shadow under them, data labels on a rounded backing, the title at the left, centre or right,
//! round keys in the legend — and the chart styles of the «Estilos» gallery (palette, type
//! colours, finish, background and view together), with the small pictures that preview them.
//!
//! Everything is drawn with the chart's plain pieces (filled shapes, lines, texts): a gradient is
//! a stack of bands, each clipped to its shape and lighter than the one under it, and a soft
//! shadow a few faint shapes one inside another, so the PDF, SVG, print and «Convertir en
//! objetos» show them as the Lienzo does.

use super::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TitleAlign {
    Left,
    #[default]
    Center,
    Right,
}
named!(TitleAlign { Left => "Izquierda", Center => "Centro", Right => "Derecha" });

impl TitleAlign {
    /// The text's alignment (0 left, 0.5 centre, 1 right).
    pub fn k(self) -> f64 {
        match self {
            TitleAlign::Left => 0.0,
            TitleAlign::Center => 0.5,
            TitleAlign::Right => 1.0,
        }
    }
}

/// A chart's finish.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Finish {
    /// How much lighter bars, slices, stages and tiles get towards their end, and how much areas
    /// fade towards their base (0: a flat colour), 0..1.
    pub gradient: f64,
    /// How dark the soft shadow under bars, slices, stages, tiles and lines is (0: none), 0..1.
    pub shadow: f64,
    /// Data labels on a rounded backing.
    pub label_bg: bool,
    pub title_align: TitleAlign,
    /// Round keys in the legend.
    pub round_keys: bool,
    /// The legend's marks: their shape (`Auto`: as `round_keys` says) and their size, in percent
    /// of the legend's type size.
    pub key_mark: KeyMark,
    pub key_size: f64,
}

impl Default for Finish {
    fn default() -> Self {
        Finish { gradient: 0.0, shadow: 0.0, label_bg: false, title_align: TitleAlign::Center, round_keys: false, key_mark: KeyMark::Auto, key_size: 85.0 }
    }
}

// ---------------------------------------------------------------------------------------------
// Shapes cut by a straight line

/// The closed outlines of a path, as polygons (curves flattened).
pub fn outlines(path: &BezPath) -> Vec<Vec<Point>> {
    let mut out: Vec<Vec<Point>> = vec![];
    let mut cur: Vec<Point> = vec![];
    kurbo::flatten(path.elements().iter().copied(), 0.08, |el| match el {
        kurbo::PathEl::MoveTo(p) => {
            if cur.len() >= 3 {
                out.push(std::mem::take(&mut cur));
            }
            cur = vec![p];
        }
        kurbo::PathEl::LineTo(p) => cur.push(p),
        kurbo::PathEl::ClosePath => {
            if cur.len() >= 3 {
                out.push(std::mem::take(&mut cur));
            }
            cur.clear();
        }
        _ => {}
    });
    if cur.len() >= 3 {
        out.push(cur);
    }
    out
}

/// The part of a polygon where `(p - o) · d >= 0`.
pub fn clip_half(poly: &[Point], o: Point, d: Vec2) -> Vec<Point> {
    let side = |p: Point| (p - o).dot(d);
    let mut out = vec![];
    let n = poly.len();
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        let (sa, sb) = (side(a), side(b));
        if sa >= 0.0 {
            out.push(a);
        }
        if (sa >= 0.0) != (sb >= 0.0) {
            let t = sa / (sa - sb);
            out.push(a + (b - a) * t);
        }
    }
    out
}

fn path_of(polys: &[Vec<Point>]) -> BezPath {
    let mut p = BezPath::new();
    for poly in polys.iter().filter(|q| q.len() >= 3) {
        p.move_to(poly[0]);
        for q in &poly[1..] {
            p.line_to(*q);
        }
        p.close_path();
    }
    p
}

const BANDS: usize = 14;

impl B<'_> {
    /// A shape in its colour, lighter towards `to` from `from` as the finish asks (flat without
    /// a gradient).
    pub(super) fn finish_fill(&mut self, path: &BezPath, color: Rgba, from: Point, to: Point) {
        let g = self.c.finish.gradient.clamp(0.0, 1.0);
        let d = to - from;
        // (See-through colours stay flat: stacked bands would add up.)
        if g < 0.005 || d.hypot() < 1e-6 || color.a < 0.999 {
            self.fill(path.clone(), color);
            return;
        }
        let polys = outlines(path);
        // The darker end a little deeper than the colour, the lighter one lighter.
        self.fill(path.clone(), chart3d::tone(color, 1.0 - 0.12 * g));
        for k in 1..BANDS {
            let t = k as f64 / BANDS as f64;
            let o = from + d * t;
            let cut: Vec<Vec<Point>> = polys.iter().map(|p| clip_half(p, o, d)).filter(|p| p.len() >= 3).collect();
            if cut.is_empty() {
                continue;
            }
            let f = 1.0 - 0.12 * g + t * 0.55 * g;
            self.fill(path_of(&cut), chart3d::tone(color, f));
        }
    }

    /// An area: its colour fading towards its base as the finish asks (`top` and `base` the
    /// highest and lowest points the fade runs between).
    pub(super) fn finish_area(&mut self, path: &BezPath, color: Rgba, top: Point, base: Point) {
        let g = self.c.finish.gradient.clamp(0.0, 1.0);
        let d = base - top;
        if g < 0.005 || d.hypot() < 1e-6 {
            self.fill(path.clone(), color);
            return;
        }
        // Nested bands from the top down: each part shows as opaque as the fade wants there.
        let polys = outlines(path);
        let a_top = color.a as f64;
        let want = |j: usize| a_top * (1.0 - g * 0.92 * j as f64 / BANDS as f64);
        for j in 0..BANDS {
            // Band j covers from the top to its own lower edge; the part between edges j-1 and j
            // is under bands j..BANDS.
            let edge = top + d * ((BANDS - j) as f64 / BANDS as f64);
            let a_here = want(BANDS - 1 - j);
            let a_below = if j == 0 { 0.0 } else { want(BANDS - j) };
            let a = 1.0 - (1.0 - a_here) / (1.0 - a_below).max(1e-6);
            if a <= 0.001 {
                continue;
            }
            let cut: Vec<Vec<Point>> = polys.iter().map(|p| clip_half(p, edge, -d)).filter(|p| p.len() >= 3).collect();
            if !cut.is_empty() {
                self.fill(path_of(&cut), Rgba { a: a.clamp(0.0, 1.0) as f32, ..color });
            }
        }
    }

    /// Soft shadows under rectangles (`r` and the radius of their corners), put in the drawing
    /// at `at` (under what was drawn since).
    pub(super) fn soft_shadows(&mut self, at: usize, shapes: &[(Rect, f64)]) {
        let k = self.c.finish.shadow.clamp(0.0, 1.0);
        if k < 0.005 || shapes.is_empty() {
            return;
        }
        let blur = 2.0 + 5.0 * k;
        let off = Vec2::new(0.0, 1.0 + 2.5 * k);
        let layers = 6;
        let a = (0.26 * k / layers as f64) as f32;
        let mut prims = vec![];
        for (r, rad) in shapes {
            for l in 0..layers {
                let e = -blur * 0.35 + blur * l as f64 / (layers - 1) as f64;
                let rr = Rect::new(r.x0 - e, r.y0 - e, r.x1 + e, r.y1 + e) + off;
                if rr.width() <= 0.0 || rr.height() <= 0.0 {
                    continue;
                }
                let path = kurbo::RoundedRect::from_rect(rr, (rad + e).max(0.0).min(rr.width().min(rr.height()) / 2.0)).to_path(0.1);
                prims.push(Prim::Fill { path, color: Rgba { r: 0.0, g: 0.0, b: 0.0, a } });
            }
        }
        let at = at.min(self.prims.len());
        self.prims.splice(at..at, prims);
    }

    /// A pie's or a ring's soft shadow (its hole kept clear), under what was drawn since `at`.
    pub(super) fn round_shadow(&mut self, at: usize, center: Point, r: f64, hole: f64) {
        let k = self.c.finish.shadow.clamp(0.0, 1.0);
        if k < 0.005 || r <= 0.0 {
            return;
        }
        let blur = 3.0 + 6.0 * k;
        let off = Vec2::new(0.0, 1.5 + 3.0 * k);
        let layers = 6;
        let a = (0.24 * k / layers as f64) as f32;
        let mut prims = vec![];
        for l in 0..layers {
            let e = -blur * 0.35 + blur * l as f64 / (layers - 1) as f64;
            let mut path = kurbo::Circle::new(center + off, (r + e).max(0.5)).to_path(0.1);
            if hole > 0.0 {
                for el in kurbo::Circle::new(center + off, (hole - e).max(0.1)).to_path(0.1).elements() {
                    path.push(*el);
                }
            }
            prims.push(Prim::Fill { path, color: Rgba { r: 0.0, g: 0.0, b: 0.0, a } });
        }
        let at = at.min(self.prims.len());
        self.prims.splice(at..at, prims);
    }

    /// A soft shadow under a line (a few faint copies just below it).
    pub(super) fn line_shadow(&mut self, path: &BezPath, width: f64) {
        let k = self.c.finish.shadow.clamp(0.0, 1.0);
        if k < 0.005 {
            return;
        }
        for (dy, extra, a) in [(1.5 + 1.5 * k, 4.0 * k, 0.05), (1.0 + k, 2.0 * k, 0.07), (0.8, 0.5, 0.08)] {
            let mut p = path.clone();
            p.apply_affine(Affine::translate((0.0, dy)));
            self.stroke(p, Rgba { r: 0.0, g: 0.0, b: 0.0, a: (a * k * 1.6) as f32 }, width + extra, None);
        }
    }

    /// A data label's rounded backing, under the text about to be drawn at `at` (`w` wide).
    pub(super) fn label_backing(&mut self, at: Point, w: f64, size: f64, align: f64, ink: Rgba) {
        let x0 = at.x - align * w;
        let pad = size * 0.38;
        let r = Rect::new(x0 - pad, at.y - size * 0.86, x0 + w + pad, at.y + size * 0.3);
        let path = kurbo::RoundedRect::from_rect(r, r.height() / 2.0).to_path(0.1);
        if luminance(ink) > 0.6 {
            self.fill(path, Rgba { r: 0.0, g: 0.0, b: 0.0, a: 0.34 });
        } else {
            self.fill(path.clone(), Rgba { a: 0.92, ..Rgba::WHITE });
            self.stroke(path, with_alpha(self.c.grid_color, 0.9), 0.6, None);
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Styles

/// A chart style of the «Estilos» gallery: its palette, the colours of its text, grid and axes,
/// the plot's and the object's backgrounds, the corners, the finish and the 3D view.
pub struct ChartStyle {
    pub name: &'static str,
    pub tip: &'static str,
    pub palette: usize,
    pub ink: u32,
    pub grid: u32,
    pub axis: u32,
    pub plot_bg: Option<u32>,
    /// The object's fill (the chart's background) and its corners.
    pub background: Option<u32>,
    pub corner: f64,
    pub bar_radius: f64,
    pub gradient: f64,
    pub shadow: f64,
    pub label_bg: bool,
    pub title_align: TitleAlign,
    pub round_keys: bool,
    pub view3d: bool,
}

/// The styles, each in one of the themes every mode with themes shares (src/themes.rs: `palette`
/// is its index). Nine more since 2026-12-27 (asked for: new and elegant ones).
pub const STYLES: [ChartStyle; 18] = [
    ChartStyle { name: "Clásico", tip: "Colores del sistema, sin adornos", palette: 0, ink: 0x1D1D1F, grid: 0xD9D9DE, axis: 0x8E8E93, plot_bg: None, background: None, corner: 0.0, bar_radius: 0.0, gradient: 0.0, shadow: 0.0, label_bg: false, title_align: TitleAlign::Center, round_keys: false, view3d: false },
    ChartStyle { name: "Moderno", tip: "Título a la izquierda, barras redondeadas y cuadrícula suave", palette: 0, ink: 0x1D1D1F, grid: 0xE5E5EA, axis: 0xC7C7CC, plot_bg: None, background: None, corner: 0.0, bar_radius: 5.0, gradient: 0.0, shadow: 0.0, label_bg: false, title_align: TitleAlign::Left, round_keys: true, view3d: false },
    ChartStyle { name: "Suave", tip: "Colores pastel, sombras suaves y etiquetas con fondo", palette: 5, ink: 0x3A3A3C, grid: 0xEBEBF0, axis: 0xC7C7CC, plot_bg: None, background: Some(0xFBFBFD), corner: 14.0, bar_radius: 8.0, gradient: 0.0, shadow: 0.55, label_bg: true, title_align: TitleAlign::Left, round_keys: true, view3d: false },
    ChartStyle { name: "Degradado", tip: "Colores vivos con degradado y sombra", palette: 8, ink: 0x1D1D1F, grid: 0xE5E5EA, axis: 0xAEAEB2, plot_bg: None, background: None, corner: 0.0, bar_radius: 4.0, gradient: 0.6, shadow: 0.35, label_bg: false, title_align: TitleAlign::Left, round_keys: true, view3d: false },
    ChartStyle { name: "Oscuro", tip: "Fondo oscuro con colores luminosos", palette: 0, ink: 0xF5F5F7, grid: 0x3A3A3C, axis: 0x636366, plot_bg: None, background: Some(0x1C1C1E), corner: 14.0, bar_radius: 4.0, gradient: 0.35, shadow: 0.0, label_bg: false, title_align: TitleAlign::Left, round_keys: true, view3d: false },
    ChartStyle { name: "Océano", tip: "Azules y turquesas sobre un fondo claro", palette: 2, ink: 0x0B2A3F, grid: 0xD5E3EE, axis: 0x8AA4B8, plot_bg: Some(0xF3F8FC), background: None, corner: 0.0, bar_radius: 3.0, gradient: 0.4, shadow: 0.0, label_bg: false, title_align: TitleAlign::Center, round_keys: false, view3d: false },
    ChartStyle { name: "Tierra", tip: "Tonos cálidos y naturales sobre papel", palette: 6, ink: 0x3A2E25, grid: 0xE8E0D6, axis: 0xB3A493, plot_bg: None, background: Some(0xFBF8F3), corner: 10.0, bar_radius: 2.0, gradient: 0.0, shadow: 0.25, label_bg: false, title_align: TitleAlign::Center, round_keys: true, view3d: false },
    ChartStyle { name: "Mínimo", tip: "Grises y un único acento, sin nada de más", palette: 1, ink: 0x1D1D1F, grid: 0xF0F0F2, axis: 0xD1D1D6, plot_bg: None, background: None, corner: 0.0, bar_radius: 1.0, gradient: 0.0, shadow: 0.0, label_bg: false, title_align: TitleAlign::Left, round_keys: true, view3d: false },
    ChartStyle { name: "Volumen", tip: "En 3D, con luz y perspectiva", palette: 0, ink: 0x1D1D1F, grid: 0xD9D9DE, axis: 0x8E8E93, plot_bg: None, background: None, corner: 0.0, bar_radius: 0.0, gradient: 0.0, shadow: 0.0, label_bg: false, title_align: TitleAlign::Center, round_keys: true, view3d: true },
    ChartStyle { name: "Elegante", tip: "Azul noche y oro sobre marfil, con líneas finas", palette: 18, ink: 0x14213D, grid: 0xE9ECF2, axis: 0xB8C0CC, plot_bg: None, background: Some(0xFDFDFB), corner: 12.0, bar_radius: 3.0, gradient: 0.15, shadow: 0.2, label_bg: false, title_align: TitleAlign::Left, round_keys: true, view3d: false },
    ChartStyle { name: "Nórdico", tip: "Tonos fríos y apagados, área de datos clara y barras redondeadas", palette: 9, ink: 0x2E3440, grid: 0xE5E9F0, axis: 0xA7B1C2, plot_bg: Some(0xF6F8FB), background: None, corner: 0.0, bar_radius: 6.0, gradient: 0.0, shadow: 0.0, label_bg: false, title_align: TitleAlign::Left, round_keys: true, view3d: false },
    ChartStyle { name: "Editorial", tip: "Como en una revista: papel crema, vino y oro, sin adornos", palette: 12, ink: 0x111111, grid: 0xE7E2DA, axis: 0x111111, plot_bg: None, background: Some(0xFFFDF8), corner: 0.0, bar_radius: 0.0, gradient: 0.0, shadow: 0.0, label_bg: false, title_align: TitleAlign::Left, round_keys: false, view3d: false },
    ChartStyle { name: "Medianoche", tip: "Fondo azul noche con acentos dorados", palette: 18, ink: 0xF2F2F2, grid: 0x1F2A44, axis: 0x3D4A66, plot_bg: None, background: Some(0x0D1321), corner: 16.0, bar_radius: 6.0, gradient: 0.3, shadow: 0.0, label_bg: false, title_align: TitleAlign::Left, round_keys: true, view3d: false },
    ChartStyle { name: "Joyas", tip: "Tonos de piedras preciosas con brillo y etiquetas con fondo", palette: 11, ink: 0x1B1B1B, grid: 0xE7E1D7, axis: 0xB8AFA3, plot_bg: None, background: Some(0xFAF7F2), corner: 14.0, bar_radius: 6.0, gradient: 0.35, shadow: 0.3, label_bg: true, title_align: TitleAlign::Left, round_keys: true, view3d: false },
    ChartStyle { name: "Mediterráneo", tip: "Turquesa, arena y terracota sobre un fondo cálido", palette: 10, ink: 0x264653, grid: 0xEADFCC, axis: 0xA89F8A, plot_bg: None, background: Some(0xFFFDF7), corner: 12.0, bar_radius: 5.0, gradient: 0.0, shadow: 0.2, label_bg: false, title_align: TitleAlign::Center, round_keys: true, view3d: false },
    ChartStyle { name: "Aurora", tip: "Colores luminosos sobre un azul profundo, con degradado", palette: 17, ink: 0xE8F1F2, grid: 0x1C2541, axis: 0x3A506B, plot_bg: None, background: Some(0x0B132B), corner: 16.0, bar_radius: 8.0, gradient: 0.5, shadow: 0.0, label_bg: false, title_align: TitleAlign::Left, round_keys: true, view3d: false },
    ChartStyle { name: "Rosa", tip: "Rosa antiguo y malva, esquinas suaves y sombras delicadas", palette: 16, ink: 0x4A3B3F, grid: 0xF0DEDB, axis: 0xC9AFAF, plot_bg: None, background: Some(0xFFF7F5), corner: 18.0, bar_radius: 10.0, gradient: 0.0, shadow: 0.4, label_bg: true, title_align: TitleAlign::Left, round_keys: true, view3d: false },
    ChartStyle { name: "Fresco", tip: "Menta, azul y amarillo, ligero y luminoso", palette: 14, ink: 0x073B4C, grid: 0xDDEFEA, axis: 0x9DB8B2, plot_bg: None, background: Some(0xF7FFFC), corner: 14.0, bar_radius: 7.0, gradient: 0.25, shadow: 0.2, label_bg: false, title_align: TitleAlign::Center, round_keys: true, view3d: false },
];

impl ChartStyle {
    /// The style put on a chart (its data, titles and settings of its kind kept); returns the
    /// object's background (its fill) and the corners it asks for. A style in 3D turns the 3D
    /// view on; the others leave it as it is.
    pub fn apply(&self, c: &mut Chart) -> (Option<Rgba>, f64) {
        c.colors.clear();
        c.palette = self.palette;
        for s in &mut c.series {
            s.color = None;
        }
        c.point_colors.clear();
        c.ink = Rgba::hex(self.ink);
        c.grid_color = Rgba::hex(self.grid);
        c.axis_color = Rgba::hex(self.axis);
        c.plot_bg = self.plot_bg.map(Rgba::hex);
        // The corners are its background's: without one, the chart's own stay.
        if self.background.is_some() {
            c.corner = self.corner;
        }
        c.bar_radius = self.bar_radius;
        c.finish = self.finish();
        if self.view3d && !c.view3d.on {
            c.view3d = c.view3d.turned_on(c.kind);
        }
        (self.background.map(Rgba::hex), self.corner)
    }
    fn finish(&self) -> Finish {
        Finish { gradient: self.gradient, shadow: self.shadow, label_bg: self.label_bg, title_align: self.title_align, round_keys: self.round_keys, key_mark: KeyMark::Auto, key_size: 85.0 }
    }
    /// Whether a chart (and its background, the object's fill) wears this style.
    pub fn worn_by(&self, c: &Chart, bg: Option<Rgba>) -> bool {
        c.colors.is_empty()
            && c.palette == self.palette
            && c.series.iter().all(|s| s.color.is_none())
            && c.ink == Rgba::hex(self.ink)
            && c.grid_color == Rgba::hex(self.grid)
            && c.axis_color == Rgba::hex(self.axis)
            && c.plot_bg == self.plot_bg.map(Rgba::hex)
            && (c.bar_radius - self.bar_radius).abs() < 1e-9
            && c.finish == self.finish()
            && (!self.view3d || c.view3d.on)
            && match self.background {
                Some(b) => bg == Some(Rgba::hex(b)),
                None => !bg.is_some_and(style_background),
            }
    }
}

/// Whether a colour is the background of one of the styles (another style takes it away).
pub fn style_background(c: Rgba) -> bool {
    STYLES.iter().any(|s| s.background.is_some_and(|b| Rgba::hex(b) == c))
}

// ---------------------------------------------------------------------------------------------
// Small pictures of charts

/// A chart's pieces drawn into a picture `w` × `h` pixels (on `bg`, with rounded corners),
/// scaled to fit, for previews (the gallery of styles, the checks' contact sheets).
pub fn picture(c: &Chart, fonts: &FontDb, bg: Option<Rgba>, w: u32, h: u32) -> Option<tiny_skia::Pixmap> {
    let mut pm = tiny_skia::Pixmap::new(w.max(4), h.max(4))?;
    let built = c.build(fonts);
    let k = (w as f64 / c.w.max(1.0)).min(h as f64 / c.h.max(1.0));
    let a = Affine::translate(((w as f64 - c.w * k) / 2.0, (h as f64 - c.h * k) / 2.0)) * Affine::scale(k);
    if let Some(bg) = bg {
        let r = kurbo::RoundedRect::from_rect(Rect::new(0.0, 0.0, c.w, c.h), c.corner.min(c.w.min(c.h) / 2.0)).to_path(0.1);
        draw_prims_into(&mut pm, fonts, &c.font, &[Prim::Fill { path: r, color: bg }], a);
    }
    // Its pieces and the pictures between them (src/chartmore.rs).
    for piece in chartmore::pieces(&built) {
        match piece {
            chartmore::Piece::Prims(ps) => draw_prims_into(&mut pm, fonts, &c.font, ps, a),
            chartmore::Piece::Pic(path, paint) => {
                if let Some(sp) = crate::render::to_skia_path(path) {
                    crate::paints::fill_path(&mut pm, &sp, path, paint, path.bounding_box(), a, None);
                }
            }
        }
    }
    Some(pm)
}

/// Chart pieces drawn into a picture with transform `a`.
pub fn draw_prims_into(target: &mut tiny_skia::Pixmap, fonts: &FontDb, family: &str, prims: &[Prim], a: Affine) {
    use crate::render::{skia_color, skia_xf, to_skia_path};
    let xf = skia_xf(a);
    let faces = Faces::new(fonts, family);
    let mut paint = tiny_skia::Paint { anti_alias: true, ..Default::default() };
    for p in prims {
        match p {
            Prim::Fill { path, color } => {
                if let Some(sp) = to_skia_path(path) {
                    paint.set_color(skia_color(*color));
                    target.fill_path(&sp, &paint, tiny_skia::FillRule::EvenOdd, xf, None);
                }
            }
            Prim::Line { path, color, width, dash } => {
                if let Some(sp) = to_skia_path(path) {
                    paint.set_color(skia_color(*color));
                    let mut st = tiny_skia::Stroke { width: *width as f32, line_cap: tiny_skia::LineCap::Butt, line_join: tiny_skia::LineJoin::Round, ..Default::default() };
                    if let Some((on, off)) = dash {
                        st.dash = tiny_skia::StrokeDash::new(vec![*on as f32, *off as f32], 0.0);
                    }
                    target.stroke_path(&sp, &paint, &st, xf, None);
                }
            }
            Prim::Text(t) => {
                // In a type of its own (src/charttext.rs).
                if charttext::paint(target, fonts, t, a, None) {
                    continue;
                }
                let Some(face) = faces.get(t.bold) else { continue };
                paint.set_color(skia_color(t.color));
                let at = a * Affine::translate(t.at.to_vec2()) * Affine::rotate(t.angle) * Affine::translate((-t.align * t.width, 0.0));
                let mut x = 0.0;
                for g in face.shape(&t.text).iter() {
                    if let Some(gp) = face.glyph_path(g.gid) {
                        let ga = at * Affine::translate((x + g.dx * t.size, -g.dy * t.size)) * Affine::scale(t.size);
                        target.fill_path(&gp, &paint, tiny_skia::FillRule::Winding, skia_xf(ga), None);
                    }
                    x += g.adv * t.size;
                }
            }
        }
    }
}
