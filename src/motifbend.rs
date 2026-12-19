//! Motifs along a line («Motivo a lo largo del trazado»), laid out once for the Lienzo, the
//! pictures exported and printed (strokes.rs draws them) and the vector PDF (pdfwrite.rs writes
//! them): copies one after another bent along the line's curves, each stretch between corners
//! holding whole copies whose ends meet on the corner's mitre; one copy bent along the whole
//! line; or scattered copies placed whole. Pictures and motifs that keep upright are placed whole.

use crate::model::*;
use crate::render::{skia_xf, to_skia_path};
use crate::strokes::Track;
use kurbo::{Affine, BezPath, PathEl, Point, Shape as _, Vec2};
use tiny_skia::{FillRule, Mask, Pixmap};

/// YADESIGN_TEST=cortemotivos: lines with curves and corners drawn with motifs, each copy bent
/// along its line and mitred at its corners (a Greek key, a braid on a closed shape, laurel, a
/// rope, pearls, and an arrow bent along a whole curve).
pub(crate) fn sample(tab: &mut crate::app::DocTab) {
    let lines: [(&str, &str, f64, u32); 6] = [
        ("Greca", "M50 100 C150 20 250 180 330 100 L440 170 L545 90", 6.0, 0x1F5F8B),
        ("Cinta trenzada", "M60 250 L290 250 C370 290 370 380 290 420 L60 420 Z", 6.0, 0x8E3B8E),
        ("Laurel", "M390 260 C470 210 570 270 540 350 S430 440 480 520", 6.0, 0x2F7D32),
        ("Cuerda", "M60 520 C120 460 200 580 260 520 L330 620", 6.0, 0x8A5A2B),
        ("Perlas", "M60 700 C180 620 300 800 420 700 L540 780", 5.0, 0x555555),
        ("Flecha dibujada", "M360 600 C420 560 520 600 545 680", 5.0, 0xC2410C),
    ];
    for (name, d, w, c) in lines {
        let m = builtin_motifs().into_iter().find(|m| m.name == name);
        let b = BezPath::from_svg(d).unwrap_or_default();
        let id = tab.doc.new_id();
        let st = StrokeStyle { paint: Paint::Solid(Rgba::hex(c)), width: w, motif: m, ..StrokeStyle::default() };
        tab.insert(0, Node::new(id, name, Kind::Shape(ShapeData { geom: Geom::Path(VPath::from_bez(&b)), fill: Paint::None, stroke: st, xf: Xf::default(), frame: false })));
    }
}

/// One motif along a line, in the line's own units: a copy placed whole by a transform (motif
/// units → the line's), or the area of one of the motif's shapes bent along the line (its fill,
/// or with `true` its outline's area); the motif editor's kinds lay areas with their own paint
/// (`true`: filled by winding, else even-odd; src/motifkinds.rs).
pub enum MotifPiece {
    Copy(Affine),
    Bent(BezPath, usize, bool),
    Area(BezPath, Paint, bool),
}

/// Motifs along a line drawn: vector motifs in their own colours (or the line's), pictures as
/// they are; bent shapes follow the line within a quarter of a pixel.
pub fn draw_motifs(target: &mut Pixmap, local: &BezPath, st: &StrokeStyle, m: &Motif, a: Affine, clip: Option<&Mask>) {
    let tint = if m.tint && !st.paint.is_none() { Some(&st.paint) } else { None };
    let (mw0, mh0) = (m.w.max(1e-6), m.h.max(1e-6));
    let paints = crate::paints::shape_paints(&m.shapes, tint);
    let tol = 0.25 / a.determinant().abs().sqrt().max(1e-9);
    for piece in motif_pieces(local, st, m, tol) {
        match piece {
            MotifPiece::Copy(xf) => {
                if let Some(img) = &m.image {
                    let to = a * xf * Affine::scale_non_uniform(mw0 / img.w().max(1) as f64, mh0 / img.h().max(1) as f64);
                    target.draw_pixmap(0, 0, img.0.as_ref().as_ref(), &tiny_skia::PixmapPaint { quality: tiny_skia::FilterQuality::Bilinear, ..Default::default() }, skia_xf(to), clip);
                }
                crate::paints::draw_shapes(target, &m.shapes, a * xf, tint, clip);
            }
            MotifPiece::Bent(b, si, outline) => {
                let Some((fill, line)) = paints.get(si) else { continue };
                let paint = if outline { line.as_ref() } else { Some(fill) };
                let (Some(paint), Some(sp)) = (paint, to_skia_path(&b)) else { continue };
                crate::paints::fill_path_rule(target, &sp, &b, paint, b.bounding_box(), a, clip, if outline { FillRule::Winding } else { FillRule::EvenOdd });
            }
            MotifPiece::Area(b, paint, winding) => {
                let Some(sp) = to_skia_path(&b) else { continue };
                crate::paints::fill_path_rule(target, &sp, &b, &paint, b.bounding_box(), a, clip, if winding { FillRule::Winding } else { FillRule::EvenOdd });
            }
        }
    }
}

/// A stretch of a line (between two corners, or all of it) that motifs bend along: its points,
/// their distances along it, and the way it goes smoothed over `r` on each side (so shapes far
/// from the line don't fold over on tight curves); a closed one goes on round.
pub(crate) struct Bend {
    pts: Vec<Point>,
    at: Vec<f64>,
    r: f64,
    closed: bool,
}

impl Bend {
    pub(crate) fn new(t: &Track, s0: f64, s1: f64, r: f64, closed: bool) -> Bend {
        let mut pts = vec![t.point(s0).0];
        for (k, s) in t.at.iter().enumerate() {
            if *s > s0 + 1e-9 && *s < s1 - 1e-9 {
                pts.push(t.pts[k]);
            }
        }
        pts.push(t.point(s1).0);
        let mut at = vec![0.0];
        for k in 1..pts.len() {
            at.push(at[k - 1] + pts[k - 1].distance(pts[k]));
        }
        let len = *at.last().unwrap_or(&0.0);
        Bend { pts, at, r: r.min(len * 0.25).max(1e-9), closed }
    }

    fn len(&self) -> f64 {
        *self.at.last().unwrap_or(&0.0)
    }

    /// The point at distance `s` along it (within it).
    fn pos(&self, s: f64) -> Point {
        let l = self.len();
        let s = if self.closed && l > 1e-9 { s.rem_euclid(l) } else { s.clamp(0.0, l) };
        let i = self.at.partition_point(|v| *v < s).clamp(1, self.pts.len().saturating_sub(1).max(1));
        let (a, b) = (self.pts[i - 1], self.pts[i.min(self.pts.len() - 1)]);
        let span = (self.at[i.min(self.at.len() - 1)] - self.at[i - 1]).max(1e-12);
        a.lerp(b, ((s - self.at[i - 1]) / span).clamp(0.0, 1.0))
    }

    /// The way along it at `s`, smoothed.
    fn dir(&self, s: f64) -> Vec2 {
        let l = self.len();
        let (lo, hi) = if self.closed { (s - self.r, s + self.r) } else { ((s - self.r).max(0.0), (s + self.r).min(l)) };
        let d = self.pos(hi) - self.pos(lo);
        if d.hypot() > 1e-12 {
            return d.normalize();
        }
        let d = self.pts[self.pts.len() - 1] - self.pts[0];
        if d.hypot() > 1e-12 {
            d.normalize()
        } else {
            Vec2::new(1.0, 0.0)
        }
    }

    /// Where a point `across` the line from distance `s` goes (past an end of an open stretch,
    /// on along its end's way).
    pub(crate) fn place(&self, s: f64, across: f64) -> Point {
        let l = self.len();
        let (base, d) = if self.closed || (0.0..=l).contains(&s) {
            (self.pos(s), self.dir(s))
        } else if s < 0.0 {
            let d = self.dir(0.0);
            (self.pos(0.0) + d * s, d)
        } else {
            let d = self.dir(l);
            (self.pos(l) + d * (s - l), d)
        };
        base + Vec2::new(-d.y, d.x) * across
    }
}

/// A motif's areas in its own units, as polygons within `tol`, their straight pieces cut into
/// steps no longer than `step` along it so they bend with the line: each shape's fill (when it
/// has one) and its outline's area (when it has one), with the shape's number.
fn motif_areas(m: &Motif, tol: f64, step: f64) -> Vec<(Vec<Vec<Point>>, usize, bool)> {
    let polys = |b: &BezPath| -> Vec<Vec<Point>> {
        let mut out: Vec<Vec<Point>> = vec![];
        kurbo::flatten(b.elements().iter().copied(), tol, |el| match el {
            PathEl::MoveTo(p) => out.push(vec![p]),
            PathEl::LineTo(p) => {
                if let Some(v) = out.last_mut() {
                    let q = *v.last().unwrap_or(&p);
                    let n = ((q.x - p.x).abs().max((q.y - p.y).abs() * 0.25) / step.max(1e-9)).ceil().clamp(1.0, 4000.0) as usize;
                    for j in 1..=n {
                        v.push(q.lerp(p, j as f64 / n as f64));
                    }
                }
            }
            _ => {}
        });
        out.retain(|v| v.len() >= 3);
        out
    };
    let mut out = vec![];
    for (si, s) in m.shapes.iter().enumerate() {
        let path = s.path.to_bez();
        if !s.fill.is_none() {
            out.push((polys(&path), si, false));
        }
        if let Some((_, sw)) = s.stroke.as_ref().filter(|(p, w)| !p.is_none() && *w > 0.0) {
            let pen = kurbo::Stroke::new(*sw).with_caps(kurbo::Cap::Butt).with_join(kurbo::Join::Miter).with_miter_limit(4.0);
            let area = kurbo::stroke(path.elements().iter().copied(), &pen, &kurbo::StrokeOpts::default(), tol);
            out.push((polys(&area), si, true));
        }
    }
    out
}

/// Where the motifs go along `local` (the line's own units): copies one after another (vector
/// ones turning with the line are bent along it, each stretch between corners holding whole
/// copies whose ends meet at the corners on the corner's mitre), one copy bent along the whole
/// line, or scattered copies (placed whole). Bent shapes follow within `tol`.
pub fn motif_pieces(local: &BezPath, st: &StrokeStyle, m: &Motif, tol: f64) -> Vec<MotifPiece> {
    // The motif editor's kinds (Caligrafía, Difusión, Arte, Pincel, Mosaico).
    if let Some(v) = crate::motifkinds::pieces(local, st, m, tol) {
        return v;
    }
    let w = st.width.max(0.05);
    let (mw0, mh0) = (m.w.max(1e-6), m.h.max(1e-6));
    let h = m.size.max(0.02) * w;
    let len_one = h * mw0 / mh0;
    // Motif units to the line's.
    let k = h / mh0;
    let vector = m.image.is_none();
    let place = |p: Point, d: Vec2, scale: f64, turn: f64, across: f64| -> Affine {
        let ang = if m.rotate { d.y.atan2(d.x) } else { 0.0 } + turn;
        let nrm = Vec2::new(-d.y, d.x);
        Affine::translate((p + nrm * across).to_vec2()) * Affine::rotate(ang) * Affine::scale(scale) * Affine::scale_non_uniform(len_one / mw0, h / mh0) * Affine::translate((-mw0 / 2.0, -mh0 / 2.0))
    };
    let mut rng = m.seed.wrapping_mul(2654435761).max(1);
    let mut rand = move || {
        rng ^= rng << 13;
        rng ^= rng >> 17;
        rng ^= rng << 5;
        (rng % 10_000) as f64 / 10_000.0
    };
    let bends = vector && (m.mode == MotifMode::Stretch || m.rotate);
    let areas = if bends { motif_areas(m, (tol / k).max(mw0 * 1e-5), mw0 / 48.0) } else { vec![] };
    // The motif's areas bent: a place (x, y) of it goes to `map(x, y)`.
    let bent = |out: &mut Vec<MotifPiece>, map: &dyn Fn(f64, f64) -> Point| {
        for (polys, si, outline) in &areas {
            let mut b = BezPath::new();
            for poly in polys {
                for (i, q) in poly.iter().enumerate() {
                    let p = map(q.x, q.y);
                    if i == 0 {
                        b.move_to(p);
                    } else {
                        b.line_to(p);
                    }
                }
                b.close_path();
            }
            out.push(MotifPiece::Bent(b, *si, *outline));
        }
    };
    let mut out = vec![];
    for t in Track::of(local, (w * 0.05).clamp(0.02, 0.5)) {
        let l = t.len();
        let closed = t.pts.len() > 2 && t.pts[0].distance(t.pts[t.pts.len() - 1]) < 1e-6;
        match m.mode {
            MotifMode::Stretch if vector => {
                // One copy bent along the whole line: its length to the line's, its height across
                // it; only its middle stretches when its ends keep their proportions.
                let along = |x: f64| -> f64 {
                    match m.keep_ends {
                        Some([g0, g1]) if g1 > g0 && (g0 + (mw0 - g1)) * k < l * 0.9 => {
                            let (head, tail) = (g0 * k, (mw0 - g1) * k);
                            if x <= g0 {
                                x * k
                            } else if x >= g1 {
                                l - (mw0 - x) * k
                            } else {
                                head + (x - g0) / (g1 - g0) * (l - head - tail)
                            }
                        }
                        _ => x / mw0 * l,
                    }
                };
                let b = Bend::new(&t, 0.0, l, h * 0.5, closed);
                bent(&mut out, &|x, y| b.place(along(x), (y - mh0 / 2.0) * k));
            }
            MotifMode::Scatter => {
                let step = (len_one * (1.0 + m.spacing)).max(len_one * 0.05).max(0.2);
                let mut s = step / 2.0;
                let mut guard = 0;
                while s < l && guard < 50_000 {
                    guard += 1;
                    let (p, d) = t.point(s);
                    let scale = (1.0 + (rand() - 0.5) * m.jitter.clamp(0.0, 1.0) * 1.2).max(0.1);
                    let turn = (rand() - 0.5) * m.jitter.clamp(0.0, 1.0) * std::f64::consts::PI;
                    let across = (rand() - 0.5) * 2.0 * m.scatter * h;
                    out.push(MotifPiece::Copy(place(p, d, scale, turn, across)));
                    s += step * (0.6 + rand() * 0.8);
                }
            }
            _ => {
                // Copies one after another: the line is cut at its corners, each stretch filled
                // with whole copies end to end (without spacing exactly), so they meet at the
                // corners.
                let corners: Vec<f64> = {
                    let n = t.pts.len();
                    let mut v = vec![];
                    for i in 1..n.saturating_sub(1) {
                        let (d0, d1) = (t.pts[i] - t.pts[i - 1], t.pts[i + 1] - t.pts[i]);
                        if d0.hypot() > 1e-9 && d1.hypot() > 1e-9 && d0.normalize().dot(d1.normalize()) < 0.9 {
                            v.push(t.at[i]);
                        }
                    }
                    v
                };
                let mut bounds = vec![0.0];
                bounds.extend(corners.iter().copied().filter(|c| *c > 1e-6 && *c < l - 1e-6));
                bounds.push(l);
                let stretches: Vec<(f64, f64)> = bounds.windows(2).map(|p| (p[0], p[1])).filter(|p| p.1 - p.0 >= 1e-6).collect();
                let seamless = m.spacing.abs() < 1e-6;
                // Bent copies: each stretch's way, and how much the line turns where two meet (a
                // closed line's last meets its first; one with no corner goes on round).
                let whole = closed && stretches.len() == 1;
                let ways: Vec<Bend> = if bends { stretches.iter().map(|(s0, s1)| Bend::new(&t, *s0, *s1, h * 0.5, whole)).collect() } else { vec![] };
                let turn = |a: &Bend, b: &Bend| -> f64 {
                    let (d0, d1) = (a.dir(a.len()), b.dir(0.0));
                    d0.cross(d1).atan2(d0.dot(d1))
                };
                let ns = stretches.len();
                for (si, &(s0, s1)) in stretches.iter().enumerate() {
                    let span = s1 - s0;
                    // The arc each copy takes along this stretch.
                    let arcs: Vec<(f64, f64)> = if seamless {
                        let n = ((span / len_one).round() as usize).clamp(1, 50_000);
                        (0..n).map(|i| (s0 + span * i as f64 / n as f64, s0 + span * (i + 1) as f64 / n as f64)).collect()
                    } else {
                        let step = (len_one * (1.0 + m.spacing)).max(len_one * 0.05).max(0.2);
                        let n = ((((span - len_one) / step).floor() as i64 + 1).max(1) as usize).min(50_000);
                        let fit = if n > 1 { (span - len_one) / (n - 1) as f64 } else { 0.0 };
                        (0..n)
                            .map(|i| {
                                let c = if n > 1 { s0 + len_one / 2.0 + fit * i as f64 } else { s0 + span / 2.0 };
                                ((c - len_one / 2.0).max(s0), (c + len_one / 2.0).min(s1))
                            })
                            .collect()
                    };
                    if bends {
                        let b = &ways[si];
                        // The mitre at each end: how far a place across the line slides along it
                        // there (none at an open line's ends, nor where it goes on round).
                        let before = if si > 0 { Some(&ways[si - 1]) } else if closed && !whole { ways.last() } else { None };
                        let after = if si + 1 < ns { Some(&ways[si + 1]) } else if closed && !whole { ways.first() } else { None };
                        let half_tan = |a: f64| (a / 2.0).tan().clamp(-2.5, 2.5);
                        let m0 = before.map(|p| half_tan(turn(p, b))).unwrap_or(0.0);
                        let m1 = after.map(|q| -half_tan(turn(b, q))).unwrap_or(0.0);
                        // The slide fades over about a copy from the corner, never folding one.
                        let fade = |m: f64| len_one.max(1.5 * h * m.abs()).min(span * 0.5).max(1e-9);
                        let (f0, f1) = (fade(m0), fade(m1));
                        for (a0, a1) in arcs {
                            bent(&mut out, &|x, y| {
                                let s = a0 - s0 + x / mw0 * (a1 - a0);
                                let across = (y - mh0 / 2.0) * k;
                                let slide = across * (m0 * (1.0 - s / f0).max(0.0) + m1 * (1.0 - (span - s) / f1).max(0.0));
                                b.place(s + slide, across)
                            });
                        }
                    } else {
                        for (a0, a1) in arcs {
                            let (pa, pb) = (t.point(a0).0, t.point(a1).0);
                            let chord = pb - pa;
                            let len = chord.hypot();
                            if len < 1e-9 {
                                continue;
                            }
                            // The copy whole, as long as its chord: its ends on the line.
                            out.push(MotifPiece::Copy(place(pa.midpoint(pb), chord / len, len / len_one, 0.0, 0.0)));
                        }
                    }
                }
            }
        }
    }
    out
}
