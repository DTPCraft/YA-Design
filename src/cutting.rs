//! Cutting objects in Draw and Form (the Lienzo stays as it is): «Recortar» keeps what's inside a
//! rectangle of the chosen objects, as a clipping frame that can be released; the knife
//! («Cuchilla») dragged across chosen objects splits each one it is drawn on in two along the
//! straight line (along the pointer's path when dragged with ⌥, src/cuttools.rs) — shapes into
//! two shapes with their own curves (split where the line crosses them), lines into two lines,
//! pictures, texts and groups into two clipping frames holding a copy each. A click on a chosen
//! curve still cuts the curve there. With nothing chosen they do nothing.

use crate::app::App;
use crate::model::*;
use kurbo::{BezPath, ParamCurve as _, Point, Rect, Vec2};

/// The chosen objects on `page`: the only ones the Cut group's tools work on.
pub(crate) fn chosen_on(tab: &crate::app::DocTab, page: usize) -> Vec<u64> {
    tab.sel.iter().copied().filter(|id| tab.doc.find(*id).is_some_and(|p| p.page == page && p.master == tab.masters_view)).collect()
}

/// Whether `id` is chosen, or lies inside a chosen group or frame.
pub(crate) fn within_chosen(tab: &crate::app::DocTab, id: u64) -> bool {
    if tab.sel.contains(&id) {
        return true;
    }
    let Some(p) = tab.doc.find(id) else { return false };
    (1..p.idx.len()).any(|k| tab.doc.node(&NodePath { master: p.master, page: p.page, idx: p.idx[..k].to_vec() }).is_some_and(|n| tab.sel.contains(&n.id)))
}

/// Whether the segment from `a` to `b` touches the rectangle `r`.
fn segment_meets(r: Rect, a: Point, b: Point) -> bool {
    let d = b - a;
    let (mut t0, mut t1) = (0.0f64, 1.0f64);
    for (p, q) in [(-d.x, a.x - r.x0), (d.x, r.x1 - a.x), (-d.y, a.y - r.y0), (d.y, r.y1 - a.y)] {
        if p.abs() < 1e-12 {
            if q < 0.0 {
                return false;
            }
        } else if p < 0.0 {
            t0 = t0.max(q / p);
        } else {
            t1 = t1.min(q / p);
        }
    }
    t0 <= t1
}

/// An open line cut where it crosses `line`: its pieces on each side of it (its curves kept as
/// they are, only split), or None when it doesn't cross.
fn split_open(path: &BezPath, line: kurbo::Line) -> Option<[BezPath; 2]> {
    let (a, d) = (line.p0, line.p1 - line.p0);
    let mut out = [BezPath::new(), BezPath::new()];
    let mut ends: [Option<Point>; 2] = [None, None];
    let mut crossed = false;
    for seg in path.segments() {
        let mut ts: Vec<f64> = seg.intersect_line(line).iter().map(|i| i.segment_t).filter(|t| *t > 1e-9 && *t < 1.0 - 1e-9).collect();
        ts.sort_by(|x, y| x.total_cmp(y));
        ts.dedup_by(|x, y| (*x - *y).abs() < 1e-9);
        crossed |= !ts.is_empty();
        let mut from = 0.0;
        for t in ts.into_iter().chain([1.0]) {
            let piece = seg.subsegment(from..t);
            from = t;
            let k = usize::from((piece.eval(0.5) - a).cross(d) < 0.0);
            if ends[k].is_none_or(|e| e.distance(piece.start()) > 1e-9) {
                out[k].move_to(piece.start());
            }
            match piece {
                kurbo::PathSeg::Line(l) => out[k].line_to(l.p1),
                kurbo::PathSeg::Quad(q) => out[k].quad_to(q.p1, q.p2),
                kurbo::PathSeg::Cubic(c) => out[k].curve_to(c.p1, c.p2, c.p3),
            }
            ends[k] = Some(piece.end());
        }
    }
    (crossed && out.iter().all(|p| !p.elements().is_empty())).then_some(out)
}

/// Whether a shape is a line (open, with no fill): the knife cuts it rather than its area.
pub(crate) fn open_line(s: &ShapeData) -> bool {
    s.fill.is_none() && !s.geom.to_bez().elements().iter().any(|e| matches!(e, kurbo::PathEl::ClosePath))
}

/// A copy of a node (and what it holds) with new ids; each text in it with a story of its own
/// (a copy of the one it showed), so both pieces of a cut text are drawn.
pub(crate) fn fresh_copy(doc: &mut Document, n: &Node) -> Node {
    let mut c = n.clone();
    fn renumber(doc: &mut Document, n: &mut Node) {
        n.id = doc.new_id();
        if let Kind::Text(t) = &n.kind {
            if let Some(s) = doc.story(t.story).cloned() {
                let sid = doc.new_id();
                doc.stories.push(Story { id: sid, frames: vec![n.id], ..s });
                if let Kind::Text(t) = &mut n.kind {
                    t.story = sid;
                }
            }
        }
        for k in &mut n.children {
            renumber(doc, k);
        }
    }
    renumber(doc, &mut c);
    c
}

/// A closed path of points.
fn polygon(pts: &[Point]) -> BezPath {
    let mut b = BezPath::new();
    for (i, p) in pts.iter().enumerate() {
        if i == 0 {
            b.move_to(*p);
        } else {
            b.line_to(*p);
        }
    }
    b.close_path();
    b
}

/// A clipping frame of `outline` (page units) holding `content`.
/// Each of `ids` put inside a clipping mask («Máscara de recorte») the shape of `r` (page units),
/// where it was among the others: the masks' ids.
pub(crate) fn clip_layers(t: &mut crate::app::DocTab, ids: &[u64], r: Rect) -> Vec<u64> {
    let mut made = vec![];
    for id in ids {
        let fid = t.doc.new_id();
        let Some(p) = t.doc.find(*id) else { continue };
        let Some((list, i)) = t.doc.siblings_mut(&p) else { continue };
        let layer = list.remove(i);
        list.insert(i, clip_frame(fid, "Máscara de recorte", &kurbo::Shape::to_path(&r, 0.1), vec![layer]));
        made.push(fid);
    }
    made
}

fn clip_frame(id: u64, name: &str, outline: &BezPath, content: Vec<Node>) -> Node {
    let mut n = Node::new(id, name, Kind::Shape(ShapeData { geom: Geom::Path(VPath::from_bez(outline)), fill: Paint::None, stroke: StrokeStyle::default(), xf: Xf::default(), frame: true }));
    n.children = content;
    n
}

impl App {
    /// Whether `tool` is one of the Cut group's, working on the chosen objects with their box
    /// shown (Recortar crops the Lienzo outside Draw and Form).
    pub(crate) fn cut_box(&self, tool: crate::tools::Tool) -> bool {
        crate::tools::is_cut_tool(tool) && (tool != crate::tools::Tool::Crop || matches!(self.persona, crate::app::Persona::Vector | crate::app::Persona::Layout))
    }

    /// With nothing chosen on `page` (Mezcla: fewer than two) the Cut group's tools do nothing:
    /// true then, and a note says what to choose.
    pub(crate) fn cut_needs_choice(&mut self, tool: crate::tools::Tool, page: usize, now: f64) -> bool {
        use crate::tools::Tool;
        let Some(tab) = self.tab() else { return true };
        let need = if tool == Tool::Blend { 2 } else { 1 };
        if chosen_on(tab, page).len() >= need {
            return false;
        }
        let msg = match tool {
            Tool::Crop => "Elige primero los objetos que quieras recortar.",
            Tool::Knife => "Elige primero los objetos que quieras cortar.",
            Tool::VEraser => "Elige primero los objetos que quieras borrar.",
            Tool::Contour => "Elige primero el objeto o el texto artístico de la silueta.",
            Tool::OnPath => "Elige primero los objetos que quieras poner en un trazado.",
            _ => "Elige primero los dos objetos que quieras mezclar.",
        };
        self.notify(msg, now);
        true
    }

    /// «Recortar» in Draw and Form: the chosen objects inside a rectangular clipping frame; the
    /// Lienzo keeps its size. With nothing chosen, nothing is cropped.
    pub(crate) fn crop_objects(&mut self, page: usize, r: Rect) {
        let Some(tab) = self.tab() else { return };
        let ids = chosen_on(tab, page);
        if ids.is_empty() {
            let now = self.graph.now;
            self.notify("Elige primero los objetos que quieras recortar.", now);
            return;
        }
        if !ids.iter().filter_map(|id| tab.doc.get(*id).and_then(|n| n.page_bounds())).any(|b| b.intersect(r).area() > 0.0) {
            let now = self.graph.now;
            self.notify("El recorte no toca los objetos elegidos.", now);
            return;
        }
        self.edit("Recortar objetos", |t| {
            let nodes = crate::ops::remove_nodes(&mut t.doc, &ids);
            let fid = t.doc.new_id();
            let frame = clip_frame(fid, "Recorte", &kurbo::Shape::to_path(&r, 0.1), nodes);
            t.insert(page, frame);
            t.sel = vec![fid];
        });
    }

    /// «Recortar» in Pixel with pixel layers chosen (asked for on 2026-12-27): each of them inside
    /// a clipping mask («Máscara de recorte») the shape of the area dragged, where the layer was
    /// among the others; the Lienzo keeps its size, the pixels stay whole («Liberar» gives the
    /// layer back as it was). False when no pixel layer is chosen on `page`.
    pub(crate) fn crop_layers(&mut self, page: usize, r: Rect) -> bool {
        let Some(tab) = self.tab() else { return false };
        let ids: Vec<u64> = chosen_on(tab, page).into_iter().filter(|id| matches!(tab.doc.get(*id).map(|n| &n.kind), Some(Kind::Pixel(_)))).collect();
        if ids.is_empty() {
            return false;
        }
        if !ids.iter().filter_map(|id| tab.doc.get(*id).and_then(|n| n.page_bounds())).any(|b| b.intersect(r).area() > 0.0) {
            let now = self.graph.now;
            self.notify("El recorte no toca la capa elegida.", now);
            return true;
        }
        self.edit("Recortar capa", |t| {
            let sel = clip_layers(t, &ids, r);
            t.psel = None;
            t.sel = sel;
        });
        true
    }

    /// The knife dragged from `a` to `b` (page units): each chosen object the dragged line is on
    /// in two pieces, cut straight along the line (carried on across the whole object), one on
    /// each side of it. Shapes' pieces keep their own curves, split where the line crosses them;
    /// lines are only split.
    pub(crate) fn knife_line(&mut self, page: usize, a: Point, b: Point) {
        if (b - a).hypot() < 1e-6 {
            return;
        }
        let Some(tab) = self.tab() else { return };
        if chosen_on(tab, page).is_empty() {
            let now = self.graph.now;
            self.notify("Elige primero los objetos que quieras cortar.", now);
            return;
        }
        let cuts = knife_cuts(tab, page, a, b);
        if cuts.is_empty() {
            let now = self.graph.now;
            self.notify("La línea no cruza ningún objeto elegido.", now);
            return;
        }
        self.edit("Cortar con el cuchillo", |t| apply_cuts(t, cuts));
    }
}

/// What the straight knife from `a` to `b` makes of the chosen objects on `page` it is drawn on:
/// each one's two pieces (shapes, lines, or two clipping frames holding a copy).
pub(crate) fn knife_cuts(tab: &crate::app::DocTab, page: usize, a: Point, b: Point) -> Vec<(u64, Vec<Node>)> {
    let ids = chosen_on(tab, page);
    let d = b - a;
    if d.hypot() < 1e-6 {
        return vec![];
    }
    let dir = d / d.hypot();
    let left = Vec2::new(dir.y, -dir.x);
    // The two sides of the line, reaching past everything chosen.
    let mut all = Rect::from_points(a, b);
    for id in &ids {
        if let Some(r) = tab.doc.get(*id).and_then(|n| n.page_bounds()) {
            all = all.union(r);
        }
    }
    let big = all.width() + all.height() + 100.0;
    let (p0, p1) = (a - dir * big, b + dir * big);
    let side = |s: f64| polygon(&[p0, p1, p1 + left * big * s, p0 + left * big * s]);
    let halves = [side(1.0), side(-1.0)];
    // What each object becomes: two shapes, or two frames.
    let mut cuts: Vec<(u64, Vec<Node>)> = vec![];
    for id in &ids {
        let Some(n) = tab.doc.get(*id) else { continue };
        let Some(bounds) = n.page_bounds() else { continue };
        // Only what the dragged line is on, and the line runs right across.
        let crosses = {
            let corners = [Point::new(bounds.x0, bounds.y0), Point::new(bounds.x1, bounds.y0), Point::new(bounds.x1, bounds.y1), Point::new(bounds.x0, bounds.y1)];
            let sides: Vec<bool> = corners.iter().map(|c| (*c - a).dot(left) > 0.0).collect();
            sides.iter().any(|s| *s) && sides.iter().any(|s| !*s)
        };
        if n.locked || !crosses || !segment_meets(bounds, a, b) {
            continue;
        }
        let shape_like = matches!(&n.kind, Kind::Shape(s) if !s.frame && n.children.is_empty() && !matches!(s.geom, Geom::Table(_) | Geom::Chart(_) | Geom::Diagram(_) | Geom::Pack(_) | Geom::Code(_) | Geom::Math(_) | Geom::Dim(_)));
        let line = matches!(&n.kind, Kind::Shape(s) if shape_like && open_line(s));
        if line {
            // A line: its two parts, each side of the cut (its curves as they were).
            let Some(path) = crate::booleans::node_outline(n) else { continue };
            if let Some(parts) = split_open(&path, kurbo::Line::new(p0, p1)) {
                let pieces = parts
                    .iter()
                    .map(|p| {
                        let mut piece = n.clone();
                        if let Kind::Shape(s) = &mut piece.kind {
                            s.geom = Geom::Path(VPath::from_bez(p));
                            s.xf = Xf::default();
                        }
                        piece
                    })
                    .collect();
                cuts.push((*id, pieces));
            }
        } else if shape_like {
            if let Some(c) = crate::booleans::node_outline(n) {
                let mut pieces = vec![];
                for h in &halves {
                    let cut = crate::booleans::run_fit(crate::booleans::BoolOp::Intersect, &[c.clone(), h.clone()]);
                    if let Some(p) = cut.into_iter().find(|p| !p.elements().is_empty()) {
                        let mut piece = n.clone();
                        if let Kind::Shape(s) = &mut piece.kind {
                            s.geom = Geom::Path(VPath::from_bez(&p));
                            s.xf = Xf::default();
                        }
                        pieces.push(piece);
                    }
                }
                if pieces.len() == 2 {
                    cuts.push((*id, pieces));
                }
            }
        } else {
            // A picture, a text, a group...: two frames over the halves of its box.
            let boxp = kurbo::Shape::to_path(&bounds.inflate(1.0, 1.0), 0.1);
            let mut frames = vec![];
            for h in &halves {
                let cut = crate::booleans::run_fit(crate::booleans::BoolOp::Intersect, &[boxp.clone(), h.clone()]);
                if let Some(p) = cut.into_iter().find(|p| !p.elements().is_empty()) {
                    frames.push(clip_frame(0, &format!("{} (corte)", n.name), &p, vec![n.clone()]));
                }
            }
            if frames.len() == 2 {
                cuts.push((*id, frames));
            }
        }
    }
    cuts
}

/// The objects cut put in the document: each one's pieces where it was, with new ids (a frame's
/// copy too, a text's with a story of its own), chosen with what wasn't cut.
pub(crate) fn apply_cuts(t: &mut crate::app::DocTab, cuts: Vec<(u64, Vec<Node>)>) {
    let cut_ids: Vec<u64> = cuts.iter().map(|c| c.0).collect();
    let mut chosen: Vec<u64> = t.sel.iter().copied().filter(|s| !cut_ids.contains(s)).collect();
    for (id, pieces) in cuts {
        let Some(path) = t.doc.find(id) else { continue };
        let fresh: Vec<Node> = pieces.iter().map(|p| fresh_copy(&mut t.doc, p)).collect();
        if let Some((list, i)) = t.doc.siblings_mut(&path) {
            list.remove(i);
            for (k, p) in fresh.iter().enumerate() {
                list.insert(i + k, p.clone());
            }
        }
        chosen.extend(fresh.iter().map(|p| p.id));
    }
    crate::ops::tidy_stories(&mut t.doc);
    t.sel = chosen;
}

impl App {
    /// A click with the knife on a chosen curve (or one in a chosen group): the curve cut there in
    /// two (both pieces chosen).
    pub(crate) fn knife_click(&mut self, page: usize, pt: Point) {
        let Some(tab) = self.tab() else { return };
        let tol = 8.0 / tab.zoom;
        // Inside an opened picture (Pixel): its layers.
        let Some(id) = tab.open_hit(page, pt, tol).or_else(|| tab.pages().get(page).and_then(|pg| crate::tools::hit_test(pg, pt, tol, true))) else { return };
        if !matches!(tab.doc.get(id).map(|n| &n.kind), Some(Kind::Shape(_))) || !within_chosen(tab, id) {
            return;
        }
        self.edit("Cortar trazado", |t| {
            let Some(mut node) = t.doc.get(id).cloned() else { return };
            let tail = crate::tools::cut_path(&mut node, pt, tol);
            crate::tools::replace_node(&mut t.doc, id, node.clone());
            // A chosen curve's new piece is chosen too; inside a chosen group, the group stays so.
            let was_chosen = t.sel.contains(&id);
            if let Some(tail) = tail {
                let nid = t.doc.new_id();
                let mut n2 = node.clone();
                n2.id = nid;
                n2.name = format!("{} (2)", node.name);
                if let Kind::Shape(s) = &mut n2.kind {
                    s.geom = Geom::Path(tail);
                }
                if let Some(p) = t.doc.find(id) {
                    if let Some((list, i)) = t.doc.siblings_mut(&p) {
                        list.insert(i + 1, n2);
                    }
                }
                if was_chosen {
                    t.sel.push(nid);
                }
            }
        });
    }

    /// The knife's line while it's drawn.
    pub(crate) fn paint_knife(&self, painter: &eframe::egui::Painter) {
        let crate::tools::Drag::KnifeLine { page, start, cur } = &self.drag else { return };
        let Some(tab) = self.tab() else { return };
        let to = |p: Point| crate::canvas::page_to_screen(tab, self.canvas_rect, *page, p);
        let (a, b) = (to(*start), to(*cur));
        painter.line_segment([a, b], eframe::egui::Stroke::new(2.0, eframe::egui::Color32::WHITE));
        painter.line_segment([a, b], eframe::egui::Stroke::new(1.0, self.pal.accent));
        painter.circle_filled(a, 3.0, self.pal.accent);
        painter.circle_filled(b, 3.0, self.pal.accent);
    }
}

impl App {
    /// YADESIGN_TEST=corte…: the Cut group's tools on a page of shapes and artistic texts.
    /// =corte: a star chosen with the Cuchilla (its box's handles; the pointer by a corner shows
    /// the turning one); =cortelinea: the knife dragged straight across the chosen star (one piece
    /// moved a little afterwards, so the cut shows); =cortelista: the Cortar button's list open;
    /// =cortesilueta: a star with an outside contour chosen with Silueta (its box round the
    /// contour); =cortetexto: an artistic text with a contour and two artistic texts blended, then
    /// their size and letter spacing changed (contour and blend follow); =cortegeom: a circle
    /// taken from a rounded square and a circle added to a star (Geometría), their nodes shown;
    /// =cortecontornos: «Crear contornos» on a contour, a blend and a text with a contour, their
    /// nodes shown; =corteborrador: the eraser dragged across a chosen circle and line and a
    /// circle not chosen, the nodes left shown; =cortelibre: the knife dragged with ⌥ along a wave
    /// across the chosen star (a freehand cut; one piece moved a little); =cortemotivos: lines with
    /// curves and corners drawn with motifs, bent along them; =corteobjetos: a triangle and a dot
    /// dragged onto a curve with Objetos en trazado (its options and handles shown);
    /// =corteobjetosesp: the same, then its spacing handle dragged further along the curve;
    /// =corteobjetosopc: the same, then upright, off the curve, from 10 % to 90 % and reversed.
    /// The node counts are printed (YADESIGN_CORTE).
    pub(crate) fn cut_test(&mut self, ctx: &eframe::egui::Context) {
        use crate::tools::Tool;
        use eframe::egui;
        let test = std::env::var("YADESIGN_TEST").unwrap_or_default();
        if !test.starts_with("corte") {
            return;
        }
        let f = self.frame_no;
        let find = |app: &App, name: &str| -> Option<u64> {
            let mut out = None;
            for l in &app.tab()?.doc.pages.first()?.layers {
                l.walk(&mut |n| {
                    if n.name == name && out.is_none() {
                        out = Some(n.id);
                    }
                });
            }
            out
        };
        let nodes = |app: &App, ids: &[u64]| -> Vec<usize> {
            let Some(tab) = app.tab() else { return vec![] };
            let mut v = vec![];
            for id in ids {
                if let Some(n) = tab.doc.get(*id) {
                    n.walk(&mut |m| {
                        if let Some(p) = crate::booleans::node_outline(m).filter(|_| matches!(m.kind, Kind::Shape(_))) {
                            v.push(crate::curvefit::node_count(&p));
                        }
                    });
                }
            }
            v
        };
        if f == 20 {
            let nd = crate::sample::NewDoc { title: "Cortar".into(), kind: DocKind::Vector, w: 595.0, h: 842.0, pages: 1, facing: false, margins: 36.0, columns: 1, gutter: 12.0, bleed: 0.0, dpi: 300.0, unit: Unit::Mm, color: ColorMode::Rgb, profile: None, transparent: false };
            let mut tab = crate::app::DocTab::new(crate::sample::new_document(&nd), None);
            let shape = |tab: &mut crate::app::DocTab, name: &str, geom: Geom, at: (f64, f64), fill: u32, stroke: Option<(u32, f64)>| -> u64 {
                let id = tab.doc.new_id();
                let st = stroke.map(|(c, w)| StrokeStyle::solid(Rgba::hex(c), w)).unwrap_or_default();
                tab.insert(0, Node::new(id, name, Kind::Shape(ShapeData { geom, fill: Paint::Solid(Rgba::hex(fill)), stroke: st, xf: Xf::translate(at.0, at.1), frame: false })));
                id
            };
            let text = |tab: &mut crate::app::DocTab, name: &str, words: &str, at: (f64, f64), size: f64, colour: u32| -> u64 {
                let cf = CharFmt { family: crate::text::DEFAULT_FAMILY.into(), style: "Bold".into(), size, color: Rgba::hex(colour), ..CharFmt::default() };
                let (mut n, _) = crate::sample::text_node(&mut tab.doc, name, at.0, at.1, 420.0, size * 1.3, vec![Para::new(words, "[Párrafo básico]", cf, ParaFmt::default())], 1);
                if let Kind::Text(t) = &mut n.kind {
                    t.kind = TextKind::Artistic;
                }
                let id = n.id;
                tab.insert(0, n);
                id
            };
            let star = |tab: &mut crate::app::DocTab, at: (f64, f64)| shape(tab, "Estrella", Geom::Polygon { w: 260.0, h: 250.0, sides: 5, star: true, inner: 0.5, round: 0.0, twist: 0.0 }, at, 0xFFB020, Some((0x7A3B00, 3.0)));
            let mut chosen = vec![];
            let mut tool = Tool::Knife;
            match test.as_str() {
                "corte" | "cortelinea" => {
                    chosen = vec![star(&mut tab, (160.0, 160.0))];
                    // Not chosen: the knife leaves it whole.
                    shape(&mut tab, "Círculo", Geom::Ellipse { w: 150.0, h: 150.0 }, (220.0, 520.0), 0x0A84FF, Some((0x0B2A6B, 3.0)));
                }
                "cortelista" => {
                    chosen = vec![star(&mut tab, (160.0, 160.0))];
                    tool = Tool::Move;
                }
                "cortesilueta" => {
                    let s = star(&mut tab, (160.0, 200.0));
                    if let Some(n) = tab.doc.get_mut(s) {
                        n.vfx.contour = Some(Contour { dir: 0, steps: 4, offset: 9.0, corners: 1, ..Contour::default() });
                    }
                    chosen = vec![s];
                    tool = Tool::Contour;
                }
                "cortetexto" | "cortecontornos" => {
                    let t1 = text(&mut tab, "Silueta", "Silueta", (90.0, 110.0), 72.0, 0x7B2CBF);
                    if let Some(n) = tab.doc.get_mut(t1) {
                        n.vfx.contour = Some(Contour { dir: 0, steps: 3, offset: 4.0, corners: 1, fill: Rgba::hex(0xE9DDFB), stroke: Rgba::hex(0x7B5CFF) });
                    }
                    let a = text(&mut tab, "Inicio", "Mezcla", (50.0, 300.0), 48.0, 0xE5484D);
                    let b = text(&mut tab, "Fin", "Mezcla", (300.0, 500.0), 40.0, 0x0A84FF);
                    tab.relayout(&self.fonts);
                    crate::blends::make(&mut tab, a, b, &crate::blends::BlendSpec { steps: 6, ..crate::blends::BlendSpec::default() });
                    chosen = vec![t1];
                    tool = Tool::Contour;
                    if test == "cortecontornos" {
                        let s = shape(&mut tab, "Estrella", Geom::Polygon { w: 150.0, h: 145.0, sides: 5, star: true, inner: 0.5, round: 0.0, twist: 0.0 }, (90.0, 620.0), 0xFFB020, Some((0x7A3B00, 2.0)));
                        if let Some(n) = tab.doc.get_mut(s) {
                            n.vfx.contour = Some(Contour { dir: 0, steps: 3, offset: 7.0, corners: 0, ..Contour::default() });
                        }
                    }
                }
                "corteborrador" => {
                    let c = shape(&mut tab, "Círculo", Geom::Ellipse { w: 200.0, h: 200.0 }, (150.0, 100.0), 0x34C759, Some((0x0B4F1F, 2.0)));
                    let mut s = BezPath::from_svg("M0 80 C40 -10 120 -10 150 50 S260 120 300 20").unwrap_or_default();
                    s.apply_affine(kurbo::Affine::translate((100.0, 380.0)));
                    let id = tab.doc.new_id();
                    tab.insert(0, Node::new(id, "Línea", Kind::Shape(ShapeData { geom: Geom::Path(VPath::from_bez(&s)), fill: Paint::None, stroke: StrokeStyle::solid(Rgba::hex(0x7B2CBF), 4.0), xf: Xf::default(), frame: false })));
                    // Not chosen: the eraser leaves it whole.
                    shape(&mut tab, "Círculo 2", Geom::Ellipse { w: 150.0, h: 150.0 }, (175.0, 520.0), 0x0A84FF, Some((0x0B2A6B, 2.0)));
                    chosen = vec![c, id];
                    tool = Tool::VEraser;
                    self.eraser_size = 16.0;
                }
                "cortegeom" => {
                    let sq = shape(&mut tab, "Cuadrado", Geom::Rect { w: 220.0, h: 220.0, r: 30.0, rc: None, ck: None }, (120.0, 120.0), 0x34C759, Some((0x0B4F1F, 2.0)));
                    shape(&mut tab, "Círculo", Geom::Ellipse { w: 180.0, h: 180.0 }, (250.0, 30.0), 0x0A84FF, None);
                    let s = star(&mut tab, (100.0, 470.0));
                    shape(&mut tab, "Círculo 2", Geom::Ellipse { w: 150.0, h: 150.0 }, (290.0, 520.0), 0xFF375F, None);
                    chosen = vec![sq, s];
                    tool = Tool::Move;
                }
                "cortelibre" => {
                    chosen = vec![star(&mut tab, (160.0, 160.0))];
                    shape(&mut tab, "Círculo", Geom::Ellipse { w: 150.0, h: 150.0 }, (220.0, 520.0), 0x0A84FF, Some((0x0B2A6B, 3.0)));
                }
                "cortemotivos" => {
                    crate::motifbend::sample(&mut tab);
                    tool = Tool::Move;
                }
                "corteobjetos" | "corteobjetosesp" | "corteobjetosopc" => {
                    chosen = crate::onpath::sample(&mut tab).0;
                    tool = Tool::OnPath;
                }
                _ => {}
            }
            tab.sel = chosen;
            self.set_persona(crate::app::Persona::Vector);
            self.docs.push(tab);
            self.active = self.docs.len() - 1;
            self.set_tool(tool);
        }
        let ev = |e: &mut Vec<egui::Event>, pos: egui::Pos2, button: Option<(egui::PointerButton, bool)>| {
            e.push(egui::Event::PointerMoved(pos));
            if let Some((b, pressed)) = button {
                e.push(egui::Event::PointerButton { pos, button: b, pressed, modifiers: egui::Modifiers::NONE });
            }
        };
        match test.as_str() {
            // The pointer just outside the box's top right corner: its turning handle shows.
            "corte" if f == 60 => {
                let Some(tab) = self.tab() else { return };
                let Some((fr, b)) = tab.sel_box() else { return };
                let c = crate::tools::box_corners(crate::canvas::xf_to_screen(tab, self.canvas_rect, 0) * fr, b);
                let mid = crate::tools::quad_center(&c);
                let at = c[1] + (c[1] - mid).normalized() * 14.0;
                ev(&mut self.pending_events, at, None);
            }
            // The knife dragged straight across the star, from outside its box to outside it.
            "cortelinea" if (40..=75).contains(&f) => {
                let Some(tab) = self.tab() else { return };
                let Some(b) = tab.sel_bounds() else { return };
                let (a, z) = (Point::new(b.x0 - 70.0, b.center().y - 45.0), Point::new(b.x1 + 70.0, b.center().y + 55.0));
                let (a, z) = (crate::canvas::page_to_screen(tab, self.canvas_rect, 0, a), crate::canvas::page_to_screen(tab, self.canvas_rect, 0, z));
                match f {
                    40 => ev(&mut self.pending_events, a, None),
                    42 => ev(&mut self.pending_events, a, Some((egui::PointerButton::Primary, true))),
                    43..=69 => ev(&mut self.pending_events, a + (z - a) * ((f - 42) as f32 / 27.0), None),
                    70 => ev(&mut self.pending_events, z, Some((egui::PointerButton::Primary, false))),
                    _ => {}
                }
            }
            "cortelinea" if f == 90 => {
                let sel = self.tab().map(|t| t.sel.clone()).unwrap_or_default();
                println!("YADESIGN_CORTE: {} piezas, nodos {:?}", sel.len(), nodes(self, &sel));
                if let Some(&second) = sel.get(1) {
                    self.edit("Mover", |t| {
                        if let Some(n) = t.doc.get_mut(second) {
                            n.transform_by(kurbo::Affine::translate((14.0, 12.0)));
                        }
                    });
                }
            }
            // The knife dragged with ⌥ along a wave across the star: a freehand cut.
            "cortelibre" if (40..=75).contains(&f) => {
                let Some(tab) = self.tab() else { return };
                let Some(b) = tab.sel_bounds() else { return };
                let at = |t: f64| Point::new(b.x0 - 60.0 + (b.width() + 120.0) * t, b.center().y + 10.0 + 45.0 * (t * std::f64::consts::TAU * 1.25).sin());
                let way: Vec<egui::Pos2> = (0..=27).map(|k| crate::canvas::page_to_screen(tab, self.canvas_rect, 0, at(k as f64 / 27.0))).collect();
                match f {
                    40 => ev(&mut self.pending_events, way[0], None),
                    42 => {
                        self.pending_events.push(egui::Event::ModifiersChanged(egui::Modifiers::ALT));
                        self.pending_events.push(egui::Event::PointerButton { pos: way[0], button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::ALT });
                    }
                    43..=69 => ev(&mut self.pending_events, way[(f - 42) as usize], None),
                    70 => ev(&mut self.pending_events, way[27], Some((egui::PointerButton::Primary, false))),
                    _ => {}
                }
            }
            "cortelibre" if f == 90 => {
                let sel = self.tab().map(|t| t.sel.clone()).unwrap_or_default();
                println!("YADESIGN_CORTE: a mano alzada, {} piezas, nodos {:?}", sel.len(), nodes(self, &sel));
                if let Some(&second) = sel.get(1) {
                    self.edit("Mover", |t| {
                        if let Some(n) = t.doc.get_mut(second) {
                            n.transform_by(kurbo::Affine::translate((14.0, 12.0)));
                        }
                    });
                }
            }
            // Objetos en trazado: the triangle and the dot dragged onto the curve; then (esp) the
            // spacing handle dragged further along it.
            "corteobjetos" | "corteobjetosesp" | "corteobjetosopc" if (40..=75).contains(&f) => {
                let Some(tab) = self.tab() else { return };
                let (a, z) = (crate::canvas::page_to_screen(tab, self.canvas_rect, 0, Point::new(132.0, 143.0)), crate::canvas::page_to_screen(tab, self.canvas_rect, 0, Point::new(218.75, 292.5)));
                match f {
                    40 => ev(&mut self.pending_events, a, None),
                    42 => ev(&mut self.pending_events, a, Some((egui::PointerButton::Primary, true))),
                    43..=69 => ev(&mut self.pending_events, a + (z - a) * ((f - 42) as f32 / 27.0), None),
                    70 => ev(&mut self.pending_events, z, Some((egui::PointerButton::Primary, false))),
                    _ => {}
                }
            }
            "corteobjetos" | "corteobjetosesp" | "corteobjetosopc" if f == 90 => {
                let copies = self.onpath_target().and_then(|g| self.tab()?.doc.get(g)?.on_path.as_deref().map(|s| s.made.len()));
                println!("YADESIGN_CORTE: objetos en trazado, copias {copies:?}");
            }
            // (opc) Then six of them upright, 12 pt off the curve, from 10 % to 90 % of it, the
            // other way round, as set in the options.
            "corteobjetosopc" if f == 100 => {
                let Some(g) = self.onpath_target() else { return };
                let Some(mut s) = self.tab().and_then(|t| t.doc.get(g)?.on_path.as_deref().cloned()) else { return };
                (s.count, s.turn, s.offset, s.start, s.end, s.reverse) = (6, false, 12.0, 10.0, 90.0, true);
                self.onpath_draft = s.settings();
                self.live_edit("Objetos en trazado", |t| {
                    if let Some(n) = t.doc.get_mut(g) {
                        n.on_path = Some(Box::new(s));
                    }
                    crate::onpath::rebuild_doc(&mut t.doc, &t.layouts);
                });
            }
            "corteobjetosopc" if f == 110 => {
                let copies = self.onpath_target().and_then(|g| self.tab()?.doc.get(g)?.on_path.as_deref().map(|s| s.made.len()));
                println!("YADESIGN_CORTE: verticales, desplazados, del 10 al 90 %, invertidos; copias {copies:?}");
            }
            "corteobjetosesp" if (100..=125).contains(&f) => {
                let key = egui::Id::unique("corteobjetosesp");
                if f == 100 {
                    if let Some(v) = self.onpath_test_spacing() {
                        ctx.data_mut(|d| d.insert_temp(key, v));
                    }
                }
                let Some((a, z)) = ctx.data(|d| d.get_temp::<(egui::Pos2, egui::Pos2)>(key)) else { return };
                match f {
                    100 => ev(&mut self.pending_events, a, None),
                    102 => ev(&mut self.pending_events, a, Some((egui::PointerButton::Primary, true))),
                    103..=119 => ev(&mut self.pending_events, a + (z - a) * ((f - 102) as f32 / 17.0), None),
                    120 => ev(&mut self.pending_events, z, Some((egui::PointerButton::Primary, false))),
                    125 => {
                        let copies = self.onpath_target().and_then(|g| self.tab()?.doc.get(g)?.on_path.as_deref().map(|s| (s.made.len(), s.by_count, s.spacing)));
                        println!("YADESIGN_CORTE: espaciado arrastrado, (copias, por cantidad, espaciado) {copies:?}");
                    }
                    _ => {}
                }
            }
            // The eraser dragged down across the chosen circle and line, and the circle not chosen.
            "corteborrador" if (40..=75).contains(&f) => {
                let Some(tab) = self.tab() else { return };
                let (a, z) = (crate::canvas::page_to_screen(tab, self.canvas_rect, 0, Point::new(250.0, 40.0)), crate::canvas::page_to_screen(tab, self.canvas_rect, 0, Point::new(250.0, 720.0)));
                match f {
                    40 => ev(&mut self.pending_events, a, None),
                    42 => ev(&mut self.pending_events, a, Some((egui::PointerButton::Primary, true))),
                    43..=69 => ev(&mut self.pending_events, a + (z - a) * ((f - 42) as f32 / 27.0), None),
                    70 => ev(&mut self.pending_events, z, Some((egui::PointerButton::Primary, false))),
                    _ => {}
                }
            }
            "corteborrador" if f == 90 => {
                let sel = self.tab().map(|t| t.sel.clone()).unwrap_or_default();
                println!("YADESIGN_CORTE: borrador, {} objetos elegidos, nodos {:?}", sel.len(), nodes(self, &sel));
                self.set_tool(Tool::Node);
            }
            // The Cortar button right-clicked where it is: its list opens.
            "cortelista" if (40..=42).contains(&f) => {
                let gi = crate::tools::groups_for(self.persona).iter().position(|g| g.is_some_and(|g| g.name == "Cortar"));
                let Some(r) = gi.and_then(|gi| ctx.data(|d| d.get_temp::<egui::Rect>(egui::Id::unique(("strip-group", gi))))) else { return };
                let at = r.center();
                match f {
                    40 => ev(&mut self.pending_events, at, None),
                    41 => ev(&mut self.pending_events, at, Some((egui::PointerButton::Secondary, true))),
                    _ => ev(&mut self.pending_events, at, Some((egui::PointerButton::Secondary, false))),
                }
            }
            // The texts' size and letter spacing changed after their contour and blend were made.
            "cortetexto" if f == 50 => {
                if let Some(t1) = find(self, "Silueta") {
                    if let Some(t) = self.tab_mut() {
                        t.sel = vec![t1];
                    }
                    self.format_text("Carácter", &|c| {
                        c.size = 84.0;
                        c.tracking = 120.0;
                    });
                }
            }
            "cortetexto" if f == 60 => {
                if let Some(a) = find(self, "Inicio") {
                    if let Some(t) = self.tab_mut() {
                        t.sel = vec![a];
                    }
                    self.format_text("Carácter", &|c| {
                        c.size = 60.0;
                        c.tracking = 250.0;
                    });
                }
            }
            "cortetexto" if f == 70 => {
                if let Some(t1) = find(self, "Silueta") {
                    if let Some(t) = self.tab_mut() {
                        t.sel = vec![t1];
                    }
                }
                let Some(tab) = self.tab() else { return };
                let kinds: Vec<String> = ["Silueta", "Inicio", "Fin"].iter().filter_map(|n| find(self, n)).filter_map(|id| tab.doc.get(id)).map(|n| format!("{} {}", n.name, if matches!(&n.kind, Kind::Text(t) if t.kind == TextKind::Artistic) { "texto artístico" } else { "otro" })).collect();
                let steps = tab.doc.pages[0].layers.iter().flat_map(|l| l.children.iter()).find_map(|n| n.blend_spec.as_deref().map(|s| s.made.len()));
                println!("YADESIGN_CORTE: {kinds:?}, pasos de la mezcla {steps:?}");
            }
            // Geometría: the circle taken from the square, the second circle added to the star.
            "cortegeom" if f == 40 => {
                let now = self.graph.now;
                let (Some(sq), Some(c)) = (find(self, "Cuadrado"), find(self, "Círculo")) else { return };
                if let Some(t) = self.tab_mut() {
                    t.sel = vec![sq, c];
                }
                self.boolean(crate::booleans::BoolOp::Subtract, now);
                let first = self.tab().map(|t| t.sel.clone()).unwrap_or_default();
                let (Some(s), Some(c2)) = (find(self, "Estrella"), find(self, "Círculo 2")) else { return };
                if let Some(t) = self.tab_mut() {
                    t.sel = vec![s, c2];
                }
                self.boolean(crate::booleans::BoolOp::Add, now);
                let mut all = first;
                all.extend(self.tab().map(|t| t.sel.clone()).unwrap_or_default());
                println!("YADESIGN_CORTE: Geometría, nodos {:?}", nodes(self, &all));
                if let Some(t) = self.tab_mut() {
                    t.sel = all;
                }
                self.set_tool(Tool::Node);
            }
            // «Crear contornos» on the contours and the blend.
            "cortecontornos" if f == 50 => {
                let Some(tab) = self.tab() else { return };
                let ids: Vec<u64> = tab.doc.pages[0].layers.iter().flat_map(|l| l.children.iter()).map(|n| n.id).collect();
                if let Some(t) = self.tab_mut() {
                    t.sel = ids;
                }
                self.create_outlines();
                let sel = self.tab().map(|t| t.sel.clone()).unwrap_or_default();
                let live = self.tab().is_some_and(|t| {
                    let mut any = false;
                    for l in &t.doc.pages[0].layers {
                        l.walk(&mut |n| any |= n.blend_spec.is_some() || n.vfx.contour.is_some() || matches!(n.kind, Kind::Text(_)));
                    }
                    any
                });
                println!("YADESIGN_CORTE: crear contornos, {} objetos, nodos {:?}, queda algo vivo {live}", sel.len(), nodes(self, &sel));
                self.set_tool(Tool::Node);
            }
            _ => {}
        }
    }
}
