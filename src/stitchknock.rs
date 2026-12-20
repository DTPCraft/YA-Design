//! Stitch's «Quitar solapes» (2026-12-16): where one filled object lies over another, the one
//! underneath doesn't need thread under the one above. Thread built up there makes the
//! embroidery stiff and thick and is hard on the needle; a digitizer cuts it away. The object
//! underneath still goes a hair under the edge of the one above (the cloth pulls the thread in,
//! and without that a line of cloth would show between them).
//!
//! The cut is made on the shapes, before the stitches: the underneath fill is made of its shape
//! less the shapes above (its underlay and rows follow what is left).

use crate::model::*;
use crate::stitch::{Block, StitchKind, MM};
use i_overlay::core::fill_rule::FillRule;
use i_overlay::core::overlay_rule::OverlayRule;
use i_overlay::float::single::SingleFloatOverlay;
use kurbo::{Point, Rect};
use std::collections::hash_map::DefaultHasher;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, Mutex};

/// How far a fill goes under the edge of the one above it (page units).
pub const OVERLAP: f64 = 0.25 * MM;

/// What is left of a fill is worth stitching only above this area (page units squared).
const SLIVER: f64 = 0.4 * MM * MM;

type Layouts = HashMap<u64, crate::text::StoryLayout>;
type Polys = Arc<Vec<Vec<Point>>>;

/// Polygons with the outer boundaries one way round and the holes the other, whatever way they
/// were drawn (as the overlay wants them).
fn oriented(polys: &[Vec<Point>]) -> Vec<Vec<[f64; 2]>> {
    let owned: Vec<Vec<Point>> = polys.iter().filter(|p| p.len() >= 3).cloned().collect();
    owned
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let hole = crate::stitch::is_hole(&owned, i, p);
            let mut q = p.clone();
            if (crate::strokes::signed_area(&q) > 0.0) == hole {
                q.reverse();
            }
            q.iter().map(|r| [r.x, r.y]).collect()
        })
        .collect()
}

fn area_of(c: &[[f64; 2]]) -> f64 {
    let mut a = 0.0;
    for i in 0..c.len() {
        let (p, q) = (c[i], c[(i + 1) % c.len()]);
        a += p[0] * q[1] - q[0] * p[1];
    }
    a.abs() / 2.0
}

/// `polys` less what the `covers` cover (each one pulled in by `OVERLAP` first, so the fill
/// goes a little under its edge). What remains comes back as polygons, holes among them.
pub fn cut(polys: &[Vec<Point>], covers: &[Polys]) -> Vec<Vec<Point>> {
    let mut clip: Vec<Vec<[f64; 2]>> = vec![];
    for c in covers {
        clip.extend(oriented(&crate::stitchpro::inset(c, OVERLAP)));
    }
    if clip.is_empty() {
        return polys.to_vec();
    }
    let subject = oriented(polys);
    if subject.is_empty() {
        return vec![];
    }
    let shapes = subject.overlay(&clip, OverlayRule::Difference, FillRule::NonZero);
    let mut out: Vec<Vec<Point>> = vec![];
    for shape in shapes {
        // A piece too small to sew (and its holes with it).
        if shape.first().map(|c| area_of(c)).unwrap_or(0.0) < SLIVER {
            continue;
        }
        for c in shape {
            if c.len() >= 3 {
                out.push(c.iter().map(|p| Point::new(p[0], p[1])).collect());
            }
        }
    }
    out
}

/// How much of the page two sets of shapes have in common (page units squared).
fn common_area(a: &[Vec<Point>], b: &[Vec<Point>]) -> f64 {
    let (sa, sb) = (oriented(a), oriented(b));
    if sa.is_empty() || sb.is_empty() {
        return 0.0;
    }
    let mut total = 0.0;
    for shape in sa.overlay(&sb, OverlayRule::Intersect, FillRule::NonZero) {
        for (k, c) in shape.iter().enumerate() {
            let ar = area_of(c);
            total += if k == 0 { ar } else { -ar };
        }
    }
    total
}

fn bbox(polys: &[Vec<Point>]) -> Option<Rect> {
    let mut b: Option<Rect> = None;
    for p in polys.iter().flatten() {
        let r = Rect::from_points(*p, *p);
        b = Some(b.map(|x| x.union(r)).unwrap_or(r));
    }
    b
}

fn touches(a: Rect, b: Rect) -> bool {
    a.x0 < b.x1 && b.x0 < a.x1 && a.y0 < b.y1 && b.y0 < a.y1
}

// What is kept between frames (the options and the Lienzo ask for the same thing many times).
type PolyCache = HashMap<u64, Option<Polys>>;
static POLYS: Mutex<Option<PolyCache>> = Mutex::new(None);
static BLOCKS: Mutex<Option<HashMap<u64, Arc<Vec<Block>>>>> = Mutex::new(None);
/// For the Lienzo's drawing: each object's blocks as the page made them last (the object's own
/// key, the key of the cut, the blocks).
#[allow(clippy::type_complexity)]
static BY_ID: Mutex<Option<HashMap<u64, (u64, u64, Arc<Vec<Block>>)>>> = Mutex::new(None);

/// Lets go of what is kept between frames.
pub fn forget() {
    if let Ok(mut g) = POLYS.lock() {
        *g = None;
    }
    if let Ok(mut g) = BLOCKS.lock() {
        *g = None;
    }
    if let Ok(mut g) = BY_ID.lock() {
        *g = None;
    }
}

/// What an embroidered object covers when it is a fill: its closed shapes, in page units.
fn covered_by(n: &Node, key: u64, layouts: &Layouts) -> Option<Polys> {
    if n.stitch.as_ref().is_none_or(|s| s.kind != StitchKind::Fill) {
        return None;
    }
    if let Some(c) = POLYS.lock().ok().and_then(|g| g.as_ref().and_then(|m| m.get(&key).cloned())) {
        return c;
    }
    let polys = crate::stitch::node_closed_polys(n, layouts);
    let made = (!polys.is_empty()).then(|| Arc::new(polys));
    if let Ok(mut g) = POLYS.lock() {
        let m = g.get_or_insert_with(HashMap::new);
        if m.len() > 2000 {
            m.clear();
        }
        m.insert(key, made.clone());
    }
    made
}

/// Whether an object asks for a hole under the objects above it.
pub fn wants(n: &Node) -> bool {
    n.stitch.as_ref().is_some_and(|s| s.knockout && s.kind == StitchKind::Fill)
}

/// Each object's key, what it covers (only an object that isn't a repeated copy) and the box
/// round that.
struct Scan {
    keys: Vec<Option<u64>>,
    covers: Vec<Option<Polys>>,
    boxes: Vec<Option<Rect>>,
}

fn scan(items: &[(&Node, bool)], doc: &Document, layouts: &Layouts) -> Scan {
    let keys: Vec<Option<u64>> = items.iter().map(|(n, _)| crate::stitch::node_key(n, doc, layouts)).collect();
    let covers: Vec<Option<Polys>> = items.iter().zip(&keys).map(|((n, single), k)| if *single { k.and_then(|k| covered_by(n, k, layouts)) } else { None }).collect();
    let boxes: Vec<Option<Rect>> = covers.iter().map(|c| c.as_ref().and_then(|p| bbox(p))).collect();
    Scan { keys, covers, boxes }
}

/// The stitches of the page's objects in sewing order (`single`: not repeated copies), the
/// fills that ask for it with what the fills above them cover cut out.
pub fn page_blocks_cut(items: &[(&Node, bool)], doc: &Document, layouts: &Layouts) -> Vec<Arc<Vec<Block>>> {
    let Scan { keys, covers, boxes } = scan(items, doc, layouts);
    let mut out: Vec<Arc<Vec<Block>>> = Vec::with_capacity(items.len());
    for (i, (n, single)) in items.iter().enumerate() {
        // Nothing above it to cut: its own stitches (and no cut kept for the Lienzo).
        let plain = |out: &mut Vec<Arc<Vec<Block>>>| {
            if wants(n) {
                if let Ok(mut g) = BY_ID.lock() {
                    if let Some(m) = g.as_mut() {
                        m.remove(&n.id);
                    }
                }
            }
            out.push(crate::stitch::cached_blocks(n, doc, layouts));
        };
        let (Some(own_key), Some(own_box)) = (keys[i], boxes[i]) else {
            plain(&mut out);
            continue;
        };
        if !*single || !wants(n) {
            plain(&mut out);
            continue;
        }
        let above: Vec<usize> = (i + 1..items.len()).filter(|&j| boxes[j].is_some_and(|b| touches(b, own_box))).collect();
        if above.is_empty() {
            plain(&mut out);
            continue;
        }
        let mut h = DefaultHasher::new();
        own_key.hash(&mut h);
        for j in &above {
            keys[*j].hash(&mut h);
        }
        let cut_key = h.finish();
        let kept = BLOCKS.lock().ok().and_then(|g| g.as_ref().and_then(|m| m.get(&cut_key).cloned()));
        let blocks = match kept {
            Some(b) => b,
            None => {
                let over: Vec<Polys> = above.iter().filter_map(|j| covers[*j].clone()).collect();
                let b = Arc::new(crate::stitch::node_blocks_cut(n, doc, layouts, &over));
                if let Ok(mut g) = BLOCKS.lock() {
                    let m = g.get_or_insert_with(HashMap::new);
                    if m.len() > 2000 {
                        m.clear();
                    }
                    m.insert(cut_key, b.clone());
                }
                b
            }
        };
        if let Ok(mut g) = BY_ID.lock() {
            g.get_or_insert_with(HashMap::new).insert(n.id, (own_key, cut_key, blocks.clone()));
        }
        out.push(blocks);
    }
    out
}

/// An object's blocks as its page made them with a hole cut under what lies above it (and the
/// key of that cut), for the Lienzo and the editing of its stitches; None when it hasn't been
/// cut (or has changed since).
pub fn cut_blocks_of(n: &Node, doc: &Document, layouts: &Layouts) -> Option<(Arc<Vec<Block>>, u64)> {
    if !wants(n) {
        return None;
    }
    let own = crate::stitch::node_key(n, doc, layouts)?;
    let g = BY_ID.lock().ok()?;
    let (k, cut_key, blocks) = g.as_ref()?.get(&n.id)?;
    (*k == own).then(|| (blocks.clone(), *cut_key))
}

/// The fills of a page that lie under another fill (by more than a square millimetre) and leave
/// no hole for it yet.
pub fn overlapped(page: &Page, doc: &Document, layouts: &Layouts) -> Vec<u64> {
    let all = crate::stitch::page_items(page);
    let items: Vec<(&Node, bool)> = all.iter().map(|(n, xfs)| (*n, xfs.len() == 1 && xfs[0] == kurbo::Affine::IDENTITY)).collect();
    let Scan { covers, boxes, .. } = scan(&items, doc, layouts);
    let mut out = vec![];
    for (i, (n, _)) in items.iter().enumerate() {
        let (Some(a), Some(ab)) = (&covers[i], boxes[i]) else { continue };
        if wants(n) {
            continue;
        }
        let hit = (i + 1..items.len()).any(|j| boxes[j].is_some_and(|b| touches(b, ab)) && covers[j].as_ref().is_some_and(|b| common_area(a, b) > MM * MM));
        if hit {
            out.push(n.id);
        }
    }
    out
}
