//! Drawing the live vector effects: the sides of an extrusion (shaded by a light from the upper
//! left, back faces first), fading transparency over an object's box, and glyph outlines bent by
//! an envelope or perspective.

use crate::model::*;
use crate::render::{skia_color, skia_xf, to_skia_path};
use eframe::egui;
use kurbo::{Affine, BezPath, PathEl, Point, Rect, Vec2};
use tiny_skia::{FillRule, Mask, Pixmap};
use crate::theme::Tip;

/// The polygons of a path (flattened), each closed.
fn polygons(path: &BezPath, tol: f64) -> Vec<Vec<Point>> {
    let mut polys: Vec<Vec<Point>> = vec![];
    kurbo::flatten(path.elements().iter().copied(), tol, |el| match el {
        PathEl::MoveTo(p) => polys.push(vec![p]),
        PathEl::LineTo(p) => {
            if let Some(v) = polys.last_mut() {
                if v.last().map(|q| q.distance(p) > 1e-9).unwrap_or(true) {
                    v.push(p);
                }
            }
        }
        _ => {}
    });
    polys.retain(|v| v.len() >= 2);
    polys
}

fn shade(c: Rgba, k: f32) -> Rgba {
    Rgba { r: c.r * k, g: c.g * k, b: c.b * k, a: c.a }
}

/// How far a stroke reaches out of a closed outline: none inside it, half its lines' width
/// centred, all of it outside.
fn stroke_reach(st: &StrokeStyle) -> f64 {
    let w = if st.lines.is_empty() { st.width } else { st.band_width() };
    match st.align {
        StrokeAlign::Center => w / 2.0,
        StrokeAlign::Outside => w,
        StrokeAlign::Inside => 0.0,
    }
}

/// The extrusion behind a shape: its back face moved by depth along the angle, and the side
/// faces between, each shaded by how it faces the light.
/// The outline an object is extruded from: its stroke's outer edge when it has a stroke (inside,
/// centred or outside the path as the stroke sits; an open line's whole stroke), else its path.
pub fn extrusion_profile(local: &BezPath, stroke: Option<&StrokeStyle>, tol: f64) -> Vec<Vec<Point>> {
    let Some(st) = stroke.filter(|s| s.visible()) else { return polygons(local, tol) };
    let mut out = vec![];
    for (pts, closed) in crate::strokes::flat_subpaths(local) {
        if closed && pts.len() >= 3 {
            let reach = stroke_reach(st);
            // Outwards: of the two sides, the one that encloses more.
            let a = crate::strokes::offset_polyline(&pts, true, reach);
            let b = crate::strokes::offset_polyline(&pts, true, -reach);
            out.push(if crate::strokes::signed_area(&a).abs() >= crate::strokes::signed_area(&b).abs() { a } else { b });
        } else {
            let mut sub = BezPath::new();
            for (i, p) in pts.iter().enumerate() {
                if i == 0 {
                    sub.move_to(*p);
                } else {
                    sub.line_to(*p);
                }
            }
            if let Some(area) = crate::strokes::stroke_area(&sub, st, 1.0, false) {
                out.extend(polygons(&area, tol));
            }
        }
    }
    out
}

/// The outlines an extrusion's sides run along, made simple (none crosses another): the
/// object's area by its fill rule (`even_odd`: a shape's; letters fill non-zero, as fonts do),
/// joined, when it has a stroke, by the area its stroke covers outside the path (inside, centred
/// or outside it; an open line's whole stroke). Each with whether it's a hole — a gap of a
/// combined object, a letter's counter: the sides round a hole face into it.
pub fn extrusion_outline(local: &BezPath, stroke: Option<&StrokeStyle>, even_odd: bool, tol: f64) -> Vec<(Vec<Point>, bool)> {
    use i_overlay::core::fill_rule::FillRule as FR;
    use i_overlay::core::overlay_rule::OverlayRule as OR;
    use i_overlay::float::single::SingleFloatOverlay;
    type Contours = Vec<Vec<[f64; 2]>>;
    // Polygons made simple by a fill rule: each part an outer outline, then its holes.
    let simple = |polys: &[Vec<Point>], rule: FR| -> Vec<Contours> {
        let subject: Contours = polys.iter().filter(|p| p.len() >= 3).map(|p| p.iter().map(|q| [q.x, q.y]).collect()).collect();
        if subject.is_empty() {
            return vec![];
        }
        let none: Contours = vec![];
        subject.overlay(&none, OR::Subject, rule)
    };
    let own = if even_odd { FR::EvenOdd } else { FR::NonZero };
    let parts = match stroke.filter(|s| s.visible()) {
        None => simple(&polygons(local, tol), own),
        Some(st) => {
            // The closed outlines' area, and round them the band the stroke covers (both
            // ways: what falls inside the object is in its area already; inside a hole it
            // narrows the hole); an open line's stroke as drawn.
            let reach = stroke_reach(st);
            let mut closed: Vec<Vec<Point>> = vec![];
            let mut extra: Vec<Contours> = vec![];
            for (pts, is_closed) in crate::strokes::flat_subpaths(local) {
                let mut sub = BezPath::new();
                for (i, p) in pts.iter().enumerate() {
                    if i == 0 {
                        sub.move_to(*p);
                    } else {
                        sub.line_to(*p);
                    }
                }
                if is_closed && pts.len() >= 3 {
                    closed.push(pts);
                } else if let Some(area) = crate::strokes::stroke_area(&sub, st, 1.0, false) {
                    extra.extend(simple(&polygons(&area, tol), FR::NonZero));
                }
            }
            let mut parts = simple(&closed, own);
            if reach > 1e-9 && !closed.is_empty() {
                let mut ring = BezPath::new();
                for pts in &closed {
                    for (i, p) in pts.iter().enumerate() {
                        if i == 0 {
                            ring.move_to(*p);
                        } else {
                            ring.line_to(*p);
                        }
                    }
                    ring.close_path();
                }
                // A line of varying width, drawn with a nib, rough or as a pattern: the area it
                // covers as drawn (its dashes joined); any other, a band as wide as all its lines.
                let shaped = st.lines.is_empty() && (st.width_points().is_some() || st.nib.is_some() || st.rough > 0.0 || st.pattern != LinePattern::None);
                let area = if shaped {
                    let mut solid = st.clone();
                    solid.dash.clear();
                    crate::strokes::stroke_area(&ring, &solid, 1.0, true)
                } else {
                    let mut band = crate::render::skia_stroke(st);
                    band.width = (2.0 * reach) as f32;
                    band.dash = None;
                    to_skia_path(&ring).and_then(|p| p.stroke(&band, 1.0)).map(|a| crate::strokes::skia_to_bez(&a))
                };
                if let Some(area) = area {
                    extra.extend(simple(&polygons(&area, tol), FR::NonZero));
                }
            }
            if !extra.is_empty() {
                // Each part simple (its outer outlines one way round, its holes the other): the
                // non-zero rule joins them all.
                let all: Contours = parts.into_iter().chain(extra).flatten().collect();
                parts = if all.is_empty() { vec![] } else { all.overlay(&Contours::new(), OR::Subject, FR::NonZero) };
            }
            parts
        }
    };
    parts
        .into_iter()
        .flat_map(|part| part.into_iter().enumerate().map(|(i, c)| (c.into_iter().map(|p| Point::new(p[0], p[1])).collect::<Vec<Point>>(), i > 0)))
        .filter(|(c, _)| c.len() >= 3)
        .collect()
}

/// For an extrusion in front of the object with its far face closed: where the object is drawn
/// again as that face (the object's units → the far face's), so it shows the object's own fill
/// and stroke.
pub fn extrusion_far(local: &BezPath, stroke: Option<&StrokeStyle>, e: &Extrude, tol: f64) -> Option<Affine> {
    if !e.front || e.open_base || e.depth.abs() < 1e-6 {
        return None;
    }
    let polys = extrusion_profile(local, stroke, tol);
    let bb = polys.iter().flatten().fold(None::<Rect>, |r, p| Some(r.map(|r| r.union_pt(*p)).unwrap_or(Rect::from_points(*p, *p))))?;
    let (s, c) = e.angle.to_radians().sin_cos();
    let d = Vec2::new(c * e.depth, s * e.depth);
    let k = (e.base / 100.0).clamp(0.0, 4.0);
    let centre = bb.center();
    Some(Affine::new([k, 0.0, 0.0, k, (1.0 - k) * centre.x + d.x, (1.0 - k) * centre.y + d.y]))
}

/// Draws an extrusion: behind the object (the object its near face; drawn before it) or in front
/// of it (the object its far face; drawn after it, capped with the extrusion's colour). Its sides
/// go from the outline (the stroke's outer edge when there's a stroke) to the far face, which is
/// `base` % of the object's size.
/// The envelope shapes of the deformation list: their corners' and sides' places at full strength.
pub const ENVELOPES: [(&str, [[f64; 2]; 8]); 3] = [
    ("Abultar", [[0.0, 0.0], [0.5, -0.2], [1.0, 0.0], [1.2, 0.5], [1.0, 1.0], [0.5, 1.2], [0.0, 1.0], [-0.2, 0.5]]),
    ("Pellizcar", [[0.0, 0.0], [0.5, 0.2], [1.0, 0.0], [0.8, 0.5], [1.0, 1.0], [0.5, 0.8], [0.0, 1.0], [0.2, 0.5]]),
    ("Embudo", [[0.0, 0.0], [0.5, 0.0], [1.0, 0.0], [0.85, 0.5], [0.7, 1.0], [0.5, 1.0], [0.3, 1.0], [0.15, 0.5]]),
];

/// An envelope shape at a strength (1: as listed).
pub fn envelope_at(kind: usize, amount: f64) -> [[f64; 2]; 8] {
    let base = ENVELOPES[kind.min(ENVELOPES.len() - 1)].1;
    std::array::from_fn(|i| {
        let id = ENVELOPE_IDENTITY[i];
        [id[0] + (base[i][0] - id[0]) * amount, id[1] + (base[i][1] - id[1]) * amount]
    })
}

/// A perspective from how much its top (or bottom, below 0) narrows and its left (or right) side.
pub fn perspective_at(across: f64, down: f64) -> [[f64; 2]; 4] {
    let (t, b) = (across.max(0.0) * 0.5, (-across).max(0.0) * 0.5);
    let (l, r) = (down.max(0.0) * 0.5, (-down).max(0.0) * 0.5);
    [[t, l], [1.0 - t, r], [1.0 - b, 1.0 - r], [b, 1.0 - l]]
}

/// One deformation of the list: none, a warp, an envelope shape or a perspective.
#[derive(Clone, Copy, PartialEq)]
enum Deform {
    None,
    Warp(WarpKind),
    Envelope(u8),
    Perspective,
}

/// The deformations as one list (the warps, the envelope's shapes and the perspective),
/// and the chosen one's controls; their handles on the Lienzo are the Envoltura and Perspectiva
/// tools'.
pub fn deform_options(ui: &mut egui::Ui, _pal: &crate::theme::Pal, v: &mut VectorFx) {
    use crate::theme::pslider;
    let cur = if let Some(w) = &v.warp {
        Deform::Warp(w.kind)
    } else if v.envelope.is_some() {
        Deform::Envelope(v.envelope_kind.unwrap_or(0))
    } else if v.perspective.is_some() {
        Deform::Perspective
    } else {
        Deform::None
    };
    let name = |d: Deform| match d {
        Deform::None => "Ninguna",
        Deform::Warp(k) => k.name(),
        Deform::Envelope(i) => ENVELOPES[(i as usize).min(2)].0,
        Deform::Perspective => "Perspectiva",
    };
    let mut pick = cur;
    let w = ui.available_width();
    crate::theme::combo("deform-kind").width(w).height(420.0).selected_text(name(cur)).show_ui(ui, |ui| {
        ui.selectable_value(&mut pick, Deform::None, "Ninguna");
        for k in WarpKind::ALL {
            ui.selectable_value(&mut pick, Deform::Warp(k), k.name());
        }
        for (i, (n, _)) in ENVELOPES.iter().enumerate() {
            ui.selectable_value(&mut pick, Deform::Envelope(i as u8), *n);
        }
        ui.selectable_value(&mut pick, Deform::Perspective, "Perspectiva");
    });
    if pick != cur {
        let keep = v.warp.unwrap_or_default();
        v.warp = None;
        v.envelope = None;
        v.envelope_kind = None;
        v.perspective = None;
        match pick {
            Deform::Warp(k) => v.warp = Some(Warp { kind: k, ..keep }),
            Deform::Envelope(i) => {
                v.envelope_amount = 1.0;
                v.envelope_kind = Some(i);
                v.envelope = Some(envelope_at(i as usize, 1.0));
            }
            Deform::Perspective => v.perspective = Some(perspective_at(0.3, 0.0)),
            Deform::None => {}
        }
    }
    let hint = |ui: &mut egui::Ui, s: &str| crate::theme::note(ui, s);
    if let Some(wp) = &mut v.warp {
        let mut b = wp.bend * 100.0;
        if pslider(ui, "Curvatura", &mut b, -100.0..=100.0, " %", 0, false).changed() {
            wp.bend = b / 100.0;
        }
        let mut h = wp.hdist * 100.0;
        if pslider(ui, "Distorsión horizontal", &mut h, -100.0..=100.0, " %", 0, false).changed() {
            wp.hdist = h / 100.0;
        }
        let mut vv = wp.vdist * 100.0;
        if pslider(ui, "Distorsión vertical", &mut vv, -100.0..=100.0, " %", 0, false).changed() {
            wp.vdist = vv / 100.0;
        }
        hint(ui, "En el Lienzo, con la herramienta Envoltura: el tirador redondo de arriba curva, los de la derecha y abajo distorsionan.");
    } else if let Some(i) = v.envelope_kind.filter(|_| v.envelope.is_some()) {
        let mut amt = v.envelope_amount * 100.0;
        if pslider(ui, "Intensidad", &mut amt, -200.0..=200.0, " %", 0, false).changed() {
            v.envelope_amount = amt / 100.0;
            v.envelope = Some(envelope_at(i as usize, v.envelope_amount));
        }
        hint(ui, "En el Lienzo, con la herramienta Envoltura: arrastra las esquinas y los lados.");
    } else if v.envelope.is_some() {
        hint(ui, "Una envoltura hecha a mano: ajústala con la herramienta Envoltura.");
    } else if let Some(p) = &mut v.perspective {
        // How much the top (or bottom) and the left (or right) narrow, read from the corners.
        let mut across = ((p[0][0] - 0.0) - (p[3][0] - 0.0)) * 2.0 * 100.0;
        let mut down = ((p[0][1]) - (p[1][1])) * 2.0 * 100.0;
        let a = pslider(ui, "Horizontal", &mut across, -100.0..=100.0, " %", 0, false).tip("Estrecha el lado de arriba (o el de abajo)").changed();
        let b = pslider(ui, "Vertical", &mut down, -100.0..=100.0, " %", 0, false).tip("Estrecha el lado izquierdo (o el derecho)").changed();
        if a || b {
            *p = perspective_at(across / 100.0, down / 100.0);
        }
        hint(ui, "En el Lienzo, con la herramienta Perspectiva: arrastra sus cuatro esquinas.");
    }
}

/// The extrusion's options: its kind, depth,
/// direction and far face, its colour (one, the object's or shaded), the light and a bevel.
pub fn extrude_options(ui: &mut egui::Ui, pal: &crate::theme::Pal, ex: &mut Option<Extrude>) {
    use crate::theme::{pslider, segmented};
    use eframe::egui::RichText;
    let mut on = ex.is_some();
    crate::theme::checkbox(ui, &mut on, RichText::new("Extruir el objeto").size(12.0));
    if on != ex.is_some() {
        *ex = on.then(Extrude::default);
    }
    let Some(e) = ex else { return };
    let w = ui.available_width();
    let mut kind = e.kind();
    ui.horizontal(|ui| {
        ui.label(RichText::new("Tipo").size(12.0));
        crate::theme::combo("extrude-kind").width((ui.available_width() - 4.0).max(120.0)).selected_text(EXTRUDE_KINDS[kind].0).show_ui(ui, |ui| {
            for (i, (n, _, _)) in EXTRUDE_KINDS.iter().enumerate() {
                ui.selectable_value(&mut kind, i, *n);
            }
        });
    });
    if kind != e.kind() {
        e.front = EXTRUDE_KINDS[kind].1;
        e.base = EXTRUDE_KINDS[kind].2;
    }
    pslider(ui, "Profundidad", &mut e.depth, 0.0..=1000.0, " pt", 1, false);
    pslider(ui, "Dirección", &mut e.angle, -180.0..=180.0, "°", 0, false).tip("Hacia dónde va el fondo (0°: a la derecha, 90°: abajo)");
    pslider(ui, "Tamaño del fondo", &mut e.base, 0.0..=300.0, " %", 0, false).tip("Menos de 100 %: se estrecha hacia el punto de fuga; más: se ensancha");
    crate::theme::checkbox(ui, &mut e.open_base, RichText::new("Fondo sin relleno").size(12.0)).tip("La extrusión llega hasta un fondo abierto: sus caras acaban en un borde y se ve su interior");
    crate::theme::section_title(ui, pal, "Color");
    segmented(ui, pal, &mut e.color_mode, &[(0, "Sólido"), (1, "Del objeto"), (2, "Sombreado")], w);
    ui.horizontal(|ui| {
        if e.color_mode != 1 {
            crate::colorui::edit(ui, &mut e.color);
            ui.label(RichText::new(if e.color_mode == 2 { "junto al objeto" } else { "color" }).size(11.0).color(pal.muted));
        }
        if e.color_mode == 2 {
            crate::colorui::edit(ui, &mut e.color2);
            ui.label(RichText::new("al fondo").size(11.0).color(pal.muted));
        }
    });
    crate::theme::section_title(ui, pal, "Luz");
    pslider(ui, "Desde", &mut e.light, 0.0..=360.0, "°", 0, false).tip("De dónde viene la luz que aclara y oscurece las caras");
    let mut p = e.power * 100.0;
    if pslider(ui, "Intensidad", &mut p, 0.0..=100.0, " %", 0, false).changed() {
        e.power = p / 100.0;
    }
    let mut s = e.shade * 100.0;
    if pslider(ui, "Sombreado de las caras", &mut s, 0.0..=100.0, " %", 0, false).changed() {
        e.shade = s / 100.0;
    }
    crate::theme::section_title(ui, pal, "Bisel");
    pslider(ui, "Ancho del bisel", &mut e.bevel, 0.0..=60.0, " pt", 1, false).tip("Un chaflán alrededor de la cara del objeto, iluminado como las caras");
    crate::theme::note(ui, "Con la herramienta Extrusión, en el Lienzo: el tirador del fondo da la profundidad y la dirección, y el de su esquina, el tamaño del fondo. Con trazado se extruye su borde exterior.");
}

/// The light's direction (towards where it comes from) for an extrusion.
fn light_dir(e: &Extrude) -> Vec2 {
    let (s, c) = e.light.to_radians().sin_cos();
    Vec2::new(c, s)
}

/// A bevel round the object's face: a band inside its outline, each stretch lit by how it faces
/// the light (drawn over the object). `even_odd`: how the object is filled (a shape; letters
/// fill non-zero).
pub fn draw_bevel(target: &mut Pixmap, local: &BezPath, even_odd: bool, fill: Option<Rgba>, e: &Extrude, a: Affine, clip: Option<&Mask>) {
    let scale = a.determinant().abs().sqrt().max(1e-6);
    let mut paint = tiny_skia::Paint { anti_alias: true, ..Default::default() };
    for (b, c) in bevel_faces(local, even_odd, fill, e, (0.4 / scale).max(0.01)) {
        if let Some(sp) = to_skia_path(&b) {
            paint.set_color(skia_color(c));
            target.fill_path(&sp, &paint, FillRule::Winding, skia_xf(a), clip);
        }
    }
}

/// A bevel's faces round an outline (its own units): a band inside each of its outlines — round
/// a hole, on the object's side of it — each stretch in the colour the light gives it (none
/// without a bevel).
pub fn bevel_faces(local: &BezPath, even_odd: bool, fill: Option<Rgba>, e: &Extrude, tol: f64) -> Vec<(BezPath, Rgba)> {
    let mut out = vec![];
    if e.bevel <= 0.0 {
        return out;
    }
    let base = if e.color_mode == 1 { fill.unwrap_or(e.color) } else { e.color };
    let light = light_dir(e);
    for (poly, hole) in extrusion_outline(local, None, even_odd, tol) {
        // (An outline that ends where it began, as letters' do, has that point once.)
        let mut poly = poly;
        while poly.len() > 1 && poly[0].distance(poly[poly.len() - 1]) < 1e-9 {
            poly.pop();
        }
        if poly.len() < 3 {
            continue;
        }
        let n = poly.len();
        let area: f64 = (0..n).map(|i| poly[i].x * poly[(i + 1) % n].y - poly[(i + 1) % n].x * poly[i].y).sum();
        // The object lies inside an outline and outside a hole.
        let sign = (if area >= 0.0 { 1.0 } else { -1.0 }) * (if hole { -1.0 } else { 1.0 });
        // Each corner moved inwards along its bisector, as far as the bevel's width.
        let inner: Vec<Point> = (0..n)
            .map(|i| {
                let (p, v, q) = (poly[(i + n - 1) % n], poly[i], poly[(i + 1) % n]);
                let e0 = (v - p).normalize();
                let e1 = (q - v).normalize();
                let n0 = Vec2::new(-e0.y, e0.x) * sign;
                let n1 = Vec2::new(-e1.y, e1.x) * sign;
                // (Where the outline turns right back, along the side it came by.)
                let bis = if (n0 + n1).hypot() < 1e-9 { n0 } else { (n0 + n1).normalize() };
                let k = (1.0 / bis.dot(n0).max(0.25)).min(4.0);
                v + bis * e.bevel * k
            })
            .collect();
        let finite = |p: Point| p.x.is_finite() && p.y.is_finite();
        for i in 0..n {
            let (p, q) = (poly[i], poly[(i + 1) % n]);
            if p.distance(q) < 1e-9 || !finite(inner[i]) || !finite(inner[(i + 1) % n]) {
                continue;
            }
            let edge = (q - p).normalize();
            let normal = Vec2::new(edge.y, -edge.x) * sign;
            let lit = (0.5 + 0.5 * normal.dot(light)) as f32;
            let k = 1.0 + (lit - 0.5) * 0.9 * e.power;
            let mut b = BezPath::new();
            b.move_to(p);
            b.line_to(q);
            b.line_to(inner[(i + 1) % n]);
            b.line_to(inner[i]);
            b.close_path();
            out.push((b, shade(base, k)));
        }
    }
    out
}

/// Whether a fill hides what's behind it everywhere (no see-through colour in it).
pub fn paint_opaque(p: &Paint) -> bool {
    let op = |c: &Rgba| c.a >= 0.999;
    match p {
        Paint::None => false,
        Paint::Solid(c) => op(c),
        Paint::Linear(g) | Paint::Radial(g) | Paint::Conical(g) | Paint::Square(g) | Paint::Shaped(g) => g.stops.iter().all(|s| op(&s.1)),
        Paint::Mesh(m) => m.colors.iter().all(op),
        Paint::Pattern(f) => op(&f.fg) && op(&f.bg),
        Paint::Texture(t) => op(&t.a) && op(&t.b),
        Paint::Dots(d) => op(&d.fg) && op(&d.bg),
        Paint::Procedural(f) => f.colors.stops.iter().all(|s| op(&s.1)),
    }
}

/// One face of an extrusion (the object's own units), in the order it's drawn.
pub struct ExtrusionFace {
    pub path: BezPath,
    /// Its colour; a shaded face («Sombreado») goes from it at `shaded.0` to `shaded.2` at
    /// `shaded.1`.
    pub color: Rgba,
    pub shaded: Option<(Point, Point, Rgba)>,
    /// The far face (filled even-odd, with the holes of the object); the sides are sealed with a
    /// hairline of their own colour so no seam shows between them.
    pub cap: bool,
}

/// The faces of an extrusion as they're drawn, as a solid seen from the front: what's turned
/// away only when it can be seen (through an object that lets the eye through, or through an open
/// far face), then the sides turned to the eye, the farthest first, then the far face when the
/// extrusion is in front of the object. The sides round a hole (a combined object's gap, a
/// letter's counter) face into it: those turned to the eye show through it. `even_odd`: how the
/// object is filled (a shape; letters fill non-zero); `opaque`: its fill hides what's behind it.
#[allow(clippy::too_many_arguments)]
pub fn extrusion_faces(local: &BezPath, stroke: Option<&StrokeStyle>, even_odd: bool, fill: Option<Rgba>, opaque: bool, e: &Extrude, tol: f64) -> Vec<ExtrusionFace> {
    let mut out = vec![];
    if e.depth.abs() < 1e-6 {
        return out;
    }
    let (s, c) = e.angle.to_radians().sin_cos();
    let d = Vec2::new(c * e.depth, s * e.depth);
    // (The far face's middle is the profile's, as `extrusion_far` takes it.)
    let profile: Vec<Vec<Point>> = extrusion_profile(local, stroke, tol).into_iter().filter(|p| p.len() >= 2).collect();
    let polys: Vec<(Vec<Point>, bool)> = extrusion_outline(local, stroke, even_odd, tol);
    if profile.is_empty() || polys.is_empty() {
        return out;
    }
    let bb = profile.iter().flatten().fold(None::<Rect>, |r, p| Some(r.map(|r| r.union_pt(*p)).unwrap_or(Rect::from_points(*p, *p)))).unwrap_or_default();
    let centre = bb.center();
    let k = (e.base / 100.0).clamp(0.0, 4.0);
    // Where a point of the outline is on the far face.
    let far = |p: Point| centre + (p - centre) * k + d;
    // The faces are as opaque as their colours: «Del objeto» takes the fill's colour, solid.
    let near_c = if e.color_mode == 1 { fill.map(|f| Rgba { a: 1.0, ..f }).unwrap_or(e.color) } else { e.color };
    let far_c = if e.color_mode == 2 { e.color2 } else { near_c };
    let light = light_dir(e);
    let signed = |pts: &[Point]| -> f64 {
        let n = pts.len();
        (0..n).map(|i| pts[i].x * pts[(i + 1) % n].y - pts[(i + 1) % n].x * pts[i].y).sum::<f64>()
    };
    // Which side is nearer the eye where two overlap: along the extrusion's way when its far
    // face keeps the object's size; else by the distance to the point the sides run towards.
    let vanish = ((1.0 - k).abs() > 1e-6).then(|| centre + d / (1.0 - k));
    let nearness = |m: Point| -> f64 {
        let behind = match vanish {
            None => m.to_vec2().dot(d),
            Some(v) if k < 1.0 => -m.distance(v),
            Some(v) => m.distance(v),
        };
        if e.front {
            -behind
        } else {
            behind
        }
    };
    let cap = |colour: Rgba| {
        let mut b = BezPath::new();
        for (poly, _) in &polys {
            for (i, p) in poly.iter().enumerate() {
                if i == 0 {
                    b.move_to(far(*p));
                } else {
                    b.line_to(far(*p));
                }
            }
            b.close_path();
        }
        ExtrusionFace { path: b, color: colour, shaded: None, cap: true }
    };
    let (mut away, mut toward): (Vec<(f64, ExtrusionFace)>, Vec<(f64, ExtrusionFace)>) = (vec![], vec![]);
    for (poly, hole) in &polys {
        let area = signed(poly);
        if area.abs() < 1e-12 {
            continue;
        }
        // The solid lies inside an outline and outside a hole: round a hole, the sides' outward
        // side is towards its middle.
        let sign = area.signum() * if *hole { -1.0 } else { 1.0 };
        let n = poly.len();
        for i in 0..n {
            let (p, q) = (poly[i], poly[(i + 1) % n]);
            if p.distance(q) < 1e-9 {
                continue;
            }
            let edge = (q - p).normalize();
            // The outward normal (y points down), lit by how it faces the light.
            let normal = Vec2::new(edge.y, -edge.x) * sign;
            let lit = (0.5 + 0.5 * normal.dot(light)) as f32;
            let kk = 1.0 - e.shade * (1.0 - lit) * e.power;
            // Turned to the eye when, taken round the solid's outside, it winds as the face
            // nearest the eye does.
            let wind = if e.front { signed(&[far(q), far(p), p, q]) } else { signed(&[q, p, far(p), far(q)]) };
            let mut b = BezPath::new();
            b.move_to(p);
            b.line_to(q);
            b.line_to(far(q));
            b.line_to(far(p));
            b.close_path();
            let face = ExtrusionFace { path: b, color: shade(near_c, kk), shaded: (e.color_mode == 2).then(|| (p.midpoint(q), far(p).midpoint(far(q)), shade(far_c, kk))), cap: false };
            let key = nearness(p.midpoint(q));
            if wind * sign > 0.0 {
                toward.push((key, face));
            } else {
                away.push((key, face));
            }
        }
    }
    let by_nearness = |v: &mut Vec<(f64, ExtrusionFace)>| v.sort_by(|x, y| x.0.partial_cmp(&y.0).unwrap_or(std::cmp::Ordering::Equal));
    by_nearness(&mut away);
    by_nearness(&mut toward);
    if e.front {
        // In front: the object is the far end; the face nearest the eye (the object itself,
        // drawn there by `extrusion_far`) closes it unless it's left open: then the inside
        // shows, the object at its bottom.
        if e.open_base {
            out.extend(away.into_iter().map(|f| f.1));
        }
        out.extend(toward.into_iter().map(|f| f.1));
    } else {
        // Behind: what's turned away shows only through an object that lets the eye through.
        if !opaque {
            if !e.open_base {
                out.push(cap(shade(far_c, 1.0 - e.shade * 0.6 * e.power)));
            }
            out.extend(away.into_iter().map(|f| f.1));
        }
        out.extend(toward.into_iter().map(|f| f.1));
    }
    out
}

/// Draws an extrusion: behind the object (the object its near face; drawn before it) or in front
/// of it (the object its far face; drawn after it). Its sides go from the outline (the stroke's
/// outer edge when there's a stroke) to the far face, which is `base` % of the object's size;
/// through its holes show the sides round them. `even_odd`: how the object is filled (a shape;
/// letters fill non-zero).
#[allow(clippy::too_many_arguments)]
pub fn draw_extrusion_with(target: &mut Pixmap, local: &BezPath, stroke: Option<&StrokeStyle>, even_odd: bool, fill: Option<Rgba>, opaque: bool, e: &Extrude, a: Affine, clip: Option<&Mask>) {
    let scale = a.determinant().abs().sqrt().max(1e-6);
    let faces = extrusion_faces(local, stroke, even_odd, fill, opaque, e, (0.4 / scale).max(0.01));
    // A hairline of each side's own colour, a pixel wide, covers the seams where faces meet
    // (and where the sides meet the object).
    let hair = tiny_skia::Stroke { width: (1.0 / scale) as f32, line_join: tiny_skia::LineJoin::Round, ..Default::default() };
    let mut paint = tiny_skia::Paint { anti_alias: true, ..Default::default() };
    for f in faces {
        let Some(sp) = to_skia_path(&f.path) else { continue };
        if f.cap {
            paint.shader = tiny_skia::Shader::SolidColor(skia_color(f.color));
            target.fill_path(&sp, &paint, FillRule::EvenOdd, skia_xf(a), clip);
            continue;
        }
        let shaded = f.shaded.and_then(|(p0, p1, c1)| {
            tiny_skia::LinearGradient::new(
                tiny_skia::Point::from_xy(p0.x as f32, p0.y as f32),
                tiny_skia::Point::from_xy(p1.x as f32, p1.y as f32),
                vec![tiny_skia::GradientStop::new(0.0, skia_color(f.color)), tiny_skia::GradientStop::new(1.0, skia_color(c1))],
                tiny_skia::SpreadMode::Pad,
                tiny_skia::Transform::identity(),
            )
        });
        paint.shader = shaded.unwrap_or(tiny_skia::Shader::SolidColor(skia_color(f.color)));
        target.fill_path(&sp, &paint, FillRule::Winding, skia_xf(a), clip);
        target.stroke_path(&sp, &paint, &hair, skia_xf(a), clip);
    }
}

/// Fades an object drawn alone in `layer`: its opacity goes from `from` to `to` along the fade
/// (or out from its centre), `bx` being the object's box and `a` its units → layer pixels.
pub fn apply_fade(layer: &mut Pixmap, f: &Fade, bx: Rect, a: Affine) {
    if bx.width() <= 1e-9 || bx.height() <= 1e-9 || a.determinant().abs() < 1e-12 {
        return;
    }
    let inv = a.inverse();
    let (w, h) = (layer.width(), layer.height());
    let (sx, sy, ex, ey) = (f.start[0], f.start[1], f.end[0], f.end[1]);
    let (dx, dy) = (ex - sx, ey - sy);
    let l2 = (dx * dx + dy * dy).max(1e-9);
    let pixels = layer.pixels_mut();
    for y in 0..h {
        for x in 0..w {
            let i = (y * w + x) as usize;
            let px = pixels[i];
            if px.alpha() == 0 {
                continue;
            }
            let p = inv * Point::new(x as f64 + 0.5, y as f64 + 0.5);
            let (u, v) = ((p.x - bx.x0) / bx.width(), (p.y - bx.y0) / bx.height());
            let t = if f.radial { ((u - sx).powi(2) + (v - sy).powi(2)).sqrt() / l2.sqrt() } else { ((u - sx) * dx + (v - sy) * dy) / l2 };
            let o = f.from + (f.to - f.from) * t.clamp(0.0, 1.0) as f32;
            let k = o.clamp(0.0, 1.0);
            let m = |c: u8| (c as f32 * k + 0.5) as u8;
            pixels[i] = tiny_skia::PremultipliedColorU8::from_rgba(m(px.red()), m(px.green()), m(px.blue()), m(px.alpha())).unwrap_or(px);
        }
    }
}

/// A text frame's glyphs as outlines bent by the envelope or perspective of its box.
pub fn draw_warped_glyphs(target: &mut Pixmap, fl: &crate::text::FrameLayout, vfx: &VectorFx, bx: Rect, fx: Affine, clip: Option<&Mask>) {
    let mut paint = tiny_skia::Paint { anti_alias: true, ..Default::default() };
    for g in &fl.glyphs {
        let Some(gp) = g.font.glyph_path(g.gid) else { continue };
        let mut b = crate::strokes::skia_to_bez(&gp);
        b.apply_affine(crate::text::glyph_affine(Affine::IDENTITY, g));
        let warped = vfx.warp_path(&b, bx);
        if let Some(sp) = to_skia_path(&warped) {
            paint.set_color(skia_color(g.color));
            target.fill_path(&sp, &paint, FillRule::Winding, skia_xf(fx), clip);
        }
    }
    // The letters' own strokes, bent with them.
    crate::render::draw_letter_strokes(target, fl, fx, clip, Some(&|l: &BezPath| vfx.warp_path(l, bx)));
    for d in &fl.decos {
        let r = Rect::new(d.x0, d.y - d.thick / 2.0, d.x1, d.y + d.thick / 2.0);
        let warped = vfx.warp_path(&kurbo::Shape::to_path(&r, 0.1), bx);
        if let Some(sp) = to_skia_path(&warped) {
            paint.set_color(skia_color(d.color));
            target.fill_path(&sp, &paint, FillRule::Winding, skia_xf(fx), clip);
        }
    }
}

#[cfg(test)]
mod extrude_look {
    use super::*;

    fn star() -> BezPath {
        let mut b = BezPath::new();
        for i in 0..10 {
            let r = if i % 2 == 0 { 60.0 } else { 26.0 };
            let a = std::f64::consts::PI * (i as f64 / 5.0) - std::f64::consts::FRAC_PI_2;
            let p = Point::new(80.0 + r * a.cos(), 80.0 + r * a.sin());
            if i == 0 {
                b.move_to(p);
            } else {
                b.line_to(p);
            }
        }
        b.close_path();
        b
    }

    #[test]
    #[ignore]
    fn extrusion_pictures() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/extrude_look");
        let _ = std::fs::create_dir_all(&dir);
        let shapes = [("star", star()), ("circle", kurbo::Shape::to_path(&kurbo::Circle::new((80.0, 80.0), 50.0), 0.1))];
        for (name, path) in shapes {
            for (k, (kname, front, base)) in EXTRUDE_KINDS.iter().enumerate() {
                let mut pm = Pixmap::new(480, 480).unwrap();
                pm.fill(tiny_skia::Color::WHITE);
                let e = Extrude { front: *front, base: *base, depth: 40.0, ..Default::default() };
                let a = Affine::scale(2.0) * Affine::translate((40.0, 40.0));
                let fill = Rgba::hex(0xF2A23A);
                if !e.front {
                    draw_extrusion_with(&mut pm, &path, None, true, Some(fill), true, &e, a, None);
                }
                let sp = to_skia_path(&path).unwrap();
                let mut paint = tiny_skia::Paint { anti_alias: true, ..Default::default() };
                paint.set_color(skia_color(fill));
                pm.fill_path(&sp, &paint, FillRule::EvenOdd, skia_xf(a), None);
                if e.front {
                    draw_extrusion_with(&mut pm, &path, None, true, Some(fill), true, &e, a, None);
                    if let Some(f) = extrusion_far(&path, None, &e, 0.05) {
                        pm.fill_path(&sp, &paint, FillRule::EvenOdd, skia_xf(a * f), None);
                    }
                }
                pm.save_png(dir.join(format!("{name}-{k}-{}.png", kname.replace(' ', "_")))).unwrap();
            }
        }
    }
}
