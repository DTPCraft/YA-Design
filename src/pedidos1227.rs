//! Self-checks of the requests of 27 December 2026: the presentation's clock with «Pausar»,
//! «Crear contornos» of a Silueta (its steps Bézier curves, also on a bent shape or text), guides
//! snapping to where they touch a path and where two cross (and showing the point), a pixel layer
//! cropped into a clipping mask, an object inside a clipping mask told apart (⌘ drags it inside),
//! a click in a column of a frame of two finding that column's line, a group of one colour showing
//! it in Color, and the Cuentagotas taking an object's colour exactly.

use crate::app::DocTab;
use crate::model::*;
use crate::text::FontDb;
use kurbo::{BezPath, Point, Rect};

fn lay(tab: &mut DocTab, fonts: &FontDb) {
    tab.touch();
    tab.relayout(fonts);
}

fn shape(tab: &mut DocTab, name: &str, geom: Geom, fill: Paint, stroke: StrokeStyle, x: f64, y: f64) -> Node {
    let id = tab.doc.new_id();
    Node::new(id, name, Kind::Shape(ShapeData { geom, fill, stroke, xf: Xf::translate(x, y), frame: false }))
}

/// How many straight and curved pieces a path has.
fn pieces(p: &BezPath) -> (usize, usize) {
    let lines = p.elements().iter().filter(|e| matches!(e, kurbo::PathEl::LineTo(_))).count();
    let curves = p.elements().iter().filter(|e| matches!(e, kurbo::PathEl::CurveTo(..) | kurbo::PathEl::QuadTo(..))).count();
    (lines, curves)
}

/// The steps «Crear contornos» makes of a Silueta (the paths named «Paso …» in its group).
fn steps_made(m: &Node) -> Vec<BezPath> {
    m.children
        .iter()
        .filter(|c| c.name.starts_with("Paso"))
        .filter_map(|c| match &c.kind {
            Kind::Shape(ShapeData { geom: Geom::Path(p), .. }) => Some(p.to_bez()),
            _ => None,
        })
        .collect()
}

pub fn selftest_checks(fonts: &FontDb) -> Vec<(String, bool)> {
    let mut out = vec![];
    // The presentation's clock: «Pausar» holds it, «Continuar» goes on from there, «Reiniciar
    // reloj» sets it to zero; the time of day for the Controls.
    {
        let mut m = crate::deckmore::ShowMore { t0: 10.0, ..Default::default() };
        let running = m.elapsed(15.0);
        m.toggle_pause(15.0);
        let held = m.elapsed(30.0);
        m.toggle_pause(30.0);
        let again = m.elapsed(32.0);
        m.reset_clock(40.0);
        let zero = m.elapsed(41.0);
        let (h, mi) = crate::deckmore::local_time();
        let ok = (running - 5.0).abs() < 1e-9 && (held - 5.0).abs() < 1e-9 && (again - 7.0).abs() < 1e-9 && (zero - 1.0).abs() < 1e-9 && h < 24 && mi < 60 && m.focus;
        out.push((format!("Presentar: el reloj se detiene con Pausar ({held:.0} s), sigue con Continuar ({again:.0} s) y vuelve a cero; hora {h:02}:{mi:02}; la ventana de la presentación sale al frente"), ok));
    }
    // «Crear contornos» of a Silueta: its steps Bézier curves, not straight pieces drawing a
    // curve — round an ellipse, a rectangle bent by «Arco» and a text bent by «Arco inferior».
    {
        let mut tab = crate::pennodes::check_tab();
        let contour = Contour { dir: 0, steps: 3, offset: 8.0, corners: 1, ..Default::default() };
        let red = Paint::Solid(Rgba::hex(0xFF3B30));
        let mut ell = shape(&mut tab, "Elipse", Geom::Ellipse { w: 160.0, h: 100.0 }, red.clone(), StrokeStyle::default(), 80.0, 60.0);
        ell.vfx.contour = Some(contour.clone());
        let mut rect = shape(&mut tab, "Rectángulo", Geom::Rect { w: 200.0, h: 90.0, r: 0.0, rc: None, ck: None }, red, StrokeStyle::default(), 80.0, 60.0);
        rect.vfx.contour = Some(contour.clone());
        rect.vfx.warp = Some(Warp { kind: WarpKind::Arc, bend: 0.5, ..Default::default() });
        let count = |tab: &DocTab, n: &Node| -> (usize, usize, usize) {
            let st = crate::ops::outlined(tab, n, false).map(|m| steps_made(&m)).unwrap_or_default();
            let (l, c) = st.iter().map(pieces).fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
            (st.len(), l, c)
        };
        let (ne, le, ce) = count(&tab, &ell);
        let (nr, lr, cr) = count(&tab, &rect);
        // The bent rectangle's straight pieces are its sides (long), never short ones along its
        // curves (as when the steps came from its flattened drawing).
        let shortest = crate::ops::outlined(&tab, &rect, false).map(|m| steps_made(&m)).unwrap_or_default().iter().flat_map(|p| p.segments().filter_map(|s| if let kurbo::PathSeg::Line(l) = s { Some(l.p0.distance(l.p1)) } else { None }).collect::<Vec<f64>>()).fold(f64::INFINITY, f64::min);
        // The text, its letters bent.
        let cf = CharFmt { family: crate::text::DEFAULT_FAMILY.into(), style: "Bold".into(), size: 60.0, color: Rgba::BLACK, ..CharFmt::default() };
        let (mut text, _) = crate::sample::text_node(&mut tab.doc, "Texto", 30.0, 160.0, 340.0, 120.0, vec![Para::new("Arco", "[Párrafo básico]", cf, ParaFmt::default())], 1);
        if let Kind::Text(t) = &mut text.kind {
            t.kind = TextKind::Artistic;
        }
        text.vfx.contour = Some(contour);
        text.vfx.warp = Some(Warp { kind: WarpKind::ArcLower, bend: 0.5, ..Default::default() });
        let tid = text.id;
        tab.insert(0, text);
        lay(&mut tab, fonts);
        let (nt, lt, ct) = tab.doc.get(tid).cloned().map(|n| count(&tab, &n)).unwrap_or((0, 0, 0));
        let ok = ne == 3 && le == 0 && ce >= 3 && nr == 3 && lr <= 3 * 4 && cr > 3 * 4 && shortest > 20.0 && nt == 3 && ct > 0 && (lt as f64) <= 0.2 * (lt + ct) as f64;
        out.push((format!("crear contornos de una silueta: pasos con curvas Bézier (elipse {ce} curvas y {le} rectas; rectángulo con «Arco» {cr} curvas y {lr} rectas, la más corta de {shortest:.0} pt; texto con «Arco inferior» {ct} curvas y {lt} rectas)"), ok));
    }
    // Guides snapping where they touch a path and where two cross, the point shown.
    {
        let mut tab = crate::pennodes::check_tab();
        let mut arch = BezPath::new();
        arch.move_to((100.0, 200.0));
        arch.curve_to((150.0, 120.0), (250.0, 120.0), (300.0, 200.0));
        let mut a = BezPath::new();
        a.move_to((260.0, 60.0));
        a.line_to((340.0, 140.0));
        let mut b = BezPath::new();
        b.move_to((260.0, 140.0));
        b.line_to((340.0, 60.0));
        let line = StrokeStyle::solid(Rgba::BLACK, 1.0);
        for (name, p) in [("Arco", arch), ("Línea", a), ("Línea", b)] {
            let n = shape(&mut tab, name, Geom::Path(VPath::from_bez(&p)), Paint::None, line.clone(), 0.0, 0.0);
            tab.insert(0, n);
        }
        let mut o = crate::snapping::SnapOpts::none();
        o.paths = true;
        o.crossings = true;
        let t = crate::snapping::snap_targets(&tab, 0, &[], &o, false);
        let touch = t.snap_axis(false, 141.5, 4.0, f64::INFINITY, 200.0);
        let cross = t.snap_axis(false, 101.5, 4.0, f64::INFINITY, 300.0);
        let cross_v = t.snap_axis(true, 298.8, 4.0, f64::INFINITY, 100.0);
        let near = |q: Option<Point>, x: f64, y: f64| q.is_some_and(|q| (q.x - x).abs() < 1e-3 && (q.y - y).abs() < 1e-3);
        let ok = touch.is_some_and(|(v, k, q)| (v - 140.0).abs() < 1e-6 && k == crate::snapping::SnapKind::Path && near(q, 200.0, 140.0))
            && cross.is_some_and(|(v, k, q)| (v - 100.0).abs() < 1e-6 && k == crate::snapping::SnapKind::Crossing && near(q, 300.0, 100.0))
            && cross_v.is_some_and(|(v, k, _)| (v - 300.0).abs() < 1e-6 && k == crate::snapping::SnapKind::Crossing);
        let name = |h: &Option<(f64, crate::snapping::SnapKind, Option<Point>)>| h.map(|(v, k, _)| format!("{v:.1} «{}»", k.name())).unwrap_or_else(|| "nada".into());
        out.push((format!("las guías se ajustan donde tocan un trazado ({}) y donde se cruzan dos ({}), y señalan el punto", name(&touch), name(&cross)), ok));
    }
    // Pixel's «Recortar» on a layer: the layer inside a clipping mask where it was; the Lienzo as
    // it was. What's inside a clipping mask is told apart (⌘ drags it inside).
    {
        let mut tab = crate::pennodes::check_tab();
        let below = shape(&mut tab, "Debajo", Geom::Rect { w: 50.0, h: 50.0, r: 0.0, rc: None, ck: None }, Paint::Solid(Rgba::BLACK), StrokeStyle::default(), 10.0, 10.0);
        let layer = shape(&mut tab, "Capa", Geom::Rect { w: 300.0, h: 200.0, r: 0.0, rc: None, ck: None }, Paint::Solid(Rgba::hex(0x34C759)), StrokeStyle::default(), 20.0, 20.0);
        let above = shape(&mut tab, "Encima", Geom::Rect { w: 50.0, h: 50.0, r: 0.0, rc: None, ck: None }, Paint::Solid(Rgba::BLACK), StrokeStyle::default(), 30.0, 30.0);
        let lid = layer.id;
        for n in [below, layer, above] {
            tab.insert(0, n);
        }
        let size = tab.doc.pages[0].w;
        let at = tab.doc.find(lid).map(|p| p.idx.clone());
        let r = Rect::new(60.0, 50.0, 200.0, 150.0);
        let made = crate::cutting::clip_layers(&mut tab, &[lid], r);
        let mask = made.first().and_then(|m| tab.doc.get(*m)).cloned();
        let placed = made.first().and_then(|m| tab.doc.find(*m)).map(|p| p.idx) == at;
        let holds = mask.as_ref().is_some_and(|m| matches!(&m.kind, Kind::Shape(s) if s.frame) && m.name == "Máscara de recorte" && m.children.iter().any(|c| c.id == lid) && m.page_bounds().is_some_and(|b| (b.x0 - 60.0).abs() < 1e-6 && (b.x1 - 200.0).abs() < 1e-6));
        let inside = crate::interact::in_clip_mask(&tab, lid) && !made.first().is_some_and(|m| crate::interact::in_clip_mask(&tab, *m));
        out.push((format!("Pixel: «Recortar» con una capa elegida la mete en una máscara de recorte en su sitio ({placed}, {holds}), el Lienzo igual ({}); lo de dentro de una máscara se arrastra con ⌘ ({inside})", tab.doc.pages[0].w == size), placed && holds && inside && tab.doc.pages[0].w == size));
    }
    // A frame of two columns: a click near the right of the first column finds that column's
    // line, not the second column's level with it.
    {
        let mut tab = crate::pennodes::check_tab();
        let words = "Un texto con bastantes palabras para llenar las dos columnas de la caja de texto y ver que al elegir texto en una columna solo se elige el de esa columna, aunque la otra tenga líneas a la misma altura.";
        let cf = CharFmt { family: crate::text::DEFAULT_FAMILY.into(), style: "Regular".into(), size: 11.0, color: Rgba::BLACK, ..CharFmt::default() };
        let paras: Vec<Para> = [words, words, words].iter().map(|s| Para::new(s, "[Párrafo básico]", cf.clone(), ParaFmt::default())).collect();
        let (frame, sid) = crate::sample::text_node(&mut tab.doc, "Columnas", 20.0, 20.0, 360.0, 150.0, paras, 2);
        let fid = frame.id;
        tab.insert(0, frame);
        lay(&mut tab, fonts);
        let res = tab.layouts.get(&sid).and_then(|l| {
            let f = l.frame(fid)?;
            let cols = crate::compose::columns_of(&f.lines);
            let (c1, c2) = (cols.first()?, cols.get(1)?);
            let second = f.lines.get(c2.0.start)?;
            let p = Point::new(c1.2 - 2.0, (second.top + second.bottom) / 2.0);
            let want = f.lines[c1.0.clone()].iter().find(|x| x.top <= p.y && p.y <= x.bottom)?;
            let got = l.hit(fid, p)?;
            Some((cols.len(), got.0 == want.para && got.1 >= want.start && got.1 <= want.end))
        });
        out.push((format!("texto en dos columnas: un clic a la derecha de la primera elige su línea, no la de la segunda columna ({res:?})"), res.is_some_and(|(n, ok)| n == 2 && ok)));
    }
    // Color with a group of one colour chosen: that colour (and its line's).
    {
        let mut tab = crate::pennodes::check_tab();
        let red = Rgba::hex(0xD70015);
        let blue = Rgba::hex(0x0A84FF);
        let kids: Vec<Node> = (0..3).map(|i| shape(&mut tab, "Cuadro", Geom::Rect { w: 30.0, h: 30.0, r: 0.0, rc: None, ck: None }, Paint::Solid(red), StrokeStyle::solid(blue, 2.0), 20.0 + 40.0 * i as f64, 20.0)).collect();
        let gid = tab.doc.new_id();
        let mut g = Node::new(gid, "Grupo", Kind::Group);
        g.children = kids;
        tab.insert(0, g);
        tab.sel = vec![gid];
        let got = crate::studio::uniform_colors(&tab);
        out.push((format!("Color con un grupo de un solo color elegido: su relleno y su línea ({})", got == Some((Some(red), Some(blue)))), got == Some((Some(red), Some(blue)))));
    }
    // Colour profiles without «.icc» (as printers leave them in macOS's ColorSync folders) are
    // listed from ColorSync's folders; the system's own are there on a Mac.
    {
        let dir = std::env::temp_dir().join("yad-perfiles-prueba");
        let _ = std::fs::create_dir_all(&dir);
        let file = dir.join("Perfil sin extension");
        let written = crate::icc::bytes("Display P3").is_some_and(|b| std::fs::write(&file, b).is_ok());
        let found = crate::icc::scan_dir(&dir, true);
        let named_only = crate::icc::scan_dir(&dir, false);
        let _ = std::fs::remove_file(&file);
        let _ = std::fs::remove_dir(&dir);
        let mac_ok = !cfg!(target_os = "macos") || !std::path::Path::new("/System/Library/ColorSync/Profiles/Generic CMYK Profile.icc").exists() || crate::icc::cmyk().iter().any(|p| p.path.starts_with("/System/Library/ColorSync"));
        out.push((format!("perfiles ICC: uno sin «.icc» en las carpetas de ColorSync se lista ({}), en otras no ({}); los del sistema en Mac ({mac_ok}); {} instalados", found.len(), named_only.len(), crate::icc::installed().len()), written && found.len() == 1 && found[0].space == crate::icc::Space::Rgb && named_only.is_empty() && mac_ok));
    }
    // The Cuentagotas: an object's colour exactly as given (its fill inside, its line on it, a
    // letter's), not the drawn pixel's.
    {
        let mut tab = crate::pennodes::check_tab();
        let fill = Rgba { r: 0.3, g: 0.6, b: 0.123, a: 1.0 };
        let line = Rgba { r: 0.111, g: 0.222, b: 0.777, a: 1.0 };
        let r = shape(&mut tab, "Rectángulo", Geom::Rect { w: 100.0, h: 80.0, r: 0.0, rc: None, ck: None }, Paint::Solid(fill), StrokeStyle::solid(line, 6.0), 50.0, 50.0);
        tab.insert(0, r);
        let ink = Rgba { r: 0.81, g: 0.27, b: 0.333, a: 1.0 };
        let cf = CharFmt { family: crate::text::DEFAULT_FAMILY.into(), style: "Bold".into(), size: 40.0, color: ink, ..CharFmt::default() };
        let (mut t, _) = crate::sample::text_node(&mut tab.doc, "Texto", 200.0, 50.0, 180.0, 80.0, vec![Para::new("Mm", "[Párrafo básico]", cf, ParaFmt::default())], 1);
        if let Kind::Text(td) = &mut t.kind {
            td.kind = TextKind::Artistic;
        }
        tab.insert(0, t);
        lay(&mut tab, fonts);
        let inside = crate::interact::object_color_at(&tab, 0, Point::new(100.0, 90.0));
        let on_line = crate::interact::object_color_at(&tab, 0, Point::new(51.0, 90.0));
        let letter = tab.doc.pages[0].layers.iter().flat_map(|l| l.children.iter()).find(|n| n.name == "Texto").and_then(|n| match &n.kind {
            Kind::Text(td) => tab.layouts.get(&td.story).and_then(|l| l.frame(n.id)).and_then(|f| f.glyphs.first()).map(|g| td.xf.a() * Point::new(g.x + g.size * 0.25, g.y - g.size * 0.3)),
            _ => None,
        });
        let letter_c = letter.and_then(|p| crate::interact::object_color_at(&tab, 0, p));
        let ok = inside == Some(fill) && on_line == Some(line) && letter_c == Some(ink);
        out.push((format!("Cuentagotas: el color exacto del objeto (relleno {}, línea {}, letra {})", inside == Some(fill), on_line == Some(line), letter_c == Some(ink)), ok));
    }
    out
}
