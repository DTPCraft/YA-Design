//! Operations on objects, layers and pages that the menus, panels and keys run.

use crate::app::{App, DocTab, Persona};
use crate::menus::{AlignTo, Fit};
use crate::model::*;
use crate::tools::duplicate_stories;
use kurbo::{Affine, Point};

/// Selected nodes in stacking order (bottom first) with where they are.
pub fn sel_in_order(tab: &DocTab) -> Vec<(u64, NodePath)> {
    let mut v: Vec<(u64, NodePath)> = tab.sel.iter().filter_map(|id| tab.doc.find(*id).map(|p| (*id, p))).collect();
    v.sort_by(|a, b| (a.1.master, a.1.page, a.1.idx.clone()).cmp(&(b.1.master, b.1.page, b.1.idx.clone())));
    v
}

/// Takes nodes out of the document; returns them bottom first.
pub fn remove_nodes(doc: &mut Document, ids: &[u64]) -> Vec<Node> {
    let mut paths: Vec<NodePath> = ids.iter().filter_map(|id| doc.find(*id)).collect();
    paths.sort_by(|a, b| (a.master, a.page, a.idx.clone()).cmp(&(b.master, b.page, b.idx.clone())));
    let mut out = vec![];
    for p in paths.iter().rev() {
        if let Some((list, i)) = doc.siblings_mut(p) {
            if i < list.len() {
                out.push(list.remove(i));
            }
        }
    }
    out.reverse();
    out
}

/// Drops stories no frame shows any more, and removed frames from stories.
pub fn tidy_stories(doc: &mut Document) {
    let mut alive = std::collections::HashSet::new();
    doc.all_nodes(&mut |n| {
        if matches!(n.kind, Kind::Text(_)) {
            alive.insert(n.id);
        }
    });
    // The texts inside symbols (kept once, not on any Lienzo) keep their stories too.
    for n in doc.symbols.iter().flat_map(|s| s.nodes.iter()) {
        n.walk(&mut |c| {
            if matches!(c.kind, Kind::Text(_)) {
                alive.insert(c.id);
            }
        });
    }
    for s in &mut doc.stories {
        s.frames.retain(|f| alive.contains(f));
    }
    doc.stories.retain(|s| !s.frames.is_empty());
}

/// «Contornear trazado» of one line: the area it covers (dashes, patterns, arrowheads and
/// variable widths as drawn) as one clean outline of few curves, in its own units, cut to the
/// inside or outside of the closed shape it follows when it is drawn there.
pub fn line_outline(local: &kurbo::BezPath, st: &StrokeStyle, closed: bool) -> Option<kurbo::BezPath> {
    // Worked out 16 times larger: the line's round ends and joins and its curves come out
    // within a hundredth of a point of the exact outline (the stroker works to a quarter of a
    // unit).
    const K: f64 = 16.0;
    let mut big = local.clone();
    big.apply_affine(Affine::scale(K));
    let mut bst = st.clone();
    bst.width *= K;
    let mut area = crate::strokes::stroke_area(&big, &bst, 1.0, closed)?;
    area.apply_affine(Affine::scale(1.0 / K));
    for (m, _) in crate::strokes::marker_shapes(local, st, closed) {
        area.extend(m);
    }
    let align = if closed {
        match st.align {
            StrokeAlign::Inside => 1,
            StrokeAlign::Outside => 2,
            _ => 0,
        }
    } else {
        0
    };
    let clean = crate::booleans::clean_stroke_outline(&area, Some(local), align, st.width.max(0.01));
    (!clean.elements().is_empty()).then_some(clean)
}

/// «Crear contornos» of a figure: its outline as it is, except the runs of many short straight
/// pieces some figures are drawn with (ornamental corners and the like), fitted with few curves
/// within a hair of them.
pub fn shape_outline(g: &Geom) -> kurbo::BezPath {
    let b = g.to_bez();
    let bb = kurbo::Shape::bounding_box(&b);
    let tol = (bb.width().max(bb.height()) * 0.0004).clamp(0.002, 0.04);
    let mut out = kurbo::BezPath::new();
    // Each outline on its own: fitted only when that leaves clearly fewer nodes.
    let mut pieces: Vec<kurbo::BezPath> = vec![];
    for el in b.elements() {
        if matches!(el, kurbo::PathEl::MoveTo(_)) || pieces.is_empty() {
            pieces.push(kurbo::BezPath::new());
        }
        if let Some(p) = pieces.last_mut() {
            p.push(*el);
        }
    }
    for p in pieces {
        let fitted = crate::curvefit::fit(&p, tol);
        let keep = if crate::curvefit::node_count(&fitted) * 5 < crate::curvefit::node_count(&p) * 4 { fitted } else { p };
        out.extend(keep);
    }
    out
}

/// How far (points) a motif's bent piece may stray when drawn again with few nodes.
const MOTIF_FIT: f64 = 0.06;

/// A bent piece of a motif (flattened as finely as the Lienzo draws it: thousands of tiny straight
/// pieces) drawn again with few nodes — Bézier curves fitted within `MOTIF_FIT`, its corners kept
/// sharp (asked for on 2026-12-29: «Crear contornos» of a motif left runs of straight lines).
fn fewer_nodes(b: kurbo::BezPath) -> kurbo::BezPath {
    let fitted = crate::curvefit::fit(&b, MOTIF_FIT);
    if !fitted.elements().is_empty() && crate::curvefit::node_count(&fitted) < crate::curvefit::node_count(&b) {
        fitted
    } else {
        b
    }
}

/// A line's motif as objects of their own, where the Lienzo draws it (src/motifbend.rs), in the
/// page's units: each bent piece a path with its paint (with few nodes, fitted with curves), each
/// placed copy its shapes with their fills and lines.
fn motif_nodes(s: &ShapeData, m: &Motif) -> Vec<Node> {
    use crate::motifbend::MotifPiece;
    let tint = if m.tint && !s.stroke.paint.is_none() { Some(&s.stroke.paint) } else { None };
    let paints = crate::paints::shape_paints(&m.shapes, tint);
    let a = s.xf.a();
    let tol = 0.01 / a.determinant().abs().sqrt().max(1e-9);
    let shape = |bez: &kurbo::BezPath, fill: Paint, stroke: StrokeStyle| Node::new(0, "Motivo", Kind::Shape(ShapeData { geom: Geom::Path(VPath::from_bez(bez)), fill, stroke, xf: Xf::default(), frame: false }));
    let mut out = vec![];
    for piece in crate::motifbend::motif_pieces(&s.geom.to_bez(), &s.stroke, m, tol) {
        match piece {
            MotifPiece::Bent(mut b, si, outline) => {
                let Some(p) = paints.get(si).and_then(|(fill, line)| if outline { line.clone() } else { Some(fill.clone()) }) else { continue };
                b.apply_affine(a);
                out.push(shape(&fewer_nodes(b), p, StrokeStyle::default()));
            }
            MotifPiece::Area(mut b, p, _) => {
                b.apply_affine(a);
                out.push(shape(&fewer_nodes(b), p, StrokeStyle::default()));
            }
            MotifPiece::Copy(xf) => {
                let k = (a * xf).determinant().abs().sqrt();
                for (sh, (fill, line)) in m.shapes.iter().zip(&paints) {
                    let mut p = sh.path.to_bez();
                    p.apply_affine(a * xf);
                    let stroke = match (&sh.stroke, line) {
                        (Some((_, w)), Some(lp)) => StrokeStyle { paint: lp.clone(), width: w * k, ..StrokeStyle::default() },
                        _ => StrokeStyle::default(),
                    };
                    out.push(shape(&p, fill.clone(), stroke));
                }
            }
        }
    }
    out
}

/// The document with every object but paragraph text (text frames) turned into plain outlines —
/// live shapes, effects, motifs, artistic text — as «Crear contornos» makes them: what other design
/// applications read best (asked for on 2026-12-27 for files of other applications: AI, CDR, CMX,
/// SVG and the other vector formats).
pub(crate) fn outlined_tab(tab: &DocTab, fonts: &crate::text::FontDb) -> DocTab {
    fn all(t: &DocTab, n: &Node) -> Node {
        if matches!(&n.kind, Kind::Text(x) if x.kind == TextKind::Frame) {
            return n.clone();
        }
        // A figure becomes a path; a path keeps a plain line (other applications draw it), and
        // the lines they can't draw become outlines.
        let is_path = matches!(&n.kind, Kind::Shape(s) if matches!(s.geom, Geom::Path(_))) && n.vfx.contour.is_none() && !n.vfx.warps() && n.vfx.extrude.is_none();
        if is_path {
            return special_lines_outlined(n.clone());
        }
        if let Some(m) = outlined(t, n, false) {
            return special_lines_outlined(m);
        }
        let mut c = n.clone();
        if matches!(n.kind, Kind::Group) {
            c.children = n.children.iter().map(|k| all(t, k)).collect();
        }
        c
    }
    let mut doc = tab.doc.clone();
    for (pi, page) in tab.doc.pages.iter().enumerate() {
        for (li, layer) in page.layers.iter().enumerate() {
            let kids: Vec<Node> = layer.children.iter().map(|k| all(tab, k)).collect();
            if let Some(l) = doc.pages.get_mut(pi).and_then(|p| p.layers.get_mut(li)) {
                l.children = kids;
            }
        }
    }
    // New parts get ids of their own.
    let mut next = doc.new_id();
    for p in &mut doc.pages {
        for l in &mut p.layers {
            l.walk_mut(&mut |x| {
                if x.id == 0 {
                    x.id = next;
                    next += 1;
                }
            });
        }
    }
    let mut out = DocTab::new(doc, None);
    out.relayout(fonts);
    out
}

/// «Crear contornos» of what is an outline already (a path) with a line: every part of the line
/// as an outline of its own, filled as the line was painted (asked for on 2026-12-28) — a motif's
/// copies and pieces (and the line under them when it shows), each of several lines, a brush's or
/// a plain line's area, the arrowheads and markers — over the object's fill, kept without the line
/// as an object of its own. Several parts come in a group that takes the object's opacity, blend
/// mode and effects. None without a line to turn.
fn line_parts_outlined(n: &Node) -> Option<Node> {
    let Kind::Shape(s) = &n.kind else { return None };
    let st = &s.stroke;
    if !st.visible() || matches!(s.geom, Geom::Table(_) | Geom::Chart(_) | Geom::Diagram(_) | Geom::Pack(_)) {
        return None;
    }
    let local = s.geom.to_bez();
    let closed_of = |b: &kurbo::BezPath| b.elements().iter().any(|e| matches!(e, kurbo::PathEl::ClosePath));
    let closed = closed_of(&local);
    // A part in the object's own units (placed as the object is), filled as its line was painted.
    let part = |name: &str, bez: &kurbo::BezPath, paint: Paint| -> Node {
        let mut m = Node::new(0, name, Kind::Shape(ShapeData { geom: Geom::Path(VPath::from_bez(bez)), fill: paint, stroke: StrokeStyle::default(), xf: s.xf.clone(), frame: false }));
        m.fill_opacity = n.stroke_opacity;
        m.fill_blend = n.stroke_blend;
        m
    };
    // The arrowheads and markers, in the line's paint.
    let marks = |parts: &mut Vec<Node>| {
        let mut b = kurbo::BezPath::new();
        for (m, _) in crate::strokes::marker_shapes(&local, st, closed) {
            b.extend(m);
        }
        if !b.elements().is_empty() {
            parts.push(part("Puntas", &b, st.paint.clone()));
        }
    };
    let mut parts: Vec<Node> = vec![];
    if let Some(m) = &st.motif {
        let mut plain = st.clone();
        plain.motif = None;
        // The line under the copies (its arrowheads with it), then the copies and pieces.
        let line = if m.keep_line { line_outline(&local, &plain, closed) } else { None };
        let with_line = line.is_some();
        if let Some(o) = line {
            parts.push(part("Línea", &o, plain.paint.clone()));
        }
        for mut p in motif_nodes(s, m) {
            p.fill_opacity = n.stroke_opacity;
            p.stroke_opacity = n.stroke_opacity;
            parts.push(p);
        }
        if !with_line {
            marks(&mut parts);
        }
    } else if !st.lines.is_empty() {
        for (i, (path, sub)) in crate::strokes::multi_lines(&local, st, closed).iter().enumerate() {
            if let Some(o) = line_outline(path, sub, closed_of(path)) {
                parts.push(part(&format!("Línea {}", i + 1), &o, sub.paint.clone()));
            }
        }
        marks(&mut parts);
    } else if let Some(o) = line_outline(&local, st, closed) {
        parts.push(part("Línea", &o, st.paint.clone()));
    }
    if parts.is_empty() {
        return None;
    }
    // The fill (with the fills and lines added over it, and what the shape holds) stays as an
    // object of its own, without the line.
    let keeps_fill = !matches!(s.fill, Paint::None) || !n.appearance.is_empty() || !n.children.is_empty();
    if !keeps_fill && parts.len() == 1 {
        // One part: the object itself becomes it.
        let mut one = parts.remove(0);
        let mut m = n.clone();
        m.kind = std::mem::replace(&mut one.kind, Kind::Group);
        m.fill_opacity = one.fill_opacity;
        m.fill_blend = one.fill_blend;
        m.stroke_opacity = 1.0;
        m.stroke_blend = Blend::Normal;
        m.stroke_blur = 0.0;
        return Some(m);
    }
    let mut g = Node::new(0, &n.name, Kind::Group);
    g.expanded = false;
    g.visible = n.visible;
    g.locked = n.locked;
    g.opacity = n.opacity;
    g.blend = n.blend;
    g.effects = n.effects.clone();
    g.mask = n.mask.clone();
    g.vfx.fade = n.vfx.fade.clone();
    if keeps_fill {
        let mut f = n.clone();
        f.name = format!("{} (relleno)", n.name);
        f.opacity = 1.0;
        f.blend = Blend::Normal;
        f.effects = Effects::default();
        f.mask = None;
        f.vfx.fade = None;
        f.stroke_blur = 0.0;
        if let Kind::Shape(fs) = &mut f.kind {
            fs.stroke.paint = Paint::None;
            fs.stroke.motif = None;
            fs.stroke.lines.clear();
        }
        g.children.push(f);
    }
    g.children.extend(parts);
    Some(g)
}

/// For files of other applications (`outlined_tab`): the lines they can't draw by themselves —
/// motifs, several lines, brushes, arrowheads and markers — as outlines, in `n` and what it holds.
fn special_lines_outlined(n: Node) -> Node {
    if let Kind::Shape(s) = &n.kind {
        let special = matches!(s.geom, Geom::Path(_)) && (s.stroke.motif.is_some() && s.stroke.visible() || crate::exportcompat::needs_outline(&s.stroke));
        if special {
            if let Some(m) = line_parts_outlined(&n) {
                return m;
            }
        }
    }
    let mut n = n;
    if matches!(n.kind, Kind::Group) {
        n.children = std::mem::take(&mut n.children).into_iter().map(special_lines_outlined).collect();
    }
    n
}

/// What «Crear contornos» makes of an object (its new parts with id 0), or None when it has
/// nothing to turn into outlines: a text its letters' outlines, a figure a path keeping its line as
/// it is (a motif, several lines, a brush…), and a path its line's parts as outlines
/// (`line_parts_outlined`: the second time, asked for on 2026-12-28); with a contour (Silueta) a
/// group of the paths of its steps round its own (outside ones behind it); a blend (Mezcla, or
/// anything inside one: `in_blend`) a group of the paths of its objects and steps.
pub(crate) fn outlined(tab: &DocTab, n: &Node, in_blend: bool) -> Option<Node> {
    // An extrusion (a shape's or a text's): a group of its faces' paths round the object's own
    // outlines (src/textfx.rs).
    let extruded = n.vfx.extrude.is_some()
        && match &n.kind {
            Kind::Shape(s) => !matches!(s.geom, Geom::Table(_) | Geom::Chart(_) | Geom::Diagram(_) | Geom::Pack(_)),
            Kind::Text(_) => true,
            _ => false,
        };
    if extruded {
        let mut plain = n.clone();
        plain.vfx.extrude = None;
        let own = outlined(tab, &plain, in_blend).unwrap_or(plain);
        return crate::textfx::extrusion_outlined(tab, n, own);
    }
    let own: Node = match &n.kind {
        Kind::Text(t) => {
            let bez = text_outline(tab, n)?;
            let color = tab.doc.story(t.story).and_then(|s| s.paras.iter().find(|p| p.len() > 0).or(s.paras.first())).map(|p| p.fmt_at(0).color).unwrap_or(Rgba::BLACK);
            // «Relleno texto 1»'s own paint (a gradient…) and its opacity and blend mode, and the
            // fills and strokes added over the letters, on the outlines.
            let fill = t.opts.letters_paint.clone().unwrap_or(Paint::Solid(color));
            let mut m = Node::new(0, "Contornos de texto", Kind::Shape(ShapeData { geom: Geom::Path(VPath::from_bez(&bez)), fill, stroke: StrokeStyle::default(), xf: Xf::default(), frame: false }));
            m.fill_opacity = t.opts.letters_mix.opacity;
            m.fill_blend = t.opts.letters_mix.blend;
            m.appearance = n.appearance.clone();
            m.appearance_mix = n.appearance_mix.clone();
            m
        }
        Kind::Shape(s) if !matches!(s.geom, Geom::Table(_)) => {
            if matches!(s.geom, Geom::Path(_)) && n.vfx.contour.is_none() && !n.vfx.warps() {
                // An outline already: its line's parts as outlines (inside a blend, as it is).
                return if in_blend { None } else { line_parts_outlined(n) };
            }
            let mut m = n.clone();
            if let Kind::Shape(ms) = &mut m.kind {
                // Bent by an arc, an envelope or a perspective: a path of the shape as it's bent,
                // as exactly as can be (asked for on 2026-12-24), and nothing left to bend it.
                if n.vfx.warps() {
                    let raw = if matches!(ms.geom, Geom::Path(_)) { ms.geom.to_bez() } else { shape_outline(&s.geom) };
                    ms.geom = Geom::Path(VPath::from_bez(&n.vfx.warp_path_exact(&raw, s.local_bounds())));
                } else if !matches!(ms.geom, Geom::Path(_)) {
                    ms.geom = Geom::Path(VPath::from_bez(&shape_outline(&s.geom)));
                }
            }
            unbend(&mut m.vfx);
            m.vfx.contour = None;
            m
        }
        Kind::Group if n.blend_spec.is_some() || in_blend => {
            // The blend's objects and steps, as paths, in a group of their own.
            let mut g = n.clone();
            g.blend_spec = None;
            if g.name == "Mezcla" {
                g.name = "Grupo".into();
            }
            g.children = n.children.iter().map(|c| outlined(tab, c, true).unwrap_or_else(|| c.clone())).collect();
            return Some(g);
        }
        _ => return None,
    };
    let Some(c) = n.vfx.contour.as_ref() else { return Some(own) };
    // The contour's steps (fitted to few curves), coloured as drawn, round the object's own path:
    // worked out from the outline as exactly bent (Bézier curves, as «Crear contornos» gives the
    // object itself), never from its flattened drawing, whose short straight pieces became
    // straight stretches of the steps (2026-12-27).
    let (local, a, f0, s0, w) = match &n.kind {
        Kind::Text(t) => {
            let fl = tab.layouts.get(&t.story).and_then(|l| l.frame(n.id))?;
            // Round the letters as they're bent, when they are.
            let (letters, colour) = crate::contour::text_outline_exact(fl, n, kurbo::Rect::new(0.0, 0.0, t.w, t.h));
            (letters, t.xf.a(), colour, None, 0.0)
        }
        Kind::Shape(s) => {
            let raw = s.geom.to_bez();
            let local = if n.vfx.warps() { n.vfx.warp_path_exact(&raw, s.local_bounds()) } else { raw };
            (local, s.xf.a(), s.fill.main_color(), s.stroke.visible().then(|| s.stroke.paint.main_color()).flatten(), s.stroke.width)
        }
        _ => return Some(own),
    };
    let steps = crate::contour::fitted_steps(&local, c);
    let cols = crate::contour::colours_between(f0, s0, c, steps.len());
    let k = a.determinant().abs().sqrt();
    let step = |i: usize| -> Node {
        let mut p = steps[i].clone();
        p.apply_affine(a);
        let (f, o) = cols[i];
        let stroke = match o {
            Some(o) => StrokeStyle { join: Join::Round, ..StrokeStyle::solid(o, (w * k).max(0.1)) },
            None => StrokeStyle::default(),
        };
        Node::new(0, &format!("Paso {}", i + 1), Kind::Shape(ShapeData { geom: Geom::Path(VPath::from_bez(&p)), fill: f.map(Paint::Solid).unwrap_or(Paint::None), stroke, xf: Xf::default(), frame: false }))
    };
    let mut g = Node::new(0, &n.name, Kind::Group);
    g.expanded = false;
    if c.dir == 0 {
        g.children.extend((0..steps.len()).rev().map(step));
        g.children.push(own);
    } else {
        g.children.push(own);
        g.children.extend((0..steps.len()).map(step));
    }
    Some(g)
}

/// Objects `ids` one step forward (`k` 1) or back (−1) in the stack, or to the front (2) or the
/// back (−2) of their list. An object right inside a layer, at its top going forward (or at its
/// bottom going back), goes into the next layer that way, at its bottom (or its top); locked
/// layers are passed by (asked for on 2026-12-24).
pub(crate) fn arrange_ids(t: &mut DocTab, ids: &[u64], k: i32) {
    // Those in front first going forward, those behind first going back, so chosen objects next
    // to each other move together.
    let mut ids = ids.to_vec();
    ids.sort_by_key(|id| t.doc.find(*id).map(|p| (p.master, p.page, p.idx)));
    if k > 0 {
        ids.reverse();
    }
    for id in ids {
        let Some(p) = t.doc.find(id) else { continue };
        if k.abs() == 1 && p.idx.len() == 2 {
            let (li, ci) = (p.idx[0], p.idx[1]);
            if let Some(pg) = t.doc.page_list_mut(p.master).get_mut(p.page) {
                let count = pg.layers.get(li).map(|l| l.children.len()).unwrap_or(0);
                let at_end = if k > 0 { ci + 1 == count } else { ci == 0 };
                let next = if k > 0 { (li + 1..pg.layers.len()).find(|j| pg.layers[*j].is_group() && !pg.layers[*j].locked) } else { (0..li).rev().find(|j| pg.layers[*j].is_group() && !pg.layers[*j].locked) };
                if at_end && pg.layers[li].is_group() {
                    if let Some(to) = next {
                        let n = pg.layers[li].children.remove(ci);
                        if k > 0 {
                            pg.layers[to].children.insert(0, n);
                        } else {
                            pg.layers[to].children.push(n);
                        }
                        t.layer = Some(pg.layers[to].id);
                        continue;
                    }
                }
            }
        }
        if let Some((list, i)) = t.doc.siblings_mut(&p) {
            let n = list.remove(i);
            let j = match k {
                2 => list.len(),
                1 => (i + 1).min(list.len()),
                -1 => i.saturating_sub(1),
                _ => 0,
            };
            list.insert(j, n);
        }
    }
}

/// What bends an object (a warp, an envelope, a perspective) taken off it.
fn unbend(v: &mut VectorFx) {
    v.warp = None;
    v.envelope = None;
    v.perspective = None;
    v.envelope_kind = None;
}

/// Glyph outlines of a text frame as one path in page space; bent by its arc, envelope or
/// perspective as exactly as can be when it has one.
pub(crate) fn text_outline(tab: &DocTab, n: &Node) -> Option<kurbo::BezPath> {
    let Kind::Text(t) = &n.kind else { return None };
    let fl = tab.layouts.get(&t.story)?.frame(n.id)?;
    if n.vfx.warps() {
        let mut letters = kurbo::BezPath::new();
        for g in &fl.glyphs {
            let Some(p) = g.font.glyph_path(g.gid) else { continue };
            let mut b = crate::strokes::skia_to_bez(&p);
            b.apply_affine(crate::text::glyph_affine(Affine::IDENTITY, g));
            letters.extend(b.elements().iter().copied());
        }
        let mut bent = n.vfx.warp_path_exact(&letters, kurbo::Rect::new(0.0, 0.0, t.w, t.h));
        bent.apply_affine(t.xf.a());
        return Some(bent);
    }
    let mut out = kurbo::BezPath::new();
    for g in &fl.glyphs {
        let Some(p) = g.font.glyph_path(g.gid) else { continue };
        let a = crate::text::glyph_affine(t.xf.a(), g);
        for seg in p.segments() {
            use tiny_skia::PathSegment as P;
            let q = |p: tiny_skia::Point| a * Point::new(p.x as f64, p.y as f64);
            match seg {
                P::MoveTo(p) => out.move_to(q(p)),
                P::LineTo(p) => out.line_to(q(p)),
                P::QuadTo(c, p) => out.quad_to(q(c), q(p)),
                P::CubicTo(c1, c2, p) => out.curve_to(q(c1), q(c2), q(p)),
                P::Close => out.close_path(),
            }
        }
    }
    Some(out)
}

impl App {
    pub fn delete_selection(&mut self) {
        let Some(tab) = self.tab() else { return };
        // An opened picture stays (its layers go).
        let ids: Vec<u64> = tab.sel.iter().copied().filter(|id| tab.open_pic != Some(*id)).collect();
        if ids.is_empty() {
            return;
        }
        self.edit("Borrar", |t| {
            remove_nodes(&mut t.doc, &ids);
            tidy_stories(&mut t.doc);
            t.sel.clear();
            t.text = None;
        });
    }

    pub fn select_all(&mut self) {
        let pixel = self.persona == Persona::Pixel && self.tab().map(|t| t.active_pixel().is_some() || t.psel.is_some()).unwrap_or(false);
        let Some(tab) = self.tab_mut() else { return };
        let page = tab.page;
        // An opened picture: its layers.
        let layers: Option<Vec<u64>> = tab.open_picture().and_then(|p| tab.doc.get(p)).map(|n| n.children.iter().filter(|c| c.visible && !c.locked).map(|c| c.id).collect());
        if let Some(ids) = layers.filter(|_| !pixel) {
            tab.sel = ids;
            return;
        }
        if pixel {
            if let Some(pg) = tab.pages().get(page).cloned() {
                let scale = (tab.doc.dpi / 72.0).min(3000.0 / pg.w.max(pg.h).max(1.0));
                let mut s = crate::raster::Selection::empty(page, pg.w, pg.h, scale);
                s.data.iter_mut().for_each(|v| *v = 255);
                tab.psel = Some(s);
            }
        } else if let Some(pg) = tab.pages().get(page) {
            let mut ids = vec![];
            for l in &pg.layers {
                if l.visible && !l.locked {
                    if l.is_group() {
                        ids.extend(l.children.iter().filter(|c| c.visible && !c.locked).map(|c| c.id));
                    } else {
                        ids.push(l.id);
                    }
                }
            }
            tab.sel = ids;
        }
    }

    /// Saves as YA! Design's PDF (viewable anywhere, editable here). Documents opened from an
    /// older .presscraft file are saved as a new PDF.
    pub fn save(&mut self, as_new: bool, now: f64) {
        let Some(tab) = self.tab() else { return };
        let is_pdf = tab.path.as_ref().and_then(|p| p.extension()).map(|e| e.eq_ignore_ascii_case("pdf")).unwrap_or(false);
        // A new place: first the kind of PDF (PDF/X-4 for print unless the document says
        // otherwise), then where.
        if as_new || !is_pdf {
            self.dialog = Some(crate::dialogs::Dialog::SavePdf { kind: tab.doc.pdf_kind });
            return;
        }
        let Some(path) = tab.path.clone() else { return };
        self.save_at(path, now);
    }

    /// «Guardar como…» after the kind of PDF: where, then saving there.
    pub fn save_to_new_path(&mut self, now: f64) {
        let Some(tab) = self.tab() else { return };
        let Some(path) = crate::fileio::pick_save_document(&tab.title()) else { return };
        self.save_at(path, now);
    }

    fn save_at(&mut self, path: std::path::PathBuf, now: f64) {
        let Some(tab) = self.tab() else { return };
        match crate::export::save_native(tab, &self.fonts, &path) {
            Ok(()) => {
                let t = self.tab_mut().unwrap();
                t.path = Some(path.clone());
                t.dirty = false;
                t.saved_rev = t.rev;
                self.settings.add_recent(&path);
                self.notify(format!("Guardado: {}", path.display()), now);
            }
            Err(e) => self.notify(format!("No se pudo guardar: {e}"), now),
        }
    }

    pub fn copy(&mut self, cut: bool) {
        let Some(tab) = self.tab() else { return };
        // An opened picture isn't cut away while its layers are edited.
        if cut && tab.open_pic.is_some_and(|p| tab.sel.contains(&p)) {
            return;
        }
        let nodes: Vec<Node> = sel_in_order(tab).iter().filter_map(|(_, p)| tab.doc.node(p).cloned()).collect();
        if nodes.is_empty() {
            return;
        }
        let mut stories: Vec<Story> = vec![];
        for n in &nodes {
            n.walk(&mut |c| {
                if let Kind::Text(t) = &c.kind {
                    if let Some(s) = tab.doc.story(t.story) {
                        if !stories.iter().any(|x| x.id == s.id) {
                            stories.push(s.clone());
                        }
                    }
                }
            });
        }
        let ids = tab.sel.clone();
        if let [Node { kind: Kind::Shape(ShapeData { geom: Geom::Table(tb), .. }), .. }] = nodes.as_slice() {
            crate::fileio::set_clipboard_text(&tb.to_tsv());
        }
        self.clipboard = nodes;
        self.clip_stories = stories;
        // What is on the system's clipboard now is this copy, until another program changes it
        // (src/pasteext.rs).
        crate::pasteext::mark_own_copy();
        if cut {
            self.edit("Cortar", |t| {
                remove_nodes(&mut t.doc, &ids);
                tidy_stories(&mut t.doc);
                t.sel.clear();
            });
        }
    }

    pub fn paste(&mut self, in_place: bool, now: f64) {
        // What another program copied after the last copy made here goes first: files, drawings,
        // pictures and text, on the Lienzo in front (src/pasteext.rs).
        if crate::pasteext::paste_outside(self, in_place, now) {
            return;
        }
        if self.clipboard.is_empty() {
            match crate::fileio::clipboard_image() {
                Some(pm) => {
                    let page = self.tab().map(|t| t.page).unwrap_or(0);
                    self.add_picture(page, pm, None, "Imagen pegada");
                }
                // Text from another app (a glyph from YA! Font, a paragraph from a browser):
                // a new text object with it, in its fonts, as design apps do.
                None => {
                    if !self.paste_text_object() {
                        self.notify("No hay nada que pegar.", now);
                    }
                }
            }
            return;
        }
        let nodes = self.clipboard.clone();
        let stories = self.clip_stories.clone();
        self.edit("Pegar", |t| {
            let page = t.page;
            let mut new_ids = vec![];
            for n in nodes {
                let mut c = n.clone();
                let mut next = t.doc.next_id + 1;
                c.reassign_ids(&mut next);
                t.doc.next_id = next;
                if !in_place {
                    c.transform_by(Affine::translate((12.0, 12.0)));
                }
                let mut frames = vec![];
                c.walk(&mut |x| {
                    if let Kind::Text(td) = &x.kind {
                        frames.push((x.id, td.story));
                    }
                });
                let mut remap = vec![];
                for (fid, sid) in frames {
                    if let Some(s) = stories.iter().find(|s| s.id == sid) {
                        let nsid = t.doc.new_id();
                        t.doc.stories.push(Story { id: nsid, paras: s.paras.clone(), frames: vec![fid], notes: s.notes.clone() });
                        remap.push((fid, nsid));
                    }
                }
                c.walk_mut(&mut |x| {
                    if let Kind::Text(td) = &mut x.kind {
                        if let Some((_, nsid)) = remap.iter().find(|(f, _)| *f == x.id) {
                            td.story = *nsid;
                        }
                    }
                });
                new_ids.push(c.id);
                t.insert(page, c);
            }
            t.sel = new_ids;
        });
    }

    /// The system clipboard's text as a new artistic text in the middle of the page in view (rich
    /// text keeps its fonts). It stays selected. False when there's no text to paste.
    pub fn paste_text_object(&mut self) -> bool {
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        {
            let runs = crate::richtext::read_clipboard().or_else(|| {
                let t = arboard::Clipboard::new().ok()?.get_text().ok()?;
                (!t.trim().is_empty()).then(|| vec![crate::richtext::RichRun { text: t, ..Default::default() }])
            });
            let Some(runs) = runs else { return false };
            let Some(tab) = self.tab() else { return false };
            let page = tab.page;
            let Some(p) = tab.pages().get(page) else { return false };
            let at = kurbo::Point::new(p.w * 0.25, p.h * 0.4);
            self.create_art_text(page, at);
            self.paste_rich(&runs);
            let tab = &mut self.docs[self.active];
            if let Some(te) = tab.text.take() {
                tab.sel = vec![te.node];
            }
            tab.touch();
            true
        }
        #[cfg(any(target_os = "android", target_os = "ios"))]
        {
            false
        }
    }

    pub fn copy_merged(&mut self, now: f64) {
        let Some(tab) = self.tab() else { return };
        let page = tab.psel.as_ref().map(|s| s.page).unwrap_or(tab.page);
        let scale = tab.doc.dpi / 72.0;
        let bounds = tab.psel.as_ref().and_then(|s| {
            let k = scale / s.scale;
            s.bounds_px().map(|(x0, y0, x1, y1)| kurbo::Rect::new(x0 as f64 * k, y0 as f64 * k, x1 as f64 * k, y1 as f64 * k))
        });
        let Some(comp) = self.composite(page, scale) else { return };
        let r = bounds.unwrap_or(kurbo::Rect::new(0.0, 0.0, comp.width() as f64, comp.height() as f64));
        let Some(pm) = tiny_skia::IntRect::from_xywh(r.x0 as i32, r.y0 as i32, r.width().max(1.0) as u32, r.height().max(1.0) as u32).and_then(|ir| comp.clone_rect(ir)) else { return };
        crate::fileio::set_clipboard_image(&pm);
        let node = Node::new(1, "Copia combinada", Kind::Pixel(PixelData { raster: Raster(std::sync::Arc::new(pm)), xf: Xf::from(Affine::scale(1.0 / scale) * Affine::translate((r.x0, r.y0))), source: None }));
        self.clipboard = vec![node];
        self.clip_stories.clear();
        crate::pasteext::mark_own_copy();
        self.notify("Copiado combinado.", now);
    }

    pub fn duplicate(&mut self, dx: f64, dy: f64, count: u32) {
        let Some(tab) = self.tab() else { return };
        if tab.sel.is_empty() {
            return;
        }
        let order = sel_in_order(tab);
        self.edit("Duplicar", |t| {
            let mut new_ids = vec![];
            for (id, _) in &order {
                let mut prev = *id;
                for _ in 0..count.max(1) {
                    let Some(p) = t.doc.find(prev) else { break };
                    let mut c = t.doc.node(&p).unwrap().clone();
                    let mut next = t.doc.next_id + 1;
                    c.reassign_ids(&mut next);
                    t.doc.next_id = next;
                    c.transform_by(Affine::translate((dx, dy)));
                    let cid = c.id;
                    if let Some((list, i)) = t.doc.siblings_mut(&p) {
                        list.insert(i + 1, c);
                    }
                    prev = cid;
                    new_ids.push(cid);
                }
            }
            duplicate_stories(&mut t.doc, &new_ids);
            t.sel = new_ids;
        });
    }

    pub fn nudge(&mut self, dx: f64, dy: f64) {
        let Some(tab) = self.tab() else { return };
        // An opened picture stays where it is (its layers move).
        let ids: Vec<u64> = tab.sel.iter().copied().filter(|id| tab.open_pic != Some(*id)).collect();
        if ids.is_empty() {
            return;
        }
        self.edit("Mover", |t| {
            for id in ids {
                if let Some(n) = t.doc.get_mut(id) {
                    n.transform_by(Affine::translate((dx, dy)));
                }
            }
        });
    }

    pub fn transform_selection(&mut self, label: &str, m: &dyn Fn(Point) -> Affine) {
        let Some(tab) = self.tab() else { return };
        // An opened picture isn't turned, flipped or scaled while its layers are edited.
        if tab.open_pic.is_some_and(|p| tab.sel.contains(&p)) {
            return;
        }
        let Some(b) = tab.sel_bounds() else { return };
        // Each object round its own reference point (Transformar ▸ Cada objeto).
        if self.settings.xf_each && tab.sel.len() > 1 {
            let uv = self.settings.ref_uv();
            let plans: Vec<(u64, Affine)> = tab
                .selected()
                .iter()
                .filter_map(|n| {
                    let (f, bx) = n.own_box()?;
                    Some((n.id, m(f * Point::new(bx.x0 + uv.x * bx.width(), bx.y0 + uv.y * bx.height()))))
                })
                .collect();
            self.edit(label, |t| {
                for (id, a) in &plans {
                    if let Some(n) = t.doc.get_mut(*id) {
                        n.transform_by(*a);
                    }
                }
            });
            return;
        }
        // Turned and flipped about the selection's centre point, which stays where it is.
        let c = tab.pivot_point().unwrap_or(b.center());
        let a = m(c);
        let ids = tab.sel.clone();
        self.edit(label, |t| {
            for id in ids {
                if let Some(n) = t.doc.get_mut(id) {
                    n.transform_by(a);
                }
            }
            t.set_pivot(c);
        });
    }

    pub fn group(&mut self) {
        let Some(tab) = self.tab() else { return };
        let order = sel_in_order(tab);
        if order.is_empty() {
            return;
        }
        let first = order[0].1.clone();
        let ids: Vec<u64> = order.iter().map(|x| x.0).collect();
        self.edit("Agrupar", |t| {
            let nodes = remove_nodes(&mut t.doc, &ids);
            let gid = t.doc.new_id();
            let mut g = Node::new(gid, "Grupo", Kind::Group);
            g.children = nodes;
            match t.doc.siblings_mut(&first) {
                Some((list, i)) => {
                    let at = i.min(list.len());
                    list.insert(at, g);
                }
                None => {
                    if let Some(p) = t.doc.page_list_mut(first.master).get_mut(first.page) {
                        p.layers.push(g);
                    }
                }
            }
            t.sel = vec![gid];
        });
    }

    pub fn ungroup(&mut self) {
        let Some(tab) = self.tab() else { return };
        let ids: Vec<u64> = tab.selected().iter().filter(|n| n.is_group()).map(|n| n.id).collect();
        if ids.is_empty() {
            return;
        }
        self.edit("Desagrupar", |t| {
            let mut sel = vec![];
            for id in ids {
                let Some(p) = t.doc.find(id) else { continue };
                if p.idx.len() < 2 {
                    continue;
                }
                if let Some((list, i)) = t.doc.siblings_mut(&p) {
                    let g = list.remove(i);
                    for (k, c) in g.children.into_iter().enumerate() {
                        sel.push(c.id);
                        list.insert(i + k, c);
                    }
                }
            }
            t.sel = sel;
        });
    }

    pub fn arrange(&mut self, k: i32) {
        let Some(tab) = self.tab() else { return };
        let ids = tab.sel.clone();
        self.edit("Organizar", |t| arrange_ids(t, &ids, k));
    }

    pub fn align_objects(&mut self, how: AlignTo) {
        let Some(tab) = self.tab() else { return };
        let items: Vec<(u64, kurbo::Rect)> = tab.selected().iter().filter_map(|n| n.page_bounds().map(|b| (n.id, b))).collect();
        if items.is_empty() {
            return;
        }
        let page = tab.sel_page().and_then(|p| tab.pages().get(p)).map(|p| p.rect());
        let union = items.iter().map(|x| x.1).reduce(|a, b| a.union(b)).unwrap();
        // What it lines up with: the Lienzo, the objects together, the first one chosen or the
        // last one (one object alone goes to the Lienzo).
        let to = self.settings.align_to;
        let target = match to {
            _ if items.len() == 1 => page.unwrap_or(items[0].1),
            0 => page.unwrap_or(union),
            2 => tab.sel.first().and_then(|id| items.iter().find(|x| x.0 == *id)).map(|x| x.1).unwrap_or(union),
            3 => tab.sel.last().and_then(|id| items.iter().find(|x| x.0 == *id)).map(|x| x.1).unwrap_or(union),
            _ => union,
        };
        // The selection as one group: it moves whole, its objects keeping their places.
        let as_group = self.settings.align_group && items.len() > 1 && to == 0;
        let items = if as_group { vec![(0u64, union)] } else { items };
        let ids_all: Vec<u64> = tab.sel.clone();
        let mut moves: Vec<(u64, kurbo::Vec2)> = vec![];
        if matches!(how, AlignTo::DistH | AlignTo::DistV) {
            let mut v = items.clone();
            // Spread over the Lienzo: the first and last at its edges.
            if to == 0 && v.len() >= 2 && !as_group {
                if let Some(pg) = page {
                    let h = how == AlignTo::DistH;
                    v.sort_by(|a, b| if h { a.1.center().x.total_cmp(&b.1.center().x) } else { a.1.center().y.total_cmp(&b.1.center().y) });
                    let (first, last) = (v[0].1, v[v.len() - 1].1);
                    let (c0, c1) = if h { (pg.x0 + first.width() / 2.0, pg.x1 - last.width() / 2.0) } else { (pg.y0 + first.height() / 2.0, pg.y1 - last.height() / 2.0) };
                    let step = (c1 - c0) / (v.len() - 1) as f64;
                    for (i, (id, b)) in v.iter().enumerate() {
                        let d = c0 + step * i as f64 - if h { b.center().x } else { b.center().y };
                        moves.push((*id, if h { kurbo::Vec2::new(d, 0.0) } else { kurbo::Vec2::new(0.0, d) }));
                    }
                    self.edit("Distribuir", |t| {
                        for (id, d) in moves {
                            if let Some(n) = t.doc.get_mut(id) {
                                n.transform_by(Affine::translate(d));
                            }
                        }
                    });
                    return;
                }
            }
            if v.len() < 3 {
                return;
            }
            let h = how == AlignTo::DistH;
            let key = |r: &kurbo::Rect| if h { r.center().x } else { r.center().y };
            v.sort_by(|a, b| key(&a.1).partial_cmp(&key(&b.1)).unwrap());
            let (c0, c1) = (key(&v[0].1), key(&v[v.len() - 1].1));
            let step = (c1 - c0) / (v.len() - 1) as f64;
            for (i, (id, b)) in v.iter().enumerate() {
                let d = c0 + step * i as f64 - key(b);
                moves.push((*id, if h { kurbo::Vec2::new(d, 0.0) } else { kurbo::Vec2::new(0.0, d) }));
            }
        } else {
            for (id, b) in &items {
                let d = match how {
                    AlignTo::Left => kurbo::Vec2::new(target.x0 - b.x0, 0.0),
                    AlignTo::HCenter => kurbo::Vec2::new(target.center().x - b.center().x, 0.0),
                    AlignTo::Right => kurbo::Vec2::new(target.x1 - b.x1, 0.0),
                    AlignTo::Top => kurbo::Vec2::new(0.0, target.y0 - b.y0),
                    AlignTo::VCenter => kurbo::Vec2::new(0.0, target.center().y - b.center().y),
                    _ => kurbo::Vec2::new(0.0, target.y1 - b.y1),
                };
                moves.push((*id, d));
            }
        }
        // As one group: every chosen object takes the group's move.
        let moves: Vec<(u64, kurbo::Vec2)> = if as_group { moves.first().map(|(_, d)| ids_all.iter().map(|id| (*id, *d)).collect()).unwrap_or_default() } else { moves };
        self.edit("Alinear", |t| {
            for (id, d) in moves {
                if let Some(n) = t.doc.get_mut(id) {
                    n.transform_by(Affine::translate(d));
                }
            }
        });
    }

    pub fn boolean(&mut self, op: crate::booleans::BoolOp, now: f64) {
        let Some(tab) = self.tab() else { return };
        let order = sel_in_order(tab);
        let shapes: Vec<(u64, NodePath, kurbo::BezPath)> = order.iter().filter_map(|(id, p)| tab.doc.node(p).and_then(crate::booleans::node_outline).map(|c| (*id, p.clone(), c))).collect();
        if shapes.len() < 2 {
            self.notify("Selecciona al menos dos formas.", now);
            return;
        }
        // Fitted back to few cubic curves (corners and straight edges kept).
        let items: Vec<kurbo::BezPath> = shapes.iter().map(|s| s.2.clone()).collect();
        let paths = crate::booleans::run_fit(op, &items);
        let style = tab.doc.node(&shapes[0].1).cloned();
        let ids: Vec<u64> = shapes.iter().map(|s| s.0).collect();
        let first = shapes[0].1.clone();
        self.edit(op.name(), |t| {
            remove_nodes(&mut t.doc, &ids);
            let (fill, stroke, name) = match &style {
                Some(Node { kind: Kind::Shape(s), name, .. }) => (s.fill.clone(), s.stroke.clone(), name.clone()),
                _ => (Paint::Solid(Rgba::hex(0x7B5CFF)), StrokeStyle::default(), "Forma".into()),
            };
            let mut sel = vec![];
            for (k, bez) in paths.into_iter().enumerate() {
                let id = t.doc.new_id();
                let node = Node::new(id, if k == 0 { &name } else { "Pieza" }, Kind::Shape(ShapeData { geom: Geom::Path(VPath::from_bez(&bez)), fill: fill.clone(), stroke: stroke.clone(), xf: Xf::default(), frame: false }));
                match t.doc.siblings_mut(&first) {
                    Some((list, i)) => {
                        let at = (i + k).min(list.len());
                        list.insert(at, node);
                    }
                    None => {
                        let page = first.page;
                        t.insert(page, node);
                    }
                }
                sel.push(id);
            }
            t.sel = sel;
        });
    }

    pub fn compound(&mut self, now: f64) {
        let Some(tab) = self.tab() else { return };
        let order = sel_in_order(tab);
        let shapes: Vec<(u64, Node)> = order.iter().filter_map(|(id, p)| tab.doc.node(p).filter(|n| matches!(n.kind, Kind::Shape(_))).map(|n| (*id, n.clone()))).collect();
        if shapes.len() < 2 {
            self.notify("Selecciona al menos dos formas.", now);
            return;
        }
        let first_path = order[0].1.clone();
        let base = shapes[0].1.clone();
        let ids: Vec<u64> = shapes.iter().map(|s| s.0).collect();
        self.edit("Combinar", |t| {
            let mut all = kurbo::BezPath::new();
            for (_, n) in &shapes {
                if let Kind::Shape(s) = &n.kind {
                    let mut b = s.geom.to_bez();
                    b.apply_affine(s.xf.a());
                    all.extend(b.elements().iter().cloned());
                }
            }
            remove_nodes(&mut t.doc, &ids);
            let id = t.doc.new_id();
            let mut node = base.clone();
            node.id = id;
            node.name = "Trazado compuesto".into();
            if let Kind::Shape(s) = &mut node.kind {
                s.geom = Geom::Path(VPath::from_bez(&all));
                s.xf = Xf::default();
            }
            if let Some((list, i)) = t.doc.siblings_mut(&first_path) {
                let at = i.min(list.len());
                list.insert(at, node);
            }
            t.sel = vec![id];
        });
    }

    pub fn release_compound(&mut self) {
        let Some(tab) = self.tab() else { return };
        let ids = tab.sel.clone();
        self.edit("Descombinar", |t| {
            let mut sel = vec![];
            for id in ids {
                let Some(p) = t.doc.find(id) else { continue };
                let Some(n) = t.doc.node(&p).cloned() else { continue };
                let Kind::Shape(s) = &n.kind else { continue };
                let Geom::Path(vp) = &s.geom else { continue };
                if vp.subs.len() < 2 {
                    continue;
                }
                let mut pieces = vec![];
                for sp in &vp.subs {
                    let mut c = n.clone();
                    c.id = t.doc.new_id();
                    if let Kind::Shape(cs) = &mut c.kind {
                        cs.geom = Geom::Path(VPath { subs: vec![sp.clone()] });
                    }
                    sel.push(c.id);
                    pieces.push(c);
                }
                if let Some((list, i)) = t.doc.siblings_mut(&p) {
                    list.remove(i);
                    for (k, c) in pieces.into_iter().enumerate() {
                        list.insert(i + k, c);
                    }
                }
            }
            t.sel = sel;
        });
    }

    pub fn clip_mask(&mut self, now: f64) {
        let Some(tab) = self.tab() else { return };
        let order = sel_in_order(tab);
        if order.len() < 2 {
            self.notify("Selecciona el contenido y, encima, la forma que lo recorta.", now);
            return;
        }
        let top_id = order[order.len() - 1].0;
        if !matches!(tab.doc.get(top_id).map(|n| &n.kind), Some(Kind::Shape(_))) {
            self.notify("El objeto de arriba debe ser una forma.", now);
            return;
        }
        let rest: Vec<u64> = order[..order.len() - 1].iter().map(|x| x.0).collect();
        self.edit("Máscara de recorte", |t| {
            let nodes = remove_nodes(&mut t.doc, &rest);
            if let Some(top) = t.doc.get_mut(top_id) {
                top.children.extend(nodes);
                if let Kind::Shape(s) = &mut top.kind {
                    s.frame = true;
                }
            }
            t.sel = vec![top_id];
        });
    }

    /// Liberar: the objects a clipping mask holds go back beside it, whole, and its shape stays as
    /// an ordinary one (chosen with them).
    pub fn release_clip(&mut self) {
        let Some(tab) = self.tab() else { return };
        let ids = tab.sel.clone();
        self.edit("Liberar máscara de recorte", |t| {
            let mut chosen = vec![];
            for id in ids {
                let Some(p) = t.doc.find(id) else { continue };
                let kids = match t.doc.node_mut(&p) {
                    Some(n) if !n.is_group() && !n.children.is_empty() => {
                        if let Kind::Shape(s) = &mut n.kind {
                            s.frame = false;
                        }
                        std::mem::take(&mut n.children)
                    }
                    _ => continue,
                };
                chosen.push(id);
                chosen.extend(kids.iter().map(|c| c.id));
                // Under the shape (it was on top of them), in their order.
                if let Some((list, i)) = t.doc.siblings_mut(&p) {
                    for (k, c) in kids.into_iter().enumerate() {
                        list.insert(i + k, c);
                    }
                }
            }
            if !chosen.is_empty() {
                t.sel = chosen;
            }
        });
    }

    /// «Contornear trazado»: each chosen object's line as a clean filled outline (its overlaps,
    /// the loops its joins make and needless nodes gone; dashes, patterns, arrowheads and
    /// variable widths as drawn), in the line's paint. A fill the object had stays as an object
    /// of its own, without the line, under the outline; both stay chosen.
    pub fn expand_stroke(&mut self) {
        let Some(tab) = self.tab() else { return };
        let ids = tab.sel.clone();
        self.edit("Contornear trazado", |t| {
            let mut chosen = vec![];
            for id in ids {
                let Some(n) = t.doc.get(id).cloned() else { continue };
                let Kind::Shape(s) = &n.kind else { continue };
                if !s.stroke.visible() || matches!(s.geom, Geom::Table(_) | Geom::Chart(_) | Geom::Diagram(_) | Geom::Pack(_)) {
                    continue;
                }
                let local = s.geom.to_bez();
                let closed = local.elements().iter().any(|e| matches!(e, kurbo::PathEl::ClosePath));
                let Some(clean) = line_outline(&local, &s.stroke, closed) else { continue };
                // The fill, kept as an object of its own without the line, under the outline.
                if !matches!(s.fill, Paint::None) {
                    let mut f = n.clone();
                    f.id = t.doc.new_id();
                    f.children.clear();
                    f.name = format!("{} (relleno)", n.name);
                    if let Kind::Shape(fs) = &mut f.kind {
                        fs.stroke.paint = Paint::None;
                        fs.frame = false;
                    }
                    let fid = f.id;
                    if let Some(p) = t.doc.find(id) {
                        if let Some((list, i)) = t.doc.siblings_mut(&p) {
                            list.insert(i, f);
                            chosen.push(fid);
                        }
                    }
                }
                if let Some(Node { kind: Kind::Shape(s), .. }) = t.doc.get_mut(id) {
                    s.geom = Geom::Path(VPath::from_bez(&clean));
                    s.fill = s.stroke.paint.clone();
                    s.stroke = StrokeStyle { paint: Paint::None, ..StrokeStyle::default() };
                }
                chosen.push(id);
            }
            if !chosen.is_empty() {
                t.sel = chosen;
            }
        });
    }

    pub fn path_edit(&mut self, reverse: bool) {
        let Some(tab) = self.tab() else { return };
        let ids = tab.sel.clone();
        self.edit(if reverse { "Invertir dirección" } else { "Cerrar trazado" }, |t| {
            for id in ids {
                if let Some(Node { kind: Kind::Shape(ShapeData { geom: Geom::Path(p), .. }), .. }) = t.doc.get_mut(id) {
                    for s in &mut p.subs {
                        if reverse {
                            s.nodes.reverse();
                            for n in &mut s.nodes {
                                std::mem::swap(&mut n.cin, &mut n.cout);
                            }
                        } else {
                            s.closed = true;
                        }
                    }
                }
            }
        });
    }

    /// «Crear contornos»: the selection as outlines to edit node by node — text as its letters'
    /// outlines (filled in its colour), shapes (rectangles, stars, every figure, connectors) as
    /// curves; an object with a contour (Silueta) a group of its own path and its steps' paths,
    /// and a blend (Mezcla) a group of the paths of its objects and its steps. Everything chosen
    /// stays chosen; what is neither stays as it is.
    pub fn create_outlines(&mut self) {
        let Some(tab) = self.tab() else { return };
        let chosen = tab.sel.clone();
        // A chart, a diagram or a package has no outline of its own: its parts as shapes and
        // letters' outlines (src/outlinemodes.rs), instead of nothing.
        let modes = self.mode_outlines(&chosen);
        let Some(tab) = self.tab() else { return };
        let repl: Vec<(u64, Node)> = chosen.iter().filter_map(|id| modes.iter().find(|m| m.0 == *id).cloned().or_else(|| tab.doc.get(*id).and_then(|n| outlined(tab, n, false)).map(|m| (*id, m)))).collect();
        if repl.is_empty() {
            return;
        }
        self.edit("Crear contornos", |t| {
            let mut sel = vec![];
            for id in chosen {
                let Some((_, m)) = repl.iter().find(|r| r.0 == id) else {
                    sel.push(id);
                    continue;
                };
                // New parts get ids of their own; what was there keeps its own.
                let mut m = m.clone();
                m.walk_mut(&mut |x| {
                    if x.id == 0 {
                        x.id = t.doc.new_id();
                    }
                });
                let Some(p) = t.doc.find(id) else { continue };
                if let Some((list, i)) = t.doc.siblings_mut(&p) {
                    list[i] = m.clone();
                }
                // An end of a live blend stays its end.
                if m.id != id && p.idx.len() >= 2 {
                    let parent = NodePath { master: p.master, page: p.page, idx: p.idx[..p.idx.len() - 1].to_vec() };
                    if let Some(Some(s)) = t.doc.node_mut(&parent).map(|g| g.blend_spec.as_deref_mut()) {
                        if s.from == id {
                            s.from = m.id;
                        }
                        if s.to == id {
                            s.to = m.id;
                        }
                    }
                    // So does the path or an object of objects on a path.
                    if let Some(Some(s)) = t.doc.node_mut(&parent).map(|g| g.on_path.as_deref_mut()) {
                        if s.path == id {
                            s.path = m.id;
                        }
                        for i in s.items.iter_mut().filter(|i| **i == id) {
                            *i = m.id;
                        }
                    }
                }
                sel.push(m.id);
            }
            tidy_stories(&mut t.doc);
            t.text = None;
            t.sel = sel;
        });
        if !modes.is_empty() {
            let now = self.chart.now;
            self.notify("Ahora son un grupo de formas, líneas y contornos de letras: edítalos como objetos.", now);
        }
    }

    pub fn change_case(&mut self, k: u8) {
        let Some(tab) = self.tab() else { return };
        let Some(te) = tab.text.clone() else { return };
        self.edit("Cambiar mayúsculas", |t| {
            let Some(s) = t.doc.story_mut(te.story) else { return };
            let (a, b) = if te.has_sel() { te.range() } else { ((te.caret.0, 0), (te.caret.0, s.paras.get(te.caret.0).map(|p| p.len()).unwrap_or(0))) };
            for pi in a.0..=b.0 {
                let Some(p) = s.paras.get_mut(pi) else { continue };
                let chars: Vec<char> = p.text.chars().collect();
                let from = if pi == a.0 { a.1 } else { 0 };
                let to = if pi == b.0 { b.1 } else { chars.len() };
                let mut out = String::new();
                let (mut start_word, mut start_sentence) = (true, true);
                for (i, c) in chars.iter().enumerate() {
                    let up = c.to_uppercase().next().unwrap_or(*c);
                    let low = c.to_lowercase().next().unwrap_or(*c);
                    let nc = if i >= from && i < to {
                        match k {
                            0 => up,
                            1 => low,
                            2 => {
                                if start_word {
                                    up
                                } else {
                                    low
                                }
                            }
                            _ => {
                                if start_sentence && c.is_alphabetic() {
                                    up
                                } else {
                                    low
                                }
                            }
                        }
                    } else {
                        *c
                    };
                    if c.is_alphabetic() {
                        start_sentence = false;
                    }
                    if ".!?".contains(*c) {
                        start_sentence = true;
                    }
                    start_word = !c.is_alphanumeric();
                    out.push(nc);
                }
                if out.chars().count() == chars.len() {
                    p.text = out;
                }
            }
        });
    }

    pub fn unthread(&mut self) {
        let ids = self.tab().map(|t| t.sel.clone()).unwrap_or_default();
        self.edit("Desenlazar marco", |t| {
            for id in ids {
                let Some(Node { kind: Kind::Text(td), .. }) = t.doc.get(id) else { continue };
                let sid = td.story;
                if !t.doc.story(sid).map(|s| s.frames.len() > 1).unwrap_or(false) {
                    continue;
                }
                if let Some(s) = t.doc.story_mut(sid) {
                    s.frames.retain(|f| *f != id);
                }
                let (cf, style, pf) = t.doc.story(sid).and_then(|s| s.paras.first()).map(|p| (p.fmt_at(0).clone(), p.style.clone(), p.fmt.clone())).unwrap_or_default();
                let nsid = t.doc.new_id();
                t.doc.stories.push(Story::new(nsid, vec![Para::new("", &style, cf, pf)], vec![id]));
                if let Some(Node { kind: Kind::Text(td), .. }) = t.doc.get_mut(id) {
                    td.story = nsid;
                }
            }
        });
    }

    pub fn add_pages(&mut self, n: usize) {
        self.edit("Añadir Lienzo", |t| {
            for _ in 0..n {
                let i = t.page;
                let Some(base) = t.pages().get(i).cloned() else { return };
                let id = t.doc.new_id();
                let mut p = Page::new(id, "", base.w, base.h);
                p.margins = base.margins;
                p.columns = base.columns;
                p.gutter = base.gutter;
                p.master = base.master;
                p.bg = base.bg;
                let lid = t.doc.new_id();
                p.layers.push(Node::new(lid, "Capa 1", Kind::Group));
                let masters = t.masters_view;
                t.doc.page_list_mut(masters).insert(i + 1, p);
                t.page = i + 1;
            }
            renumber(&mut t.doc);
            t.need_fit = true;
        });
    }

    pub fn duplicate_page(&mut self) {
        self.edit("Duplicar Lienzo", |t| {
            let i = t.page;
            let Some(mut p) = t.pages().get(i).cloned() else { return };
            let old = p.clone();
            let mut next = t.doc.next_id + 1;
            p.id = next;
            next += 1;
            for l in &mut p.layers {
                l.reassign_ids(&mut next);
            }
            // Its overridden master items stay overridden by its own copies; no section of its own.
            crate::formpages::after_duplicate(&old, &mut p);
            t.doc.next_id = next;
            let ids: Vec<u64> = p.layers.iter().map(|l| l.id).collect();
            let masters = t.masters_view;
            t.doc.page_list_mut(masters).insert(i + 1, p);
            duplicate_stories(&mut t.doc, &ids);
            t.page = i + 1;
            renumber(&mut t.doc);
        });
    }

    pub fn crop_page(&mut self, page: usize, r: kurbo::Rect) {
        self.edit("Recortar", |t| {
            let m = Affine::translate((-r.x0, -r.y0));
            if let Some(p) = t.pages_mut().get_mut(page) {
                p.keep_own_setup();
                p.w = r.width();
                p.h = r.height();
                for l in &mut p.layers {
                    l.transform_by(m);
                }
                for g in &mut p.guides {
                    *g = g.transformed(m);
                }
            }
            t.psel = None;
            t.need_fit = true;
        });
    }

    pub fn rotate_canvas(&mut self, deg: i32) {
        self.edit("Rotar Lienzo", |t| {
            let i = t.page;
            let Some(p) = t.pages().get(i).cloned() else { return };
            let (w, h) = (p.w, p.h);
            let m = match deg {
                90 => Affine::new([0.0, 1.0, -1.0, 0.0, h, 0.0]),
                -90 => Affine::new([0.0, -1.0, 1.0, 0.0, 0.0, w]),
                _ => Affine::new([-1.0, 0.0, 0.0, -1.0, w, h]),
            };
            let pg = &mut t.pages_mut()[i];
            if deg.abs() == 90 {
                pg.w = h;
                pg.h = w;
                pg.keep_own_setup();
            }
            for l in &mut pg.layers {
                l.transform_by(m);
            }
            t.need_fit = true;
        });
    }

    pub fn fit_content(&mut self, f: Fit) {
        let Some(tab) = self.tab() else { return };
        let ids = tab.sel.clone();
        // Text frames as tall as their text (src/formtext.rs).
        let heights = if f == Fit::FrameToContent { crate::formtext::fit_heights(&tab.doc, &self.fonts, &tab.layouts, &ids) } else { vec![] };
        self.edit("Encaje", |t| {
            crate::formtext::set_heights(&mut t.doc, &heights);
            for id in ids {
                let Some(n) = t.doc.get_mut(id) else { continue };
                let Kind::Shape(s) = &n.kind else { continue };
                let frame = s.xf.a().transform_rect_bbox(s.local_bounds());
                if f == Fit::FrameToContent {
                    let cb = n.children.iter().filter_map(|c| c.page_bounds()).reduce(|a, b| a.union(b));
                    if let (Some(cb), Kind::Shape(s)) = (cb, &mut n.kind) {
                        s.xf = Xf::translate(cb.x0, cb.y0);
                        if let Geom::Rect { w, h, .. } | Geom::Ellipse { w, h } | Geom::Polygon { w, h, .. } | Geom::Preset { w, h, .. } = &mut s.geom {
                            *w = cb.width();
                            *h = cb.height();
                        }
                    }
                    continue;
                }
                for c in &mut n.children {
                    let Some(cb) = c.page_bounds() else { continue };
                    let (sx, sy) = (frame.width() / cb.width().max(1e-6), frame.height() / cb.height().max(1e-6));
                    let (kx, ky) = match f {
                        Fit::FillProportional => (sx.max(sy), sx.max(sy)),
                        Fit::FitProportional => (sx.min(sy), sx.min(sy)),
                        Fit::ContentToFrame => (sx, sy),
                        _ => (1.0, 1.0),
                    };
                    let m = Affine::translate(frame.center().to_vec2()) * Affine::scale_non_uniform(kx, ky) * Affine::translate(-cb.center().to_vec2());
                    c.transform_by(m);
                }
            }
        });
    }

    pub fn select_same(&mut self, fill: bool) {
        let Some(t) = self.tab_mut() else { return };
        let key = t.first_selected().and_then(|n| match &n.kind {
            Kind::Shape(s) => Some(if fill { s.fill.clone() } else { s.stroke.paint.clone() }),
            _ => None,
        });
        if let (Some(k), Some(p)) = (key, t.pages().get(t.page)) {
            let mut ids = vec![];
            for l in &p.layers {
                l.walk(&mut |n| {
                    if let Kind::Shape(s) = &n.kind {
                        if (if fill { &s.fill } else { &s.stroke.paint }) == &k {
                            ids.push(n.id);
                        }
                    }
                });
            }
            t.sel = ids;
        }
    }
}

/// Page names follow their position (Layout) or keep theirs (artboards).
pub fn renumber(doc: &mut Document) {
    let kind = doc.kind;
    for (k, p) in doc.pages.iter_mut().enumerate() {
        if kind == DocKind::Layout {
            p.name = format!("{}", k + 1);
        } else if p.name.is_empty() {
            p.name = format!("Lienzo {}", k + 1);
        }
    }
}
