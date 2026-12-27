//! Self-checks of the second round of requests of 26 December 2026: «Crear contornos» of bent
//! shapes and texts under every deformation (within a hair of them, with few nodes), Deck's
//! «Fundido» and «Fundido a negro» for layers (here and in the web page) and the views' effects
//! played when chosen, the Pixel tools nested as asked, the brushes that follow a pressure pen
//! (the paper's grain and the dabs' scatter), a guide snapping, an object anchored with its
//! paragraph chosen and aligned as text, and an object anchored to a text frame keeping its wrap
//! when the frame goes to another Lienzo.

use crate::app::DocTab;
use crate::model::*;
use crate::text::FontDb;
use kurbo::{BezPath, Point, Rect};

/// The nearest distance from `q` to `path`.
fn distance(path: &BezPath, q: Point) -> f64 {
    use kurbo::{ParamCurveExtrema as _, ParamCurveNearest as _};
    let mut best = f64::INFINITY;
    for s in path.segments() {
        let b = s.bounding_box();
        let dx = (b.x0 - q.x).max(q.x - b.x1).max(0.0);
        let dy = (b.y0 - q.y).max(q.y - b.y1).max(0.0);
        if dx * dx + dy * dy >= best * best {
            continue;
        }
        best = best.min(s.nearest(q, 1e-7).distance_sq.sqrt());
    }
    best
}

/// How far `bent` strays from the path `raw` bent by `fx` in box `b` (worked out very finely,
/// every `every`-th point of it), and how many segments each has.
fn stray(fx: &VectorFx, raw: &BezPath, b: Rect, bent: &BezPath, every: usize) -> f64 {
    let fine = fx.warp_path_with(raw, b, 0.001, 0.5);
    let mut worst: f64 = 0.0;
    for (k, el) in fine.elements().iter().enumerate() {
        if k % every != 0 {
            continue;
        }
        if let kurbo::PathEl::LineTo(q) | kurbo::PathEl::MoveTo(q) = el {
            worst = worst.max(distance(bent, *q));
        }
    }
    worst
}

fn segments(p: &BezPath) -> usize {
    p.segments().count()
}

/// A Lienzo with a paragraph frame (`paras`), its id and its story's.
fn frame_tab(tab: &mut DocTab, paras: &[&str], size: f64, at: (f64, f64, f64, f64)) -> (u64, u64) {
    let cf = CharFmt { family: crate::text::DEFAULT_FAMILY.into(), style: "Regular".into(), size, color: Rgba::BLACK, ..CharFmt::default() };
    let paras: Vec<Para> = paras.iter().map(|s| Para::new(s, "[Párrafo básico]", cf.clone(), ParaFmt::default())).collect();
    let (frame, sid) = crate::sample::text_node(&mut tab.doc, "Marco", at.0, at.1, at.2, at.3, paras, 1);
    let fid = frame.id;
    tab.insert(0, frame);
    (fid, sid)
}

fn rect_node(tab: &mut DocTab, x: f64, y: f64, w: f64, h: f64) -> Node {
    let id = tab.doc.new_id();
    Node::new(id, "Rectángulo", Kind::Shape(ShapeData { geom: Geom::Rect { w, h, r: 0.0, rc: None, ck: None }, fill: Paint::Solid(Rgba::BLACK), stroke: StrokeStyle::default(), xf: Xf::translate(x, y), frame: false }))
}

fn lay(tab: &mut DocTab, fonts: &FontDb) {
    tab.touch();
    tab.relayout(fonts);
}

pub fn selftest_checks(fonts: &FontDb) -> Vec<(String, bool)> {
    let mut out = vec![];
    // «Crear contornos» of a rectangle and an ellipse under each of the 15 deformations: within a
    // hair of the bent shape, with Bézier curves and few nodes.
    {
        let shapes = [Geom::Rect { w: 200.0, h: 100.0, r: 0.0, rc: None, ck: None }, Geom::Ellipse { w: 200.0, h: 120.0 }];
        let (mut worst, mut most, mut lines_left) = (0.0f64, 0usize, 0usize);
        for g in shapes {
            let raw = crate::ops::shape_outline(&g);
            let b = kurbo::Shape::bounding_box(&raw);
            for kind in WarpKind::ALL {
                let mut fx = VectorFx::default();
                fx.warp = Some(Warp { kind, bend: 0.5, ..Default::default() });
                let bent = fx.warp_path_exact(&raw, b);
                worst = worst.max(stray(&fx, &raw, b, &bent, 5));
                most = most.max(segments(&bent));
                // The ellipse's curves stay curves: never a straight piece.
                if matches!(g, Geom::Ellipse { .. }) {
                    lines_left += bent.elements().iter().filter(|e| matches!(e, kurbo::PathEl::LineTo(_))).count();
                }
            }
        }
        out.push((format!("crear contornos de un rectángulo y una elipse con las 15 deformaciones: a {worst:.3} pt como mucho, {most} tramos como mucho, {lines_left} rectas en las elipses"), worst < 0.15 && most <= 28 && lines_left == 0));
    }
    // A text under «Arco inferior» and others: its letters within a hair, hardly more segments
    // than the letters had.
    {
        let mut tab = crate::pennodes::check_tab();
        let (fid, _) = frame_tab(&mut tab, &["Arco"], 60.0, (30.0, 60.0, 340.0, 120.0));
        lay(&mut tab, fonts);
        let n = tab.doc.get(fid).cloned();
        let res = n.and_then(|n| {
            let Kind::Text(t) = &n.kind else { return None };
            let fl = tab.layouts.get(&t.story)?.frame(n.id)?;
            let mut letters = BezPath::new();
            for gl in &fl.glyphs {
                let Some(p) = gl.font.glyph_path(gl.gid) else { continue };
                let mut b = crate::strokes::skia_to_bez(&p);
                b.apply_affine(crate::text::glyph_affine(kurbo::Affine::IDENTITY, gl));
                letters.extend(b.elements().iter().copied());
            }
            let rect = Rect::new(0.0, 0.0, t.w, t.h);
            let (mut worst, mut ratio) = (0.0f64, 0.0f64);
            for kind in [WarpKind::ArcLower, WarpKind::Arc, WarpKind::ArcUpper, WarpKind::Flag, WarpKind::Fisheye, WarpKind::Twist] {
                let mut fx = n.vfx.clone();
                fx.warp = Some(Warp { kind, bend: 0.5, ..Default::default() });
                let bent = fx.warp_path_exact(&letters, rect);
                worst = worst.max(stray(&fx, &letters, rect, &bent, 23));
                ratio = ratio.max(segments(&bent) as f64 / segments(&letters).max(1) as f64);
            }
            Some((worst, ratio))
        });
        let (worst, ratio) = res.unwrap_or((f64::MAX, f64::MAX));
        out.push((format!("crear contornos de un texto con «Arco inferior» y otras deformaciones: a {worst:.3} pt como mucho, {ratio:.2} veces los tramos de sus letras"), worst < 0.15 && ratio <= 2.5));
    }
    // Deck: «Fundido» evenly from nothing; «Fundido a negro» black coming in, then its colours.
    {
        use crate::deck::LayerFx;
        let c = Point::new(50.0, 50.0);
        let at = |fx: LayerFx, t: f64| {
            let (_, a, _, b) = fx.at(t, c, 100.0, 100.0);
            (a, b)
        };
        let fade = at(LayerFx::Fade, 0.0).0 == 0.0 && (at(LayerFx::Fade, 0.5).0 - 0.5).abs() < 1e-6 && at(LayerFx::Fade, 1.0) == (1.0, 1.0);
        let (q1, q3) = (at(LayerFx::FadeBlack, 0.25), at(LayerFx::FadeBlack, 0.75));
        let black = (q1.0 - 0.5).abs() < 1e-6 && q1.1 == 0.0 && q3.0 == 1.0 && q3.1 > 0.2 && q3.1 < 0.8 && at(LayerFx::FadeBlack, 1.0) == (1.0, 1.0);
        let listed = LayerFx::LISTED.len() == LayerFx::ALL.len() && LayerFx::ALL.iter().all(|f| LayerFx::LISTED.iter().filter(|g| *g == f).count() == 1) && LayerFx::LISTED[2] == LayerFx::Fade && LayerFx::LISTED[3] == LayerFx::FadeBlack;
        // In the web page: their numbers, and the brightness filter.
        let tab = crate::pennodes::check_tab();
        let lid = tab.doc.pages[0].layers[0].id;
        let mut f = crate::deck::DeckFrame { w: 400.0, ..Default::default() };
        f.layer_mut(lid, true).effect = LayerFx::FadeBlack;
        let deck = crate::deck::Deck { frames: vec![f], ..Default::default() };
        let page = crate::deck::html(&tab, &deck);
        let web = page.contains("[23,0.0,1.4]") && page.contains("case 22:") && page.contains("case 23:") && page.contains("feComponentTransfer");
        out.push((format!("Deck: efectos de capa «Fundido» ({fade}) y «Fundido a negro» ({black}), en la lista tras «Aparecer» ({listed}) y en la página web ({web})"), fade && black && listed && web));
    }
    // Deck: a transition or a layer's effect chosen plays in the view.
    {
        crate::deckview::preview(3, 12.5, true);
        let on = crate::deckview::previewing() == Some((3, 12.5, true));
        crate::deckview::stop_preview();
        let off = crate::deckview::previewing().is_none();
        out.push(("Deck: al elegir una transición o el efecto de una capa, la vista lo muestra".into(), on && off));
    }
    // Pixel: the tools nested as asked.
    {
        use crate::tools::Tool as T;
        let groups = crate::tools::groups_for(crate::app::Persona::Pixel);
        let has = |want: &[T]| groups.iter().flatten().any(|g| g.tools == want);
        let once = |t: T| groups.iter().flatten().filter(|g| g.tools.contains(&t)).count() == 1;
        let marquee = has(&[T::MarqueeRect, T::MarqueeEllipse, T::Lasso, T::PolyLasso, T::Wand]);
        let brush = has(&[T::Brush, T::PixelPencil, T::Eraser, T::Bucket]);
        // (27 Dec: the retouching ones nested with Tampón de clonar and Pincel corrector.)
        let retouch = has(&[T::Clone, T::Heal, T::Blur, T::Smudge, T::Sharpen, T::Dodge, T::Burn, T::Sponge, T::Solarize]);
        let single = [T::Bucket, T::Lasso, T::Wand, T::Dodge, T::Solarize, T::Blur, T::Heal].into_iter().all(once);
        out.push((format!("Pixel: lazos y varita con los marcos ({marquee}), bote con los pinceles ({brush}), desenfocar a solarizar con el tampón de clonar y el pincel corrector ({retouch})"), marquee && brush && retouch && single));
    }
    // «Pinceles»: the new brushes follow a pressure pen; the paper's grain and the dabs' scatter.
    {
        let presets = crate::studio::BRUSH_PRESETS;
        let pen = presets.len() >= 16 && presets[6..].iter().all(|b| b.pen.is_some() && b.spacing.is_some());
        let mut names: Vec<&str> = presets.iter().map(|b| b.name).collect();
        names.sort();
        names.dedup();
        let unique = names.len() == presets.len();
        let paint = |grain: f32, scatter: f32| -> (u64, u32) {
            let Some(mut pm) = tiny_skia::Pixmap::new(220, 120) else { return (0, 0) };
            pm.fill(tiny_skia::Color::WHITE);
            let mut sb = crate::raster::StrokeBuf::new(pm.clone());
            let bp = crate::raster::BrushParams { size: 20.0, hardness: 0.6, opacity: 1.0, flow: 1.0, spacing: 0.1, color: Rgba::BLACK, mode: crate::raster::BrushMode::Paint, strength: 1.0, pen: None, grain, scatter };
            for i in 0..30 {
                crate::raster::stroke_to(&mut pm, &mut sb, 20.0 + i as f32 * 6.0, 60.0, &bp, &|_, _| 1.0);
            }
            let mut ink = 0u64;
            let (mut top, mut bottom) = (u32::MAX, 0u32);
            for y in 0..pm.height() {
                for x in 0..pm.width() {
                    let d = 255 - pm.pixel(x, y).map(|p| p.demultiply().red()).unwrap_or(255) as u64;
                    ink += d;
                    if d > 40 {
                        top = top.min(y);
                        bottom = bottom.max(y);
                    }
                }
            }
            (ink, bottom.saturating_sub(top))
        };
        let (plain, tall) = paint(0.0, 0.0);
        let (grainy, _) = paint(0.5, 0.0);
        let (_, scattered) = paint(0.0, 0.5);
        out.push((format!("Pinceles: {} pinceles ({unique}), los nuevos siguen la presión del lápiz ({pen}); el grano deja ver el papel ({grainy} de {plain}) y la dispersión ensancha el trazo ({tall} → {scattered} px)", presets.len()), pen && unique && grainy < plain * 9 / 10 && scattered > tall + 4));
    }
    // A guide snaps to what the Lienzo snaps to (an object's edge).
    {
        let mut tab = crate::pennodes::check_tab();
        let r = rect_node(&mut tab, 100.0, 80.0, 50.0, 40.0);
        tab.insert(0, r);
        let mut o = crate::snapping::SnapOpts::none();
        o.bounds = true;
        let t = crate::snapping::snap_targets(&tab, 0, &[], &o, false);
        let across = t.snap_axis(true, 101.5, 4.0, f64::INFINITY, 90.0).map(|(v, k, _)| (v, k));
        let down = t.snap_axis(false, 118.0, 4.0, f64::INFINITY, 120.0).map(|(v, k, _)| (v, k));
        let far = t.snap_axis(true, 125.0, 4.0, f64::INFINITY, 90.0);
        let ok = across.is_some_and(|(v, _)| (v - 100.0).abs() < 1e-9) && down.is_some_and(|(v, _)| (v - 120.0).abs() < 1e-9) && far.is_none();
        out.push((format!("las guías se ajustan a lo que ajusta el Lienzo: {across:?}, {down:?}"), ok));
    }
    // An object anchored with its paragraph: chosen as text there, and the paragraph's alignment
    // and space before move it.
    {
        let mut tab = crate::pennodes::check_tab();
        let (fid, sid) = frame_tab(&mut tab, &["Primer párrafo de prueba.", "Segundo párrafo."], 12.0, (40.0, 40.0, 300.0, 240.0));
        let r = rect_node(&mut tab, 300.0, 250.0, 60.0, 30.0);
        let oid = r.id;
        tab.insert(0, r);
        lay(&mut tab, fonts);
        let anchored = crate::anchors::anchor_paragraph(&mut tab.doc, oid, sid, 0, true);
        lay(&mut tab, fonts);
        let spot = tab.layouts.get(&sid).and_then(|l| l.object_rect(1));
        let hit = spot.and_then(|(node, rr)| tab.layouts.get(&sid).and_then(|l| l.hit(node, rr.center())));
        // Chosen with the text round it, all of it is in the selection.
        let covered = spot.is_some_and(|(_, o)| tab.layouts.get(&sid).is_some_and(|l| l.selection_rects((0, 3), (2, 2)).iter().any(|(n, r)| *n == fid && (r.y0 - o.y0).abs() < 0.5 && (r.y1 - o.y1).abs() < 0.5 && r.width() >= o.width() - 0.5)));
        let as_text = hit == Some((1, 0)) && spot.is_some_and(|(n, _)| n == fid);
        let bounds = |tab: &DocTab| tab.doc.get(oid).and_then(|n| n.page_bounds()).unwrap_or(Rect::ZERO);
        let left = bounds(&tab);
        let set = |tab: &mut DocTab, f: &dyn Fn(&mut ParaFmt)| {
            if let Some(p) = tab.doc.story_mut(sid).and_then(|s| s.paras.get_mut(1)) {
                f(&mut p.fmt);
            }
        };
        set(&mut tab, &|p| p.align = Align::Center);
        lay(&mut tab, fonts);
        let centred = bounds(&tab);
        set(&mut tab, &|p| p.space_before = 30.0);
        lay(&mut tab, fonts);
        let lower = bounds(&tab);
        let centre_ok = (centred.center().x - 190.0).abs() < 1.5 && centred.center().x > left.center().x + 20.0;
        let space_ok = (lower.y0 - centred.y0 - 30.0).abs() < 1.0;
        out.push((format!("un objeto anclado con su párrafo se elige como texto ({as_text}, {covered}), se centra ({:.1} pt) y baja con el espacio antes ({:.1} pt)", centred.center().x, lower.y0 - centred.y0), anchored && as_text && covered && centre_ok && space_ok));
    }
    // An object anchored to a text frame with a wrap: the frame taken to another Lienzo, it goes
    // too and the text wraps round it at once (it used to need choosing again).
    {
        let nd = crate::sample::NewDoc {
            title: "Dos".into(),
            kind: DocKind::Vector,
            w: 400.0,
            h: 300.0,
            pages: 2,
            facing: false,
            margins: 0.0,
            columns: 1,
            gutter: 0.0,
            bleed: 0.0,
            dpi: 300.0,
            unit: Unit::Pt,
            color: ColorMode::Rgb,
            profile: None,
            transparent: false,
        };
        let mut tab = DocTab::new(crate::sample::new_document(&nd), None);
        let words = "Un texto con bastantes palabras para llenar varias líneas de la caja y ver cómo rodea al objeto que lleva anclado encima, línea tras línea, hasta el final.";
        let (fid, sid) = frame_tab(&mut tab, &[words, words], 12.0, (40.0, 40.0, 300.0, 220.0));
        let mut r = rect_node(&mut tab, 120.0, 70.0, 70.0, 50.0);
        r.wrap = WrapMode::Box;
        r.wrap_offset = 4.0;
        let oid = r.id;
        tab.insert(0, r);
        lay(&mut tab, fonts);
        let anchored = crate::anchors::anchor_frame(&mut tab.doc, oid, fid);
        lay(&mut tab, fonts);
        // The lines as laid out (frame's own units).
        let lines = |tab: &DocTab| -> Vec<(i64, i64, i64)> {
            tab.layouts.get(&sid).and_then(|l| l.frames.first()).map(|f| f.lines.iter().map(|l| ((l.top * 10.0).round() as i64, (l.carets.first().copied().unwrap_or(0.0) * 10.0).round() as i64, (l.carets.last().copied().unwrap_or(0.0) * 10.0).round() as i64)).collect()).unwrap_or_default()
        };
        let before = lines(&tab);
        // The object covers 80..150 across and 30..80 down in the frame (4 pt round it): the lines
        // there leave it free.
        let wrapped = tab.layouts.get(&sid).and_then(|l| l.frames.first()).is_some_and(|f| {
            let band: Vec<_> = f.lines.iter().filter(|l| l.bottom > 30.0 && l.top < 80.0).collect();
            !band.is_empty() && band.iter().all(|l| l.carets.iter().all(|x| *x <= 76.5 || *x >= 153.5))
        });
        // The frame to the second Lienzo, where it was on the first.
        let moved = crate::ops::remove_nodes(&mut tab.doc, &[fid]);
        if let Some(l) = tab.doc.pages.get_mut(1).and_then(|p| p.layers.get_mut(0)) {
            l.children.extend(moved);
        }
        lay(&mut tab, fonts);
        let on_second = tab.doc.find(oid).is_some_and(|p| p.page == 1);
        let after = lines(&tab);
        let same = !before.is_empty() && before == after;
        out.push((format!("un objeto anclado a una caja con ajuste de texto va con ella a otro Lienzo ({on_second}) y el texto lo sigue rodeando enseguida ({same})"), anchored && wrapped && on_second && same));
    }
    out
}
