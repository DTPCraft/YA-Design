//! Anclar a texto and the fuller Ajuste de texto (both asked for on 2026-12-26).
//!
//! Anchoring: an object, a chart or a picture goes with a text in one of three ways, and nothing
//! about it changes but where it is (every property and effect stays):
//! - with a paragraph: it takes a paragraph of its own (`Para::anchor`) just before or after the
//!   one chosen (before when it sits above that paragraph's middle, after otherwise), so it flows
//!   with it from column to column and frame to frame;
//! - as a character: a character of the text (`OBJECT_CHAR`, `CharFmt::inline`) takes the object's
//!   width in its line, and the object sits on that line's baseline, moving as the text before it
//!   does;
//! - to a text frame (`Node::frame_anchor`): it keeps its place relative to the frame and goes
//!   where the frame goes, to another Lienzo too, while it may still be moved on its own.
//! Choosing where shows a text caret (paragraph and character, the paragraph or place under it
//! lit) or a red arrow (frame, the frame under it lit).
//!
//! Wrapping: what an object keeps text away from (its box, its own shape, the next column, a
//! contour of the person's own), how far, and on which side; that contour edited on the Lienzo as
//! a path whose nodes move, and multiply with a click on its line.

use crate::app::{App, DocTab};
use crate::model::*;
use eframe::egui::{self, Color32, Pos2, Stroke};
use kurbo::{Affine, Point, Rect, Vec2};

/// How an object is anchored to a text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnchorKind {
    Para,
    Char,
    Frame,
}

impl AnchorKind {
    pub fn from_code(k: u8) -> Option<AnchorKind> {
        match k {
            0 => Some(AnchorKind::Para),
            1 => Some(AnchorKind::Char),
            2 => Some(AnchorKind::Frame),
            _ => None,
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Anchoring in the document

/// How object `id` is anchored now, if it is.
pub fn anchored(doc: &Document, id: u64) -> Option<AnchorKind> {
    if doc.get(id).is_some_and(|n| n.frame_anchor.is_some()) {
        return Some(AnchorKind::Frame);
    }
    for s in &doc.stories {
        for p in &s.paras {
            if p.anchor == Some(id) {
                return Some(AnchorKind::Para);
            }
            if p.runs.iter().any(|r| r.len > 0 && r.fmt.inline == Some(id)) {
                return Some(AnchorKind::Char);
            }
        }
    }
    None
}

/// The objects anchored in a text's flow (with a paragraph or as a character): they have their
/// place in it, so their own wrap doesn't push that text away.
pub fn in_text_flow(doc: &Document) -> std::collections::HashSet<u64> {
    let mut out = std::collections::HashSet::new();
    for s in &doc.stories {
        for p in &s.paras {
            if let Some(id) = p.anchor {
                out.insert(id);
            }
            for r in &p.runs {
                if let Some(id) = r.fmt.inline {
                    out.insert(id);
                }
            }
        }
    }
    out
}

/// Object `id` let go of the text it was anchored to (its paragraph, its character or its
/// frame); it stays where it is, as it is. Whether it was anchored.
pub fn unanchor(doc: &mut Document, id: u64) -> bool {
    let mut any = false;
    if let Some(n) = doc.get_mut(id) {
        any |= n.frame_anchor.take().is_some();
    }
    for s in &mut doc.stories {
        let before = s.paras.len();
        s.paras.retain(|p| p.anchor != Some(id));
        any |= s.paras.len() != before;
        for p in &mut s.paras {
            if !p.runs.iter().any(|r| r.fmt.inline == Some(id)) {
                continue;
            }
            // Its character taken out of the text.
            let chars: Vec<char> = p.text.chars().collect();
            let (mut text, mut runs) = (String::new(), vec![]);
            let mut at = 0;
            let mut fallback = None;
            for r in &p.runs {
                let end = (at + r.len).min(chars.len());
                if r.fmt.inline == Some(id) {
                    fallback = Some(CharFmt { inline: None, ..r.fmt.clone() });
                } else {
                    text.extend(&chars[at..end]);
                    runs.push(Run { len: end - at, fmt: r.fmt.clone() });
                }
                at = end;
            }
            if runs.iter().all(|r| r.len == 0) {
                runs = vec![Run { len: text.chars().count(), fmt: runs.first().map(|r| r.fmt.clone()).or(fallback).unwrap_or_default() }];
            }
            p.text = text;
            p.runs = runs;
            p.normalize();
            any = true;
        }
        if s.paras.is_empty() {
            s.paras.push(Para::new("", "[Párrafo básico]", CharFmt::default(), ParaFmt::default()));
        }
    }
    any
}

/// Object `id` anchored with paragraph `pi` of story `sid`, in a paragraph of its own just before
/// it or just after it (`after`).
pub fn anchor_paragraph(doc: &mut Document, id: u64, sid: u64, pi: usize, after: bool) -> bool {
    unanchor(doc, id);
    let Some(s) = doc.story_mut(sid) else { return false };
    if s.paras.is_empty() {
        return false;
    }
    let pi = pi.min(s.paras.len() - 1);
    let src = &s.paras[pi];
    let f = CharFmt { inline: None, place: None, ..src.fmt_at(0).clone() };
    let mut pf = src.fmt.clone();
    // Its own paragraph: no list mark, no drop cap, no rules of the text's.
    pf.list = ListKind::None;
    pf.drop_lines = 0;
    let p = Para { text: String::new(), runs: vec![Run { len: 0, fmt: f }], style: src.style.clone(), fmt: pf, anchor: Some(id) };
    s.paras.insert(if after { pi + 1 } else { pi }, p);
    true
}

/// Object `id` anchored as a character at character `ci` of paragraph `pi` of story `sid`.
pub fn anchor_char(doc: &mut Document, id: u64, sid: u64, pi: usize, ci: usize) -> bool {
    // Taken out of where it was first (its old character may come before this place).
    let shift = doc.story(sid).and_then(|s| s.paras.get(pi)).map(|p| {
        let mut at = 0;
        let mut before = 0;
        for r in &p.runs {
            if r.fmt.inline == Some(id) && at < ci {
                before += r.len.min(ci - at);
            }
            at += r.len;
        }
        before
    });
    unanchor(doc, id);
    let Some(p) = doc.story_mut(sid).and_then(|s| s.paras.get_mut(pi)) else { return false };
    if p.anchor.is_some() {
        return false;
    }
    let ci = ci.saturating_sub(shift.unwrap_or(0)).min(p.len());
    let mut f = p.typing_fmt(ci);
    f.inline = Some(id);
    p.insert(ci, &OBJECT_CHAR.to_string(), f);
    true
}

/// The corner of text frame `frame` on its Lienzo (page units).
fn frame_corner(doc: &Document, frame: u64) -> Option<Point> {
    match &doc.get(frame)?.kind {
        Kind::Text(t) => Some(t.xf.a() * Point::ZERO),
        _ => None,
    }
}

/// Object `id` anchored to text frame `frame`, where it is now.
pub fn anchor_frame(doc: &mut Document, id: u64, frame: u64) -> bool {
    unanchor(doc, id);
    let Some(at) = frame_corner(doc, frame) else { return false };
    let Some(n) = doc.get_mut(id) else { return false };
    let o = n.page_bounds().map(|b| b.origin()).unwrap_or(Point::ZERO);
    n.frame_anchor = Some(FrameAnchor { frame, at: [at.x, at.y], obj: [o.x, o.y] });
    true
}

/// Moves `id` onto the Lienzo of `frame` when it's on another one (into the frame's layer).
fn to_frames_lienzo(doc: &mut Document, id: u64, frame: u64) -> bool {
    let (Some(fp), Some(np)) = (doc.find(frame), doc.find(id)) else { return false };
    if (fp.page, fp.master) == (np.page, np.master) {
        return false;
    }
    let layer = fp.idx.first().copied().unwrap_or(0);
    let moved = crate::ops::remove_nodes(doc, &[id]);
    if moved.is_empty() {
        return false;
    }
    if let Some(pg) = doc.page_list_mut(fp.master).get_mut(fp.page) {
        let li = layer.min(pg.layers.len().saturating_sub(1));
        if let Some(l) = pg.layers.get_mut(li) {
            l.children.extend(moved);
        }
    }
    true
}

/// Objects anchored to text frames: one whose frame moved (and it didn't) goes with it, to the
/// frame's Lienzo too; one moved on its own keeps its new place. Whether anything moved.
pub fn follow_frames(doc: &mut Document) -> bool {
    let mut list: Vec<(u64, FrameAnchor)> = vec![];
    for pg in doc.pages.iter().chain(doc.masters.iter()) {
        for l in &pg.layers {
            l.walk(&mut |n| {
                if let Some(fa) = &n.frame_anchor {
                    list.push((n.id, fa.clone()));
                }
            });
        }
    }
    let mut moved = false;
    for (id, fa) in list {
        let Some(corner) = frame_corner(doc, fa.frame) else {
            // Its frame is gone: it stays, anchored to nothing.
            if let Some(n) = doc.get_mut(id) {
                n.frame_anchor = None;
            }
            continue;
        };
        let df = corner - Point::new(fa.at[0], fa.at[1]);
        let now = doc.get(id).and_then(|n| n.page_bounds()).map(|b| b.origin()).unwrap_or(Point::ZERO);
        let dn = now - Point::new(fa.obj[0], fa.obj[1]);
        let elsewhere = doc.find(fa.frame).zip(doc.find(id)).is_some_and(|(f, n)| (f.page, f.master) != (n.page, n.master));
        // The frame moved (to another Lienzo, or on its own) and the object didn't: it follows.
        if (df.hypot() > 1e-6 || elsewhere) && dn.hypot() < 1e-6 {
            moved |= to_frames_lienzo(doc, id, fa.frame);
            if df.hypot() > 1e-6 {
                if let Some(n) = doc.get_mut(id) {
                    n.transform_by(Affine::translate(df));
                }
                moved = true;
            }
        }
        let obj = doc.get(id).and_then(|n| n.page_bounds()).map(|b| b.origin()).unwrap_or(now);
        if let Some(n) = doc.get_mut(id) {
            if let Some(a) = &mut n.frame_anchor {
                a.at = [corner.x, corner.y];
                a.obj = [obj.x, obj.y];
            }
        }
    }
    moved
}

/// Where an object anchored in a text's flow sits in it: the text frame it's laid out in, the
/// story, the paragraph and the character (with a paragraph: its own paragraph; as a character:
/// its character).
pub fn anchor_spot(tab: &DocTab, id: u64) -> Option<(u64, u64, usize, usize)> {
    for s in &tab.doc.stories {
        for (pi, p) in s.paras.iter().enumerate() {
            let ci = if p.anchor == Some(id) {
                Some(0)
            } else {
                let mut at = 0;
                let mut found = None;
                for r in &p.runs {
                    if r.fmt.inline == Some(id) && r.len > 0 {
                        found = Some(at);
                        break;
                    }
                    at += r.len;
                }
                found
            };
            if let Some(ci) = ci {
                let frame = tab.layouts.get(&s.id).and_then(|l| l.frames.iter().find(|f| f.lines.iter().any(|x| x.para == pi)).map(|f| f.node)).or_else(|| s.frames.first().copied())?;
                return Some((frame, s.id, pi, ci));
            }
        }
    }
    None
}

impl App {
    /// The Text tool on an object anchored in a text (2026-12-26): the object chosen as text there
    /// (its paragraph, or its character), for the paragraph's options and the text's. Whether it
    /// was one.
    pub(crate) fn edit_text_at_object(&mut self, id: u64) -> bool {
        let Some((frame, story, pi, ci)) = self.tab().and_then(|t| anchor_spot(t, id)) else { return false };
        let as_char = self.tab().and_then(|t| t.doc.story(story)).and_then(|s| s.paras.get(pi)).is_some_and(|p| p.anchor.is_none());
        let tab = &mut self.docs[self.active];
        let caret = if as_char { (pi, ci + 1) } else { (pi, ci) };
        tab.text = Some(crate::app::TextEdit { node: frame, story, caret, anchor: (pi, ci) });
        tab.sel = vec![frame];
        tab.typing_snap = false;
        if let Some(p) = tab.page_of(frame) {
            tab.page = p;
        }
        true
    }
}

/// Objects anchored as characters: each on its character's line, its foot on the baseline at the
/// character's place, on that frame's Lienzo.
pub fn place_inline(doc: &mut Document, layouts: &std::collections::HashMap<u64, crate::text::StoryLayout>) {
    let mut todo: Vec<(u64, u64, Point)> = vec![];
    for s in &doc.stories {
        let Some(l) = layouts.get(&s.id) else { continue };
        for (pi, p) in s.paras.iter().enumerate() {
            let mut ci = 0;
            for r in &p.runs {
                if let (Some(id), true) = (r.fmt.inline, r.len > 0) {
                    'find: for f in &l.frames {
                        if f.warp.is_some() {
                            continue;
                        }
                        for line in &f.lines {
                            if line.para == pi && ci >= line.start && ci < line.end.max(line.start + 1) {
                                let x = line.carets.get(ci - line.start).copied().unwrap_or(0.0);
                                todo.push((id, f.node, Point::new(x, line.baseline)));
                                break 'find;
                            }
                        }
                    }
                }
                ci += r.len;
            }
        }
    }
    for (id, frame, at) in todo {
        let Some(fxf) = (match doc.get(frame).map(|n| &n.kind) {
            Some(Kind::Text(t)) => Some(t.xf.a()),
            _ => None,
        }) else {
            continue;
        };
        let foot = fxf * at;
        to_frames_lienzo(doc, id, frame);
        if let Some(n) = doc.get_mut(id) {
            if let Some(b) = n.page_bounds() {
                let d = foot - Point::new(b.x0, b.y1);
                if d.hypot() > 0.01 {
                    n.transform_by(Affine::translate(d));
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Wrapping

/// What an object keeps text away from in a frame: a box or outlines (in the frame's own units),
/// how far from the outlines, on which side, and whether nothing goes beside it (Saltar objeto)
/// or from its top on in the column (Saltar a la columna siguiente).
#[derive(Clone, Debug)]
pub struct Excl {
    pub rect: Rect,
    /// Outlines instead of the box (closed, flattened).
    pub rings: Vec<Vec<Point>>,
    /// How far from the outlines text keeps (the box has it already).
    pub pad: f64,
    pub side: WrapSide,
    pub jump: bool,
    pub to_column: bool,
}

impl Excl {
    /// What it takes of the band y0..y1, from left to right; none when it doesn't reach it.
    pub fn span(&self, y0: f64, y1: f64) -> Option<(f64, f64)> {
        if self.to_column {
            return (y1 > self.rect.y0).then_some((f64::NEG_INFINITY, f64::INFINITY));
        }
        if self.rect.y1 <= y0 || self.rect.y0 >= y1 {
            return None;
        }
        if self.jump {
            return Some((f64::NEG_INFINITY, f64::INFINITY));
        }
        if self.rings.is_empty() {
            return Some((self.rect.x0, self.rect.x1));
        }
        // The outlines' reach within the band, widened by the distance.
        let (a, b) = (y0 - self.pad, y1 + self.pad);
        let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
        for ring in &self.rings {
            let n = ring.len();
            for i in 0..n {
                let (p, q) = (ring[i], ring[(i + 1) % n]);
                let (ylo, yhi) = (p.y.min(q.y), p.y.max(q.y));
                if yhi < a || ylo > b {
                    continue;
                }
                if (q.y - p.y).abs() < 1e-12 {
                    lo = lo.min(p.x.min(q.x));
                    hi = hi.max(p.x.max(q.x));
                    continue;
                }
                let x_at = |y: f64| p.x + (q.x - p.x) * ((y - p.y) / (q.y - p.y)).clamp(0.0, 1.0);
                for y in [ylo.max(a), yhi.min(b)] {
                    let x = x_at(y);
                    lo = lo.min(x);
                    hi = hi.max(x);
                }
            }
        }
        (lo <= hi).then(|| (lo - self.pad, hi + self.pad))
    }
}

/// The free spans of [x0, x1] on the band y0..y1 once the objects' exclusions are taken out
/// (each on the side it lets text flow on).
pub fn free_spans(x0: f64, x1: f64, y0: f64, y1: f64, ex: &[Excl]) -> Vec<(f64, f64)> {
    let mut spans = vec![(x0, x1)];
    for e in ex {
        // Jumping it, or going on in the next column, only where it is: the other columns keep
        // their text.
        if (e.jump || e.to_column) && (e.rect.x1 <= x0 || e.rect.x0 >= x1) {
            continue;
        }
        let Some((mut a, mut b)) = e.span(y0, y1) else { continue };
        match e.side {
            WrapSide::Both => {}
            // Text only on its left: nothing at its right.
            WrapSide::Left => b = f64::INFINITY,
            WrapSide::Right => a = f64::NEG_INFINITY,
            WrapSide::Largest => {
                if a - x0 >= x1 - b {
                    b = f64::INFINITY;
                } else {
                    a = f64::NEG_INFINITY;
                }
            }
        }
        if b <= x0 || a >= x1 {
            continue;
        }
        let mut next = vec![];
        for (s, t) in spans {
            if b <= s || a >= t {
                next.push((s, t));
                continue;
            }
            if a > s {
                next.push((s, a));
            }
            if b < t {
                next.push((b, t));
            }
        }
        spans = next;
    }
    spans
}

/// The box an object keeps text away from (with its distances), on its Lienzo.
pub fn wrap_box(n: &Node) -> Option<Rect> {
    let b = n.page_bounds()?;
    let [ot, or, ob, ol] = n.wrap_sides.unwrap_or([n.wrap_offset; 4]);
    Some(Rect::new(b.x0 - ol.max(0.0), b.y0 - ot.max(0.0), b.x1 + or.max(0.0), b.y1 + ob.max(0.0)))
}

/// A path flattened into closed outlines, each as its points.
fn rings_of(b: &kurbo::BezPath, tol: f64) -> Vec<Vec<Point>> {
    let mut out: Vec<Vec<Point>> = vec![];
    kurbo::flatten(b.elements().iter().copied(), tol, |el| match el {
        kurbo::PathEl::MoveTo(p) => out.push(vec![p]),
        kurbo::PathEl::LineTo(p) => {
            if let Some(r) = out.last_mut() {
                r.push(p);
            }
        }
        _ => {}
    });
    out.retain(|r| r.len() >= 2);
    out
}

/// An object's own shape on its Lienzo as closed outlines (a group's members' together; what has
/// no outline of its own, its box).
pub fn shape_rings(n: &Node) -> Vec<Vec<Point>> {
    let mut out = vec![];
    collect_rings(n, &mut out);
    out
}

fn collect_rings(n: &Node, out: &mut Vec<Vec<Point>>) {
    match &n.kind {
        Kind::Shape(s) if !matches!(s.geom, Geom::Table(_)) => {
            let raw = s.geom.to_bez();
            if raw.elements().is_empty() {
                return;
            }
            let mut b = if n.vfx.warps() { n.vfx.warp_path(&raw, s.local_bounds()) } else { raw };
            b.apply_affine(s.xf.a());
            out.extend(rings_of(&b, 0.5));
        }
        Kind::Group => {
            for c in &n.children {
                collect_rings(c, out);
            }
        }
        Kind::Text(t) => {
            let a = t.xf.a();
            out.push([(0.0, 0.0), (t.w, 0.0), (t.w, t.h), (0.0, t.h)].iter().map(|(x, y)| a * Point::new(*x, *y)).collect());
        }
        _ => {
            if let Some(b) = n.page_bounds() {
                out.push(vec![Point::new(b.x0, b.y0), Point::new(b.x1, b.y0), Point::new(b.x1, b.y1), Point::new(b.x0, b.y1)]);
            }
        }
    }
}

/// An object's own wrap contour («Contorno personalizado») on its Lienzo.
pub fn custom_ring(n: &Node) -> Option<Vec<Point>> {
    let b = n.page_bounds()?;
    let pts = n.wrap_path.as_ref()?;
    (pts.len() >= 3).then(|| pts.iter().map(|q| Point::new(b.x0 + q[0] * b.width(), b.y0 + q[1] * b.height())).collect())
}

/// A wrap contour to start from: the object's shape (16 nodes round it at its distance) or its
/// box (its corners and the middle of its sides), as fractions of its box.
pub fn default_wrap_path(n: &Node) -> Vec<[f64; 2]> {
    let Some(b) = n.page_bounds().filter(|b| b.width() > 1e-6 && b.height() > 1e-6) else {
        return vec![[0.0, 0.0], [0.5, 0.0], [1.0, 0.0], [1.0, 0.5], [1.0, 1.0], [0.5, 1.0], [0.0, 1.0], [0.0, 0.5]];
    };
    let to_uv = |p: Point| [(p.x - b.x0) / b.width(), (p.y - b.y0) / b.height()];
    if n.wrap == WrapMode::Contour {
        // The outline's points, close together.
        let mut pts: Vec<Point> = vec![];
        for ring in shape_rings(n) {
            let k = ring.len();
            for i in 0..k {
                let (p, q) = (ring[i], ring[(i + 1) % k]);
                let steps = ((p.distance(q) / (b.width().max(b.height()) / 48.0)).ceil() as usize).clamp(1, 64);
                for s in 0..steps {
                    pts.push(p.lerp(q, s as f64 / steps as f64));
                }
            }
        }
        if pts.len() >= 3 {
            let c = b.center();
            let off = n.wrap_offset.max(0.0);
            let k = 16;
            return (0..k)
                .map(|i| {
                    let a = std::f64::consts::TAU * i as f64 / k as f64 - std::f64::consts::FRAC_PI_2;
                    let d = Vec2::new(a.cos(), a.sin());
                    // The outline's farthest point that way (within a sixteenth of a turn).
                    let half = std::f64::consts::PI / k as f64;
                    let mut best = f64::NEG_INFINITY;
                    for p in &pts {
                        let v = *p - c;
                        let diff = (v.y.atan2(v.x) - a + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) - std::f64::consts::PI;
                        if diff.abs() <= half {
                            best = best.max(v.dot(d));
                        }
                    }
                    if !best.is_finite() {
                        best = pts.iter().map(|p| (*p - c).dot(d)).fold(0.0, f64::max);
                    }
                    to_uv(c + d * (best.max(0.0) + off))
                })
                .collect();
        }
    }
    let r = wrap_box(n).unwrap_or(b);
    let (cx, cy) = (r.center().x, r.center().y);
    [(r.x0, r.y0), (cx, r.y0), (r.x1, r.y0), (r.x1, cy), (r.x1, r.y1), (cx, r.y1), (r.x0, r.y1), (r.x0, cy)].iter().map(|(x, y)| to_uv(Point::new(*x, *y))).collect()
}

/// What object `n` keeps text away from, through `inv` (from its Lienzo to the frame's units).
pub fn exclusion(n: &Node, inv: Affine) -> Option<Excl> {
    let boxed = |jump: bool, to_column: bool| wrap_box(n).map(|r| Excl { rect: inv.transform_rect_bbox(r), rings: vec![], pad: 0.0, side: n.wrap_side, jump, to_column });
    let ringed = |rings: Vec<Vec<Point>>, pad: f64| {
        let rings: Vec<Vec<Point>> = rings.into_iter().map(|r| r.into_iter().map(|p| inv * p).collect()).collect();
        let mut rect: Option<Rect> = None;
        for p in rings.iter().flatten() {
            let q = Rect::from_points(*p, *p);
            rect = Some(rect.map_or(q, |r| r.union(q)));
        }
        rect.map(|r| Excl { rect: r.inflate(pad, pad), rings, pad, side: n.wrap_side, jump: false, to_column: false })
    };
    match n.wrap {
        WrapMode::None => None,
        WrapMode::Box => boxed(false, false),
        WrapMode::Jump => boxed(true, false),
        WrapMode::Column => boxed(false, true),
        WrapMode::Contour => ringed(shape_rings(n), n.wrap_offset.max(0.0)),
        WrapMode::Custom => match custom_ring(n) {
            Some(r) => ringed(vec![r], 0.0),
            None => boxed(false, false),
        },
    }
}

/// Puts wrap mode `m` on `n`; a contour of its own starts from the boundary it had.
pub fn set_wrap(n: &mut Node, m: WrapMode) {
    if m == WrapMode::Custom && n.wrap_path.as_ref().is_none_or(|p| p.len() < 3) {
        n.wrap_path = Some(default_wrap_path(n));
    }
    n.wrap = m;
}

// ---------------------------------------------------------------------------------------------
// On the Lienzo

/// The text frame at `pt` on Lienzo `page` (the topmost), leaving out `skip` (what's being
/// anchored) and, with `frames_only`, artistic texts.
fn text_at(tab: &DocTab, page: usize, pt: Point, skip: &[u64], frames_only: bool) -> Option<u64> {
    let pg = tab.pages().get(page)?;
    let mut found = None;
    for l in &pg.layers {
        if !l.visible {
            continue;
        }
        l.walk(&mut |n| {
            if skip.contains(&n.id) || !n.visible {
                return;
            }
            if let Kind::Text(t) = &n.kind {
                if frames_only && t.kind != TextKind::Frame {
                    return;
                }
                let q = t.xf.a().inverse() * pt;
                if q.x >= -2.0 && q.y >= -2.0 && q.x <= t.w + 2.0 && q.y <= t.h + 2.0 {
                    found = Some(n.id);
                }
            }
        });
    }
    found
}

/// What a pick would anchor to under the pointer: the frame, and for a paragraph or a character
/// its story, paragraph and character.
#[derive(Clone, Copy, Debug)]
struct Target {
    frame: u64,
    story: u64,
    para: usize,
    ch: usize,
}

impl App {
    /// The target under screen point `pos` for anchoring the objects `skip` as `kind`.
    fn anchor_target(&self, pos: Pos2, kind: AnchorKind, skip: &[u64]) -> Option<Target> {
        let tab = self.tab()?;
        let (page, pt) = self.page_point(tab, pos);
        let frame = text_at(tab, page, pt, skip, kind == AnchorKind::Para)?;
        let Kind::Text(t) = &tab.doc.get(frame)?.kind else { return None };
        if kind == AnchorKind::Frame {
            return Some(Target { frame, story: t.story, para: 0, ch: 0 });
        }
        let l = tab.layouts.get(&t.story)?;
        let local = t.xf.a().inverse() * pt;
        let (para, ch) = l.hit(frame, local)?;
        // Only real paragraphs (not endnotes set after the text, nor other objects' places).
        let story = tab.doc.story(t.story)?;
        if para >= story.paras.len() || story.paras[para].anchor.is_some() {
            return None;
        }
        Some(Target { frame, story: t.story, para, ch })
    }

    /// «Anclar a texto»: `kind` 0 with a paragraph, 1 as a character, 2 to a text frame (each
    /// then waits for a click on the text), 3 «Desanclar de texto».
    pub(crate) fn anchor_start(&mut self, kind: u8, now: f64) {
        let ids: Vec<u64> = self.tab().map(|t| t.sel.clone()).unwrap_or_default();
        if ids.is_empty() {
            self.notify("Elige primero el objeto, el gráfico o la imagen que quieres anclar.", now);
            return;
        }
        match AnchorKind::from_code(kind) {
            None => {
                let mut any = false;
                self.edit("Desanclar de texto", |t| {
                    for id in &ids {
                        any |= unanchor(&mut t.doc, *id);
                    }
                    t.touch();
                });
                if !any {
                    self.notify("Lo elegido no estaba anclado a ningún texto.", now);
                }
                self.anchor_pick = None;
            }
            Some(k) => {
                self.wrap_edit = None;
                self.anchor_pick = Some((k, ids));
                self.hint = match k {
                    AnchorKind::Para => "Haz clic en el párrafo al que anclar (Esc: cancelar)".into(),
                    AnchorKind::Char => "Haz clic en el lugar del texto donde irá como un carácter (Esc: cancelar)".into(),
                    AnchorKind::Frame => "Haz clic en la caja de texto a la que anclar (Esc: cancelar)".into(),
                };
            }
        }
    }

    /// A click while choosing where to anchor: anchors there (or, away from any text, gives up).
    pub(crate) fn anchor_pick_press(&mut self, pos: Pos2, now: f64) {
        let Some((kind, ids)) = self.anchor_pick.take() else { return };
        self.hint.clear();
        let Some(target) = self.anchor_target(pos, kind, &ids) else {
            self.notify("No había texto ahí: no se ancló nada.", now);
            return;
        };
        // Whether it goes after the paragraph: when it doesn't sit above the paragraph's middle.
        let after = self.tab().map(|tab| {
            let Some(l) = tab.layouts.get(&target.story) else { return true };
            let Some(f) = l.frame(target.frame) else { return true };
            let lines: Vec<&crate::compose::LLine> = f.lines.iter().filter(|x| x.para == target.para).collect();
            let Some(fxf) = (match tab.doc.get(target.frame).map(|n| &n.kind) {
                Some(Kind::Text(t)) => Some(t.xf.a()),
                _ => None,
            }) else {
                return true;
            };
            let (top, bottom) = (lines.iter().map(|x| x.top).fold(f64::MAX, f64::min), lines.iter().map(|x| x.bottom).fold(f64::MIN, f64::max));
            if lines.is_empty() {
                return true;
            }
            let mid = (fxf * Point::new(0.0, (top + bottom) / 2.0)).y;
            let obj = ids.iter().filter_map(|id| tab.doc.get(*id).and_then(|n| n.page_bounds())).map(|b| b.center().y).next();
            let same_page = ids.first().and_then(|id| tab.page_of(*id)) == tab.page_of(target.frame);
            !(same_page && obj.is_some_and(|y| y < mid))
        });
        let label = match kind {
            AnchorKind::Para => "Anclar con el párrafo",
            AnchorKind::Char => "Anclar como carácter",
            AnchorKind::Frame => "Anclar a caja de texto",
        };
        let mut done = 0;
        self.edit(label, |t| {
            let mut ch = target.ch;
            let mut para = target.para;
            for id in &ids {
                if *id == target.frame {
                    continue;
                }
                let ok = match kind {
                    AnchorKind::Para => {
                        let ok = anchor_paragraph(&mut t.doc, *id, target.story, para, after.unwrap_or(true));
                        // The next one after this one.
                        if ok && after.unwrap_or(true) {
                            para += 1;
                        } else if ok {
                            para += 1;
                        }
                        ok
                    }
                    AnchorKind::Char => {
                        let ok = anchor_char(&mut t.doc, *id, target.story, para, ch);
                        if ok {
                            ch += 1;
                        }
                        ok
                    }
                    AnchorKind::Frame => anchor_frame(&mut t.doc, *id, target.frame),
                };
                if ok {
                    done += 1;
                }
            }
            t.touch();
        });
        if done == 0 {
            self.notify("No se pudo anclar ahí.", now);
        }
    }

    /// Esc gives up choosing where to anchor and ends editing a wrap contour; one whose object
    /// is gone (or no longer has its own contour) ends too.
    pub(crate) fn anchors_keys(&mut self, ctx: &egui::Context) {
        if (self.anchor_pick.is_some() || self.wrap_edit.is_some()) && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.anchor_pick = None;
            self.wrap_edit = None;
            self.hint.clear();
        }
        if let Some(id) = self.wrap_edit {
            let ok = self.tab().and_then(|t| t.doc.get(id)).is_some_and(|n| n.wrap == WrapMode::Custom && n.wrap_path.as_ref().is_some_and(|p| p.len() >= 3));
            if !ok {
                self.wrap_edit = None;
            }
        }
    }

    /// «Editar contorno de ajuste»: the chosen object's own wrap contour (made from the boundary
    /// it has) shown on the Lienzo to change.
    pub(crate) fn wrap_edit_start(&mut self, now: f64) {
        let Some(id) = self.tab().and_then(|t| t.first_selected()).map(|n| n.id) else {
            self.notify("Elige primero el objeto que el texto rodea.", now);
            return;
        };
        self.anchor_pick = None;
        self.edit("Contorno de ajuste", |t| {
            if let Some(n) = t.doc.get_mut(id) {
                if n.wrap != WrapMode::Custom {
                    let from = if n.wrap == WrapMode::None { WrapMode::Box } else { n.wrap };
                    n.wrap = from;
                    n.wrap_path = Some(default_wrap_path(n));
                    n.wrap = WrapMode::Custom;
                }
            }
            t.touch();
        });
        self.wrap_edit = Some(id);
        self.hint = "Arrastra los nodos del contorno; clic en su línea: un nodo más; ⌥ clic en un nodo: quitarlo (Esc: terminar)".into();
    }

    /// The contour being edited on the screen: its object, its Lienzo and its nodes there.
    fn wrap_nodes_on_screen(&self) -> Option<(u64, usize, Vec<Pos2>)> {
        let id = self.wrap_edit?;
        let tab = self.tab()?;
        let n = tab.doc.get(id)?;
        let page = tab.page_of(id)?;
        let ring = custom_ring(n)?;
        Some((id, page, ring.iter().map(|p| crate::canvas::page_to_screen(tab, self.canvas_rect, page, *p)).collect()))
    }

    /// A press while a wrap contour is edited: a node pressed moves (⌥: goes), a press on its
    /// line adds a node there and moves it; anywhere else ends the editing (and the press goes on
    /// to the tool). Whether the press was used.
    pub(crate) fn wrap_edit_press(&mut self, pos: Pos2, alt: bool) -> bool {
        let Some((id, page, pts)) = self.wrap_nodes_on_screen() else {
            self.wrap_edit = None;
            return false;
        };
        let k = pts.len();
        if let Some(i) = (0..k).filter(|i| pts[*i].distance(pos) <= 7.0).min_by(|a, b| pts[*a].distance(pos).total_cmp(&pts[*b].distance(pos))) {
            if alt {
                if k > 3 {
                    self.edit("Quitar nodo del contorno", |t| {
                        if let Some(p) = t.doc.get_mut(id).and_then(|n| n.wrap_path.as_mut()) {
                            if i < p.len() {
                                p.remove(i);
                            }
                        }
                        t.touch();
                    });
                }
                return true;
            }
            self.drag = crate::tools::Drag::WrapNode { page, id, index: i };
            return true;
        }
        // On its line: a node there.
        let near = (0..k)
            .map(|i| {
                let (a, b) = (pts[i], pts[(i + 1) % k]);
                let ab = b - a;
                let t = ((pos - a).dot(ab) / ab.length_sq().max(1e-6)).clamp(0.0, 1.0);
                (i, t, (a + ab * t).distance(pos))
            })
            .min_by(|x, y| x.2.total_cmp(&y.2));
        if let Some((i, t, d)) = near.filter(|x| x.2 <= 6.0) {
            let _ = d;
            self.edit("Añadir nodo al contorno", |tb| {
                if let Some(p) = tb.doc.get_mut(id).and_then(|n| n.wrap_path.as_mut()) {
                    let (a, b) = (p[i], p[(i + 1) % p.len()]);
                    p.insert(i + 1, [a[0] + (b[0] - a[0]) * t as f64, a[1] + (b[1] - a[1]) * t as f64]);
                }
                tb.touch();
            });
            self.drag = crate::tools::Drag::WrapNode { page, id, index: i + 1 };
            return true;
        }
        self.wrap_edit = None;
        self.hint.clear();
        false
    }

    /// A node of the wrap contour dragged to `pt` (Lienzo units).
    pub(crate) fn wrap_node_drag(&mut self, id: u64, index: usize, pt: Point) {
        let Some(b) = self.tab().and_then(|t| t.doc.get(id)).and_then(|n| n.page_bounds()).filter(|b| b.width() > 1e-9 && b.height() > 1e-9) else { return };
        let uv = [(pt.x - b.x0) / b.width(), (pt.y - b.y0) / b.height()];
        self.live_edit("Mover nodo del contorno", |t| {
            if let Some(p) = t.doc.get_mut(id).and_then(|n| n.wrap_path.as_mut()) {
                if let Some(q) = p.get_mut(index) {
                    *q = uv;
                }
            }
            t.touch();
        });
    }

    /// On the Lienzo: the wrap boundary of the chosen objects that push text away, the contour
    /// being edited with its nodes, and, while choosing where to anchor, the paragraph, place or
    /// frame under the pointer lit, with its pointer (a text caret, or a red arrow for frames).
    pub(crate) fn anchors_overlay(&self, ctx: &egui::Context, painter: &egui::Painter, view: egui::Rect) {
        let Some(tab) = self.tab() else { return };
        let pal = self.pal;
        let accent = pal.accent;
        let to_screen = |page: usize, p: Point| crate::canvas::page_to_screen(tab, view, page, p);
        // The boundary text keeps out of, round each chosen object that has one.
        let editing = self.wrap_edit;
        for id in &tab.sel {
            let Some(n) = tab.doc.get(*id) else { continue };
            if n.wrap == WrapMode::None || Some(*id) == editing {
                continue;
            }
            let Some(page) = tab.page_of(*id) else { continue };
            let wrap_col = Color32::from_rgb(0x30, 0xB0, 0xC7);
            let dashed = |pts: Vec<Pos2>| {
                if pts.len() >= 2 {
                    let mut l = pts.clone();
                    l.push(pts[0]);
                    painter.extend(egui::Shape::dashed_line(&l, Stroke::new(1.2, wrap_col), 5.0, 3.0));
                }
            };
            match n.wrap {
                WrapMode::Contour => {
                    let zoom = tab.zoom as f32;
                    for ring in shape_rings(n) {
                        let pts: Vec<Pos2> = ring.iter().map(|p| to_screen(page, *p)).collect();
                        // The band it keeps, then its line.
                        if n.wrap_offset > 0.0 && pts.len() >= 2 {
                            let mut l = pts.clone();
                            l.push(pts[0]);
                            painter.add(egui::Shape::line(l, Stroke::new((2.0 * n.wrap_offset as f32 * zoom).max(1.0), wrap_col.gamma_multiply(0.16))));
                        }
                        dashed(pts);
                    }
                }
                WrapMode::Custom => {
                    if let Some(r) = custom_ring(n) {
                        dashed(r.iter().map(|p| to_screen(page, *p)).collect());
                    }
                }
                _ => {
                    if let Some(r) = wrap_box(n) {
                        dashed([(r.x0, r.y0), (r.x1, r.y0), (r.x1, r.y1), (r.x0, r.y1)].iter().map(|(x, y)| to_screen(page, Point::new(*x, *y))).collect());
                    }
                }
            }
        }
        // The contour being edited: its line and its nodes.
        if let Some((_, _, pts)) = self.wrap_nodes_on_screen() {
            let mut l = pts.clone();
            if let Some(f) = pts.first() {
                l.push(*f);
            }
            painter.add(egui::Shape::line(l, Stroke::new(1.5, accent)));
            let hover = ctx.input(|i| i.pointer.hover_pos());
            for p in &pts {
                let r = egui::Rect::from_center_size(*p, egui::vec2(8.0, 8.0));
                let hot = hover.is_some_and(|h| h.distance(*p) <= 7.0);
                painter.rect_filled(r, 1.0, if hot { accent } else { Color32::WHITE });
                painter.rect_stroke(r, 1.0, Stroke::new(1.2, accent), egui::StrokeKind::Inside);
            }
        }
        // Choosing where to anchor.
        let Some((kind, ids)) = &self.anchor_pick else { return };
        let Some(pos) = ctx.input(|i| i.pointer.hover_pos()).filter(|p| view.contains(*p)) else { return };
        let target = self.anchor_target(pos, *kind, ids);
        if let Some(t) = target {
            let page = tab.page_of(t.frame).unwrap_or(tab.page);
            let fxf = match tab.doc.get(t.frame).map(|n| &n.kind) {
                Some(Kind::Text(x)) => Some((x.xf.a(), x.w, x.h)),
                _ => None,
            };
            if let Some((a, w, h)) = fxf {
                let quad = |r: Rect| -> Vec<Pos2> { [(r.x0, r.y0), (r.x1, r.y0), (r.x1, r.y1), (r.x0, r.y1)].iter().map(|(x, y)| to_screen(page, a * Point::new(*x, *y))).collect() };
                let lit = accent.gamma_multiply(0.22);
                match kind {
                    AnchorKind::Frame => {
                        let q = quad(Rect::new(0.0, 0.0, w, h));
                        painter.add(egui::Shape::convex_polygon(q.clone(), Color32::from_rgb(0xFF, 0x3B, 0x30).gamma_multiply(0.10), Stroke::new(2.0, Color32::from_rgb(0xFF, 0x3B, 0x30))));
                    }
                    AnchorKind::Para => {
                        if let Some(f) = tab.layouts.get(&t.story).and_then(|l| l.frame(t.frame)) {
                            for line in f.lines.iter().filter(|x| x.para == t.para) {
                                let x0 = line.carets.iter().copied().fold(f64::MAX, f64::min);
                                let x1 = line.carets.iter().copied().fold(f64::MIN, f64::max).max(x0 + 8.0);
                                painter.add(egui::Shape::convex_polygon(quad(Rect::new(x0 - 2.0, line.top, x1 + 2.0, line.bottom)), lit, Stroke::NONE));
                            }
                        }
                    }
                    AnchorKind::Char => {
                        if let Some((fid, p0, p1)) = tab.layouts.get(&t.story).and_then(|l| l.caret_line(t.para, t.ch)) {
                            if fid == t.frame {
                                painter.line_segment([to_screen(page, a * p0), to_screen(page, a * p1)], Stroke::new(2.0, accent));
                            }
                        }
                    }
                }
            }
        }
        // Its pointer.
        match kind {
            AnchorKind::Frame => {
                ctx.set_cursor_icon(egui::CursorIcon::None);
                let fg = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("anchor-pointer")));
                paint_red_arrow(&fg, pos);
            }
            _ => ctx.set_cursor_icon(egui::CursorIcon::Text),
        }
        ctx.request_repaint();
    }
}

/// The selection arrow in red, its tip at `at`, with a white edge so it shows on any colour.
fn paint_red_arrow(p: &egui::Painter, at: Pos2) {
    let k = 1.15;
    let pts: Vec<Pos2> = [(0.0, 0.0), (0.0, 15.0), (3.8, 11.4), (6.4, 17.2), (8.8, 16.2), (6.3, 10.6), (11.2, 10.6)].iter().map(|(x, y)| at + egui::vec2(*x * k, *y * k)).collect();
    let mut ring = pts.clone();
    ring.push(pts[0]);
    p.add(egui::Shape::line(ring, Stroke::new(3.0, Color32::WHITE)));
    // The arrow isn't convex: filled in convex parts (three wedges from its tip, and its tail).
    let red = Color32::from_rgb(0xFF, 0x3B, 0x30);
    for part in [vec![pts[0], pts[1], pts[2]], vec![pts[0], pts[2], pts[5]], vec![pts[0], pts[5], pts[6]], vec![pts[2], pts[3], pts[4], pts[5]]] {
        p.add(egui::Shape::convex_polygon(part, red, Stroke::NONE));
    }
    let mut edge = pts.clone();
    edge.push(pts[0]);
    p.add(egui::Shape::line(edge, Stroke::new(1.0, Color32::from_rgb(0xB0, 0x1E, 0x16))));
}

// ---------------------------------------------------------------------------------------------
// Checks

/// Self-checks: anchoring with a paragraph, as a character and to a frame, letting go, and the
/// wrap modes (box, shape, jump, column, own contour, one side) making room in a frame.
pub fn selftest_checks(fonts: &crate::text::FontDb) -> Vec<(String, bool)> {
    let mut out = vec![];
    let mut tab = crate::pennodes::check_tab();
    let story_text = "Primer párrafo con algunas palabras para que ocupe más de una línea en su caja.\nSegundo párrafo, también con palabras.";
    let cf = CharFmt { family: crate::text::DEFAULT_FAMILY.into(), style: "Regular".into(), size: 12.0, color: Rgba::BLACK, ..CharFmt::default() };
    let paras: Vec<Para> = story_text.split('\n').map(|s| Para::new(s, "[Párrafo básico]", cf.clone(), ParaFmt::default())).collect();
    let (frame, sid) = crate::sample::text_node(&mut tab.doc, "Marco", 40.0, 40.0, 220.0, 300.0, paras, 1);
    let fid = frame.id;
    tab.insert(0, frame);
    let oid = tab.doc.new_id();
    let obj = Node::new(oid, "Rectángulo", Kind::Shape(ShapeData { geom: Geom::Rect { w: 30.0, h: 20.0, r: 0.0, rc: None, ck: None }, fill: Paint::Solid(Rgba::BLACK), stroke: StrokeStyle::default(), xf: Xf::translate(400.0, 400.0), frame: false }));
    tab.insert(0, obj);
    let lay = |tab: &mut DocTab| {
        tab.touch();
        tab.relayout(fonts);
    };
    lay(&mut tab);
    // As a character: it takes its place in the first line and sits on its baseline.
    let ok = anchor_char(&mut tab.doc, oid, sid, 0, 6);
    lay(&mut tab);
    let b = tab.doc.get(oid).and_then(|n| n.page_bounds()).unwrap_or(Rect::ZERO);
    let line = tab.layouts.get(&sid).and_then(|l| l.frames.first()).and_then(|f| f.lines.first().cloned());
    let on_line = line.as_ref().is_some_and(|l| (b.y1 - (40.0 + l.baseline)).abs() < 0.6 && (b.x0 - (40.0 + l.carets.get(6).copied().unwrap_or(-99.0))).abs() < 0.6);
    let kept = matches!(tab.doc.get(oid).map(|n| &n.kind), Some(Kind::Shape(s)) if matches!(s.geom, Geom::Rect { w, h, .. } if w == 30.0 && h == 20.0));
    out.push((format!("anclar como carácter: en su línea, sobre la línea base ({on_line}), sin cambiar el objeto ({kept})"), ok && on_line && kept && anchored(&tab.doc, oid) == Some(AnchorKind::Char)));
    // Moving with the text: three letters typed before it push it right.
    let x_before = b.x0;
    if let Some(s) = tab.doc.story_mut(sid) {
        let f = s.paras[0].typing_fmt(0);
        s.paras[0].insert(0, "ABC", f);
    }
    lay(&mut tab);
    let x_after = tab.doc.get(oid).and_then(|n| n.page_bounds()).map(|b| b.x0).unwrap_or(0.0);
    out.push((format!("un objeto anclado como carácter se mueve con el texto ({x_before:.1} → {x_after:.1} pt)"), x_after > x_before + 5.0));
    // With a paragraph: after the first one, below its lines.
    let ok = anchor_paragraph(&mut tab.doc, oid, sid, 0, true);
    lay(&mut tab);
    let first_bottom = tab.layouts.get(&sid).and_then(|l| l.frames.first()).map(|f| f.lines.iter().filter(|l| l.para == 0).map(|l| l.bottom).fold(0.0, f64::max)).unwrap_or(0.0);
    let b = tab.doc.get(oid).and_then(|n| n.page_bounds()).unwrap_or(Rect::ZERO);
    let second_top = tab.layouts.get(&sid).and_then(|l| l.frames.first()).and_then(|f| f.lines.iter().find(|l| l.para == 2).map(|l| l.top)).unwrap_or(0.0);
    let between = b.y0 >= 40.0 + first_bottom - 0.5 && b.y1 <= 40.0 + second_top + 0.5;
    let inline_gone = tab.doc.story(sid).is_some_and(|s| !s.paras.iter().any(|p| p.text.contains(OBJECT_CHAR)));
    out.push((format!("anclar con el párrafo: entre los dos párrafos ({between}), sin su carácter de antes ({inline_gone})"), ok && between && inline_gone && anchored(&tab.doc, oid) == Some(AnchorKind::Para)));
    // To the frame: the frame moved, the object goes with it; moved on its own, it stays.
    let ok = anchor_frame(&mut tab.doc, oid, fid);
    lay(&mut tab);
    let b0 = tab.doc.get(oid).and_then(|n| n.page_bounds()).unwrap_or(Rect::ZERO);
    if let Some(Kind::Text(t)) = tab.doc.get_mut(fid).map(|n| &mut n.kind) {
        t.xf.set(Affine::translate((100.0, 70.0)));
    }
    lay(&mut tab);
    let b1 = tab.doc.get(oid).and_then(|n| n.page_bounds()).unwrap_or(Rect::ZERO);
    let followed = (b1.x0 - b0.x0 - 60.0).abs() < 0.01 && (b1.y0 - b0.y0 - 30.0).abs() < 0.01;
    if let Some(n) = tab.doc.get_mut(oid) {
        n.transform_by(Affine::translate((15.0, 0.0)));
    }
    lay(&mut tab);
    let b2 = tab.doc.get(oid).and_then(|n| n.page_bounds()).unwrap_or(Rect::ZERO);
    let free = (b2.x0 - b1.x0 - 15.0).abs() < 0.01;
    let no_para = tab.doc.story(sid).is_some_and(|s| !s.paras.iter().any(|p| p.anchor == Some(oid)));
    out.push((format!("anclar a caja de texto: sigue a la caja ({followed}), se mueve por su cuenta ({free}), sin su párrafo de antes ({no_para})"), ok && followed && free && no_para));
    let let_go = unanchor(&mut tab.doc, oid) && anchored(&tab.doc, oid).is_none();
    out.push(("desanclar de texto: queda suelto".into(), let_go));
    // Wrapping: each mode makes room in a frame's lines.
    let r = Rect::new(50.0, 50.0, 100.0, 100.0);
    let mut n = Node::new(1, "Forma", Kind::Shape(ShapeData { geom: Geom::Ellipse { w: 50.0, h: 50.0 }, fill: Paint::Solid(Rgba::BLACK), stroke: StrokeStyle::default(), xf: Xf::translate(r.x0, r.y0), frame: false }));
    n.wrap_offset = 5.0;
    let room = |n: &Node, y0: f64, y1: f64| free_spans(0.0, 300.0, y0, y1, &exclusion(n, Affine::IDENTITY).into_iter().collect::<Vec<_>>());
    n.wrap = WrapMode::Box;
    let boxed = room(&n, 46.0, 48.0);
    n.wrap = WrapMode::Contour;
    let shaped = room(&n, 46.0, 48.0);
    n.wrap = WrapMode::Jump;
    let jumped = room(&n, 60.0, 70.0);
    n.wrap = WrapMode::Column;
    let column = room(&n, 200.0, 210.0);
    n.wrap = WrapMode::Box;
    n.wrap_side = WrapSide::Left;
    let left = room(&n, 60.0, 70.0);
    n.wrap_side = WrapSide::Both;
    set_wrap(&mut n, WrapMode::Custom);
    let custom = n.wrap_path.as_ref().map(|p| p.len()).unwrap_or(0);
    let custom_room = room(&n, 60.0, 70.0);
    let ok_box = boxed.len() == 2 && (boxed[0].1 - 45.0).abs() < 0.01 && (boxed[1].0 - 105.0).abs() < 0.01;
    // Near its top the circle is narrow: its shape leaves more room than its box.
    let ok_shape = shaped.len() == 2 && shaped[0].1 > boxed[0].1 + 5.0 && shaped[1].0 < boxed[1].0 - 5.0;
    let ok_jump = jumped.is_empty();
    let ok_column = column.is_empty();
    let ok_left = left.len() == 1 && (left[0].1 - 45.0).abs() < 0.01;
    let ok_custom = custom == 8 && custom_room.len() == 2;
    out.push((format!("ajuste de texto: cuadro {ok_box}, forma {ok_shape}, saltar {ok_jump}, columna siguiente {ok_column}, solo a la izquierda {ok_left}, contorno propio de {custom} nodos {ok_custom}"), ok_box && ok_shape && ok_jump && ok_column && ok_left && ok_custom));
    out
}
