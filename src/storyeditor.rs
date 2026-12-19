//! Texto ▸ Editor de historias (⌘Y in Form; Ctrl+Y on other systems): the story being typed in
//! (or the chosen text frame's), all of it — through every frame it flows into — in one window, in
//! the system's plain type at a size of its own, to write, correct and give styles quickly, as page
//! layout programs offer:
//! - on the left, each paragraph's style (a click there gives the paragraph another; «+» when it
//!   has changes of its own) and a depth ruler: how far down its frame each line sits on the
//!   Lienzo, in the document's unit;
//! - tables and other objects anchored in the text, notes, fields, index entries and breaks as
//!   markers in the text, and a red line where the text no longer fits its frames (overset);
//! - typing, deleting, choosing, copying and pasting as on the Lienzo, which follows at once (the
//!   caret is the same one), with undo;
//! - paragraph and character styles, bold, italic and underline from its bar (and their keys);
//! - the words not in the dictionary underlined (Revisión automática), with suggestions on a right
//!   click;
//! - the text ruler on top: the indents and tab stops of the paragraph(s) at the caret.

use crate::app::{App, DocTab, TextEdit};
use crate::compose::StoryLayout;
use crate::model::*;
use crate::textedit::{next_text, text_before};
use crate::theme::Tip;
use eframe::egui::{self, text::LayoutJob, Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, TextFormat, Vec2};
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

/// The editor between frames (one window, for the story it was opened on).
#[derive(Clone)]
struct Editor {
    open: bool,
    /// The document (its place among the open ones) and the story shown.
    doc: usize,
    story: u64,
    /// The type size the text shows at.
    size: f32,
    /// The last press was in its window: the keys go to its text.
    focused: bool,
    /// The caret and the other end of the selection, kept while the Lienzo types elsewhere.
    caret: (usize, usize),
    anchor: (usize, usize),
    /// ↑ and ↓ keep the column they started from, while the caret stays where they left it.
    goal: Option<(f32, (usize, usize))>,
    /// The lines last drawn (the text's own coordinates), for the keys and the pointer.
    lines: Vec<ELine>,
    /// The text area's height, its text's top left on screen and the window's rectangle.
    view_h: f32,
    origin: Pos2,
    win: Rect,
    /// The caret last drawn: when it moves (typing, keys), it's brought into view.
    seen: Option<(usize, usize)>,
    /// Text being chosen by dragging in the editor.
    drag: bool,
    ruler: crate::tabruler::RulerState,
    /// The ruler's strip on screen and its screen points to the point (for the checks).
    ruler_strip: Option<Rect>,
    ruler_scale: f32,
    /// The word under the last right click: its paragraph, characters, itself and suggestions.
    spell: Option<(usize, (usize, usize), String, Vec<String>)>,
    /// The story's words and characters, with the document's revision they were counted at.
    counts: (u64, usize, usize),
}

impl Default for Editor {
    fn default() -> Self {
        Editor {
            open: false,
            doc: 0,
            story: 0,
            size: 15.0,
            focused: false,
            caret: (0, 0),
            anchor: (0, 0),
            goal: None,
            lines: vec![],
            view_h: 300.0,
            origin: Pos2::ZERO,
            win: Rect::NOTHING,
            seen: None,
            drag: false,
            ruler: Default::default(),
            ruler_strip: None,
            ruler_scale: 1.0,
            spell: None,
            counts: (u64::MAX, 0, 0),
        }
    }
}

/// A line of the editor: a paragraph's characters start..end (`end` is where the next line
/// starts unless the line ends with a break or is its paragraph's last), its top and bottom and
/// the caret's place before each character (x from the text column's left), or an object's row.
#[derive(Clone, Debug, Default)]
struct ELine {
    para: usize,
    start: usize,
    end: usize,
    top: f32,
    bottom: f32,
    xs: Vec<f32>,
    hard: bool,
    last: bool,
    object: bool,
}

thread_local! {
    static ED: RefCell<Editor> = RefCell::new(Editor::default());
}

fn with<R>(f: impl FnOnce(&mut Editor) -> R) -> R {
    ED.with(|e| f(&mut e.borrow_mut()))
}

/// The editor is open and has the keys (the Lienzo's tab ruler steps aside).
pub(crate) fn has_keys() -> bool {
    with(|e| e.open && e.focused)
}

pub(crate) fn is_open() -> bool {
    with(|e| e.open)
}

/// The menu command can be used: the editor is open, or a text is typed in or chosen.
pub(crate) fn available(app: &App) -> bool {
    is_open() || app.tab().is_some_and(|t| t.text.is_some() || t.selected().iter().any(|n| matches!(n.kind, Kind::Text(_))))
}

/// A place in a story kept inside it (paragraph and character).
fn clamp(s: &Story, at: (usize, usize)) -> (usize, usize) {
    if s.paras.is_empty() {
        return (0, 0);
    }
    let p = at.0.min(s.paras.len() - 1);
    (p, at.1.min(s.paras[p].len()))
}

/// The frame a place of the story is set in (the story's last frame for text that doesn't fit).
fn frame_of(tab: &DocTab, story: u64, at: (usize, usize)) -> u64 {
    tab.layouts.get(&story).and_then(|l| l.caret(at.0, at.1)).map(|c| c.0).or_else(|| tab.doc.story(story).and_then(|s| s.frames.last().copied())).unwrap_or(0)
}

/// The keys go to the editor's story: the caret (and selection) it keeps becomes the one being
/// typed with, on the Lienzo too.
fn take_keys(app: &mut App) {
    use crate::tools::Tool;
    let (story, caret, anchor) = with(|e| (e.story, e.caret, e.anchor));
    let Some(tab) = app.tab() else { return };
    if tab.text.as_ref().is_some_and(|te| te.story == story) {
        return;
    }
    // Typing goes on with the text tool on the Lienzo too (any other tool ends it).
    let artistic = tab.doc.story(story).and_then(|s| s.frames.first()).and_then(|f| tab.doc.get(*f)).is_some_and(|n| matches!(&n.kind, Kind::Text(t) if t.kind == TextKind::Artistic));
    if !matches!(app.tool(), Tool::ArtText | Tool::FrameText) {
        app.set_tool(if artistic { Tool::ArtText } else { Tool::FrameText });
    }
    let Some(tab) = app.tab_mut() else { return };
    let Some(s) = tab.doc.story(story) else { return };
    let caret = crate::textedit::settle(s, clamp(s, caret));
    let anchor = clamp(s, anchor);
    let node = frame_of(tab, story, caret);
    tab.text = Some(TextEdit { node, story, caret, anchor });
    tab.typing_snap = false;
}

/// Opens the editor on the story being typed in (at its caret) or the chosen frame's (at its
/// start); closes it when it's open.
pub(crate) fn toggle(app: &mut App, ctx: &egui::Context) {
    let now = ctx.input(|i| i.time);
    if is_open() {
        close(app);
        return;
    }
    let Some(tab) = app.tab() else { return };
    let found = match &tab.text {
        Some(te) => Some((te.story, te.caret, te.anchor)),
        None => tab.selected().iter().find_map(|n| if let Kind::Text(t) = &n.kind { Some((t.story, (0, 0), (0, 0))) } else { None }),
    };
    let Some((story, caret, anchor)) = found else {
        app.notify("Elige un marco de texto (o escribe en uno) para abrir su historia en el Editor de historias.", now);
        return;
    };
    let Some(s) = tab.doc.story(story) else { return };
    let caret = crate::textedit::settle(s, clamp(s, caret));
    let anchor = clamp(s, anchor);
    let doc = app.active;
    with(|e| {
        e.open = true;
        e.doc = doc;
        e.story = story;
        e.caret = caret;
        e.anchor = anchor;
        e.focused = true;
        e.goal = None;
        e.drag = false;
        e.seen = None;
        e.spell = None;
        e.lines.clear();
    });
    take_keys(app);
}

/// Closes the editor: typing goes on on the Lienzo at the same caret, on its Lienzo.
fn close(app: &mut App) {
    let story = with(|e| {
        e.open = false;
        e.focused = false;
        e.drag = false;
        e.story
    });
    let Some(tab) = app.tab_mut() else { return };
    if let Some(te) = tab.text.clone().filter(|te| te.story == story) {
        let node = frame_of(tab, story, te.caret);
        if let Some(t) = tab.text.as_mut() {
            t.node = node;
        }
        if let Some(p) = tab.page_of(node) {
            if p != tab.page {
                tab.page = p;
                tab.need_fit = true;
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// What the text shows

/// What a marker in the text is.
#[derive(Clone, Copy, PartialEq, Debug)]
enum MarkKind {
    Note,
    Field,
    Index,
    Break,
    Tab,
}

/// A paragraph as the editor shows it: the text to lay out, where each of its characters starts
/// in it (one more at the end), and its markers (shown characters d0..d1).
struct Shown {
    job: LayoutJob,
    starts: Vec<usize>,
    marks: Vec<(usize, usize, MarkKind)>,
}

/// How a character of the text shows: what's written for it, its marker (if any), and whether
/// it's written faint.
fn shown_char(c: char, notes: &HashMap<u32, String>, hidden: bool) -> (String, Option<MarkKind>, bool) {
    use crate::compose::{COLUMN_BREAK, FRAME_BREAK};
    if let Some(id) = note_of(c) {
        return (format!("\u{00A0}{}\u{00A0}", notes.get(&id).cloned().unwrap_or_else(|| "*".into())), Some(MarkKind::Note), false);
    }
    if index_of(c).is_some() {
        return ("\u{00A0}índice\u{00A0}".into(), Some(MarkKind::Index), false);
    }
    let s = c.to_string();
    if s == COLUMN_BREAK {
        return ("\u{00A0}Salto\u{00A0}de\u{00A0}columna\u{00A0}\n".into(), Some(MarkKind::Break), false);
    }
    if s == FRAME_BREAK {
        return ("\u{00A0}Salto\u{00A0}de\u{00A0}marco\u{00A0}\n".into(), Some(MarkKind::Break), false);
    }
    match c {
        FIELD_PAGE => ("\u{00A0}nº\u{00A0}de\u{00A0}Lienzo\u{00A0}".into(), Some(MarkKind::Field), false),
        FIELD_PAGES => ("\u{00A0}nº\u{00A0}de\u{00A0}Lienzos\u{00A0}".into(), Some(MarkKind::Field), false),
        FIELD_DATE => ("\u{00A0}fecha\u{00A0}".into(), Some(MarkKind::Field), false),
        FIELD_TITLE => ("\u{00A0}título\u{00A0}".into(), Some(MarkKind::Field), false),
        FIELD_SECTION => ("\u{00A0}sección\u{00A0}".into(), Some(MarkKind::Field), false),
        '\u{2028}' => ("↵\n".into(), None, true),
        '\t' => ("\t".into(), Some(MarkKind::Tab), false),
        '\u{00AD}' => ("-".into(), None, true),
        '\u{200B}' => ("·".into(), None, true),
        '\n' | '\r' => (" ".into(), None, true),
        ' ' if hidden => ("·".into(), None, true),
        '\u{00A0}' if hidden => ("°".into(), None, true),
        c if c.is_control() || ('\u{E000}'..='\u{F8FF}').contains(&c) || (c as u32) >= 0xF0000 => ("◆".into(), None, true),
        c => (c.to_string(), None, false),
    }
}

/// A paragraph laid out for the editor, `width` wide, at type size `size`.
fn shown_para(p: &Para, size: f32, width: f32, pal: &crate::theme::Pal, notes: &HashMap<u32, String>, hidden: bool) -> Shown {
    let lh = (size * 1.5).round();
    let fmt_for = |f: &CharFmt, muted: bool| -> TextFormat {
        let lower = f.style.to_lowercase();
        let bold = ["bold", "black", "heavy", "semibold", "demi"].iter().any(|w| lower.contains(w));
        let italic = lower.contains("italic") || lower.contains("oblique") || f.skew.abs() > 0.5;
        let fsize = if f.position != 0 { (size * 0.72).max(8.0) } else { size };
        TextFormat {
            font_id: if bold { crate::theme::semibold(fsize) } else { FontId::proportional(fsize) },
            line_height: Some(lh),
            color: if muted { pal.faint } else { pal.ink },
            italics: italic && !muted,
            underline: if f.underline && !muted { Stroke::new(1.0, pal.ink) } else { Stroke::NONE },
            strikethrough: if f.strike && !muted { Stroke::new(1.0, pal.ink) } else { Stroke::NONE },
            ..Default::default()
        }
    };
    let pill = |k: MarkKind| TextFormat {
        font_id: FontId::proportional((size * 0.74).max(9.0).round()),
        line_height: Some(lh),
        color: match k {
            MarkKind::Note => pal.accent,
            MarkKind::Field => Color32::from_rgb(0x8A, 0x4B, 0xD6),
            _ => pal.muted,
        },
        ..Default::default()
    };
    let mut job = LayoutJob::default();
    job.wrap.max_width = width;
    let chars: Vec<char> = p.text.chars().collect();
    let mut starts = Vec::with_capacity(chars.len() + 1);
    let mut marks = vec![];
    let mut d = 0usize;
    // Characters in one format go in one piece.
    let mut piece = String::new();
    let mut piece_fmt: Option<TextFormat> = None;
    let mut ri = 0usize;
    let mut run_end = p.runs.first().map(|r| r.len).unwrap_or(0);
    for (i, &c) in chars.iter().enumerate() {
        while i >= run_end && ri + 1 < p.runs.len() {
            ri += 1;
            run_end += p.runs[ri].len;
        }
        let f = &p.runs[ri.min(p.runs.len().saturating_sub(1))].fmt;
        starts.push(d);
        let (text, mark, muted) = shown_char(c, notes, hidden);
        let tf = match mark {
            Some(MarkKind::Tab) | None => fmt_for(f, muted),
            Some(k) => pill(k),
        };
        let n = text.chars().count();
        if let Some(k) = mark {
            marks.push((d, d + n - usize::from(text.ends_with('\n')), k));
        }
        if piece_fmt.as_ref() != Some(&tf) {
            if let Some(pf) = piece_fmt.take() {
                job.append(&std::mem::take(&mut piece), 0.0, pf);
            }
            piece_fmt = Some(tf);
        }
        piece.push_str(&text);
        d += n;
    }
    starts.push(d);
    match piece_fmt {
        Some(pf) => job.append(&piece, 0.0, pf),
        None => job.append("", 0.0, fmt_for(p.runs.first().map(|r| &r.fmt).unwrap_or(&CharFmt::default()), false)),
    }
    Shown { job, starts, marks }
}

/// Where the text no longer fits its frames: the first place of the story that wasn't set in
/// them (none when it all fits).
pub(crate) fn overset_start(doc: &Document, s: &Story, l: &StoryLayout) -> Option<(usize, usize)> {
    if !l.overset {
        return None;
    }
    let mut done: Option<usize> = None;
    let mut part: Option<(usize, usize)> = None;
    for f in &l.frames {
        for ln in &f.lines {
            let len = s.paras.get(ln.para).map(|p| p.len()).unwrap_or(0);
            if ln.end >= len {
                done = done.max(Some(ln.para));
            } else {
                part = part.max(Some((ln.para, ln.end)));
            }
        }
        for (aid, _, _, end) in &f.anchors {
            let Some(pi) = s.paras.iter().position(|p| p.anchor == Some(*aid)) else { continue };
            let rows = match doc.get(*aid).map(|n| &n.kind) {
                Some(Kind::Shape(ShapeData { geom: Geom::Table(t), .. })) => t.rows,
                _ => 1,
            };
            if *end >= rows {
                done = done.max(Some(pi));
            } else {
                part = part.max(Some((pi, 0)));
            }
        }
    }
    let at = match (part, done) {
        (Some(p), Some(d)) if p.0 > d => p,
        (Some(p), None) => p,
        (_, Some(d)) => (d + 1, 0),
        (None, None) => (0, 0),
    };
    (at.0 < s.paras.len()).then_some(at)
}

/// Each paragraph's lines on the Lienzo: the frame (its place among the story's), the characters,
/// and their top and bottom in the frame.
type DepthMap = HashMap<usize, Vec<(usize, usize, usize, f32, f32)>>;

fn depth_map(doc: &Document, s: &Story, l: &StoryLayout) -> DepthMap {
    let mut m: DepthMap = HashMap::new();
    for (fi, f) in l.frames.iter().enumerate() {
        for ln in &f.lines {
            m.entry(ln.para).or_default().push((fi, ln.start, ln.end, ln.top as f32, ln.bottom as f32));
        }
        for (aid, at, _, _) in &f.anchors {
            if let Some(pi) = s.paras.iter().position(|p| p.anchor == Some(*aid)) {
                let h = doc.get(*aid).and_then(|n| n.page_bounds()).map(|b| b.height()).unwrap_or(20.0);
                m.entry(pi).or_default().push((fi, 0, 0, at.y as f32, (at.y + h) as f32));
            }
        }
    }
    m
}

/// The frame and the top and bottom of the Lienzo's line holding character `ch` of `para`.
fn depth_at(m: &DepthMap, para: usize, ch: usize) -> Option<(usize, f32, f32)> {
    let v = m.get(&para)?;
    v.iter()
        .find(|(_, a, b, _, _)| ch >= *a && (ch < *b || (ch == *b && *a == *b)))
        .or_else(|| v.iter().rev().find(|(_, a, _, _, _)| ch >= *a))
        .or(v.first())
        .map(|(f, _, _, t, b)| (*f, *t, *b))
}

// ---------------------------------------------------------------------------------------------
// Lines, carets and the pointer

/// The line a caret is on.
fn line_of(lines: &[ELine], at: (usize, usize)) -> Option<usize> {
    let mut best = None;
    for (i, l) in lines.iter().enumerate() {
        if l.para != at.0 {
            if best.is_some() {
                break;
            }
            continue;
        }
        if l.object {
            return Some(i);
        }
        if at.1 >= l.start && (at.1 < l.end || (at.1 == l.end && (l.hard || l.last))) {
            return Some(i);
        }
        best = Some(i);
    }
    best
}

fn x_of(l: &ELine, ch: usize) -> f32 {
    l.xs.get(ch.saturating_sub(l.start)).copied().or(l.xs.last().copied()).unwrap_or(0.0)
}

/// The caret nearest to `x` on a line.
fn at_x(l: &ELine, x: f32) -> (usize, usize) {
    if l.object {
        return (l.para, 0);
    }
    let mut best = (0usize, f32::MAX);
    for (i, &cx) in l.xs.iter().enumerate() {
        let d = (cx - x).abs();
        if d < best.1 {
            best = (i, d);
        }
    }
    let mut ch = l.start + best.0;
    // The end of a line that wraps is the next one's start: the caret stays on this one.
    if ch == l.end && !l.hard && !l.last && ch > l.start {
        ch -= 1;
    }
    (l.para, ch)
}

/// The caret at a point of the text (its own coordinates); an object's row gives the place after
/// it.
fn hit(lines: &[ELine], s: &Story, p: Pos2) -> Option<(usize, usize)> {
    let i = lines.iter().position(|l| p.y < l.bottom).unwrap_or(lines.len().checked_sub(1)?);
    let l = &lines[i];
    if l.object {
        return next_text(s, l.para + 1).or_else(|| text_before(s, l.para));
    }
    Some(at_x(l, p.x))
}

/// ↑ ↓ (⌥: by paragraphs), page up and down, start and end of line, in the editor's own lines.
fn move_caret(app: &mut App, key: egui::Key, alt: bool, shift: bool) {
    use egui::Key;
    let (lines, view_h, goal) = with(|e| (std::mem::take(&mut e.lines), e.view_h, e.goal));
    let mut new_goal = None;
    if let Some(tab) = app.tab_mut() {
        if let Some(te) = tab.text.clone() {
            if let Some(s) = tab.doc.story(te.story) {
                let cur = te.caret;
                let moved = line_of(&lines, cur).map(|li| {
                    let x = match goal {
                        Some((x, at)) if at == cur => x,
                        _ => x_of(&lines[li], cur.1),
                    };
                    let pick = |j: usize| at_x(&lines[j], x);
                    let len = |p: usize| s.paras.get(p).map(|q| q.len()).unwrap_or(0);
                    let vertical = matches!(key, Key::ArrowUp | Key::ArrowDown | Key::PageUp | Key::PageDown) && !alt;
                    let to = match key {
                        Key::ArrowUp if alt => {
                            if cur.1 > 0 {
                                (cur.0, 0)
                            } else {
                                text_before(s, cur.0).map(|(p, _)| (p, 0)).unwrap_or(cur)
                            }
                        }
                        Key::ArrowDown if alt => {
                            if cur.1 < len(cur.0) {
                                (cur.0, len(cur.0))
                            } else {
                                next_text(s, cur.0 + 1).map(|(p, _)| (p, len(p))).unwrap_or(cur)
                            }
                        }
                        Key::ArrowUp => (0..li).rev().find(|&j| !lines[j].object).map(pick).unwrap_or((lines[li].para, lines[li].start)),
                        Key::ArrowDown => (li + 1..lines.len()).find(|&j| !lines[j].object).map(pick).unwrap_or((cur.0, len(cur.0))),
                        Key::PageUp => {
                            let target = lines[li].top - view_h * 0.9;
                            lines.iter().position(|l| !l.object && l.bottom > target).map(pick).unwrap_or(cur)
                        }
                        Key::PageDown => {
                            let target = lines[li].top + view_h * 0.9;
                            lines.iter().rposition(|l| !l.object && l.top <= target).map(pick).unwrap_or(cur)
                        }
                        Key::Home => (lines[li].para, lines[li].start),
                        Key::End => {
                            let l = &lines[li];
                            let e = if !l.hard && !l.last && l.end > l.start { l.end - 1 } else { l.end };
                            (l.para, e)
                        }
                        _ => cur,
                    };
                    (to, vertical.then_some(x))
                });
                if let Some((to, x)) = moved {
                    let to = crate::textedit::settle(s, to);
                    new_goal = x.map(|x| (x, to));
                    let node = frame_of(tab, te.story, to);
                    if let Some(e) = tab.text.as_mut() {
                        e.caret = to;
                        if !shift {
                            e.anchor = to;
                        }
                        e.node = node;
                    }
                    tab.typing_snap = false;
                }
            }
        }
    }
    with(|e| {
        e.lines = lines;
        e.goal = new_goal;
    });
}

/// Every frame, before the keys reach the text: the checks' steps, and, while the editor has the
/// keys, the caret back in its story (after an undo, or Esc) and the keys that move it by its own
/// lines (↑ ↓, ⌥↑ ⌥↓, page up and down, start and end of line).
pub(crate) fn before_keys(app: &mut App, ctx: &egui::Context) {
    tests(app, ctx);
    let (open, focused, story, doc) = with(|e| (e.open, e.focused, e.story, e.doc));
    if !open {
        return;
    }
    if app.active != doc || app.tab().and_then(|t| t.doc.story(story)).is_none() {
        with(|e| {
            e.open = false;
            e.focused = false;
        });
        return;
    }
    if !focused || app.dialog.is_some() || ctx.egui_wants_keyboard_input() {
        return;
    }
    take_keys(app);
    use egui::Key;
    let mut moves: Vec<(Key, egui::Modifiers)> = vec![];
    let mut esc = false;
    // Esc hands the keys back to the Lienzo, where the text goes on being typed (a list open in
    // the window takes it first).
    let popup = egui::Popup::is_any_open(ctx);
    ctx.input_mut(|i| {
        i.events.retain(|e| match e {
            egui::Event::Key { key, pressed, modifiers, .. } if matches!(key, Key::ArrowUp | Key::ArrowDown | Key::PageUp | Key::PageDown | Key::Home | Key::End) && !modifiers.command && !modifiers.ctrl => {
                if *pressed {
                    moves.push((*key, *modifiers));
                }
                false
            }
            egui::Event::Key { key: Key::Escape, pressed, .. } if !popup => {
                esc |= *pressed;
                false
            }
            _ => true,
        });
    });
    for (key, m) in moves {
        move_caret(app, key, m.alt, m.shift);
    }
    if esc {
        with(|e| {
            e.focused = false;
            e.drag = false;
        });
    }
}

// ---------------------------------------------------------------------------------------------
// The window

/// What the window was asked for, done once it's drawn.
enum Do {
    Close,
    TakeKeys,
    Caret((usize, usize), (usize, usize)),
    SelectWord,
    SelectPara(usize),
    ParaStyle(String),
    ParaStyleAt(usize, String),
    CharStyle(Option<String>),
    Bold,
    Italic,
    Underline,
    Size(f32),
    Spell,
    Suggest(usize, (usize, usize), String),
    IgnoreWord(String),
    AddWord(String),
    EditNote((usize, usize)),
    ChooseObject(u64),
    Clip(egui::Event),
}

/// What the window shows this frame (read from the document once).
struct View<'a> {
    pal: crate::theme::Pal,
    tab: &'a DocTab,
    story: &'a Story,
    sid: u64,
    layout: Option<&'a StoryLayout>,
    notes: HashMap<u32, String>,
    overset: Option<(usize, usize)>,
    depth: DepthMap,
    spell_on: bool,
    hidden: bool,
    /// The document's unit (points in one).
    k: f32,
    unit: Unit,
    now: f64,
    /// The Lienzo's caret is in this story.
    has_caret: bool,
}

/// The columns on the text's left: the styles' and the depth ruler's, and the gap before the text.
const STYLE_W: f32 = 128.0;
const DEPTH_W: f32 = 46.0;
const TEXT_X: f32 = STYLE_W + DEPTH_W + 10.0;

/// A paragraph's place in the editor.
struct Block {
    pi: usize,
    y: f32,
    h: f32,
    /// Where the paragraph starts on the Lienzo (another column, frame or Lienzo), shown above it.
    start: Option<&'static str>,
    shown: Option<(Arc<egui::Galley>, Shown)>,
    /// An object anchored in the text: its marker's words and pop-up help.
    object: Option<(String, String)>,
}

/// Each shown character's place: its row and its left and right edges, and each row's top,
/// bottom and baseline (the galley's coordinates). A row's ending break has a place too.
fn glyph_places(g: &egui::Galley) -> (Vec<(usize, f32, f32)>, Vec<(f32, f32, f32)>) {
    let mut out = vec![];
    let mut rows = vec![];
    for (ri, row) in g.rows.iter().enumerate() {
        let baseline = row.glyphs.first().map(|gl| gl.pos.y).unwrap_or(row.size.y * 0.75);
        rows.push((row.pos.y, row.pos.y + row.size.y, row.pos.y + baseline));
        for gl in row.glyphs.iter() {
            out.push((ri, row.pos.x + gl.pos.x, row.pos.x + gl.pos.x + gl.advance_width));
        }
        if row.ends_with_newline {
            let x = out.last().filter(|o| o.0 == ri).map(|o| o.2).unwrap_or(row.pos.x);
            out.push((ri, x, x));
        }
    }
    (out, rows)
}

/// The window's title, with the close button where macOS has it.
fn title_bar(ui: &mut egui::Ui, v: &View, acts: &mut Vec<Do>) {
    let pal = v.pal;
    let (bar, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 24.0), Sense::hover());
    let close_r = Rect::from_center_size(Pos2::new(bar.left() + 8.0, bar.center().y), Vec2::splat(14.0));
    let cr = ui.interact(close_r, egui::Id::unique("story-editor-close"), Sense::click());
    ui.painter().circle_filled(close_r.center(), 6.0, Color32::from_rgb(0xFF, 0x5F, 0x57));
    if cr.hovered() {
        let c = close_r.center();
        let ink = Color32::from_rgb(0x4D, 0x00, 0x00);
        ui.painter().line_segment([c + Vec2::new(-2.6, -2.6), c + Vec2::new(2.6, 2.6)], Stroke::new(1.3, ink));
        ui.painter().line_segment([c + Vec2::new(2.6, -2.6), c + Vec2::new(-2.6, 2.6)], Stroke::new(1.3, ink));
    }
    if cr.tip(crate::keys::os("Cerrar el Editor de historias (⌘Y)")).clicked() {
        acts.push(Do::Close);
    }
    let name = v.story.frames.first().and_then(|f| v.tab.doc.get(*f)).map(|n| n.name.clone()).unwrap_or_default();
    let title = if name.trim().is_empty() { truncate(v.story.plain_text().trim(), 36) } else { name };
    let mut job = LayoutJob::default();
    job.append("Editor de historias", 0.0, TextFormat { font_id: crate::theme::semibold(13.0), color: pal.ink, ..Default::default() });
    if !title.is_empty() {
        job.append(&format!("  ·  {title}"), 0.0, TextFormat { font_id: FontId::proportional(13.0), color: pal.muted, ..Default::default() });
    }
    let g = ui.painter().layout_job(job);
    ui.painter().galley(Pos2::new(bar.center().x - g.size().x / 2.0, bar.center().y - g.size().y / 2.0), g, pal.ink);
}

/// The bar: paragraph and character styles, bold, italic and underline, the editor's type size,
/// and spelling.
fn tool_bar(ui: &mut egui::Ui, v: &View, st: &Editor, cur_pstyle: &str, cur_cf: &CharFmt, acts: &mut Vec<Do>) {
    let pal = v.pal;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let pstyles: Vec<String> = v.tab.doc.para_styles.iter().map(|s| s.name.clone()).collect();
        crate::theme::combo(("story-editor-pstyle", v.sid))
            .width(170.0)
            .selected_text(if cur_pstyle.is_empty() { "[Párrafo básico]" } else { cur_pstyle })
            .show_ui(ui, |ui| {
                for n in &pstyles {
                    if ui.selectable_label(n == cur_pstyle, n).clicked() {
                        acts.push(Do::ParaStyle(n.clone()));
                    }
                }
            })
            .response
            .tip("Estilo de párrafo");
        let cstyles: Vec<String> = v.tab.doc.char_styles.iter().map(|s| s.name.clone()).collect();
        let cur_c = cur_cf.char_style.clone();
        crate::theme::combo(("story-editor-cstyle", v.sid))
            .width(140.0)
            .selected_text(cur_c.clone().unwrap_or_else(|| "[Ninguno]".into()))
            .show_ui(ui, |ui| {
                if ui.selectable_label(cur_c.is_none(), "[Ninguno]").clicked() {
                    acts.push(Do::CharStyle(None));
                }
                for n in &cstyles {
                    if ui.selectable_label(cur_c.as_deref() == Some(n.as_str()), n).clicked() {
                        acts.push(Do::CharStyle(Some(n.clone())));
                    }
                }
            })
            .response
            .tip("Estilo de carácter");
        crate::panels::sep(ui, &pal);
        let lower = cur_cf.style.to_lowercase();
        if crate::theme::icon_button(ui, &pal, "bold", 24.0, lower.contains("bold"), &crate::keys::os("Negrita (⌘B)")).clicked() {
            acts.push(Do::Bold);
        }
        if crate::theme::icon_button(ui, &pal, "italic", 24.0, lower.contains("italic"), &crate::keys::os("Cursiva (⌘I)")).clicked() {
            acts.push(Do::Italic);
        }
        if crate::theme::icon_button(ui, &pal, "underline", 24.0, cur_cf.underline, &crate::keys::os("Subrayado (⌘U)")).clicked() {
            acts.push(Do::Underline);
        }
        crate::panels::sep(ui, &pal);
        if crate::theme::icon_button(ui, &pal, "minus", 22.0, false, "Letra más pequeña en el editor").clicked() {
            acts.push(Do::Size((st.size - 1.0).max(10.0)));
        }
        ui.label(egui::RichText::new(format!("{:.0} pt", st.size)).size(12.0).color(pal.muted)).tip("El tamaño de la letra en el editor (el texto del Lienzo no cambia)");
        if crate::theme::icon_button(ui, &pal, "plus", 22.0, false, "Letra más grande en el editor").clicked() {
            acts.push(Do::Size((st.size + 1.0).min(32.0)));
        }
        crate::panels::sep(ui, &pal);
        let mut sp = v.spell_on;
        if crate::theme::checkbox(ui, &mut sp, "Ortografía").tip("Subraya las palabras que no están en el diccionario (Revisión automática); clic derecho en una para corregirla").changed() {
            acts.push(Do::Spell);
        }
    });
}

/// The text ruler over the text: the indents and tab stops of the paragraph(s) at the caret, as
/// wide as the text, for the column the caret's paragraph is set in on the Lienzo. Returns the
/// paragraph's format and what the ruler was asked for.
fn ruler_row(ui: &mut egui::Ui, v: &View, st: &mut Editor, text_w: f32) -> Option<(ParaFmt, crate::tabruler::RulerOut)> {
    let pal = v.pal;
    let at = crate::textedit::settle(v.story, st.caret);
    let pf = v.story.paras.get(at.0).map(|p| p.fmt.clone()).unwrap_or_default();
    let frame = v.layout.and_then(|l| l.caret(at.0, at.1)).map(|c| (c.0, c.1)).or_else(|| v.story.frames.last().map(|f| (*f, 0.0)));
    let col = frame.and_then(|(fid, x)| match v.tab.doc.get(fid).map(|n| &n.kind) {
        Some(Kind::Text(td)) => {
            let cols = crate::compose::frame_columns(td);
            cols.iter().find(|c| x >= c.0 - 0.5 && x <= c.1 + 0.5).or(cols.first()).map(|c| (c.0, c.1))
        }
        _ => None,
    })?;
    let colw = (col.1 - col.0).max(1.0) as f32;
    let mut out = None;
    ui.horizontal(|ui| {
        ui.add_space(TEXT_X - 6.0);
        ui.vertical(|ui| {
            ui.set_width(text_w);
            let o = crate::tabruler::ruler_body(ui, &pal, &mut st.ruler, &pf, col, text_w, text_w / colw, v.unit, v.k, v.sid);
            st.ruler_strip = o.strip;
            st.ruler_scale = text_w / colw;
            if let Some((at, text)) = o.badge.clone() {
                let painter = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("story-editor-badge")));
                crate::tabruler::paint_badge(&painter, &pal, Pos2::new(at.x, at.y + 4.0), text);
            }
            if let Some((q, kind)) = o.floating {
                crate::tabruler::paint_carried(ui.ctx(), &pal, egui::Id::unique("story-editor-ruler"), q, kind);
            }
            out = Some((pf.clone(), o));
        });
    });
    out
}

/// The status line: where the caret is, how much text there is, and how much doesn't fit.
fn status_line(ui: &mut egui::Ui, v: &View, st: &Editor) {
    let pal = v.pal;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 14.0;
        let at = st.caret;
        ui.label(egui::RichText::new(format!("Párrafo {} de {}", at.0 + 1, v.story.paras.len())).size(11.0).color(pal.muted));
        if let Some((fid, _, _, _)) = v.layout.and_then(|l| l.caret(at.0, at.1)) {
            let fi = v.story.frames.iter().position(|f| *f == fid).unwrap_or(0);
            let page = v.tab.doc.find(fid).filter(|p| !p.master).map(|p| crate::formpages::label(&v.tab.doc, p.page));
            let txt = match page {
                Some(n) => format!("Marco {} de {} · Lienzo {}", fi + 1, v.story.frames.len(), n),
                None => format!("Marco {} de {}", fi + 1, v.story.frames.len()),
            };
            ui.label(egui::RichText::new(txt).size(11.0).color(pal.muted));
        }
        ui.label(egui::RichText::new(format!("{} palabras · {} caracteres", st.counts.1, st.counts.2)).size(11.0).color(pal.muted));
        if let Some(o) = v.overset {
            let mut rest = String::new();
            for (pi, p) in v.story.paras.iter().enumerate().skip(o.0) {
                let from = if pi == o.0 { o.1 } else { 0 };
                rest.extend(p.text.chars().skip(from));
                rest.push('\n');
            }
            let words = crate::spell::count(&rest).words;
            ui.label(egui::RichText::new(format!("Desbordado: {words} palabras")).size(11.0).color(Color32::from_rgb(0xE5, 0x3E, 0x3E))).tip("El texto que no cabe en los marcos de la historia: amplía un marco o enlaza otro");
        }
    });
}

/// Every paragraph laid out for the editor, `text_w` wide, from the top of its text (egui keeps
/// each layout while the paragraph stays the same): the blocks, their lines, and the height of it
/// all.
fn layout_blocks(ui: &egui::Ui, v: &View, size: f32, text_w: f32) -> (Vec<Block>, Vec<ELine>, f32) {
    let lh = (size * 1.5).round();
    let para_gap = (size * 0.45).round();
    let mut blocks: Vec<Block> = vec![];
    let mut lines: Vec<ELine> = vec![];
    let mut y = 10.0f32;
    for (pi, p) in v.story.paras.iter().enumerate() {
        let start = match p.fmt.start {
            ParaStart::NextColumn => Some("Empieza en la columna siguiente"),
            ParaStart::NextFrame => Some("Empieza en el marco siguiente"),
            ParaStart::NextPage => Some("Empieza en el Lienzo siguiente"),
            ParaStart::OddPage => Some("Empieza en el Lienzo impar siguiente"),
            ParaStart::EvenPage => Some("Empieza en el Lienzo par siguiente"),
            ParaStart::Anywhere => None,
        };
        if start.is_some() {
            y += 16.0;
        }
        if let Some(aid) = p.anchor {
            let (label, tip) = match v.tab.doc.get(aid).map(|n| &n.kind) {
                Some(Kind::Shape(ShapeData { geom: Geom::Table(t), .. })) => (format!("Tabla · {} × {}", t.rows, t.cols), format!("Tabla en el texto: {} filas y {} columnas. Doble clic para elegirla en el Lienzo.", t.rows, t.cols)),
                Some(Kind::Pixel(_)) => ("Imagen anclada".to_string(), "Imagen anclada en el texto. Doble clic para elegirla en el Lienzo.".to_string()),
                Some(_) => ("Objeto anclado".to_string(), "Objeto anclado en el texto. Doble clic para elegirlo en el Lienzo.".to_string()),
                None => ("Objeto que ya no está".to_string(), "El objeto anclado aquí se eliminó.".to_string()),
            };
            let h = (lh * 1.35).round();
            lines.push(ELine { para: pi, start: 0, end: 0, top: y, bottom: y + h, xs: vec![0.0], hard: false, last: true, object: true });
            blocks.push(Block { pi, y, h, start, shown: None, object: Some((label, tip)) });
            y += h + para_gap;
            continue;
        }
        let shown = shown_para(p, size, text_w, &v.pal, &v.notes, v.hidden);
        let galley = ui.painter().layout_job(shown.job.clone());
        let h = galley.rect.height().max(lh);
        // Its lines: the characters each row holds (a row that wraps shares its last place with
        // the next one's first).
        let (places, rows) = glyph_places(&galley);
        let len = p.len();
        let nrows = galley.rows.len();
        let mut i = 0usize;
        let mut d = 0usize;
        for (ri, row) in galley.rows.iter().enumerate() {
            let (d0, d1) = (d, d + row.glyphs.len());
            let hard = row.ends_with_newline;
            let last = ri + 1 == nrows;
            let mut xs = vec![];
            let mut first = None;
            let mut end = 0;
            let mut k = i;
            while k <= len {
                let s = shown.starts[k];
                if s > d1 {
                    break;
                }
                if s >= d0 {
                    let x = if s < d1 { places.get(s).map(|pl| pl.1).unwrap_or(row.pos.x) } else if s > d0 { places.get(s - 1).map(|pl| pl.2).unwrap_or(row.pos.x) } else { row.pos.x };
                    first.get_or_insert(k);
                    end = k;
                    xs.push(x);
                }
                if s == d1 && !hard && !last {
                    break;
                }
                k += 1;
            }
            if let Some(f) = first {
                let (top, bottom, _) = rows[ri];
                lines.push(ELine { para: pi, start: f, end, top: y + top, bottom: y + bottom, xs, hard, last, object: false });
                i = if hard || last { end + 1 } else { end };
            }
            d = d1 + usize::from(hard);
        }
        blocks.push(Block { pi, y, h, start, shown: Some((galley, shown)), object: None });
        y += h + para_gap;
    }
    (blocks, lines, y + lh * 2.0)
}

/// The text area: the paragraphs with their styles and depths on the left, the selection, the
/// markers, the words not in the dictionary, where the text stops fitting, and the caret; and the
/// pointer's clicks, drags and right clicks. Returns the caret's rectangle on screen.
#[allow(clippy::too_many_arguments)]
fn text_area(ui: &mut egui::Ui, v: &View, st: &mut Editor, review: &mut crate::review::Review, acts: &mut Vec<Do>, area_h: f32, text_w: f32) -> Option<Rect> {
    let pal = v.pal;
    let size = st.size;
    let lh = (size * 1.5).round();
    let para_gap = (size * 0.45).round();
    let (blocks, lines, total) = layout_blocks(ui, v, size, text_w);
    let mut caret_rect: Option<Rect> = None;
    egui::ScrollArea::vertical().id_salt(("story-editor-text", v.sid)).auto_shrink([false, false]).max_height(area_h).show_viewport(ui, |ui, viewport| {
        let origin = ui.max_rect().min;
        st.origin = origin;
        ui.set_height(total.max(viewport.height()));
        let content = Rect::from_min_size(origin, Vec2::new(ui.max_rect().width(), total.max(viewport.height())));
        let text_rect = Rect::from_min_max(Pos2::new(origin.x + TEXT_X - 4.0, content.top()), content.max);
        let resp = ui.interact(text_rect, egui::Id::unique(("story-editor-area", v.sid)), Sense::click_and_drag());
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Text);
        }
        let to_local = |p: Pos2| Pos2::new(p.x - origin.x - TEXT_X, p.y - origin.y);
        let painter = ui.painter().clone();
        let vis = Rect::from_min_size(origin + viewport.min.to_vec2(), viewport.size());
        let (sa, sb) = if st.caret <= st.anchor { (st.caret, st.anchor) } else { (st.anchor, st.caret) };
        let sel_fill = ui.visuals().selection.bg_fill;
        let red = Color32::from_rgb(0xE5, 0x3E, 0x3E);
        let k = v.k;
        // The depth ruler's steps (in the document's unit): labels some 30 points apart, ticks
        // between them.
        let ratio = lines.iter().find_map(|l| if l.object { None } else { depth_at(&v.depth, l.para, l.start).map(|(_, t, b)| (l.bottom - l.top) / (b - t).max(1.0)) }).unwrap_or(1.0).max(0.05);
        let label_step = [1.0f32, 2.0, 5.0, 10.0, 20.0, 25.0, 50.0, 100.0, 200.0, 500.0, 1000.0].into_iter().find(|s| s * k * ratio >= 30.0).unwrap_or(1000.0);
        let tick_step = [label_step / 10.0, label_step / 5.0, label_step / 2.0, label_step].into_iter().find(|s| s * k * ratio >= 5.0).unwrap_or(label_step);
        let mut last_label_y = f32::MIN;
        // The frame of the last line drawn and how far down it its stretch ended.
        let mut last_frame: Option<(usize, f32)> = None;
        // Each line's stretch on the Lienzo: its frame, from the top of its first letter's line
        // down to where the next line starts (the same column), else to the bottom of its last
        // letter's line; so the lines' stretches follow on without overlapping.
        let spans: Vec<Option<(usize, f32, f32)>> = (0..lines.len())
            .map(|i| {
                let l = &lines[i];
                if l.object {
                    return None;
                }
                let (f, t, b) = depth_at(&v.depth, l.para, l.start)?;
                let end = depth_at(&v.depth, l.para, l.end.saturating_sub(1).max(l.start)).filter(|e| e.0 == f && e.2 > t).map(|e| e.2).unwrap_or(b);
                let next = lines[i + 1..].iter().find(|n| !n.object).and_then(|n| depth_at(&v.depth, n.para, n.start));
                Some(match next {
                    Some((f2, t2, _)) if f2 == f && t2 >= t && t2 <= end + 0.5 => (f, t, t2),
                    _ => (f, t, end),
                })
            })
            .collect();
        let style_names: Vec<String> = v.tab.doc.para_styles.iter().map(|s| s.name.clone()).collect();
        let rx1 = origin.x + STYLE_W + DEPTH_W - 4.0;
        let x0 = origin.x + TEXT_X;
        for b in &blocks {
            let top = origin.y + b.y;
            let bottom = top + b.h;
            if bottom < vis.top() - 40.0 || top > vis.bottom() + 40.0 {
                continue;
            }
            let p = &v.story.paras[b.pi];
            if let Some(label) = b.start {
                let yy = top - 9.0;
                painter.extend(egui::Shape::dashed_line(&[Pos2::new(x0, yy), Pos2::new(x0 + text_w, yy)], Stroke::new(1.0, pal.faint), 4.0, 3.0));
                let g = painter.layout_no_wrap(label.to_string(), FontId::proportional(10.0), pal.muted);
                let r = Rect::from_min_size(Pos2::new(x0 + 8.0, yy - g.size().y / 2.0), g.size() + Vec2::new(8.0, 0.0));
                painter.rect_filled(r, 3.0, pal.field);
                painter.galley(r.min + Vec2::new(4.0, 0.0), g, pal.muted);
            }
            // The paragraph's style, in the column on the left: a click there gives it another.
            {
                let over = p.anchor.is_none() && v.tab.doc.para_style(&p.style).is_some_and(|s| s.para != p.fmt);
                let name = if p.style.is_empty() { "[Párrafo básico]".to_string() } else { p.style.clone() };
                let r = Rect::from_min_size(Pos2::new(origin.x + 6.0, top), Vec2::new(STYLE_W - 12.0, lh.min(b.h)));
                let sr = ui.interact(r, egui::Id::unique(("story-editor-style", v.sid, b.pi)), Sense::click());
                if sr.hovered() {
                    painter.rect_filled(r.expand2(Vec2::new(2.0, 0.0)), 4.0, pal.hover);
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                let shown_name = truncate(&if over { format!("{name} +") } else { name.clone() }, 19);
                painter.text(Pos2::new(r.left() + 2.0, r.center().y), Align2::LEFT_CENTER, shown_name, FontId::proportional(11.5), if p.anchor.is_some() { pal.faint } else { pal.muted });
                let sr = sr.tip(if over { format!("{name}, con cambios propios. Clic para aplicar otro estilo.") } else { format!("{name}. Clic para aplicar otro estilo.") });
                egui::Popup::menu(&sr).show(|ui| {
                    ui.set_min_width(170.0);
                    for n in &style_names {
                        if ui.selectable_label(*n == p.style, n).clicked() {
                            acts.push(Do::ParaStyleAt(b.pi, n.clone()));
                        }
                    }
                });
                // A hairline between paragraphs in the columns on the left.
                let yy = top - para_gap / 2.0;
                painter.line_segment([Pos2::new(origin.x + 4.0, yy), Pos2::new(origin.x + STYLE_W + DEPTH_W - 2.0, yy)], Stroke::new(1.0, pal.line));
            }
            if let Some((label, tip)) = &b.object {
                // An object anchored in the text: its marker across the column.
                let r = Rect::from_min_size(Pos2::new(x0, top + 3.0), Vec2::new(text_w.min(320.0), b.h - 6.0));
                let or = ui.interact(r, egui::Id::unique(("story-editor-object", v.sid, b.pi)), Sense::click());
                painter.rect_filled(r, 6.0, if or.hovered() { pal.hover } else { pal.panel });
                painter.rect_stroke(r, 6.0, Stroke::new(1.0, pal.line), egui::StrokeKind::Inside);
                crate::icons::paint(ui, if label.starts_with("Tabla") { "table" } else { "image" }, Rect::from_center_size(Pos2::new(r.left() + 16.0, r.center().y), Vec2::splat(15.0)), pal.accent);
                painter.text(Pos2::new(r.left() + 30.0, r.center().y), Align2::LEFT_CENTER, label, FontId::proportional((size * 0.85).max(11.0)), pal.ink);
                let or = or.tip(tip.clone());
                if or.double_clicked() {
                    if let Some(aid) = p.anchor {
                        acts.push(Do::ChooseObject(aid));
                    }
                } else if or.clicked() {
                    let after = next_text(v.story, b.pi + 1).or_else(|| text_before(v.story, b.pi)).unwrap_or((b.pi, 0));
                    acts.push(Do::Caret(after, after));
                }
                // Its depth on the Lienzo.
                if let Some((f, t, tb)) = depth_at(&v.depth, b.pi, 0) {
                    if last_frame.is_some_and(|(lf, ld)| lf != f || t + 0.5 < ld) {
                        painter.line_segment([Pos2::new(origin.x + STYLE_W + 4.0, top - para_gap / 2.0), Pos2::new(rx1, top - para_gap / 2.0)], Stroke::new(1.5, pal.muted));
                        last_label_y = f32::MIN;
                    }
                    last_frame = Some((f, tb));
                    if top + 8.0 - last_label_y > 13.0 {
                        painter.text(Pos2::new(rx1 - 2.0, top + 8.0), Align2::RIGHT_CENTER, format!("{:.0}", t / k), FontId::proportional(9.5), pal.muted);
                        last_label_y = top + 8.0;
                    }
                }
                if v.overset.is_some_and(|o| o.0 <= b.pi) {
                    painter.rect_filled(Rect::from_min_max(Pos2::new(origin.x + STYLE_W + 2.0, top), Pos2::new(origin.x + STYLE_W + 6.0, bottom)), 1.0, red);
                    if v.overset.is_some_and(|o| o.0 == b.pi) {
                        painter.line_segment([Pos2::new(origin.x + STYLE_W + 2.0, top - 1.0), Pos2::new(x0 + text_w, top - 1.0)], Stroke::new(1.5, red));
                    }
                }
                continue;
            }
            let Some((galley, shown)) = &b.shown else { continue };
            let (places, rows) = glyph_places(galley);
            let gpos = Pos2::new(x0, top);
            // Shown characters a..b as rectangles, one for each row they're on.
            let span_rects = |a: usize, bb: usize| -> Vec<Rect> {
                let mut out: Vec<Rect> = vec![];
                let mut cur: Option<(usize, f32, f32)> = None;
                for dd in a..bb {
                    let Some(&(ri, l, r)) = places.get(dd) else { continue };
                    match &mut cur {
                        Some((cri, _, cr)) if *cri == ri => *cr = r.max(*cr),
                        _ => {
                            if let Some((cri, cl, cr)) = cur.take() {
                                out.push(Rect::from_min_max(gpos + Vec2::new(cl, rows[cri].0), gpos + Vec2::new(cr, rows[cri].1)));
                            }
                            cur = Some((ri, l, r));
                        }
                    }
                }
                if let Some((cri, cl, cr)) = cur {
                    out.push(Rect::from_min_max(gpos + Vec2::new(cl, rows[cri].0), gpos + Vec2::new(cr, rows[cri].1)));
                }
                out
            };
            let len = p.len();
            let sd = |c: usize| shown.starts[c.min(len)];
            // Overset text: a faint red behind it.
            if let Some(o) = v.overset.filter(|o| o.0 <= b.pi) {
                let from = if o.0 == b.pi { sd(o.1) } else { 0 };
                for r in span_rects(from, sd(len)) {
                    painter.rect_filled(r, 2.0, red.gamma_multiply(0.14));
                }
            }
            // The selection.
            if sa != sb && sa.0 <= b.pi && sb.0 >= b.pi {
                let from = if sa.0 == b.pi { sd(sa.1) } else { 0 };
                let to = if sb.0 == b.pi { sd(sb.1) } else { sd(len) };
                let mut rects = span_rects(from, to);
                if sb.0 > b.pi {
                    match rects.last_mut() {
                        Some(lr) => lr.max.x += 6.0,
                        None => rects.push(Rect::from_min_size(gpos, Vec2::new(6.0, lh))),
                    }
                }
                for r in rects {
                    painter.rect_filled(r, 2.0, sel_fill);
                }
            }
            // The markers: notes, fields, index entries and breaks on a soft colour; tabs as an
            // arrow.
            for &(a, bb, kind) in &shown.marks {
                if kind == MarkKind::Tab {
                    if let Some(&(ri, l, r)) = places.get(a) {
                        let yy = gpos.y + (rows[ri].0 + rows[ri].1) / 2.0;
                        let xa = gpos.x + l + 2.0;
                        let xb = (gpos.x + r - 2.0).clamp(xa + 6.0, xa + 16.0);
                        let s = Stroke::new(1.0, pal.faint);
                        painter.line_segment([Pos2::new(xa, yy), Pos2::new(xb, yy)], s);
                        painter.line_segment([Pos2::new(xb - 3.0, yy - 3.0), Pos2::new(xb, yy)], s);
                        painter.line_segment([Pos2::new(xb - 3.0, yy + 3.0), Pos2::new(xb, yy)], s);
                    }
                    continue;
                }
                let fill = match kind {
                    MarkKind::Note => pal.accent_soft,
                    MarkKind::Field => Color32::from_rgba_unmultiplied(0x8A, 0x4B, 0xD6, 44),
                    _ => pal.hover,
                };
                for r in span_rects(a, bb) {
                    painter.rect_filled(r.shrink2(Vec2::new(1.0, ((lh - size) / 2.0).max(1.0))), 5.0, fill);
                }
            }
            painter.galley(gpos, galley.clone(), pal.ink);
            // The paragraph's end, with the hidden characters shown.
            if v.hidden {
                let (x, yy) = places.last().map(|&(ri, _, r)| (r + 2.0, (rows[ri].0 + rows[ri].1) / 2.0)).unwrap_or((2.0, lh / 2.0));
                painter.text(gpos + Vec2::new(x, yy), Align2::LEFT_CENTER, "¶", FontId::proportional(size), pal.faint);
            }
            // The words not in the dictionary, with a wavy red line.
            if v.spell_on && len > 0 {
                for (wa, wb) in review.wrong_in(v.sid, b.pi, p) {
                    for r in span_rects(sd(wa), sd(wb)) {
                        let base = r.bottom() - ((lh - size) / 2.0).max(0.0) + 1.0;
                        let n = ((r.width() / 2.0).ceil() as usize).max(1);
                        let pts: Vec<Pos2> = (0..=n).map(|i| Pos2::new(r.left() + r.width() * i as f32 / n as f32, base + if i % 2 == 0 { -1.2 } else { 1.2 })).collect();
                        painter.add(egui::Shape::line(pts, Stroke::new(1.0, red)));
                    }
                }
            }
            // The depth ruler: how far down its frame each line sits on the Lienzo (labels in the
            // document's unit, ticks between them); a heavier line where the text goes on in
            // another frame, a lighter one in another column, red where it no longer fits.
            for (li, l) in lines.iter().enumerate().filter(|(_, l)| l.para == b.pi) {
                let (y0, y1) = (origin.y + l.top, origin.y + l.bottom);
                let over_line = v.overset.is_some_and(|o| (l.para, l.end) > o || (l.para == o.0 && l.start >= o.1));
                let Some((f, d0, d1)) = spans[li].filter(|_| !over_line) else {
                    painter.rect_filled(Rect::from_min_max(Pos2::new(origin.x + STYLE_W + 2.0, y0), Pos2::new(origin.x + STYLE_W + 6.0, y1)), 1.0, red);
                    continue;
                };
                match last_frame {
                    Some((lf, _)) if lf != f => {
                        painter.line_segment([Pos2::new(origin.x + STYLE_W + 4.0, y0 - 1.0), Pos2::new(rx1, y0 - 1.0)], Stroke::new(1.5, pal.muted));
                        last_label_y = f32::MIN;
                    }
                    Some((_, ld)) if d0 + 0.5 < ld => {
                        painter.line_segment([Pos2::new(origin.x + STYLE_W + 14.0, y0 - 1.0), Pos2::new(rx1, y0 - 1.0)], Stroke::new(1.0, pal.faint));
                        last_label_y = f32::MIN;
                    }
                    _ => {}
                }
                last_frame = Some((f, d1));
                let (u0, u1) = (d0 / k, d1 / k);
                let mut t = (u0 / tick_step).ceil() * tick_step;
                while t < u1 {
                    let yy = y0 + (t - u0) / (u1 - u0).max(1e-3) * (y1 - y0);
                    let major = ((t / label_step).round() * label_step - t).abs() < tick_step * 0.01;
                    painter.line_segment([Pos2::new(rx1 - if major { 7.0 } else { 3.5 }, yy), Pos2::new(rx1, yy)], Stroke::new(1.0, pal.muted.gamma_multiply(if major { 1.0 } else { 0.6 })));
                    if major && yy - last_label_y > 13.0 {
                        painter.text(Pos2::new(rx1 - 9.0, yy), Align2::RIGHT_CENTER, format!("{t:.0}"), FontId::proportional(9.5), pal.muted);
                        last_label_y = yy;
                    }
                    t += tick_step;
                }
            }
            // Where the text no longer fits its frames.
            if let Some(o) = v.overset.filter(|o| o.0 == b.pi) {
                let yy = places.get(sd(o.1)).map(|&(ri, _, _)| gpos.y + rows[ri].0).unwrap_or(top);
                painter.line_segment([Pos2::new(origin.x + STYLE_W + 2.0, yy), Pos2::new(x0 + text_w, yy)], Stroke::new(1.5, red));
                let g = painter.layout_no_wrap("Texto desbordado".to_string(), FontId::proportional(10.0), Color32::WHITE);
                let r = Rect::from_min_size(Pos2::new(x0 + text_w - g.size().x - 10.0, yy - g.size().y - 2.0), g.size() + Vec2::new(8.0, 2.0));
                painter.rect_filled(r, 3.0, red);
                painter.galley(r.min + Vec2::new(4.0, 1.0), g, Color32::WHITE);
            }
            // The caret (blinking while the editor has the keys).
            if v.has_caret && st.caret.0 == b.pi {
                if let Some(li) = line_of(&lines, st.caret) {
                    let l = &lines[li];
                    let x = x0 + x_of(l, st.caret.1);
                    let r = Rect::from_min_max(Pos2::new(x - 0.75, origin.y + l.top + 2.0), Pos2::new(x + 0.75, origin.y + l.bottom - 2.0));
                    caret_rect = Some(r);
                    if !st.focused || sa != sb || (v.now * 1.6).fract() < 0.6 {
                        painter.rect_filled(r, 0.0, if st.focused { pal.ink } else { pal.muted });
                    }
                }
            }
        }
        if v.has_caret && st.focused {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(300));
        }
        // The pointer: a click puts the caret (⇧ extends the choice), a drag chooses, a double
        // click a word, a triple click the paragraph; a right click on a word not in the
        // dictionary offers corrections.
        let ptr = ui.ctx().input(|i| i.pointer.interact_pos());
        let shift = ui.ctx().input(|i| i.modifiers.shift);
        if resp.is_pointer_button_down_on() && ui.ctx().input(|i| i.pointer.primary_pressed()) {
            if let Some(at) = ptr.and_then(|q| hit(&lines, v.story, to_local(q))) {
                let anchor = if shift { st.anchor } else { at };
                acts.push(Do::Caret(at, anchor));
                st.caret = at;
                st.anchor = anchor;
                st.drag = true;
            }
        } else if st.drag && resp.dragged() {
            if let Some(q) = ptr {
                if let Some(at) = hit(&lines, v.story, to_local(q)).filter(|at| *at != st.caret) {
                    acts.push(Do::Caret(at, st.anchor));
                    st.caret = at;
                }
                // Near the edges the text scrolls on.
                if q.y < vis.top() + 16.0 {
                    ui.scroll_with_delta(Vec2::new(0.0, 10.0));
                } else if q.y > vis.bottom() - 16.0 {
                    ui.scroll_with_delta(Vec2::new(0.0, -10.0));
                }
            }
        }
        if !ui.ctx().input(|i| i.pointer.primary_down()) {
            st.drag = false;
        }
        if resp.triple_clicked() {
            acts.push(Do::SelectPara(st.caret.0));
        } else if resp.double_clicked() {
            acts.push(Do::SelectWord);
        }
        if resp.secondary_clicked() {
            st.spell = None;
            if let Some(at) = ptr.and_then(|q| hit(&lines, v.story, to_local(q))) {
                if let Some(p) = v.story.paras.get(at.0).filter(|_| v.spell_on) {
                    if let Some((wa, wb)) = review.wrong_in(v.sid, at.0, p).into_iter().find(|(a, b)| at.1 >= *a && at.1 <= *b) {
                        let word: String = p.text.chars().skip(wa).take(wb - wa).collect();
                        let lang = crate::review::lang_of(p);
                        let sugg = review.checker().suggest(&lang, &word, 7);
                        st.spell = Some((at.0, (wa, wb), word, sugg));
                    }
                }
                if sa == sb || at < sa || at > sb {
                    acts.push(Do::Caret(at, at));
                }
            }
        }
        let spell = st.spell.clone();
        let near_note = v.story.paras.get(st.caret.0).is_some_and(|p| {
            let cs: Vec<char> = p.text.chars().collect();
            [st.caret.1.checked_sub(1), Some(st.caret.1)].into_iter().flatten().any(|i| cs.get(i).is_some_and(|c| note_of(*c).is_some()))
        });
        let caret = st.caret;
        resp.context_menu(|ui| {
            ui.set_min_width(200.0);
            if let Some((pi, range, word, sugg)) = &spell {
                ui.label(egui::RichText::new(format!("«{word}» no está en el diccionario")).size(11.0).color(pal.muted));
                if sugg.is_empty() {
                    ui.label(egui::RichText::new("Sin sugerencias").color(pal.muted));
                }
                for s in sugg {
                    if ui.button(egui::RichText::new(s).strong()).clicked() {
                        acts.push(Do::Suggest(*pi, *range, s.clone()));
                        ui.close();
                    }
                }
                ui.separator();
                if ui.button("Ignorar todo").clicked() {
                    acts.push(Do::IgnoreWord(word.clone()));
                    ui.close();
                }
                if ui.button("Añadir al diccionario").clicked() {
                    acts.push(Do::AddWord(word.clone()));
                    ui.close();
                }
                ui.separator();
            }
            for (label, ev) in [("Cortar", egui::Event::Cut), ("Copiar", egui::Event::Copy)] {
                if ui.add_enabled(sa != sb, egui::Button::new(label)).clicked() {
                    acts.push(Do::Clip(ev));
                    ui.close();
                }
            }
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            if ui.button("Pegar").clicked() {
                if let Some(t) = arboard::Clipboard::new().ok().and_then(|mut c| c.get_text().ok()) {
                    acts.push(Do::Clip(egui::Event::Paste(t)));
                }
                ui.close();
            }
            // A note's mark next to the caret: its text.
            if near_note && ui.button("Editar nota…").clicked() {
                acts.push(Do::EditNote(caret));
                ui.close();
            }
        });
        // The caret moved (typing, keys): it's brought into view, wherever it is in the text (its
        // paragraph may not be drawn yet, out of view).
        if v.has_caret && st.seen != Some(st.caret) && !st.drag {
            let at = line_of(&lines, st.caret).map(|li| {
                let l = &lines[li];
                let x = origin.x + TEXT_X + x_of(l, st.caret.1);
                Rect::from_min_max(Pos2::new(x - 1.0, origin.y + l.top), Pos2::new(x + 1.0, origin.y + l.bottom))
            });
            if let Some(r) = at.or(caret_rect) {
                ui.scroll_to_rect(r.expand2(Vec2::new(0.0, lh)), None);
            }
        }
        st.seen = Some(st.caret);
    });
    st.lines = lines;
    caret_rect
}

impl App {
    /// The story editor's window, over the Lienzo while it's open (see the module's notes).
    pub(crate) fn story_editor(&mut self, ctx: &egui::Context) {
        let mut st = with(|e| e.clone());
        if !st.open {
            return;
        }
        let ai = self.active;
        if ai != st.doc || self.docs.get(ai).and_then(|t| t.doc.story(st.story)).is_none() {
            with(|e| {
                e.open = false;
                e.focused = false;
            });
            return;
        }
        let now = ctx.input(|i| i.time);
        let sid = st.story;
        let mut acts: Vec<Do> = vec![];
        // A press in the window gives it the keys; one elsewhere (the Lienzo, a panel) takes them.
        if let Some(p) = ctx.input(|i| if i.pointer.any_pressed() { i.pointer.press_origin() } else { None }) {
            if st.win.contains(p) {
                acts.push(Do::TakeKeys);
                st.focused = true;
            } else if !egui::Popup::is_any_open(ctx) {
                st.focused = false;
                st.drag = false;
            }
        }
        let spell_on = self.settings.auto_spell;
        let hidden = self.settings.hidden_chars;
        let pal = self.pal;
        let screen = ctx.content_rect();
        let size0 = Vec2::new(760.0f32.min(screen.width() - 40.0), (screen.height() - 130.0).clamp(320.0, 660.0));
        let default = Rect::from_min_size(Pos2::new((screen.right() - size0.x - 28.0).max(screen.left() + 20.0), screen.top() + 74.0), size0);
        let mut ruler_out: Option<(ParaFmt, crate::tabruler::RulerOut)> = None;
        let resp = {
        let App { docs, review, .. } = &mut *self;
        let tab: &DocTab = &docs[ai];
        let Some(story) = tab.doc.story(sid) else { return };
        // The caret: the Lienzo's while it's in this story (they're the same one).
        let te = tab.text.as_ref().filter(|te| te.story == sid);
        if let Some(te) = te {
            st.caret = te.caret;
            st.anchor = te.anchor;
        }
        st.caret = clamp(story, st.caret);
        st.anchor = clamp(story, st.anchor);
        let layout = tab.layouts.get(&sid);
        let v = View {
            pal,
            tab,
            story,
            sid,
            layout,
            notes: crate::compose::Marks::for_story(&tab.doc, story, None).notes,
            overset: layout.and_then(|l| overset_start(&tab.doc, story, l)),
            depth: layout.map(|l| depth_map(&tab.doc, story, l)).unwrap_or_default(),
            spell_on,
            hidden,
            k: tab.doc.unit.pts(tab.doc.dpi) as f32,
            unit: tab.doc.unit,
            now,
            has_caret: te.is_some(),
        };
        if st.counts.0 != tab.rev {
            let c = crate::spell::count(&story.plain_text());
            st.counts = (tab.rev, c.words, c.chars);
        }
        // What the bar shows: the styles at the caret (or the selection's start).
        let a = if st.caret <= st.anchor { st.caret } else { st.anchor };
        let cur_pstyle = story.paras.get(st.caret.0).map(|p| p.style.clone()).unwrap_or_default();
        let cur_cf = story.paras.get(a.0).map(|p| if st.caret != st.anchor { p.fmt_at(a.1).clone() } else { p.typing_fmt(a.1) }).unwrap_or_default();
        egui::Window::new("Editor de historias")
            .id(egui::Id::unique("yadesign-story-editor"))
            .title_bar(false)
            .resizable(true)
            .collapsible(false)
            .default_rect(default)
            .min_size(Vec2::new(480.0, 320.0))
            .frame(egui::Frame::window(&ctx.global_style()).inner_margin(egui::Margin::symmetric(12, 8)))
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                title_bar(ui, &v, &mut acts);
                tool_bar(ui, &v, &st, &cur_pstyle, &cur_cf, &mut acts);
                let full_w = ui.available_width();
                let text_w = (full_w - TEXT_X - 16.0).max(120.0);
                ruler_out = ruler_row(ui, &v, &mut st, text_w);
                // The text, with the styles' column and the depth ruler on its left; under it, room
                // for the status line (a row and its gap, and a point more: anything over the
                // window's height would make it grow on every frame).
                let status_h = ui.spacing().interact_size.y + ui.spacing().item_spacing.y + 1.0;
                let area_h = (ui.available_height() - status_h).max(80.0);
                let (area, _) = ui.allocate_exact_size(Vec2::new(full_w, area_h), Sense::hover());
                ui.painter().rect_filled(area, 8.0, pal.field);
                ui.painter().rect_filled(Rect::from_min_max(area.min, Pos2::new(area.left() + STYLE_W + DEPTH_W, area.bottom())), egui::CornerRadius { nw: 8, sw: 8, ne: 0, se: 0 }, pal.panel);
                ui.painter().line_segment([Pos2::new(area.left() + STYLE_W, area.top()), Pos2::new(area.left() + STYLE_W, area.bottom())], Stroke::new(1.0, pal.line));
                ui.painter().rect_stroke(area, 8.0, Stroke::new(1.0, pal.line), egui::StrokeKind::Inside);
                st.view_h = area_h;
                let mut caret_rect = None;
                ui.scope_builder(egui::UiBuilder::new().max_rect(area.shrink(1.0)), |ui| {
                    caret_rect = text_area(ui, &v, &mut st, review, &mut acts, area_h - 2.0, text_w);
                });
                // Where the system's input method (accents, dead keys) shows.
                if let (true, Some(r)) = (st.focused && v.has_caret, caret_rect) {
                    ui.ctx().output_mut(|o| o.ime = Some(egui::output::IMEOutput { purpose: egui::IMEPurpose::Normal, rect: r.expand(40.0), cursor_rect: r, should_interrupt_composition: false }));
                }
                status_line(ui, &v, &st);
            })
        };
        if let Some(r) = resp {
            st.win = r.response.rect;
            // Over the window the pointer is the arrow, not the tool's cross (the text sets its
            // own I-beam).
            if ctx.input(|i| i.pointer.hover_pos()).is_some_and(|h| st.win.contains(h)) && ctx.output(|o| o.cursor_icon) == egui::CursorIcon::Crosshair {
                ctx.set_cursor_icon(egui::CursorIcon::Default);
            }
        }
        // Done once drawn: the state kept, then what was asked for.
        let mut ruler = std::mem::take(&mut st.ruler);
        with(|e| *e = st);
        if let Some((pf, out)) = ruler_out {
            if out.new_pf.is_some() || out.snapshot.is_some() {
                take_keys(self);
            }
            self.ruler_commit(&pf, &mut ruler, out.new_pf, out.snapshot);
        }
        with(|e| e.ruler = ruler);
        for a in acts {
            self.story_editor_do(a, now);
        }
    }

    /// One thing the editor's window asked for.
    fn story_editor_do(&mut self, a: Do, now: f64) {
        let sid = with(|e| e.story);
        match a {
            Do::Close => close(self),
            Do::TakeKeys => take_keys(self),
            Do::Caret(c, an) => {
                with(|e| {
                    e.caret = c;
                    e.anchor = an;
                    e.focused = true;
                });
                take_keys(self);
                if let Some(tab) = self.tab_mut() {
                    let node = frame_of(tab, sid, c);
                    if let Some(te) = tab.text.as_mut().filter(|te| te.story == sid) {
                        te.caret = c;
                        te.anchor = an;
                        te.node = node;
                    }
                    tab.typing_snap = false;
                }
            }
            Do::SelectWord => {
                take_keys(self);
                self.select_word();
            }
            Do::SelectPara(pi) => {
                take_keys(self);
                if let Some(tab) = self.tab_mut() {
                    let len = tab.doc.story(sid).and_then(|s| s.paras.get(pi)).map(|p| p.len()).unwrap_or(0);
                    if let Some(te) = tab.text.as_mut().filter(|te| te.story == sid) {
                        te.anchor = (pi, 0);
                        te.caret = (pi, len);
                    }
                }
            }
            Do::ParaStyle(n) => {
                take_keys(self);
                self.apply_para_style(&n);
            }
            Do::ParaStyleAt(pi, n) => {
                let Some(ps) = self.tab().and_then(|t| t.doc.para_style(&n).cloned()) else { return };
                self.edit("Aplicar estilo de párrafo", |t| {
                    if let Some(p) = t.doc.story_mut(sid).and_then(|s| s.paras.get_mut(pi)) {
                        p.style = ps.name.clone();
                        p.fmt = ps.para.clone();
                        for r in &mut p.runs {
                            r.fmt = ps.char.clone();
                        }
                        p.normalize();
                    }
                });
            }
            Do::CharStyle(Some(n)) => {
                take_keys(self);
                self.apply_char_style(&n);
            }
            Do::CharStyle(None) => {
                take_keys(self);
                self.format_text("Sin estilo de carácter", &|f| f.char_style = None);
            }
            Do::Bold => {
                take_keys(self);
                self.toggle_style_word("Bold");
            }
            Do::Italic => {
                take_keys(self);
                self.toggle_style_word("Italic");
            }
            Do::Underline => {
                take_keys(self);
                let on = !self.current_char_fmt().underline;
                self.format_text("Subrayado", &move |f| f.underline = on);
            }
            Do::Size(s) => with(|e| e.size = s),
            Do::Spell => crate::review::action(self, 31, now),
            Do::Suggest(pi, range, w) => {
                take_keys(self);
                crate::review::replace_word(self, sid, pi, range, &w, "Corregir ortografía");
            }
            Do::IgnoreWord(w) => {
                self.review.checker().ignore_word(&w);
                self.review.forget();
            }
            Do::AddWord(w) => {
                self.review.checker().add_word(&w);
                let words = self.review.checker().personal().to_vec();
                let _ = crate::spell::save_personal(&words);
                self.review.forget();
            }
            Do::EditNote(at) => {
                take_keys(self);
                if let Some(te) = self.tab_mut().and_then(|t| t.text.as_mut()) {
                    te.caret = at;
                    te.anchor = at;
                }
                self.edit_note_at_caret(now);
            }
            Do::ChooseObject(id) => {
                with(|e| e.focused = false);
                if let Some(tab) = self.tab_mut() {
                    tab.text = None;
                    tab.sel = vec![id];
                    if let Some(p) = tab.page_of(id) {
                        tab.page = p;
                    }
                }
                self.set_tool(crate::tools::Tool::Move);
            }
            Do::Clip(ev) => {
                take_keys(self);
                self.pending_events.push(ev);
            }
        }
    }
}

/// A name cut to `n` characters with an ellipsis.
pub(crate) fn truncate(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_string()
    } else {
        format!("{}…", s.chars().take(n.saturating_sub(1)).collect::<String>())
    }
}

// ---------------------------------------------------------------------------------------------
// Checks

/// This module's checks with a window (YADESIGN_TEST), step by step:
/// - =historia: the editor open on the Form sample's main story (a word not in the dictionary, a
///   footnote, a field and a table in it; the caret in a paragraph with its own indent and tabs);
///   =historiaescribir then types in it (a paragraph more) and =historiadeshacer undoes that, the
///   story printed each time; =historiaregla drags the left indent on the editor's ruler and adds
///   a tab with a click on it;
/// - =tablavacia: a table put in an empty frame being typed in (as «Crear tabla» does);
/// - =tablaborrar0: text, a table that goes on through two columns and a linked frame, and more
///   text; =tablaborrar: the same after ⌘A and ⌫.
pub(crate) fn is_test(t: &str) -> bool {
    t.starts_with("historia") || t == "tablavacia" || t.starts_with("tablaborrar")
}

fn tests(app: &mut App, ctx: &egui::Context) {
    let Some(test) = std::env::var("YADESIGN_TEST").ok().filter(|t| is_test(t)) else { return };
    let f = app.frame_no;
    let key = |key: egui::Key, modifiers: egui::Modifiers, pressed: bool| egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers };
    let tap = |k: egui::Key, m: egui::Modifiers| [key(k, m, true), key(k, m, false)];
    // ⌘ as the system sends it (Ctrl on other systems).
    let cmd = egui::Modifiers { command: true, mac_cmd: cfg!(any(target_os = "macos", target_os = "ios")), ctrl: !cfg!(any(target_os = "macos", target_os = "ios")), ..Default::default() };
    match test.as_str() {
        "tablavacia" => match f {
            20 => {
                let (tab, frames, _) = tables_doc(false);
                open_doc(app, tab);
                app.set_tool(crate::tools::Tool::FrameText);
                app.begin_text_edit(frames[0], None, false);
            }
            // What «Crear tabla» does when it's accepted, typing in a frame.
            40 => app.create_table(&crate::tablemode::TableDraft { in_text: true, rows: 5, cols: 4, ..Default::default() }),
            60 => report_tables(app, "tabla puesta"),
            _ => {}
        },
        t if t.starts_with("tablaborrar") => match f {
            20 => {
                let (tab, frames, _) = tables_doc(true);
                open_doc(app, tab);
                app.set_tool(crate::tools::Tool::FrameText);
                app.begin_text_edit(frames[0], None, false);
            }
            30 => report_tables(app, "antes"),
            40 if t == "tablaborrar" => app.pending_events.extend(tap(egui::Key::A, cmd)),
            44 if t == "tablaborrar" => app.pending_events.extend(tap(egui::Key::Backspace, egui::Modifiers::NONE)),
            60 => report_tables(app, "después"),
            _ => {}
        },
        t => match f {
            20 => story_sample(app, ctx, t == "historiadesborde"),
            100 if t == "historiaescribir" || t == "historiadeshacer" => app.pending_events.push(egui::Event::Text("Escrito en el editor, ".into())),
            104 if t == "historiaescribir" || t == "historiadeshacer" => app.pending_events.extend(tap(egui::Key::Enter, egui::Modifiers::NONE)),
            106 if t == "historiaescribir" || t == "historiadeshacer" => app.pending_events.push(egui::Event::Text("y un párrafo nuevo.".into())),
            120 if t != "historia" => report_story(app, "escrito"),
            130 if t == "historiadeshacer" => app.pending_events.extend(tap(egui::Key::Z, cmd)),
            // The ruler: the left indent's triangle (the strip's lower half) dragged 40 points to
            // the right, then a click on the upper half of the strip far from every mark: a tab.
            150..=172 if t == "historiaregla" => {
                let Some(strip) = with(|e| e.ruler_strip) else { return };
                let pf = app.tab().and_then(|tb| tb.text.as_ref().and_then(|te| tb.doc.story(te.story).and_then(|s| s.paras.get(te.caret.0)).map(|p| p.fmt.clone()))).unwrap_or_default();
                let scale = with(|e| e.ruler_scale);
                let from = Pos2::new(strip.left() + pf.left_indent as f32 * scale, strip.bottom() - 4.0);
                let to = from + Vec2::new(40.0, 0.0);
                let down = |pos: Pos2, pressed: bool| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
                let click_at = Pos2::new(strip.left() + strip.width() * 0.8, strip.top() + 5.0);
                let ev = &mut app.pending_events;
                match f {
                    150 => ev.push(egui::Event::PointerMoved(from)),
                    151 => ev.push(down(from, true)),
                    152..=161 => ev.push(egui::Event::PointerMoved(from + (to - from) * ((f - 151) as f32 / 10.0))),
                    162 => ev.push(down(to, false)),
                    166 => ev.push(egui::Event::PointerMoved(click_at)),
                    167 => ev.push(down(click_at, true)),
                    168 => ev.push(down(click_at, false)),
                    _ => {}
                }
            }
            150 if t == "historiadeshacer" => report_story(app, "deshecho"),
            // A right click on the word not in the dictionary: its corrections.
            150 | 152 if t == "historiaortografia" => {
                if let Some(q) = word_point(app, "revsitas") {
                    let ev = egui::Event::PointerButton { pos: q, button: egui::PointerButton::Secondary, pressed: f == 150, modifiers: egui::Modifiers::NONE };
                    app.pending_events.extend([egui::Event::PointerMoved(q), ev]);
                }
            }
            200 if t == "historiaregla" => report_story(app, "regla"),
            _ => {}
        },
    }
}

/// Where the middle of `word` is in the editor's text, on screen (its first time in the story).
fn word_point(app: &App, word: &str) -> Option<Pos2> {
    let tab = app.tab()?;
    let s = tab.doc.story(with(|e| e.story))?;
    let (pi, ch) = s.paras.iter().enumerate().find_map(|(i, p)| p.text.find(word).map(|b| (i, p.text[..b].chars().count() + word.chars().count() / 2)))?;
    with(|e| {
        let l = &e.lines[line_of(&e.lines, (pi, ch))?];
        Some(Pos2::new(e.origin.x + TEXT_X + x_of(l, ch), e.origin.y + (l.top + l.bottom) / 2.0))
    })
}

/// A document of the checks in front, in Form.
fn open_doc(app: &mut App, tab: DocTab) {
    app.set_persona(crate::app::Persona::Layout);
    app.docs.push(tab);
    app.active = app.docs.len() - 1;
}

/// =historia: the sample's main story («Texto principal», on two Lienzos) with a word not in the
/// dictionary, a footnote, a field and a table; typed in at its second paragraph, which has a
/// first-line indent and two tabs of its own; and the editor open on it. `overset`: three long
/// paragraphs more at its end, more than its frames hold, and the caret there.
fn story_sample(app: &mut App, ctx: &egui::Context, overset: bool) {
    app.settings.auto_spell = true;
    app.review.forget();
    let Some(tab) = app.tab_mut() else { return };
    let found = tab.doc.pages.first().and_then(|pg| pg.layers.iter().flat_map(|l| l.children.iter()).find(|n| n.name == "Texto principal")).and_then(|n| if let Kind::Text(t) = &n.kind { Some((n.id, t.story)) } else { None });
    let Some((fid, sid)) = found else { return };
    let mut after_list = None;
    if let Some(s) = tab.doc.story_mut(sid) {
        let note = s.next_note_id();
        let cf = s.paras.first().map(|p| p.fmt_at(0).clone()).unwrap_or_default();
        s.notes.push(Note { id: note, end: false, paras: vec![Para::new("Las notas se escriben en su propio texto.", "[Párrafo básico]", CharFmt { size: 8.0, ..cf.clone() }, ParaFmt::default())] });
        if let Some(p) = s.paras.first_mut() {
            let at = p.len().saturating_sub(1);
            p.insert(at, &note_char(note).to_string(), cf.clone());
        }
        if let Some(p) = s.paras.get_mut(1) {
            // «revistas» misspelt.
            if let Some(b) = p.text.find("revistas") {
                let a = p.text[..b].chars().count();
                let f = p.fmt_at(a).clone();
                p.delete(a, a + 8);
                p.insert(a, "revsitas", f);
            }
            p.fmt.first_indent = 14.0;
            p.fmt.tabs = vec![TabStop { pos: 70.0, align: TabAlign::Left, leader: String::new() }, TabStop { pos: 160.0, align: TabAlign::Decimal, leader: String::new() }];
        }
        if let Some(p) = s.paras.last_mut() {
            let f = p.fmt_at(p.len().saturating_sub(1)).clone();
            let at = p.len();
            p.insert(at, &format!(" (Lienzo {FIELD_PAGE})"), f);
        }
        after_list = s.paras.iter().rposition(|p| p.style == "Lista").map(|i| (i, s.paras[i].len()));
        if overset {
            if let Some(last) = s.paras.last().cloned() {
                for k in 0..3 {
                    let mut p = last.clone();
                    let f = p.fmt_at(0).clone();
                    let n = p.len();
                    p.delete(0, n);
                    p.insert(0, &format!("{} {TEXT_A} {TEXT_B} {TEXT_C}", ["Primero", "Luego", "Por fin"][k]).repeat(2), f);
                    s.paras.push(p);
                }
            }
        }
    }
    let mut tb = TableData::new(200.0, 66.0, 3, 3);
    tb.header = true;
    for (k, h) in ["Modo", "Para", "Formatos"].iter().enumerate() {
        tb.set_cell(0, k, h);
    }
    for (r, row) in [["Draw", "Ilustrar", "PDF, SVG"], ["Form", "Maquetar", "PDF/X"]].iter().enumerate() {
        for (k, c) in row.iter().enumerate() {
            tb.set_cell(r + 1, k, c);
        }
    }
    if let Some(at) = after_list {
        crate::datamerge::place_table_in_text(tab, tb, "Tabla de modos", fid, sid, Some(at));
    }
    tab.sel = vec![fid];
    let caret = match tab.doc.story(sid).filter(|_| overset) {
        Some(s) => (s.paras.len() - 1, s.paras[s.paras.len() - 1].len()),
        None => (1, 26),
    };
    tab.text = Some(TextEdit { node: fid, story: sid, caret, anchor: caret });
    tab.touch();
    app.set_tool(crate::tools::Tool::FrameText);
    toggle(app, ctx);
}

/// The story being typed in, paragraph by paragraph (an object's as its name), on the output.
fn report_story(app: &App, when: &str) {
    let Some(tab) = app.tab() else { return };
    let Some(te) = &tab.text else { return };
    let Some(s) = tab.doc.story(te.story) else { return };
    let paras: Vec<String> = s.paras.iter().map(|p| if p.anchor.is_some() { "[tabla]".to_string() } else { truncate(&p.text, 48) }).collect();
    let pf = s.paras.get(te.caret.0).map(|p| p.fmt.clone()).unwrap_or_default();
    let tabs: Vec<String> = pf.tabs.iter().map(|t| format!("{:.0} {:?}", t.pos, t.align)).collect();
    println!("YADESIGN_HISTORIA {when}: {} párrafos {paras:?}; cursor {:?}; sangrías {:.1} {:.1} {:.1}; tabulaciones {tabs:?}; editor abierto {}", s.paras.len(), te.caret, pf.left_indent, pf.first_indent, pf.right_indent, is_open());
}

/// The story of the checks' document (its paragraphs) and where its table and the parts of it
/// that go on in other columns and frames are on the Lienzo, on the output.
fn report_tables(app: &App, when: &str) {
    let Some(tab) = app.tab() else { return };
    let Some(s) = tab.doc.stories.first() else { return };
    let paras: Vec<String> = s.paras.iter().map(|p| if p.anchor.is_some() { "[tabla]".to_string() } else { truncate(&p.text, 20) }).collect();
    let tid = s.paras.iter().find_map(|p| p.anchor);
    let pieces = tid.map(|t| table_pieces(tab, t)).unwrap_or_default();
    let shown: Vec<String> = pieces.iter().map(|(x, y, rows)| format!("({x:.0}, {y:.0}) {rows} filas")).collect();
    println!("YADESIGN_TABLAS {when}: párrafos {paras:?}; tabla y partes {shown:?}; cursor {:?}", tab.text.as_ref().map(|t| t.caret));
}

/// Where a table anchored in the text and each part of it that goes on elsewhere are (their top
/// left on the Lienzo) and the rows each shows, in the text's order.
fn table_pieces(tab: &DocTab, tid: u64) -> Vec<(f64, f64, usize)> {
    let mut out = vec![];
    if let Some(n) = tab.doc.get(tid) {
        if let (Some(b), Kind::Shape(ShapeData { geom: Geom::Table(t), .. })) = (n.page_bounds(), &n.kind) {
            out.push((b.x0, b.y0, t.view.unwrap_or(t.rows)));
        }
    }
    let mut parts = vec![];
    for pg in &tab.doc.pages {
        for l in &pg.layers {
            l.walk(&mut |n| {
                if let Kind::Shape(ShapeData { geom: Geom::Table(t), .. }) = &n.kind {
                    if let (Some(p), Some(b)) = (t.part.as_ref().filter(|p| p.of == tid), n.page_bounds()) {
                        parts.push((p.start, (b.x0, b.y0, t.rows)));
                    }
                }
            });
        }
    }
    parts.sort_by_key(|p| p.0);
    out.extend(parts.into_iter().map(|p| p.1));
    out
}

const TEXT_A: &str = "Antes de la tabla va este párrafo, que ocupa unas cuantas líneas de la primera columna del primer marco de texto.";
const TEXT_B: &str = "Y otro más, para que la tabla empiece hacia el final de la columna y tenga que seguir en la siguiente.";
const TEXT_C: &str = "Después de la tabla, el texto sigue en el marco enlazado.";
const TEXT_D: &str = "Y termina aquí.";

/// The checks' document: a Lienzo 600 × 420 points with a text frame of two columns. `flow`: two
/// linked frames, one over the other, holding two paragraphs, a table of 24 rows (its header
/// repeated) that goes on row by row through the columns and frames, and two paragraphs more;
/// otherwise one empty frame. Its frames, story and table.
fn tables_doc(flow: bool) -> (DocTab, Vec<u64>, u64) {
    let mut doc = plain_doc("Tablas en el texto", 600.0, 420.0, Unit::Mm);
    let cf = CharFmt { family: crate::text::DEFAULT_FAMILY.into(), style: "Regular".into(), size: 11.0, ..CharFmt::default() };
    let para = |t: &str| Para::new(t, "[Párrafo básico]", cf.clone(), ParaFmt { space_after: 4.0, ..ParaFmt::default() });
    let paras = if flow { vec![para(TEXT_A), para(TEXT_B)] } else { vec![para("")] };
    let (f1, sid) = crate::sample::text_node(&mut doc, "Marco 1", 30.0, 30.0, 540.0, if flow { 170.0 } else { 360.0 }, paras, 2);
    let mut frames = vec![f1.id];
    let mut nodes = vec![f1.clone()];
    if flow {
        let mut f2 = f1.clone();
        f2.id = doc.new_id();
        f2.name = "Marco 2".into();
        if let Kind::Text(t) = &mut f2.kind {
            t.xf = Xf::translate(30.0, 230.0);
            t.h = 160.0;
        }
        frames.push(f2.id);
        if let Some(s) = doc.story_mut(sid) {
            s.frames.push(f2.id);
        }
        nodes.push(f2);
    }
    if let Some(l) = doc.pages[0].layers.first_mut() {
        l.children.extend(nodes);
    }
    let mut tab = DocTab::new(doc, None);
    if flow {
        let mut tb = TableData::new(200.0, 24.0 * 18.0, 24, 3);
        tb.header = true;
        tb.heads = 1;
        tb.repeat_header = true;
        for (k, h) in ["Fila", "Columnas", "Marco"].iter().enumerate() {
            tb.set_cell(0, k, h);
        }
        for r in 1..24 {
            tb.set_cell(r, 0, &format!("Fila {r}"));
        }
        let end = (1, TEXT_B.chars().count());
        crate::datamerge::place_table_in_text(&mut tab, tb, "Tabla", frames[0], sid, Some(end));
        if let Some(s) = tab.doc.story_mut(sid) {
            if s.paras.last().is_some_and(|p| p.anchor.is_none() && p.len() == 0) {
                s.paras.pop();
            }
            s.paras.push(para(TEXT_C));
            s.paras.push(para(TEXT_D));
        }
    }
    tab.touch();
    (tab, frames, sid)
}

/// A Form document of one Lienzo `w` × `h` points, for the checks.
fn plain_doc(title: &str, w: f64, h: f64, unit: Unit) -> Document {
    crate::sample::new_document(&crate::sample::NewDoc { title: title.into(), kind: DocKind::Layout, w, h, pages: 1, facing: false, margins: 30.0, columns: 1, gutter: 12.0, bleed: 0.0, dpi: 72.0, unit, color: ColorMode::Rgb, profile: None, transparent: false })
}

/// The self test's checks (src/selftest.rs): a table put in an empty frame goes on its first line
/// with no space before it; deleting all the text before and after a table keeps it in the flow,
/// up at the frame's top and on through the columns and the linked frame; ⌫, ⌦ and typing beside
/// a table; the editor's lines give back every caret place; where the text stops fitting.
pub(crate) fn selftest_checks(fonts: &crate::text::FontDb) -> Vec<(String, bool)> {
    let mut out = vec![];
    let table = || {
        let mut tb = TableData::new(200.0, 66.0, 3, 3);
        tb.header = true;
        tb
    };
    // An empty frame: the table on its first line, typing in it or with the frame chosen.
    {
        let mut results = vec![];
        for typing in [true, false] {
            let (mut tab, frames, sid) = tables_doc(false);
            tab.relayout(fonts);
            let made = crate::datamerge::place_table_in_text(&mut tab, table(), "Tabla", frames[0], sid, typing.then_some((0, 0)));
            tab.touch();
            tab.relayout(fonts);
            let s = tab.doc.story(sid).cloned().unwrap_or_default();
            let first = made.is_some_and(|(id, caret)| s.paras.first().and_then(|p| p.anchor) == Some(id) && caret == (1, 0)) && s.paras.len() == 2 && s.paras[1].anchor.is_none() && s.paras[1].len() == 0;
            let dy = made.and_then(|(id, _)| tab.doc.get(id).and_then(|n| n.page_bounds())).map(|b| b.y0 - 30.0).unwrap_or(f64::MAX);
            results.push((first, dy));
        }
        let ok = results.iter().all(|(first, dy)| *first && dy.abs() < 1.0);
        out.push((format!("tabla en un marco de texto vacío: en la primera línea, sin espacio antes (escribiendo {:?}, con el marco elegido {:?})", results[0], results[1]), ok));
    }
    // All the text before and after a table deleted: it goes up to the top of the first frame
    // and goes on through its second column and the linked frame.
    {
        let (mut tab, frames, sid) = tables_doc(true);
        tab.relayout(fonts);
        let tid = tab.doc.story(sid).and_then(|s| s.paras.iter().find_map(|p| p.anchor)).unwrap_or(0);
        let before = table_pieces(&tab, tid);
        let caret = tab.doc.story_mut(sid).map(|s| {
            let last = s.paras.len() - 1;
            let end = (last, s.paras[last].len());
            crate::textedit::delete_range(s, (0, 0), end)
        });
        tab.touch();
        tab.relayout(fonts);
        let after = table_pieces(&tab, tid);
        let s = tab.doc.story(sid).cloned().unwrap_or_default();
        let kept = s.paras.first().and_then(|p| p.anchor) == Some(tid) && s.paras.len() == 2 && s.plain_text().trim().is_empty() && caret == Some((1, 0));
        let top = after.first().is_some_and(|p| (p.1 - 30.0).abs() < 1.0 && (p.0 - 30.0).abs() < 1.0);
        // Its second column (x 307) and the linked frame (y 230).
        let second_col = after.iter().any(|p| (p.0 - 307.0).abs() < 2.0 && (p.1 - 30.0).abs() < 1.0);
        let linked = after.iter().any(|p| (p.1 - 230.0).abs() < 1.0);
        let moved = before.first().zip(after.first()).is_some_and(|(b, a)| b.1 > a.1 + 20.0);
        let _ = frames;
        out.push((format!("borrar todo el texto antes y después de una tabla: sube al principio del marco y sigue en la otra columna y en el marco enlazado (antes {before:?}, después {after:?})"), kept && top && second_col && linked && moved));
    }
    // ⌫, ⌦ and typing beside a table.
    {
        use crate::textedit::{backspace, delete_forward, delete_range, insert_text};
        let cf = CharFmt::default();
        let story = || {
            let mut t = Para::new("", "[Párrafo básico]", cf.clone(), ParaFmt::default());
            t.anchor = Some(7);
            Story::new(1, vec![Para::new("Antes", "[Párrafo básico]", cf.clone(), ParaFmt::default()), t, Para::new("Después", "[Párrafo básico]", cf.clone(), ParaFmt::default())], vec![])
        };
        let texts = |s: &Story| s.paras.iter().map(|p| if p.anchor.is_some() { "T".to_string() } else { p.text.clone() }).collect::<Vec<_>>();
        // The text before it deleted, then ⌫ on the empty line: the table comes up to the top.
        let mut s = story();
        let at = delete_range(&mut s, (0, 0), (0, 5));
        let emptied = texts(&s) == ["", "T", "Después"] && at == (0, 0);
        let at = backspace(&mut s, at, false, false);
        let up = texts(&s) == ["T", "Después"] && at == (1, 0);
        // ⌫ just after it and ⌦ just before it pass over it: it stays.
        let mut s = story();
        let back = backspace(&mut s, (2, 0), false, false) == (0, 5) && texts(&s) == ["Antes", "T", "Después"];
        let fwd = delete_forward(&mut s, (0, 5)) == (2, 0) && texts(&s) == ["Antes", "T", "Después"];
        // A choice across it: the letters go, it stays between what's left.
        let mut s = story();
        let across = delete_range(&mut s, (0, 2), (2, 3)) == (0, 2) && texts(&s) == ["An", "T", "pués"];
        // Typed with the caret on it: a paragraph of its own after it.
        let mut s = story();
        let typed = insert_text(&mut s, (1, 0), "x", &cf) == (2, 1) && texts(&s) == ["Antes", "T", "x", "Después"];
        out.push((format!("borrar y escribir junto a una tabla en el texto: se queda en el flujo (línea vacía {emptied}, ⌫ la sube {up}, ⌫ {back}, ⌦ {fwd}, a través {across}, escribir {typed})"), emptied && up && back && fwd && across && typed));
    }
    // The editor's lines: every caret place of the text found again from its own place.
    {
        let cf = CharFmt { family: crate::text::DEFAULT_FAMILY.into(), size: 11.0, ..CharFmt::default() };
        let p = |t: &str| Para::new(t, "[Párrafo básico]", cf.clone(), ParaFmt::default());
        let mut obj = p("");
        obj.anchor = Some(99);
        let paras = vec![
            p("Un párrafo largo que ocupa varias líneas en el editor de historias, para que se parta al llegar al borde del texto una y otra vez."),
            p("Con\tuna tabulación y un salto de línea\u{2028}forzado, una nota\u{F0001} y un campo \u{E010}."),
            obj,
            p(""),
            p("Fin."),
        ];
        let mut doc = plain_doc("Editor", 300.0, 300.0, Unit::Pt);
        doc.stories.push(Story::new(5, paras, vec![]));
        let tab = DocTab::new(doc, None);
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx);
        let mut bad: Vec<(usize, usize, Option<(usize, usize)>)> = vec![];
        let mut n_lines = 0;
        for _ in 0..2 {
            bad.clear();
            let mut frame_out = ctx.run_ui(Default::default(), |ui| {
                let Some(story) = tab.doc.story(5) else { return };
                let v = View { pal: crate::theme::Pal::new(false), tab: &tab, story, sid: 5, layout: None, notes: HashMap::new(), overset: None, depth: HashMap::new(), spell_on: false, hidden: false, k: 1.0, unit: Unit::Pt, now: 0.0, has_caret: true };
                let (_, lines, _) = layout_blocks(ui, &v, 15.0, 300.0);
                n_lines = lines.len();
                for (pi, para) in story.paras.iter().enumerate() {
                    if para.anchor.is_some() {
                        continue;
                    }
                    for ch in 0..=para.len() {
                        let found = line_of(&lines, (pi, ch)).map(|li| {
                            let l = &lines[li];
                            hit(&lines, story, Pos2::new(x_of(l, ch), (l.top + l.bottom) / 2.0))
                        });
                        let back = found.flatten();
                        if back != Some((pi, ch)) {
                            bad.push((pi, ch, back));
                        }
                    }
                }
            });
            // No window takes the font textures: they are let go on purpose.
            frame_out.textures_delta.clear();
        }
        out.push((format!("Editor de historias: cada posición del texto se encuentra de nuevo desde su sitio en sus líneas ({n_lines} líneas, fallos {:?})", bad.iter().take(4).collect::<Vec<_>>()), bad.is_empty() && n_lines >= 7));
    }
    // Where the text stops fitting its frame.
    {
        let mut results = vec![];
        for h in [40.0, 400.0] {
            let mut doc = plain_doc("Desbordado", 300.0, 500.0, Unit::Pt);
            let cf = CharFmt { family: crate::text::DEFAULT_FAMILY.into(), size: 12.0, ..CharFmt::default() };
            let paras = vec![Para::new(TEXT_A, "[Párrafo básico]", cf.clone(), ParaFmt::default()), Para::new(TEXT_B, "[Párrafo básico]", cf.clone(), ParaFmt::default()), Para::new(TEXT_C, "[Párrafo básico]", cf, ParaFmt::default())];
            let (node, sid) = crate::sample::text_node(&mut doc, "Marco", 10.0, 10.0, 200.0, h, paras, 1);
            if let Some(l) = doc.pages[0].layers.first_mut() {
                l.children.push(node);
            }
            let mut tab = DocTab::new(doc, None);
            tab.touch();
            tab.relayout(fonts);
            let (Some(s), Some(l)) = (tab.doc.story(sid), tab.layouts.get(&sid)) else {
                results.push(None);
                continue;
            };
            let at = overset_start(&tab.doc, s, l);
            // The last letter set is just before it.
            let set_last = l.frames.iter().flat_map(|f| f.lines.iter()).map(|ln| (ln.para, ln.end)).max();
            results.push(Some((at, set_last)));
        }
        let ok = matches!(results.first(), Some(Some((Some(at), Some(last)))) if *at == *last || (at.1 == 0 && at.0 == last.0 + 1)) && matches!(results.get(1), Some(Some((None, _))));
        out.push((format!("Editor de historias: dónde deja de caber el texto ({results:?})"), ok));
    }
    out
}
