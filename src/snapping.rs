//! Snapping, with every kind of target professional vector editors offer, chosen in the magnet's
//! list: the boxes of objects (edges, corners, edge midpoints, centres), their paths (anywhere on
//! them, where they cross, corner and smooth nodes, midpoints of straight stretches, the centre of
//! each shape), other points (the centre of turn, text baselines and anchors), the Lienzo
//! (borders, margins, guides, the grid's crossings and lines), alignment with other points (also
//! the nodes of the same path), equal distances between objects, lines that meet a path square or
//! touch it, and the edges of masks and clipping paths.

use crate::app::DocTab;
use crate::model::*;
use kurbo::{ParamCurve, ParamCurveDeriv, ParamCurveNearest, Point, Rect, Vec2};

/// How far (page units) the flattened pieces of the outlines may stray from their curves; what
/// snaps to a curve is then put on the curve itself.
const FLAT: f64 = 0.25;

/// What snaps (saved with the settings).
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct SnapOpts {
    /// Boxes: their edges, corners, the middle of each edge and their centres.
    pub bounds: bool,
    pub corners: bool,
    pub mids: bool,
    pub centers: bool,
    /// Paths: anywhere on them, where two cross, their nodes by kind (cúspide, suavizado,
    /// simétrico: the three kinds of node YA! Design draws; 2026-12-26), the middle of straight
    /// stretches and each shape's own centre.
    pub paths: bool,
    pub crossings: bool,
    /// Nodos de cúspide.
    pub nodes: bool,
    /// Nodos suavizados.
    pub smooth: bool,
    pub line_mids: bool,
    pub obj_mids: bool,
    /// Nodos simétricos.
    pub symmetric: bool,
    /// Other points: the selection's centre of turn; text baselines and where text starts.
    pub rot_centers: bool,
    pub baselines: bool,
    /// The Lienzo: its edges and middle, margins (columns, gutters, bleed), guides, the grid's
    /// crossings and its lines (the grid while it shows).
    pub page: bool,
    pub margins: bool,
    pub guides: bool,
    pub grid: bool,
    pub grid_lines: bool,
    /// Lined up across or down with other points; with the other nodes of the same path.
    pub align: bool,
    pub align_self: bool,
    /// The same distance to its neighbours as there is between other objects.
    pub distrib: bool,
    /// A line drawn from a point meets a path square, or touches a curve.
    pub perp: bool,
    pub tangent: bool,
    /// The edges of masks and the paths of clipping masks.
    pub masks: bool,
    pub clips: bool,
    /// Whole points (the pixels of a Pixel document): what doesn't snap to anything lands on
    /// them.
    pub pixels: bool,
    /// Show where it snapped.
    pub show: bool,
    /// How near it has to come to snap, in screen points.
    pub radius: f32,
    /// The magnet's list shows the blocks with every kind (Avanzado) or the blocks alone
    /// (Sencillo).
    pub advanced: bool,
}

impl Default for SnapOpts {
    fn default() -> Self {
        SnapOpts {
            bounds: true,
            corners: true,
            mids: false,
            centers: true,
            paths: true,
            crossings: true,
            nodes: true,
            smooth: true,
            line_mids: false,
            obj_mids: false,
            symmetric: true,
            rot_centers: false,
            baselines: false,
            page: true,
            margins: true,
            guides: true,
            grid: true,
            grid_lines: true,
            align: true,
            align_self: false,
            distrib: false,
            perp: false,
            tangent: false,
            masks: false,
            clips: false,
            pixels: false,
            show: true,
            radius: 6.0,
            advanced: false,
        }
    }
}

/// One of the options: its name, what it does, and the group it is in.
pub struct SnapItem {
    pub name: &'static str,
    pub help: &'static str,
    pub group: usize,
}

const fn item(name: &'static str, help: &'static str, group: usize) -> SnapItem {
    SnapItem { name, help, group }
}

impl SnapOpts {
    /// Nothing snaps (a start for choosing a few): every kind off but «Puntos enteros» and
    /// «Mostrar el ajuste».
    pub fn none() -> SnapOpts {
        let mut o = SnapOpts::default();
        for i in (0..Self::ITEMS.len()).filter(|i| !matches!(*i, 24 | 25)) {
            o.set(i, false);
        }
        o
    }
    /// The options in the order the magnet's lists show them: «Nodos simétricos» (the last one
    /// added) right after the other two kinds of node.
    pub fn order() -> impl Iterator<Item = usize> {
        (0..=7).chain([26]).chain(8..=25)
    }

    /// The groups of the advanced list.
    pub const GROUPS: [&'static str; 9] = ["Cajas", "Nodos y trazados", "Otros puntos", "Lienzo", "Alineación y distribución", "Líneas", "Máscaras y recortes", "Precisión", ""];
    /// Every option, by index (the lists show them in `order()`).
    pub const ITEMS: [SnapItem; 27] = [
        item("Bordes", "Los lados de la caja de cada objeto", 0),
        item("Esquinas", "Las esquinas de la caja de cada objeto", 0),
        item("Puntos medios de los bordes", "El centro de cada lado de la caja de los objetos", 0),
        item("Centros", "El centro de la caja de cada objeto", 0),
        item("Trazados", "Cualquier punto de los trazados de los objetos", 1),
        item("Intersecciones", "Donde se cruzan dos trazados", 1),
        item("Nodos de cúspide", "Los nodos de cúspide: el trazado cambia de dirección en ellos, sus manejadores van cada uno por su lado", 1),
        item("Nodos suavizados", "Los nodos suavizados: sus manejadores en línea, cada uno con su largo", 1),
        item("Puntos medios de las líneas", "El centro de cada tramo recto de los trazados", 1),
        item("Centros de las formas", "El centro de la forma de cada objeto (su centroide)", 1),
        item("Centros de giro", "El punto central de la selección, sobre el que gira", 2),
        item("Líneas base y anclas del texto", "La línea base de cada renglón y el punto donde empieza el texto", 2),
        item("Bordes del Lienzo", "Los bordes del Lienzo y sus líneas centrales", 3),
        item("Márgenes", "Los márgenes, cada columna y su medianil, y el sangrado", 3),
        item("Guías", "Las guías del Lienzo y las de su Lienzo Maestro", 3),
        item("Cuadrícula", "Los cruces de la cuadrícula, mientras se ve", 3),
        item("Líneas de la cuadrícula", "Las líneas de la cuadrícula, mientras se ve", 3),
        item("Alineación", "En línea, en horizontal o en vertical, con los puntos de otros objetos", 4),
        item("Nodos del mismo trazado", "En línea con los demás nodos del trazado que se edita", 4),
        item("Distancias iguales", "A la misma distancia de sus vecinos que hay entre otros objetos", 4),
        item("Perpendiculares", "La línea que se dibuja llega a un trazado en ángulo recto", 5),
        item("Tangentes", "La línea que se dibuja llega a una curva rozándola, como una tangente", 5),
        item("Máscaras", "Los bordes de las máscaras de los objetos", 6),
        item("Recortes", "Los trazados de las máscaras de recorte", 6),
        item("Puntos enteros (píxeles)", "Lo que no se ajusta a nada cae en puntos enteros, o en los píxeles de un documento de píxeles", 7),
        item("Mostrar el ajuste", "Señala el punto o la línea donde se ajusta y qué es", 7),
        item("Nodos simétricos", "Los nodos simétricos: sus manejadores en línea y del mismo largo", 1),
    ];
    /// The blocks: the groups (but the last, empty one), each with a checkbox that turns all its
    /// kinds on or off at once; the simple list shows them alone, the advanced one with their
    /// kinds.
    pub const BLOCKS: usize = 8;
    fn slot(&mut self, i: usize) -> &mut bool {
        match i {
            0 => &mut self.bounds,
            1 => &mut self.corners,
            2 => &mut self.mids,
            3 => &mut self.centers,
            4 => &mut self.paths,
            5 => &mut self.crossings,
            6 => &mut self.nodes,
            7 => &mut self.smooth,
            8 => &mut self.line_mids,
            9 => &mut self.obj_mids,
            10 => &mut self.rot_centers,
            11 => &mut self.baselines,
            12 => &mut self.page,
            13 => &mut self.margins,
            14 => &mut self.guides,
            15 => &mut self.grid,
            16 => &mut self.grid_lines,
            17 => &mut self.align,
            18 => &mut self.align_self,
            19 => &mut self.distrib,
            20 => &mut self.perp,
            21 => &mut self.tangent,
            22 => &mut self.masks,
            23 => &mut self.clips,
            24 => &mut self.pixels,
            26 => &mut self.symmetric,
            _ => &mut self.show,
        }
    }
    pub fn get(&self, i: usize) -> bool {
        let mut c = *self;
        *c.slot(i)
    }
    pub fn set(&mut self, i: usize, v: bool) {
        *self.slot(i) = v;
    }
    pub fn flip(&mut self, i: usize) {
        let v = self.slot(i);
        *v = !*v;
    }
    /// Block `g`: all its kinds snap (`Some(true)`), none (`Some(false)`) or some (`None`).
    pub fn block(&self, g: usize) -> Option<bool> {
        let kinds: Vec<bool> = (0..Self::ITEMS.len()).filter(|i| Self::ITEMS[*i].group == g).map(|i| self.get(i)).collect();
        match kinds.iter().filter(|on| **on).count() {
            0 => Some(false),
            n if n == kinds.len() => Some(true),
            _ => None,
        }
    }
    /// Turns every kind of block `g` on or off.
    pub fn set_block(&mut self, g: usize, on: bool) {
        for i in (0..Self::ITEMS.len()).filter(|i| Self::ITEMS[*i].group == g) {
            self.set(i, on);
        }
    }
    /// A block's pop-up help: its kinds, in a sentence.
    pub fn block_help(g: usize) -> String {
        let names: Vec<String> = Self::ITEMS
            .iter()
            .filter(|it| it.group == g)
            .enumerate()
            .map(|(k, it)| {
                let mut c = it.name.chars();
                match c.next() {
                    Some(f) if k > 0 => f.to_lowercase().chain(c).collect(),
                    _ => it.name.to_string(),
                }
            })
            .collect();
        match names.split_last() {
            Some((last, rest)) if !rest.is_empty() => format!("{} y {last}", rest.join(", ")),
            _ => names.concat(),
        }
    }
}

/// The checks of --selftest: the magnet's blocks are the eight groups, in order, each kind in one
/// of them; a block's checkbox turns all its kinds on or off at once (no other block's), and shows
/// partly on while only some of them are.
pub fn self_checks() -> Vec<(String, bool)> {
    let names = ["Cajas", "Nodos y trazados", "Otros puntos", "Lienzo", "Alineación y distribución", "Líneas", "Máscaras y recortes", "Precisión"];
    let n = SnapOpts::ITEMS.len();
    let blocks = SnapOpts::GROUPS[..SnapOpts::BLOCKS] == names[..] && SnapOpts::ITEMS.iter().all(|it| it.group < SnapOpts::BLOCKS) && (0..SnapOpts::BLOCKS).all(|g| SnapOpts::ITEMS.iter().any(|it| it.group == g));
    let mut switches = true;
    for g in 0..SnapOpts::BLOCKS {
        for start in [SnapOpts::default(), SnapOpts::none()] {
            for on in [true, false] {
                let mut o = start;
                o.set_block(g, on);
                let own = (0..n).filter(|i| SnapOpts::ITEMS[*i].group == g).all(|i| o.get(i) == on);
                let others = (0..n).filter(|i| SnapOpts::ITEMS[*i].group != g).all(|i| o.get(i) == start.get(i));
                switches &= own && others && o.block(g) == Some(on) && o.radius == start.radius && o.advanced == start.advanced;
            }
        }
    }
    // The usual start: Cajas partly on (not the edges' midpoints), Lienzo all on, Otros puntos off.
    let d = SnapOpts::default();
    let mixed = d.block(0).is_none() && d.block(3) == Some(true) && d.block(2) == Some(false);
    let help = SnapOpts::block_help(3) == "Bordes del Lienzo, márgenes, guías, cuadrícula y líneas de la cuadrícula";
    let ok = blocks && switches && mixed && help;
    vec![(format!("ajuste por bloques: los ocho bloques con todas las clases {blocks}; cada casilla enciende y apaga todas las suyas y solo las suyas {switches}; a medias cuando solo algunas lo están {mixed}; su ayuda las nombra {help}"), ok)]
}

/// The checks of --selftest that every kind of snapping works, each turned on alone (and not
/// when it's off), on a Lienzo with a rectangle, a circle, a triangle, lines, a smooth node, a
/// text, a clipping frame, a masked object and guides: (what, passed).
pub fn option_checks(fonts: &crate::text::FontDb) -> Vec<(String, bool)> {
    use crate::pennodes::{add_shape, check_tab};
    let mut tab = check_tab();
    let ink = StrokeStyle::solid(Rgba::BLACK, 1.0);
    let corners = |pts: &[[f64; 2]], closed: bool| VPath { subs: vec![SubPath { nodes: pts.iter().map(|p| PNode::corner(p[0], p[1])).collect(), closed }] };
    let shape = |tab: &mut DocTab, name: &str, geom: Geom, xf: Xf, frame: bool| -> u64 {
        let id = tab.doc.new_id();
        tab.insert(0, Node::new(id, name, Kind::Shape(ShapeData { geom, fill: Paint::Solid(Rgba::hex(0xA9D2F5)), stroke: StrokeStyle::default(), xf, frame })));
        id
    };
    // A rectangle 100 × 60 at (100, 100); a circle of radius 40 round (300, 220); a triangle;
    // a straight line; a curve with a smooth node at (300, 90); a line across the circle.
    let r = shape(&mut tab, "R", Geom::Rect { w: 100.0, h: 60.0, r: 0.0, rc: None, ck: None }, Xf::translate(100.0, 100.0), false);
    let circle = shape(&mut tab, "C", Geom::Ellipse { w: 80.0, h: 80.0 }, Xf::translate(260.0, 180.0), false);
    // Its outline: curves that are a circle only nearly. Where a line meets it, the place nearest
    // `near`, exactly; where a line from `f` touches it (by halving), the place nearest `near`.
    let ring: Vec<kurbo::PathSeg> = tab.doc.get(circle).and_then(outline_of).map(|b| b.segments().collect()).unwrap_or_default();
    let ring_meets = |line: kurbo::Line, near: Point| -> Point {
        let all = ring.iter().flat_map(|s| s.intersect_line(line)).map(|x| line.eval(x.line_t));
        all.min_by(|a, b| a.distance(near).total_cmp(&b.distance(near))).unwrap_or(near)
    };
    let ring_touch = |f: Point, near: Point| -> Point {
        let mut all = vec![];
        for seg in &ring {
            let (c, d) = (seg.to_cubic(), seg.to_cubic().deriv());
            let g = |t: f64| (c.eval(t) - f).cross(d.eval(t).to_vec2());
            for i in 0..64 {
                let (mut a, mut b) = (i as f64 / 64.0, (i + 1) as f64 / 64.0);
                if g(a) * g(b) > 0.0 {
                    continue;
                }
                for _ in 0..80 {
                    let m = (a + b) / 2.0;
                    if g(a) * g(m) <= 0.0 {
                        b = m;
                    } else {
                        a = m;
                    }
                }
                all.push(c.eval((a + b) / 2.0));
            }
        }
        all.into_iter().min_by(|a, b| a.distance(near).total_cmp(&b.distance(near))).unwrap_or(near)
    };
    let tri = add_shape(&mut tab, "T", corners(&[[40.0, 250.0], [120.0, 250.0], [40.0, 290.0]], true), Paint::Solid(Rgba::hex(0xF5C2A9)), StrokeStyle::default(), Xf::default());
    add_shape(&mut tab, "L", corners(&[[220.0, 40.0], [380.0, 40.0]], false), Paint::None, ink.clone(), Xf::default());
    // (A suavizado node: its handles in line, each its own length.)
    let smooth = VPath { subs: vec![SubPath { nodes: vec![PNode::corner(220.0, 80.0), PNode { p: [300.0, 90.0], cin: [280.0, 90.0], cout: [330.0, 90.0], smooth: true, sym: false, connector: false }, PNode::corner(380.0, 80.0)], closed: false }] };
    add_shape(&mut tab, "S", smooth, Paint::None, ink.clone(), Xf::default());
    add_shape(&mut tab, "H", corners(&[[230.0, 200.0], [370.0, 200.0]], false), Paint::None, ink.clone(), Xf::default());
    // Two squares in a row (for equal distances), up at the top.
    add_shape(&mut tab, "Q1", corners(&[[100.0, 0.0], [120.0, 0.0], [120.0, 12.0], [100.0, 12.0]], true), Paint::Solid(Rgba::BLACK), StrokeStyle::default(), Xf::default());
    add_shape(&mut tab, "Q2", corners(&[[140.0, 0.0], [160.0, 0.0], [160.0, 12.0], [140.0, 12.0]], true), Paint::Solid(Rgba::BLACK), StrokeStyle::default(), Xf::default());
    // A clipping frame holding a circle; the triangle masked by a picture 20 × 10 at (150, 270).
    let frame = shape(&mut tab, "Marco", Geom::Rect { w: 50.0, h: 40.0, r: 0.0, rc: None, ck: None }, Xf::translate(20.0, 20.0), true);
    let kid = tab.doc.new_id();
    if let Some(f) = tab.doc.get_mut(frame) {
        f.children.push(Node::new(kid, "Dentro", Kind::Shape(ShapeData { geom: Geom::Ellipse { w: 30.0, h: 30.0 }, fill: Paint::Solid(Rgba::BLACK), stroke: StrokeStyle::default(), xf: Xf::translate(30.0, 25.0), frame: false })));
    }
    if let Some(t) = tab.doc.get_mut(tri) {
        t.mask = Some(MaskData { raster: Raster::new(20, 10), xf: Xf::translate(150.0, 270.0), enabled: true });
    }
    // A text frame at (20, 120).
    let (sid, fid) = (tab.doc.new_id(), tab.doc.new_id());
    let cf = CharFmt { family: "Georgia".into(), style: "Regular".into(), size: 12.0, ..Default::default() };
    tab.doc.stories.push(Story::new(sid, vec![Para::new("Hola", "[Párrafo básico]", cf, ParaFmt::default())], vec![fid]));
    let td = TextData { kind: TextKind::Frame, w: 60.0, h: 40.0, xf: Xf::translate(20.0, 120.0), story: sid, columns: 1, gutter: 0.0, inset: 0.0, valign: VAlign::Top, fill: Paint::None, stroke: StrokeStyle::default(), opts: FrameOpts::default() };
    tab.insert(0, Node::new(fid, "Texto", Kind::Text(td)));
    tab.relayout(fonts);
    let base = tab.layouts.get(&sid).and_then(|l| l.frame(fid)).and_then(|f| f.lines.first().map(|l| (l.carets.first().copied().unwrap_or(0.0), l.baseline)));
    // Margins of 30, a guide down at 250 and one through (50, 150) turned 30°, the grid every 10.
    tab.doc.pages[0].margins = [30.0; 4];
    tab.doc.pages[0].guides.push(Guide::new(true, 250.0));
    let slanted = Guide::through(Point::new(50.0, 150.0), 30.0);
    tab.doc.pages[0].guides.push(slanted);
    tab.doc.look.grid_size = 10.0;
    tab.sel = vec![r];
    let rb = tab.doc.get(r).and_then(|n| n.page_bounds()).unwrap_or_default();
    let only = |i: usize| {
        let mut o = SnapOpts::none();
        o.set(i, true);
        o
    };
    // Snapped with option `i` alone (and `extra`), within 6 points.
    let hit = |i: usize, extra: &[usize], p: Point, from: Option<Point>| {
        let mut o = only(i);
        for e in extra {
            o.set(*e, true);
        }
        snap_targets(&tab, 0, &[], &o, true).snap(p, 6.0, from)
    };
    let near = |a: Point, b: Point| (a - b).hypot() < 1e-6;
    let mut results: Vec<(&str, bool)> = vec![];
    // Each option: it snaps where and to what it should, and with it off (all off) it doesn't.
    let case = |name: &'static str, i: usize, p: Point, from: Option<Point>, want: Point, kind: SnapKind| -> (&'static str, bool) {
        let h = hit(i, &[], p, from);
        let off = snap_targets(&tab, 0, &[], &SnapOpts::none(), true).snap(p, 6.0, from);
        (name, near(h.at, want) && h.kind == Some(kind) && !off.snapped() && off.kind.is_none())
    };
    results.push(case("Bordes", 0, Point::new(rb.x0 + 1.0, 30.0), None, Point::new(rb.x0, 30.0), SnapKind::Edge));
    results.push(case("Esquinas", 1, Point::new(rb.x1 + 2.0, rb.y0 - 2.0), None, Point::new(rb.x1, rb.y0), SnapKind::Corner));
    results.push(case("Puntos medios de los bordes", 2, Point::new(rb.center().x + 1.0, rb.y0 + 1.5), None, Point::new(rb.center().x, rb.y0), SnapKind::EdgeMid));
    results.push(case("Centros", 3, rb.center() + Vec2::new(2.0, 1.0), None, rb.center(), SnapKind::Center));
    // Anywhere on a path: on the circle exactly (not on a chord), and on each side of the
    // rectangle (the left one is the stretch that closes it).
    let on_circle = Point::new(300.0, 220.0) + Vec2::new(1.0, -1.0).normalize() * 42.0;
    let off_ring = |q: Point| ring.iter().map(|s| s.nearest(q, 1e-12).distance_sq).fold(f64::INFINITY, f64::min).sqrt();
    let circle_ok = [on_circle, Point::new(300.0, 220.0) + Vec2::from_angle(-0.35) * 41.5].iter().all(|p| {
        let h = hit(4, &[], *p, None);
        h.kind == Some(SnapKind::Path) && off_ring(h.at) < 1e-6
    });
    let sides = [(Point::new(150.0, 101.5), Point::new(150.0, 100.0)), (Point::new(198.5, 130.0), Point::new(200.0, 130.0)), (Point::new(150.0, 158.5), Point::new(150.0, 160.0)), (Point::new(101.5, 130.0), Point::new(100.0, 130.0))];
    let sides_ok = sides.iter().all(|(p, q)| {
        let h = hit(4, &[], *p, None);
        h.kind == Some(SnapKind::Path) && near(h.at, *q)
    });
    results.push(("Trazados (sobre la curva misma y en todos los lados, el que cierra también)", circle_ok && sides_ok && !snap_targets(&tab, 0, &[], &SnapOpts::none(), true).snap(on_circle, 6.0, None).snapped()));
    let cross = ring_meets(kurbo::Line::new((200.0, 200.0), (400.0, 200.0)), Point::new(300.0 - 1200f64.sqrt(), 200.0));
    results.push(case("Intersecciones (exactas en la curva)", 5, cross + Vec2::new(1.0, 1.2), None, cross, SnapKind::Crossing));
    results.push(case("Nodos de cúspide", 6, Point::new(101.5, 98.5), None, Point::new(100.0, 100.0), SnapKind::Cusp));
    results.push(case("Nodos suavizados", 7, Point::new(301.5, 91.5), None, Point::new(300.0, 90.0), SnapKind::Smooth));
    // The circle's nodes: their handles in line and as long as each other.
    results.push(case("Nodos simétricos", 26, Point::new(341.5, 221.5), None, Point::new(340.0, 220.0), SnapKind::Symmetric));
    results.push(case("Puntos medios de las líneas", 8, Point::new(301.5, 41.5), None, Point::new(300.0, 40.0), SnapKind::LineMid));
    let h = hit(9, &[], Point::new(68.0, 265.0), None);
    results.push(("Centros de las formas (el centroide del triángulo)", h.kind == Some(SnapKind::ShapeMid) && (h.at - Point::new(200.0 / 3.0, 790.0 / 3.0)).hypot() < 1e-6));
    // The centre of turn: of what is chosen; not while that is what moves (it moves with it).
    let o = only(10);
    let pivot = tab.pivot_point().unwrap_or_default();
    let h = snap_targets(&tab, 0, &[], &o, true).snap(pivot + Vec2::new(1.5, 1.5), 6.0, None);
    let moving = snap_targets(&tab, 0, &[r], &o, true).snap(pivot + Vec2::new(1.5, 1.5), 6.0, None);
    results.push(("Centros de giro (no el de lo que se mueve)", h.kind == Some(SnapKind::Pivot) && near(h.at, pivot) && !moving.snapped()));
    // Text: the baseline of each line, and where the text starts.
    let text_ok = base.is_some_and(|(x0, b)| {
        let (h1, h2) = (hit(11, &[], Point::new(50.0, 120.0 + b + 1.5), None), hit(11, &[], Point::new(20.0 + x0 + 1.5, 120.0 + b - 1.5), None));
        h1.kind == Some(SnapKind::Baseline) && (h1.at.y - 120.0 - b).abs() < 1e-9 && h2.kind == Some(SnapKind::TextAnchor) && near(h2.at, Point::new(20.0 + x0, 120.0 + b))
    });
    results.push(("Líneas base y anclas del texto", text_ok));
    let h = hit(12, &[], Point::new(201.5, 151.5), None);
    results.push(("Bordes del Lienzo (su centro: las dos líneas, nombradas las dos)", near(h.at, Point::new(200.0, 150.0)) && h.kind == Some(SnapKind::Page) && h.kind2 == Some(SnapKind::Page) && h.lines.len() == 2));
    results.push(case("Márgenes", 13, Point::new(31.5, 75.0), None, Point::new(30.0, 75.0), SnapKind::Margin));
    results.push(case("Guías", 14, Point::new(251.5, 10.0), None, Point::new(250.0, 10.0), SnapKind::Guide));
    let on_slant = Point::new(50.0, 150.0) + slanted.dir() * 60.0;
    let h = hit(14, &[], on_slant + Vec2::new(-slanted.dir().y, slanted.dir().x) * 2.0, None);
    results.push(("Guías inclinadas", h.kind == Some(SnapKind::Guide) && slanted.dist(h.at) < 1e-9));
    results.push(case("Cuadrícula", 15, Point::new(51.5, 48.5), None, Point::new(50.0, 50.0), SnapKind::GridPoint));
    let g = snap_targets(&tab, 0, &[], &only(16), true).snap(Point::new(51.5, 45.0), 3.0, None);
    let hidden = snap_targets(&tab, 0, &[], &only(16), false).snap(Point::new(51.5, 45.0), 3.0, None);
    results.push(("Líneas de la cuadrícula (mientras se ve)", near(g.at, Point::new(50.0, 45.0)) && g.kind == Some(SnapKind::GridLine) && !hidden.snapped()));
    results.push(case("Alineación", 17, Point::new(350.0, 101.5), None, Point::new(350.0, 100.0), SnapKind::Align));
    // The nodes of the path being edited that stay: lined up with them; the old way (lines from
    // the objects left out, the moving one too) gone.
    let mut t = snap_targets(&tab, 0, &[r], &only(18), true);
    let stale = t.snap(Point::new(350.0, 101.5), 6.0, None).snapped();
    t.own_nodes(&[(Point::new(123.0, 45.0), NODE_CUSP)], false);
    let h = t.snap(Point::new(10.0, 46.5), 6.0, None);
    let mut tn = snap_targets(&tab, 0, &[r], &only(6), true);
    tn.own_nodes(&[(Point::new(123.0, 45.0), NODE_CUSP)], true);
    let hn = tn.snap(Point::new(124.0, 46.0), 6.0, None);
    results.push(("Nodos del mismo trazado (los que no se mueven; también como nodos)", !stale && h.kind == Some(SnapKind::SamePath) && (h.at.y - 45.0).abs() < 1e-9 && hn.kind == Some(SnapKind::Cusp) && near(hn.at, Point::new(123.0, 45.0))));
    // Equal distances: a box 20 wide one point too far from the second square in the row.
    let (d, h) = snap_targets(&tab, 0, &[], &only(19), true).moved_hit(Rect::new(181.0, 0.0, 201.0, 12.0), Vec2::ZERO, 6.0);
    let (d_off, _) = snap_targets(&tab, 0, &[], &SnapOpts::none(), true).moved_hit(Rect::new(181.0, 0.0, 201.0, 12.0), Vec2::ZERO, 6.0);
    results.push(("Distancias iguales (se señala)", (d.x + 1.0).abs() < 1e-9 && h.kind == Some(SnapKind::Distance) && h.node.is_some() && d_off.x.abs() < 1e-9));
    // A line from above the circle meets it square at its top; from its left it touches it.
    results.push(case("Perpendiculares (exactas en la curva)", 20, Point::new(302.0, 182.0), Some(Point::new(300.0, 100.0)), Point::new(300.0, 180.0), SnapKind::Perpendicular));
    let touch = ring_touch(Point::new(200.0, 220.0), Point::new(284.0, 220.0 - (1.0f64 - 0.16).sqrt() * 40.0));
    results.push(case("Tangentes (exactas en la curva)", 21, touch + Vec2::new(1.0, 1.2), Some(Point::new(200.0, 220.0)), touch, SnapKind::Tangent));
    results.push(case("Máscaras", 22, Point::new(160.0, 271.2), None, Point::new(160.0, 270.0), SnapKind::Mask));
    results.push(case("Recortes", 23, Point::new(45.0, 21.5), None, Point::new(45.0, 20.0), SnapKind::Clip));
    let h = hit(24, &[], Point::new(10.3, 20.7), None);
    results.push(("Puntos enteros", near(h.at, Point::new(10.0, 21.0)) && h.kind.is_none()));
    // A path and a guide near at once: where they meet, both named.
    let mut o = only(4);
    o.guides = true;
    tab.doc.pages[0].guides.push(Guide::new(true, 280.0));
    let meet = ring_meets(kurbo::Line::new((280.0, 100.0), (280.0, 300.0)), Point::new(280.0, 220.0 - 1200f64.sqrt()));
    let h = snap_targets(&tab, 0, &[], &o, true).snap(meet + Vec2::new(1.0, 1.2), 6.0, None);
    let both = near(h.at, meet) && h.kind == Some(SnapKind::Path) && h.kind2 == Some(SnapKind::Guide) && h.label().as_deref() == Some("Trazado · Guía");
    // A guide lying on an object's edge: the guide is named.
    let mut o = only(0);
    o.guides = true;
    tab.doc.pages[0].guides.push(Guide::new(true, rb.x0));
    let h = snap_targets(&tab, 0, &[], &o, true).snap(Point::new(rb.x0 + 1.5, 30.0), 6.0, None);
    let on_edge = near(h.at, Point::new(rb.x0, 30.0)) && h.kind == Some(SnapKind::Guide);
    let failed: Vec<&str> = results.iter().filter(|r| !r.1).map(|r| r.0).collect();
    let all = failed.is_empty() && both && on_edge;
    vec![(format!("ajuste: cada clase funciona sola y no cuando está apagada ({} de {}{}); trazado y guía a la vez: donde se cruzan, las dos nombradas {both}; una guía sobre un borde se nombra «Guía» {on_edge}", results.len() - failed.len(), results.len(), if failed.is_empty() { String::new() } else { format!("; fallan: {}", failed.join(", ")) }), all)]
}

/// What a snap landed on (shown beside the point).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SnapKind {
    Edge,
    Corner,
    EdgeMid,
    Center,
    Path,
    Crossing,
    Cusp,
    Smooth,
    Symmetric,
    LineMid,
    ShapeMid,
    Pivot,
    Baseline,
    TextAnchor,
    Page,
    Margin,
    Guide,
    GridPoint,
    GridLine,
    Align,
    SamePath,
    Distance,
    Perpendicular,
    Tangent,
    Mask,
    Clip,
}

impl SnapKind {
    pub fn name(self) -> &'static str {
        match self {
            SnapKind::Edge => "Borde",
            SnapKind::Corner => "Esquina",
            SnapKind::EdgeMid => "Punto medio del borde",
            SnapKind::Center => "Centro",
            SnapKind::Path => "Trazado",
            SnapKind::Crossing => "Intersección",
            SnapKind::Cusp => "Nodo de cúspide",
            SnapKind::Smooth => "Nodo suavizado",
            SnapKind::Symmetric => "Nodo simétrico",
            SnapKind::LineMid => "Punto medio de la línea",
            SnapKind::ShapeMid => "Centro de la forma",
            SnapKind::Pivot => "Centro de giro",
            SnapKind::Baseline => "Línea base",
            SnapKind::TextAnchor => "Inicio del texto",
            SnapKind::Page => "Borde del Lienzo",
            SnapKind::Margin => "Margen",
            SnapKind::Guide => "Guía",
            SnapKind::GridPoint => "Cuadrícula",
            SnapKind::GridLine => "Línea de la cuadrícula",
            SnapKind::Align => "Alineación",
            SnapKind::SamePath => "Nodo del mismo trazado",
            SnapKind::Distance => "Distancia igual",
            SnapKind::Perpendicular => "Perpendicular",
            SnapKind::Tangent => "Tangente",
            SnapKind::Mask => "Máscara",
            SnapKind::Clip => "Recorte",
        }
    }
}

/// Where a point snapped: the point, the lines it landed on (across: x), the point target it
/// landed on, and what that was (and what else, when it landed on two things at once: a line
/// across and one down, a path and a guide).
#[derive(Clone, Debug, Default)]
pub struct SnapHit {
    pub at: Point,
    pub lines: Vec<(bool, f64)>,
    pub node: Option<Point>,
    pub kind: Option<SnapKind>,
    pub kind2: Option<SnapKind>,
}

impl SnapHit {
    /// Whether it snapped to anything (not just rounded to whole points).
    pub fn snapped(&self) -> bool {
        self.node.is_some() || !self.lines.is_empty()
    }
    /// What it landed on, named: one thing, or two («Guía · Borde»).
    pub fn label(&self) -> Option<String> {
        let k = self.kind?;
        Some(match self.kind2.filter(|k2| *k2 != k) {
            Some(k2) => format!("{} · {}", k.name(), k2.name()),
            None => k.name().to_string(),
        })
    }
}

/// What can be snapped to on a page.
pub struct SnapTargets {
    /// Lines across (x) and down (y), each with what it is.
    pub xs: Vec<f64>,
    pub ys: Vec<f64>,
    xk: Vec<SnapKind>,
    yk: Vec<SnapKind>,
    /// Points, each with what it is.
    pub pts: Vec<Point>,
    pk: Vec<SnapKind>,
    /// The outlines of the objects, flattened (object index, a, b, what it is, the curve it is a
    /// piece of): anywhere on a path, where two cross, perpendicular and tangent lines — found on
    /// the pieces, then made exact on their curves.
    segs: Vec<(usize, Point, Point, SnapKind, usize)>,
    /// Those curves (every stretch of the outlines, the closing ones too).
    curves: Vec<kurbo::PathSeg>,
    /// The other objects' boxes (equal distances).
    boxes: Vec<Rect>,
    /// The grid's step and origin (the page's rulers' zero), and whether its crossings and its
    /// lines snap.
    pub grid: Option<(f64, Point)>,
    grid_pts: bool,
    grid_lines: bool,
    /// What positions are rounded to (whole points or pixels), when asked.
    pub unit: Option<f64>,
    on: SnapOpts,
    /// Inclined guides: a point each passes through and its direction.
    slants: Vec<(Point, Vec2)>,
}

/// A node's kind for snapping: cúspide (its handles each their own way).
pub const NODE_CUSP: u8 = 0;
/// Suavizado: its handles in line, each its own length.
pub const NODE_SMOOTH: u8 = 1;
/// Simétrico: its handles in line and as long as each other.
pub const NODE_SYM: u8 = 2;

/// A path node's kind for snapping, as YA! Design draws it.
pub fn node_class(nd: &PNode) -> u8 {
    if !nd.smooth && !nd.connector {
        NODE_CUSP
    } else if nd.sym {
        NODE_SYM
    } else {
        NODE_SMOOTH
    }
}

/// The snap kind of a node of kind `c`.
fn node_kind(c: u8) -> SnapKind {
    match c {
        NODE_SYM => SnapKind::Symmetric,
        NODE_SMOOTH => SnapKind::Smooth,
        _ => SnapKind::Cusp,
    }
}

/// The nodes of an outline with their kind (cúspide; suavizado: its two tangents in line;
/// simétrico: in line and its two handles as long as each other, on curves), and the middle of
/// each straight stretch.
fn outline_points(b: &kurbo::BezPath, nodes: &mut Vec<(Point, u8)>, line_mids: &mut Vec<Point>) {
    let mut segs: Vec<kurbo::PathSeg> = vec![];
    let mut sub_starts: Vec<usize> = vec![];
    let mut closed: Vec<bool> = vec![];
    for el in b.elements() {
        if matches!(el, kurbo::PathEl::MoveTo(_)) {
            sub_starts.push(segs.len());
            closed.push(false);
        }
        if matches!(el, kurbo::PathEl::ClosePath) {
            if let Some(c) = closed.last_mut() {
                *c = true;
            }
        }
    }
    for s in b.segments() {
        segs.push(s);
    }
    let tangent_in = |s: &kurbo::PathSeg| -> Vec2 {
        match s {
            kurbo::PathSeg::Line(l) => l.p1 - l.p0,
            kurbo::PathSeg::Quad(q) => if q.p2.distance(q.p1) > 1e-9 { q.p2 - q.p1 } else { q.p2 - q.p0 },
            kurbo::PathSeg::Cubic(c) => if c.p3.distance(c.p2) > 1e-9 { c.p3 - c.p2 } else if c.p3.distance(c.p1) > 1e-9 { c.p3 - c.p1 } else { c.p3 - c.p0 },
        }
    };
    let tangent_out = |s: &kurbo::PathSeg| -> Vec2 {
        match s {
            kurbo::PathSeg::Line(l) => l.p1 - l.p0,
            kurbo::PathSeg::Quad(q) => if q.p1.distance(q.p0) > 1e-9 { q.p1 - q.p0 } else { q.p2 - q.p0 },
            kurbo::PathSeg::Cubic(c) => if c.p1.distance(c.p0) > 1e-9 { c.p1 - c.p0 } else if c.p2.distance(c.p0) > 1e-9 { c.p2 - c.p0 } else { c.p3 - c.p0 },
        }
    };
    let smooth = |a: Vec2, b: Vec2| -> bool {
        let (la, lb) = (a.hypot(), b.hypot());
        la > 1e-9 && lb > 1e-9 && a.dot(b) / (la * lb) > 0.9986
    };
    // Subpaths by their segment ranges.
    let mut bounds: Vec<(usize, usize, bool)> = vec![];
    for (k, &s0) in sub_starts.iter().enumerate() {
        let s1 = sub_starts.get(k + 1).copied().unwrap_or(segs.len());
        bounds.push((s0, s1, closed.get(k).copied().unwrap_or(false)));
    }
    for (s0, s1, closed) in bounds {
        if s1 <= s0 {
            continue;
        }
        let n = s1 - s0;
        for i in 0..n {
            let s = &segs[s0 + i];
            let start = s.eval(0.0);
            // The node at the start of this segment: smooth when the one before leads into it in
            // line (an open path's first node is a corner).
            let prev = if i > 0 { Some(&segs[s0 + i - 1]) } else if closed { Some(&segs[s1 - 1]) } else { None };
            let class = match prev {
                Some(p) if smooth(tangent_in(p), tangent_out(s)) => {
                    // Simétrico: curves on both sides with handles as long as each other.
                    let handles = match (p, s) {
                        (kurbo::PathSeg::Cubic(a), kurbo::PathSeg::Cubic(b)) => Some((a.p3.distance(a.p2), b.p1.distance(b.p0))),
                        (kurbo::PathSeg::Quad(a), kurbo::PathSeg::Quad(b)) => Some((a.p2.distance(a.p1), b.p1.distance(b.p0))),
                        _ => None,
                    };
                    match handles {
                        Some((hin, hout)) if hin > 1e-9 && hout > 1e-9 && (hin - hout).abs() <= 0.02 * hin.max(hout) => NODE_SYM,
                        _ => NODE_SMOOTH,
                    }
                }
                _ => NODE_CUSP,
            };
            nodes.push((start, class));
            if let kurbo::PathSeg::Line(l) = s {
                line_mids.push(l.p0.midpoint(l.p1));
            }
        }
        if !closed {
            nodes.push((segs[s1 - 1].eval(1.0), NODE_CUSP));
        }
    }
}

/// The centre of a shape's area (its centroid), from its outline flattened.
fn centroid(b: &kurbo::BezPath) -> Option<Point> {
    let mut pts: Vec<Point> = vec![];
    let (mut a, mut cx, mut cy) = (0.0, 0.0, 0.0);
    let mut flush = |pts: &mut Vec<Point>| {
        if pts.len() >= 3 {
            for i in 0..pts.len() {
                let (p, q) = (pts[i], pts[(i + 1) % pts.len()]);
                let c = p.x * q.y - q.x * p.y;
                a += c;
                cx += (p.x + q.x) * c;
                cy += (p.y + q.y) * c;
            }
        }
        pts.clear();
    };
    kurbo::flatten(b.iter(), 0.5, |el| match el {
        kurbo::PathEl::MoveTo(p) => {
            flush(&mut pts);
            pts.push(p);
        }
        kurbo::PathEl::LineTo(p) => pts.push(p),
        _ => {}
    });
    flush(&mut pts);
    (a.abs() > 1e-9).then(|| Point::new(cx / (3.0 * a), cy / (3.0 * a)))
}

fn outline_of(n: &Node) -> Option<kurbo::BezPath> {
    match &n.kind {
        Kind::Shape(s) => Some(s.xf.a() * s.geom.to_bez()),
        _ => None,
    }
}

/// What snaps on page `page` with the options `o` (the objects in `skip` left out); the grid
/// only while it shows.
pub fn snap_targets(tab: &DocTab, page: usize, skip: &[u64], o: &SnapOpts, grid_shown: bool) -> SnapTargets {
    let mut t = SnapTargets { xs: vec![], ys: vec![], xk: vec![], yk: vec![], pts: vec![], pk: vec![], segs: vec![], curves: vec![], boxes: vec![], grid: None, grid_pts: false, grid_lines: false, unit: None, on: *o, slants: vec![] };
    let Some(p) = tab.pages().get(page) else { return t };
    let lx = |t: &mut SnapTargets, v: f64, k: SnapKind| {
        t.xs.push(v);
        t.xk.push(k);
    };
    let ly = |t: &mut SnapTargets, v: f64, k: SnapKind| {
        t.ys.push(v);
        t.yk.push(k);
    };
    if o.page {
        for v in [0.0, p.w / 2.0, p.w] {
            lx(&mut t, v, SnapKind::Page);
        }
        for v in [0.0, p.h / 2.0, p.h] {
            ly(&mut t, v, SnapKind::Page);
        }
    }
    if o.margins {
        let [tm, l, b, r] = p.margins;
        let (l, r) = if !tab.masters_view && tab.doc.is_left_page(page) { (r, l) } else { (l, r) };
        lx(&mut t, l, SnapKind::Margin);
        lx(&mut t, p.w - r, SnapKind::Margin);
        ly(&mut t, tm, SnapKind::Margin);
        ly(&mut t, p.h - b, SnapKind::Margin);
        if p.columns > 1 {
            let n = p.columns as f64;
            let cw = (p.w - l - r - p.gutter * (n - 1.0)) / n;
            for c in 1..p.columns {
                let x0 = l + c as f64 * (cw + p.gutter) - p.gutter;
                lx(&mut t, x0, SnapKind::Margin);
                lx(&mut t, x0 + p.gutter, SnapKind::Margin);
            }
        }
        let bleed = tab.doc.bleed;
        if bleed > 0.0 {
            lx(&mut t, -bleed, SnapKind::Margin);
            lx(&mut t, p.w + bleed, SnapKind::Margin);
            ly(&mut t, -bleed, SnapKind::Margin);
            ly(&mut t, p.h + bleed, SnapKind::Margin);
        }
    }
    if o.guides {
        let master = if tab.masters_view { None } else { p.master.and_then(|m| tab.doc.masters.get(m)) };
        for g in p.guides.iter().chain(master.map(|m| m.guides.iter()).into_iter().flatten()) {
            if g.inclined() {
                t.slants.push((g.center(), g.dir()));
            } else if g.vertical {
                lx(&mut t, g.pos, SnapKind::Guide);
            } else {
                ly(&mut t, g.pos, SnapKind::Guide);
            }
        }
    }
    // The objects: their boxes, outlines, nodes and centres.
    let mut obj_pts: Vec<(Point, SnapKind)> = vec![];
    let mut obj_index = 0usize;
    for layer in &p.layers {
        let items: Vec<&Node> = if layer.is_group() { layer.children.iter().collect() } else { vec![layer] };
        for c in items {
            if skip.contains(&c.id) || !c.visible {
                continue;
            }
            if let Some(b) = c.page_bounds() {
                t.boxes.push(b);
                if o.bounds {
                    lx(&mut t, b.x0, SnapKind::Edge);
                    lx(&mut t, b.x1, SnapKind::Edge);
                    ly(&mut t, b.y0, SnapKind::Edge);
                    ly(&mut t, b.y1, SnapKind::Edge);
                }
                if o.corners {
                    for q in [Point::new(b.x0, b.y0), Point::new(b.x1, b.y0), Point::new(b.x1, b.y1), Point::new(b.x0, b.y1)] {
                        obj_pts.push((q, SnapKind::Corner));
                    }
                }
                if o.mids {
                    for q in [Point::new(b.center().x, b.y0), Point::new(b.x1, b.center().y), Point::new(b.center().x, b.y1), Point::new(b.x0, b.center().y)] {
                        obj_pts.push((q, SnapKind::EdgeMid));
                    }
                }
                if o.centers {
                    obj_pts.push((b.center(), SnapKind::Center));
                }
            }
            // Masks: the edges of the picture that masks the object.
            if o.masks {
                if let Some(m) = &c.mask {
                    let r = Rect::new(0.0, 0.0, m.raster.w() as f64, m.raster.h() as f64);
                    let a = m.xf.a();
                    let q = [a * Point::new(r.x0, r.y0), a * Point::new(r.x1, r.y0), a * Point::new(r.x1, r.y1), a * Point::new(r.x0, r.y1)];
                    for i in 0..4 {
                        obj_pts.push((q[i], SnapKind::Mask));
                        t.add_curve(obj_index, kurbo::PathSeg::Line(kurbo::Line::new(q[i], q[(i + 1) % 4])), SnapKind::Mask);
                    }
                }
            }
            let mut stack: Vec<&Node> = vec![c];
            while let Some(n) = stack.pop() {
                stack.extend(n.children.iter().filter(|k| k.visible));
                let Some(out) = outline_of(n) else { continue };
                let clip = matches!(&n.kind, Kind::Shape(s) if s.frame && !n.children.is_empty());
                if clip && !o.clips {
                    continue;
                }
                let pk_path = if clip { SnapKind::Clip } else { SnapKind::Path };
                if o.nodes || o.smooth || o.symmetric || o.line_mids || o.align {
                    let (mut ns, mut mids) = (vec![], vec![]);
                    outline_points(&out, &mut ns, &mut mids);
                    // A path's nodes by the kind it was drawn with (cúspide, suavizado,
                    // simétrico); a figure's, by its outline's shape.
                    if let Kind::Shape(ShapeData { geom: Geom::Path(vp), xf, .. }) = &n.kind {
                        if !n.vfx.warps() {
                            let a = xf.a();
                            ns = vp.subs.iter().flat_map(|sp| sp.nodes.iter()).map(|nd| (a * Point::new(nd.p[0], nd.p[1]), node_class(nd))).collect();
                        }
                    }
                    for (q, class) in ns {
                        obj_pts.push((q, if clip { SnapKind::Clip } else { node_kind(class) }));
                    }
                    if o.line_mids {
                        obj_pts.extend(mids.into_iter().map(|q| (q, SnapKind::LineMid)));
                    }
                }
                if o.obj_mids {
                    if let Some(q) = centroid(&out) {
                        obj_pts.push((q, SnapKind::ShapeMid));
                    }
                }
                if (o.paths || o.crossings || o.perp || o.tangent || clip) && t.segs.len() < 40000 {
                    // Every stretch, the one that closes a shape too.
                    for seg in out.segments() {
                        t.add_curve(obj_index, seg, pk_path);
                    }
                }
                if obj_pts.len() > 20000 {
                    break;
                }
            }
            // Text: each line's baseline and where the text starts.
            if o.baselines {
                if let Kind::Text(td) = &c.kind {
                    if let Some(fl) = tab.layouts.get(&td.story).and_then(|l| l.frame(c.id)) {
                        let a = td.xf.a();
                        let upright = a.as_coeffs()[1].abs() < 1e-9 && a.as_coeffs()[2].abs() < 1e-9;
                        for (k, l) in fl.lines.iter().enumerate() {
                            let x0 = l.carets.first().copied().unwrap_or(0.0);
                            let anchor = a * Point::new(x0, l.baseline);
                            if k == 0 {
                                obj_pts.push((anchor, SnapKind::TextAnchor));
                            }
                            if upright {
                                ly(&mut t, anchor.y, SnapKind::Baseline);
                            }
                        }
                    }
                }
            }
            obj_index += 1;
        }
    }
    // The centre of turn of the selection (not while what is chosen is what moves: it moves with
    // it).
    if o.rot_centers && !tab.sel.iter().any(|id| skip.contains(id)) {
        if let Some(q) = tab.pivot_point().filter(|_| tab.sel_page() == Some(page)) {
            obj_pts.push((q, SnapKind::Pivot));
        }
    }
    // Alignment: the points of the objects, lined up across and down.
    if o.align {
        for (q, _) in obj_pts.iter().take(3000) {
            lx(&mut t, q.x, SnapKind::Align);
            ly(&mut t, q.y, SnapKind::Align);
        }
    }
    // (Alignment with the other nodes of the path being edited or drawn: `own_nodes`, by the
    // node drags and the Pen, which know which nodes stay.)
    for (q, k) in obj_pts {
        // Kinds turned off only fed the alignment.
        let wanted = match k {
            SnapKind::Cusp => o.nodes,
            SnapKind::Smooth => o.smooth,
            SnapKind::Symmetric => o.symmetric,
            _ => true,
        };
        if wanted {
            t.pts.push(q);
            t.pk.push(k);
        }
    }
    t.grid = ((o.grid || o.grid_lines) && grid_shown).then(|| (tab.doc.look.grid_size.max(0.25), p.zero()));
    t.grid_pts = o.grid;
    t.grid_lines = o.grid_lines;
    t.unit = o.pixels.then(|| if tab.doc.kind == DocKind::Pixel { 72.0 / tab.doc.dpi.max(1.0) } else { 1.0 });
    t
}

/// The point of segment a–b nearest to `p`.
fn nearest_on(a: Point, b: Point, p: Point) -> Point {
    let d = b - a;
    let l2 = d.hypot2();
    if l2 < 1e-18 {
        return a;
    }
    let u = ((p - a).dot(d) / l2).clamp(0.0, 1.0);
    a + d * u
}

/// Where segments a–b and c–d cross, if they do.
fn crossing(a: Point, b: Point, c: Point, d: Point) -> Option<Point> {
    let (r, s) = (b - a, d - c);
    let den = r.cross(s);
    if den.abs() < 1e-12 {
        return None;
    }
    let u = (c - a).cross(s) / den;
    let v = (c - a).cross(r) / den;
    ((-1e-9..=1.0 + 1e-9).contains(&u) && (-1e-9..=1.0 + 1e-9).contains(&v)).then(|| a + r * u)
}

impl SnapTargets {
    /// The nearest line to `v` within `tol` on one axis (across: x), the grid's among them; of
    /// lines on each other, a guide's name (it is there to snap to).
    fn axis(&self, across: bool, v: f64, tol: f64) -> Option<(f64, SnapKind)> {
        let (cands, kinds) = if across { (&self.xs, &self.xk) } else { (&self.ys, &self.yk) };
        let mut best: Option<(f64, SnapKind)> = None;
        for (i, c) in cands.iter().enumerate() {
            let d = (c - v).abs();
            let k = kinds.get(i).copied().unwrap_or(SnapKind::Align);
            let better = best.is_none_or(|b| {
                let bd = (b.0 - v).abs();
                d < bd - 1e-9 || (d <= bd + 1e-9 && k == SnapKind::Guide && b.1 != SnapKind::Guide)
            });
            if d <= tol && better {
                best = Some((*c, k));
            }
        }
        if let (Some((step, z)), true) = (self.grid, self.grid_lines) {
            let o = if across { z.x } else { z.y };
            let g = o + ((v - o) / step).round() * step;
            if (g - v).abs() <= tol && best.map(|b| (g - v).abs() < (b.0 - v).abs()).unwrap_or(true) {
                best = Some((g, SnapKind::GridLine));
            }
        }
        best
    }
    fn round(&self, v: f64) -> f64 {
        self.unit.map(|u| (v / u).round() * u).unwrap_or(v)
    }
    /// The nearest point target to `p` within `tol`.
    fn near_point(&self, p: Point, tol: f64) -> Option<(Point, SnapKind, f64)> {
        let mut best: Option<(Point, SnapKind, f64)> = None;
        for (i, q) in self.pts.iter().enumerate() {
            let d = q.distance(p);
            if d <= tol && best.map(|b| d < b.2).unwrap_or(true) {
                best = Some((*q, self.pk.get(i).copied().unwrap_or(SnapKind::Cusp), d));
            }
        }
        // The grid's crossings.
        if let (Some((step, z)), true) = (self.grid, self.grid_pts) {
            let g = Point::new(z.x + ((p.x - z.x) / step).round() * step, z.y + ((p.y - z.y) / step).round() * step);
            let d = g.distance(p);
            if d <= tol && best.map(|b| d < b.2).unwrap_or(true) {
                best = Some((g, SnapKind::GridPoint, d));
            }
        }
        best
    }
    /// Curve `seg` of object `obj` (what it is: `k`), and the pieces it flattens into.
    fn add_curve(&mut self, obj: usize, seg: kurbo::PathSeg, k: SnapKind) {
        let ci = self.curves.len();
        self.curves.push(seg);
        if let kurbo::PathSeg::Line(l) = seg {
            if l.p0.distance(l.p1) > 1e-9 {
                self.segs.push((obj, l.p0, l.p1, k, ci));
            }
            return;
        }
        let mut last = seg.eval(0.0);
        let segs = &mut self.segs;
        kurbo::flatten([kurbo::PathEl::MoveTo(last), seg.as_path_el()], FLAT, |el| {
            if let kurbo::PathEl::LineTo(q) = el {
                if last.distance(q) > 1e-9 {
                    segs.push((obj, last, q, k, ci));
                }
                last = q;
            }
        });
    }
    /// The nodes of the path being edited or drawn that stay where they are (page units, and
    /// whether each is smooth): with «Nodos del mismo trazado», lines across and down through
    /// them; with `points`, also points to snap to, as other paths' nodes are (a path being
    /// edited is left out of the targets, the nodes that move with it).
    /// A guide being moved (2026-12-26): where a vertical one (`across`: its x) or a horizontal one
    /// (its y) at `v` snaps — the lines across or down that snap (edges, margins, other guides,
    /// the grid's lines), the points that snap (nodes of every kind, corners, centres…) and, as
    /// asked on 2026-12-27, the paths where the guide just touches them and where two cross —
    /// the nearest within `tol`, leaving out `own` (where the guide is now). The place, what it
    /// is and, when it is a point, the point (of those on one line, the nearest to `along`, the
    /// pointer's place along the guide), to show it.
    pub fn snap_axis(&self, across: bool, v: f64, tol: f64, own: f64, along: f64) -> Option<(f64, SnapKind, Option<Point>)> {
        let mut best: Option<(f64, SnapKind, Option<Point>, f64, f64)> = None;
        let coord = |q: Point| if across { q.x } else { q.y };
        let side = |q: Point| if across { q.y } else { q.x };
        let mut consider = |c: f64, k: SnapKind, at: Option<Point>| {
            let d = (c - v).abs();
            if d > tol || (c - own).abs() <= 1e-9 {
                return;
            }
            // Of equals, a point near the pointer before a line (it can be shown where it is).
            let far = at.map_or(f64::INFINITY, |q| (side(q) - along).abs());
            let better = best.is_none_or(|b| d < b.3 - 1e-9 || (d <= b.3 + 1e-9 && far < b.4));
            if better {
                best = Some((c, k, at, d, far));
            }
        };
        let (lines, kinds) = if across { (&self.xs, &self.xk) } else { (&self.ys, &self.yk) };
        for (i, c) in lines.iter().enumerate() {
            consider(*c, kinds.get(i).copied().unwrap_or(SnapKind::Guide), None);
        }
        for (i, q) in self.pts.iter().enumerate() {
            consider(coord(*q), self.pk.get(i).copied().unwrap_or(SnapKind::Cusp), Some(*q));
        }
        // Paths: where the guide just touches a curve (its leftmost, rightmost, highest or lowest
        // point there). What each curve is, from its pieces.
        let mut curve_kind = vec![SnapKind::Path; self.curves.len()];
        for s in &self.segs {
            if let Some(k) = curve_kind.get_mut(s.4) {
                *k = s.3;
            }
        }
        for (ci, c) in self.curves.iter().enumerate() {
            let k = curve_kind[ci];
            if !self.path_kind_on(k) {
                continue;
            }
            let (lo, hi) = {
                let b = kurbo::ParamCurveExtrema::bounding_box(c);
                if across { (b.x0, b.x1) } else { (b.y0, b.y1) }
            };
            if lo > v + tol || hi < v - tol {
                continue;
            }
            for t in kurbo::ParamCurveExtrema::extrema(c) {
                let flat_here = match c {
                    kurbo::PathSeg::Line(_) => false,
                    kurbo::PathSeg::Quad(q) => {
                        let dq = kurbo::ParamCurveDeriv::deriv(q).eval(t).to_vec2();
                        (if across { dq.x } else { dq.y }).abs() <= 1e-6 * dq.hypot().max(1e-12)
                    }
                    kurbo::PathSeg::Cubic(cb) => {
                        let dq = kurbo::ParamCurveDeriv::deriv(cb).eval(t).to_vec2();
                        (if across { dq.x } else { dq.y }).abs() <= 1e-6 * dq.hypot().max(1e-12)
                    }
                };
                if flat_here {
                    let q = c.eval(t);
                    consider(coord(q), k, Some(q));
                }
            }
        }
        // Where two outlines cross, near the guide's line.
        if self.on.crossings {
            let band: Vec<&(usize, Point, Point, SnapKind, usize)> = self
                .segs
                .iter()
                .filter(|(_, a, b, ..)| {
                    let (x0, x1) = (coord(*a).min(coord(*b)), coord(*a).max(coord(*b)));
                    x0 <= v + tol && x1 >= v - tol
                })
                .take(400)
                .collect();
            for i in 0..band.len() {
                for j in i + 1..band.len() {
                    let (a, b) = (band[i], band[j]);
                    if a.4 == b.4 || (a.0 == b.0 && (a.2.distance(b.1) < 1e-9 || b.2.distance(a.1) < 1e-9 || a.1.distance(b.1) < 1e-9 || a.2.distance(b.2) < 1e-9)) {
                        continue;
                    }
                    if let Some(x) = crossing(a.1, a.2, b.1, b.2) {
                        let x = self.exact_crossing(a.4, b.4, x);
                        consider(coord(x), SnapKind::Crossing, Some(x));
                    }
                }
            }
        }
        if let Some((step, zero)) = self.grid.filter(|_| self.grid_lines || self.grid_pts) {
            let z = if across { zero.x } else { zero.y };
            consider(z + ((v - z) / step).round() * step, SnapKind::GridLine, None);
        }
        best.map(|(c, k, at, ..)| (c, k, at))
    }

    pub fn own_nodes(&mut self, nodes: &[(Point, u8)], points: bool) {
        for (q, class) in nodes.iter().take(4000) {
            let on = match *class {
                NODE_SYM => self.on.symmetric,
                NODE_SMOOTH => self.on.smooth,
                _ => self.on.nodes,
            };
            if points && on {
                self.pts.push(*q);
                self.pk.push(node_kind(*class));
            }
            if self.on.align_self {
                self.xs.push(q.x);
                self.xk.push(SnapKind::SamePath);
                self.ys.push(q.y);
                self.yk.push(SnapKind::SamePath);
            }
        }
    }
    /// The segments of outlines that come within `reach` of `p`.
    fn segs_near(&self, p: Point, reach: f64) -> Vec<&(usize, Point, Point, SnapKind, usize)> {
        self.segs.iter().filter(|(_, a, b, ..)| nearest_on(*a, *b, p).distance(p) <= reach).collect()
    }
    /// Whether pieces of kind `k` snap as paths do (a clipping path's, a mask's edge).
    fn path_kind_on(&self, k: SnapKind) -> bool {
        match k {
            SnapKind::Clip => self.on.clips,
            SnapKind::Mask => self.on.masks,
            _ => self.on.paths,
        }
    }
    /// A point snapped: onto a point target (nodes, corners, centres, crossings, the grid's
    /// crossings) when one is near, else onto a line drawn from `from` meeting a path square or
    /// touching it, else onto a path (where a line across or down meets it, when one is near
    /// too), else each axis on its own (lines, alignment, the grid's lines), then onto whole
    /// units when asked. Points on curves are exact (found on their flattened pieces, then on the
    /// curves themselves).
    pub fn snap(&self, p: Point, tol: f64, from: Option<Point>) -> SnapHit {
        if let Some((q, k, _)) = self.near_point(p, tol) {
            return SnapHit { at: q, node: Some(q), kind: Some(k), ..Default::default() };
        }
        let near = if self.on.paths || self.on.crossings || self.on.perp || self.on.tangent || self.on.clips || self.on.masks { self.segs_near(p, tol * 2.0 + FLAT) } else { vec![] };
        // Where two outlines cross.
        if self.on.crossings && near.len() >= 2 {
            let mut best: Option<(Point, f64)> = None;
            for i in 0..near.len().min(400) {
                for j in i + 1..near.len().min(400) {
                    let (a, b) = (near[i], near[j]);
                    // Pieces of one curve, or neighbouring pieces of one outline (they meet at
                    // their ends): not a crossing.
                    if a.4 == b.4 || (a.0 == b.0 && (a.2.distance(b.1) < 1e-9 || b.2.distance(a.1) < 1e-9 || a.1.distance(b.1) < 1e-9 || a.2.distance(b.2) < 1e-9)) {
                        continue;
                    }
                    if let Some(x) = crossing(a.1, a.2, b.1, b.2) {
                        let x = self.exact_crossing(a.4, b.4, x);
                        let d = x.distance(p);
                        if d <= tol && best.map(|b| d < b.1).unwrap_or(true) {
                            best = Some((x, d));
                        }
                    }
                }
            }
            if let Some((x, _)) = best {
                return SnapHit { at: x, node: Some(x), kind: Some(SnapKind::Crossing), ..Default::default() };
            }
        }
        // A line from `from` that meets a path square, or touches a curve: on each curve near,
        // the point where it does, found from the curve's point nearest the pointer.
        if let Some(f) = from.filter(|_| self.on.perp || self.on.tangent) {
            let mut best: Option<(Point, f64, SnapKind)> = None;
            let mut seen: Vec<usize> = vec![];
            for (.., ci) in &near {
                if seen.contains(ci) {
                    continue;
                }
                seen.push(*ci);
                let mut found = vec![];
                if self.on.perp {
                    found.extend(self.exact_foot(*ci, f, p).map(|q| (q, SnapKind::Perpendicular)));
                }
                if self.on.tangent && !matches!(self.curves[*ci], kurbo::PathSeg::Line(_)) {
                    found.extend(self.exact_touch(*ci, f, p).map(|q| (q, SnapKind::Tangent)));
                }
                for (q, k) in found {
                    let dist = q.distance(p);
                    if dist <= tol && q.distance(f) > 1e-6 && best.map(|b| dist < b.1).unwrap_or(true) {
                        best = Some((q, dist, k));
                    }
                }
            }
            if let Some((q, _, k)) = best {
                return SnapHit { at: q, node: Some(q), kind: Some(k), ..Default::default() };
            }
        }
        // Anywhere on a path (or a clipping path, or a mask's edge).
        if !near.is_empty() {
            let mut best: Option<(Point, f64, SnapKind, usize)> = None;
            for (_, a, b, k, ci) in &near {
                if !self.path_kind_on(*k) {
                    continue;
                }
                let d = nearest_on(*a, *b, p).distance(p);
                if d <= tol + FLAT && best.map(|b| d < b.1).unwrap_or(true) {
                    best = Some((nearest_on(*a, *b, p), d, *k, *ci));
                }
            }
            if let Some((_, _, k, ci)) = best {
                let c = self.curves[ci];
                let q = c.eval(c.nearest(p, 1e-9).t);
                if q.distance(p) <= tol {
                    // Near a line across or down too (a guide, an edge, the grid's): where the
                    // two meet.
                    if let Some((m, line, lk)) = self.path_meets_line(&near, p, tol) {
                        return SnapHit { at: m, lines: vec![line], node: Some(m), kind: Some(k), kind2: Some(lk) };
                    }
                    return SnapHit { at: q, node: Some(q), kind: Some(k), ..Default::default() };
                }
            }
        }
        // An inclined guide: its point nearest (where a line across or down meets it, when one
        // is near too).
        if let Some(h) = self.slant(p, tol) {
            return h;
        }
        let mut out = p;
        let mut lines = vec![];
        let (mut kind, mut kind2) = (None, None);
        match self.axis(true, p.x, tol) {
            Some((x, k)) => {
                out.x = x;
                lines.push((true, x));
                kind = Some(k);
            }
            None => out.x = self.round(p.x),
        }
        match self.axis(false, p.y, tol) {
            Some((y, k)) => {
                out.y = y;
                lines.push((false, y));
                if kind.is_some() {
                    kind2 = Some(k);
                } else {
                    kind = Some(k);
                }
            }
            None => out.y = self.round(p.y),
        }
        SnapHit { at: out, lines, node: None, kind, kind2 }
    }
    /// Where a path near `p` (its pieces `near`) meets the nearest line across or down within
    /// `tol` (a guide, an edge, a margin, the grid's): the point (exact on the curve), the line
    /// and what it is.
    fn path_meets_line(&self, near: &[&(usize, Point, Point, SnapKind, usize)], p: Point, tol: f64) -> Option<(Point, (bool, f64), SnapKind)> {
        let mut best: Option<(Point, (bool, f64), SnapKind, f64)> = None;
        for across in [true, false] {
            let Some((v, lk)) = self.axis(across, if across { p.x } else { p.y }, tol) else { continue };
            let coord = |q: Point| if across { q.x } else { q.y };
            for (_, a, b, k, ci) in near {
                if !self.path_kind_on(*k) || (coord(*a) - v) * (coord(*b) - v) > 0.0 || (coord(*b) - coord(*a)).abs() < 1e-12 {
                    continue;
                }
                let u = (v - coord(*a)) / (coord(*b) - coord(*a));
                let guess = *a + (*b - *a) * u;
                // On the curve itself: Newton's method on the coordinate along the line.
                let c = self.curves[*ci].to_cubic();
                let d1 = c.deriv();
                let mut t = c.nearest(guess, 1e-9).t;
                for _ in 0..16 {
                    let (q, dq) = (c.eval(t), d1.eval(t).to_vec2());
                    let (g, dg) = (coord(q) - v, if across { dq.x } else { dq.y });
                    if g.abs() < 1e-10 || dg.abs() < 1e-12 {
                        break;
                    }
                    t = (t - g / dg).clamp(0.0, 1.0);
                }
                let mut m = c.eval(t);
                if (coord(m) - v).abs() > 1e-6 {
                    m = guess;
                }
                if across {
                    m.x = v;
                } else {
                    m.y = v;
                }
                let d = m.distance(p);
                if d <= tol && best.is_none_or(|bb| d < bb.3) {
                    best = Some((m, (across, v), lk, d));
                }
            }
        }
        best.map(|b| (b.0, b.1, b.2))
    }
    /// Where curves `i` and `j` cross near `x` (where their pieces cross), exactly: Newton's
    /// method on both at once; `x` when it doesn't settle there.
    fn exact_crossing(&self, i: usize, j: usize, x: Point) -> Point {
        let (a, b) = (self.curves[i].to_cubic(), self.curves[j].to_cubic());
        let (da, db) = (a.deriv(), b.deriv());
        let (mut s, mut t) = (a.nearest(x, 1e-9).t, b.nearest(x, 1e-9).t);
        for _ in 0..20 {
            let r = a.eval(s) - b.eval(t);
            if r.hypot() < 1e-11 {
                break;
            }
            // a(s) + a'·ds = b(t) + b'·dt.
            let (u, w) = (da.eval(s).to_vec2(), db.eval(t).to_vec2());
            let det = w.cross(u);
            if det.abs() < 1e-14 {
                break;
            }
            let ds = r.cross(w) / det;
            let dt = r.cross(u) / det;
            s = (s + ds).clamp(0.0, 1.0);
            t = (t + dt).clamp(0.0, 1.0);
        }
        let q = a.eval(s);
        if (q - b.eval(t)).hypot() < 1e-6 && q.distance(x) < 4.0 * FLAT {
            q
        } else {
            x
        }
    }
    /// The foot on curve `ci` of a line from `f` that meets it square, the one nearest `near`
    /// (Newton's method from the curve's point nearest it): exact, or None when there is none
    /// on this curve.
    fn exact_foot(&self, ci: usize, f: Point, near: Point) -> Option<Point> {
        self.exact_on(ci, near, |r, v, a| (r.dot(v), v.dot(v) + r.dot(a)), |r, v| r.dot(v), f)
    }
    /// Where a line from `f` touches curve `ci`, the place nearest `near` (Newton's method from
    /// the curve's point nearest it): exact, or None.
    fn exact_touch(&self, ci: usize, f: Point, near: Point) -> Option<Point> {
        self.exact_on(ci, near, |r, v, a| (r.cross(v), r.cross(a)), |r, v| r.cross(v), f)
    }
    /// The place on curve `ci` where `g` (of the curve's point less `f`, and its first and
    /// second derivatives: the value and its derivative) is nought, from the curve's point
    /// nearest `near`; `test` (of the point less `f` and the derivative) checks it there, as a
    /// share of their lengths.
    fn exact_on(&self, ci: usize, near: Point, g: impl Fn(Vec2, Vec2, Vec2) -> (f64, f64), test: impl Fn(Vec2, Vec2) -> f64, f: Point) -> Option<Point> {
        let c = self.curves[ci].to_cubic();
        let (d1, d2) = (c.deriv(), c.deriv().deriv());
        let mut t = c.nearest(near, 1e-9).t;
        for _ in 0..24 {
            let (r, v, a) = (c.eval(t) - f, d1.eval(t).to_vec2(), d2.eval(t).to_vec2());
            let (val, dv) = g(r, v, a);
            if val.abs() < 1e-12 || dv.abs() < 1e-14 {
                break;
            }
            t = (t - val / dv).clamp(0.0, 1.0);
        }
        let (q, v) = (c.eval(t), d1.eval(t).to_vec2());
        let r = q - f;
        (v.hypot() > 1e-12 && r.hypot() > 1e-9 && (test(r, v) / (r.hypot() * v.hypot())).abs() < 1e-7).then_some(q)
    }
    /// `p` onto the nearest inclined guide within `tol`: where a line across or down near it meets
    /// the guide, else the guide's point nearest to `p`.
    fn slant(&self, p: Point, tol: f64) -> Option<SnapHit> {
        let near = |c: Point, d: Vec2| c + d * (p - c).dot(d);
        let (c, d) = self.slants.iter().copied().filter(|(c, d)| near(*c, *d).distance(p) <= tol).min_by(|a, b| near(a.0, a.1).distance(p).total_cmp(&near(b.0, b.1).distance(p)))?;
        let q = near(c, d);
        for across in [true, false] {
            let dv = if across { d.x } else { d.y };
            if let (Some((v, k)), true) = (self.axis(across, if across { q.x } else { q.y }, tol), dv.abs() > 1e-9) {
                let r = c + d * ((v - if across { c.x } else { c.y }) / dv);
                if r.distance(p) <= tol * 1.5 {
                    return Some(SnapHit { at: r, lines: vec![(across, v)], node: Some(r), kind: Some(SnapKind::Guide), kind2: Some(k) });
                }
            }
        }
        Some(SnapHit { at: q, node: Some(q), kind: Some(SnapKind::Guide), ..Default::default() })
    }
    /// A point snapped (see `snap`): the point, the lines it landed on and the point target.
    pub fn point(&self, p: Point, tol: f64) -> (Point, Vec<(bool, f64)>, Option<Point>) {
        let h = self.snap(p, tol, None);
        (h.at, h.lines, h.node)
    }
    /// A box (`moving`, moved by `delta`) snapped: its corners, the middles of its edges (when
    /// they snap) and its centre onto point targets, else its edges and middle onto lines, or at
    /// the same distance from its neighbours as there is between others (then onto whole units
    /// when asked).
    pub fn moved(&self, moving: Rect, delta: Vec2, tol: f64) -> (Vec2, Vec<(bool, f64)>, Option<Point>) {
        let h = self.moved_ex(moving, delta, tol);
        (h.0, h.1, h.2)
    }
    pub fn moved_ex(&self, moving: Rect, delta: Vec2, tol: f64) -> (Vec2, Vec<(bool, f64)>, Option<Point>, Option<SnapKind>) {
        let (d, h) = self.moved_hit(moving, delta, tol);
        (d, h.lines, h.node, h.kind)
    }
    /// `moved`, with what it landed on as a snapped point is (`at` unused): the lines, the point
    /// target and what they are (across first, then down).
    pub fn moved_hit(&self, moving: Rect, delta: Vec2, tol: f64) -> (Vec2, SnapHit) {
        let (d, lines, node, kind, kind2) = self.moved_all(moving, delta, tol);
        (d, SnapHit { at: Point::ZERO, lines, node, kind, kind2 })
    }
    fn moved_all(&self, moving: Rect, delta: Vec2, tol: f64) -> (Vec2, Vec<(bool, f64)>, Option<Point>, Option<SnapKind>, Option<SnapKind>) {
        let m = moving + delta;
        let mut refs = vec![Point::new(m.x0, m.y0), Point::new(m.x1, m.y0), Point::new(m.x1, m.y1), Point::new(m.x0, m.y1), m.center()];
        if self.on.mids {
            refs.extend([Point::new(m.center().x, m.y0), Point::new(m.x1, m.center().y), Point::new(m.center().x, m.y1), Point::new(m.x0, m.center().y)]);
        }
        let mut near: Option<(f64, Vec2, Point, SnapKind)> = None;
        for &r in &refs {
            if let Some((q, k, d)) = self.near_point(r, tol) {
                if near.map(|b| d < b.0).unwrap_or(true) {
                    near = Some((d, q - r, q, k));
                }
            }
        }
        if let Some((_, d, q, k)) = near {
            return (delta + d, vec![], Some(q), Some(k), None);
        }
        // A corner, an edge's middle or the centre onto an inclined guide (shown where it lands).
        let mut slant: Option<(f64, Vec2, Point)> = None;
        for &r in &refs {
            for (c, d) in &self.slants {
                let q = *c + *d * (r - *c).dot(*d);
                let dist = q.distance(r);
                if dist <= tol && slant.is_none_or(|b| dist < b.0) {
                    slant = Some((dist, q - r, q));
                }
            }
        }
        if let Some((_, d, q)) = slant {
            return (delta + d, vec![], Some(q), Some(SnapKind::Guide), None);
        }
        let best = |across: bool, edges: [f64; 3]| -> Option<(f64, f64, SnapKind)> {
            let mut b: Option<(f64, f64, SnapKind)> = None;
            for e in edges {
                if let Some((c, k)) = self.axis(across, e, tol) {
                    let d = c - e;
                    if b.map(|x| d.abs() < x.0.abs()).unwrap_or(true) {
                        b = Some((d, c, k));
                    }
                }
            }
            b
        };
        let mut out = delta;
        let mut lines = vec![];
        let (mut kx, mut ky) = (None, None);
        let (dx, dy) = if self.on.distrib { (self.equal_gap(m, true, tol), self.equal_gap(m, false, tol)) } else { (None, None) };
        match (best(true, [m.x0, m.center().x, m.x1]), dx) {
            (Some((d, c, k)), g) if g.is_none_or(|g| d.abs() <= g.abs()) => {
                out.x += d;
                lines.push((true, c));
                kx = Some(k);
            }
            (_, Some(g)) => {
                out.x += g;
                kx = Some(SnapKind::Distance);
            }
            _ => out.x += self.round(m.x0) - m.x0,
        }
        match (best(false, [m.y0, m.center().y, m.y1]), dy) {
            (Some((d, c, k)), g) if g.is_none_or(|g| d.abs() <= g.abs()) => {
                out.y += d;
                lines.push((false, c));
                ky = Some(k);
            }
            (_, Some(g)) => {
                out.y += g;
                ky = Some(SnapKind::Distance);
            }
            _ => out.y += self.round(m.y0) - m.y0,
        }
        // An equal distance shows where the box's middle lands.
        let node = (kx == Some(SnapKind::Distance) || ky == Some(SnapKind::Distance)).then(|| (moving + out).center());
        match (kx, ky) {
            (Some(a), b) => (out, lines, node, Some(a), b),
            (None, b) => (out, lines, node, b, None),
        }
    }
    /// How far box `m` should move along one axis (across: x) to stand as far from a neighbour
    /// as other objects in its row (or column) stand from each other, or midway between two.
    fn equal_gap(&self, m: Rect, across: bool, tol: f64) -> Option<f64> {
        let (lo, hi, a0, a1) = if across { (m.x0, m.x1, m.y0, m.y1) } else { (m.y0, m.y1, m.x0, m.x1) };
        // The objects in the same row (or column).
        let mut row: Vec<(f64, f64)> = self
            .boxes
            .iter()
            .filter(|b| {
                let (b0, b1) = if across { (b.y0, b.y1) } else { (b.x0, b.x1) };
                b1 > a0 && b0 < a1
            })
            .map(|b| if across { (b.x0, b.x1) } else { (b.y0, b.y1) })
            .collect();
        row.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut gaps: Vec<f64> = vec![];
        for w in row.windows(2) {
            let g = w[1].0 - w[0].1;
            if g > 0.5 && !gaps.iter().any(|x| (x - g).abs() < 0.01) {
                gaps.push(g);
            }
        }
        let size = hi - lo;
        let mut best: Option<f64> = None;
        let mut consider = |to: f64| {
            let d = to - lo;
            if d.abs() <= tol && best.map(|b| d.abs() < b.abs()).unwrap_or(true) {
                best = Some(d);
            }
        };
        for (b0, b1) in &row {
            for g in &gaps {
                if *b1 <= lo + tol {
                    consider(b1 + g);
                }
                if *b0 >= hi - tol {
                    consider(b0 - g - size);
                }
            }
        }
        // Midway between a neighbour on each side.
        for (_, l1) in row.iter().filter(|b| b.1 <= lo + tol) {
            for (r0, _) in row.iter().filter(|b| b.0 >= hi - tol) {
                if r0 - l1 > size {
                    consider((l1 + r0 - size) / 2.0);
                }
            }
        }
        best
    }
}

// ---------------------------------------------------------------------------------------------
// Snapping as the tools use it: where a point snaps (⌘ held turns it off for the moment), what it
// landed on shown on the Lienzo while it snaps, and — with the tools that put points where they
// snap (Pluma, Línea, Lápiz, the shapes, text, Cotas…) — where the pointer would snap, before the
// press.

use crate::tools::{Drag, Tool};
use eframe::egui;

/// The tools whose press puts a point where it snaps (a node, a corner, where a line or a text
/// starts, a dimension's point): before the press, where the pointer would snap shows.
pub fn places_points(tool: Tool) -> bool {
    matches!(tool, Tool::Pen | Tool::Line | Tool::Pencil | Tool::Rect | Tool::Ellipse | Tool::Polygon | Tool::Star | Tool::Shape(_) | Tool::RectFrame | Tool::EllipseFrame | Tool::FrameText | Tool::ArtText | Tool::Rect3 | Tool::Ellipse3 | Tool::Dimension | Tool::Measure)
}

/// The colour of what shows where it snapped.
const SNAP_C: egui::Color32 = egui::Color32::from_rgb(0xFF, 0x2D, 0x8A);

/// What the Lienzo showed last time it was drawn: the name beside the point and where that point
/// is on the screen (for the window checks).
pub(crate) static SHOWN: std::sync::Mutex<Option<(String, egui::Pos2)>> = std::sync::Mutex::new(None);

/// The nodes of the path the Pen is drawing on page `page` (page units, and whether each is
/// smooth).
fn pen_nodes(tab: &DocTab, page: usize) -> Option<Vec<(Point, u8)>> {
    let id = tab.pen?;
    if tab.page_of(id)? != page {
        return None;
    }
    let Some(Node { kind: Kind::Shape(ShapeData { geom: Geom::Path(p), xf, .. }), .. }) = tab.doc.get(id) else { return None };
    Some(p.subs.iter().flat_map(|s| s.nodes.iter()).map(|nd| (xf.a() * Point::new(nd.p[0], nd.p[1]), node_class(nd))).collect())
}

/// The last node of the path the Pen is drawing (its page, and where it is there): its next
/// stretch starts there (a line from it may meet a path square or touch a curve).
pub(crate) fn pen_last(tab: &DocTab) -> Option<(usize, Point)> {
    let id = tab.pen?;
    let Some(Node { kind: Kind::Shape(ShapeData { geom: Geom::Path(p), xf, .. }), .. }) = tab.doc.get(id) else { return None };
    let nd = p.subs.last()?.nodes.last()?;
    Some((tab.page_of(id)?, xf.a() * Point::new(nd.p[0], nd.p[1])))
}

impl crate::app::App {
    /// Where point `p` of page `page` snaps with the person's choices, the objects in `skip`
    /// left out (a line drawn from `from` may also meet a path square or touch a curve); None
    /// while snapping is off (⌘ held turns it off for the moment).
    pub(crate) fn snap_hit(&self, page: usize, p: Point, from: Option<Point>, skip: &[u64], mods: egui::Modifiers) -> Option<SnapHit> {
        if !self.settings.snap || mods.command {
            return None;
        }
        let tab = self.docs.get(self.active)?;
        let o = self.settings.snap_to;
        // The path the Pen is drawing: not its box (it grows with each node: its edges would hide
        // a guide there), but its nodes, as other paths' nodes are, and lined up with them with
        // «Nodos del mismo trazado».
        let own = if self.tool() == Tool::Pen { tab.pen.zip(pen_nodes(tab, page)) } else { None };
        let mut left_out = skip.to_vec();
        left_out.extend(own.as_ref().map(|o| o.0));
        let mut t = snap_targets(tab, page, &left_out, &o, self.settings.grid);
        if let Some((_, nodes)) = &own {
            t.own_nodes(nodes, true);
        }
        Some(t.snap(p, o.radius as f64 / tab.zoom, from))
    }

    /// Shows where hit `h` (on page `page`) snapped, while «Mostrar el ajuste» is on; nothing
    /// for None.
    pub(crate) fn show_snap(&mut self, page: usize, h: Option<&SnapHit>) {
        self.snap_lines.clear();
        self.snap_node = None;
        self.snap_kind = None;
        self.snap_kind2 = None;
        if let Some(h) = h.filter(|_| self.settings.snap_to.show) {
            self.snap_lines = h.lines.clone();
            self.snap_node = h.node.map(|n| (page, n));
            self.snap_kind = h.kind;
            self.snap_kind2 = h.kind2;
            self.snap_at = Some(page);
        }
    }

    /// Where the anchor of a node of object `node` being dragged snaps (at `p` now, page `page`):
    /// as any point, its own path left out but for its nodes that stay (`moving`: (part, node) of
    /// those that move with it), which it snaps to and, with «Nodos del mismo trazado», lines up
    /// with. Shown while it snaps.
    pub(crate) fn snapped_node(&mut self, page: usize, p: Point, node: u64, moving: &[(usize, usize)], mods: egui::Modifiers) -> Point {
        let hit = (|| {
            if !self.settings.snap || mods.command {
                return None;
            }
            let tab = self.docs.get(self.active)?;
            let o = self.settings.snap_to;
            let mut t = snap_targets(tab, page, &[node], &o, self.settings.grid);
            let (path, xf) = crate::pennodes::path_of(tab.doc.get(node)?)?;
            let mut own: Vec<(Point, u8)> = vec![];
            for (s, sub) in path.subs.iter().enumerate() {
                for (i, nd) in sub.nodes.iter().enumerate() {
                    if !moving.contains(&(s, i)) {
                        own.push((xf * Point::new(nd.p[0], nd.p[1]), node_class(nd)));
                    }
                }
            }
            t.own_nodes(&own, true);
            Some(t.snap(p, o.radius as f64 / tab.zoom, None))
        })();
        self.show_snap(page, hit.as_ref());
        hit.map_or(p, |h| h.at)
    }

    /// Whether `pos` is on a handle of the chosen objects' box, its centre point or a live
    /// shape's own handle: a press there with a shape tool changes what is chosen.
    fn on_box_handle(&self, pos: egui::Pos2) -> bool {
        let Some(tab) = self.tab() else { return false };
        if tab.sel.is_empty() || tab.text.is_some() {
            return false;
        }
        let rect = self.canvas_rect;
        if let (Some((frame, b)), Some(sp)) = (tab.sel_box(), tab.sel_page()) {
            let corners = crate::tools::box_corners(crate::canvas::xf_to_screen(tab, rect, sp) * frame, b);
            let center = tab.pivot_point().unwrap_or(frame * b.center());
            if crate::tools::handle_zone(&corners, pos).is_some() || crate::canvas::page_to_screen(tab, rect, sp, center).distance(pos) <= 7.0 {
                return true;
            }
        }
        tab.sel.iter().any(|id| {
            let (Some(Node { kind: Kind::Shape(s), .. }), Some(sp)) = (tab.doc.get(*id), tab.page_of(*id)) else { return false };
            if !crate::tools::has_shape_handles(&s.geom) {
                return false;
            }
            let a = s.xf.a();
            let scale = a.determinant().abs().sqrt().max(1e-6) * tab.zoom;
            crate::tools::shape_handles(s, 12.0 / scale).iter().any(|(_, lp)| crate::canvas::page_to_screen(tab, rect, sp, a * *lp).distance(pos) <= 7.0)
        })
    }

    /// With a tool that puts points where they snap, before its press: where the pointer would
    /// snap now (its page and what it hit), when it snaps to something. Not over what such a
    /// press would take instead (a text with the Text tools, the Pen's first node, the chosen
    /// objects' handles with a shape tool).
    pub(crate) fn hover_snap(&self, ctx: &egui::Context) -> Option<(usize, SnapHit)> {
        let tool = self.tool();
        if !matches!(self.drag, Drag::None) || self.dialog.is_some() || self.space_down || !self.settings.snap || !self.settings.snap_to.show || !places_points(tool) {
            return None;
        }
        let pos = ctx.input(|i| i.pointer.hover_pos()).filter(|p| self.canvas_rect.contains(*p))?;
        let (page, pt) = self.cursor_pt?;
        let tab = self.tab()?;
        let tol = 4.0 / tab.zoom;
        match tool {
            Tool::ArtText | Tool::FrameText => {
                let over = tab.pages().get(page).and_then(|pg| crate::tools::hit_test(pg, pt, tol, true));
                if tab.text.is_some() || over.is_some_and(|id| matches!(tab.doc.get(id).map(|n| &n.kind), Some(Kind::Text(_)))) {
                    return None;
                }
            }
            Tool::Pen if crate::pennodes::pen_close_target(tab, self.canvas_rect, pos).is_some() => return None,
            Tool::Rect | Tool::Ellipse | Tool::Polygon | Tool::Star | Tool::Shape(_) | Tool::Line | Tool::RectFrame | Tool::EllipseFrame if self.on_box_handle(pos) => return None,
            _ => {}
        }
        let mods = ctx.input(|i| i.modifiers);
        // ⌘ with the Pen chooses a smooth node; it doesn't turn snapping off.
        let (mods, from) = if tool == Tool::Pen { (egui::Modifiers { command: false, ..mods }, pen_last(tab).filter(|l| l.0 == page).map(|l| l.1)) } else { (mods, None) };
        let h = self.snap_hit(page, pt, from, &[], mods)?;
        h.snapped().then_some((page, h))
    }

    /// Where it snaps, on the Lienzo: the lines it landed on, a square on the point it landed on
    /// and, beside it, what that is — during a drag as it snaps, and before a press where the
    /// pointer would snap (`hover`, from `hover_snap`: a ring where the point would go when it
    /// lands on lines only).
    pub(crate) fn paint_snap(&self, ctx: &egui::Context, painter: &egui::Painter, view: egui::Rect, hover: Option<&(usize, SnapHit)>) {
        use crate::canvas::page_to_screen;
        let Some(tab) = self.tab() else { return };
        let line_page = match hover {
            Some((page, _)) => Some(*page),
            None => self.snap_at.or(tab.sel_page()),
        };
        let lines = hover.map_or(&self.snap_lines, |(_, h)| &h.lines);
        let node = match hover {
            Some((page, h)) => h.node.map(|q| (*page, q)),
            None => self.snap_node,
        };
        let stroke = egui::Stroke::new(1.0, SNAP_C);
        if let Some(page) = line_page {
            for (vertical, v) in lines {
                let (s, e) = if *vertical { (Point::new(*v, -5000.0), Point::new(*v, 5000.0)) } else { (Point::new(-5000.0, *v), Point::new(5000.0, *v)) };
                painter.line_segment([page_to_screen(tab, view, page, s), page_to_screen(tab, view, page, e)], stroke);
            }
        }
        let mut mark = None;
        if let Some((page, q)) = node {
            let c = page_to_screen(tab, view, page, q);
            painter.rect_stroke(egui::Rect::from_center_size(c, egui::vec2(9.0, 9.0)), 0.0, egui::Stroke::new(1.5, SNAP_C), egui::StrokeKind::Middle);
            painter.circle_filled(c, 1.8, SNAP_C);
            mark = Some(c);
        } else if let Some((page, h)) = hover.filter(|(_, h)| !h.lines.is_empty()) {
            // On lines only: where the point would go, on them.
            let c = page_to_screen(tab, view, *page, h.at);
            painter.circle_stroke(c, 3.5, egui::Stroke::new(1.5, SNAP_C));
            mark = Some(c);
        }
        // What it snapped to, named beside the point (or the pointer).
        let label = match hover {
            Some((_, h)) => h.label(),
            // While something is dragged (a guide out of a ruler too).
            None if (!matches!(self.drag, Drag::None) || self.guide_drag.is_some()) && (self.snap_node.is_some() || !self.snap_lines.is_empty()) => SnapHit { kind: self.snap_kind, kind2: self.snap_kind2, ..Default::default() }.label(),
            None => None,
        };
        // On lines only (a box moved onto them): by them, level with the pointer (where two
        // cross, there).
        let at = mark.or_else(|| {
            let mut at = ctx.input(|i| i.pointer.hover_pos())?;
            if let Some(page) = line_page {
                for (vertical, v) in lines {
                    let s = page_to_screen(tab, view, page, Point::new(*v, *v));
                    if *vertical {
                        at.x = s.x;
                    } else {
                        at.y = s.y;
                    }
                }
            }
            Some(at)
        });
        if let Ok(mut s) = SHOWN.lock() {
            *s = label.clone().zip(at);
        }
        let (Some(text), Some(at)) = (label, at) else { return };
        let galley = painter.layout_no_wrap(text, egui::FontId::proportional(11.0), egui::Color32::WHITE);
        let size = galley.size() + egui::vec2(12.0, 5.0);
        let mut min = at + egui::vec2(10.0, 10.0);
        // Kept inside the Lienzo's view.
        if min.x + size.x > view.max.x - 4.0 {
            min.x = at.x - 10.0 - size.x;
        }
        if min.y + size.y > view.max.y - 4.0 {
            min.y = at.y - 10.0 - size.y;
        }
        let r = egui::Rect::from_min_size(min, size);
        painter.rect_filled(r, 8.0, SNAP_C);
        painter.galley(r.min + egui::vec2(6.0, 2.5), galley, egui::Color32::WHITE);
    }
}
