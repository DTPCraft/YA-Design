//! Checks and captures of the polish: an extrusion seen through the holes of what's extruded (a
//! combined object's gaps, the counters of letters such as D, e, o, 8 or %) on the Lienzo, in
//! PDF, in SVG and as outlines; and Board's markers round a chosen table.
//!
//! Self test (`--selftest`): `selftest_checks`.
//! Captures, with `YADESIGN_TEST=tool:selección` (no scripted clicks) and `YADESIGN_PULIDO`:
//! - `extruir` (`--studio draw`): a ring and a rectangle with two holes (combined objects) and
//!   «Dédalo 80 %» extruded behind, in front and with a bevel at several angles; the page is
//!   written as PDF and SVG beside the capture. `,contornos`: everything turned into outlines
//!   («Crear contornos»). `,zoomtexto` / `,zoomanillo` / `,zoomdelante` / `,zoomanillodelante` /
//!   `,zoomrecto` / `,zoombisel`: that object seen closer.
//! With `YADESIGN_TEST=tool:celdas` (`--studio board`) and `YADESIGN_PULIDO=tabla,…`: Board's
//! sample with cells chosen (as `YADESIGN_TABLE` asks: `dark`, `col`, `merge`…), and
//! `zoom<z>` (that zoom round the table's corner), `fila` (row 4 chosen whole), `sobrecol`,
//! `sobrefila`, `sobreesquina`, `sobrefilas`, `sobrecolumnas`, `sobretirador`, `sobrelinea`,
//! `sobremas`, `sobremasfila` (the pointer resting there; the last two on a «+»), `menu` (a
//! column's menu open), `girar` (the table turned a little), `arrastrar` (the chosen cells' last
//! handle held down over another cell) and `probar` (scripted pointer work on the table with
//! real events: ten steps, each printed ✓ or ✗).

use crate::app::{App, DocTab, Persona};
use crate::model::*;
use eframe::egui;
use kurbo::{Affine, BezPath, Point, Shape as _};

fn new_doc(w: f64, h: f64) -> Document {
    crate::sample::new_document(&crate::sample::NewDoc { title: "Extrusión".into(), kind: DocKind::Vector, w, h, pages: 1, facing: false, margins: 0.0, columns: 1, gutter: 0.0, bleed: 0.0, dpi: 72.0, unit: Unit::Mm, color: ColorMode::Rgb, profile: None, transparent: false })
}

/// A ring: two circles about `c` combined (both drawn the same way round; the even-odd fill
/// leaves the inner one empty).
fn ring(c: Point, outer: f64, inner: f64) -> BezPath {
    let mut b = kurbo::Circle::new(c, outer).to_path(0.05);
    b.extend(kurbo::Circle::new(c, inner).to_path(0.05));
    b
}

/// A rectangle with two holes combined into it: a square one and a round one.
fn holed_rect(x: f64, y: f64, w: f64, h: f64) -> BezPath {
    let mut b = kurbo::Rect::new(x, y, x + w, y + h).to_path(0.1);
    b.extend(kurbo::Rect::new(x + w * 0.1, y + h * 0.25, x + w * 0.42, y + h * 0.75).to_path(0.1));
    b.extend(kurbo::Circle::new((x + w * 0.72, y + h * 0.5), h * 0.27).to_path(0.05));
    b
}

fn path_node(id: u64, name: &str, path: &BezPath, fill: Rgba, e: Extrude) -> Node {
    let mut n = Node::new(id, name, Kind::Shape(ShapeData { geom: Geom::Path(VPath::from_bez(path)), fill: Paint::Solid(fill), stroke: StrokeStyle::default(), xf: Xf::default(), frame: false }));
    n.vfx.extrude = Some(e);
    n
}

/// Artistic text in the default family's bold.
fn art_text(doc: &mut Document, name: &str, words: &str, at: (f64, f64), size: f64, colour: Rgba) -> Node {
    let cf = CharFmt { family: crate::text::DEFAULT_FAMILY.into(), style: "Bold".into(), size, color: colour, ..CharFmt::default() };
    let w = size * 0.8 * words.chars().count() as f64;
    let (mut n, _) = crate::sample::text_node(doc, name, at.0, at.1, w, size * 1.3, vec![Para::new(words, "[Párrafo básico]", cf, ParaFmt::default())], 1);
    if let Kind::Text(t) = &mut n.kind {
        t.kind = TextKind::Artistic;
    }
    n
}

fn put(doc: &mut Document, n: Node) -> u64 {
    let id = n.id;
    if let Some(l) = doc.pages[0].layers.first_mut() {
        l.children.push(n);
    }
    id
}

fn render(tab: &DocTab, fonts: &crate::text::FontDb, scale: f64) -> Option<tiny_skia::Pixmap> {
    let ctx = crate::render::Ctx { doc: &tab.doc, fonts, layouts: &tab.layouts, outline: false, draft: false, page_number: std::cell::Cell::new(None), grid: None, stitches: false };
    crate::render::render_page_image(&ctx, &tab.doc.pages[0], scale, false)
}

fn rgb_at(pm: &tiny_skia::Pixmap, p: Point, scale: f64) -> [u8; 3] {
    pm.pixel((p.x * scale) as u32, (p.y * scale) as u32).map(|c| c.demultiply()).map(|c| [c.red(), c.green(), c.blue()]).unwrap_or([0; 3])
}

fn red(c: [u8; 3]) -> bool {
    c[0] > 190 && c[1] < 90 && c[2] < 90
}

/// Whether a point is inside a polygon (crossings).
fn inside(poly: &[Point], p: Point) -> bool {
    let n = poly.len();
    let mut odd = false;
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        if (a.y > p.y) != (b.y > p.y) && p.x < a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x) {
            odd = !odd;
        }
    }
    odd
}

/// Every stream of a PDF (deflated ones inflated), as text.
fn pdf_streams(pdf: &[u8]) -> String {
    let mut out = String::new();
    let mut from = 0;
    while let Some(at) = pdf[from..].windows(10).position(|w| w == b">>\nstream\n").map(|p| p + from + 3) {
        let head = pdf[..at].windows(4).rposition(|w| w == b"obj\n").map(|p| p + 4).unwrap_or(0);
        let dict = String::from_utf8_lossy(&pdf[head..at]).to_string();
        let len: usize = dict.rsplit("/Length ").next().and_then(|s| s.split_whitespace().next()).and_then(|s| s.parse().ok()).unwrap_or(0);
        let data = &pdf[(at + 7).min(pdf.len())..(at + 7 + len).min(pdf.len())];
        let body = if dict.contains("/FlateDecode") { miniz_oxide::inflate::decompress_to_vec_zlib(data).unwrap_or_default() } else { data.to_vec() };
        if !dict.contains("/Subtype /Image") {
            out.push_str(&String::from_utf8_lossy(&body));
            out.push('\n');
        }
        from = at + 7 + len;
    }
    out
}

/// How far two objects drawn alone look apart: the mean difference of their pixels (0..255)
/// where either one shows.
fn look_apart(tab: &DocTab, fonts: &crate::text::FontDb, a: &Node, b: &Node) -> f64 {
    let ctx = crate::render::Ctx { doc: &tab.doc, fonts, layouts: &tab.layouts, outline: false, draft: false, page_number: std::cell::Cell::new(None), grid: None, stitches: false };
    let (w, h) = ((tab.doc.pages[0].w * 2.0) as u32, (tab.doc.pages[0].h * 2.0) as u32);
    let (Some(mut pa), Some(mut pb)) = (tiny_skia::Pixmap::new(w, h), tiny_skia::Pixmap::new(w, h)) else { return 255.0 };
    crate::render::render_node(&ctx, a, &mut pa, Affine::scale(2.0), None);
    crate::render::render_node(&ctx, b, &mut pb, Affine::scale(2.0), None);
    let (mut sum, mut n) = (0.0, 0usize);
    for (x, y) in pa.pixels().iter().zip(pb.pixels()) {
        if x.alpha() == 0 && y.alpha() == 0 {
            continue;
        }
        let d = (x.red() as f64 - y.red() as f64).abs() + (x.green() as f64 - y.green() as f64).abs() + (x.blue() as f64 - y.blue() as f64).abs() + (x.alpha() as f64 - y.alpha() as f64).abs();
        sum += d / 4.0;
        n += 1;
    }
    if n == 0 {
        255.0
    } else {
        sum / n as f64
    }
}

/// The extrusion the checks use: behind, red, unshaded, towards the bottom right.
fn red_extrusion(angle: f64, depth: f64) -> Extrude {
    Extrude { depth, angle, color: Rgba::rgb(255, 0, 0), shade: 0.0, color_mode: 0, ..Extrude::default() }
}

/// A ring extruded behind it: the outline has its hole, sides are made round the hole too, they
/// show through it where they face the eye (the hole's upper left, towards the bottom right) and
/// not where they face away; the same in PDF, SVG and «Crear contornos»; a bevel round the hole
/// lies on the ring, not in the hole.
fn ring_through_hole(fonts: &crate::text::FontDb) -> (String, bool) {
    let c = Point::new(100.0, 100.0);
    let path = ring(c, 60.0, 30.0);
    let e = red_extrusion(45.0, 24.0);
    let outline = crate::vfx::extrusion_outline(&path, None, true, 0.1);
    let holes = outline.iter().filter(|o| o.1).count();
    let faces = crate::vfx::extrusion_faces(&path, None, true, Some(Rgba::BLACK), true, &e, 0.1);
    let first = |f: &crate::vfx::ExtrusionFace| f.path.elements().first().and_then(|el| el.end_point()).unwrap_or_default();
    // The middle of a side's edge on the ring.
    let edge_mid = |f: &crate::vfx::ExtrusionFace| {
        let mut pts = f.path.elements().iter().filter_map(|el| el.end_point());
        let (p, q) = (pts.next().unwrap_or_default(), pts.next().unwrap_or_default());
        p.midpoint(q)
    };
    let sides = faces.iter().filter(|f| !f.cap).count();
    let round_hole = faces.iter().filter(|f| !f.cap && first(f).distance(c) < 31.0).count();
    // Facing into the hole: the hole's sides that face the eye are those up and left of its
    // middle (the extrusion goes down and right).
    let facing = faces.iter().filter(|f| !f.cap && first(f).distance(c) < 31.0).all(|f| (edge_mid(f) - c).dot(kurbo::Vec2::new(1.0, 1.0)) < 0.5);
    let mut doc = new_doc(220.0, 220.0);
    let id = doc.new_id();
    put(&mut doc, path_node(id, "Anillo", &path, Rgba::BLACK, e.clone()));
    let tab = DocTab::new(doc, None);
    let pm = render(&tab, fonts, 2.0);
    let (seen, clear) = pm.as_ref().map(|pm| (rgb_at(pm, c + kurbo::Vec2::new(-12.0, -12.0), 2.0), rgb_at(pm, c + kurbo::Vec2::new(12.0, 12.0), 2.0))).unwrap_or_default();
    let through = red(seen) && clear.iter().all(|v| *v > 235);
    // PDF and SVG paint every side (red, unshaded), the hole's too.
    let pdf = pdf_streams(&crate::pdfwrite::vector_pdf(&tab, fonts, &[0], None, None)).matches("1 0 0 rg").count();
    let svg = crate::export::svg_page(&tab, 0).matches("fill=\"#FF0000\"").count();
    // «Crear contornos»: a face for each side, looking as before.
    let (outlined, apart) = match tab.doc.get(id) {
        Some(n) => {
            let mut plain = n.clone();
            plain.vfx.extrude = None;
            match crate::textfx::extrusion_outlined(&tab, n, plain) {
                Some(g) => (g.children.iter().filter(|k| k.name.starts_with("Cara")).count(), look_apart(&tab, fonts, n, &g)),
                None => (0, 255.0),
            }
        }
        None => (0, 255.0),
    };
    // A bevel: its faces round the hole on the ring (outside the hole), the outer ones inside.
    let bevel = crate::vfx::bevel_faces(&path, true, Some(Rgba::BLACK), &Extrude { bevel: 6.0, ..Extrude::default() }, 0.1);
    let pts: Vec<Point> = bevel.iter().flat_map(|(p, _)| p.elements().iter().filter_map(|el| el.end_point()).collect::<Vec<_>>()).collect();
    let bevel_ok = !pts.is_empty() && pts.iter().all(|p| (29.9..=60.1).contains(&p.distance(c))) && pts.iter().any(|p| p.distance(c) < 31.0);
    let ok = holes == 1 && round_hole > 0 && facing && through && pdf == sides && svg == sides && outlined == sides && apart < 12.0 && bevel_ok;
    (format!("extrusión de un anillo (objeto combinado): su hueco ({holes}), {round_hole} de {sides} caras alrededor del hueco mirando hacia él ({facing}), se ven a través del hueco ({seen:?}) y no donde dan la espalda ({clear:?}); en PDF {pdf} y SVG {svg} caras, en contornos {outlined} (diferencia {apart:.1}); bisel en el anillo ({bevel_ok})"), ok)
}

/// A rectangle with two holes extruded towards the bottom left: sides round both holes, seen
/// through each.
fn rect_two_holes(fonts: &crate::text::FontDb) -> (String, bool) {
    let path = holed_rect(20.0, 20.0, 200.0, 120.0);
    let e = red_extrusion(135.0, 30.0);
    let outline = crate::vfx::extrusion_outline(&path, None, true, 0.1);
    let holes: Vec<Vec<Point>> = outline.iter().filter(|o| o.1).map(|o| o.0.clone()).collect();
    let faces = crate::vfx::extrusion_faces(&path, None, true, Some(Rgba::BLACK), true, &e, 0.1);
    let first = |f: &crate::vfx::ExtrusionFace| f.path.elements().first().and_then(|el| el.end_point()).unwrap_or_default();
    // Faces whose edge lies on each hole (inside its box, give or take).
    let per_hole: Vec<usize> = holes
        .iter()
        .map(|h| {
            let bx = h.iter().fold(kurbo::Rect::from_points(h[0], h[0]), |r, p| r.union_pt(*p)).inflate(0.5, 0.5);
            faces.iter().filter(|f| !f.cap && bx.contains(first(f))).count()
        })
        .collect();
    let mut doc = new_doc(260.0, 180.0);
    let id = doc.new_id();
    put(&mut doc, path_node(id, "Rectángulo con huecos", &path, Rgba::BLACK, e));
    let tab = DocTab::new(doc, None);
    // Towards the bottom left, the sides at each hole's top right show: just inside that corner.
    let probes = [Point::new(20.0 + 200.0 * 0.42 - 6.0, 20.0 + 120.0 * 0.25 + 6.0), Point::new(20.0 + 200.0 * 0.72 + 14.0, 20.0 + 120.0 * 0.5 - 14.0)];
    let seen: Vec<[u8; 3]> = render(&tab, fonts, 2.0).map(|pm| probes.iter().map(|p| rgb_at(&pm, *p, 2.0)).collect()).unwrap_or_default();
    let ok = holes.len() == 2 && per_hole.iter().all(|k| *k > 0) && seen.len() == 2 && seen.iter().all(|c| red(*c));
    (format!("extrusión de un rectángulo con dos huecos: {} huecos, caras alrededor de cada uno {per_hole:?}, vistas a través de ellos {seen:?}", holes.len()), ok)
}

/// «Dédalo 80 %» extruded behind its letters: the counters of D, e, d, a, o, 8, 0 and % are
/// holes of its outline, with sides round them that show through them.
fn text_through_counters(fonts: &crate::text::FontDb) -> (String, bool) {
    let mut doc = new_doc(900.0, 260.0);
    let mut t = art_text(&mut doc, "Dédalo", "Dédalo 80 %", (30.0, 40.0), 90.0, Rgba::BLACK);
    t.vfx.extrude = Some(red_extrusion(45.0, 22.0));
    let id = put(&mut doc, t);
    let mut tab = DocTab::new(doc, None);
    tab.relayout(fonts);
    let Some((letters, xf)) = tab.doc.get(id).and_then(|n| {
        let Kind::Text(t) = &n.kind else { return None };
        let fl = tab.layouts.get(&t.story)?.frame(n.id)?;
        Some((crate::textfx::letters(fl, n, kurbo::Rect::new(0.0, 0.0, t.w, t.h)), t.xf.a()))
    }) else {
        return ("extrusión de «Dédalo 80 %»: no se compuso el texto".into(), false);
    };
    let holes: Vec<Vec<Point>> = crate::vfx::extrusion_outline(&letters, None, false, 0.1).into_iter().filter(|o| o.1).map(|o| o.0.into_iter().map(|p| xf * p).collect()).collect();
    let e = red_extrusion(45.0, 22.0);
    let faces = crate::vfx::extrusion_faces(&letters, None, false, Some(Rgba::BLACK), true, &e, 0.1);
    // The PDF, the SVG and «Crear contornos» carry a face for each side, the counters' too.
    let sides = faces.iter().filter(|f| !f.cap).count();
    let pdf = pdf_streams(&crate::pdfwrite::vector_pdf(&tab, fonts, &[0], None, None)).matches("1 0 0 rg").count();
    let svg = crate::export::svg_page(&tab, 0).matches("fill=\"#FF0000\"").count();
    let outlined = tab
        .doc
        .get(id)
        .and_then(|n| {
            let mut plain = n.clone();
            plain.vfx.extrude = None;
            crate::textfx::extrusion_outlined(&tab, n, plain)
        })
        .map(|g| g.children.iter().filter(|k| k.name.starts_with("Cara")).count())
        .unwrap_or(0);
    // Red pixels inside the counters (the page drawn twice as large), the extrusion going to each
    // of the eight directions in turn.
    let scale = 2.0;
    let mut seen: Vec<usize> = vec![];
    for angle in [45.0, 0.0, 90.0, 135.0, 180.0, 225.0, 270.0, 315.0] {
        if let Some(n) = tab.doc.get_mut(id) {
            n.vfx.extrude = Some(red_extrusion(angle, 22.0));
        }
        let mut count = 0usize;
        if let Some(pm) = render(&tab, fonts, scale) {
            for h in &holes {
                let bx = h.iter().fold(kurbo::Rect::from_points(h[0], h[0]), |r, p| r.union_pt(*p));
                for y in (bx.y0 * scale) as u32..(bx.y1 * scale).ceil() as u32 {
                    for x in (bx.x0 * scale) as u32..(bx.x1 * scale).ceil() as u32 {
                        let p = Point::new((x as f64 + 0.5) / scale, (y as f64 + 0.5) / scale);
                        if inside(h, p) && red(rgb_at(&pm, p, scale)) {
                            count += 1;
                        }
                    }
                }
            }
        }
        seen.push(count);
    }
    let least = seen.iter().copied().min().unwrap_or(0);
    let ok = holes.len() >= 8 && least > 300 && sides > 0 && pdf == sides && svg == sides && outlined == sides;
    (format!("extrusión de «Dédalo 80 %»: {} contraformas huecas en sus letras, {sides} caras (en PDF {pdf}, en SVG {svg}, en contornos {outlined}), píxeles de caras vistos a través de ellas hacia cada una de las ocho direcciones {seen:?}", holes.len()), ok)
}

/// A ring extruded towards eight directions, behind it and in front of it: where the extrusion
/// goes, the hole shows the sides on the side it comes from (red), and the other side stays clear.
/// (In front, the ring itself is drawn again at the far end, one depth along; its hole is there.)
fn ring_at_angles(fonts: &crate::text::FontDb) -> (String, bool) {
    let c = Point::new(100.0, 100.0);
    let path = ring(c, 60.0, 30.0);
    let mut found: Vec<(bool, f64, bool)> = vec![];
    for front in [false, true] {
        for angle in [0.0f64, 45.0, 90.0, 135.0, 180.0, 225.0, 270.0, 315.0] {
            let mut doc = new_doc(260.0, 260.0);
            let id = doc.new_id();
            put(&mut doc, path_node(id, "Anillo", &path, Rgba::BLACK, Extrude { front, ..red_extrusion(angle, 24.0) }));
            let tab = DocTab::new(doc, None);
            let u = kurbo::Vec2::new(angle.to_radians().cos(), angle.to_radians().sin());
            // The hole's middle: the ring's, or (in front) where its copy is.
            let hole = if front { c + u * 24.0 } else { c };
            let (seen, clear) = if front { (hole + u * 17.0, hole - u * 17.0) } else { (hole - u * 17.0, hole + u * 17.0) };
            let ok = render(&tab, fonts, 2.0).is_some_and(|pm| red(rgb_at(&pm, seen, 2.0)) && rgb_at(&pm, clear, 2.0).iter().all(|v| *v > 235));
            found.push((front, angle, ok));
        }
    }
    let ok = found.iter().all(|f| f.2);
    let wrong: Vec<(bool, f64)> = found.iter().filter(|f| !f.2).map(|f| (f.0, f.1)).collect();
    (format!("extrusión de un anillo, detrás y delante, hacia ocho direcciones: caras vistas por un lado del hueco y el otro libre ({} de {}{})", found.len() - wrong.len(), found.len(), if wrong.is_empty() { String::new() } else { format!("; mal (delante, grados): {wrong:?}") }), ok)
}

/// Board's markers answer where they're drawn (a table of 4 columns and 6 rows, 460 × 144, the
/// screen at the table's own size): the column and row tabs and their arrows, the lines between
/// them, the corner, «=» and «||», the chosen cells' handles — over a line they stand on — and the
/// «+», which answers only once its line has shown it.
fn table_markers() -> (String, bool) {
    use crate::tablepointer::TableSpot as S;
    let t = TableData::new(460.0, 144.0, 6, 4);
    let range = Some((1, 2, 1, 3, 2));
    let armed = |cols: bool, i: usize| Some((1, cols, i));
    let spot = |x: f64, y: f64, range: Option<(u64, usize, usize, usize, usize)>, plus: Option<(u64, bool, usize)>| App::spot_in(1, &t, Point::new(x, y), 1.0, range, plus).map(|s| (s.1, s.2));
    let cases: Vec<(&str, Option<(S, bool)>, Option<(S, bool)>)> = vec![
        ("pestaña de columna", spot(172.0, -12.0, None, None), Some((S::ColTab(1), true))),
        ("línea entre pestañas", spot(116.0, -12.0, None, None), Some((S::ColLine(0), true))),
        ("flecha de columna", spot(221.0, -12.0, None, None), Some((S::ColMenu(1), true))),
        ("pestaña de fila", spot(-22.0, 12.0, None, None), Some((S::RowTab(0), true))),
        ("flecha de fila", spot(-12.0, 12.0, None, None), Some((S::RowMenu(0), true))),
        ("línea entre filas", spot(-22.0, 25.0, None, None), Some((S::RowLine(0), true))),
        ("esquina", spot(-17.0, -12.0, None, None), Some((S::Corner, true))),
        ("«=»", spot(-17.0, 157.0, None, None), Some((S::GrowRows, true))),
        ("«||»", spot(473.0, -12.0, None, None), Some((S::GrowCols, true))),
        ("celda", spot(172.0, 60.0, None, None), Some((S::Cell(2, 1), false))),
        ("línea dentro de la tabla", spot(115.0, 60.0, None, None), Some((S::ColLine(0), false))),
        ("fuera", spot(600.0, 300.0, None, None), None),
        ("«+» de columna, mostrado", spot(230.0, -26.0, None, armed(true, 1)), Some((S::InsertCol(1), true))),
        ("«+» de columna, sin mostrar", spot(230.0, -26.0, None, None), None),
        ("«+» de fila, mostrado", spot(-36.0, 72.0, None, armed(false, 2)), Some((S::InsertRow(2), true))),
        ("«+» sobre la línea de su carril", spot(230.0, -18.0, None, armed(true, 1)), Some((S::InsertCol(1), true))),
        ("línea de su carril sin «+»", spot(230.0, -18.0, None, None), Some((S::ColLine(1), true))),
        ("tirador del final", spot(346.0, 97.0, range, None), Some((S::RangeEnd, false))),
        ("tirador del principio", spot(116.0, 49.0, range, None), Some((S::RangeStart, false))),
        ("sin tirador, la línea", spot(346.0, 97.0, None, None), Some((S::ColLine(2), false))),
    ];
    let wrong: Vec<&str> = cases.iter().filter(|c| c.1 != c.2).map(|c| c.0).collect();
    (format!("marcadores de una tabla: pestañas, flechas, líneas, esquina, «=», «||», tiradores y «+» responden donde se dibujan ({} de {}{})", cases.len() - wrong.len(), cases.len(), if wrong.is_empty() { String::new() } else { format!("; mal: {wrong:?}") }), wrong.is_empty())
}

pub fn selftest_checks(fonts: &crate::text::FontDb) -> Vec<(String, bool)> {
    vec![ring_through_hole(fonts), rect_two_holes(fonts), text_through_counters(fonts), ring_at_angles(fonts), table_markers()]
}

/// What the table was like before a step of `probar`, to compare with after it.
#[derive(Clone, Default)]
struct Snap {
    rows: usize,
    cols: usize,
    widths: Vec<f64>,
    at: (f64, f64),
    undo: usize,
    /// Where the press went down on the screen.
    press: Option<egui::Pos2>,
}

static SNAP: std::sync::Mutex<Option<Snap>> = std::sync::Mutex::new(None);
static PASSED: std::sync::Mutex<(usize, usize)> = std::sync::Mutex::new((0, 0));

/// A step of `probar`: what it does, the marker it presses (`via_plus`: after resting on it, the
/// «+» it shows), the marker it's dragged to or how far (screen points) it's dragged, and whether
/// ⇧ is held.
type Step = (&'static str, &'static str, bool, Option<&'static str>, (f32, f32), bool);

const STEPS: [Step; 10] = [
    ("clic en la pestaña de la columna C", "col:2", false, None, (0.0, 0.0), false),
    ("⇧ y clic en la pestaña de la columna D", "col:3", false, None, (0.0, 0.0), true),
    ("arrastre de la pestaña de la fila 2 a la 4", "row:1", false, Some("row:3"), (0.0, 0.0), false),
    ("arrastre de la línea tras la columna B", "line:1", false, None, (30.0, 0.0), false),
    ("clic en el «+» tras la columna B", "line:1", true, None, (0.0, 0.0), false),
    ("clic en el «+» tras la fila 3", "linerow:2", true, None, (0.0, 0.0), false),
    ("arrastre de «=» una fila más", "sobrefilas", false, None, (0.0, 26.0), false),
    ("arrastre del tirador del final de la selección", "sobretirador", false, Some("cell:5:3"), (0.0, 0.0), false),
    ("arrastre de la esquina (mueve la tabla)", "sobreesquina", false, None, (40.0, 30.0), false),
    ("clic en la flecha de la pestaña de B", "menu:1", false, None, (0.0, 0.0), false),
];

impl App {
    /// The chosen table as the steps of `probar` compare it.
    fn probe_snap(&self) -> Option<Snap> {
        let id = *self.tab()?.sel.first()?;
        let (t, xf, _) = self.table_of(id)?;
        let c = xf.translation();
        Some(Snap { rows: t.rows, cols: t.cols, widths: t.col_widths(), at: (c.x, c.y), undo: self.tab()?.undo.len(), press: None })
    }

    /// `probar`: the pointer at work on Board's sample table, with real events — a step every 14
    /// frames from frame 100 (move to a marker, press, drag, let go), each checked and printed.
    fn pulido_probe(&mut self, f: u64) {
        const FIRST: u64 = 100;
        const LEN: u64 = 14;
        if f < FIRST {
            return;
        }
        let (s, k) = (((f - FIRST) / LEN) as usize, (f - FIRST) % LEN);
        if s >= STEPS.len() {
            if f == FIRST + LEN * STEPS.len() as u64 {
                let (ok, all) = PASSED.lock().map(|p| *p).unwrap_or_default();
                println!("YADESIGN_PULIDO: probar: {ok} de {all} pasos correctos");
            }
            return;
        }
        let (what, from, via_plus, to, by, shift) = STEPS[s];
        let mods = if shift { egui::Modifiers::SHIFT } else { egui::Modifiers::NONE };
        let button = |pos: egui::Pos2, pressed: bool| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: mods };
        let resting = if via_plus { "plus" } else { from };
        match k {
            0 => {
                // The chosen cells (B3:C4) are the sample's; the handle step starts from them.
                if s == 7 {
                    if let Some(id) = self.tab().and_then(|t| t.sel.first().copied()) {
                        self.table_cell = Some((id, 2, 1));
                        self.table_cell_end = Some((3, 2));
                    }
                }
                if let Ok(mut g) = SNAP.lock() {
                    *g = self.probe_snap();
                }
                if let Some(at) = self.table_marker_for_test(from) {
                    self.pending_events.push(egui::Event::PointerMoved(at));
                }
            }
            // A «+» shows once the pointer has rested on its line.
            2 => {
                if let Some(at) = self.table_marker_for_test(resting).or_else(|| self.table_marker_for_test(from)) {
                    self.pending_events.push(egui::Event::PointerMoved(at));
                }
            }
            4 => {
                let Some(at) = self.table_marker_for_test(resting) else { return };
                if let Ok(mut g) = SNAP.lock() {
                    if let Some(sn) = g.as_mut() {
                        sn.press = Some(at);
                    }
                }
                if shift {
                    self.pending_events.push(egui::Event::ModifiersChanged(mods));
                }
                self.pending_events.push(egui::Event::PointerMoved(at));
                self.pending_events.push(button(at, true));
            }
            5..=9 => {
                let Some(start) = SNAP.lock().ok().and_then(|g| g.as_ref().and_then(|s| s.press)) else { return };
                let end = to.and_then(|key| self.table_marker_for_test(key)).unwrap_or(start + egui::vec2(by.0, by.1));
                let along = if k == 9 { 1.0 } else { (k - 4) as f32 / 5.0 };
                let at = start + (end - start) * along;
                self.pending_events.push(egui::Event::PointerMoved(at));
                if k == 9 {
                    self.pending_events.push(button(at, false));
                }
            }
            10 if shift => self.pending_events.push(egui::Event::ModifiersChanged(egui::Modifiers::NONE)),
            12 => {
                let Some(before) = SNAP.lock().ok().and_then(|g| g.clone()) else { return };
                let Some(now) = self.probe_snap() else { return };
                let range = self.cell_range().map(|x| (x.1, x.2, x.3, x.4));
                let (rows, cols) = (now.rows, now.cols);
                let (ok, found) = match s {
                    0 => (range == Some((0, 2, rows - 1, 2)), format!("{range:?}")),
                    1 => (range == Some((0, 2, rows - 1, 3)), format!("{range:?}")),
                    2 => (range == Some((1, 0, 3, cols - 1)), format!("{range:?}")),
                    3 => (now.widths.get(1).zip(before.widths.get(1)).is_some_and(|(a, b)| *a > *b + 15.0) && now.undo == before.undo + 1, format!("ancho {:.1} → {:.1}, pasos {} → {}", before.widths.get(1).copied().unwrap_or(0.0), now.widths.get(1).copied().unwrap_or(0.0), before.undo, now.undo)),
                    4 => (now.cols == before.cols + 1 && range == Some((0, 2, rows - 1, 2)) && now.undo == before.undo + 1, format!("columnas {} → {}, elegida {range:?}, pasos {} → {}", before.cols, now.cols, before.undo, now.undo)),
                    5 => (now.rows == before.rows + 1 && range == Some((3, 0, 3, cols - 1)) && now.undo == before.undo + 1, format!("filas {} → {}, elegida {range:?}, pasos {} → {}", before.rows, now.rows, before.undo, now.undo)),
                    6 => (now.rows == before.rows + 1 && now.undo == before.undo + 1, format!("filas {} → {}, pasos {} → {}", before.rows, now.rows, before.undo, now.undo)),
                    7 => (range == Some((2, 1, 5, 3)), format!("{range:?}")),
                    8 => (now.at.0 - before.at.0 > 20.0 && now.at.1 - before.at.1 > 15.0, format!("({:.1}, {:.1}) → ({:.1}, {:.1})", before.at.0, before.at.1, now.at.0, now.at.1)),
                    _ => (self.table_menu_open_for_test(), "menú".into()),
                };
                if let Ok(mut p) = PASSED.lock() {
                    p.0 += ok as usize;
                    p.1 += 1;
                }
                println!("YADESIGN_PULIDO: {} paso {}: {what} ({found})", if ok { "✓" } else { "✗" }, s + 1);
            }
            _ => {}
        }
    }

    /// One frame of the captures (every frame; only with YADESIGN_PULIDO).
    pub(crate) fn pulido_test(&mut self, ctx: &egui::Context) {
        let Ok(opts) = std::env::var("YADESIGN_PULIDO") else { return };
        let has = |k: &str| opts.split(',').any(|o| o.trim() == k);
        if has("extruir") {
            self.pulido_extrusion(&opts);
        }
        if has("tabla") {
            self.pulido_table(&opts, ctx);
        }
    }

    /// `extruir`: the page of extruded objects with holes (and its PDF and SVG).
    fn pulido_extrusion(&mut self, opts: &str) {
        let has = |k: &str| opts.split(',').any(|o| o.trim() == k);
        let f = self.frame_no;
        if f == 30 {
            let mut doc = new_doc(842.0, 595.0);
            let ex = |front: bool, base: f64, depth: f64, angle: f64, mode: u8| Extrude { front, base, depth, angle, color_mode: mode, ..Extrude::default() };
            let a = doc.new_id();
            put(&mut doc, path_node(a, "Anillo", &ring(Point::new(110.0, 110.0), 75.0, 36.0), Rgba::hex(0xFF9F0A), ex(false, 100.0, 34.0, 45.0, 2)));
            let b = doc.new_id();
            put(&mut doc, path_node(b, "Rectángulo con huecos", &holed_rect(250.0, 45.0, 230.0, 130.0), Rgba::hex(0x0A84FF), ex(false, 100.0, 30.0, 135.0, 0)));
            let c = doc.new_id();
            put(&mut doc, path_node(c, "Anillo delante", &ring(Point::new(660.0, 110.0), 70.0, 34.0), Rgba::hex(0x34C759), ex(true, 60.0, 60.0, 300.0, 0)));
            let mut t1 = art_text(&mut doc, "Detrás", "Dédalo 80 %", (40.0, 230.0), 78.0, Rgba::hex(0xFF9F0A));
            t1.vfx.extrude = Some(ex(false, 100.0, 24.0, 45.0, 2));
            let mut t2 = art_text(&mut doc, "Delante", "Dédalo 80 %", (40.0, 360.0), 72.0, Rgba::hex(0x0A84FF));
            t2.vfx.extrude = Some(ex(true, 55.0, 60.0, 300.0, 0));
            let mut t3 = art_text(&mut doc, "Bisel", "Dédalo 80 %", (420.0, 470.0), 56.0, Rgba::hex(0xAF52DE));
            t3.vfx.extrude = Some(Extrude { bevel: 2.5, ..ex(false, 140.0, 30.0, 150.0, 1) });
            let ids = [put(&mut doc, t1), put(&mut doc, t2), put(&mut doc, t3)];
            // A ring with a stroke (centred on its outlines): the sides start at the stroke's edges.
            let d = doc.new_id();
            let mut stroked = path_node(d, "Anillo con trazo", &ring(Point::new(730.0, 300.0), 50.0, 24.0), Rgba::hex(0xFFD60A), ex(false, 100.0, 26.0, 60.0, 0));
            if let Kind::Shape(s) = &mut stroked.kind {
                s.stroke = StrokeStyle::solid(Rgba::BLACK, 6.0);
            }
            put(&mut doc, stroked);
            let mut tab = DocTab::new(doc, None);
            tab.sel = if has("contornos") { vec![a, b, c, d, ids[0], ids[1], ids[2]] } else { vec![] };
            self.set_persona(Persona::Vector);
            self.docs.push(tab);
            self.active = self.docs.len() - 1;
            self.set_tool(crate::tools::Tool::Move);
            return;
        }
        if f == 40 && has("contornos") {
            self.create_outlines();
            if let Some(t) = self.tab_mut() {
                t.sel.clear();
            }
        }
        // Seen closer: round one of the objects.
        if f == 45 {
            let name = [("zoomtexto", "Detrás"), ("zoomanillo", "Anillo"), ("zoomdelante", "Delante"), ("zoomanillodelante", "Anillo delante"), ("zoomrecto", "Rectángulo con huecos"), ("zoombisel", "Bisel")].into_iter().find(|(k, _)| has(k)).map(|(_, n)| n);
            let rect = self.canvas_rect;
            if let Some(t) = self.tab_mut() {
                let found = name.and_then(|nm| t.doc.pages[0].layers.iter().flat_map(|l| l.children.iter()).find(|n| n.name == nm).and_then(|n| n.page_bounds()));
                if let Some(b) = found {
                    let o = t.origins()[0];
                    crate::canvas::fit_rect(t, rect, b.inflate(b.width() * 0.08 + 20.0, b.height() * 0.08 + 20.0) + o.to_vec2());
                }
            }
        }
        if f == 60 {
            let (Some(tab), Some(shot)) = (self.tab(), self.screenshot.clone()) else { return };
            let _ = std::fs::write(shot.with_extension("pdf"), crate::pdfwrite::vector_pdf(tab, &self.fonts, &[0], None, None));
            let _ = std::fs::write(shot.with_extension("svg"), crate::export::svg_page(tab, 0));
            println!("YADESIGN_PULIDO: PDF y SVG escritos junto a la captura");
        }
    }

    /// `tabla`: Board's sample with cells chosen, closer, with the pointer resting on a marker.
    fn pulido_table(&mut self, opts: &str, ctx: &egui::Context) {
        let has = |k: &str| opts.split(',').any(|o| o.trim() == k);
        let f = self.frame_no;
        if f == 60 {
            self.test_table_mode();
            // `girar`: the table turned a little (its markers follow it).
            if has("girar") {
                if let Some(id) = self.tab().and_then(|t| t.sel.first().copied()) {
                    if let Some(tab) = self.tab_mut() {
                        if let Some(Kind::Shape(s)) = tab.doc.get_mut(id).map(|n| &mut n.kind) {
                            s.xf = Xf::from(Affine::rotate_about(0.2, Point::new(200.0, 300.0)) * s.xf.a());
                        }
                        tab.touch();
                    }
                }
            }
            if has("fila") {
                if let Some((id, _, _, _, _)) = self.cell_range() {
                    let cols = self.table_of(id).map(|t| t.0.cols).unwrap_or(1);
                    self.table_cell = Some((id, 3, 0));
                    self.table_cell_end = Some((3, cols - 1));
                }
            }
            return;
        }
        // That zoom round the table's top-left corner.
        if f == 70 {
            if let Some(z) = opts.split(',').find_map(|o| o.trim().strip_prefix("zoom").and_then(|v| v.parse::<f64>().ok())) {
                self.table_zoom_for_test(z);
            }
        }
        if f == 75 && has("menu") {
            self.table_menu_for_test();
        }
        if has("probar") {
            self.pulido_probe(f);
        }
        // `arrastrar`: the chosen cells' last handle taken and held down over the cell at row 6,
        // column D (the pointer stays there for the capture).
        if has("arrastrar") && (80..=92).contains(&f) {
            let press = |at: egui::Pos2, down: bool| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: down, modifiers: egui::Modifiers::NONE };
            match f {
                80 => {
                    if let Some(at) = self.table_marker_for_test("sobretirador") {
                        self.pending_events.push(egui::Event::PointerMoved(at));
                        if let Ok(mut g) = SNAP.lock() {
                            *g = Some(Snap { press: Some(at), ..Snap::default() });
                        }
                    }
                }
                82 => {
                    if let Some(at) = SNAP.lock().ok().and_then(|g| g.as_ref().and_then(|s| s.press)) {
                        self.pending_events.push(egui::Event::PointerMoved(at));
                        self.pending_events.push(press(at, true));
                    }
                }
                84..=92 => {
                    let start = SNAP.lock().ok().and_then(|g| g.as_ref().and_then(|s| s.press));
                    if let (Some(start), Some(end)) = (start, self.table_marker_for_test("cell:5:3")) {
                        self.pending_events.push(egui::Event::PointerMoved(start + (end - start) * ((f - 83) as f32 / 9.0).min(1.0)));
                    }
                }
                _ => {}
            }
        }
        // The pointer resting on a marker (moved there again now and then, as a hand rests).
        if f >= 80 && f % 10 == 0 {
            let spot = ["sobrecol", "sobrefila", "sobreesquina", "sobrefilas", "sobrecolumnas", "sobretirador", "sobrelinea", "sobremas", "sobremasfila"].into_iter().find(|k| has(k));
            if let Some(at) = spot.and_then(|k| self.table_marker_for_test(k)) {
                self.pending_events.push(egui::Event::PointerMoved(at));
                ctx.request_repaint();
            }
        }
    }
}
