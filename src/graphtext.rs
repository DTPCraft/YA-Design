//! Graph: the text of every node and every line label, set by Draw's own text engine
//! (compose.rs) so that Draw's whole Carácter and Párrafo act on it — the family and any of its
//! real styles, size, colour, tracking, scales, baseline, slant, capitals, underline and
//! strike-through with their options, highlight, OpenType, kerning; the paragraphs' alignment,
//! indents, leading, space before and after, lists... A node's text is a few paragraphs (one a
//! line it was written with); its look comes from, in turn:
//! 1. what the kind of diagram does (a root larger, an org chart's name bold, an entity's fields
//!    smaller and to the left...),
//! 2. the whole diagram's format (`Diagram::fmt`, set with the whole diagram chosen),
//! 3. the node's own (`GNode::fmt`, set with the node chosen; older documents' family, size,
//!    bold, italic, colour and alignment fields count here too).
//!
//! Only what was set is kept (a patch of Draw's own field names), so a node with its own colour
//! still takes a new family given to the whole diagram, and documents keep only what changed.

use super::*;
use crate::model::{Align, CharFmt, Leading, Para, ParaFmt};
use crate::text::{FontDb, FrameLayout};
use serde_json::{Map, Value};
use std::cell::RefCell;

// ---------------------------------------------------------------------------------------------
// Formats set by the person: only the fields that changed

/// Draw's character and paragraph format fields set on a node, a line label or the whole
/// diagram (their names as Draw saves them); the rest comes from what's under.
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct TextPatch {
    #[serde(skip_serializing_if = "Map::is_empty")]
    pub chars: Map<String, Value>,
    #[serde(skip_serializing_if = "Map::is_empty")]
    pub para: Map<String, Value>,
}

/// `base` with the fields of `patch` over it (a null field: back to its default).
fn overlay<T: Serialize + serde::de::DeserializeOwned + Clone>(base: &T, patch: &Map<String, Value>) -> T {
    if patch.is_empty() {
        return base.clone();
    }
    let Ok(Value::Object(mut m)) = serde_json::to_value(base) else { return base.clone() };
    for (k, v) in patch {
        if v.is_null() {
            m.remove(k);
        } else {
            m.insert(k.clone(), v.clone());
        }
    }
    serde_json::from_value(Value::Object(m)).unwrap_or_else(|_| base.clone())
}

/// The fields that differ from `a` to `b`, with their values in `b` (null: left out of `b`).
fn diff<T: Serialize>(a: &T, b: &T) -> Map<String, Value> {
    let mut out = Map::new();
    let (Ok(Value::Object(ma)), Ok(Value::Object(mb))) = (serde_json::to_value(a), serde_json::to_value(b)) else { return out };
    for (k, vb) in &mb {
        if ma.get(k) != Some(vb) {
            out.insert(k.clone(), vb.clone());
        }
    }
    for k in ma.keys() {
        if !mb.contains_key(k) {
            out.insert(k.clone(), Value::Null);
        }
    }
    // A character style's name means nothing here.
    out.remove("char_style");
    out
}

impl TextPatch {
    pub fn is_empty(&self) -> bool {
        self.chars.is_empty() && self.para.is_empty()
    }
    pub fn char_on(&self, base: &CharFmt) -> CharFmt {
        overlay(base, &self.chars)
    }
    pub fn para_on(&self, base: &ParaFmt) -> ParaFmt {
        overlay(base, &self.para)
    }
    /// The character fields that went from `a` to `b` become its own; their names.
    pub fn take_char(&mut self, a: &CharFmt, b: &CharFmt) -> Vec<String> {
        let d = diff(a, b);
        let keys: Vec<String> = d.keys().cloned().collect();
        self.chars.extend(d);
        keys
    }
    pub fn take_para(&mut self, a: &ParaFmt, b: &ParaFmt) -> Vec<String> {
        let d = diff(a, b);
        let keys: Vec<String> = d.keys().cloned().collect();
        self.para.extend(d);
        keys
    }
    /// Lets go of its own fields of these names (the whole diagram's took them).
    pub fn forget(&mut self, chars: &[String], para: &[String]) {
        for k in chars {
            self.chars.remove(k);
        }
        for k in para {
            self.para.remove(k);
        }
    }
    pub fn has_char(&self, key: &str) -> bool {
        self.chars.contains_key(key)
    }
    pub fn has_para(&self, key: &str) -> bool {
        self.para.contains_key(key)
    }
    pub(super) fn hash_into(&self, h: &mut impl Hasher) {
        if !self.is_empty() {
            serde_json::to_string(self).unwrap_or_default().hash(h);
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Styles of a family

/// A style's weight and whether it slants, as the family's faces say (by its name otherwise).
fn weight_of(fonts: &FontDb, family: &str, style: &str) -> (u16, bool) {
    match fonts.face_info(family, style) {
        Some(f) if f.family == family => (f.weight, f.italic),
        _ => {
            let (b, i) = crate::unify::style_flags(style);
            (if b { 700 } else { 400 }, i)
        }
    }
}

/// The family's style as heavy as bold (for a heading line), slanting as `style` does; `style`
/// itself when it's already that heavy.
pub fn bolder(fonts: &FontDb, family: &str, style: &str) -> String {
    let (w, italic) = weight_of(fonts, family, style);
    if w >= 600 {
        return style.to_string();
    }
    let faces: Vec<crate::text::FaceInfo> = fonts.families.get(family).cloned().unwrap_or_default();
    let best = faces.iter().filter(|f| f.italic == italic).min_by_key(|f| (f.weight as i32 - 700).abs());
    match best {
        Some(f) if f.weight >= 600 => f.style.clone(),
        _ => {
            if italic {
                "Bold Italic".into()
            } else {
                "Bold".into()
            }
        }
    }
}

/// The family's style like `style` but slanting.
fn italic_of(fonts: &FontDb, family: &str, style: &str) -> String {
    let (w, italic) = weight_of(fonts, family, style);
    if italic {
        return style.to_string();
    }
    let faces: Vec<crate::text::FaceInfo> = fonts.families.get(family).cloned().unwrap_or_default();
    match faces.iter().filter(|f| f.italic).min_by_key(|f| (f.weight as i32 - w as i32).abs()) {
        Some(f) => f.style.clone(),
        None => {
            if w >= 600 {
                "Bold Italic".into()
            } else {
                "Italic".into()
            }
        }
    }
}

fn plain_name(bold: bool, italic: bool) -> &'static str {
    match (bold, italic) {
        (false, false) => "Regular",
        (true, false) => "Bold",
        (false, true) => "Italic",
        (true, true) => "Bold Italic",
    }
}

// ---------------------------------------------------------------------------------------------
// Setting text with Draw's engine

/// A letter of a text set by Draw's engine, its font by number (a diagram keeps only plain data,
/// so that documents may go from thread to thread; `FACES` has the fonts).
#[derive(Clone)]
struct Letter {
    font: usize,
    gid: u16,
    x: f64,
    y: f64,
    size: f64,
    color: Rgba,
    sx: f64,
    sy: f64,
    skew: f64,
    turn: [f64; 4],
    stroke: Option<Arc<crate::model::TextStroke>>,
}

/// The fonts the diagrams' texts were set in on a thread, each by a number of its own (never given
/// again, on any thread), found from the font itself.
#[derive(Default)]
struct Faces {
    shelf: u64,
    by_num: HashMap<usize, Arc<crate::text::FontData>>,
    num_of: HashMap<usize, usize>,
}

static NEXT_FACE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(1);
static NEXT_SHELF: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

thread_local! {
    static FACES: RefCell<Faces> = RefCell::new(Faces::default());
}

impl Faces {
    fn num(&mut self, f: &Arc<crate::text::FontData>) -> usize {
        let at = Arc::as_ptr(f) as *const u8 as usize;
        if let Some(n) = self.num_of.get(&at) {
            return *n;
        }
        let n = NEXT_FACE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.num_of.insert(at, n);
        self.by_num.insert(n, f.clone());
        n
    }
}

/// This thread's own number for the fonts it keeps (a layout set on another thread is set again).
pub(super) fn shelf() -> u64 {
    FACES.with(|f| {
        let mut f = f.borrow_mut();
        if f.shelf == 0 {
            f.shelf = NEXT_SHELF.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
        f.shelf
    })
}

/// A text set by Draw's engine: its letters, lines, rules and fills in its own frame (x from the
/// frame's left, y from its top), the paragraphs it was set from, the width it was set in and
/// where its letters reach.
#[derive(Clone)]
pub struct TextBlock {
    letters: Arc<Vec<Letter>>,
    lines: Arc<Vec<crate::compose::LLine>>,
    decos: Arc<Vec<crate::compose::Deco>>,
    fills: Arc<Vec<crate::compose::Fill>>,
    pub paras: Arc<Vec<Para>>,
    pub width: f64,
    pub ink: Rect,
}

impl PartialEq for TextBlock {
    fn eq(&self, o: &TextBlock) -> bool {
        Arc::ptr_eq(&self.letters, &o.letters) || (self.width == o.width && self.ink == o.ink && self.paras == o.paras)
    }
}

impl std::fmt::Debug for TextBlock {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "TextBlock({} párrafos, {:.1} × {:.1})", self.paras.len(), self.ink.width(), self.ink.height())
    }
}

impl TextBlock {
    /// The text as Draw draws, prints and writes text frames (its letters in their fonts).
    pub fn frame(&self) -> FrameLayout {
        FACES.with(|faces| {
            let faces = faces.borrow();
            let glyphs = self
                .letters
                .iter()
                .filter_map(|l| {
                    Some(crate::compose::LGlyph { font: faces.by_num.get(&l.font)?.clone(), gid: l.gid, x: l.x, y: l.y, size: l.size, color: l.color, sx: l.sx, sy: l.sy, skew: l.skew, turn: l.turn, stroke: l.stroke.clone() })
                })
                .collect();
            FrameLayout { glyphs, lines: (*self.lines).clone(), decos: (*self.decos).clone(), fills: (*self.fills).clone(), ..FrameLayout::default() }
        })
    }
    /// Each letter's font (its number in the font list it came from), size and colour.
    pub fn letter_looks(&self) -> Vec<(usize, f64, Rgba)> {
        FACES.with(|faces| {
            let faces = faces.borrow();
            self.letters.iter().map(|l| (faces.by_num.get(&l.font).map(|f| f.id).unwrap_or(0), l.size, l.color)).collect()
        })
    }
    /// How many rules (underlines, strike-throughs) it has.
    pub fn rule_count(&self) -> usize {
        self.decos.len()
    }
    /// Where the frame's top left goes for its letters to sit centred across `area` (a box as wide
    /// as it was set in), its lines' tops from `top`.
    pub fn origin(&self, area_mid_x: f64, top: f64) -> Point {
        Point::new(area_mid_x - self.width / 2.0, top - self.ink.y0)
    }
    /// Each line for a caret (src/richedit.rs): its paragraph, its first and last character,
    /// where the caret goes across before each of its characters and after the last, its top and
    /// bottom (frame coordinates).
    pub fn caret_lines(&self) -> Vec<(usize, usize, usize, Vec<f64>, f64, f64)> {
        self.lines.iter().map(|l| (l.para, l.start, l.end, l.carets.clone(), l.top, l.bottom)).collect()
    }
    /// Each line: its paragraph, its first and last character, its left end and right end, its
    /// top and bottom (frame coordinates).
    pub fn line_spans(&self) -> Vec<(usize, usize, usize, f64, f64, f64, f64)> {
        self.lines
            .iter()
            .map(|l| {
                let x0 = l.carets.iter().copied().fold(f64::MAX, f64::min);
                let x1 = l.carets.iter().copied().fold(f64::MIN, f64::max);
                let (x0, x1) = if x0 <= x1 { (x0, x1) } else { (0.0, 0.0) };
                (l.para, l.start, l.end, x0, x1, l.top, l.bottom)
            })
            .collect()
    }
}

thread_local! {
    /// A document of its own holding one text frame and its story, to set texts in.
    static SCRATCH: RefCell<Option<(crate::model::Document, u64, u64)>> = const { RefCell::new(None) };
}

fn scratch_doc() -> (crate::model::Document, u64, u64) {
    let mut doc = crate::sample::new_document(&crate::sample::NewDoc {
        title: String::new(),
        kind: crate::model::DocKind::Vector,
        w: 2000.0,
        h: 2000.0,
        pages: 1,
        facing: false,
        margins: 0.0,
        columns: 1,
        gutter: 0.0,
        bleed: 0.0,
        dpi: 72.0,
        unit: crate::model::Unit::Pt,
        color: crate::model::ColorMode::Rgb,
        profile: None,
        transparent: true,
    });
    let (node, sid) = crate::sample::text_node(&mut doc, "Texto", 0.0, 0.0, 100.0, 1.0e6, vec![], 1);
    let fid = node.id;
    if let Some(l) = doc.pages.first_mut().and_then(|p| p.layers.first_mut()) {
        l.children.push(node);
    }
    (doc, fid, sid)
}

/// Sets `paras` `width` wide with Draw's engine.
pub fn compose(fonts: &FontDb, paras: Vec<Para>, width: f64) -> TextBlock {
    let width = width.clamp(1.0, 20000.0);
    let fl = SCRATCH.with(|s| {
        let mut s = s.borrow_mut();
        if s.is_none() {
            *s = Some(scratch_doc());
        }
        let (doc, fid, sid) = s.as_mut()?;
        if let Some(crate::model::Kind::Text(t)) = doc.get_mut(*fid).map(|n| &mut n.kind) {
            t.w = width;
            t.h = 1.0e6;
        }
        let story = crate::model::Story::new(*sid, paras.clone(), vec![*fid]);
        crate::text::layout_story(doc, fonts, &story).frames.into_iter().next()
    })
    .unwrap_or_default();
    fn grow(ink: &mut Option<Rect>, r: Rect) {
        *ink = Some(ink.map(|i| i.union(r)).unwrap_or(r));
    }
    let mut ink: Option<Rect> = None;
    for l in &fl.lines {
        let x0 = l.carets.iter().copied().fold(f64::MAX, f64::min);
        let x1 = l.carets.iter().copied().fold(f64::MIN, f64::max);
        if x0 <= x1 {
            grow(&mut ink, Rect::new(x0, l.top, x1, l.bottom));
        } else {
            grow(&mut ink, Rect::new(0.0, l.top, 0.0, l.bottom));
        }
    }
    // A list's marks stand before their lines.
    for g in &fl.glyphs {
        if let Some(i) = ink {
            if g.x < i.x0 {
                grow(&mut ink, Rect::new(g.x, i.y0, i.x1, i.y1));
            }
        }
    }
    for f in &fl.fills {
        grow(&mut ink, f.rect);
    }
    let size = paras.first().and_then(|p| p.runs.first()).map(|r| r.fmt.size).unwrap_or(12.0);
    let ink = ink.unwrap_or(Rect::new(0.0, 0.0, 0.0, size * 1.25));
    // The fonts kept by number, the letters as plain data.
    let letters = FACES.with(|faces| {
        let mut faces = faces.borrow_mut();
        fl.glyphs
            .iter()
            .map(|g| {
                let font = faces.num(&g.font);
                Letter { font, gid: g.gid, x: g.x, y: g.y, size: g.size, color: g.color, sx: g.sx, sy: g.sy, skew: g.skew, turn: g.turn, stroke: g.stroke.clone() }
            })
            .collect()
    });
    TextBlock { letters: Arc::new(letters), lines: Arc::new(fl.lines), decos: Arc::new(fl.decos), fills: Arc::new(fl.fills), paras: Arc::new(paras), width, ink }
}

// ---------------------------------------------------------------------------------------------
// A node's paragraphs

/// What the layout needs of a paragraph besides its format: it starts a compartment (an entity's
/// fields, a class's methods: a rule across the node above it, `pad` of room), and it keeps to the
/// left whatever the node's alignment.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub(super) struct ParaMeta {
    pub rule: bool,
    pub pad: f64,
    pub left: bool,
}

/// One paragraph of one run.
fn para(text: &str, cf: CharFmt, pf: ParaFmt) -> Para {
    Para::new(text, "[Párrafo básico]", cf, pf)
}

/// The paragraph format texts in diagrams start from: centred, no hyphens, lines a quarter of
/// their size apart (as diagrams always set them).
pub(super) fn base_para() -> ParaFmt {
    ParaFmt { align: Align::Center, leading: Leading::Auto(125.0), hyphenate: false, ..ParaFmt::default() }
}

/// Whether the node's root is set larger (a central idea, a title).
pub(super) fn big_root(d: &Diagram, depth: u32) -> bool {
    depth == 0 && matches!(d.kind, DiagramKind::MindMap | DiagramKind::Radial | DiagramKind::Synoptic | DiagramKind::Timeline | DiagramKind::Swimlane) || super::smart::title_root(d, depth)
}

/// Whether the node's first line is a heading (in bold unless it has its own style).
fn heading(d: &Diagram, n: &GNode, depth: u32) -> bool {
    let big = big_root(d, depth);
    big || match d.kind {
        DiagramKind::OrgChart => true,
        DiagramKind::Tree => depth == 0,
        DiagramKind::Synoptic | DiagramKind::Ishikawa | DiagramKind::Venn | DiagramKind::Timeline | DiagramKind::Swimlane => depth <= 1,
        // A Gantt's phases (what has tasks under it) in bold.
        DiagramKind::Gantt => depth == 0 || d.nodes.iter().any(|k| k.parent == Some(n.id)),
        _ => super::smart::heading(d, depth),
    }
}

/// The node's own character format over `cf`: its family, size, style, colour as older
/// documents kept them, then what was set with Carácter.
fn own_char(n: &GNode, cf: &CharFmt) -> CharFmt {
    let mut f = cf.clone();
    if let Some(fam) = &n.font {
        f.family = fam.clone();
    }
    if let Some(s) = n.font_size {
        f.size = s;
    }
    if n.bold.is_some() || n.italic {
        f.style = plain_name(n.bold.unwrap_or(false), n.italic).into();
    }
    if let Some(c) = n.ink {
        f.color = c;
    }
    n.fmt.char_on(&f)
}

/// Whether the node has its own style (then every line of it keeps that one).
fn own_style(n: &GNode) -> bool {
    n.bold.is_some() || n.italic || n.fmt.has_char("style")
}

fn own_size(n: &GNode) -> bool {
    n.font_size.is_some() || n.fmt.has_char("size")
}

fn own_para(n: &GNode, pf: &ParaFmt) -> ParaFmt {
    let mut p = pf.clone();
    match n.align {
        1 => p.align = Align::Left,
        2 => p.align = Align::Right,
        _ => {}
    }
    n.fmt.para_on(&p)
}

/// The diagram's base type for its nodes: its family and size, its own format over them.
pub(super) fn diagram_char(d: &Diagram, size: f64, ink: Rgba) -> CharFmt {
    let base = CharFmt { family: d.font.clone(), style: "Regular".into(), size, color: ink, ..CharFmt::default() };
    d.fmt.char_on(&base)
}

/// A node's paragraphs: its text a paragraph a line, formatted as its kind, the diagram and the
/// node itself say, in `ink` (the first paragraph in `first_ink` when it sits on a band of
/// colour). Entities and classes: their name, then their compartments.
pub(super) fn node_paras(fonts: &FontDb, d: &Diagram, n: &GNode, depth: u32, ink: Rgba, first_ink: Option<Rgba>) -> (Vec<Para>, Vec<ParaMeta>) {
    let big = big_root(d, depth);
    let size = (if big { d.size * 1.3 } else { d.size }).clamp(2.0, 400.0);
    let text = if n.text.is_empty() { " " } else { n.text.as_str() };
    let dfmt = diagram_char(d, size, ink);
    let dpara = d.fmt.para_on(&base_para());
    let mine = own_char(n, &dfmt);
    let mine_style = own_style(n);
    let mut out = vec![];
    let mut meta = vec![];
    // Entities and classes: their name in bold, then their fields (an entity's; keys in bold,
    // foreign keys in italics) or their attributes and their methods (a class's: lines with
    // brackets are methods), each compartment under a rule and to the left.
    if matches!(d.kind, DiagramKind::Er | DiagramKind::Uml) {
        let mut parts = text.split('\n');
        let name = parts.next().filter(|s| !s.trim().is_empty()).unwrap_or(" ");
        let rest: Vec<&str> = parts.map(|l| l.trim()).filter(|l| !l.is_empty()).collect();
        let mut cf = mine.clone();
        if !mine_style {
            cf.style = bolder(fonts, &cf.family, &cf.style);
        }
        if let Some(c) = first_ink.filter(|_| n.ink.is_none() && !n.fmt.has_char("color")) {
            cf.color = c;
        }
        out.push(para(name.trim(), cf, own_para(n, &dpara)));
        meta.push(ParaMeta::default());
        let (fields, methods): (Vec<&str>, Vec<&str>) = if d.kind == DiagramKind::Uml { rest.iter().partition(|l| !l.contains('(')) } else { (rest.clone(), vec![]) };
        let small = if own_size(n) { mine.size } else { mine.size * 0.92 };
        for group in [fields, methods] {
            for (k, line) in group.iter().enumerate() {
                let upper = line.to_uppercase();
                let key = d.kind == DiagramKind::Er && (upper.contains("PK") || line.starts_with('#'));
                let foreign = d.kind == DiagramKind::Er && upper.contains("FK");
                let mut cf = CharFmt { size: small, ..mine.clone() };
                if !mine_style {
                    if key {
                        cf.style = bolder(fonts, &cf.family, &cf.style);
                    }
                    if foreign {
                        cf.style = italic_of(fonts, &cf.family, &cf.style);
                    }
                }
                let mut pf = own_para(n, &ParaFmt { align: Align::Left, ..dpara.clone() });
                if !n.fmt.has_para("align") && n.align == 0 {
                    pf.align = Align::Left;
                }
                let first = k == 0;
                if first {
                    pf.space_before += size * 0.6;
                }
                out.push(para(line, cf, pf));
                meta.push(ParaMeta { rule: first, pad: if first { size * 0.6 } else { 0.0 }, left: true });
            }
        }
        return (out, meta);
    }
    let head = heading(d, n, depth);
    // A Gantt's names start at the left of their column.
    let left = d.kind == DiagramKind::Gantt || super::smart::left_text(d, depth);
    // (A paragraph a line: the formats by parts go on letter by letter, below.)
    let spans = crate::richruns::para_spans(text);
    for (i, line) in text.split('\n').enumerate() {
        let mut cf = mine.clone();
        if i == 0 {
            if head && !mine_style {
                cf.style = bolder(fonts, &cf.family, &cf.style);
            }
        } else if d.kind == DiagramKind::OrgChart && !own_size(n) {
            // An org chart's second line (the post) a little smaller.
            cf.size *= 0.88;
        }
        let mut pf = own_para(n, &dpara);
        if left && !n.fmt.has_para("align") && n.align == 0 && !d.fmt.has_para("align") {
            pf.align = Align::Left;
        }
        out.push(para(line, cf, pf));
        meta.push(ParaMeta { left, ..ParaMeta::default() });
    }
    // Its formats by parts, over what the kind, the diagram and the node set.
    n.rich.apply(text, &mut out, &spans);
    (out, meta)
}

/// Whether a node's text is a paragraph a line as it was written (then it is typed in on the
/// Lienzo and formatted by parts): not an entity's or a class's, whose lines are sorted.
pub fn lines_as_written(d: &Diagram) -> bool {
    !matches!(d.kind, DiagramKind::Er | DiagramKind::Uml)
}

/// A line label's paragraph: in the diagram's type, a little smaller, dark (it sits on a white
/// pill), then the diagram's labels' format, its own, and its own by parts.
pub(super) fn label_paras(d: &Diagram, text: &str, own: &TextPatch, rich: &crate::richruns::Rich) -> Vec<Para> {
    let base = CharFmt { family: d.font.clone(), style: "Regular".into(), size: (d.size * 0.85).clamp(2.0, 400.0), color: hex(INK), ..CharFmt::default() };
    let cf = own.char_on(&d.label_fmt.char_on(&base));
    let pf = own.para_on(&d.label_fmt.para_on(&base_para()));
    let mut out: Vec<Para> = text.split('\n').map(|l| para(l, cf.clone(), pf.clone())).collect();
    rich.apply(text, &mut out, &crate::richruns::para_spans(text));
    out
}

/// The lines of a block as the layout knows them (their text, width, size, weight and slant, and
/// a compartment's rule and room).
pub(super) fn block_lines(b: &TextBlock, meta: &[ParaMeta]) -> Vec<TextLine> {
    let mut out = vec![];
    let mut seen: HashSet<usize> = HashSet::new();
    for (pi, s, e, x0, x1, _, _) in b.line_spans() {
        let Some(p) = b.paras.get(pi) else { continue };
        let chars: Vec<char> = p.text.chars().collect();
        let text: String = chars[s.min(chars.len())..e.min(chars.len())].iter().collect();
        let f = p.runs.first().map(|r| r.fmt.clone()).unwrap_or_default();
        let (bold, italic) = crate::unify::style_flags(&f.style);
        let m = meta.get(pi).copied().unwrap_or_default();
        let first = seen.insert(pi);
        let mut l = TextLine::new(text.trim_end().to_string(), (x1 - x0).max(0.0), f.size, bold, italic);
        l.left = m.left;
        if first && m.rule {
            l.rule = true;
            l.pad = m.pad;
        }
        out.push(l);
    }
    if out.is_empty() {
        let size = b.paras.first().and_then(|p| p.runs.first()).map(|r| r.fmt.size).unwrap_or(12.0);
        out.push(TextLine::new(String::new(), 0.0, size, false, false));
    }
    out
}

// ---------------------------------------------------------------------------------------------
// What Carácter and Párrafo show and change

/// Which text of a diagram: a node's, every node's (the whole diagram), or a line's label (a
/// link's, or the line from a node to its parent).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TextOf {
    Node(u32),
    All,
    Link(usize),
    Child(u32),
}

/// What Carácter and Párrafo show for a text of the diagram: its first paragraph's format.
pub fn formats_of(fonts: &FontDb, d: &Diagram, of: TextOf) -> (CharFmt, ParaFmt) {
    let laid_ink = |id: u32| d.laid.as_ref().and_then(|l| l.node(id)).map(|l| l.ink);
    match of {
        TextOf::Node(id) => {
            let Some(n) = d.node(id) else { return formats_of(fonts, d, TextOf::All) };
            let ink = laid_ink(id).unwrap_or(hex(INK));
            let (paras, _) = node_paras(fonts, d, n, d.depth(id), ink, None);
            first_formats(&paras)
        }
        TextOf::All => {
            // The whole diagram: its own type and format (a node of it without its own).
            let first = d.nodes.get(1).or(d.nodes.first());
            let ink = first.and_then(|n| laid_ink(n.id)).unwrap_or(hex(INK));
            (diagram_char(d, d.size, ink), d.fmt.para_on(&base_para()))
        }
        TextOf::Link(i) => {
            let plain = crate::richruns::Rich::default();
            let (text, own, rich) = d.links.get(i).map(|l| (l.label.as_str(), &l.label_fmt, &l.label_rich)).unwrap_or(("", &d.label_fmt, &plain));
            first_formats(&label_paras(d, text, own, rich))
        }
        TextOf::Child(c) => {
            let plain = crate::richruns::Rich::default();
            let (text, own, rich) = d.node(c).map(|n| (n.label.as_str(), &n.label_fmt, &n.label_rich)).unwrap_or(("", &d.label_fmt, &plain));
            first_formats(&label_paras(d, text, own, rich))
        }
    }
}

/// The paragraphs of a text of the diagram as they're set (a node's, a line label's), formats
/// by parts included: what the Lienzo's typing shows Carácter and Párrafo of.
pub fn paras_of(fonts: &FontDb, d: &Diagram, of: TextOf) -> Vec<Para> {
    let laid_ink = |id: u32| d.laid.as_ref().and_then(|l| l.node(id)).map(|l| l.ink);
    let plain = crate::richruns::Rich::default();
    match of {
        TextOf::Node(id) => match d.node(id) {
            Some(n) => node_paras(fonts, d, n, d.depth(id), laid_ink(id).unwrap_or(hex(INK)), None).0,
            None => vec![],
        },
        TextOf::All => vec![],
        TextOf::Link(i) => {
            let (text, own, rich) = d.links.get(i).map(|l| (l.label.as_str(), &l.label_fmt, &l.label_rich)).unwrap_or(("", &d.label_fmt, &plain));
            label_paras(d, text, own, rich)
        }
        TextOf::Child(c) => {
            let (text, own, rich) = d.node(c).map(|n| (n.label.as_str(), &n.label_fmt, &n.label_rich)).unwrap_or(("", &d.label_fmt, &plain));
            label_paras(d, text, own, rich)
        }
    }
}

/// The formats by parts of a text of the diagram, mutable (none for the whole diagram).
pub fn rich_mut(d: &mut Diagram, of: TextOf) -> Option<&mut crate::richruns::Rich> {
    match of {
        TextOf::Node(id) => d.node_mut(id).map(|n| &mut n.rich),
        TextOf::All => None,
        TextOf::Link(i) => d.links.get_mut(i).map(|l| &mut l.label_rich),
        TextOf::Child(c) => d.node_mut(c).map(|n| &mut n.label_rich),
    }
}

fn first_formats(paras: &[Para]) -> (CharFmt, ParaFmt) {
    let p = paras.first();
    (p.and_then(|p| p.runs.first()).map(|r| r.fmt.clone()).unwrap_or_default(), p.map(|p| p.fmt.clone()).unwrap_or_else(base_para))
}

/// What changed in Carácter (`ca` to `cb`) and Párrafo (`pa` to `pb`) put on a text of the
/// diagram: a node's own; the whole diagram's (its family and size are the diagram's type, the
/// rest its format; every node lets go of its own of what changed); a label's own.
pub fn set_formats(d: &mut Diagram, of: TextOf, (ca, cb): (&CharFmt, &CharFmt), (pa, pb): (&ParaFmt, &ParaFmt)) {
    match of {
        TextOf::Node(id) => {
            let Some(n) = d.node_mut(id) else { return };
            let ck = n.fmt.take_char(ca, cb);
            let pk = n.fmt.take_para(pa, pb);
            // Given to the whole node: its parts let go of what they had of it.
            n.rich.forget(&ck, &pk);
            // What the node now keeps in its own format, older fields let go.
            for k in &ck {
                match k.as_str() {
                    "family" => n.font = None,
                    "size" => n.font_size = None,
                    "style" => {
                        n.bold = None;
                        n.italic = false;
                    }
                    "color" => n.ink = None,
                    _ => {}
                }
            }
            if pa.align != pb.align {
                n.align = 0;
            }
        }
        TextOf::All => {
            let mut a = ca.clone();
            let mut b = cb.clone();
            if a.family != b.family {
                d.font = b.family.clone();
            }
            if a.size != b.size {
                d.size = b.size.clamp(2.0, 400.0);
            }
            let mut ck: Vec<String> = diff(&a, &b).keys().cloned().collect();
            // Family and size are the diagram's own type; the rest its format.
            a.family = b.family.clone();
            a.size = b.size;
            b.family = a.family.clone();
            d.fmt.take_char(&a, &b);
            d.fmt.chars.remove("family");
            d.fmt.chars.remove("size");
            let pk = d.fmt.take_para(pa, pb);
            ck.retain(|k| k != "char_style");
            for n in &mut d.nodes {
                n.fmt.forget(&ck, &pk);
                n.rich.forget(&ck, &pk);
                for k in &ck {
                    match k.as_str() {
                        "family" => n.font = None,
                        "size" => n.font_size = None,
                        "style" => {
                            n.bold = None;
                            n.italic = false;
                        }
                        "color" => n.ink = None,
                        _ => {}
                    }
                }
                if pk.iter().any(|k| k == "align") {
                    n.align = 0;
                }
            }
        }
        TextOf::Link(i) => {
            if let Some(l) = d.links.get_mut(i) {
                let ck = l.label_fmt.take_char(ca, cb);
                let pk = l.label_fmt.take_para(pa, pb);
                l.label_rich.forget(&ck, &pk);
            }
        }
        TextOf::Child(c) => {
            if let Some(n) = d.node_mut(c) {
                let ck = n.label_fmt.take_char(ca, cb);
                let pk = n.label_fmt.take_para(pa, pb);
                n.label_rich.forget(&ck, &pk);
            }
        }
    }
}

/// Whether a text of the diagram has a format of its own.
pub fn has_own(d: &Diagram, of: TextOf) -> bool {
    match of {
        TextOf::Node(id) => d.node(id).is_some_and(|n| !n.fmt.is_empty() || !n.rich.is_empty() || n.font.is_some() || n.font_size.is_some() || n.bold.is_some() || n.italic || n.ink.is_some() || n.align != 0),
        TextOf::All => !d.fmt.is_empty(),
        TextOf::Link(i) => d.links.get(i).is_some_and(|l| !l.label_fmt.is_empty() || !l.label_rich.is_empty()),
        TextOf::Child(c) => d.node(c).is_some_and(|n| !n.label_fmt.is_empty() || !n.label_rich.is_empty()),
    }
}

/// Lets a text of the diagram go back to the diagram's format (and the whole diagram to the
/// kind's).
pub fn clear_own(d: &mut Diagram, of: TextOf) {
    match of {
        TextOf::Node(id) => {
            if let Some(n) = d.node_mut(id) {
                n.fmt = TextPatch::default();
                n.rich = crate::richruns::Rich::default();
                n.font = None;
                n.font_size = None;
                n.bold = None;
                n.italic = false;
                n.ink = None;
                n.align = 0;
            }
        }
        TextOf::All => d.fmt = TextPatch::default(),
        TextOf::Link(i) => {
            if let Some(l) = d.links.get_mut(i) {
                l.label_fmt = TextPatch::default();
                l.label_rich = crate::richruns::Rich::default();
            }
        }
        TextOf::Child(c) => {
            if let Some(n) = d.node_mut(c) {
                n.label_fmt = TextPatch::default();
                n.label_rich = crate::richruns::Rich::default();
            }
        }
    }
}
