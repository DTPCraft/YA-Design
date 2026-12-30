//! Checks of the requests of 29 December 2026 (`--selftest`): the selection's box where the
//! object really is (a star's points, a scattered motif's copies, an envelope's bent outline), a
//! contour (Silueta) that grows with its object, a Mosaico's corners that meet the side tiles at
//! any angle, and «Crear contornos» of a motif with few nodes.

use crate::model::*;
use kurbo::{Affine, Point, Rect};

/// Where `n` is drawn (page units), from its pixels at 4 pixels a point in a 400 × 300 pt
/// window from `origin`.
fn ink_box(tab: &crate::app::DocTab, fonts: &crate::text::FontDb, n: &Node, origin: Point) -> Option<Rect> {
    let scale = 4.0;
    let (w, h) = (1600u32, 1200u32);
    let mut pm = tiny_skia::Pixmap::new(w, h)?;
    let ctx = crate::render::Ctx { doc: &tab.doc, fonts, layouts: &tab.layouts, outline: false, draft: false, page_number: std::cell::Cell::new(Some(1)), grid: None, stitches: false };
    crate::render::render_node(&ctx, n, &mut pm, Affine::scale(scale) * Affine::translate((-origin.x, -origin.y)), None);
    let mut b: Option<(u32, u32, u32, u32)> = None;
    for (i, px) in pm.pixels().iter().enumerate() {
        if px.alpha() > 24 {
            let (x, y) = (i as u32 % w, i as u32 / w);
            b = Some(match b {
                Some((x0, y0, x1, y1)) => (x0.min(x), y0.min(y), x1.max(x + 1), y1.max(y + 1)),
                None => (x, y, x + 1, y + 1),
            });
        }
    }
    let (x0, y0, x1, y1) = b?;
    Some(Rect::new(origin.x + x0 as f64 / scale, origin.y + y0 as f64 / scale, origin.x + x1 as f64 / scale, origin.y + y1 as f64 / scale))
}

/// Whether box `b` is the ink's box within `slack` points on every side.
fn fits(b: Rect, ink: Rect, slack: f64) -> bool {
    (b.x0 - ink.x0).abs() <= slack && (b.y0 - ink.y0).abs() <= slack && (b.x1 - ink.x1).abs() <= slack && (b.y1 - ink.y1).abs() <= slack
}

pub fn selftest(fonts: &crate::text::FontDb, ck: &mut dyn FnMut(&str, bool)) {
    let tab = crate::pennodes::check_tab();
    let ink = Paint::Solid(Rgba::hex(0x6432C8));
    // A five-pointed star: its box ends at its lower points, not at the box it was drawn in.
    let star = Node::new(9101, "Estrella", Kind::Shape(ShapeData { geom: Geom::Polygon { w: 100.0, h: 100.0, sides: 5, star: true, inner: 0.5, round: 0.0, twist: 0.0 }, fill: ink.clone(), stroke: StrokeStyle { paint: Paint::None, ..StrokeStyle::default() }, xf: Xf::translate(50.0, 50.0), frame: false }));
    let sb = star.box_page_bounds().unwrap_or_default();
    let star_ink = ink_box(&tab, fonts, &star, Point::ZERO);
    ck(&format!("Caja de selección: una estrella de 5 puntas termina en sus puntas ({:.1} × {:.1} pt)", sb.width(), sb.height()), sb.height() < 96.0 && star_ink.is_some_and(|i| fits(sb, i, 0.6)));
    // A scattered motif: its box round its copies, not as far as they could stray.
    let stars = builtin_motifs().into_iter().find(|m| m.name == "Estrellas dispersas");
    if let Some(m) = stars {
        let mut line = kurbo::BezPath::new();
        line.move_to((0.0, 0.0));
        line.curve_to((80.0, -40.0), (160.0, 40.0), (240.0, 0.0));
        let st = StrokeStyle { motif: Some(m), ..StrokeStyle::solid(Rgba::hex(0x1D1D1F), 4.0) };
        let n = Node::new(9102, "Dispersos", Kind::Shape(ShapeData { geom: Geom::Path(VPath::from_bez(&line)), fill: Paint::None, stroke: st.clone(), xf: Xf::translate(60.0, 120.0), frame: false }));
        let b = n.box_page_bounds().unwrap_or_default();
        let old = Affine::translate((60.0, 120.0)).transform_rect_bbox(crate::strokes::stroke_bounds(&line, &st));
        let seen = ink_box(&tab, fonts, &n, Point::ZERO);
        ck(&format!("Caja de selección: un motivo disperso, solo hasta sus copias ({:.0} × {:.0} pt, antes {:.0} × {:.0})", b.width(), b.height(), old.width(), old.height()), seen.is_some_and(|i| fits(b, i, 1.0)));
    }
    // An envelope pulling the box's corners out: the ellipse inside bends less than its box.
    let mut ell = Node::new(9103, "Elipse", Kind::Shape(ShapeData { geom: Geom::Ellipse { w: 120.0, h: 80.0 }, fill: ink.clone(), stroke: StrokeStyle { paint: Paint::None, ..StrokeStyle::default() }, xf: Xf::translate(100.0, 100.0), frame: false }));
    ell.vfx.envelope = Some([[-0.3, -0.3], [0.5, 0.0], [1.3, -0.3], [1.0, 0.5], [1.3, 1.3], [0.5, 1.0], [-0.3, 1.3], [0.0, 0.5]]);
    let eb = ell.box_page_bounds().unwrap_or_default();
    let e_ink = ink_box(&tab, fonts, &ell, Point::ZERO);
    ck(&format!("Caja de selección: una envolvente, alrededor del contorno deformado ({:.0} × {:.0} pt)", eb.width(), eb.height()), e_ink.is_some_and(|i| fits(eb, i, 1.0)));
    // A contour grows with its object.
    let mut sil = Node::new(9104, "Silueta", Kind::Shape(ShapeData { geom: Geom::Rect { w: 60.0, h: 40.0, r: 0.0, rc: None, ck: None }, fill: ink.clone(), stroke: StrokeStyle::default(), xf: Xf::translate(20.0, 20.0), frame: false }));
    sil.vfx.contour = Some(Contour { dir: 0, steps: 3, offset: 5.0, ..Contour::default() });
    crate::tools::resize_node(&mut sil, Affine::scale(2.0), true);
    let off = sil.vfx.contour.as_ref().map(|c| c.offset).unwrap_or(0.0);
    ck(&format!("Silueta: al doble de tamaño, sus pasos también ({off} pt)"), (off - 10.0).abs() < 1e-9);
    // Mosaico: the side tiles' inner ends meet the corner tile at any angle.
    let worst = [30.0, 45.0, 60.0, 90.0, 120.0, 150.0, -45.0, -90.0, -135.0].iter().map(|a| {
        let (gap, quad) = crate::motifkinds::corner_fit(*a);
        gap.max(quad)
    }).fold(0.0, f64::max);
    ck(&format!("Mosaico: las esquinas encajan con los laterales a cualquier ángulo (desajuste {worst:.2e})"), worst < 1e-6);
    // «Crear contornos» of a motif bent along a curve: few nodes, curves.
    let art = builtin_motifs().into_iter().find(|m| m.mode == MotifMode::Stretch);
    if let Some(m) = art {
        let mut curve = kurbo::BezPath::new();
        curve.move_to((0.0, 0.0));
        curve.curve_to((100.0, -80.0), (200.0, 80.0), (300.0, 0.0));
        let st = StrokeStyle { motif: Some(m.clone()), ..StrokeStyle::solid(Rgba::hex(0x1D1D1F), 6.0) };
        let n = Node::new(9105, "Arte", Kind::Shape(ShapeData { geom: Geom::Path(VPath::from_bez(&curve)), fill: Paint::None, stroke: st, xf: Xf::translate(10.0, 200.0), frame: false }));
        let out = crate::ops::outlined(&tab, &n, false);
        let mut most = 0usize;
        let mut curves = 0usize;
        let mut pieces = 0usize;
        if let Some(o) = &out {
            o.walk(&mut |c| {
                if let Kind::Shape(ShapeData { geom: Geom::Path(p), .. }) = &c.kind {
                    let b = p.to_bez();
                    pieces += 1;
                    most = most.max(crate::curvefit::node_count(&b));
                    curves += b.elements().iter().filter(|e| matches!(e, kurbo::PathEl::CurveTo(..))).count();
                }
            });
        }
        ck(&format!("Crear contornos de un motivo de arte: {pieces} piezas, la mayor con {most} nodos y curvas ({curves})"), pieces > 0 && most < 400 && curves > 0);
    }
}
