//! «Máxima compatibilidad» when exporting. EPS, PS, CDR, CMX, WMF, EMF, DXF and PLT are written
//! from YA! Design's SVG of each Lienzo (src/export.rs), and that SVG carries what plain SVG
//! does: paths with fills and simple strokes. What other programs would lose — a line's arrowheads,
//! variable width, pen, striped or patterned strokes, an object bent by an envelope or a warp,
//! live repeats, tables, and the letters of charts and diagrams (left to the reader's fonts) —
//! is turned into outlines and paths first, as «Crear contornos» and «Contornear trazado» do,
//! on a copy of the document made for the file alone. The document in front doesn't change.
//!
//! The PDF writer (and AI, which is a PDF) already draws all of those as paths, so the option
//! isn't shown for them.

use crate::app::{App, DocTab};
use crate::dialogs::ExportState;
use crate::menus::ExportKind;
use crate::model::*;
use crate::text::{FontData, FontDb};
use kurbo::{Affine, BezPath};

/// Whether the format is written from the SVG (where the option has something to do).
pub fn applies(k: ExportKind) -> bool {
    k == ExportKind::Svg || k.vector().is_some()
}

/// A stroke that plain SVG can't carry by itself.
pub fn needs_outline(st: &StrokeStyle) -> bool {
    st.visible()
        && (st.start_arrow != ArrowHead::None
            || st.end_arrow != ArrowHead::None
            || st.start_marker.is_some()
            || st.end_marker.is_some()
            || st.mid_marker.is_some()
            || st.nib.is_some()
            || st.profile.is_some()
            || !st.widths.is_empty()
            || st.rough > 0.0
            || !st.lines.is_empty()
            || st.pattern != LinePattern::None
            || st.align != StrokeAlign::Center)
}

/// The letters of `s` at `at` as one path (what the PDF writer's `shaped` makes).
fn shaped(face: &FontData, s: &str, size: f64, at: Affine) -> BezPath {
    let mut out = BezPath::new();
    let mut x = 0.0;
    for g in face.shape(s).iter() {
        if let Some(gp) = face.glyph_path(g.gid) {
            let mut b = crate::strokes::skia_to_bez(&gp);
            b.apply_affine(at * Affine::translate((x + g.dx * size, -g.dy * size)) * Affine::scale(size));
            out.extend(b);
        }
        x += g.adv * size;
    }
    out
}

/// A shape node made of `path` (page units), filled and/or stroked.
fn path_node(next: &mut u64, name: &str, path: &BezPath, fill: Paint, stroke: StrokeStyle) -> Node {
    let id = *next;
    *next += 1;
    Node::new(id, name, Kind::Shape(ShapeData { geom: Geom::Path(VPath::from_bez(path)), fill, stroke, xf: Xf::default(), frame: false }))
}

/// A table as a group of shapes: its fills, its cells' letters and its lines.
fn table_group(n: &Node, fonts: &FontDb, next: &mut u64) -> Node {
    let Kind::Shape(ShapeData { geom: Geom::Table(t), xf, .. }) = &n.kind else { return n.clone() };
    let a = xf.a();
    let plan = crate::tables::plan(&t.shown(), fonts);
    let gid = *next;
    *next += 1;
    let mut g = Node::new(gid, &n.name, Kind::Group);
    g.opacity = n.opacity;
    g.blend = n.blend;
    g.visible = n.visible;
    let rect = |r: kurbo::Rect| {
        let mut p = kurbo::Shape::to_path(&r, 0.1);
        p.apply_affine(a);
        p
    };
    for (r, c) in &plan.fills {
        if c.a > 0.0 {
            g.children.push(path_node(next, "Relleno", &rect(*r), Paint::Solid(*c), StrokeStyle::default()));
        }
    }
    for ct in &plan.texts {
        let mut letters = BezPath::new();
        for (run, x, y) in &ct.runs {
            letters.extend(shaped(&ct.font, run, ct.size, a * Affine::translate((*x, *y))));
        }
        if !letters.elements().is_empty() {
            g.children.push(path_node(next, "Texto", &letters, Paint::Solid(ct.color), StrokeStyle::default()));
        }
    }
    for l in &plan.lines {
        let mut p = l.path.clone();
        p.apply_affine(a);
        let mut st = StrokeStyle::solid(l.color, l.width * a.determinant().abs().sqrt());
        st.cap = if l.square { Cap::Square } else { Cap::Butt };
        if l.dashes.len() >= 2 && st.width > 0.0 {
            st.dash = l.dashes.iter().map(|d| d / st.width).collect();
        }
        g.children.push(path_node(next, "Línea", &p, Paint::None, st));
    }
    g
}

/// One object made ready: itself, or what it is made of instead (a fill first, when a stroke
/// is outlined from a shape that has one). `changed` counts what was turned into outlines.
fn expand_one(mut n: Node, next: &mut u64, fonts: &FontDb, changed: &mut usize) -> Vec<Node> {
    // A live repeat: each copy, an object of its own.
    if n.repeat.is_some() {
        *changed += 1;
        let copies = crate::repeat::expand(&n, next);
        let gid = *next;
        *next += 1;
        let mut g = Node::new(gid, &format!("Repetición de {}", n.name), Kind::Group);
        for c in copies {
            g.children.extend(expand_one(c, next, fonts, changed));
        }
        return vec![g];
    }
    // What it holds first.
    if !n.children.is_empty() {
        let mut kids = std::mem::take(&mut n.children);
        expand_list(&mut kids, next, fonts, changed);
        n.children = kids;
    }
    // A table: its fills, letters and lines as paths.
    if matches!(&n.kind, Kind::Shape(ShapeData { geom: Geom::Table(_), .. })) {
        *changed += 1;
        return vec![table_group(&n, fonts, next)];
    }
    let Kind::Shape(s) = &mut n.kind else { return vec![n] };
    let mode = matches!(s.geom, Geom::Chart(_) | Geom::Diagram(_) | Geom::Pack(_));
    if mode {
        return vec![n];
    }
    // Bent by an envelope, a perspective or a warp: the bent outline.
    if n.vfx.warps() {
        let raw = s.geom.to_bez();
        let lb = s.local_bounds();
        let bent = n.vfx.warp_path(&raw, lb);
        s.geom = Geom::Path(VPath::from_bez(&bent));
        n.vfx.envelope = None;
        n.vfx.perspective = None;
        n.vfx.warp = None;
        n.vfx.envelope_kind = None;
        n.vfx.envelope_amount = 0.0;
        *changed += 1;
    }
    // A line with arrowheads, variable width, a pen or stripes: the area it covers, in its paint.
    if needs_outline(&s.stroke) && n.children.is_empty() {
        let local = s.geom.to_bez();
        let closed = local.elements().iter().any(|e| matches!(e, kurbo::PathEl::ClosePath));
        if let Some(clean) = crate::ops::line_outline(&local, &s.stroke, closed) {
            let mut out = vec![];
            if !matches!(s.fill, Paint::None) {
                let mut f = n.clone();
                f.id = *next;
                *next += 1;
                f.name = format!("{} (relleno)", n.name);
                if let Kind::Shape(fs) = &mut f.kind {
                    fs.stroke.paint = Paint::None;
                    fs.frame = false;
                }
                out.push(f);
            }
            if let Kind::Shape(s) = &mut n.kind {
                s.geom = Geom::Path(VPath::from_bez(&clean));
                s.fill = s.stroke.paint.clone();
                s.stroke = StrokeStyle { paint: Paint::None, ..StrokeStyle::default() };
            }
            *changed += 1;
            out.push(n);
            return out;
        }
    }
    vec![n]
}

fn expand_list(list: &mut Vec<Node>, next: &mut u64, fonts: &FontDb, changed: &mut usize) {
    let old = std::mem::take(list);
    for n in old {
        list.extend(expand_one(n, next, fonts, changed));
    }
}

/// `doc` made ready for a format written from the SVG (see the top): returns how many objects
/// were turned into outlines and paths.
pub fn expand_doc(doc: &mut Document, fonts: &FontDb) -> usize {
    let mut changed = 0;
    let mut next = doc.next_id + 1;
    for p in doc.pages.iter_mut().chain(doc.masters.iter_mut()) {
        for l in &mut p.layers {
            let mut kids = std::mem::take(&mut l.children);
            expand_list(&mut kids, &mut next, fonts, &mut changed);
            l.children = kids;
        }
    }
    doc.next_id = next;
    changed
}

/// The charts, diagrams and packages on the Lienzos.
fn mode_objects(doc: &Document) -> Vec<u64> {
    let mut ids = vec![];
    for p in &doc.pages {
        for l in &p.layers {
            l.walk(&mut |n| {
                if matches!(&n.kind, Kind::Shape(ShapeData { geom: Geom::Chart(_) | Geom::Diagram(_) | Geom::Pack(_), .. })) {
                    ids.push(n.id);
                }
            });
        }
    }
    ids
}

impl App {
    /// The document in front made ready for the file `st` writes (a copy; None when the format
    /// or the options leave it as it is): see the top.
    pub(crate) fn compat_tab(&mut self, st: &ExportState) -> Option<DocTab> {
        // A PDF that carries the editable document is the document, as it is.
        if !st.compat || !applies(st.kind) {
            return None;
        }
        let ids = mode_objects(&self.tab()?.doc);
        let groups = if ids.is_empty() { vec![] } else { self.mode_outlines(&ids) };
        let mut doc = self.tab()?.doc.clone();
        let mut changed = groups.len();
        for (id, mut g) in groups {
            g.walk_mut(&mut |x| {
                if x.id == 0 {
                    doc.next_id += 1;
                    x.id = doc.next_id;
                }
            });
            crate::tools::replace_node(&mut doc, id, g);
        }
        changed += expand_doc(&mut doc, &self.fonts);
        if changed == 0 {
            return None;
        }
        let mut tab = DocTab::new(doc, None);
        tab.relayout(&self.fonts);
        Some(tab)
    }
}

// ---------------------------------------------------------------------------------------------
// Checks

/// The self test's checks of «Máxima compatibilidad».
pub fn selftest_checks(fonts: &FontDb) -> Vec<(String, bool)> {
    let mut out: Vec<(String, bool)> = vec![];
    let mut ck = |name: &str, ok: bool| out.push((name.to_string(), ok));
    let mut doc = crate::sample::new_document(&crate::sample::NewDoc {
        title: "Compatibilidad".into(),
        kind: DocKind::Vector,
        w: 400.0,
        h: 300.0,
        pages: 1,
        facing: false,
        margins: 0.0,
        columns: 1,
        gutter: 0.0,
        bleed: 0.0,
        dpi: 72.0,
        unit: Unit::Pt,
        color: ColorMode::Rgb,
        profile: None,
        transparent: false,
    });
    let black = Rgba { r: 0.0, g: 0.0, b: 0.0, a: 1.0 };
    // A line with an arrowhead, a rectangle bent by a perspective, a repeated square and a table.
    let mut line = crate::sample::shape_node(&mut doc, "Línea", Geom::Path(VPath::from_bez(&{
        let mut p = BezPath::new();
        p.move_to((0.0, 0.0));
        p.line_to((100.0, 0.0));
        p
    })), 20.0, 20.0, Paint::None, StrokeStyle { end_arrow: ArrowHead::Triangle, ..StrokeStyle::solid(black, 3.0) });
    if let Kind::Shape(s) = &mut line.kind {
        s.stroke.cap = Cap::Butt;
    }
    let mut bent = crate::sample::shape_node(&mut doc, "Doblado", Geom::Rect { w: 80.0, h: 40.0, r: 0.0, rc: None, ck: None }, 20.0, 80.0, Paint::Solid(black), StrokeStyle::default());
    bent.vfx.perspective = Some([[0.2, 0.0], [0.8, 0.0], [1.0, 1.0], [0.0, 1.0]]);
    let mut square = crate::sample::shape_node(&mut doc, "Cuadrado", Geom::Rect { w: 10.0, h: 10.0, r: 0.0, rc: None, ck: None }, 200.0, 20.0, Paint::Solid(black), StrokeStyle::default());
    square.repeat = Some(Repeat::new(RepeatKind::Linear, kurbo::Rect::new(0.0, 0.0, 10.0, 10.0)));
    let table = TableData::new(120.0, 60.0, 3, 2);
    let tid = doc.new_id();
    let tnode = Node::new(tid, "Tabla", Kind::Shape(ShapeData { geom: Geom::Table(Box::new(table)), fill: Paint::None, stroke: StrokeStyle::default(), xf: Xf::translate(200.0, 150.0), frame: false }));
    doc.pages[0].layers[0].children.extend([line, bent, square, tnode]);
    let original = doc.clone();
    let changed = expand_doc(&mut doc, fonts);
    ck("Máxima compatibilidad: la línea con flecha, el objeto doblado, la repetición y la tabla se convierten", changed >= 4);
    let mut kinds = (0, 0, 0, 0);
    for l in &doc.pages[0].layers {
        l.walk(&mut |n| {
            if let Kind::Shape(s) = &n.kind {
                if matches!(s.geom, Geom::Table(_)) {
                    kinds.0 += 1;
                }
                if s.stroke.end_arrow != ArrowHead::None {
                    kinds.1 += 1;
                }
            }
            if n.vfx.warps() {
                kinds.2 += 1;
            }
            if n.repeat.is_some() {
                kinds.3 += 1;
            }
        });
    }
    ck("Máxima compatibilidad: no queda ninguna tabla, flecha, doblez ni repetición viva", kinds == (0, 0, 0, 0));
    let tab = DocTab::new(doc.clone(), None);
    let before = crate::export::svg_page(&DocTab::new(original.clone(), None), 0);
    let after = crate::export::svg_page(&tab, 0);
    ck("Máxima compatibilidad: el SVG lleva más trazados (la flecha, las copias, la tabla)", after.matches("<path").count() > before.matches("<path").count() + 4);
    ck("Máxima compatibilidad: el documento original no se toca", original.pages[0].layers[0].children.iter().any(|n| n.repeat.is_some()) && original.pages[0].layers[0].children.iter().any(|n| n.vfx.warps()));
    // The format list: the SVG-based ones and SVG itself.
    ck("Máxima compatibilidad: solo en los formatos que salen del SVG", applies(ExportKind::Eps) && applies(ExportKind::Cdr) && applies(ExportKind::Svg) && !applies(ExportKind::Pdf) && !applies(ExportKind::Ai) && !applies(ExportKind::Png));
    out
}
