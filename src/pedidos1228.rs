//! Checks of the requests of 28 December 2026 (`--selftest`): a chart's data in order of a
//! series' values (ascending and descending, every category's own settings along), and its data
//! taken from a CSV file's text; «Crear contornos» in two steps (a figure becomes a path keeping
//! its line; a path's line becomes outlines); Stitch's sewing order with less travel; guides that
//! snap to where guides cross; «Colocar» of a YA! Design document.

use crate::chart::{Chart, ChartKind, Series};
use crate::model::*;
use kurbo::Point;
use std::sync::Arc;

/// Whether any object in `n` (itself or inside) still has a line with a motif or several lines.
fn has_live_line(n: &Node) -> bool {
    let mut any = false;
    n.walk(&mut |m| {
        if let Kind::Shape(s) = &m.kind {
            any |= s.stroke.visible() && (s.stroke.motif.is_some() || !s.stroke.lines.is_empty());
        }
    });
    any
}

/// «Crear contornos» twice on a rectangle with a motif along its line, and on a path of several
/// lines.
fn outline_checks(out: &mut Vec<(String, bool)>) {
    let tab = crate::pennodes::check_tab();
    let black = Rgba::BLACK;
    let red = Rgba::hex(0xD62828);
    let blue = Rgba::hex(0x1E6FD9);
    let motif = Motif { name: "Hojas".into(), shapes: vec![crate::model_ext::leaf_shape()], w: 2.0, h: 1.0, mode: MotifMode::Repeat, size: 3.0, spacing: 0.15, rotate: true, keep_line: true, ..Default::default() };
    let rect = Node::new(9001, "Rectángulo", Kind::Shape(ShapeData { geom: Geom::Rect { w: 200.0, h: 100.0, r: 0.0, rc: None, ck: None }, fill: Paint::Solid(red), stroke: StrokeStyle { motif: Some(motif), ..StrokeStyle::solid(black, 4.0) }, xf: Xf::translate(50.0, 50.0), frame: false }));
    let first = crate::ops::outlined(&tab, &rect, false);
    let step1 = first.as_ref().is_some_and(|m| m.id == rect.id && matches!(&m.kind, Kind::Shape(s) if matches!(s.geom, Geom::Path(_)) && s.stroke.motif.is_some() && s.fill == Paint::Solid(red)));
    let second = first.as_ref().and_then(|m| crate::ops::outlined(&tab, m, false));
    let (kids, fill_kept, line_filled, parts) = match second.as_ref() {
        Some(g) if matches!(g.kind, Kind::Group) => {
            let fill_kept = g.children.first().is_some_and(|f| matches!(&f.kind, Kind::Shape(s) if s.fill == Paint::Solid(red) && !s.stroke.visible()));
            let line_filled = g.children.iter().any(|c| c.name == "Línea" && matches!(&c.kind, Kind::Shape(s) if s.fill == Paint::Solid(black) && !s.stroke.visible()));
            let parts = g.children.iter().filter(|c| c.name == "Motivo").count();
            (g.children.len(), fill_kept, line_filled, parts)
        }
        _ => (0, false, false, 0),
    };
    let none_left = second.as_ref().is_some_and(|g| !has_live_line(g));
    out.push((
        format!("crear contornos: una figura con motivo pasa a trazado con su motivo ({step1}); otra vez, su relleno aparte ({fill_kept}), la línea rellena ({line_filled}) y {parts} piezas del motivo como objetos, sin líneas vivas ({none_left}; {kids} objetos)"),
        step1 && fill_kept && line_filled && parts >= 4 && none_left,
    ));
    // A closed path of two lines (black, then blue inside it).
    let mut sq = kurbo::BezPath::new();
    sq.move_to((0.0, 0.0));
    sq.line_to((120.0, 0.0));
    sq.line_to((120.0, 80.0));
    sq.line_to((0.0, 80.0));
    sq.close_path();
    let lines = StrokeStyle { lines: vec![StrokeLine { color: blue, width: 3.0, dash: vec![], gap: 2.0 }], ..StrokeStyle::solid(black, 3.0) };
    let path = Node::new(9002, "Varias", Kind::Shape(ShapeData { geom: Geom::Path(VPath::from_bez(&sq)), fill: Paint::None, stroke: lines, xf: Xf::translate(20.0, 20.0), frame: false }));
    let res = crate::ops::outlined(&tab, &path, false);
    let paints: Vec<Paint> = res.as_ref().map(|g| g.children.iter().filter_map(|c| if let Kind::Shape(s) = &c.kind { Some(s.fill.clone()) } else { None }).collect()).unwrap_or_default();
    let two = paints.len() == 2 && paints.contains(&Paint::Solid(black)) && paints.contains(&Paint::Solid(blue)) && res.as_ref().is_some_and(|g| !has_live_line(g));
    out.push((format!("crear contornos de un trazado de varias líneas: cada línea, un contorno en su color ({} piezas)", paints.len()), two));
}

/// Stitch: an object's lines sewn nearest first; a loop entered where the needle is, its stitches
/// the same; the next object entered near where the last ended.
fn stitch_checks(out: &mut Vec<(String, bool)>) {
    use crate::stitch::{Block, StitchKind, StitchSpec, MM};
    // Three lines: from the first, the near one before the far one (turned round to start near).
    let line = |a: (f64, f64), b: (f64, f64)| (vec![Point::new(a.0, a.1), Point::new(b.0, b.1)], false);
    let subs = vec![line((0.0, 0.0), (10.0, 0.0)), line((200.0, 0.0), (210.0, 0.0)), line((30.0, 0.0), (12.0, 0.0))];
    let ordered = crate::stitchmore::near_order(&subs, true);
    let near_first = ordered.len() == 3 && ordered[1].0.first() == Some(&Point::new(12.0, 0.0)) && ordered[2].0.first() == Some(&Point::new(200.0, 0.0));
    // A running stitch round a circle (locks at both ends), entered on its far side.
    let doc = crate::sample::new_document(&crate::sample::NewDoc { title: "Puntadas".into(), kind: DocKind::Vector, w: 400.0, h: 300.0, pages: 1, facing: false, margins: 0.0, columns: 1, gutter: 0.0, bleed: 0.0, dpi: 72.0, unit: Unit::Mm, color: ColorMode::Rgb, profile: None, transparent: false });
    let layouts = std::collections::HashMap::new();
    let ring = |id: u64, x: f64| {
        let mut n = Node::new(id, "Aro", Kind::Shape(ShapeData { geom: Geom::Ellipse { w: 30.0 * MM, h: 30.0 * MM }, fill: Paint::None, stroke: StrokeStyle::solid(Rgba::BLACK, 1.0), xf: Xf::translate(x, 20.0), frame: false }));
        n.stitch = Some(Box::new(StitchSpec { kind: StitchKind::Run, ..StitchSpec::default() }));
        crate::stitch::node_blocks(&n, &doc, &layouts)
    };
    let a = ring(1, 20.0);
    let b = ring(2, 20.0 + 45.0 * MM);
    let loop_ok = a.len() == 1 && crate::stitchmore::loop_core(&a[0]).is_some();
    // (It starts on its right: entered on its left.)
    let far = Point::new(20.0, 20.0 + 15.0 * MM);
    let entered = crate::stitchmore::enter_loop(&a[0], far);
    let same_stitches = entered.as_ref().is_some_and(|e| e.stitches() == a[0].stitches() && crate::stitchmore::loop_core(e).is_some());
    let starts_near = entered.as_ref().and_then(|e| crate::stitchmore::loop_core(e).map(|(s, ..)| e.pts[s].0.distance(far))).is_some_and(|d| d < 3.0 * MM);
    // Two rings side by side: the second entered near where the first ended.
    let page: Vec<(u64, Arc<Vec<Block>>)> = vec![(1, Arc::new(a.clone())), (2, Arc::new(b.clone()))];
    let travel = |p: &[(u64, Arc<Vec<Block>>)]| p[0].1[0].pts.last().zip(p[1].1[0].pts.first()).map(|(x, y)| x.0.distance(y.0)).unwrap_or(f64::MAX);
    let before = travel(&page);
    let after = travel(&crate::stitchmore::with_entries(&page, &[(0, 0), (1, 0)]));
    out.push((
        format!("bordado: piezas de un objeto, la más cercana primero ({near_first}); un aro se empieza por cualquier punto con las mismas puntadas ({loop_ok}, {same_stitches}, cerca {starts_near}); el siguiente objeto empieza cerca de donde acabó el anterior ({:.1} → {:.1} mm)", before / MM, after / MM),
        near_first && loop_ok && same_stitches && starts_near && after < before * 0.5,
    ));
}

/// Guides snap to where other guides cross: a horizontal one, an inclined one and a vertical one
/// cross in three places on the Lienzo.
fn guide_checks(out: &mut Vec<(String, bool)>) {
    let mut tab = crate::pennodes::check_tab();
    tab.doc.pages[0].guides = vec![Guide::new(false, 100.0), Guide::through(Point::new(150.0, 100.0), 30.0), Guide::new(true, 300.0)];
    let cr = crate::guides::guide_crossings(&tab, 0, None);
    let near = crate::guides::crossing_for_straight(&cr, true, 151.5, 90.0, 3.0);
    let skip = crate::guides::guide_crossings(&tab, 0, Some(1)).len();
    let hit = near.map(|x| crate::guides::crossing_hit(x, Some((true, x.x))));
    let named = hit.as_ref().and_then(|h| h.label()).unwrap_or_default();
    let ok = cr.len() == 3 && near.is_some_and(|x| x.distance(Point::new(150.0, 100.0)) < 1e-6) && skip == 1 && named == "Intersección · Guía";
    out.push((format!("guías: se ajustan a los cruces de otras guías ({} cruces, sin la que se mueve {skip}; señalado «{named}»)", cr.len()), ok));
}

/// «Colocar» a YA! Design document: its first Lienzo's objects, one group, its name the file's.
fn place_checks(out: &mut Vec<(String, bool)>) {
    let mut src = crate::sample::new_document(&crate::sample::NewDoc { title: "Fuente".into(), kind: DocKind::Vector, w: 300.0, h: 200.0, pages: 2, facing: false, margins: 0.0, columns: 1, gutter: 0.0, bleed: 0.0, dpi: 72.0, unit: Unit::Pt, color: ColorMode::Rgb, profile: None, transparent: false });
    for (i, x) in [20.0, 140.0].into_iter().enumerate() {
        let id = src.new_id();
        let n = Node::new(id, &format!("Forma {}", i + 1), Kind::Shape(ShapeData { geom: Geom::Rect { w: 60.0, h: 40.0, r: 0.0, rc: None, ck: None }, fill: Paint::Solid(Rgba::hex(0x2A9D8F)), stroke: StrokeStyle::default(), xf: Xf::translate(x, 50.0), frame: false }));
        if let Some(l) = src.pages[0].layers.first_mut() {
            l.children.push(n);
        }
    }
    let read = crate::fileio::document_bytes(&src).and_then(|b| crate::fileio::document_from_bytes(&b));
    let mut tab = crate::pennodes::check_tab();
    let before = tab.doc.pages[0].layers.iter().map(|l| l.children.len()).sum::<usize>();
    let placed = read.as_ref().ok().and_then(|d| crate::ops2::place_document_into(&mut tab, d, 0, None, "Fuente"));
    let group = tab.doc.pages[0].layers.iter().flat_map(|l| l.children.iter()).find(|n| n.name == "Fuente");
    let kids = group.map(|g| g.children.len()).unwrap_or(0);
    let centred = group.and_then(|g| g.box_page_bounds()).is_some_and(|b| (b.center().x - 200.0).abs() < 1.0 && (b.center().y - 150.0).abs() < 1.0);
    let after = tab.doc.pages[0].layers.iter().map(|l| l.children.len()).sum::<usize>();
    out.push((format!("colocar un documento de YA! Design: su Lienzo {:?} como un grupo de {kids} objetos, en el centro ({centred})", placed.map(|p| p + 1)), placed == Some(0) && kids == 2 && centred && after == before + 1));
}

/// The checks, each with what it saw.
pub fn selftest_checks() -> Vec<(String, bool)> {
    let mut out = vec![];
    {
        let mut c = Chart::new(ChartKind::Column);
        c.categories = vec!["A".into(), "B".into(), "C".into()];
        c.series = vec![Series::new("Uno", &[3.0, 1.0, 2.0]), Series::new("Dos", &[30.0, 10.0, 20.0])];
        c.pulled = vec![true, false, false];
        c.sort_rows(0, true);
        let up = (c.categories.clone(), c.series[0].values.clone(), c.series[1].values.clone(), c.pulled.clone());
        c.sort_rows(0, false);
        let down = c.categories.clone();
        let ok_up = up.0 == ["B", "C", "A"] && up.1 == [Some(1.0), Some(2.0), Some(3.0)] && up.2 == [Some(10.0), Some(20.0), Some(30.0)] && up.3 == [false, false, true];
        let ok_down = down == ["A", "C", "B"];
        out.push((format!("gráfico: orden ascendente {:?} y descendente {:?}, con sus otras series y sus sectores separados", up.0, down), ok_up && ok_down));
    }
    {
        let mut c = Chart::new(ChartKind::Column);
        let text = crate::chartplus::csv_text("\u{feff}Mes;Ventas;Gastos\nEne;10;4\nFeb;20,5;6\n".as_bytes());
        let ok = c.from_table(&text);
        let read = (c.categories.clone(), c.series.iter().map(|s| s.name.clone()).collect::<Vec<_>>(), c.series.first().map(|s| s.values.clone()).unwrap_or_default());
        let good = ok && read.0 == ["Ene", "Feb"] && read.1 == ["Ventas", "Gastos"] && read.2 == [Some(10.0), Some(20.5)];
        out.push((format!("gráfico: datos de un archivo CSV (con marca de inicio, punto y coma y coma decimal): {:?}", read), good));
    }
    outline_checks(&mut out);
    stitch_checks(&mut out);
    guide_checks(&mut out);
    place_checks(&mut out);
    out
}
