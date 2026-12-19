//! Font mode, more tools (their logic; the cards that show them are in src/fontmoreui.rs): the
//! space on each side of a glyph and automatic spacing, kerning pairs with a suggested value, the
//! OpenType features written to the font (ligatures, small capitals, alternates, figures), accented
//! letters built from a base letter and a mark, an SVG drawing placed in a glyph, and the shaping
//! the previews use (kerning, ligatures and small capitals as the font will have them).

use crate::fontmode::{FontProject, GlyphMeta};
use crate::model::*;
use kurbo::{Affine, BezPath, PathEl, Point, Shape};
use std::collections::HashMap;

// ---------------------------------------------------------------------------------------------
// Looking glyphs up

/// The glyph of character `c` (its place in `fp.glyphs`).
pub fn glyph_of_char(fp: &FontProject, c: char) -> Option<usize> {
    fp.glyphs.iter().position(|g| g.unicodes.contains(&(c as u32)))
}

/// The glyph called `name`.
pub fn glyph_named(fp: &FontProject, name: &str) -> Option<usize> {
    fp.glyphs.iter().position(|g| g.name == name)
}

/// The place in `doc.pages` of glyph `g`'s Lienzo.
pub fn page_of(doc: &Document, fp: &FontProject, g: usize) -> Option<usize> {
    let id = fp.glyphs.get(g)?.page;
    doc.pages.iter().position(|p| p.id == id)
}

/// The glyph whose Lienzo is page `id`.
pub fn glyph_of_page(fp: &FontProject, id: u64) -> Option<usize> {
    fp.glyphs.iter().position(|g| g.page == id)
}

/// Glyph `g`'s outline in font units (y up, the baseline at 0).
pub fn outline_of(doc: &Document, fp: &FontProject, g: usize) -> BezPath {
    page_of(doc, fp, g).map(|pi| crate::fontmode::glyph_outline(doc, pi, fp)).unwrap_or_default()
}

/// Glyph `g`'s advance: the width of its Lienzo.
pub fn advance_of(doc: &Document, fp: &FontProject, g: usize) -> f64 {
    page_of(doc, fp, g).map(|pi| doc.pages[pi].w).unwrap_or(0.0)
}

/// How a glyph is written in lists: its character, else its name.
pub fn glyph_text(fp: &FontProject, g: usize) -> String {
    let Some(gl) = fp.glyphs.get(g) else { return String::new() };
    match gl.unicodes.first().and_then(|u| char::from_u32(*u)).filter(|c| !c.is_control() && *c != ' ') {
        Some(c) => c.to_string(),
        None => gl.name.clone(),
    }
}

/// Whether the glyph is a lower-case letter (or a variant of one): its spacing looks at the
/// x-height instead of the capitals' height.
fn is_lower(g: &GlyphMeta) -> bool {
    let c = g.unicodes.first().and_then(|u| char::from_u32(*u)).or_else(|| g.name.split('.').next().filter(|b| b.chars().count() == 1).and_then(|b| b.chars().next()));
    c.is_some_and(|c| c.is_lowercase())
}

/// Whether any glyph has something drawn.
pub fn has_drawing(doc: &Document) -> bool {
    doc.pages.iter().any(|p| p.layers.iter().any(|l| !l.children.is_empty()))
}

fn fp_of(doc: &Document) -> Option<FontProject> {
    doc.font.as_deref().cloned()
}

// ---------------------------------------------------------------------------------------------
// Outlines measured

/// The polygons of a path (font units), its curves flattened within `tol`.
fn polygons(path: &BezPath, tol: f64) -> Vec<Vec<Point>> {
    let mut out: Vec<Vec<Point>> = vec![];
    let mut cur: Vec<Point> = vec![];
    kurbo::flatten(path.elements().iter().cloned(), tol, |el| match el {
        PathEl::MoveTo(p) => {
            if cur.len() > 1 {
                out.push(std::mem::take(&mut cur));
            }
            cur.clear();
            cur.push(p);
        }
        PathEl::LineTo(p) => cur.push(p),
        PathEl::ClosePath => {
            if cur.len() > 1 {
                out.push(std::mem::take(&mut cur));
            }
            cur.clear();
        }
        _ => {}
    });
    if cur.len() > 1 {
        out.push(cur);
    }
    out
}

/// How far left and right a shape reaches at `n` heights between `lo` and `hi` (font units, y up);
/// None where the shape isn't.
fn profile(polys: &[Vec<Point>], lo: f64, hi: f64, n: usize) -> Vec<Option<(f64, f64)>> {
    (0..n)
        .map(|k| {
            let y = lo + (hi - lo) * (k as f64 + 0.5) / n as f64;
            let mut ext: Option<(f64, f64)> = None;
            for poly in polys {
                let m = poly.len();
                for i in 0..m {
                    let (a, b) = (poly[i], poly[(i + 1) % m]);
                    if (a.y <= y && b.y > y) || (b.y <= y && a.y > y) {
                        let x = a.x + (y - a.y) / (b.y - a.y) * (b.x - a.x);
                        ext = Some(match ext {
                            Some((l, r)) => (l.min(x), r.max(x)),
                            None => (x, x),
                        });
                    }
                }
            }
            ext
        })
        .collect()
}

// ---------------------------------------------------------------------------------------------
// Spacing

/// The side bearings a glyph's outline should have, as (left, right, where its zone starts and
/// ends now): the shape between the baseline and the x-height (the capitals' height for capitals)
/// is measured at 24 heights, and how far in the shape lies from its own edge counts three
/// quarters as much as the bearing it makes up for, so straight sides get `air` and round or
/// slanted ones a little less. None when there is nothing drawn.
pub fn auto_bearings(outline: &BezPath, upper: bool, fp: &FontProject, air: f64) -> Option<(f64, f64, f64, f64)> {
    if outline.elements().is_empty() {
        return None;
    }
    let bb = outline.bounding_box();
    let top = (if upper { fp.cap_height } else { fp.x_height }).max(10.0);
    let (mut lo, mut hi) = (bb.y0.max(0.0), bb.y1.min(top));
    if hi - lo < 5.0 {
        (lo, hi) = (bb.y0, bb.y1);
    }
    if hi - lo < 1.0 {
        return None;
    }
    let air = air.max(1.0);
    let n = 24;
    let prof = profile(&polygons(outline, 0.5), lo, hi, n);
    let (mut xl, mut xr) = (f64::MAX, f64::MIN);
    for (l, r) in prof.iter().flatten() {
        xl = xl.min(*l);
        xr = xr.max(*r);
    }
    if xl > xr {
        return None;
    }
    let cap = 0.12 * (hi - lo);
    let (mut dl, mut dr) = (0.0, 0.0);
    for p in &prof {
        match p {
            Some((l, r)) => {
                dl += (l - xl).min(cap);
                dr += (xr - r).min(cap);
            }
            None => {
                dl += cap;
                dr += cap;
            }
        }
    }
    let (dl, dr) = (dl / n as f64, dr / n as f64);
    let lsb = (air - 0.75 * dl).clamp(0.2 * air, 1.5 * air);
    let rsb = (air - 0.75 * dr).clamp(0.2 * air, 1.5 * air);
    Some((lsb, rsb, xl, xr))
}

/// Moves everything drawn in a Lienzo `dx` to the right.
fn shift_page(p: &mut Page, dx: f64) {
    for l in &mut p.layers {
        l.transform_by(Affine::translate((dx, 0.0)));
    }
}

/// Puts the side bearings of the glyph whose Lienzo is page `id` at `lsb` and `rsb`: its drawing
/// moves and the Lienzo's width (the advance) follows. False when nothing is drawn.
pub fn set_bearings(doc: &mut Document, id: u64, lsb: f64, rsb: f64) -> bool {
    let Some(fp) = fp_of(doc) else { return false };
    let Some(g) = glyph_of_page(&fp, id) else { return false };
    let Some(pi) = page_of(doc, &fp, g) else { return false };
    let outline = crate::fontmode::glyph_outline(doc, pi, &fp);
    if outline.elements().is_empty() {
        return false;
    }
    let bb = outline.bounding_box();
    shift_page(&mut doc.pages[pi], lsb - bb.x0);
    doc.pages[pi].w = (lsb + bb.width() + rsb).max(1.0);
    true
}

/// The glyph's drawing in the middle of its advance.
pub fn center_glyph(doc: &mut Document, id: u64) -> bool {
    let Some(fp) = fp_of(doc) else { return false };
    let Some(g) = glyph_of_page(&fp, id) else { return false };
    let o = outline_of(doc, &fp, g);
    if o.elements().is_empty() {
        return false;
    }
    let bb = o.bounding_box();
    let adv = advance_of(doc, &fp, g);
    let side = ((adv - bb.width()) / 2.0).max(0.0);
    set_bearings(doc, id, side, side)
}

/// Automatic spacing: the glyphs with something drawn (all, or only the one on page `only`) get
/// the side bearings `auto_bearings` gives them. Returns how many changed.
pub fn auto_space(doc: &mut Document, air: f64, only: Option<u64>) -> usize {
    let Some(fp) = fp_of(doc) else { return 0 };
    let mut n = 0;
    for g in 0..fp.glyphs.len() {
        if only.is_some_and(|id| fp.glyphs[g].page != id) {
            continue;
        }
        let Some(pi) = page_of(doc, &fp, g) else { continue };
        let outline = crate::fontmode::glyph_outline(doc, pi, &fp);
        let Some((lsb, rsb, xl, xr)) = auto_bearings(&outline, !is_lower(&fp.glyphs[g]), &fp, air) else { continue };
        let dx = lsb - xl;
        shift_page(&mut doc.pages[pi], dx);
        doc.pages[pi].w = (xr + dx + rsb).max(1.0);
        n += 1;
    }
    n
}

// ---------------------------------------------------------------------------------------------
// Kerning

/// The kerning between two glyphs (by name), 0 when there is none.
pub fn kern_of(fp: &FontProject, a: &str, b: &str) -> f64 {
    fp.kerning.iter().find(|(x, y, _)| x == a && y == b).map(|k| k.2).unwrap_or(0.0)
}

/// Sets the kerning of a pair (0 takes it away).
pub fn set_kern(fp: &mut FontProject, a: &str, b: &str, v: f64) {
    let v = v.round();
    match fp.kerning.iter().position(|(x, y, _)| x == a && y == b) {
        Some(i) => {
            if v == 0.0 {
                fp.kerning.remove(i);
            } else {
                fp.kerning[i].2 = v;
            }
        }
        None => {
            if v != 0.0 {
                fp.kerning.push((a.to_string(), b.to_string(), v));
            }
        }
    }
}

/// The distance two straight stems of the font have between them (the right bearing of one plus the
/// left bearing of the next): measured on «H» or «I» when drawn, else twice a usual bearing.
fn stem_gap(doc: &Document, fp: &FontProject) -> f64 {
    for c in ['H', 'I', 'n', 'l'] {
        if let Some(g) = glyph_of_char(fp, c) {
            let o = outline_of(doc, fp, g);
            if !o.elements().is_empty() {
                let b = o.bounding_box();
                let gap = b.x0 + (advance_of(doc, fp, g) - b.x1);
                if gap > 10.0 {
                    return gap;
                }
            }
        }
    }
    fp.upm * 0.14
}

/// A kerning value for glyph `l` followed by glyph `r`: the space between their edges over the
/// zone they share, seen from the side (each distance counted up to what two bowls give) compared to
/// the space two straight stems have; negative closes the pair. Whole units, 0 for what a hand
/// wouldn't touch. None when either has nothing drawn.
pub fn suggest_kern(doc: &Document, fp: &FontProject, l: usize, r: usize) -> Option<f64> {
    let (ol, or) = (outline_of(doc, fp, l), outline_of(doc, fp, r));
    if ol.elements().is_empty() || or.elements().is_empty() {
        return None;
    }
    let adv_l = advance_of(doc, fp, l);
    let upper = !is_lower(&fp.glyphs[l]) || !is_lower(&fp.glyphs[r]);
    let top = (if upper { fp.cap_height } else { fp.x_height }).max(10.0);
    let n = 32;
    let pl = profile(&polygons(&ol, 0.5), 0.0, top, n);
    let pr = profile(&polygons(&or, 0.5), 0.0, top, n);
    let target = stem_gap(doc, fp);
    let reach = target + 2.0 * 0.12 * top;
    let mut sum = 0.0;
    for k in 0..n {
        sum += match (pl[k], pr[k]) {
            (Some((_, xr)), Some((xl, _))) => ((adv_l - xr) + xl).min(reach),
            _ => reach,
        };
    }
    let v = 0.7 * (target - sum / n as f64);
    let v = (v / 5.0).round() * 5.0;
    Some(if v.abs() < 12.0 { 0.0 } else { v.clamp(-0.4 * fp.upm, 0.15 * fp.upm) })
}

// ---------------------------------------------------------------------------------------------
// Shaping, as the font will have it

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShapeOpts {
    pub kerning: bool,
    pub ligatures: bool,
    pub small_caps: bool,
}

impl Default for ShapeOpts {
    fn default() -> Self {
        ShapeOpts { kerning: true, ligatures: true, small_caps: false }
    }
}

/// A line of glyphs: each with the place of its origin (font units) and the line's width.
#[derive(Clone, Debug, Default)]
pub struct Shaped {
    pub glyphs: Vec<(usize, f64)>,
    pub width: f64,
}

/// Every glyph's advance.
pub fn advances(doc: &Document, fp: &FontProject) -> Vec<f64> {
    (0..fp.glyphs.len()).map(|g| advance_of(doc, fp, g)).collect()
}

/// The width of a space: the space glyph's advance, else a third of an em.
fn space_w(fp: &FontProject, adv: &[f64]) -> f64 {
    glyph_of_char(fp, ' ').and_then(|g| adv.get(g).copied()).filter(|w| *w > 0.0).unwrap_or(fp.upm * 0.3)
}

/// The rules of feature `tag` as glyph numbers (longest first).
fn feature_rules(fp: &FontProject, tag: &str) -> Vec<(Vec<usize>, usize)> {
    let mut v: Vec<(Vec<usize>, usize)> = fp
        .features
        .iter()
        .filter(|(t, _, _)| t == tag)
        .filter_map(|(_, from, to)| {
            let f: Option<Vec<usize>> = from.iter().map(|n| glyph_named(fp, n)).collect();
            Some((f?, glyph_named(fp, to)?))
        })
        .collect();
    v.sort_by_key(|r| std::cmp::Reverse(r.0.len()));
    v
}

/// `text` set in the font: ligatures joined, small capitals chosen and pairs kerned, as the options
/// ask. Characters the font doesn't have are a gap.
pub fn shape(fp: &FontProject, adv: &[f64], text: &str, o: ShapeOpts) -> Shaped {
    let mut seq: Vec<Option<usize>> = text.chars().map(|c| glyph_of_char(fp, c)).collect();
    if o.ligatures {
        let rules: Vec<(Vec<usize>, usize)> = feature_rules(fp, "liga").into_iter().filter(|r| r.0.len() >= 2).collect();
        let mut out = Vec::with_capacity(seq.len());
        let mut i = 0;
        while i < seq.len() {
            let mut hit = None;
            if seq[i].is_some() {
                for (from, to) in &rules {
                    let n = from.len();
                    if i + n <= seq.len() && (0..n).all(|k| seq[i + k] == Some(from[k])) {
                        hit = Some((n, *to));
                        break;
                    }
                }
            }
            match hit {
                Some((n, to)) => {
                    out.push(Some(to));
                    i += n;
                }
                None => {
                    out.push(seq[i]);
                    i += 1;
                }
            }
        }
        seq = out;
    }
    if o.small_caps {
        let sc: Vec<(Vec<usize>, usize)> = feature_rules(fp, "smcp").into_iter().filter(|r| r.0.len() == 1).collect();
        for s in &mut seq {
            if let Some(g) = *s {
                if let Some((_, to)) = sc.iter().find(|(f, _)| f[0] == g) {
                    *s = Some(*to);
                }
            }
        }
    }
    let gap = space_w(fp, adv);
    let (mut pen, mut prev) = (0.0, None::<usize>);
    let mut glyphs = Vec::with_capacity(seq.len());
    for s in seq {
        match s {
            Some(g) => {
                if o.kerning {
                    if let Some(p) = prev {
                        pen += kern_of(fp, &fp.glyphs[p].name, &fp.glyphs[g].name);
                    }
                }
                glyphs.push((g, pen));
                pen += adv.get(g).copied().unwrap_or(0.0);
                prev = Some(g);
            }
            None => {
                pen += gap;
                prev = None;
            }
        }
    }
    Shaped { glyphs, width: pen }
}

/// `text` as lines no wider than `max` font units: words are kept whole, a new line starts at each
/// line break.
pub fn wrap(fp: &FontProject, adv: &[f64], text: &str, o: ShapeOpts, max: f64) -> Vec<Shaped> {
    let space = space_w(fp, adv);
    let mut lines = vec![];
    for para in text.split('\n') {
        let mut line = Shaped::default();
        for word in para.split(' ').filter(|w| !w.is_empty()) {
            let w = shape(fp, adv, word, o);
            if line.width > 0.0 && line.width + space + w.width > max {
                lines.push(std::mem::take(&mut line));
            }
            let off = if line.width > 0.0 { line.width + space } else { 0.0 };
            line.glyphs.extend(w.glyphs.iter().map(|(g, x)| (*g, x + off)));
            line.width = off + w.width;
        }
        lines.push(line);
    }
    lines
}

/// Draws a shaped line into `pm`: `scale` pixels per font unit, its origin at `x0` and the baseline
/// at `base` (pixels); the glyphs of `mark` (their places in the line) in the other colour.
#[allow(clippy::too_many_arguments)]
pub fn paint(pm: &mut tiny_skia::Pixmap, doc: &Document, fp: &FontProject, cache: &mut HashMap<usize, BezPath>, sh: &Shaped, scale: f64, x0: f64, base: f64, color: Rgba, mark: Option<(std::ops::Range<usize>, Rgba)>) {
    for (k, (g, x)) in sh.glyphs.iter().enumerate() {
        let out = cache.entry(*g).or_insert_with(|| outline_of(doc, fp, *g));
        if out.elements().is_empty() {
            continue;
        }
        let path = Affine::new([scale, 0.0, 0.0, -scale, x0 + x * scale, base]) * out.clone();
        let c = match &mark {
            Some((r, mc)) if r.contains(&k) => *mc,
            _ => color,
        };
        if let Some(sp) = crate::render::to_skia_path(&path) {
            crate::paints::fill_path(pm, &sp, &path, &Paint::Solid(c), path.bounding_box(), Affine::IDENTITY, None);
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Glyphs made from others

/// A new glyph Lienzo called `name` (with the characters `unicodes`, maybe none), `w` wide and as
/// tall as the font. Returns its place in `fp.glyphs`.
pub fn add_named_glyph(doc: &mut Document, name: &str, unicodes: Vec<u32>, w: f64) -> Option<usize> {
    let fp = fp_of(doc)?;
    let id = doc.new_id();
    let label = unicodes.first().and_then(|u| char::from_u32(*u)).filter(|c| !c.is_control() && *c != ' ').map(|c| c.to_string()).unwrap_or_else(|| name.to_string());
    let mut pg = Page::new(id, &label, w.max(1.0), fp.height());
    pg.margins = [0.0; 4];
    pg.guides = fp.guides();
    pg.bg = Some(Rgba::WHITE);
    let lid = doc.new_id();
    pg.layers.push(Node::new(lid, "Capa 1", Kind::Group));
    doc.pages.push(pg);
    let f = doc.font.as_deref_mut()?;
    f.glyphs.push(GlyphMeta { page: id, name: name.to_string(), unicodes });
    Some(f.glyphs.len() - 1)
}

/// Copies what is drawn in glyph `from` into glyph `to` (on its first layer), moved by `m` (an
/// affine in Lienzo space: y down). False when either has no Lienzo.
pub fn copy_drawing(doc: &mut Document, fp: &FontProject, from: usize, to: usize, m: Affine) -> bool {
    let (Some(pf), Some(pt)) = (page_of(doc, fp, from), page_of(doc, fp, to)) else { return false };
    let mut kids: Vec<Node> = doc.pages[pf].layers.iter().filter(|l| l.visible).flat_map(|l| l.children.iter().filter(|c| c.visible).cloned()).collect();
    let mut next = doc.next_id + 1;
    for k in &mut kids {
        k.reassign_ids(&mut next);
        k.transform_by(m);
    }
    doc.next_id = next;
    if doc.pages[pt].layers.is_empty() {
        let lid = doc.new_id();
        doc.pages[pt].layers.push(Node::new(lid, "Capa 1", Kind::Group));
    }
    doc.pages[pt].layers[0].children.extend(kids);
    true
}

/// A move in font units (y up) as an affine in Lienzo space.
fn move_by(dx: f64, dy: f64) -> Affine {
    Affine::translate((dx, -dy))
}

/// Everything drawn in a Lienzo taken away.
fn clear_page(p: &mut Page) {
    for l in &mut p.layers {
        l.children.clear();
    }
}

// ---------------------------------------------------------------------------------------------
// OpenType features

/// The features a rule can be for: tag, name and the ending a variant glyph's name takes.
pub const FEATURES: &[(&str, &str, &str)] = &[
    ("liga", "Ligaduras", ""),
    ("dlig", "Ligaduras opcionales", ""),
    ("smcp", "Versalitas", ".sc"),
    ("c2sc", "Mayúsculas a versalitas", ".sc"),
    ("salt", "Alternativas", ".alt"),
    ("ss01", "Estilo alternativo 1", ".ss01"),
    ("ss02", "Estilo alternativo 2", ".ss02"),
    ("ss03", "Estilo alternativo 3", ".ss03"),
    ("ss04", "Estilo alternativo 4", ".ss04"),
    ("ss05", "Estilo alternativo 5", ".ss05"),
    ("onum", "Cifras antiguas", ".onum"),
    ("lnum", "Cifras alineadas", ".lnum"),
    ("pnum", "Cifras proporcionales", ".pnum"),
    ("tnum", "Cifras tabulares", ".tnum"),
    ("zero", "Cero con barra", ".zero"),
    ("case", "Formas para mayúsculas", ".case"),
];

/// The name of a feature, from its tag.
pub fn feature_name(tag: &str) -> &'static str {
    FEATURES.iter().find(|f| f.0 == tag).map(|f| f.1).unwrap_or("Otra")
}

/// Whether a feature's rules join several glyphs into one (ligatures) rather than swap one glyph.
pub fn is_ligature_tag(tag: &str) -> bool {
    matches!(tag, "liga" | "dlig")
}

/// A glyph named by the person: the glyph with that name, or the one for that character.
pub fn resolve_glyph(fp: &FontProject, token: &str) -> Option<String> {
    let token = token.trim();
    if let Some(g) = glyph_named(fp, token) {
        return Some(fp.glyphs[g].name.clone());
    }
    let mut cs = token.chars();
    match (cs.next(), cs.next()) {
        (Some(c), None) => glyph_of_char(fp, c).map(|g| fp.glyphs[g].name.clone()),
        _ => None,
    }
}

/// A rule from what the person typed: the letters replaced (each character, or glyph names
/// separated by spaces) and the glyph they become. Errors are for the person to read.
pub fn parse_rule(fp: &FontProject, tag: &str, from: &str, to: &str) -> Result<(String, Vec<String>, String), String> {
    let from = from.trim();
    if from.is_empty() {
        return Err("Escribe qué letras se sustituyen.".into());
    }
    let tokens: Vec<String> = if from.contains(char::is_whitespace) { from.split_whitespace().map(str::to_string).collect() } else { from.chars().map(|c| c.to_string()).collect() };
    let mut names = vec![];
    for t in &tokens {
        match resolve_glyph(fp, t) {
            Some(n) => names.push(n),
            None => return Err(format!("La fuente no tiene un glifo «{t}».")),
        }
    }
    if is_ligature_tag(tag) && names.len() < 2 {
        return Err("Una ligadura junta dos o más letras.".into());
    }
    if !is_ligature_tag(tag) && names.len() != 1 {
        return Err("Esta característica cambia una sola letra por otra.".into());
    }
    if to.trim().is_empty() {
        return Err("Escribe el glifo que las sustituye.".into());
    }
    let Some(target) = resolve_glyph(fp, to) else { return Err(format!("La fuente no tiene un glifo «{}».", to.trim())) };
    Ok((tag.to_string(), names, target))
}

/// Adds a rule unless the font has it. True when added.
pub fn add_rule(fp: &mut FontProject, rule: (String, Vec<String>, String)) -> bool {
    if fp.features.iter().any(|r| r.0 == rule.0 && r.1 == rule.1) {
        return false;
    }
    fp.features.push(rule);
    true
}

/// A glyph that is a copy of glyph `from`, named `name`, scaled about the baseline by (`sx`, `sy`)
/// (1: as it is). Returns its place; the rules are the caller's.
pub fn duplicate_glyph(doc: &mut Document, from: usize, name: &str, unicodes: Vec<u32>, sx: f64, sy: f64) -> Option<usize> {
    let fp = fp_of(doc)?;
    let w = advance_of(doc, &fp, from) * sx;
    let g = add_named_glyph(doc, name, unicodes, w)?;
    let fp = fp_of(doc)?;
    let asc = fp.ascender;
    let m = Affine::translate((0.0, asc)) * Affine::scale_non_uniform(sx, sy) * Affine::translate((0.0, -asc));
    copy_drawing(doc, &fp, from, g, m);
    Some(g)
}

/// A variant of glyph `g` for feature `tag`: a copy named after it with the feature's ending (the
/// drawing to be changed by hand), and the rule that swaps the two. Returns the new glyph's name.
pub fn make_variant(doc: &mut Document, g: usize, tag: &str) -> Result<String, String> {
    let fp = fp_of(doc).ok_or("No es un documento de fuente.")?;
    let suffix = FEATURES.iter().find(|f| f.0 == tag).map(|f| f.2).filter(|s| !s.is_empty()).ok_or("Esta característica no tiene variantes de un glifo.")?;
    let base = fp.glyphs.get(g).ok_or("Elige un glifo.")?.name.clone();
    let name = format!("{base}{suffix}");
    if glyph_named(&fp, &name).is_some() {
        return Err(format!("Ya existe «{name}»."));
    }
    duplicate_glyph(doc, g, &name, vec![], 1.0, 1.0).ok_or("No se pudo crear el glifo.")?;
    if let Some(f) = doc.font.as_deref_mut() {
        add_rule(f, (tag.to_string(), vec![base], name.clone()));
    }
    Ok(name)
}

/// The usual ligatures: the letters and the character the joined glyph also answers to.
const LIGATURES: [(&str, u32); 5] = [("ff", 0xFB00), ("fi", 0xFB01), ("fl", 0xFB02), ("ffi", 0xFB03), ("ffl", 0xFB04)];

/// The ligatures fi, fl, ff, ffi and ffl the font's letters allow, drawn as the letters side by side
/// (to be joined by hand), each with its `liga` rule. Returns the ones made and the letters that
/// were missing.
pub fn make_ligatures(doc: &mut Document) -> (Vec<String>, Vec<char>) {
    let mut made = vec![];
    let mut missing: Vec<char> = vec![];
    for (letters, cp) in LIGATURES {
        let Some(fp) = fp_of(doc) else { break };
        let comps: Vec<Option<usize>> = letters.chars().map(|c| glyph_of_char(&fp, c).filter(|g| !outline_of(doc, &fp, *g).elements().is_empty())).collect();
        if let Some(i) = comps.iter().position(|g| g.is_none()) {
            let c = letters.chars().nth(i).unwrap_or('?');
            if !missing.contains(&c) {
                missing.push(c);
            }
            continue;
        }
        let gs: Vec<usize> = comps.into_iter().flatten().collect();
        let names: Vec<String> = gs.iter().map(|g| fp.glyphs[*g].name.clone()).collect();
        let name = names.join("_");
        if glyph_named(&fp, &name).is_some() {
            continue;
        }
        // Side by side, each pair kerned, the way they'd be typed.
        let mut pens = vec![];
        let mut pen = 0.0;
        for (k, g) in gs.iter().enumerate() {
            if k > 0 {
                pen += kern_of(&fp, &names[k - 1], &names[k]);
            }
            pens.push(pen);
            pen += advance_of(doc, &fp, *g);
        }
        let own = if glyph_of_char(&fp, char::from_u32(cp).unwrap_or(' ')).is_some() { vec![] } else { vec![cp] };
        let Some(lig) = add_named_glyph(doc, &name, own, pen) else { continue };
        let fp2 = fp_of(doc).unwrap_or(fp);
        for (g, x) in gs.iter().zip(&pens) {
            copy_drawing(doc, &fp2, *g, lig, move_by(*x, 0.0));
        }
        if let Some(f) = doc.font.as_deref_mut() {
            add_rule(f, ("liga".into(), names, name));
        }
        made.push(letters.to_string());
    }
    (made, missing)
}

/// Small capitals: for each lower-case letter whose capital is drawn, a glyph «a.sc» that is the
/// capital scaled to just above the x-height, with the rules that swap them (`smcp`: the letter;
/// `c2sc`: the capital). Returns how many were made.
pub fn make_small_caps(doc: &mut Document) -> usize {
    let mut n = 0;
    for c in "abcdefghijklmnñopqrstuvwxyz".chars() {
        let Some(fp) = fp_of(doc) else { break };
        let Some(lower) = glyph_of_char(&fp, c) else { continue };
        let Some(up) = c.to_uppercase().next().and_then(|u| glyph_of_char(&fp, u)) else { continue };
        if outline_of(doc, &fp, up).elements().is_empty() {
            continue;
        }
        let name = format!("{}.sc", fp.glyphs[lower].name);
        if glyph_named(&fp, &name).is_some() {
            continue;
        }
        let k = ((fp.x_height * 1.12) / fp.cap_height.max(1.0)).clamp(0.4, 1.0);
        if duplicate_glyph(doc, up, &name, vec![], k, k).is_none() {
            continue;
        }
        if let Some(f) = doc.font.as_deref_mut() {
            let (from, cap) = (f.glyphs[lower].name.clone(), f.glyphs[up].name.clone());
            add_rule(f, ("smcp".into(), vec![from], name.clone()));
            add_rule(f, ("c2sc".into(), vec![cap], name));
        }
        n += 1;
    }
    n
}

// ---------------------------------------------------------------------------------------------
// Accented letters

/// The marks and the letters they go on: the mark, the base letters and the letters they make
/// (in the same order).
pub const ACCENTS: [(char, &str, &str); 7] = [
    ('\u{B4}', "aeiouyAEIOUY", "áéíóúýÁÉÍÓÚÝ"),
    ('\u{60}', "aeiouAEIOU", "àèìòùÀÈÌÒÙ"),
    ('\u{2C6}', "aeiouAEIOU", "âêîôûÂÊÎÔÛ"),
    ('\u{A8}', "aeiouyAEIOU", "äëïöüÿÄËÏÖÜ"),
    ('\u{2DC}', "anoANO", "ãñõÃÑÕ"),
    ('\u{2C7}', "cesrzCESRZ", "čěšřžČĚŠŘŽ"),
    ('\u{AF}', "aeiouAEIOU", "āēīōūĀĒĪŌŪ"),
];

/// The marks' names, for the list.
pub fn mark_name(c: char) -> &'static str {
    match c {
        '\u{B4}' => "agudo",
        '\u{60}' => "grave",
        '\u{2C6}' => "circunflejo",
        '\u{A8}' => "diéresis",
        '\u{2DC}' => "tilde",
        '\u{2C7}' => "caron",
        _ => "macrón",
    }
}

/// The letters «Letras acentuadas» builds: the Spanish ones, or all of them.
pub fn accent_table(spanish: bool) -> Vec<(char, char, char)> {
    let mut out = vec![];
    for (mark, bases, results) in ACCENTS {
        for (b, r) in bases.chars().zip(results.chars()) {
            if !spanish || "áéíóúÁÉÍÓÚüÜñÑ".contains(r) {
                out.push((r, b, mark));
            }
        }
    }
    out
}

/// What building the accented letters would do: how many can be built and what is missing (the
/// base letters and marks that aren't drawn).
pub fn plan_accents(doc: &Document, fp: &FontProject, spanish: bool, redo: bool) -> (usize, Vec<String>) {
    let mut missing: Vec<String> = vec![];
    let mut can = 0;
    let drawn = |c: char| glyph_of_char(fp, c).is_some_and(|g| !outline_of(doc, fp, g).elements().is_empty());
    for (r, b, m) in accent_table(spanish) {
        let base = if b == 'i' { '\u{131}' } else { b };
        let base_ok = drawn(base) || (b == 'i' && drawn('i'));
        let mut note = |c: char| {
            let s = c.to_string();
            if !missing.contains(&s) {
                missing.push(s);
            }
        };
        if !base_ok {
            note(base);
            continue;
        }
        if !drawn(m) {
            note(m);
            continue;
        }
        let exists = drawn(r);
        if !exists || redo {
            can += 1;
        }
    }
    (can, missing)
}

/// The i without its dot, as glyph «ı»: the drawing of «i» without the pieces that float above the
/// x-height. Returns the new glyph's place.
fn dotless_i(doc: &mut Document) -> Result<usize, String> {
    let fp = fp_of(doc).ok_or("No es un documento de fuente.")?;
    let gi = glyph_of_char(&fp, 'i').ok_or("Falta la i.")?;
    let src = page_of(doc, &fp, gi).ok_or("Falta la i.")?;
    let asc = fp.ascender;
    let above = |b: kurbo::Rect| asc - b.y1 > 0.9 * fp.x_height;
    let mut kept: Vec<Node> = vec![];
    let mut dropped = 0;
    for layer in &doc.pages[src].layers {
        for child in layer.children.iter().filter(|c| c.visible) {
            match &child.kind {
                Kind::Shape(s) if child.children.is_empty() => {
                    let mut b = s.geom.to_bez();
                    b.apply_affine(s.xf.a());
                    // One piece per subpath; those above the x-height go.
                    let mut subs: Vec<BezPath> = vec![];
                    for el in b.elements() {
                        match el {
                            PathEl::MoveTo(_) => subs.push(BezPath::from_vec(vec![*el])),
                            _ => {
                                if let Some(l) = subs.last_mut() {
                                    l.push(*el);
                                }
                            }
                        }
                    }
                    let (stay, gone): (Vec<&BezPath>, Vec<&BezPath>) = subs.iter().partition(|p| !above(p.bounding_box()));
                    dropped += gone.len();
                    if gone.is_empty() {
                        kept.push(child.clone());
                    } else if !stay.is_empty() {
                        let mut path = BezPath::new();
                        for p in stay {
                            path.extend(p.elements().iter().cloned());
                        }
                        let mut n = child.clone();
                        n.kind = Kind::Shape(ShapeData { geom: Geom::Path(VPath::from_bez(&path)), xf: Xf::default(), ..s.clone() });
                        kept.push(n);
                    }
                }
                _ => {
                    if child.page_bounds().is_some_and(above) {
                        dropped += 1;
                    } else {
                        kept.push(child.clone());
                    }
                }
            }
        }
    }
    if dropped == 0 {
        return Err("La i no tiene un punto aparte: dibuja la ı (i sin punto) para hacer í ì î ï.".into());
    }
    let w = doc.pages[src].w;
    let g = match glyph_of_char(&fp, '\u{131}') {
        Some(g) => g,
        None => add_named_glyph(doc, &crate::fontfile::glyph_name_for('\u{131}'), vec![0x131], w).ok_or("No se pudo crear la ı.")?,
    };
    let fp2 = fp_of(doc).ok_or("No es un documento de fuente.")?;
    let pi = page_of(doc, &fp2, g).ok_or("No se pudo crear la ı.")?;
    clear_page(&mut doc.pages[pi]);
    doc.pages[pi].w = w;
    let mut next = doc.next_id + 1;
    for k in &mut kept {
        k.reassign_ids(&mut next);
    }
    doc.next_id = next;
    if let Some(l) = doc.pages[pi].layers.first_mut() {
        l.children.extend(kept);
    }
    Ok(g)
}

/// What building accented letters did.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AccentReport {
    pub built: Vec<char>,
    pub missing: Vec<String>,
    /// The dotless i was made from the i.
    pub dotless: bool,
}

/// Builds the accented letters: each is a new glyph with the base letter's drawing and the mark's,
/// the mark centred over the letter (higher over a capital by the difference of the capitals'
/// height and the x-height). The pieces stay separate objects, to be adjusted by hand. Those that
/// already have a drawing are kept unless `redo`.
pub fn build_accents(doc: &mut Document, spanish: bool, redo: bool) -> AccentReport {
    let mut rep = AccentReport::default();
    for (r, b, m) in accent_table(spanish) {
        let Some(mut fp) = fp_of(doc) else { break };
        let drawn = |doc: &Document, fp: &FontProject, c: char| glyph_of_char(fp, c).is_some_and(|g| !outline_of(doc, fp, g).elements().is_empty());
        // The letter i takes the i without a dot.
        let base = if b == 'i' { '\u{131}' } else { b };
        if !drawn(doc, &fp, base) && b == 'i' && drawn(doc, &fp, 'i') {
            match dotless_i(doc) {
                Ok(_) => rep.dotless = true,
                Err(e) => {
                    if !rep.missing.contains(&e) {
                        rep.missing.push(e);
                    }
                    continue;
                }
            }
            fp = match fp_of(doc) {
                Some(f) => f,
                None => break,
            };
        }
        let (Some(bg), Some(mg)) = (glyph_of_char(&fp, base).filter(|_| drawn(doc, &fp, base)), glyph_of_char(&fp, m).filter(|_| drawn(doc, &fp, m))) else {
            for c in [base, m].into_iter().filter(|c| !drawn(doc, &fp, *c)) {
                let s = c.to_string();
                if !rep.missing.contains(&s) && !rep.missing.iter().any(|x| x.contains("sin punto") && c == '\u{131}') {
                    rep.missing.push(s);
                }
            }
            continue;
        };
        if drawn(doc, &fp, r) && !redo {
            continue;
        }
        let ob = outline_of(doc, &fp, bg).bounding_box();
        let om = outline_of(doc, &fp, mg).bounding_box();
        let up = if r.is_uppercase() { fp.cap_height - fp.x_height } else { 0.0 };
        let dx = (ob.x0 + ob.x1) / 2.0 - (om.x0 + om.x1) / 2.0;
        let w = advance_of(doc, &fp, bg);
        let target = match glyph_of_char(&fp, r) {
            Some(g) => g,
            None => {
                let name = crate::fontfile::glyph_name_for(r);
                match add_named_glyph(doc, &name, vec![r as u32], w) {
                    Some(g) => g,
                    None => continue,
                }
            }
        };
        let Some(fp2) = fp_of(doc) else { break };
        if let Some(pi) = page_of(doc, &fp2, target) {
            clear_page(&mut doc.pages[pi]);
            doc.pages[pi].w = w;
        }
        copy_drawing(doc, &fp2, bg, target, Affine::IDENTITY);
        copy_drawing(doc, &fp2, mg, target, move_by(dx, up));
        rep.built.push(r);
    }
    rep
}

/// The shapes of a basic mark (font units), centred on `cx`: simple forms, sized from the font.
fn mark_shapes(c: char, fp: &FontProject, cx: f64) -> Vec<BezPath> {
    let u = fp.upm / 1000.0;
    let t = 75.0 * u;
    let yb = fp.x_height + 55.0 * u;
    let h = 200.0 * u;
    let poly = |pts: &[(f64, f64)]| {
        let mut b = BezPath::new();
        for (i, (x, y)) in pts.iter().enumerate() {
            if i == 0 {
                b.move_to((*x, *y));
            } else {
                b.line_to((*x, *y));
            }
        }
        b.close_path();
        b
    };
    let w = 160.0 * u;
    match c {
        '\u{B4}' => vec![poly(&[(cx - w / 2.0, yb), (cx - w / 2.0 + t, yb), (cx + w / 2.0 + t, yb + h), (cx + w / 2.0, yb + h)])],
        '\u{60}' => vec![poly(&[(cx + w / 2.0, yb), (cx + w / 2.0 - t, yb), (cx - w / 2.0 - t, yb + h), (cx - w / 2.0, yb + h)])],
        '\u{2C6}' => vec![poly(&[(cx - w * 0.8, yb), (cx, yb + h), (cx + w * 0.8, yb), (cx + w * 0.8 - t * 1.1, yb), (cx, yb + h - t * 1.4), (cx - w * 0.8 + t * 1.1, yb)])],
        '\u{2C7}' => vec![poly(&[(cx - w * 0.8, yb + h), (cx, yb), (cx + w * 0.8, yb + h), (cx + w * 0.8 - t * 1.1, yb + h), (cx, yb + t * 1.4), (cx - w * 0.8 + t * 1.1, yb + h)])],
        '\u{A8}' => {
            let d = t * 1.2;
            let gap = d * 0.9;
            [cx - gap / 2.0 - d / 2.0, cx + gap / 2.0 + d / 2.0].iter().map(|x| kurbo::Ellipse::new((*x, yb + d / 2.0), (d / 2.0, d / 2.0), 0.0).to_path(0.1)).collect()
        }
        '\u{2DC}' => {
            let (wt, a, th) = (300.0 * u, 35.0 * u, t * 0.85);
            let ym = yb + h / 2.0;
            let n = 16;
            let at = |k: usize| {
                let x = cx - wt / 2.0 + wt * k as f64 / n as f64;
                (x, ym + a * (std::f64::consts::TAU * k as f64 / n as f64).sin())
            };
            let mut pts: Vec<(f64, f64)> = (0..=n).map(|k| (at(k).0, at(k).1 + th / 2.0)).collect();
            pts.extend((0..=n).rev().map(|k| (at(k).0, at(k).1 - th / 2.0)));
            vec![poly(&pts)]
        }
        _ => {
            let (wt, th) = (240.0 * u, t * 0.8);
            let y0 = yb + h * 0.4;
            vec![poly(&[(cx - wt / 2.0, y0), (cx + wt / 2.0, y0), (cx + wt / 2.0, y0 + th), (cx - wt / 2.0, y0 + th)])]
        }
    }
}

/// Draws the marks that aren't drawn yet (glyphs for ´ ` ˆ ¨ ˜ ˇ ¯ are added when missing) with basic
/// shapes to be refined. Returns the marks drawn.
pub fn draw_marks(doc: &mut Document) -> Vec<char> {
    let mut done = vec![];
    for (m, _, _) in ACCENTS {
        let Some(fp) = fp_of(doc) else { break };
        let adv = 420.0 * fp.upm / 1000.0;
        let g = match glyph_of_char(&fp, m) {
            Some(g) => g,
            None => match add_named_glyph(doc, &crate::fontfile::glyph_name_for(m), vec![m as u32], adv) {
                Some(g) => g,
                None => continue,
            },
        };
        let Some(fp) = fp_of(doc) else { break };
        if !outline_of(doc, &fp, g).elements().is_empty() {
            continue;
        }
        let w = advance_of(doc, &fp, g);
        for sh in mark_shapes(m, &fp, w / 2.0) {
            put_path(doc, g, &sh);
        }
        done.push(m);
    }
    done
}

/// Puts `path` (font units, y up) in glyph `g`'s Lienzo as a filled shape.
pub fn put_path(doc: &mut Document, g: usize, path: &BezPath) -> bool {
    let Some(fp) = fp_of(doc) else { return false };
    let Some(pi) = page_of(doc, &fp, g) else { return false };
    let page_path = Affine::new([1.0, 0.0, 0.0, -1.0, 0.0, fp.ascender]) * path.clone();
    let id = doc.new_id();
    let node = Node::new(id, "Forma", Kind::Shape(ShapeData { geom: Geom::Path(VPath::from_bez(&page_path)), fill: Paint::Solid(Rgba::BLACK), stroke: StrokeStyle::default(), xf: Xf::default(), frame: false }));
    match doc.pages[pi].layers.first_mut() {
        Some(l) => {
            l.children.push(node);
            true
        }
        None => false,
    }
}

// ---------------------------------------------------------------------------------------------
// An SVG drawing in a glyph

/// How an SVG drawing is sized in its glyph.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FitTo {
    Cap,
    XHeight,
    Full,
}

impl FitTo {
    pub const ALL: [(FitTo, &'static str); 3] = [(FitTo::Cap, "Altura de las mayúsculas"), (FitTo::XHeight, "Altura de la x"), (FitTo::Full, "Del descendente al ascendente")];
}

/// Places the filled shapes of an SVG (its bytes) in glyph `g`: scaled to the height `fit` says,
/// standing on the baseline (the descender for `Full`), with a bearing on each side; the Lienzo's
/// width follows. `replace` takes away what was drawn first. Strokes and unfilled lines have no
/// area and are left out.
pub fn import_svg(doc: &mut Document, g: usize, svg: &[u8], fit: FitTo, replace: bool) -> Result<usize, String> {
    let fp = fp_of(doc).ok_or("No es un documento de fuente.")?;
    let pi = page_of(doc, &fp, g).ok_or("Elige un glifo.")?;
    let read = crate::fileio::read_svg_data(svg)?;
    let mut paths: Vec<BezPath> = vec![];
    for n in &read.nodes {
        n.walk(&mut |m| {
            if let Kind::Shape(s) = &m.kind {
                if m.visible && !s.fill.is_none() {
                    let mut b = s.geom.to_bez();
                    b.apply_affine(s.xf.a());
                    if !b.elements().is_empty() {
                        paths.push(b);
                    }
                }
            }
        });
    }
    let bb = paths.iter().map(|p| p.bounding_box()).reduce(|a, b| a.union(b)).ok_or("El SVG no tiene formas con relleno.")?;
    if bb.height() < 1e-6 || bb.width() < 1e-6 {
        return Err("El dibujo del SVG no tiene tamaño.".into());
    }
    let (height, bottom) = match fit {
        FitTo::Cap => (fp.cap_height, 0.0),
        FitTo::XHeight => (fp.x_height, 0.0),
        FitTo::Full => (fp.ascender - fp.descender, fp.descender),
    };
    let s = height.max(1.0) / bb.height();
    let side = 0.06 * fp.upm;
    // From the SVG's units (y down) to the Lienzo: the drawing's bottom on `bottom`, its left at `side`.
    let m = Affine::new([s, 0.0, 0.0, s, side - bb.x0 * s, fp.ascender - bottom - bb.y1 * s]);
    if replace {
        clear_page(&mut doc.pages[pi]);
    }
    let mut made = 0;
    for p in &paths {
        let id = doc.new_id();
        let node = Node::new(id, "SVG", Kind::Shape(ShapeData { geom: Geom::Path(VPath::from_bez(&(m * p.clone()))), fill: Paint::Solid(Rgba::BLACK), stroke: StrokeStyle::default(), xf: Xf::default(), frame: false }));
        if doc.pages[pi].layers.is_empty() {
            let lid = doc.new_id();
            doc.pages[pi].layers.push(Node::new(lid, "Capa 1", Kind::Group));
        }
        doc.pages[pi].layers[0].children.push(node);
        made += 1;
    }
    let w = 2.0 * side + bb.width() * s;
    doc.pages[pi].w = if replace { w } else { doc.pages[pi].w.max(w) };
    Ok(made)
}
