//! Self-checks of the requests of 24 December 2026 (second round): a bent artistic text keeps its
//! Silueta; «Crear contornos» of a bent shape or text gives the bent outline; «Relleno texto 1»
//! takes any paint and its own opacity, and «Fondo marco 1» its opacity; Capas moves objects from
//! layer to layer (the arrows and a drop); Deck draws each view with its paper and every layer it
//! shows; Chart's title goes along any side and its legend's marks take other shapes and sizes.

use crate::app::DocTab;
use crate::model::*;
use crate::text::FontDb;
use kurbo::{Affine, ParamCurveNearest, Rect, Shape as _};

/// Page 1 of `tab` drawn at `scale` pixels a point, on its paper.
fn render(tab: &DocTab, fonts: &FontDb, scale: f64) -> Option<tiny_skia::Pixmap> {
    let ctx = crate::render::Ctx { doc: &tab.doc, fonts, layouts: &tab.layouts, outline: false, draft: false, page_number: std::cell::Cell::new(None), grid: None, stitches: false };
    crate::render::render_page_image(&ctx, &tab.doc.pages[0], scale, false)
}

/// A page with one text `s` of `size` points (artistic unless `frame`), set up by `setup`.
fn text_tab(fonts: &FontDb, s: &str, size: f64, frame: bool, setup: impl FnOnce(&mut Node)) -> (DocTab, u64) {
    let mut tab = crate::pennodes::check_tab();
    let cf = CharFmt { family: crate::text::DEFAULT_FAMILY.into(), style: "Bold".into(), size, color: Rgba::BLACK, ..CharFmt::default() };
    let (mut n, _) = crate::sample::text_node(&mut tab.doc, "Texto", 30.0, 60.0, 340.0, 180.0, vec![Para::new(s, "[Párrafo básico]", cf, ParaFmt::default())], 1);
    if let Kind::Text(t) = &mut n.kind {
        if !frame {
            t.kind = TextKind::Artistic;
        }
    }
    setup(&mut n);
    let id = n.id;
    tab.insert(0, n);
    tab.relayout(fonts);
    // An artistic text takes the size of its letters once laid out: its warp spreads over them.
    tab.touch();
    tab.relayout(fonts);
    (tab, id)
}

/// Pixels of `pm` that aren't the white paper.
fn inked(pm: &tiny_skia::Pixmap) -> usize {
    pm.pixels().iter().filter(|p| {
        let c = p.demultiply();
        c.red().min(c.green()).min(c.blue()) < 200
    })
    .count()
}

/// The shortest distance from `p` to the outline `path` (flattened finely).
fn distance(path: &kurbo::BezPath, p: kurbo::Point) -> f64 {
    let mut best = f64::MAX;
    let (mut last, mut start) = (kurbo::Point::ZERO, kurbo::Point::ZERO);
    kurbo::flatten(path.elements().iter().copied(), 0.01, |el| match el {
        kurbo::PathEl::MoveTo(q) => {
            last = q;
            start = q;
        }
        kurbo::PathEl::LineTo(q) => {
            best = best.min(kurbo::Line::new(last, q).nearest(p, 1e-6).distance_sq.sqrt());
            last = q;
        }
        kurbo::PathEl::ClosePath => {
            best = best.min(kurbo::Line::new(last, start).nearest(p, 1e-6).distance_sq.sqrt());
            last = start;
        }
        _ => {}
    });
    best
}

pub fn selftest_checks(fonts: &FontDb) -> Vec<(String, bool)> {
    let mut out = vec![];
    let arc = || Warp { kind: WarpKind::Arc, bend: 0.6, ..Default::default() };
    // A bent artistic text keeps its Silueta (its steps round the bent letters).
    {
        let contour = Contour { dir: 0, steps: 3, offset: 4.0, corners: 1, fill: Rgba::hex(0xFF2D55), stroke: Rgba::hex(0xFF2D55) };
        let (with, wid) = text_tab(fonts, "Silueta", 60.0, false, |n| {
            n.vfx.warp = Some(arc());
            n.vfx.contour = Some(contour.clone());
        });
        let (without, _) = text_tab(fonts, "Silueta", 60.0, false, |n| n.vfx.warp = Some(arc()));
        let (a, b) = (render(&with, fonts, 1.0).map(|p| inked(&p)).unwrap_or(0), render(&without, fonts, 1.0).map(|p| inked(&p)).unwrap_or(0));
        let kept = with.doc.get(wid).is_some_and(|n| n.vfx.contour.is_some() && n.vfx.warps());
        let svg = crate::export::svg_page(&with, 0);
        let svg_ok = svg.contains("fill-rule=\"evenodd\"");
        out.push((format!("silueta en texto deformado: se dibuja ({a} px con ella, {b} sin ella), sigue en el texto ({kept}) y sale en SVG ({svg_ok})"), a as f64 > b as f64 * 1.25 && b > 0 && kept && svg_ok));
    }
    // «Crear contornos» of a bent rectangle: a path of its bent outline, nothing left to bend it.
    {
        let mut tab = crate::pennodes::check_tab();
        let id = tab.doc.new_id();
        let mut n = Node::new(id, "Rectángulo", Kind::Shape(ShapeData { geom: Geom::Rect { w: 200.0, h: 100.0, r: 0.0, rc: None, ck: None }, fill: Paint::Solid(Rgba::BLACK), stroke: StrokeStyle::default(), xf: Xf::translate(50.0, 50.0), frame: false }));
        n.vfx.warp = Some(arc());
        tab.insert(0, n.clone());
        let lb = match &n.kind {
            Kind::Shape(s) => s.local_bounds(),
            _ => Rect::ZERO,
        };
        let raw = match &n.kind {
            Kind::Shape(s) => s.geom.to_bez(),
            _ => kurbo::BezPath::new(),
        };
        let res = crate::ops::outlined(&tab, &n, false);
        let (is_path, unbent, close, curves, lines) = match res.as_ref().map(|m| (&m.kind, m.vfx.warps())) {
            Some((Kind::Shape(ShapeData { geom: Geom::Path(p), .. }), w)) => {
                let path = p.to_bez();
                // Points of the bent outline, worked out very finely, all on the new path.
                let fine = n.vfx.warp_path_with(&raw, lb, 0.001, 0.5);
                let mut worst: f64 = 0.0;
                for (k, el) in fine.elements().iter().enumerate() {
                    if k % 7 != 0 {
                        continue;
                    }
                    if let kurbo::PathEl::LineTo(q) | kurbo::PathEl::MoveTo(q) = el {
                        worst = worst.max(distance(&path, *q));
                    }
                }
                let curves = path.elements().iter().filter(|e| matches!(e, kurbo::PathEl::CurveTo(..))).count();
                let lines = path.elements().iter().filter(|e| matches!(e, kurbo::PathEl::LineTo(..))).count();
                (true, !w, worst, curves, lines)
            }
            _ => (false, false, f64::MAX, 0, 0),
        };
        // Its bent top and bottom are a few Bézier curves (2026-12-26), its sides (straight under
        // an arc) two lines: no long run of short straight pieces.
        out.push((
            format!("crear contornos de una forma deformada: un trazado ({is_path}) sin deformación ({unbent}) que sigue la forma deformada a {close:.3} pt como mucho, con {curves} curvas y {lines} rectas"),
            is_path && unbent && close < 0.1 && (2..=12).contains(&curves) && lines <= 2,
        ));
        // A bent rectangle's outline under each warp: within a hair of it, with few nodes.
        {
            let mut worst_d: f64 = 0.0;
            let mut most = 0usize;
            for kind in [WarpKind::Arc, WarpKind::Flag, WarpKind::Wave, WarpKind::Fisheye, WarpKind::Twist, WarpKind::Inflate, WarpKind::Rise] {
                let mut m = n.clone();
                m.vfx.warp = Some(Warp { kind, bend: 0.5, ..Default::default() });
                let bent = m.vfx.warp_path_exact(&raw, lb);
                let fine = m.vfx.warp_path_with(&raw, lb, 0.001, 0.5);
                for (k, el) in fine.elements().iter().enumerate() {
                    if k % 5 == 0 {
                        if let kurbo::PathEl::LineTo(q) | kurbo::PathEl::MoveTo(q) = el {
                            worst_d = worst_d.max(distance(&bent, *q));
                        }
                    }
                }
                most = most.max(bent.elements().len());
            }
            out.push((format!("contornos de 7 deformaciones de un rectángulo: a {worst_d:.3} pt como mucho, {most} nodos como mucho"), worst_d < 0.15 && most <= 60));
        }
    }
    // «Crear contornos» of a bent text: its letters bent, as they're drawn.
    {
        let (tab, id) = text_tab(fonts, "Arco", 60.0, false, |n| n.vfx.warp = Some(arc()));
        let n = tab.doc.get(id).cloned();
        let ok = n.as_ref().and_then(|n| {
            let Kind::Text(t) = &n.kind else { return None };
            let fl = tab.layouts.get(&t.story)?.frame(n.id)?;
            let rect = Rect::new(0.0, 0.0, t.w, t.h);
            let drawn = t.xf.a().transform_rect_bbox(crate::textfx::letters(fl, n, rect).bounding_box());
            let m = crate::ops::outlined(&tab, n, false)?;
            let Kind::Shape(ShapeData { geom: Geom::Path(p), .. }) = &m.kind else { return None };
            let b = p.to_bez().bounding_box();
            let d = (b.x0 - drawn.x0).abs().max((b.y0 - drawn.y0).abs()).max((b.x1 - drawn.x1).abs()).max((b.y1 - drawn.y1).abs());
            Some(d)
        });
        out.push((format!("crear contornos de un texto deformado: sus letras como se ven deformadas (diferencia de su caja: {:.2} pt)", ok.unwrap_or(f64::MAX)), ok.is_some_and(|d| d < 1.0)));
    }
    // «Relleno texto 1»: a gradient over all the letters, and its own opacity.
    {
        let grad = Gradient::linear(Rgba::hex(0xFF0000), Rgba::hex(0x0000FF));
        let (tab, _) = text_tab(fonts, "MMMMM", 60.0, false, |n| {
            if let Kind::Text(t) = &mut n.kind {
                t.opts.letters_paint = Some(Paint::Linear(grad));
            }
        });
        let pm = render(&tab, fonts, 1.0);
        // The ink's colour at the letters' left and right ends.
        let side = |pm: &tiny_skia::Pixmap, left: bool| -> (u64, u64) {
            let xs: Vec<u32> = (0..pm.width()).filter(|x| (0..pm.height()).any(|y| pm.pixel(*x, y).is_some_and(|p| p.demultiply().green() < 150))).collect();
            let (Some(a), Some(b)) = (xs.first(), xs.last()) else { return (0, 0) };
            let span = (b - a).max(1);
            let (x0, x1) = if left { (*a, a + span / 6) } else { (b - span / 6, *b) };
            let (mut r, mut bl) = (0u64, 0u64);
            for x in x0..=x1 {
                for y in 0..pm.height() {
                    if let Some(p) = pm.pixel(x, y).map(|p| p.demultiply()).filter(|p| p.green() < 150) {
                        r += p.red() as u64;
                        bl += p.blue() as u64;
                    }
                }
            }
            (r, bl)
        };
        let ok_grad = pm.as_ref().is_some_and(|pm| {
            let (lr, lb) = side(pm, true);
            let (rr, rb) = side(pm, false);
            lr > lb * 2 && rb > rr * 2
        });
        let (half, _) = text_tab(fonts, "MMM", 60.0, false, |n| {
            if let Kind::Text(t) = &mut n.kind {
                t.opts.letters_mix.opacity = 0.5;
            }
        });
        let darkest = render(&half, fonts, 1.0).map(|pm| pm.pixels().iter().map(|p| p.demultiply().red()).min().unwrap_or(255)).unwrap_or(0);
        let svg = crate::export::svg_page(&tab, 0);
        let svg_ok = svg.contains("linearGradient") && crate::export::svg_page(&half, 0).contains("opacity=\"0.500\"");
        out.push((format!("relleno texto 1: un degradado sobre todas las letras ({ok_grad}), su opacidad al 50 % (lo más oscuro: {darkest}) y en SVG ({svg_ok})"), ok_grad && (100..=160).contains(&darkest) && svg_ok));
    }
    // «Fondo marco 1» with its own opacity.
    {
        let (tab, id) = text_tab(fonts, "a", 24.0, true, |n| {
            if let Kind::Text(t) = &mut n.kind {
                t.fill = Paint::Solid(Rgba::BLACK);
            }
            n.fill_opacity = 0.5;
        });
        let grey = tab.doc.get(id).and_then(|n| n.page_bounds()).and_then(|b| render(&tab, fonts, 1.0).and_then(|pm| pm.pixel((b.x1 - 10.0) as u32, (b.y1 - 10.0) as u32)).map(|p| p.demultiply().red()));
        out.push((format!("fondo marco 1 con su opacidad: al 50 % se ve gris ({grey:?})"), grey.is_some_and(|g| (110..=145).contains(&g))));
    }
    // Capas: ↑ at the top of a layer goes into the one above, ↓ back; a drop into a layer.
    {
        let mut tab = crate::pennodes::check_tab();
        let l2 = tab.doc.new_id();
        tab.doc.pages[0].layers.push(Node::new(l2, "Capa 2", Kind::Group));
        let l1 = tab.doc.pages[0].layers[0].id;
        let shape = |tab: &mut DocTab, name: &str| {
            let id = tab.doc.new_id();
            tab.doc.pages[0].layers[0].children.push(Node::new(id, name, Kind::Shape(ShapeData { geom: Geom::Rect { w: 20.0, h: 20.0, r: 0.0, rc: None, ck: None }, fill: Paint::Solid(Rgba::BLACK), stroke: StrokeStyle::default(), xf: Xf::default(), frame: false })));
            id
        };
        let (a, b) = (shape(&mut tab, "A"), shape(&mut tab, "B"));
        let layer_of = |tab: &DocTab, id: u64| tab.doc.find(id).map(|p| (tab.doc.pages[0].layers[p.idx[0]].id, p.idx.get(1).copied().unwrap_or(0)));
        // B is A's top: up goes into «Capa 2».
        crate::ops::arrange_ids(&mut tab, &[b], 1);
        let up = layer_of(&tab, b) == Some((l2, 0));
        crate::ops::arrange_ids(&mut tab, &[b], -1);
        let down = layer_of(&tab, b) == Some((l1, 1));
        // A dropped on «Capa 2».
        crate::studio2::move_in_layers_of(&mut tab, &[a], l2, crate::studio2::LayerDrop::Into);
        let dropped = layer_of(&tab, a).map(|x| x.0) == Some(l2);
        let refused = !crate::studio2::can_move_in_layers(&tab, &[l1], l2);
        out.push((format!("capas: un objeto pasa a la capa de arriba ({up}) y vuelve ({down}); soltado en otra capa va a ella ({dropped}); una capa no se suelta así ({refused})"), up && down && dropped && refused));
    }
    // Deck: a view drawn whole shows the paper and every layer it shows, not only the top one.
    {
        let mut tab = crate::pennodes::check_tab();
        tab.doc.pages[0].bg = Some(Rgba::WHITE);
        let l2 = tab.doc.new_id();
        tab.doc.pages[0].layers.push(Node::new(l2, "Capa 2", Kind::Group));
        let rect = |tab: &mut DocTab, layer: usize, x: f64, c: u32| {
            let id = tab.doc.new_id();
            tab.doc.pages[0].layers[layer].children.push(Node::new(id, "R", Kind::Shape(ShapeData { geom: Geom::Rect { w: 100.0, h: 100.0, r: 0.0, rc: None, ck: None }, fill: Paint::Solid(Rgba::hex(c)), stroke: StrokeStyle::default(), xf: Xf::translate(x, 100.0), frame: false })));
        };
        rect(&mut tab, 0, 40.0, 0xFF0000);
        rect(&mut tab, 1, 260.0, 0x0000FF);
        tab.touch();
        tab.relayout(fonts);
        let d = crate::deck::Deck { aspect: 4.0 / 3.0, ..Default::default() };
        let f = crate::deck::DeckFrame { page: 0, cx: 200.0, cy: 150.0, w: 400.0, ..Default::default() };
        let pm = crate::deckview::compose(&tab, fonts, &d, &f, 400, 300);
        let at = |pm: &tiny_skia::Pixmap, x: u32, y: u32| pm.pixel(x, y).map(|p| p.demultiply()).map(|p| (p.red(), p.green(), p.blue()));
        let (red, blue, paper) = match &pm {
            Some(pm) => (at(pm, 90, 150), at(pm, 310, 150), at(pm, 200, 30)),
            None => (None, None, None),
        };
        let ok = red.is_some_and(|c| c.0 > 200 && c.2 < 60) && blue.is_some_and(|c| c.2 > 200 && c.0 < 60) && paper.is_some_and(|c| c.0 > 240 && c.1 > 240 && c.2 > 240);
        out.push((format!("deck: cada vista con su papel ({paper:?}) y todas sus capas (abajo {red:?}, arriba {blue:?})"), ok));
    }
    // Chart: the title along each side, the legend centred, its marks of other shapes and sizes.
    {
        use crate::chart::{Chart, ChartKind, KeyMark, LegendPos, Part, TitlePos};
        let build = |f: &dyn Fn(&mut Chart)| {
            let mut c = Chart::new(ChartKind::Column);
            c.title = "Ventas".into();
            f(&mut c);
            c.build(fonts)
        };
        let top = build(&|_| {});
        let left = build(&|c| c.title_pos = TitlePos::Left);
        let right = build(&|c| c.title_pos = TitlePos::Right);
        let bottom = build(&|c| c.title_pos = TitlePos::Bottom);
        let title_of = |b: &crate::chart::Built| b.regions.iter().find(|r| r.part == Part::Title).map(|r| r.rect);
        let upright = left.plot.x0 > top.plot.x0 + 5.0 && right.plot.x1 < top.plot.x1 - 5.0 && bottom.plot.y1 < top.plot.y1 - 5.0 && left.plot.y0 < top.plot.y0;
        let turned = title_of(&left).is_some_and(|r| r.height() > r.width()) && title_of(&right).is_some_and(|r| r.height() > r.width());
        let centred = build(&|c| {
            c.legend = LegendPos::TopCenter;
            c.finish.title_align = crate::chart::chartfinish::TitleAlign::Left;
        });
        let keys = |b: &crate::chart::Built| b.regions.iter().filter(|r| matches!(r.part, Part::LegendEntry(_))).map(|r| r.rect).reduce(|a, r| a.union(r));
        let mid = keys(&centred).is_some_and(|k| (k.center().x - centred.plot.center().x).abs() < 30.0);
        let big = build(&|c| {
            c.finish.key_mark = KeyMark::Star;
            c.finish.key_size = 220.0;
        });
        let grown = big.plot.y0 > top.plot.y0 + 2.0;
        out.push((format!("gráfico: título a la izquierda, derecha y abajo ({upright}), en vertical a los lados ({turned}); leyenda arriba centrada ({mid}); marcas en estrella más grandes ({grown})"), upright && turned && mid && grown));
    }
    let _ = Affine::IDENTITY;
    out
}
