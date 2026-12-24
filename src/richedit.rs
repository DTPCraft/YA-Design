//! Texts of Graph and Chart typed in on the Lienzo as Draw's texts are (asked for on 2026-12-23):
//! a node's text, a line's label, a chart's titles, its axes' titles and its notes take a caret
//! where they are clicked; a sweep of the pointer (or ⇧ with the arrows) chooses letters, a double
//! click a word, ⌘A all of them; and Carácter and Párrafo act on what is chosen — a name in one
//! type and the post under it in another. What is typed takes the format of the letter before it
//! (with nothing chosen, Carácter sets the format of what is typed next).
//!
//! The letters' own formats are kept with the text (src/richruns.rs) and the text is set by the
//! engine that draws it, so the caret and what is chosen sit on the letters as they are: a node's
//! or a label's text block (src/graphtext.rs) and a chart's lines (`TextSpot`, src/charttext.rs).
//!
//! Keys: ↩ ends (⇧↩ starts another line), Tab ends and adds a child (a node), Esc puts the text
//! back as it was; ← → (⌥ a word, ⌘ the line's end), ↑ ↓, ⌫ and ⌦, ⌘C, ⌘X and ⌘V.

use crate::app::{App, DocTab};
use crate::chart::Part;
use crate::graph::{self, TextOf};
use crate::richruns::{Buf, Patch, Rich};
use eframe::egui::{self, Event, Key, Pos2, Stroke};
use kurbo::{Affine, Point};
use std::cell::RefCell;

/// The text typed in: a diagram's (its object, and which of its texts) or a chart's piece's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Target {
    Graph(u64, TextOf),
    Chart(u64, Part),
}

/// The text being typed in, its caret and what is chosen (letters, `anchor` to `caret`).
#[derive(Clone, Debug)]
pub struct Edit {
    pub target: Target,
    pub buf: Buf,
    pub caret: usize,
    pub anchor: usize,
    /// What Carácter set with nothing chosen: what is typed next takes it.
    pub pending: Option<Patch>,
    /// The pointer went down in the text and sweeps.
    pub sweep: bool,
    /// Its words and formats when typing began (Esc puts them back).
    pub before: (String, Rich),
    /// When the caret last moved (it shows steady for a moment, then blinks).
    pub moved_at: f64,
}

impl Edit {
    fn range(&self) -> (usize, usize) {
        (self.caret.min(self.anchor), self.caret.max(self.anchor))
    }
    fn put_caret(&mut self, at: usize, extend: bool) {
        self.caret = at.min(self.buf.len());
        if !extend {
            self.anchor = self.caret;
        }
        self.pending = None;
    }
    /// `s` typed in place of what is chosen, in the format of the first letter it replaces (or of
    /// the one before the caret), with what Carácter set for it.
    fn type_in(&mut self, s: &str) {
        let (a, b) = self.range();
        let mut fmt = if a < b { self.buf.fmts[a].clone() } else { self.buf.typing_fmt(a) };
        if let Some(p) = self.pending.take() {
            fmt.extend(p);
        }
        self.buf.delete(a, b);
        let end = self.buf.insert(a, s, &fmt);
        self.caret = end;
        self.anchor = end;
    }
    fn delete(&mut self, a: usize, b: usize) {
        self.buf.delete(a, b);
        self.caret = a.min(b);
        self.anchor = self.caret;
        self.pending = None;
    }
    fn chosen_text(&self) -> String {
        let (a, b) = self.range();
        self.buf.chars[a..b].iter().collect()
    }
}

/// How typing ends.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum End {
    /// ↩, or a press elsewhere: what was typed stays.
    Keep,
    /// Esc: back as it was.
    Back,
    /// Tab: it stays, and a node gets a child.
    Tab,
}

thread_local! {
    static EDIT: RefCell<Option<Edit>> = const { RefCell::new(None) };
}

fn with<R>(f: impl FnOnce(&mut Option<Edit>) -> R) -> R {
    EDIT.with(|e| f(&mut e.borrow_mut()))
}

/// Whether a text of Graph or Chart is being typed in on the Lienzo.
pub fn active() -> bool {
    with(|e| e.is_some())
}

/// What is being typed in.
pub fn target() -> Option<Target> {
    with(|e| e.as_ref().map(|e| e.target))
}

/// The text being typed in, as it is now (for the checks).
pub fn state() -> Option<Edit> {
    with(|e| e.clone())
}

/// A line of the text where the caret goes: where its first letter is in the text and how many it
/// shows, where the caret goes across before each of them and after the last, its top and bottom
/// (its own units) and its own units → the page.
#[derive(Clone, Debug)]
struct Line {
    from: usize,
    len: usize,
    carets: Vec<f64>,
    top: f64,
    bottom: f64,
    xf: Affine,
}

impl Line {
    fn x(&self, k: usize) -> f64 {
        self.carets.get(k.min(self.len)).or(self.carets.last()).copied().unwrap_or(0.0)
    }
}

/// The line the caret at `i` is on: the last one starting at or before it.
fn line_of(lines: &[Line], i: usize) -> Option<usize> {
    if lines.is_empty() {
        return None;
    }
    Some(lines.iter().rposition(|l| l.from <= i).unwrap_or(0))
}

/// The caret nearest to page point `p`: on the nearest line, the nearest place across it.
fn hit(lines: &[Line], p: Point) -> Option<usize> {
    let mut best: Option<(f64, f64, usize)> = None;
    for l in lines {
        let q = l.xf.inverse() * p;
        let dy = if q.y < l.top {
            l.top - q.y
        } else if q.y > l.bottom {
            q.y - l.bottom
        } else {
            0.0
        };
        let mut near = (0usize, f64::MAX);
        for k in 0..=l.len {
            let d = (l.x(k) - q.x).abs();
            if d < near.1 {
                near = (k, d);
            }
        }
        let cand = (dy, near.1, l.from + near.0);
        if best.is_none_or(|b| cand.0 < b.0 - 1e-9 || ((cand.0 - b.0).abs() <= 1e-9 && cand.1 < b.1)) {
            best = Some(cand);
        }
    }
    best.map(|b| b.2)
}

/// A diagram object's diagram, to change it.
fn diagram_mut(t: &mut DocTab, id: u64) -> Option<&mut graph::Diagram> {
    match t.doc.get_mut(id).map(|n| &mut n.kind) {
        Some(crate::model::Kind::Shape(crate::model::ShapeData { geom: crate::model::Geom::Diagram(d), .. })) => Some(d),
        _ => None,
    }
}

/// Puts words and their formats by parts on what is typed in (the layout follows).
fn put(t: &mut DocTab, target: Target, text: &str, rich: Rich) {
    match target {
        Target::Graph(did, of) => {
            if let Some(d) = diagram_mut(t, did) {
                match of {
                    TextOf::Node(n) => {
                        if let Some(n) = d.node_mut(n) {
                            n.text = text.to_string();
                            n.rich = rich;
                        }
                    }
                    TextOf::Link(i) => {
                        if let Some(l) = d.links.get_mut(i) {
                            l.label = text.to_string();
                            l.label_rich = rich;
                        }
                    }
                    TextOf::Child(c) => {
                        if let Some(n) = d.node_mut(c) {
                            n.label = text.to_string();
                            n.label_rich = rich;
                        }
                    }
                    TextOf::All => {}
                }
            }
        }
        Target::Chart(cid, part) => {
            if let Some(c) = crate::chartui::chart_mut(t, cid) {
                crate::chartplus::set_part_words(c, part, text);
                c.set_rich(part, rich);
            }
        }
    }
    t.dirty = true;
    t.touch();
}

impl App {
    /// The words of what is typed in and their formats by parts, as the document has them.
    fn rich_read(&self, target: Target) -> Option<(String, Rich)> {
        match target {
            Target::Graph(did, of) => {
                let (d, _, _) = self.diagram_of(did)?;
                let (text, rich) = match of {
                    TextOf::Node(n) => d.node(n).map(|n| (n.text.clone(), n.rich.clone()))?,
                    TextOf::Link(i) => d.links.get(i).map(|l| (l.label.clone(), l.label_rich.clone()))?,
                    TextOf::Child(c) => d.node(c).map(|n| (n.label.clone(), n.label_rich.clone()))?,
                    TextOf::All => return None,
                };
                let rich = rich.adapted(&text);
                Some((text, rich))
            }
            Target::Chart(cid, part) => {
                let (c, _, _) = self.chart_of(cid)?;
                let words = crate::chartplus::part_words(c, part)?;
                let rich = c.rich_of(part).cloned().unwrap_or_default().adapted(&words);
                Some((words, rich))
            }
        }
    }

    /// Typing begins in a text of Graph or Chart (`all`: with all of it chosen).
    pub(crate) fn rich_begin(&mut self, target: Target, all: bool) {
        let Some((text, rich)) = self.rich_read(target) else { return };
        let buf = Buf::new(&text, &rich);
        let n = buf.len();
        with(|e| *e = Some(Edit { target, buf, caret: n, anchor: if all { 0 } else { n }, pending: None, sweep: false, before: (text, rich), moved_at: 0.0 }));
    }

    /// A chart's piece typed in on the Lienzo (a double click on its words): chosen, with its card
    /// showing it, all its words chosen.
    pub(crate) fn rich_begin_chart(&mut self, id: u64, part: Part) {
        self.rich_finish(true);
        if let Some(t) = self.tab_mut() {
            t.snapshot("Escribir en el gráfico");
            t.sel = vec![id];
        }
        self.chart.part = Some((id, part));
        self.rich_begin(Target::Chart(id, part), true);
    }

    /// Typing ends: what was typed stays (`keep`) or goes back as it was.
    pub(crate) fn rich_finish(&mut self, keep: bool) {
        let Some(e) = with(|s| s.take()) else { return };
        if !keep {
            if let Some(t) = self.tab_mut() {
                put(t, e.target, &e.before.0, e.before.1);
            }
        }
    }

    /// Graph's typing in a node or a label ended with `text` written (src/graphui.rs): its formats
    /// by parts go with it — those typed, or those it had when it is put back.
    pub(crate) fn rich_graph_done(&mut self, did: u64, of: TextOf, text: &str) {
        let Some(e) = with(|s| s.take_if(|e| e.target == Target::Graph(did, of))) else { return };
        let rich = if text == e.buf.text() {
            e.buf.rich()
        } else if text == e.before.0 {
            e.before.1.clone()
        } else {
            e.buf.rich().adapted(text)
        };
        if let Some(t) = self.tab_mut() {
            if let Some(r) = diagram_mut(t, did).and_then(|d| graph::rich_mut(d, of)) {
                *r = rich;
            }
        }
    }

    /// The lines of the text being typed in, as the Lienzo shows them, and their page.
    fn rich_lines(&self, e: &Edit) -> Option<(usize, Vec<Line>)> {
        match e.target {
            Target::Graph(did, of) => {
                let (d, xf, page) = self.diagram_of(did)?;
                let laid = d.laid.as_ref()?;
                let (block, at) = match of {
                    TextOf::Node(n) => {
                        let ln = laid.node(n)?;
                        (ln.block.as_ref()?, graph::text_affine(ln))
                    }
                    TextOf::Link(i) => {
                        let ed = laid.edges.iter().find(|x| x.link == Some(i))?;
                        (ed.label_block.as_ref()?, Affine::translate(graph::label_origin(ed)?.to_vec2()))
                    }
                    TextOf::Child(c) => {
                        let ed = laid.edges.iter().find(|x| x.to == c && x.link.is_none())?;
                        (ed.label_block.as_ref()?, Affine::translate(graph::label_origin(ed)?.to_vec2()))
                    }
                    TextOf::All => return None,
                };
                // Where each paragraph (each line as it was written) starts in the text.
                let mut starts = vec![0usize];
                for (i, c) in e.buf.chars.iter().enumerate() {
                    if *c == '\n' {
                        starts.push(i + 1);
                    }
                }
                let n = e.buf.len();
                let lines = block
                    .caret_lines()
                    .into_iter()
                    .filter_map(|(para, s, en, carets, top, bottom)| {
                        let p0 = *starts.get(para)?;
                        let pend = starts.get(para + 1).map(|x| x - 1).unwrap_or(n);
                        let from = (p0 + s).min(pend);
                        let len = en.saturating_sub(s).min(pend - from);
                        Some(Line { from, len, carets, top, bottom, xf: xf * at })
                    })
                    .collect();
                Some((page, lines))
            }
            Target::Chart(cid, part) => {
                let (c, xf, page) = self.chart_of(cid)?;
                let b = c.built.as_ref()?;
                let n = e.buf.len();
                let lines = b
                    .spots
                    .iter()
                    .filter(|s| s.part == part)
                    .map(|s| {
                        let from = s.from.min(n);
                        let len = s.len.min(n - from);
                        Line { from, len, carets: s.carets(&self.fonts, &e.buf.chars[from..from + len]), top: -s.ascent, bottom: s.descent, xf: xf * s.xf }
                    })
                    .collect();
                Some((page, lines))
            }
        }
    }

    /// Whether page point `p` is in the text being typed in: a node's box, or near its lines.
    fn rich_inside(&self, e: &Edit, lines: &[Line], p: Point) -> bool {
        if let Target::Graph(did, TextOf::Node(n)) = e.target {
            if let Some((d, xf, _)) = self.diagram_of(did) {
                if let Some(ln) = d.laid.as_ref().and_then(|l| l.node(n)) {
                    if ln.rect.inflate(2.0, 2.0).contains(xf.inverse() * p) {
                        return true;
                    }
                }
            }
        }
        lines.iter().any(|l| {
            let q = l.xf.inverse() * p;
            let pad = (l.bottom - l.top).abs() * 0.3 + 2.0;
            let (x0, x1) = (l.x(0).min(l.x(l.len)), l.x(0).max(l.x(l.len)));
            q.x >= x0 - pad && q.x <= x1 + pad && q.y >= l.top - pad && q.y <= l.bottom + pad
        })
    }

    /// The keys of the text being typed in (taken before the shortcuts see them); how typing
    /// ended, when it did.
    fn rich_keys(&mut self, ctx: &egui::Context, lines: &[Line]) -> Option<End> {
        // A field of a panel or a list open has the keyboard.
        if ctx.text_edit_focused() || egui::Popup::is_any_open(ctx) {
            return None;
        }
        let events: Vec<Event> = ctx.input_mut(|i| {
            let mut taken = vec![];
            i.events.retain(|e| {
                let ours = match e {
                    Event::Text(_) | Event::Paste(_) | Event::Copy | Event::Cut | Event::Ime(_) => true,
                    // ⌘Z is the document's undo (typing ends first); the other ⌘ keys are the menus'.
                    Event::Key { key, modifiers, .. } => !modifiers.command || *key == Key::A,
                    _ => false,
                };
                if ours {
                    taken.push(e.clone());
                }
                !ours
            });
            taken
        });
        let undo = ctx.input(|i| i.events.iter().any(|e| matches!(e, Event::Key { key: Key::Z, pressed: true, modifiers, .. } if modifiers.command)));
        if undo {
            return Some(End::Keep);
        }
        if events.is_empty() {
            return None;
        }
        let now = ctx.input(|i| i.time);
        let mut end = None;
        let mut changed = false;
        let mut copy: Option<String> = None;
        with(|s| {
            let Some(e) = s.as_mut() else { return };
            let len = e.buf.len();
            for ev in &events {
                match ev {
                    Event::Text(t) => {
                        let t: String = t.chars().filter(|c| !c.is_control()).collect();
                        if !t.is_empty() {
                            e.type_in(&t);
                            changed = true;
                        }
                    }
                    Event::Ime(egui::ImeEvent::Commit(t)) => {
                        e.type_in(t);
                        changed = true;
                    }
                    Event::Paste(t) => {
                        e.type_in(&t.replace("\r\n", "\n").replace('\r', "\n"));
                        changed = true;
                    }
                    Event::Copy | Event::Cut => {
                        if e.caret != e.anchor {
                            copy = Some(e.chosen_text());
                            if matches!(ev, Event::Cut) {
                                let (a, b) = e.range();
                                e.delete(a, b);
                                changed = true;
                            }
                        }
                    }
                    Event::Key { key, pressed: true, modifiers: m, .. } => {
                        let (a, b) = e.range();
                        let line = line_of(lines, e.caret).and_then(|i| lines.get(i));
                        let line_start = line.map(|l| l.from).unwrap_or(0);
                        let line_end = line.map(|l| l.from + l.len).unwrap_or(len);
                        match key {
                            Key::Enter if m.shift => {
                                e.type_in("\n");
                                changed = true;
                            }
                            Key::Enter => end = Some(End::Keep),
                            Key::Tab => end = Some(End::Tab),
                            Key::Escape => end = Some(End::Back),
                            Key::A if m.command => {
                                e.anchor = 0;
                                e.caret = e.buf.len();
                            }
                            Key::Backspace => {
                                if a != b {
                                    e.delete(a, b);
                                } else if a > 0 {
                                    let from = if m.alt { e.buf.word_step(a, false) } else if m.command { line_start.min(a - 1) } else { a - 1 };
                                    e.delete(from, a);
                                }
                                changed = true;
                            }
                            Key::Delete => {
                                if a != b {
                                    e.delete(a, b);
                                } else if a < e.buf.len() {
                                    let to = if m.alt { e.buf.word_step(a, true) } else { a + 1 };
                                    e.delete(a, to.max(a + 1));
                                }
                                changed = true;
                            }
                            Key::ArrowLeft => {
                                let to = if !m.shift && a != b {
                                    a
                                } else if m.alt {
                                    e.buf.word_step(e.caret, false)
                                } else if m.command {
                                    line_start
                                } else {
                                    e.caret.saturating_sub(1)
                                };
                                e.put_caret(to, m.shift);
                            }
                            Key::ArrowRight => {
                                let to = if !m.shift && a != b {
                                    b
                                } else if m.alt {
                                    e.buf.word_step(e.caret, true)
                                } else if m.command {
                                    line_end
                                } else {
                                    (e.caret + 1).min(e.buf.len())
                                };
                                e.put_caret(to, m.shift);
                            }
                            Key::Home => e.put_caret(line_start, m.shift),
                            Key::End => e.put_caret(line_end, m.shift),
                            Key::ArrowUp | Key::ArrowDown => {
                                let up = *key == Key::ArrowUp;
                                let to = match line_of(lines, e.caret) {
                                    Some(li) => {
                                        let l = &lines[li];
                                        let next = if up { li.checked_sub(1) } else { Some(li + 1).filter(|n| *n < lines.len()) };
                                        match next {
                                            Some(ni) => {
                                                // The same place across, on the line above or below.
                                                let mid = (l.top + l.bottom) / 2.0;
                                                let p = l.xf * Point::new(l.x(e.caret - l.from.min(e.caret)), mid);
                                                let n = &lines[ni];
                                                let q = n.xf.inverse() * p;
                                                let k = (0..=n.len).min_by(|x, y| (n.x(*x) - q.x).abs().total_cmp(&(n.x(*y) - q.x).abs())).unwrap_or(0);
                                                n.from + k
                                            }
                                            None if up => 0,
                                            None => e.buf.len(),
                                        }
                                    }
                                    None => e.caret,
                                };
                                e.put_caret(to, m.shift);
                            }
                            _ => {}
                        }
                    }
                    _ => {}
                }
                if end.is_some() {
                    break;
                }
            }
            e.moved_at = now;
        });
        if let Some(t) = copy {
            ctx.copy_text(t);
        }
        if changed {
            self.rich_store();
        }
        end
    }

    /// What was typed put in the document as it is typed (the diagram makes room, the chart sets
    /// it again).
    fn rich_store(&mut self) {
        let Some((target, text, rich)) = with(|s| s.as_ref().map(|e| (e.target, e.buf.text(), e.buf.rich()))) else { return };
        if let Target::Graph(..) = target {
            if let Some(ty) = self.graph.typing.as_mut() {
                ty.buffer = text.clone();
            }
        }
        if let Some(t) = self.tab_mut() {
            put(t, target, &text, rich);
        }
    }

    /// Once a frame, before the shortcuts read the keys (src/canvas.rs): the keys of the text
    /// being typed in, and how its typing ends. It ends by itself when what it is typed in is gone.
    pub(crate) fn rich_frame(&mut self, ctx: &egui::Context) {
        let Some(e) = state() else { return };
        let gone = match e.target {
            Target::Graph(did, _) => self.graph.typing.is_none() || self.diagram_of(did).is_none(),
            Target::Chart(cid, part) => self.chart_of(cid).is_none_or(|(c, _, _)| crate::chartplus::part_words(c, part).is_none()),
        };
        if gone {
            with(|s| *s = None);
            return;
        }
        // Written elsewhere meanwhile (a card's field): typing goes on in what it says now.
        if let Some((text, rich)) = self.rich_read(e.target).filter(|(text, _)| *text != e.buf.text()) {
            with(|s| {
                if let Some(e) = s.as_mut() {
                    e.buf = Buf::new(&text, &rich);
                    let n = e.buf.len();
                    e.caret = e.caret.min(n);
                    e.anchor = e.anchor.min(n);
                    e.pending = None;
                }
            });
        }
        let Some(e) = state() else { return };
        let lines = self.rich_lines(&e).map(|x| x.1).unwrap_or_default();
        let end = self.rich_keys(ctx, &lines);
        match (end, e.target) {
            (Some(End::Keep), Target::Graph(..)) => self.graph_commit(),
            (Some(End::Back), Target::Graph(..)) => self.graph_cancel(),
            (Some(End::Tab), Target::Graph(did, of)) => {
                self.graph_commit();
                if let TextOf::Node(n) = of {
                    self.graph.sel = Some((did, n));
                    self.graph_add(false);
                }
            }
            (Some(End::Keep | End::Tab), Target::Chart(..)) => self.rich_finish(true),
            (Some(End::Back), Target::Chart(..)) => self.rich_finish(false),
            (None, _) => {}
        }
        // The caret blinks.
        ctx.request_repaint_after(std::time::Duration::from_millis(300));
    }

    /// Ends typing the way a press elsewhere does: what was typed stays.
    fn rich_end_keep(&mut self) {
        match target() {
            Some(Target::Graph(..)) => self.graph_commit(),
            Some(Target::Chart(..)) => self.rich_finish(true),
            None => {}
        }
    }

    /// A press on the Lienzo (src/interact.rs) while typing: in the text it puts the caret there
    /// (⇧: chooses from the caret to there) and a drag chooses by sweeping; elsewhere typing ends
    /// and the press goes on. True when it was in the text.
    pub(crate) fn rich_press(&mut self, pos: Pos2, mods: egui::Modifiers) -> bool {
        let Some(e) = state() else { return false };
        let Some((page, lines)) = self.rich_lines(&e) else { return false };
        let p = self.to_page(page, pos);
        if !self.rich_inside(&e, &lines, p) {
            self.rich_end_keep();
            return false;
        }
        let i = hit(&lines, p).unwrap_or(e.caret);
        with(|s| {
            if let Some(e) = s.as_mut() {
                e.put_caret(i, mods.shift);
                e.sweep = true;
            }
        });
        true
    }

    /// The pointer dragged after a press in the text: what is chosen grows to it.
    pub(crate) fn rich_drag(&mut self, pos: Pos2) -> bool {
        let Some(e) = state().filter(|e| e.sweep) else { return false };
        let Some((page, lines)) = self.rich_lines(&e) else { return true };
        let p = self.to_page(page, pos);
        if let Some(i) = hit(&lines, p) {
            with(|s| {
                if let Some(e) = s.as_mut() {
                    e.caret = i;
                    e.pending = None;
                }
            });
        }
        true
    }

    /// The button let go after a press in the text.
    pub(crate) fn rich_release(&mut self) -> bool {
        with(|s| match s.as_mut() {
            Some(e) if e.sweep => {
                e.sweep = false;
                true
            }
            _ => false,
        })
    }

    /// A double click in the text being typed in: the word there chosen.
    pub(crate) fn rich_double(&mut self, pos: Pos2) -> bool {
        let Some(e) = state() else { return false };
        let Some((page, lines)) = self.rich_lines(&e) else { return false };
        let p = self.to_page(page, pos);
        if !self.rich_inside(&e, &lines, p) {
            return false;
        }
        let i = hit(&lines, p).unwrap_or(e.caret);
        with(|s| {
            if let Some(e) = s.as_mut() {
                let (a, b) = e.buf.word_at(i);
                e.anchor = a;
                e.caret = b;
                e.pending = None;
                e.sweep = false;
            }
        });
        true
    }

    /// What is chosen and the caret, over the text on the Lienzo (with a thin frame round the text
    /// being typed in).
    pub(crate) fn rich_paint(&self, painter: &egui::Painter, view: egui::Rect) {
        let Some(e) = state() else { return };
        let Some(tab) = self.tab() else { return };
        let Some((page, lines)) = self.rich_lines(&e) else { return };
        let to_screen = crate::canvas::xf_to_screen(tab, view, page);
        let (sel_c, _, _) = crate::app::overlay_colors(&self.pal);
        let scr = |l: &Line, p: Point| {
            let q = to_screen * l.xf * p;
            Pos2::new(q.x as f32, q.y as f32)
        };
        // The frame round the text.
        let mut frame: Option<egui::Rect> = None;
        for l in &lines {
            for p in [Point::new(l.x(0).min(l.x(l.len)), l.top), Point::new(l.x(0).max(l.x(l.len)), l.bottom)] {
                let q = scr(l, p);
                frame = Some(frame.map_or(egui::Rect::from_min_max(q, q), |f| f.union(egui::Rect::from_min_max(q, q))));
            }
        }
        if let Some(f) = frame {
            painter.rect_stroke(f.expand(5.0), 4.0, Stroke::new(1.0, sel_c.gamma_multiply(0.7)), egui::StrokeKind::Outside);
        }
        let (a, b) = e.range();
        if a < b {
            for l in &lines {
                let (s, en) = (a.max(l.from), b.min(l.from + l.len));
                // A line's break chosen shows past its end.
                let past = b > l.from + l.len && a <= l.from + l.len && e.buf.chars.get(l.from + l.len) == Some(&'\n');
                if s > en || (s == en && !past) {
                    continue;
                }
                let x0 = l.x(s - l.from);
                let mut x1 = l.x(en - l.from);
                if past {
                    x1 += (l.bottom - l.top).abs() * 0.3;
                }
                let quad = [Point::new(x0, l.top), Point::new(x1, l.top), Point::new(x1, l.bottom), Point::new(x0, l.bottom)].map(|p| scr(l, p));
                painter.add(egui::Shape::convex_polygon(quad.to_vec(), sel_c.gamma_multiply(0.32), Stroke::NONE));
            }
        }
        // The caret: steady for a moment after it moves, then blinking.
        let now = painter.ctx().input(|i| i.time);
        let since = (now - e.moved_at).max(0.0);
        let shown = a < b || since < 0.6 || (since * 1.6).fract() < 0.6;
        if shown && a == b {
            if let Some(l) = line_of(&lines, e.caret).and_then(|i| lines.get(i)) {
                let x = l.x(e.caret.saturating_sub(l.from));
                painter.line_segment([scr(l, Point::new(x, l.top)), scr(l, Point::new(x, l.bottom))], Stroke::new(1.6, sel_c));
            }
        }
    }

    /// The format of what is chosen (its first letter's), or of what is typed next at the caret:
    /// Carácter's and Párrafo's.
    fn rich_formats(&self, e: &Edit) -> Option<(crate::model::CharFmt, crate::model::ParaFmt)> {
        let (a, b) = e.range();
        // The letter whose format shows: the first chosen, else the one before the caret.
        let at = if a < b {
            a
        } else if a > 0 && e.buf.chars.get(a - 1) != Some(&'\n') {
            a - 1
        } else {
            a
        };
        let para = e.buf.para_of(at);
        let (ps, _) = e.buf.para_range(at);
        let k = at - ps;
        let (mut cf, pf) = match e.target {
            Target::Graph(did, of) => {
                let (d, _, _) = self.diagram_of(did)?;
                let paras = graph::paras_of(&self.fonts, d, of);
                let p = paras.get(para).or(paras.last())?;
                (p.fmt_at(k).clone(), p.fmt.clone())
            }
            Target::Chart(cid, part) => {
                let (c, _, _) = self.chart_of(cid)?;
                let base = c.char_fmt(Some(part));
                let own = e.buf.fmts.get(at).cloned().unwrap_or_default();
                (crate::richruns::char_on(&base, &own), c.para_fmt(Some(part)))
            }
        };
        if a == b {
            if let Some(p) = &e.pending {
                cf = crate::richruns::char_on(&cf, p);
            }
        }
        cf.place = None;
        Some((cf, pf))
    }

    /// Where the caret at letter `i` of the text being typed in is on the screen (its line's
    /// middle), for the checks.
    pub(crate) fn rich_caret_screen(&self, i: usize) -> Option<Pos2> {
        let e = state()?;
        let tab = self.tab()?;
        let (page, lines) = self.rich_lines(&e)?;
        let l = lines.get(line_of(&lines, i)?)?;
        let q = crate::canvas::xf_to_screen(tab, self.canvas_rect, page) * l.xf * Point::new(l.x(i.saturating_sub(l.from)), (l.top + l.bottom) / 2.0);
        Some(Pos2::new(q.x as f32, q.y as f32))
    }

    /// Carácter's (`chars`) or Párrafo's (`paras`) fields changed while typing: on what is chosen
    /// (with nothing chosen, on what is typed next; Párrafo on the paragraphs the caret is in).
    pub(crate) fn rich_format(&mut self, chars: Patch, paras: Patch) {
        let done = with(|s| {
            let e = s.as_mut()?;
            let (a, b) = e.range();
            if !chars.is_empty() {
                let (ps, pe) = e.buf.para_range(a);
                if a < b || ps == pe {
                    e.buf.format(a, b, &chars);
                } else {
                    e.pending.get_or_insert_with(Patch::new).extend(chars.clone());
                }
            }
            if !paras.is_empty() {
                e.buf.format_paras(a, b, &paras);
            }
            Some((e.target, e.buf.text(), e.buf.rich()))
        });
        let Some((target, text, rich)) = done else { return };
        self.live_edit(if paras.is_empty() { "Carácter" } else { "Párrafo" }, |t| put(t, target, &text, rich));
    }

    /// Carácter (or, `para`, Párrafo) while `target` is being typed in: what is chosen of it shows
    /// and changes. False when it isn't being typed in (the card acts on the whole text).
    pub(crate) fn rich_fields(&mut self, ui: &mut egui::Ui, target: Target, para: bool) -> bool {
        let Some(e) = state().filter(|e| e.target == target) else { return false };
        // A chart's lines are set one by one: Párrafo stays the piece's own.
        if para && matches!(target, Target::Chart(..)) {
            return false;
        }
        let Some((cf, pf)) = self.rich_formats(&e) else { return false };
        let unit = self.tab().map(|t| t.doc.units.text).unwrap_or(crate::model::Unit::Pt);
        if para {
            let mut v = pf.clone();
            crate::units::scope(unit, || ui.scope(|ui| self.para_fields(ui, &mut v)));
            if v != pf {
                self.rich_format(Patch::new(), crate::richruns::diff(&pf, &v));
            }
        } else {
            let mut v = cf.clone();
            // No preview of the families under the pointer: that shows on Draw's texts.
            let quiet = std::mem::replace(&mut self.no_font_preview, true);
            let picked = crate::units::scope(unit, || self.char_fields(ui, &mut v));
            self.no_font_preview = quiet;
            if let Some((fam, sty)) = picked {
                v.family = fam;
                v.style = sty;
            }
            if v != cf {
                self.rich_format(crate::richruns::diff(&cf, &v), Patch::new());
            }
        }
        true
    }
}
