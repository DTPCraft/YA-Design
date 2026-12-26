//! A paragraph text frame resized with ⇧⌘ held (⇧ Ctrl on other systems; asked for on
//! 2026-12-26): what it holds grows or shrinks with it — the letters and everything measured in
//! points in its paragraphs, its insets and gutter, and the tables, charts and pictures anchored
//! in its text (or to it, inside it). Without the keys the frame alone changes and its text flows
//! again, as before.
//!
//! The press keeps the frames' stories and those objects as they were; every step of the drag
//! starts from them again, so letting the keys go mid-drag puts the text back as it was.

use crate::app::App;
use crate::model::*;
use kurbo::{Affine, Point};

/// What a frame's content was when its resizing began.
#[derive(Clone, Default)]
pub struct ScaleOrig {
    /// The stories of the paragraph frames being resized.
    pub stories: Vec<Story>,
    /// Their frames' insets and gutters: (id, inset, insets, gutter).
    pub frames: Vec<(u64, f64, Option<[f64; 4]>, f64)>,
    /// The objects anchored in those stories, or to those frames inside them.
    pub objects: Vec<(u64, Node)>,
}

/// Everything in story `s` measured in points, scaled `sx` across and `sy` down: the letters'
/// size (and their horizontal scale when it stretches), their baseline shift, lines and strokes,
/// a character moved on its own, indents, tabs, spacing and fixed leading.
pub fn scale_story_text(s: &mut Story, sx: f64, sy: f64) {
    if !(sx > 1e-6 && sy > 1e-6 && sx.is_finite() && sy.is_finite()) {
        return;
    }
    let (k, r) = (sy, sx / sy);
    let stretch = Affine::scale_non_uniform(sx, sy);
    let undo = stretch.inverse();
    let line = |st: &mut StrokeStyle| {
        st.width *= k;
        st.line_gap *= k;
        for l in &mut st.lines {
            l.width *= k;
            l.gap *= k;
        }
    };
    for p in &mut s.paras {
        for run in &mut p.runs {
            let f = &mut run.fmt;
            f.size = (f.size * k).max(0.1);
            f.baseline *= k;
            f.hscale = (f.hscale * r).clamp(1.0, 10_000.0);
            f.under.weight *= k;
            f.under.offset *= k;
            f.strike_opts.weight *= k;
            f.strike_opts.offset *= k;
            if let Some(st) = f.stroke.as_mut() {
                line(&mut st.style);
            }
            if let Some(pl) = f.place.as_mut() {
                *pl = (stretch * Affine::new(*pl) * undo).as_coeffs();
            }
        }
        let pf = &mut p.fmt;
        for v in [&mut pf.first_indent, &mut pf.left_indent, &mut pf.right_indent, &mut pf.last_indent, &mut pf.tab_every] {
            *v *= sx;
        }
        pf.space_before *= sy;
        pf.space_after *= sy;
        if let Leading::Fixed(v) = &mut pf.leading {
            *v *= sy;
        }
        for tb in &mut pf.tabs {
            tb.pos *= sx;
        }
    }
}

/// The ids of what's anchored in story `s` (with a paragraph or as a character).
fn anchored_in(s: &Story) -> Vec<u64> {
    let mut out = vec![];
    for p in &s.paras {
        if let Some(id) = p.anchor {
            out.push(id);
        }
        for r in &p.runs {
            if let Some(id) = r.fmt.inline {
                if !out.contains(&id) {
                    out.push(id);
                }
            }
        }
    }
    out
}

/// The paragraph frames among `ids`: their stories and what they hold as they are now (none
/// when there's no paragraph frame among them).
pub fn keep(doc: &Document, ids: &[u64]) -> Option<ScaleOrig> {
    let mut o = ScaleOrig::default();
    for id in ids {
        let Some(n) = doc.get(*id) else { continue };
        let Kind::Text(t) = &n.kind else { continue };
        if t.kind != TextKind::Frame {
            continue;
        }
        o.frames.push((*id, t.inset, t.opts.insets, t.gutter));
        if let Some(s) = doc.story(t.story) {
            if !o.stories.iter().any(|x| x.id == s.id) {
                for a in anchored_in(s) {
                    if let Some(m) = doc.get(a) {
                        o.objects.push((a, m.clone()));
                    }
                }
                o.stories.push(s.clone());
            }
        }
        // Objects anchored to the frame, inside it.
        let fb = n.page_bounds();
        for pg in doc.pages.iter().chain(doc.masters.iter()) {
            for l in &pg.layers {
                l.walk(&mut |c| {
                    if c.frame_anchor.as_ref().is_some_and(|fa| fa.frame == *id) && c.page_bounds().zip(fb).is_some_and(|(b, f)| f.inflate(1.0, 1.0).contains(b.center())) && !o.objects.iter().any(|(x, _)| *x == c.id) {
                        o.objects.push((c.id, c.clone()));
                    }
                });
            }
        }
    }
    (!o.frames.is_empty()).then_some(o)
}

/// What `orig` kept, put back in `doc`, scaled `sx` across and `sy` down with `on` (each anchored
/// object about its own corner; where the text puts it stays the text's to say).
pub fn apply(doc: &mut Document, orig: &ScaleOrig, on: bool, sx: f64, sy: f64) {
    let (sx, sy) = (sx.abs().max(1e-3), sy.abs().max(1e-3));
    for s in &orig.stories {
        if let Some(st) = doc.story_mut(s.id) {
            *st = s.clone();
            if on {
                scale_story_text(st, sx, sy);
            }
        }
    }
    let (kx, ky, k) = if on { (sx, sy, (sx * sy).sqrt()) } else { (1.0, 1.0, 1.0) };
    for (id, inset, insets, gutter) in &orig.frames {
        if let Some(Kind::Text(t)) = doc.get_mut(*id).map(|n| &mut n.kind) {
            t.inset = inset * k;
            t.opts.insets = insets.map(|v| [v[0] * ky, v[1] * kx, v[2] * ky, v[3] * kx]);
            t.gutter = gutter * kx;
        }
    }
    for (id, n) in &orig.objects {
        let mut c = n.clone();
        if on {
            if let Some(b) = c.page_bounds() {
                let o = Point::new(b.x0, b.y0);
                let m = Affine::translate(o.to_vec2()) * Affine::scale_non_uniform(sx, sy) * Affine::translate(-o.to_vec2());
                crate::tools::resize_node(&mut c, m, true);
                crate::tools::scale_whole(&mut c, m, k);
                // A table's own letters and spacing go with it.
                if let Kind::Shape(ShapeData { geom: Geom::Table(t), .. }) = &mut c.kind {
                    t.size = (t.size * sy).max(1.0);
                    t.pad *= k;
                    t.border_w *= k;
                }
            }
        }
        if let Some(now) = doc.get(*id).and_then(|x| x.page_bounds()) {
            if let Some(b) = c.page_bounds() {
                c.transform_by(Affine::translate((now.x0 - b.x0, now.y0 - b.y0)));
            }
        }
        crate::tools::replace_node(doc, *id, c);
    }
}

impl App {
    /// At the press on a resize handle: the paragraph frames among `ids`, their stories and what
    /// they hold, kept for ⇧⌘.
    pub(crate) fn keep_frame_content(&mut self, ids: &[u64]) {
        self.scale_text_orig = self.tab().and_then(|t| keep(&t.doc, ids));
    }

    /// A step of the resizing: with `on` (⇧⌘ held), the frames' content scaled from what it was
    /// at the press; without, as it was.
    pub(crate) fn scale_frame_content(&mut self, on: bool, sx: f64, sy: f64) {
        let Some(orig) = self.scale_text_orig.take() else { return };
        let ai = self.active;
        let tab = &mut self.docs[ai];
        apply(&mut tab.doc, &orig, on, sx, sy);
        tab.touch();
        self.scale_text_orig = Some(orig);
    }
}

/// Self-checks: a frame resized with ⇧⌘ to twice its size has letters and indents of twice
/// theirs, and the object anchored in it twice as wide; without the keys, they are as they were.
pub fn selftest_checks(fonts: &crate::text::FontDb) -> Vec<(String, bool)> {
    let mut out = vec![];
    let mut tab = crate::pennodes::check_tab();
    let cf = CharFmt { family: crate::text::DEFAULT_FAMILY.into(), style: "Regular".into(), size: 12.0, color: Rgba::BLACK, ..CharFmt::default() };
    let (n, sid) = crate::sample::text_node(&mut tab.doc, "Marco", 40.0, 40.0, 200.0, 120.0, vec![Para::new("Un texto que crece con su caja.", "[Párrafo básico]", cf, ParaFmt { left_indent: 10.0, ..ParaFmt::default() })], 1);
    let fid = n.id;
    tab.insert(0, n);
    let oid = tab.doc.new_id();
    let pic = Node::new(oid, "Cuadro", Kind::Shape(ShapeData { geom: Geom::Rect { w: 40.0, h: 30.0, r: 0.0, rc: None, ck: None }, fill: Paint::Solid(Rgba::BLACK), stroke: StrokeStyle::default(), xf: Xf::translate(300.0, 300.0), frame: false }));
    tab.insert(0, pic);
    crate::anchors::anchor_paragraph(&mut tab.doc, oid, sid, 0, true);
    tab.touch();
    tab.relayout(fonts);
    let Some(orig) = keep(&tab.doc, &[fid]) else {
        out.push(("⇧⌘ al redimensionar una caja de párrafo: no guardó su contenido".into(), false));
        return out;
    };
    let size = |d: &Document| d.story(sid).and_then(|s| s.paras.iter().find(|p| p.anchor.is_none())).map(|p| (p.fmt_at(0).size, p.fmt.left_indent)).unwrap_or((0.0, 0.0));
    let width = |d: &Document| d.get(oid).and_then(|n| n.page_bounds()).map(|b| b.width()).unwrap_or(0.0);
    apply(&mut tab.doc, &orig, true, 2.0, 2.0);
    let ((s2, i2), w2) = (size(&tab.doc), width(&tab.doc));
    apply(&mut tab.doc, &orig, false, 2.0, 2.0);
    let ((s1, i1), w1) = (size(&tab.doc), width(&tab.doc));
    out.push((
        format!("⇧⌘ al redimensionar una caja de párrafo: letras {s2:.0} pt, sangría {i2:.0} pt, objeto anclado {w2:.0} pt de ancho; sin las teclas, {s1:.0} pt, {i1:.0} pt y {w1:.0} pt"),
        (s2 - 24.0).abs() < 1e-6 && (i2 - 20.0).abs() < 1e-6 && (w2 - 80.0).abs() < 0.01 && (s1 - 12.0).abs() < 1e-6 && (i1 - 10.0).abs() < 1e-6 && (w1 - 40.0).abs() < 0.01,
    ));
    out
}
