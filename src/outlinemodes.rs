//! «Crear contornos» on what Chart, Graph and Pack draw. A chart, a diagram or a package has no
//! outline of its own (its shapes, lines and letters are drawn from its data), so turning it into
//! a path made it vanish. Now each becomes what «Convertir en objetos» makes of it — a group of
//! shapes and lines — with its letters as outlines too, so all of it can be edited as objects.
//!
//! The conversions themselves are the ones those modes already have (`chart_expand`,
//! `graph_expand`, `pack_expand`); they are run on a copy of the document that stands in for the
//! one in front for a moment, and what they make is brought into «Crear contornos» (one undo
//! step, in the document itself).

use crate::app::{App, DocTab};
use crate::model::*;

/// The group's texts as outlines (their letters filled in their colour); a text with nothing to
/// show goes away. `tab` has the group's text laid out.
pub fn outline_texts(tab: &DocTab, n: &mut Node) {
    let old = std::mem::take(&mut n.children);
    for mut c in old {
        if matches!(c.kind, Kind::Text(_)) {
            if let Some(o) = crate::ops::outlined(tab, &c, false) {
                let empty = matches!(&o.kind, Kind::Shape(ShapeData { geom: Geom::Path(p), .. }) if p.subs.is_empty());
                if !empty {
                    n.children.push(o);
                }
            }
            continue;
        }
        outline_texts(tab, &mut c);
        n.children.push(c);
    }
}

/// Which mode an object is of: 0 a chart, 1 a diagram, 2 a package.
fn mode_of(n: &Node) -> Option<u8> {
    match &n.kind {
        Kind::Shape(ShapeData { geom, .. }) => match geom {
            Geom::Chart(_) => Some(0),
            Geom::Diagram(_) => Some(1),
            Geom::Pack(_) => Some(2),
            _ => None,
        },
        _ => None,
    }
}

impl App {
    /// Runs `f` with a copy of the document in front standing in for it, and gives that copy back
    /// (what `f` made is in it; the document itself isn't touched).
    pub(crate) fn on_scratch(&mut self, f: impl FnOnce(&mut App)) -> Option<DocTab> {
        let ai = self.active;
        let src = self.docs.get(ai)?;
        let mut scratch = DocTab::new(src.doc.clone(), None);
        scratch.page = src.page;
        scratch.sel = src.sel.clone();
        std::mem::swap(&mut self.docs[ai], &mut scratch);
        f(self);
        std::mem::swap(&mut self.docs[ai], &mut scratch);
        Some(scratch)
    }

    /// What «Crear contornos» makes of the charts, diagrams and packages among `ids`: each as a
    /// group of its shapes, lines and letters' outlines (its parts with id 0, for the caller to
    /// number). Whether there are any is known from the result.
    pub(crate) fn mode_outlines(&mut self, ids: &[u64]) -> Vec<(u64, Node)> {
        let mut out = vec![];
        for &id in ids {
            let Some(which) = self.tab().and_then(|t| t.doc.get(id)).and_then(mode_of) else { continue };
            let Some(mut scratch) = self.on_scratch(|app| match which {
                0 => app.chart_expand(id),
                1 => app.graph_expand(id),
                _ => app.pack_expand(id),
            }) else {
                continue;
            };
            let Some(gid) = scratch.sel.first().copied() else { continue };
            scratch.relayout(&self.fonts);
            let Some(mut g) = scratch.doc.get(gid).cloned() else { continue };
            outline_texts(&scratch, &mut g);
            g.walk_mut(&mut |x| x.id = 0);
            out.push((id, g));
        }
        out
    }
}

// ---------------------------------------------------------------------------------------------
// Checks

/// The self test's checks of «Crear contornos» on what a mode's objects are made of.
pub fn selftest_checks(fonts: &crate::text::FontDb) -> Vec<(String, bool)> {
    let mut out: Vec<(String, bool)> = vec![];
    let mut ck = |name: &str, ok: bool| out.push((name.to_string(), ok));
    let mut doc = crate::sample::new_document(&crate::sample::NewDoc {
        title: "Contornos".into(),
        kind: DocKind::Vector,
        w: 300.0,
        h: 200.0,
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
    // A group like the ones a chart's «Convertir en objetos» makes: a shape and two texts, one
    // of them inside another group, one empty.
    let cf = CharFmt { family: crate::text::DEFAULT_FAMILY.into(), size: 14.0, color: Rgba { r: 0.0, g: 0.0, b: 1.0, a: 1.0 }, ..CharFmt::default() };
    let (t1, _) = crate::sample::text_node(&mut doc, "Texto", 10.0, 10.0, 80.0, 24.0, vec![Para::new("Ventas", "[Párrafo básico]", cf.clone(), ParaFmt::default())], 1);
    let (t2, _) = crate::sample::text_node(&mut doc, "Texto", 10.0, 50.0, 80.0, 24.0, vec![Para::new("2024", "[Párrafo básico]", cf.clone(), ParaFmt::default())], 1);
    let (t3, _) = crate::sample::text_node(&mut doc, "Texto", 10.0, 90.0, 80.0, 24.0, vec![Para::new("", "[Párrafo básico]", cf, ParaFmt::default())], 1);
    let bar = crate::sample::shape_node(&mut doc, "Forma", Geom::Rect { w: 40.0, h: 60.0, r: 0.0, rc: None, ck: None }, 120.0, 20.0, Paint::Solid(Rgba { r: 1.0, g: 0.0, b: 0.0, a: 1.0 }), StrokeStyle::default());
    let (gid, inner) = (doc.new_id(), doc.new_id());
    let mut group = Node::new(gid, "Gráfico (objetos)", Kind::Group);
    let mut sub = Node::new(inner, "Ejes", Kind::Group);
    sub.children.push(t2);
    group.children.extend([bar, t1, sub, t3]);
    doc.pages[0].layers[0].children.push(group);
    let mut tab = DocTab::new(doc, None);
    tab.relayout(fonts);
    let Some(mut g) = tab.doc.get(gid).cloned() else { return out };
    outline_texts(&tab, &mut g);
    let mut kinds = (0, 0);
    g.walk(&mut |n| match &n.kind {
        Kind::Text(_) => kinds.0 += 1,
        Kind::Shape(_) => kinds.1 += 1,
        _ => {}
    });
    ck("Crear contornos en un gráfico: ningún texto queda como texto", kinds.0 == 0);
    ck("Crear contornos en un gráfico: la barra y las letras (dos textos) son formas", kinds.1 == 3);
    let blue = |n: &Node| matches!(&n.kind, Kind::Shape(ShapeData { geom: Geom::Path(p), fill: Paint::Solid(c), .. }) if c.b > 0.9 && !p.subs.is_empty());
    let mut letters = 0;
    g.walk(&mut |n| {
        if blue(n) {
            letters += 1;
        }
    });
    ck("Crear contornos en un gráfico: las letras son trazados con el color del texto", letters == 2);
    ck("Crear contornos en un gráfico: el grupo de los ejes sigue ahí", g.children.iter().any(|c| c.name == "Ejes" && c.children.len() == 1));
    out
}
