//! Checks of what works on the layers of a picture opened in Pixel (src/picture.rs) and of the
//! text effects (src/textfx.rs): the self test's (`--selftest`) and the captures'
//! (YADESIGN_TEST=anid…).

use crate::app::{App, DocTab, Persona};
use crate::menus::Action;
use crate::model::*;
use crate::tools::Tool;
use eframe::egui;
use kurbo::{Affine, BezPath, ParamCurve as _, Point};

fn new_doc(kind: DocKind, w: f64, h: f64, transparent: bool) -> Document {
    let unit = if kind == DocKind::Pixel { Unit::Px } else { Unit::Mm };
    crate::sample::new_document(&crate::sample::NewDoc { title: "Anidados".into(), kind, w, h, pages: 1, facing: false, margins: 0.0, columns: 1, gutter: 0.0, bleed: 0.0, dpi: 72.0, unit, color: ColorMode::Rgb, profile: None, transparent })
}

fn shape(id: u64, name: &str, geom: Geom, at: (f64, f64), fill: Paint) -> Node {
    Node::new(id, name, Kind::Shape(ShapeData { geom, fill, stroke: StrokeStyle::default(), xf: Xf::translate(at.0, at.1), frame: false }))
}

fn star(w: f64) -> Geom {
    Geom::Polygon { w, h: w, sides: 5, star: true, inner: 0.45, round: 0.0, twist: 0.0 }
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

/// A picture `w` × `h` pixels, each pixel's colour given by `f`.
fn raster(w: u32, h: u32, f: impl Fn(u32, u32) -> [u8; 4]) -> Raster {
    let mut r = Raster::new(w, h);
    let pm = r.make_mut();
    for y in 0..h {
        for x in 0..w {
            let [cr, cg, cb, ca] = f(x, y);
            pm.pixels_mut()[(y * w + x) as usize] = tiny_skia::ColorU8::from_rgba(cr, cg, cb, ca).premultiply();
        }
    }
    r
}

fn picture(id: u64, name: &str, r: Raster, at: (f64, f64), k: f64) -> Node {
    Node::new(id, name, Kind::Pixel(PixelData { raster: r, xf: Xf::from(Affine::translate(at) * Affine::scale(k)), source: None }))
}

fn render(tab: &DocTab, fonts: &crate::text::FontDb, scale: f64, transparent: bool) -> Option<tiny_skia::Pixmap> {
    let ctx = crate::render::Ctx { doc: &tab.doc, fonts, layouts: &tab.layouts, outline: false, draft: false, page_number: std::cell::Cell::new(None), grid: None, stitches: false };
    crate::render::render_page_image(&ctx, &tab.doc.pages[0], scale, transparent)
}

fn rgba(pm: &tiny_skia::Pixmap, x: u32, y: u32) -> [u8; 4] {
    pm.pixel(x, y).map(|c| c.demultiply()).map(|c| [c.red(), c.green(), c.blue(), c.alpha()]).unwrap_or([0; 4])
}

/// A Pixel document with a picture opened in it: 200 × 120 pt at (100, 90), 2 pt a pixel.
fn opened() -> (DocTab, u64) {
    let mut doc = new_doc(DocKind::Pixel, 400.0, 300.0, true);
    let pid = doc.new_id();
    let pic = picture(pid, "Retrato", raster(100, 60, |_, _| [230, 230, 230, 255]), (100.0, 90.0), 2.0);
    if let Some(l) = doc.pages[0].layers.first_mut() {
        l.children.push(pic);
    }
    let mut tab = DocTab::new(doc, None);
    tab.open_pic = Some(pid);
    (tab, pid)
}

/// Mezclar on two layers of an opened picture.
fn blend_inside(fonts: &crate::text::FontDb) -> (String, bool) {
    let (mut tab, pid) = opened();
    let a = tab.doc.new_id();
    tab.insert(0, shape(a, "Estrella", star(40.0), (110.0, 100.0), Paint::Solid(Rgba::hex(0xE5484D))));
    // A circle partly past the picture's right edge (x = 300).
    let b = tab.doc.new_id();
    tab.insert(0, shape(b, "Círculo", Geom::Ellipse { w: 40.0, h: 40.0 }, (280.0, 160.0), Paint::Solid(Rgba::hex(0x0A84FF))));
    let g = crate::blends::make(&mut tab, a, b, &crate::blends::BlendSpec { steps: 6, ..Default::default() });
    tab.relayout(fonts);
    let in_pic = g.is_some_and(|g| tab.doc.get(pid).is_some_and(|p| p.children.len() == 1 && p.children[0].id == g)) && tab.doc.pages[0].layers[0].children.len() == 1;
    let steps = g.and_then(|g| tab.doc.get(g)).and_then(|n| n.blend_spec.as_deref().map(|s| s.made.len())) == Some(6);
    // Its ends are taken on their own inside it; Mezclar takes the whole blend.
    let ends = tab.open_hit(0, Point::new(130.0, 121.0), 0.5) == Some(a) && g.is_some() && tab.open_layer_of(a) == g;
    // Cut to the picture's canvas like its other layers.
    let pm = render(&tab, fonts, 1.0, true);
    let clipped = pm.as_ref().is_some_and(|pm| rgba(pm, 292, 180)[2] > 200 && rgba(pm, 310, 180)[3] == 0);
    // Editable later: an end moved, its steps follow it; «Quitar mezcla» leaves both objects in
    // the picture.
    let mid = |tab: &DocTab| g.and_then(|g| tab.doc.get(g)).and_then(|n| n.blend_spec.as_deref().and_then(|s| s.made.get(3)).and_then(|m| tab.doc.get(*m)?.page_bounds())).map(|r| r.center());
    let before = mid(&tab);
    if let Some(n) = tab.doc.get_mut(b) {
        n.transform_by(Affine::translate((0.0, -40.0)));
    }
    tab.touch();
    tab.relayout(fonts);
    let follows = before.zip(mid(&tab)).is_some_and(|(p, q)| q.y < p.y - 5.0);
    let kept = g.is_some_and(|g| {
        let ids = crate::blends::unblend(&mut tab.doc, g);
        ids.len() == 2 && tab.doc.get(pid).is_some_and(|p| ids.iter().all(|i| p.children.iter().any(|c| c.id == *i)))
    });
    (format!("mezclar dentro de una imagen abierta: la mezcla queda en la imagen ({in_pic}), con sus pasos ({steps}), sus extremos se eligen dentro ({ends}) y se recorta a su lienzo ({clipped}); se edita después: sus pasos siguen a un extremo ({follows}) y al quitarla los objetos quedan en la imagen ({kept})"), in_pic && steps && ends && clipped && follows && kept)
}

/// Objetos en trazado on layers of an opened picture.
fn path_inside(fonts: &crate::text::FontDb) -> (String, bool) {
    let (mut tab, pid) = opened();
    let mut curve = BezPath::new();
    curve.move_to((120.0, 180.0));
    curve.curve_to((160.0, 100.0), (240.0, 100.0), (280.0, 180.0));
    let path = tab.doc.new_id();
    tab.insert(0, Node::new(path, "Trazado", Kind::Shape(ShapeData { geom: Geom::Path(VPath::from_bez(&curve)), fill: Paint::None, stroke: StrokeStyle::solid(Rgba::hex(0x8E8E93), 1.5), xf: Xf::default(), frame: false })));
    let tri = tab.doc.new_id();
    tab.insert(0, shape(tri, "Triángulo", Geom::Polygon { w: 16.0, h: 14.0, sides: 3, star: false, inner: 0.5, round: 0.0, twist: 0.0 }, (115.0, 100.0), Paint::Solid(Rgba::hex(0xFF9F0A))));
    // The path is found under the pointer inside the picture.
    let on = kurbo::CubicBez::new((120.0, 180.0), (160.0, 100.0), (240.0, 100.0), (280.0, 180.0)).eval(0.3);
    let found = tab.open_hit_deep(0, on, 1.0) == Some(path);
    let g = crate::onpath::make(&mut tab, &[tri], path, &crate::onpath::OnPath { count: 5, ..Default::default() });
    tab.relayout(fonts);
    let in_pic = g.is_some_and(|g| tab.doc.get(pid).is_some_and(|p| p.children.len() == 1 && p.children[0].id == g)) && tab.doc.pages[0].layers[0].children.len() == 1;
    let copies = g.and_then(|g| tab.doc.get(g)).and_then(|n| n.on_path.as_deref().map(|s| s.made.len())) == Some(4);
    (format!("objetos en trazado dentro de una imagen abierta: el trazado se encuentra dentro ({found}), el grupo queda en la imagen ({in_pic}) con sus copias ({copies})"), found && in_pic && copies)
}

/// A picture nested in the opened one, sticking out of it: chosen by its box out there.
fn sticking_out() -> (String, bool) {
    let (mut tab, pid) = opened();
    let q = tab.doc.new_id();
    // 80 × 80 pt at (270, 120): 50 pt past the container's right edge.
    tab.insert(0, picture(q, "Sello", raster(40, 40, |_, _| [40, 120, 200, 255]), (270.0, 120.0), 2.0));
    tab.sel.clear();
    let out_box = tab.open_hit(0, Point::new(330.0, 160.0), 0.5) == Some(q) && tab.open_reach(0, Point::new(330.0, 160.0), 0.5) == Some(q);
    let inside = tab.open_hit(0, Point::new(285.0, 160.0), 0.5) == Some(q);
    let nothing = tab.open_hit(0, Point::new(370.0, 160.0), 0.5).is_none() && tab.open_hit(0, Point::new(330.0, 250.0), 0.5).is_none();
    // Scaled and turned from its handles out there: it stays one of the picture's layers.
    let m = Affine::rotate_about(0.3, Point::new(310.0, 160.0)) * Affine::scale_about(1.2, Point::new(270.0, 120.0));
    if let Some(n) = tab.doc.get_mut(q) {
        crate::tools::resize_node(n, m, true);
    }
    let kept = tab.doc.get(pid).is_some_and(|p| p.children.iter().any(|c| c.id == q)) && tab.open_reach(0, m * Point::new(340.0, 190.0), 0.5) == Some(q);
    (format!("una imagen anidada que sobresale se elige por su caja fuera del contenedor ({out_box}), también dentro ({inside}); fuera de todo no se toma nada ({nothing}); girada y escalada sigue en la imagen ({kept})"), out_box && inside && nothing && kept && tab.open_pic == Some(pid))
}

/// «Crear selección» from a nested picture (its opaque pixels and its own layer) and a group
/// holding another one that sticks out of the opened picture.
fn selection_from_nested(fonts: &crate::text::FontDb) -> (String, bool) {
    let (mut tab, pid) = opened();
    tab.sel = vec![pid];
    let none = tab.selection_from_objects(fonts).is_none();
    // 80 × 80 pt at (150, 100): its left half opaque, its right half clear; a layer of its own
    // fills its top right quarter.
    let d = tab.doc.new_id();
    let mut disc = picture(d, "Mitad", raster(40, 40, |x, _| if x < 20 { [220, 40, 40, 255] } else { [0, 0, 0, 0] }), (150.0, 100.0), 2.0);
    let l = tab.doc.new_id();
    disc.children.push(picture(l, "Capa", raster(40, 40, |x, y| if x >= 20 && y < 20 { [40, 200, 60, 255] } else { [0, 0, 0, 0] }), (150.0, 100.0), 2.0));
    tab.insert(0, disc);
    // A group holding a picture 60 × 60 pt at (270, 150): past the container's edge (x = 300).
    let gp = tab.doc.new_id();
    let gid = tab.doc.new_id();
    let mut g = Node::new(gid, "Grupo", Kind::Group);
    g.children.push(picture(gp, "Dentro", raster(30, 30, |_, _| [30, 60, 220, 255]), (270.0, 150.0), 2.0));
    tab.insert(0, g);
    // A vector ellipse 30 × 20 pt at (105, 185): its own outline, not its box.
    let e = tab.doc.new_id();
    tab.insert(0, shape(e, "Elipse", Geom::Ellipse { w: 30.0, h: 20.0 }, (105.0, 185.0), Paint::Solid(Rgba::hex(0xFFD60A))));
    // A straight line with only a stroke, 6 pt wide, along y = 96: the stroke's area.
    let ln = tab.doc.new_id();
    let mut line = BezPath::new();
    line.move_to((110.0, 96.0));
    line.line_to((140.0, 96.0));
    tab.insert(0, Node::new(ln, "Línea", Kind::Shape(ShapeData { geom: Geom::Path(VPath::from_bez(&line)), fill: Paint::None, stroke: StrokeStyle::solid(Rgba::hex(0x34C759), 6.0), xf: Xf::default(), frame: false })));
    tab.sel = vec![d, gid, e, ln];
    let Some(s) = tab.selection_from_objects(fonts) else { return ("crear selección: no se hizo ninguna selección".into(), false) };
    let at = |x: f64, y: f64| s.at_pt(x, y);
    let opaque = at(160.0, 160.0) > 0.9;
    let clear = at(220.0, 165.0) < 0.1;
    let layer = at(220.0, 110.0) > 0.9;
    let group = at(285.0, 180.0) > 0.9;
    let cut = at(320.0, 180.0) < 0.1;
    let vector = at(120.0, 195.0) > 0.9 && at(106.0, 186.0) < 0.1;
    let stroke = at(125.0, 96.0) > 0.9 && at(125.0, 101.0) < 0.1;
    (format!("crear selección: con nada elegido dentro no se hace ({none}); una imagen anidada da sus píxeles opacos ({opaque}, no los transparentes {clear}) y los de su propia capa ({layer}), la de un grupo también ({group}), un objeto vectorial su forma ({vector}) y una línea su trazo ({stroke}), recortado a la imagen en edición ({cut})"), none && opaque && clear && layer && group && cut && vector && stroke)
}

/// Artistic text extruded behind and in front of its letters: drawn on the Lienzo and in PDF.
fn text_extrusion(fonts: &crate::text::FontDb) -> (String, bool) {
    let mut doc = new_doc(DocKind::Vector, 400.0, 200.0, false);
    let t = art_text(&mut doc, "Extruido", "HI", (40.0, 40.0), 100.0, Rgba::BLACK);
    let id = t.id;
    if let Some(l) = doc.pages[0].layers.first_mut() {
        l.children.push(t);
    }
    let mut tab = DocTab::new(doc, None);
    tab.relayout(fonts);
    let count = |tab: &DocTab| -> (usize, usize) {
        let Some(pm) = render(tab, fonts, 1.0, false) else { return (0, 0) };
        let (mut red, mut black) = (0, 0);
        for y in 0..pm.height() {
            for x in 0..pm.width() {
                let [r, g, b, _] = rgba(&pm, x, y);
                if r > 200 && g < 90 && b < 90 {
                    red += 1;
                }
                if r < 40 && g < 40 && b < 40 {
                    black += 1;
                }
            }
        }
        (red, black)
    };
    // How many times the PDF paints in the extrusion's red, and the SVG's paths in it.
    let pdf = |tab: &DocTab| pdf_streams(&crate::pdfwrite::vector_pdf(tab, fonts, &[0], None, None)).matches("1 0 0 rg").count();
    let svg = |tab: &DocTab| crate::export::svg_page(tab, 0).matches("fill=\"#FF0000\"").count();
    let plain = count(&tab);
    let (plain_pdf, plain_svg) = (pdf(&tab), svg(&tab));
    let mut set = |front: bool| {
        if let Some(n) = tab.doc.get_mut(id) {
            n.vfx.extrude = Some(Extrude { depth: 30.0, angle: 0.0, color: Rgba::rgb(255, 0, 0), shade: 0.0, front, base: if front { 80.0 } else { 100.0 }, ..Extrude::default() });
        }
        tab.touch();
        tab.relayout(fonts);
        (count(&tab), pdf(&tab), svg(&tab))
    };
    let (behind, behind_pdf, behind_svg) = set(false);
    let (front, front_pdf, front_svg) = set(true);
    // A bevel round the letters: faces all round, every corner where it should be (a letter's
    // outline ends where it began; PDF would put a lost point at the Lienzo's corner).
    let bevel = tab.doc.get(id).and_then(|n| {
        let Kind::Text(t) = &n.kind else { return None };
        let fl = tab.layouts.get(&t.story)?.frame(n.id)?;
        Some(crate::vfx::bevel_faces(&crate::textfx::letters(fl, n, kurbo::Rect::new(0.0, 0.0, t.w, t.h)), false, None, &Extrude { bevel: 3.0, ..Extrude::default() }, 0.1))
    });
    // («HI»: the H's twelve sides and the I's four.)
    let bevel_ok = bevel.as_ref().is_some_and(|faces| faces.len() >= 16 && faces.iter().all(|(p, _)| p.elements().iter().filter_map(|el| el.end_point()).all(|q| q.x.is_finite() && q.y.is_finite())));
    let ok = plain.0 == 0 && behind.0 > 300 && behind.1 > 300 && front.0 > 300 && front.1 > 300 && plain_pdf == 0 && behind_pdf > 0 && front_pdf > 0 && plain_svg == 0 && behind_svg > 0 && front_svg > 0 && bevel_ok;
    (format!("texto artístico extruido: detrás ({} px de caras, letras {}) y delante ({} px, letras {}) se ve en el Lienzo, sin extrusión ninguno ({}); en PDF ({plain_pdf} → {behind_pdf} y {front_pdf} caras) y en SVG ({plain_svg} → {behind_svg} y {front_svg}); su bisel, {} caras bien puestas ({bevel_ok})", behind.0, behind.1, front.0, front.1, plain.0, bevel.map(|b| b.len()).unwrap_or(0)), ok)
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

/// «Crear contornos» of a shape's and a text's extrusion: a group of its faces' paths, back to
/// front, the object's own outlines among them, no live extrusion left, looking as before.
fn extrusion_outlines(fonts: &crate::text::FontDb) -> (String, bool) {
    let mut doc = new_doc(DocKind::Vector, 400.0, 300.0, false);
    let sid = doc.new_id();
    let mut s = shape(sid, "Estrella", star(120.0), (40.0, 40.0), Paint::Solid(Rgba::hex(0xFF9F0A)));
    s.vfx.extrude = Some(Extrude { depth: 40.0, angle: 35.0, color_mode: 2, ..Extrude::default() });
    let mut t = art_text(&mut doc, "Texto", "Ab", (200.0, 60.0), 90.0, Rgba::hex(0x1D1D1F));
    t.vfx.extrude = Some(Extrude { front: true, base: 55.0, depth: 30.0, angle: 60.0, bevel: 0.0, ..Extrude::default() });
    let tid = t.id;
    if let Some(l) = doc.pages[0].layers.first_mut() {
        l.children.push(s);
        l.children.push(t);
    }
    let mut tab = DocTab::new(doc, None);
    tab.relayout(fonts);
    let plain = |n: &Node| {
        let mut p = n.clone();
        p.vfx.extrude = None;
        p
    };
    let (Some(sn), Some(tn)) = (tab.doc.get(sid).cloned(), tab.doc.get(tid).cloned()) else { return ("crear contornos de una extrusión: faltan los objetos".into(), false) };
    let (Some(gs), Some(gt)) = (crate::textfx::extrusion_outlined(&tab, &sn, plain(&sn)), crate::textfx::extrusion_outlined(&tab, &tn, plain(&tn))) else { return ("crear contornos de una extrusión: no se hizo el grupo".into(), false) };
    let mut live = false;
    let mut texts = false;
    for g in [&gs, &gt] {
        g.walk(&mut |x| {
            live |= x.vfx.extrude.is_some();
            texts |= matches!(x.kind, Kind::Text(_));
        });
    }
    let faces = gs.children.iter().filter(|c| c.name.starts_with("Cara") && matches!(&c.kind, Kind::Shape(s) if matches!(s.geom, Geom::Path(_)))).count();
    let shaded = gs.children.iter().any(|c| matches!(&c.kind, Kind::Shape(s) if matches!(s.fill, Paint::Linear(_))));
    // Behind: the star on top of its faces; in front: the letters first, then the faces and the
    // letters again at the far face.
    let order = gs.children.last().is_some_and(|c| c.id == sid) && gt.children.first().is_some_and(|c| c.name == "Contornos de texto") && gt.children.last().is_some_and(|c| c.name.ends_with("(fondo)"));
    let (ds, dt) = (look_apart(&tab, fonts, &sn, &gs), look_apart(&tab, fonts, &tn, &gt));
    let same = ds < 12.0 && dt < 12.0;
    (format!("crear contornos de una extrusión: un grupo de {faces} caras en orden ({order}), sombreadas con degradado ({shaded}), sin extrusión viva ({}) ni texto ({}), igual que antes (diferencia {ds:.1} y {dt:.1})", !live, !texts), faces >= 5 && order && shaded && !live && !texts && same)
}

/// Text bent by a warp, an envelope and a perspective keeps every kind of fill of its letters,
/// on the Lienzo, in PDF and in SVG.
fn bent_fills(fonts: &crate::text::FontDb) -> (String, bool) {
    let (a, b) = (Rgba::hex(0xE5484D), Rgba::hex(0x0A84FF));
    let fills: [(&str, Paint); 6] = [
        ("degradado", Paint::Linear(Gradient::linear(a, b))),
        ("malla", Paint::Mesh(Mesh::new(3, 3, a, b))),
        ("patrón", Paint::Pattern(PatternFill::new(PatternKind::Stripes, a, b))),
        ("textura", Paint::Texture(TextureFill::new(TextureKind::Clouds, a, b))),
        ("puntos", Paint::Dots(DotsFill { fg: a, bg: b, ..Default::default() })),
        ("procedural", Paint::Procedural(ProcFill { colors: Gradient::linear(a, b), ..Default::default() })),
    ];
    let bends: [(&str, VectorFx); 3] = [
        ("arco", VectorFx { warp: Some(Warp { kind: WarpKind::Arc, bend: 0.5, ..Warp::default() }), ..VectorFx::default() }),
        ("envoltura", VectorFx { envelope: Some(crate::vfx::envelope_at(0, 1.0)), envelope_kind: Some(0), envelope_amount: 1.0, ..VectorFx::default() }),
        ("perspectiva", VectorFx { perspective: Some(crate::vfx::perspective_at(0.4, 0.0)), ..VectorFx::default() }),
    ];
    let mut failed: Vec<String> = vec![];
    for (fname, fill) in &fills {
        for (bname, bend) in &bends {
            let mut doc = new_doc(DocKind::Vector, 360.0, 160.0, false);
            let mut t = art_text(&mut doc, "Hola", "Hola", (20.0, 20.0), 80.0, Rgba::BLACK);
            t.vfx = bend.clone();
            let id = t.id;
            if let Some(l) = doc.pages[0].layers.first_mut() {
                l.children.push(t);
            }
            let mut tab = DocTab::new(doc, None);
            tab.relayout(fonts);
            let looks = |tab: &DocTab| {
                let pdf = crate::pdfwrite::vector_pdf(tab, fonts, &[0], None, None).len();
                let svg = crate::export::svg_page(tab, 0);
                let (mut black, mut colour) = (0usize, 0usize);
                if let Some(pm) = render(tab, fonts, 1.0, false) {
                    for y in 0..pm.height() {
                        for x in 0..pm.width() {
                            let [r, g, b, _] = rgba(&pm, x, y);
                            if r < 50 && g < 50 && b < 50 {
                                black += 1;
                            } else if !(r > 235 && g > 235 && b > 235) {
                                colour += 1;
                            }
                        }
                    }
                }
                (black, colour, pdf, svg)
            };
            let before = looks(&tab);
            if let Some(n) = tab.doc.get_mut(id) {
                n.appearance = vec![Appearance::Fill(fill.clone())];
            }
            tab.touch();
            let after = looks(&tab);
            // The letters take the fill (hardly any of their black left), the PDF and the SVG
            // carry it, and the SVG's letters are bent.
            let lienzo = before.0 > 400 && after.0 * 20 < before.0 && after.1 > 400;
            let pdf = after.2 > before.2 + 100;
            let svg = after.3.contains("url(#") && after.3 != before.3;
            if !(lienzo && pdf && svg) {
                failed.push(format!("{fname} con {bname} (Lienzo {lienzo}: negro {}→{}, PDF {pdf}, SVG {svg})", before.0, after.0));
            }
        }
    }
    let ok = failed.is_empty();
    (format!("texto deformado (arco, envoltura, perspectiva) con degradado, malla, patrón, textura, puntos y procedural: el relleno se mantiene en el Lienzo, el PDF y el SVG{}", if ok { String::new() } else { format!("; fallan {}", failed.join(", ")) }), ok)
}

/// The checks of `--selftest` (src/selftest.rs).
pub fn selftest_checks(fonts: &crate::text::FontDb) -> Vec<(String, bool)> {
    vec![blend_inside(fonts), path_inside(fonts), sticking_out(), selection_from_nested(fonts), text_extrusion(fonts), extrusion_outlines(fonts), bent_fills(fonts)]
}

impl App {
    /// A node of the document in front, by its name (the first one found, inside anything).
    fn named(&self, name: &str) -> Option<u64> {
        let tab = self.tab()?;
        let mut out = None;
        for l in &tab.doc.pages.get(tab.page)?.layers {
            l.walk(&mut |n| {
                if out.is_none() && n.name == name {
                    out = Some(n.id);
                }
            });
        }
        out
    }

    /// Where page point `p` of the Lienzo in front is on the screen.
    fn screen_of(&self, p: Point) -> Option<egui::Pos2> {
        let tab = self.tab()?;
        Some(crate::canvas::page_to_screen(tab, self.canvas_rect, tab.page, p))
    }

    /// The pointer moved to `pos`, pressed (`Some(true)`) or let go (`Some(false)`) there.
    fn pointer_at(&mut self, pos: egui::Pos2, button: Option<bool>) {
        self.pending_events.push(egui::Event::PointerMoved(pos));
        if let Some(pressed) = button {
            self.pending_events.push(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
        }
    }

    /// A drag from `a` to `b` along frames `start`..`start` + 30 (pressed at the second frame,
    /// let go at the last).
    fn drag_along(&mut self, f: u64, start: u64, a: egui::Pos2, b: egui::Pos2) {
        match f.saturating_sub(start) {
            0 if f == start => self.pointer_at(a, None),
            2 => self.pointer_at(a, Some(true)),
            k @ 3..=29 => self.pointer_at(a + (b - a) * ((k - 2) as f32 / 27.0), None),
            30 => self.pointer_at(b, Some(false)),
            _ => {}
        }
    }

    /// The opened test picture's point at (u, v) of its canvas (0..1 across and down), and how
    /// wide its canvas is on the page.
    fn canvas_point(&self, pic: u64, u: f64, v: f64) -> Option<(Point, f64)> {
        let Kind::Pixel(p) = &self.tab()?.doc.get(pic)?.kind else { return None };
        let (w, h, a) = (p.raster.w() as f64, p.raster.h() as f64, p.xf.a());
        Some((a * Point::new(u * w, v * h), (a * Point::new(w, 0.0) - a * Point::ZERO).hypot()))
    }

    /// YADESIGN_TEST=anid…, for captures. In Pixel (`--studio pixel`), inside the picture
    /// «Retrato» opened: =anidmezcla a star and a circle (past its right edge) drawn in it,
    /// blended with Mezclar (dragged from one to the other); =anidtrazado a triangle and a dot
    /// laid along a curve in it with Objetos en trazado; =anidfuera a picture nested in it that
    /// sticks out, chosen on its box outside it, then scaled from its corner there, turned from
    /// beside it and slanted from beside its side (=anidfueracaja: not chosen, its box dashed out
    /// there); =anidseleccion a nested picture (a disc, with a layer of its own that holds a star)
    /// and «Crear selección», seen closer; =anidselvector the same from a star with a thick
    /// stroke, a line with only its stroke and a text; =anidmenu the Selección menu with a star
    /// chosen in it, =anidmenunada with nothing chosen in it.
    /// In Draw (`--studio draw`): =anidextruir artistic texts extruded behind and in front (one
    /// chosen, its Extruir options shown); =anidcontornos an extruded star and text turned into
    /// outlines (their groups open in Capas); =aniddeform texts with every kind of fill, each bent
    /// by a warp, an envelope and a perspective; =anidopciones a rectangle chosen (no Carácter or
    /// Párrafo), also with the Texto tool (=anidherramientatexto); =anidopcionestexto a group
    /// holding a text chosen (they show). =anidextruir and =aniddeform also write the page as PDF
    /// and SVG beside the capture. What was done is printed (YADESIGN_ANID).
    pub(crate) fn nested_test(&mut self, ctx: &egui::Context) {
        let Ok(test) = std::env::var("YADESIGN_TEST") else { return };
        if !test.starts_with("anid") {
            return;
        }
        let f = self.frame_no;
        if matches!(test.as_str(), "anidmezcla" | "anidtrazado" | "anidfuera" | "anidfueracaja" | "anidseleccion" | "anidselvector" | "anidmenu" | "anidmenunada") {
            self.nested_pixel_test(&test, f, ctx);
        } else {
            self.nested_draw_test(&test, f, ctx);
        }
    }

    fn nested_pixel_test(&mut self, test: &str, f: u64, ctx: &egui::Context) {
        if f == 20 {
            self.set_persona(Persona::Pixel);
            let page = self.tab().map(|t| t.page).unwrap_or(0);
            if let Some(t) = self.tab_mut() {
                t.sel.clear();
                t.psel = None;
            }
            self.add_picture(page, crate::raster::landscape(760, 500, true), None, "Retrato");
            self.set_tool(Tool::Move);
            return;
        }
        let Some(pic) = self.tab().and_then(|t| t.doc.pages.get(t.page)?.layers.iter().flat_map(|l| l.children.iter()).find(|n| n.name == "Retrato").map(|n| n.id)) else { return };
        let Some((_, cw)) = self.canvas_point(pic, 0.0, 0.0) else { return };
        let at = |app: &App, u: f64, v: f64| app.canvas_point(pic, u, v).map(|x| x.0).unwrap_or_default();
        let page = self.tab().map(|t| t.page).unwrap_or(0);
        if f == 24 {
            self.open_picture(pic);
            match test {
                "anidmezcla" => {
                    // (The circle reaches past the picture's right edge: cut there like the rest.)
                    let (p, q) = (at(self, 0.1, 0.2), at(self, 0.9, 0.42));
                    let Some(t) = self.tab_mut() else { return };
                    let a = t.doc.new_id();
                    t.insert(page, shape(a, "Estrella", star(cw * 0.2), (p.x, p.y), Paint::Solid(Rgba::hex(0xE5484D))));
                    let b = t.doc.new_id();
                    t.insert(page, shape(b, "Círculo", Geom::Ellipse { w: cw * 0.14, h: cw * 0.14 }, (q.x, q.y), Paint::Solid(Rgba::hex(0x0A84FF))));
                    t.sel = vec![a, b];
                    self.blend_draft.steps = 8;
                    self.set_tool(Tool::Blend);
                }
                "anidtrazado" => {
                    let (p0, c1, c2, p1) = (at(self, 0.06, 0.82), at(self, 0.35, 0.3), at(self, 0.65, 1.0), at(self, 0.94, 0.5));
                    let (tp, dp) = (at(self, 0.08, 0.1), at(self, 0.15, 0.12));
                    let Some(t) = self.tab_mut() else { return };
                    let mut curve = BezPath::new();
                    curve.move_to(p0);
                    curve.curve_to(c1, c2, p1);
                    let path = t.doc.new_id();
                    t.insert(page, Node::new(path, "Curva", Kind::Shape(ShapeData { geom: Geom::Path(VPath::from_bez(&curve)), fill: Paint::None, stroke: StrokeStyle::solid(Rgba::hex(0xFFFFFF), 2.0), xf: Xf::default(), frame: false })));
                    let tri = t.doc.new_id();
                    t.insert(page, shape(tri, "Triángulo", Geom::Polygon { w: cw * 0.05, h: cw * 0.045, sides: 3, star: false, inner: 0.5, round: 0.0, twist: 0.0 }, (tp.x, tp.y), Paint::Solid(Rgba::hex(0xFF9F0A))));
                    let dot = t.doc.new_id();
                    t.insert(page, shape(dot, "Punto", Geom::Ellipse { w: cw * 0.025, h: cw * 0.025 }, (dp.x, dp.y), Paint::Solid(Rgba::hex(0x0A84FF))));
                    t.sel = vec![tri, dot];
                    self.onpath_draft.count = 9;
                    self.set_tool(Tool::OnPath);
                }
                "anidfuera" | "anidfueracaja" => {
                    let p = at(self, 0.78, 0.18);
                    let Some(t) = self.tab_mut() else { return };
                    let q = t.doc.new_id();
                    let k = cw * 0.42 / 320.0;
                    let mut n = Node::new(q, "Sello", Kind::Pixel(PixelData { raster: Raster(std::sync::Arc::new(crate::raster::landscape(320, 220, false))), xf: Xf::from(Affine::translate((p.x, p.y)) * Affine::scale(k)), source: None }));
                    n.expanded = false;
                    t.insert(page, n);
                    t.sel.clear();
                }
                "anidseleccion" => {
                    let p = at(self, 0.12, 0.12);
                    let Some(t) = self.tab_mut() else { return };
                    // A disc on clear pixels, with a layer of its own: a bar across its middle.
                    let d = t.doc.new_id();
                    let mut disc = tiny_skia::Pixmap::new(300, 300).unwrap_or_else(|| tiny_skia::Pixmap::new(1, 1).unwrap());
                    let mut paint = tiny_skia::Paint { anti_alias: true, ..Default::default() };
                    paint.set_color_rgba8(255, 200, 60, 255);
                    if let Some(c) = tiny_skia::PathBuilder::from_circle(150.0, 150.0, 120.0) {
                        disc.fill_path(&c, &paint, tiny_skia::FillRule::Winding, tiny_skia::Transform::identity(), None);
                    }
                    let mut bar = tiny_skia::Pixmap::new(300, 300).unwrap_or_else(|| tiny_skia::Pixmap::new(1, 1).unwrap());
                    paint.set_color_rgba8(120, 60, 220, 255);
                    if let Some(r) = tiny_skia::Rect::from_xywh(0.0, 130.0, 300.0, 40.0) {
                        bar.fill_rect(r, &paint, tiny_skia::Transform::identity(), None);
                    }
                    let k = cw * 0.36 / 300.0;
                    let xf = Xf::from(Affine::translate((p.x, p.y)) * Affine::scale(k));
                    let mut n = Node::new(d, "Disco", Kind::Pixel(PixelData { raster: Raster(std::sync::Arc::new(disc)), xf, source: None }));
                    let l = t.doc.new_id();
                    let mut b = Node::new(l, "Barra", Kind::Pixel(PixelData { raster: Raster(std::sync::Arc::new(bar)), xf, source: None }));
                    // One level deeper: a star, a layer of the bar, in the disc's clear corner.
                    let s = t.doc.new_id();
                    b.children.push(shape(s, "Estrella", star(cw * 0.1), (p.x + cw * 0.01, p.y + cw * 0.01), Paint::Solid(Rgba::hex(0x34C759))));
                    n.children.push(b);
                    n.expanded = false;
                    t.insert(page, n);
                    t.sel = vec![d];
                }
                "anidselvector" => {
                    let (p, q, r) = (at(self, 0.08, 0.1), at(self, 0.42, 0.62), at(self, 0.5, 0.12));
                    let Some(t) = self.tab_mut() else { return };
                    // A star with a thick stroke, a wavy line with only its stroke, and a text.
                    let s = t.doc.new_id();
                    let mut st = shape(s, "Estrella", star(cw * 0.3), (p.x, p.y), Paint::Solid(Rgba::hex(0xFF9F0A)));
                    if let Kind::Shape(sd) = &mut st.kind {
                        sd.stroke = StrokeStyle::solid(Rgba::hex(0x7A3B00), cw * 0.025);
                    }
                    t.insert(page, st);
                    let l = t.doc.new_id();
                    let mut wave = BezPath::new();
                    wave.move_to(q);
                    wave.curve_to(q + kurbo::Vec2::new(cw * 0.1, -cw * 0.2), q + kurbo::Vec2::new(cw * 0.25, cw * 0.2), q + kurbo::Vec2::new(cw * 0.45, 0.0));
                    t.insert(page, Node::new(l, "Onda", Kind::Shape(ShapeData { geom: Geom::Path(VPath::from_bez(&wave)), fill: Paint::None, stroke: StrokeStyle::solid(Rgba::hex(0x0A84FF), cw * 0.03), xf: Xf::default(), frame: false })));
                    let tx = art_text(&mut t.doc, "Rótulo", "YA!", (r.x, r.y), cw * 0.14, Rgba::WHITE);
                    let x = tx.id;
                    t.insert(page, tx);
                    t.sel = vec![s, l, x];
                }
                "anidmenu" | "anidmenunada" => {
                    let p = at(self, 0.3, 0.3);
                    let Some(t) = self.tab_mut() else { return };
                    let s = t.doc.new_id();
                    t.insert(page, shape(s, "Estrella", star(cw * 0.3), (p.x, p.y), Paint::Solid(Rgba::hex(0xFF9F0A))));
                    // Nothing chosen in it (as after Deseleccionar), or the star.
                    t.sel = if test == "anidmenunada" { vec![] } else { vec![s] };
                }
                _ => {}
            }
            return;
        }
        match test {
            "anidmezcla" if (40..=70).contains(&f) => {
                let ends = |app: &App, name: &str| app.named(name).and_then(|id| app.tab()?.doc.get(id)?.page_bounds()).map(|b| b.center());
                let (Some(a), Some(b)) = (ends(self, "Estrella"), ends(self, "Círculo")) else { return };
                let (Some(a), Some(b)) = (self.screen_of(a), self.screen_of(b)) else { return };
                self.drag_along(f, 40, a, b);
            }
            "anidtrazado" if (40..=70).contains(&f) => {
                let curve = |app: &App| -> Option<Point> {
                    let n = app.tab()?.doc.get(app.named("Curva")?)?;
                    let Kind::Shape(s) = &n.kind else { return None };
                    let seg = s.geom.to_bez().segments().next()?;
                    Some(s.xf.a() * seg.eval(0.3))
                };
                let from = self.named("Triángulo").and_then(|id| self.tab()?.doc.get(id)?.page_bounds()).map(|b| b.center());
                let (Some(a), Some(b)) = (from, curve(self)) else { return };
                let (Some(a), Some(b)) = (self.screen_of(a), self.screen_of(b)) else { return };
                self.drag_along(f, 40, a, b);
            }
            "anidfuera" => {
                let Some(q) = self.named("Sello") else { return };
                let corners = |app: &App| -> Option<[egui::Pos2; 4]> {
                    let tab = app.tab()?;
                    let (a, b) = crate::picture::layer_box(tab.doc.get(q)?)?;
                    Some(crate::tools::box_corners(crate::canvas::xf_to_screen(tab, app.canvas_rect, tab.page) * a, b))
                };
                match f {
                    // A click on its box past the picture's edge: it's chosen, the picture stays open.
                    40..=42 => {
                        let Some(c) = corners(self) else { return };
                        let at = c[0] + (c[1] - c[0]) * 0.85 + (c[3] - c[0]) * 0.5;
                        self.pointer_at(at, match f {
                            41 => Some(true),
                            42 => Some(false),
                            _ => None,
                        });
                    }
                    // Its bottom right corner (outside the picture) dragged outward: bigger.
                    60..=90 => {
                        let key = egui::Id::unique("anidfuera-corner");
                        if f == 60 {
                            if let Some(c) = corners(self) {
                                ctx.data_mut(|d| d.insert_temp(key, c[2]));
                            }
                        }
                        let Some(a) = ctx.data(|d| d.get_temp::<egui::Pos2>(key)) else { return };
                        self.drag_along(f, 60, a, a + egui::vec2(70.0, 45.0));
                    }
                    // Just beside its top right corner: turned.
                    110..=140 => {
                        let key = egui::Id::unique("anidfuera-turn");
                        if f == 110 {
                            if let Some(c) = corners(self) {
                                let mid = crate::tools::quad_center(&c);
                                ctx.data_mut(|d| d.insert_temp(key, (c[1] + (c[1] - mid).normalized() * 14.0, mid)));
                            }
                        }
                        let Some((a, mid)) = ctx.data(|d| d.get_temp::<(egui::Pos2, egui::Pos2)>(key)) else { return };
                        // 18° round its middle.
                        let (s, co) = 18f32.to_radians().sin_cos();
                        let v = a - mid;
                        let b = mid + egui::vec2(v.x * co - v.y * s, v.x * s + v.y * co);
                        self.drag_along(f, 110, a, b);
                    }
                    // Just beside the middle of its right side (outside the picture): slanted
                    // along that side by a quarter of its length.
                    150..=180 => {
                        let key = egui::Id::unique("anidfuera-skew");
                        if f == 150 {
                            if let Some(c) = corners(self) {
                                let hs = crate::tools::quad_handles(&c);
                                let mid = crate::tools::quad_center(&c);
                                ctx.data_mut(|d| d.insert_temp(key, (hs[3] + (hs[3] - mid).normalized() * 14.0, (c[2] - c[1]) * 0.25)));
                            }
                        }
                        let Some((a, along)) = ctx.data(|d| d.get_temp::<(egui::Pos2, egui::Vec2)>(key)) else { return };
                        self.drag_along(f, 150, a, a + along);
                    }
                    // The pointer away, on the pasteboard below the Lienzo.
                    190 => {
                        let below = egui::pos2(self.canvas_rect.center().x, self.canvas_rect.bottom() - 30.0);
                        self.pointer_at(below, None);
                    }
                    200 => {
                        let tab = self.tab();
                        let open = tab.and_then(|t| t.open_pic) == Some(pic);
                        let chosen = tab.map(|t| t.sel.clone()).unwrap_or_default() == vec![q];
                        let xf = tab.and_then(|t| t.doc.get(q)).and_then(|n| n.xf()).map(|a| a.as_coeffs());
                        let inside = tab.and_then(|t| t.doc.get(pic)).is_some_and(|p| p.children.iter().any(|c| c.id == q));
                        println!("YADESIGN_ANID: fuera: imagen abierta {open}, la anidada elegida {chosen}, sigue dentro {inside}, transformación {xf:?}");
                    }
                    _ => {}
                }
            }
            "anidfueracaja" if f == 40 => {
                let below = egui::pos2(self.canvas_rect.center().x, self.canvas_rect.bottom() - 30.0);
                self.pointer_at(below, None);
            }
            "anidseleccion" | "anidselvector" if f == 40 => self.action(Action::SelectFromObject, ctx),
            // The selection seen alone, closer (with a pixel selection tool the box isn't drawn).
            "anidseleccion" | "anidselvector" if f == 45 => {
                self.set_tool(Tool::MarqueeRect);
                let rect = self.canvas_rect;
                let frame = if test == "anidseleccion" { self.named("Disco") } else { Some(pic) }.and_then(|id| self.tab()?.doc.get(id)?.page_bounds());
                let room = if test == "anidseleccion" { 0.25 } else { 0.04 };
                if let (Some(b), Some(t)) = (frame, self.tab_mut()) {
                    let o = t.origins()[t.page];
                    crate::canvas::fit_rect(t, rect, b.inflate(b.width() * room, b.height() * room) + o.to_vec2());
                }
            }
            "anidseleccion" | "anidselvector" if f == 60 => {
                let s = self.tab().and_then(|t| t.psel.as_ref()).map(|s| s.data.iter().filter(|v| **v >= 128).count());
                println!("YADESIGN_ANID: {test}: selección desde lo elegido en la imagen: {s:?} píxeles");
            }
            // The Selección menu as the menu bar shows it (its commands dimmed as there).
            "anidmenu" | "anidmenunada" if f >= 30 => {
                let model = self.menu_model();
                let Some((_, items)) = model.iter().find(|(t, _)| t == "Selección") else { return };
                if f == 60 {
                    let on = items.iter().find_map(|it| match it {
                        crate::menus::MItem::Act { act: Action::SelectFromObject, enabled, .. } => Some(*enabled),
                        _ => None,
                    });
                    println!("YADESIGN_ANID: {test}: «Crear selección» activa {on:?}");
                }
                let mut chosen = None;
                let at = egui::pos2(self.canvas_rect.left() + 40.0, self.canvas_rect.top() + 8.0);
                egui::Area::new(egui::Id::unique("anid-menu")).order(egui::Order::Foreground).fixed_pos(at).show(ctx, |ui| {
                    egui::Frame::menu(ui.style()).show(ui, |ui| {
                        ui.set_width(250.0);
                        crate::menus::draw_menu_items(ui, items, &mut chosen);
                    });
                });
            }
            "anidmezcla" | "anidtrazado" if f == 90 => {
                let Some(tab) = self.tab() else { return };
                let kids: Vec<String> = tab.doc.get(pic).map(|p| p.children.iter().map(|c| format!("{} ({})", c.name, c.children.len())).collect()).unwrap_or_default();
                let chosen: Vec<String> = tab.sel.iter().filter_map(|id| tab.doc.get(*id)).map(|n| n.name.clone()).collect();
                println!("YADESIGN_ANID: {test}: capas de la imagen {kids:?}, elegido {chosen:?}, abierta {}", tab.open_pic == Some(pic));
            }
            _ => {}
        }
    }

    fn nested_draw_test(&mut self, test: &str, f: u64, ctx: &egui::Context) {
        if f == 20 {
            let mut doc = new_doc(DocKind::Vector, 595.0, 842.0, false);
            let mut sel = vec![];
            let ex = |front: bool, base: f64, depth: f64, angle: f64, mode: u8| Extrude { front, base, depth, angle, color_mode: mode, ..Extrude::default() };
            let put = |doc: &mut Document, n: Node| {
                let id = n.id;
                if let Some(l) = doc.pages[0].layers.first_mut() {
                    l.children.push(n);
                }
                id
            };
            match test {
                "anidextruir" => {
                    let mut a = art_text(&mut doc, "Extruir", "Extruir", (60.0, 90.0), 96.0, Rgba::hex(0xFF9F0A));
                    a.vfx.extrude = Some(ex(false, 100.0, 26.0, 45.0, 0));
                    let mut b = art_text(&mut doc, "Delante", "Delante", (60.0, 330.0), 80.0, Rgba::hex(0x0A84FF));
                    b.vfx.extrude = Some(ex(true, 55.0, 70.0, 300.0, 2));
                    let mut c = art_text(&mut doc, "Bisel", "Bisel", (60.0, 560.0), 90.0, Rgba::hex(0x34C759));
                    c.vfx.extrude = Some(Extrude { bevel: 3.0, ..ex(false, 150.0, 34.0, 120.0, 1) });
                    sel.push(put(&mut doc, a));
                    put(&mut doc, b);
                    put(&mut doc, c);
                    ctx.data_mut(|d| d.insert_temp(egui::Id::unique("section-reveal"), "Extruir".to_string()));
                }
                "anidcontornos" => {
                    let sid = doc.new_id();
                    let mut s = shape(sid, "Estrella", star(170.0), (60.0, 90.0), Paint::Solid(Rgba::hex(0xFF9F0A)));
                    s.vfx.extrude = Some(ex(false, 100.0, 45.0, 35.0, 2));
                    let mut t = art_text(&mut doc, "Texto", "Ab", (300.0, 110.0), 120.0, Rgba::hex(0x7B5CFF));
                    t.vfx.extrude = Some(ex(true, 55.0, 50.0, 60.0, 0));
                    sel.push(put(&mut doc, s));
                    sel.push(put(&mut doc, t));
                }
                "aniddeform" => {
                    // Each fill (a row) on text bent by a warp, an envelope and a perspective (the
                    // columns), on a landscape Lienzo.
                    doc = new_doc(DocKind::Vector, 842.0, 595.0, false);
                    let (a, b) = (Rgba::hex(0xE5484D), Rgba::hex(0x0A84FF));
                    let fills: [(&str, Paint); 6] = [
                        ("Degradado", Paint::Linear(Gradient::linear(a, b))),
                        ("Malla", Paint::Mesh(Mesh::new(3, 3, Rgba::hex(0xFFD60A), Rgba::hex(0x7B5CFF)))),
                        ("Patrón", Paint::Pattern(PatternFill::new(PatternKind::Stripes, a, Rgba::hex(0xFFD60A)))),
                        ("Textura", Paint::Texture(TextureFill::new(TextureKind::Clouds, b, Rgba::hex(0xFFFFFF)))),
                        ("Puntos", Paint::Dots(DotsFill { fg: Rgba::hex(0x1D1D1F), bg: Rgba::hex(0xFF9F0A), ..Default::default() })),
                        ("Procedural", Paint::Procedural(ProcFill { colors: Gradient::linear(Rgba::hex(0x34C759), b), ..Default::default() })),
                    ];
                    let bends: [(&str, VectorFx); 3] = [
                        ("Arco", VectorFx { warp: Some(Warp { kind: WarpKind::Arc, bend: 0.5, ..Warp::default() }), ..VectorFx::default() }),
                        ("Abultar", VectorFx { envelope: Some(crate::vfx::envelope_at(0, 1.0)), envelope_kind: Some(0), envelope_amount: 1.0, ..VectorFx::default() }),
                        ("Perspectiva", VectorFx { perspective: Some(crate::vfx::perspective_at(0.45, 0.0)), ..VectorFx::default() }),
                    ];
                    for (j, (bname, _)) in bends.iter().enumerate() {
                        let head = art_text(&mut doc, bname, bname, (40.0 + j as f64 * 270.0, 14.0), 14.0, Rgba::hex(0x8E8E93));
                        put(&mut doc, head);
                    }
                    for (i, (name, fill)) in fills.iter().enumerate() {
                        for (j, (_, bend)) in bends.iter().enumerate() {
                            let mut t = art_text(&mut doc, name, name, (40.0 + j as f64 * 270.0, 50.0 + i as f64 * 90.0), 34.0, Rgba::BLACK);
                            t.appearance = vec![Appearance::Fill(fill.clone())];
                            t.vfx = bend.clone();
                            put(&mut doc, t);
                        }
                    }
                }
                "anidopciones" | "anidopcionestexto" | "anidherramientatexto" => {
                    let rid = doc.new_id();
                    let r = shape(rid, "Rectángulo", Geom::Rect { w: 200.0, h: 120.0, r: 0.0, rc: None, ck: None }, (80.0, 120.0), Paint::Solid(Rgba::hex(0x0A84FF)));
                    if test != "anidopcionestexto" {
                        sel.push(put(&mut doc, r));
                    } else {
                        let t = art_text(&mut doc, "Rótulo", "Rótulo", (90.0, 140.0), 40.0, Rgba::WHITE);
                        let gid = doc.new_id();
                        let mut g = Node::new(gid, "Grupo con texto", Kind::Group);
                        g.children = vec![r, t];
                        sel.push(put(&mut doc, g));
                    }
                    ctx.data_mut(|d| d.insert_temp(egui::Id::unique("section-reveal"), "Alinear y distribuir".to_string()));
                }
                _ => {}
            }
            let mut tab = DocTab::new(doc, None);
            tab.sel = sel;
            self.set_persona(Persona::Vector);
            self.docs.push(tab);
            self.active = self.docs.len() - 1;
            self.set_tool(if test == "anidherramientatexto" { Tool::ArtText } else { Tool::Move });
            return;
        }
        // The page as PDF and SVG beside the capture.
        if matches!(test, "anidextruir" | "aniddeform") && f == 60 {
            let (Some(tab), Some(shot)) = (self.tab(), self.screenshot.clone()) else { return };
            let _ = std::fs::write(shot.with_extension("pdf"), crate::pdfwrite::vector_pdf(tab, &self.fonts, &[0], None, None));
            let _ = std::fs::write(shot.with_extension("svg"), crate::export::svg_page(tab, 0));
            println!("YADESIGN_ANID: {test}: PDF y SVG escritos junto a la captura");
        }
        if test == "anidcontornos" && f == 40 {
            self.create_outlines();
            if let Some(t) = self.tab_mut() {
                for id in t.sel.clone() {
                    if let Some(n) = t.doc.get_mut(id) {
                        n.expanded = true;
                    }
                }
                t.touch();
            }
        }
        if test == "anidcontornos" && f == 50 {
            let Some(tab) = self.tab() else { return };
            let mut live = false;
            let mut parts = vec![];
            for n in tab.selected() {
                n.walk(&mut |x| live |= x.vfx.extrude.is_some() || matches!(x.kind, Kind::Text(_)));
                parts.push(format!("{}: {}", n.name, n.children.iter().map(|c| c.name.clone()).collect::<Vec<_>>().join(", ")));
            }
            println!("YADESIGN_ANID: contornos de la extrusión: {parts:?}; queda algo vivo {live}");
        }
    }
}
