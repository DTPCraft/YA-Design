//! Editing text on the canvas: typing, deleting, new paragraphs, moving the caret by character,
//! word, line and paragraph, selecting, copy, cut and paste; and applying character formats,
//! paragraph formats and styles to the selection (or to whole frames when they are selected).

use crate::app::App;
use crate::model::*;
use eframe::egui;

type Pos = (usize, usize);

pub fn story_text(s: &Story, a: Pos, b: Pos) -> String {
    let (a, b) = if a <= b { (a, b) } else { (b, a) };
    let mut out = String::new();
    for pi in a.0..=b.0.min(s.paras.len().saturating_sub(1)) {
        let p = &s.paras[pi];
        let chars: Vec<char> = p.text.chars().collect();
        let from = if pi == a.0 { a.1.min(chars.len()) } else { 0 };
        let to = if pi == b.0 { b.1.min(chars.len()) } else { chars.len() };
        out.extend(&chars[from..to.max(from)]);
        if pi != b.0 {
            out.push('\n');
        }
    }
    out
}

/// Whether paragraph `pi` is an object anchored in the text (a table, a picture) rather than
/// text: it has no letters, and the caret never rests in it.
pub fn is_object(s: &Story, pi: usize) -> bool {
    s.paras.get(pi).is_some_and(|p| p.anchor.is_some())
}

/// The first text paragraph from `pi` on (objects anchored in the text passed over), without
/// making one.
pub fn next_text(s: &Story, pi: usize) -> Option<Pos> {
    (pi..s.paras.len()).find(|&i| !is_object(s, i)).map(|i| (i, 0))
}

/// The end of the last text paragraph before paragraph `pi` (objects passed over).
pub fn text_before(s: &Story, pi: usize) -> Option<Pos> {
    (0..pi.min(s.paras.len())).rev().find(|&i| !is_object(s, i)).map(|i| (i, s.paras[i].len()))
}

/// The first text paragraph from `pi` on; when the story ends with objects, an empty paragraph is
/// made after them (there's always somewhere to type after a table).
pub fn text_from(s: &mut Story, pi: usize) -> Pos {
    if let Some(p) = next_text(s, pi) {
        return p;
    }
    let p = blank_near(s, pi);
    s.paras.push(p);
    (s.paras.len() - 1, 0)
}

/// Where a caret in an object's paragraph goes: the text after it, else the text before it.
pub fn settle(s: &Story, at: Pos) -> Pos {
    if s.paras.is_empty() {
        return (0, 0);
    }
    let at = (at.0.min(s.paras.len() - 1), at.1.min(s.paras[at.0.min(s.paras.len() - 1)].len()));
    if !is_object(s, at.0) {
        return at;
    }
    next_text(s, at.0).or_else(|| text_before(s, at.0)).unwrap_or(at)
}

/// An empty text paragraph in the format of the text nearest to paragraph `pi`.
fn blank_near(s: &Story, pi: usize) -> Para {
    let last = s.paras.len().saturating_sub(1);
    let src = (0..=pi.min(last)).rev().find(|&i| !is_object(s, i)).or_else(|| (pi..s.paras.len()).find(|&i| !is_object(s, i)));
    let mut p = match src.or(s.paras.get(pi.min(last)).map(|_| pi.min(last))) {
        Some(i) => s.paras[i].clone(),
        None => Para::new("", "[Párrafo básico]", CharFmt::default(), ParaFmt::default()),
    };
    let f = p.fmt_at(0).clone();
    p.text.clear();
    p.runs = vec![Run { len: 0, fmt: f }];
    p.anchor = None;
    p
}

/// Deletes a..b; returns where the caret goes. Objects anchored in the text (tables, pictures)
/// are never deleted with the letters: they stay in the flow where the deleted text was, so they
/// move up with the text and go on flowing through columns and frames. A paragraph is never
/// merged into an object's either.
pub fn delete_range(s: &mut Story, a: Pos, b: Pos) -> Pos {
    let (a, b) = if a <= b { (a, b) } else { (b, a) };
    if a == b || s.paras.is_empty() {
        return a;
    }
    let b = if b.0 >= s.paras.len() { (s.paras.len() - 1, s.paras[s.paras.len() - 1].len()) } else { b };
    if a.0 >= b.0 {
        if a.0 == b.0 && !is_object(s, a.0) {
            s.paras[a.0].delete(a.1, b.1);
        }
        return a;
    }
    let kept: Vec<Para> = (a.0..=b.0).filter(|&i| is_object(s, i)).map(|i| s.paras[i].clone()).collect();
    if kept.is_empty() {
        let len_a = s.paras[a.0].len();
        s.paras[a.0].delete(a.1, len_a);
        let mut tail = s.paras[b.0].clone();
        tail.delete(0, b.1);
        s.paras.drain(a.0 + 1..=b.0);
        s.paras[a.0].append(tail);
        return a;
    }
    // The text left before a (in a's paragraph) and after b (in b's), with the objects that were
    // between them in their place.
    let head = (!is_object(s, a.0)).then(|| {
        let mut p = s.paras[a.0].clone();
        let n = p.len();
        p.delete(a.1, n);
        p
    });
    let tail = (!is_object(s, b.0)).then(|| {
        let mut p = s.paras[b.0].clone();
        p.delete(0, b.1);
        p
    });
    let mut repl: Vec<Para> = vec![];
    let mut caret = None;
    // The first paragraph stays while it keeps some text; emptied from its start (its mark taken
    // too), it goes, and the object comes up in its place.
    if let Some(h) = head.filter(|h| h.len() > 0) {
        caret = Some((a.0, h.len()));
        repl.push(h);
    }
    repl.extend(kept);
    let after = a.0 + repl.len();
    if let Some(t) = tail {
        repl.push(t);
    }
    s.paras.splice(a.0..=b.0, repl);
    caret.unwrap_or_else(|| text_from(s, after))
}

/// ⌫ with nothing chosen: the letter before the caret (`word`, ⌥: the word; `line`, ⌘: back to
/// the paragraph's start), or the paragraph's mark. An object before the paragraph stays (the
/// caret goes on to the text before it); an empty first line before one goes, so the object
/// comes up to the top. Returns where the caret goes.
pub fn backspace(s: &mut Story, a: Pos, word: bool, line: bool) -> Pos {
    if s.paras.is_empty() {
        return a;
    }
    let a = (a.0.min(s.paras.len() - 1), a.1.min(s.paras[a.0.min(s.paras.len() - 1)].len()));
    if a.1 > 0 {
        let from = if word {
            let c: Vec<char> = s.paras[a.0].text.chars().collect();
            let mut i = a.1;
            while i > 0 && !is_word(c[i - 1]) {
                i -= 1;
            }
            while i > 0 && is_word(c[i - 1]) {
                i -= 1;
            }
            i
        } else if line {
            0
        } else {
            a.1 - 1
        };
        return delete_range(s, (a.0, from), a);
    }
    if a.0 > 0 {
        if is_object(s, a.0 - 1) {
            return text_before(s, a.0).unwrap_or(a);
        }
        let prev_len = s.paras[a.0 - 1].len();
        return delete_range(s, (a.0 - 1, prev_len), a);
    }
    if s.paras[0].len() == 0 && !is_object(s, 0) && is_object(s, 1) {
        s.paras.remove(0);
        return text_from(s, 0);
    }
    a
}

/// ⌦ with nothing chosen: the letter after the caret, or the paragraph's mark. An object after
/// the paragraph stays (the caret goes on past it); an empty line before it goes, so it comes up.
pub fn delete_forward(s: &mut Story, a: Pos) -> Pos {
    if s.paras.is_empty() {
        return a;
    }
    let a = (a.0.min(s.paras.len() - 1), a.1);
    if a.1 < s.paras[a.0].len() {
        return delete_range(s, a, (a.0, a.1 + 1));
    }
    if a.0 + 1 >= s.paras.len() {
        return a;
    }
    if is_object(s, a.0 + 1) {
        if s.paras[a.0].len() == 0 && !is_object(s, a.0) {
            s.paras.remove(a.0);
            return text_before(s, a.0).unwrap_or_else(|| text_from(s, a.0));
        }
        return text_from(s, a.0 + 1);
    }
    delete_range(s, a, (a.0 + 1, 0))
}

/// Inserts text (newlines start paragraphs); returns the caret after it.
pub fn insert_text(s: &mut Story, at: Pos, text: &str, fmt: &CharFmt) -> Pos {
    if s.paras.is_empty() {
        s.paras.push(Para::new("", "[Párrafo básico]", fmt.clone(), ParaFmt::default()));
    }
    // Typed letters are never an anchored object's character, whatever the caret's format.
    let plain;
    let fmt = if fmt.inline.is_some() {
        plain = CharFmt { inline: None, ..fmt.clone() };
        &plain
    } else {
        fmt
    };
    let mut pos = (at.0.min(s.paras.len() - 1), at.1);
    // Never into an object anchored in the text: the letters go in a paragraph of their own
    // after it.
    if is_object(s, pos.0) && !text.is_empty() {
        let p = blank_near(s, pos.0);
        s.paras.insert(pos.0 + 1, p);
        pos = (pos.0 + 1, 0);
    }
    let parts: Vec<&str> = text.split('\n').collect();
    for (i, part) in parts.iter().enumerate() {
        let part = part.trim_end_matches('\r');
        if i > 0 {
            let tail = s.paras[pos.0].split(pos.1);
            s.paras.insert(pos.0 + 1, tail);
            pos = (pos.0 + 1, 0);
        }
        if !part.is_empty() {
            s.paras[pos.0].insert(pos.1, part, fmt.clone());
            pos.1 += part.chars().count();
        }
    }
    pos
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '\''
}

impl App {
    /// Keys and typed text go to the text being edited. Returns true when it took them.
    pub fn text_keys(&mut self, ctx: &egui::Context) -> bool {
        let Some(tab) = self.tab() else { return false };
        if tab.text.is_none() || ctx.egui_wants_keyboard_input() {
            return false;
        }
        let events = ctx.input(|i| i.events.clone());
        for ev in events {
            match ev {
                egui::Event::Text(t) => {
                    if !t.chars().any(|c| c.is_control()) {
                        self.type_text(&t);
                        // Autocorrect (Revisión ▸ Corrección automática) after each letter typed.
                        if let (Some(c), 1) = (t.chars().next(), t.chars().count()) {
                            crate::review::after_typed(self, c);
                        }
                    }
                }
                egui::Event::Ime(egui::ImeEvent::Commit(t)) => {
                    if !t.is_empty() && !t.chars().any(|c| c.is_control()) {
                        self.type_text(&t);
                        if let (Some(c), 1) = (t.chars().next(), t.chars().count()) {
                            crate::review::after_typed(self, c);
                        }
                    }
                }
                // Rich text on the clipboard (a glyph copied with its font, text from another
                // app) comes in with its fonts; plain text in the caret's format.
                egui::Event::Paste(t) => {
                    // Nothing to paste (a Paste key with no text on the clipboard) leaves the text as it is.
                    if t.is_empty() {
                        continue;
                    }
                    if let Some(tb) = self.table_from_paste(&t) {
                        self.anchor_table_in_text(tb, "Tabla pegada");
                        continue;
                    }
                    match crate::richtext::read_clipboard().filter(|r| crate::richtext::plain(r).replace("\r\n", "\n").trim() == t.replace("\r\n", "\n").trim()) {
                        Some(runs) => self.paste_rich(&runs),
                        None => self.type_text(&t.replace("\r\n", "\n")),
                    }
                }
                egui::Event::Copy => self.text_copy(ctx, false),
                egui::Event::Cut => self.text_copy(ctx, true),
                egui::Event::Key { key, pressed: true, modifiers, .. } => self.text_key(key, modifiers),
                _ => {}
            }
        }
        true
    }

    /// A table to paste in the text being typed: the table copied in YA! Design (its cells on the
    /// clipboard as text are `t`), or an HTML table from a spreadsheet or a web page. Only into a
    /// text frame.
    pub(crate) fn table_from_paste(&self, t: &str) -> Option<TableData> {
        let tab = self.tab()?;
        let te = tab.text.as_ref()?;
        if !matches!(tab.doc.get(te.node).map(|n| &n.kind), Some(Kind::Text(td)) if td.kind == TextKind::Frame) {
            return None;
        }
        let copied = match self.clipboard.as_slice() {
            [Node { kind: Kind::Shape(ShapeData { geom: Geom::Table(tb), .. }), .. }] => Some((**tb).clone()),
            _ => None,
        };
        if let Some(tb) = copied.filter(|tb| tb.to_tsv().trim() == t.replace("\r\n", "\n").trim()) {
            return Some(tb);
        }
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        {
            let html = arboard::Clipboard::new().ok()?.get().html().ok()?;
            return TableData::from_html(&html).filter(|tb| tb.rows * tb.cols >= 2);
        }
        #[allow(unreachable_code)]
        None
    }

    fn snapshot_typing(&mut self) {
        let Some(tab) = self.tab_mut() else { return };
        if !tab.typing_snap {
            tab.snapshot("Escribir");
            tab.typing_snap = true;
        }
    }

    pub fn type_text(&mut self, t: &str) {
        self.snapshot_typing();
        let Some(tab) = self.tab_mut() else { return };
        let Some(te) = tab.text.clone() else { return };
        let Some(s) = tab.doc.story_mut(te.story) else { return };
        let (a, b) = te.range();
        let at = delete_range(s, a, b);
        let fmt = s.paras.get(at.0).map(|p| p.typing_fmt(at.1)).unwrap_or_default();
        let end = insert_text(s, at, t, &fmt);
        if let Some(e) = tab.text.as_mut() {
            e.caret = end;
            e.anchor = end;
        }
        tab.touch();
    }

    /// Rich text pasted at the caret, as design apps paste it: each piece in its own font (and
    /// bold or italic), at the caret's size.
    pub fn paste_rich(&mut self, runs: &[crate::richtext::RichRun]) {
        self.snapshot_typing();
        let pieces: Vec<(String, Option<(String, String)>)> = runs.iter().map(|r| (r.text.replace("\r\n", "\n"), r.font.as_deref().and_then(|f| crate::richtext::resolve_font(&self.fonts, f, r.bold, r.italic)))).collect();
        let Some(tab) = self.tab_mut() else { return };
        let Some(te) = tab.text.clone() else { return };
        let Some(s) = tab.doc.story_mut(te.story) else { return };
        let (a, b) = te.range();
        let mut at = delete_range(s, a, b);
        let base = s.paras.get(at.0).map(|p| p.typing_fmt(at.1)).unwrap_or_default();
        for (text, font) in pieces {
            let mut fmt = base.clone();
            if let Some((family, style)) = font {
                fmt.family = family;
                fmt.style = style;
            }
            at = insert_text(s, at, &text, &fmt);
        }
        if let Some(e) = tab.text.as_mut() {
            e.caret = at;
            e.anchor = at;
        }
        tab.touch();
    }

    fn text_copy(&mut self, ctx: &egui::Context, cut: bool) {
        let Some(tab) = self.tab() else { return };
        let Some(te) = tab.text.clone() else { return };
        if !te.has_sel() {
            return;
        }
        if let Some(s) = tab.doc.story(te.story) {
            ctx.copy_text(story_text(s, te.caret, te.anchor));
        }
        if cut {
            self.snapshot_typing();
            let tab = self.tab_mut().unwrap();
            if let Some(s) = tab.doc.story_mut(te.story) {
                let at = delete_range(s, te.caret, te.anchor);
                if let Some(e) = tab.text.as_mut() {
                    e.caret = at;
                    e.anchor = at;
                }
            }
            tab.touch();
        }
    }

    fn text_key(&mut self, key: egui::Key, m: egui::Modifiers) {
        use egui::Key;
        let Some(tab) = self.tab() else { return };
        let Some(te) = tab.text.clone() else { return };
        let Some(story) = tab.doc.story(te.story).cloned() else { return };
        let plen = |p: usize| story.paras.get(p).map(|x| x.len()).unwrap_or(0);
        let chars = |p: usize| -> Vec<char> { story.paras.get(p).map(|x| x.text.chars().collect()).unwrap_or_default() };
        let mut caret = te.caret;
        let mut moved = true;
        match key {
            Key::Escape => {
                let id = te.node;
                let tab = self.tab_mut().unwrap();
                tab.text = None;
                tab.sel = vec![id];
                self.set_tool(crate::tools::Tool::Move);
                return;
            }
            Key::ArrowLeft => {
                if te.has_sel() && !m.shift {
                    caret = te.range().0;
                } else if m.command {
                    caret.1 = 0;
                } else if caret.1 > 0 {
                    if m.alt {
                        let c = chars(caret.0);
                        let mut i = caret.1;
                        while i > 0 && !is_word(c[i - 1]) {
                            i -= 1;
                        }
                        while i > 0 && is_word(c[i - 1]) {
                            i -= 1;
                        }
                        caret.1 = i;
                    } else {
                        caret.1 -= 1;
                    }
                } else if let Some(p) = text_before(&story, caret.0) {
                    // Tables in the text are passed over.
                    caret = p;
                }
            }
            Key::ArrowRight => {
                if te.has_sel() && !m.shift {
                    caret = te.range().1;
                } else if m.command {
                    caret.1 = plen(caret.0);
                } else if caret.1 < plen(caret.0) {
                    if m.alt {
                        let c = chars(caret.0);
                        let mut i = caret.1;
                        while i < c.len() && !is_word(c[i]) {
                            i += 1;
                        }
                        while i < c.len() && is_word(c[i]) {
                            i += 1;
                        }
                        caret.1 = i;
                    } else {
                        caret.1 += 1;
                    }
                } else if let Some(p) = next_text(&story, caret.0 + 1) {
                    caret = p;
                }
            }
            Key::ArrowUp | Key::ArrowDown => {
                let up = key == Key::ArrowUp;
                if m.command {
                    caret = if up { next_text(&story, 0).unwrap_or((0, 0)) } else { text_before(&story, story.paras.len()).unwrap_or((story.paras.len() - 1, plen(story.paras.len() - 1))) };
                } else if let Some(l) = tab.layouts.get(&te.story) {
                    if let Some((fid, x, top, bottom)) = l.caret(caret.0, caret.1) {
                        let probe = kurbo::Point::new(x, if up { top - 2.0 } else { bottom + 2.0 });
                        let same_frame_has = l.frame(fid).map(|f| f.lines.iter().any(|ln| if up { ln.bottom <= top + 0.5 } else { ln.top >= bottom - 0.5 })).unwrap_or(false);
                        if same_frame_has {
                            if let Some(c) = l.hit(fid, probe) {
                                caret = c;
                            }
                        } else if up {
                            caret = match text_before(&story, caret.0) {
                                Some((p, len)) => (p, len.min(caret.1)),
                                None => (caret.0, 0),
                            };
                        } else if let Some((p, _)) = next_text(&story, caret.0 + 1) {
                            caret = (p, plen(p).min(caret.1));
                        } else {
                            caret.1 = plen(caret.0);
                        }
                    }
                }
            }
            Key::Home => caret.1 = 0,
            Key::End => caret.1 = plen(caret.0),
            Key::A if m.command => {
                let last = story.paras.len().saturating_sub(1);
                let tab = self.tab_mut().unwrap();
                if let Some(e) = tab.text.as_mut() {
                    e.anchor = (0, 0);
                    e.caret = (last, plen(last));
                }
                return;
            }
            Key::B if m.command => {
                self.toggle_style_word("Bold");
                return;
            }
            Key::I if m.command => {
                self.toggle_style_word("Italic");
                return;
            }
            Key::U if m.command => {
                let on = !self.tab().and_then(|t| t.text.as_ref().and_then(|e| t.doc.story(e.story).map(|s| s.paras.get(e.caret.0).map(|p| p.typing_fmt(e.caret.1).underline).unwrap_or(false)))).unwrap_or(false);
                self.format_text("Subrayado", &move |f| f.underline = on);
                return;
            }
            Key::Backspace | Key::Delete => {
                self.snapshot_typing();
                let tab = self.tab_mut().unwrap();
                let Some(s) = tab.doc.story_mut(te.story) else { return };
                let (a, b) = te.range();
                // Tables anchored in the text stay in the flow (textedit's delete_range).
                let at = if a != b {
                    delete_range(s, a, b)
                } else if key == Key::Backspace {
                    backspace(s, a, m.alt, m.command)
                } else {
                    delete_forward(s, a)
                };
                if let Some(e) = tab.text.as_mut() {
                    e.caret = at;
                    e.anchor = at;
                }
                tab.touch();
                return;
            }
            Key::Enter => {
                if m.shift {
                    self.type_text("\u{2028}");
                } else {
                    self.type_text("\n");
                    // The next paragraph takes the style's "next style".
                    let tab = self.tab_mut().unwrap();
                    if let Some(te) = tab.text.clone() {
                        let prev_style = tab.doc.story(te.story).and_then(|s| s.paras.get(te.caret.0.saturating_sub(1))).map(|p| p.style.clone());
                        let next = prev_style.and_then(|n| tab.doc.para_style(&n)).and_then(|st| st.next.clone()).filter(|n| Some(n) != tab.doc.story(te.story).and_then(|s| s.paras.get(te.caret.0.saturating_sub(1))).map(|p| &p.style));
                        if let Some(next) = next {
                            if let Some(st) = tab.doc.para_style(&next).cloned() {
                                if let Some(p) = tab.doc.story_mut(te.story).and_then(|s| s.paras.get_mut(te.caret.0)) {
                                    if p.text.is_empty() {
                                        p.style = st.name.clone();
                                        p.fmt = st.para.clone();
                                        for r in &mut p.runs {
                                            r.fmt = st.char.clone();
                                        }
                                    }
                                }
                                tab.touch();
                            }
                        }
                    }
                }
                return;
            }
            Key::Tab => {
                self.type_text("\t");
                return;
            }
            _ => {
                moved = false;
            }
        }
        if moved {
            let tab = self.tab_mut().unwrap();
            if let Some(e) = tab.text.as_mut() {
                e.caret = caret;
                if !m.shift {
                    e.anchor = caret;
                }
            }
            tab.typing_snap = false;
        }
    }

    pub(crate) fn toggle_style_word(&mut self, word: &str) {
        let Some(tab) = self.tab() else { return };
        let cur = tab.text.as_ref().and_then(|e| tab.doc.story(e.story).and_then(|s| s.paras.get(e.caret.0)).map(|p| p.typing_fmt(e.caret.1).style)).unwrap_or_default();
        let has = cur.to_lowercase().contains(&word.to_lowercase());
        let new_style = if has {
            let s = cur.replace(word, "").replace("  ", " ").trim().to_string();
            if s.is_empty() {
                "Regular".to_string()
            } else {
                s
            }
        } else if cur == "Regular" || cur == "Roman" || cur == "Book" {
            word.to_string()
        } else if word == "Bold" {
            format!("Bold {}", cur.replace("Regular", "")).trim().to_string()
        } else {
            format!("{} {}", cur, word).trim().to_string()
        };
        self.format_text(if word == "Bold" { "Negrita" } else { "Cursiva" }, &move |f| f.style = new_style.clone());
    }

    pub fn select_word(&mut self) {
        let Some(tab) = self.tab_mut() else { return };
        let Some(te) = tab.text.clone() else { return };
        let Some(p) = tab.doc.story(te.story).and_then(|s| s.paras.get(te.caret.0)) else { return };
        let chars: Vec<char> = p.text.chars().collect();
        let mut a = te.caret.1.min(chars.len());
        let mut b = a;
        while a > 0 && is_word(chars[a - 1]) {
            a -= 1;
        }
        while b < chars.len() && is_word(chars[b]) {
            b += 1;
        }
        if let Some(t) = tab.text.as_mut() {
            t.anchor = (te.caret.0, a);
            t.caret = (te.caret.0, b);
        }
    }

    /// The paragraphs (story, indices) the paragraph commands work on.
    pub(crate) fn target_paras(&self) -> Vec<(u64, Vec<usize>)> {
        let Some(tab) = self.tab() else { return vec![] };
        if let Some(te) = &tab.text {
            let (a, b) = te.range();
            return vec![(te.story, (a.0..=b.0).collect())];
        }
        let mut out: Vec<(u64, Vec<usize>)> = vec![];
        for id in &tab.sel {
            if let Some(n) = tab.doc.get(*id) {
                n.walk(&mut |c| {
                    if let Kind::Text(t) = &c.kind {
                        if let Some(s) = tab.doc.story(t.story) {
                            if !out.iter().any(|(sid, _)| *sid == s.id) {
                                out.push((s.id, (0..s.paras.len()).collect()));
                            }
                        }
                    }
                });
            }
        }
        out
    }

    /// Applies a character format change to the text selection, the caret's paragraph, or whole
    /// selected frames; with no text at all it becomes the default for new text.
    pub fn format_text(&mut self, label: &str, f: &dyn Fn(&mut CharFmt)) {
        self.format_text_with(label, f, false)
    }

    /// `format_text`; `live` makes changes one right after another (a slider being dragged) one
    /// step to undo.
    pub fn format_text_with(&mut self, label: &str, f: &dyn Fn(&mut CharFmt), live: bool) {
        let Some(tab) = self.tab() else {
            f(&mut self.text_fmt);
            return;
        };
        let targets = self.target_paras();
        if targets.is_empty() {
            f(&mut self.text_fmt);
            return;
        }
        let te = tab.text.clone();
        let apply = |tab: &mut crate::app::DocTab| {
            for (sid, paras) in targets {
                let Some(s) = tab.doc.story_mut(sid) else { continue };
                match &te {
                    Some(e) if e.has_sel() => {
                        let (a, b) = e.range();
                        for pi in a.0..=b.0 {
                            let Some(p) = s.paras.get_mut(pi) else { continue };
                            let from = if pi == a.0 { a.1 } else { 0 };
                            let to = if pi == b.0 { b.1 } else { p.len() };
                            p.format_range(from, to, f);
                        }
                    }
                    _ => {
                        for pi in paras {
                            if let Some(p) = s.paras.get_mut(pi) {
                                let n = p.len();
                                p.format_range(0, n, f);
                            }
                        }
                    }
                }
            }
        };
        if live {
            self.live_edit(label, apply);
        } else {
            self.edit(label, apply);
        }
        if let Some(tab) = self.tab_mut() {
            tab.typing_snap = false;
        }
    }

    /// Shows the text that would change with `family` and `style` before choosing them (the font
    /// under the pointer in the font list), without touching the history; `end_font_preview`
    /// puts the text back.
    pub fn preview_font(&mut self, family: &str, style: &str) {
        let targets = self.target_paras();
        let active = self.active;
        let Some(tab) = self.docs.get_mut(active) else { return };
        if targets.is_empty() {
            return;
        }
        match &self.font_preview {
            Some((i, _, shown)) if *i == active && shown == family => return,
            Some((i, saved, _)) if *i == active => tab.doc.stories = saved.clone(),
            _ => self.font_preview = Some((active, tab.doc.stories.clone(), String::new())),
        }
        let te = tab.text.clone();
        let (fam, sty) = (family.to_string(), style.to_string());
        let f = |c: &mut CharFmt| {
            c.family = fam.clone();
            c.style = sty.clone();
        };
        for (sid, paras) in targets {
            let Some(s) = tab.doc.story_mut(sid) else { continue };
            match &te {
                Some(e) if e.has_sel() => {
                    let (a, b) = e.range();
                    for pi in a.0..=b.0 {
                        let Some(p) = s.paras.get_mut(pi) else { continue };
                        let from = if pi == a.0 { a.1 } else { 0 };
                        let to = if pi == b.0 { b.1 } else { p.len() };
                        p.format_range(from, to, &f);
                    }
                }
                _ => {
                    for pi in paras {
                        if let Some(p) = s.paras.get_mut(pi) {
                            let n = p.len();
                            p.format_range(0, n, &f);
                        }
                    }
                }
            }
        }
        tab.touch();
        if let Some(p) = &mut self.font_preview {
            p.2 = family.to_string();
        }
    }

    /// Puts back the text shown with a font that wasn't chosen.
    pub fn end_font_preview(&mut self) {
        if let Some((i, saved, _)) = self.font_preview.take() {
            if let Some(tab) = self.docs.get_mut(i) {
                tab.doc.stories = saved;
                tab.touch();
            }
        }
    }

    /// Lets go of the fonts loaded while choosing one (each family shown on the text) that no
    /// open document uses: they would stay in memory otherwise.
    pub fn release_unused_fonts(&mut self, also: Option<&str>) {
        let mut keep: std::collections::HashSet<String> = std::collections::HashSet::new();
        keep.insert(crate::text::DEFAULT_FAMILY.to_string());
        if let Some(f) = also {
            keep.insert(f.to_string());
        }
        keep.insert(self.text_fmt.family.clone());
        for tab in &self.docs {
            for s in &tab.doc.stories {
                for p in &s.paras {
                    for r in &p.runs {
                        keep.insert(r.fmt.family.clone());
                    }
                }
            }
        }
        self.fonts.release_unused(&keep);
    }

    /// The text styles menu, on the text at the caret or selected: 0 a new paragraph style
    /// from it, 1 its paragraph style takes its format, 2 its paragraph style deleted (its text
    /// keeps its look), 3 its overrides cleared (the style applied again), 4 a new character style
    /// from it, 5 its character style takes its format, 6 its character style deleted.
    pub fn text_style_action(&mut self, k: u8, now: f64) {
        let Some((pf, style)) = self.current_para() else {
            self.notify("Haz clic en un texto o selecciona un marco de texto.", now);
            return;
        };
        let cf = self.current_char_fmt();
        match k {
            // A new style: its window first, with the text's format, a free name and the style it
            // comes from as its base; accepted, the text takes it.
            0 => {
                let _ = (pf, style);
                self.open_para_style_editor(None, true);
            }
            1 => {
                let (s, c, p) = (style.clone(), CharFmt { char_style: None, ..cf }, pf);
                self.edit("Actualizar estilo de párrafo", |t| {
                    if let Some(st) = t.doc.para_styles.iter_mut().find(|x| x.name == s) {
                        st.char = c.clone();
                        st.para = p.clone();
                    }
                });
                self.apply_para_style(&style);
            }
            2 => {
                if style.starts_with('[') {
                    self.notify("El estilo básico no se puede eliminar.", now);
                    return;
                }
                let s = style.clone();
                self.edit("Eliminar estilo de párrafo", |t| {
                    t.doc.para_styles.retain(|x| x.name != s);
                    for story in &mut t.doc.stories {
                        for p in &mut story.paras {
                            if p.style == s {
                                p.style = "[Párrafo básico]".into();
                            }
                        }
                    }
                });
            }
            3 => self.apply_para_style(&style),
            4 => {
                let taken: Vec<String> = self.tab().map(|t| t.doc.char_styles.iter().map(|s| s.name.clone()).collect()).unwrap_or_default();
                let name = crate::textstyles::free_name("Estilo de carácter", &taken);
                let cs = CharStyle::from_fmt(&name, &cf);
                self.dialog = Some(crate::dialogs::Dialog::Text(Box::new(crate::textdialogs::TextDialog::CharStyle { orig: String::new(), st: Box::new(cs) })));
            }
            5 | 6 => {
                let Some(name) = cf.char_style.clone() else {
                    self.notify("El texto no tiene estilo de carácter.", now);
                    return;
                };
                if k == 5 {
                    let c = cf.clone();
                    self.edit("Actualizar estilo de carácter", |t| {
                        if let Some(cs) = t.doc.char_styles.iter_mut().find(|x| x.name == name) {
                            *cs = CharStyle { based_on: cs.based_on.clone(), ..CharStyle::from_fmt(&cs.name, &c) };
                        }
                    });
                } else {
                    self.edit("Eliminar estilo de carácter", |t| t.doc.char_styles.retain(|x| x.name != name));
                    self.format_text("Eliminar estilo de carácter", &|f| f.char_style = None);
                }
            }
            _ => {}
        }
    }

    /// Formats the letter before the caret (the pair at the caret: manual kerning, as layout
    /// apps do); with a selection, the selection.
    pub fn format_before_caret(&mut self, label: &str, f: &dyn Fn(&mut CharFmt)) {
        let Some(te) = self.tab().and_then(|t| t.text.clone()) else { return };
        if te.has_sel() || te.caret.1 == 0 {
            self.format_text(label, f);
            return;
        }
        let (pi, ci) = te.caret;
        self.edit(label, |tab| {
            if let Some(p) = tab.doc.story_mut(te.story).and_then(|s| s.paras.get_mut(pi)) {
                p.format_range(ci - 1, ci, f);
            }
        });
    }

    pub fn format_para(&mut self, label: &str, f: &dyn Fn(&mut ParaFmt)) {
        let targets = self.target_paras();
        if targets.is_empty() {
            return;
        }
        self.edit(label, |tab| {
            for (sid, paras) in targets {
                if let Some(s) = tab.doc.story_mut(sid) {
                    for pi in paras {
                        if let Some(p) = s.paras.get_mut(pi) {
                            f(&mut p.fmt);
                        }
                    }
                }
            }
        });
    }

    pub fn apply_para_style(&mut self, name: &str) {
        let Some(tab) = self.tab() else { return };
        let Some(st) = tab.doc.para_style(name).cloned() else { return };
        let targets = self.target_paras();
        self.edit("Aplicar estilo de párrafo", |tab| {
            for (sid, paras) in targets {
                if let Some(s) = tab.doc.story_mut(sid) {
                    for pi in paras {
                        if let Some(p) = s.paras.get_mut(pi) {
                            p.style = st.name.clone();
                            p.fmt = st.para.clone();
                            for r in &mut p.runs {
                                r.fmt = st.char.clone();
                            }
                            p.normalize();
                        }
                    }
                }
            }
        });
    }

    pub fn apply_char_style(&mut self, name: &str) {
        let Some(tab) = self.tab() else { return };
        let Some(cs) = tab.doc.char_style(name) else { return };
        self.format_text("Aplicar estilo de carácter", &move |f| cs.apply(f));
    }

    /// The character format at the caret, or of the first selected text, or the defaults.
    pub fn current_char_fmt(&self) -> CharFmt {
        let Some(tab) = self.tab() else { return self.text_fmt.clone() };
        if let Some(te) = &tab.text {
            let (a, _) = te.range();
            if let Some(p) = tab.doc.story(te.story).and_then(|s| s.paras.get(a.0)) {
                return if te.has_sel() { p.fmt_at(a.1).clone() } else { p.typing_fmt(a.1) };
            }
        }
        for id in &tab.sel {
            if let Some(Node { kind: Kind::Text(t), .. }) = tab.doc.get(*id) {
                // The first paragraph with text (an empty first line says little).
                if let Some(p) = tab.doc.story(t.story).and_then(|s| s.paras.iter().find(|p| p.len() > 0).or(s.paras.first())) {
                    return p.fmt_at(0).clone();
                }
            }
        }
        self.text_fmt.clone()
    }

    pub fn current_para(&self) -> Option<(ParaFmt, String)> {
        let tab = self.tab()?;
        if let Some(te) = &tab.text {
            let p = tab.doc.story(te.story)?.paras.get(te.caret.0)?;
            return Some((p.fmt.clone(), p.style.clone()));
        }
        for id in &tab.sel {
            if let Some(Node { kind: Kind::Text(t), .. }) = tab.doc.get(*id) {
                if let Some(p) = tab.doc.story(t.story).and_then(|s| s.paras.first()) {
                    return Some((p.fmt.clone(), p.style.clone()));
                }
            }
        }
        None
    }

    /// Fills the selected frames' stories with placeholder text (Texto › Rellenar con texto falso).
    pub fn fill_placeholder(&mut self) {
        const LOREM: &str = "Las palabras llegan en orden y ocupan su lugar en la columna, línea a línea, hasta que el marco se llena y el texto sigue en el siguiente. Este párrafo de relleno sirve para ver la tipografía, el interlineado y el color del Lienzo antes de tener el texto definitivo.";
        let Some(tab) = self.tab() else { return };
        let ids: Vec<u64> = tab.sel.clone();
        if let Some(te) = tab.text.clone() {
            self.type_text(LOREM);
            let _ = te;
            return;
        }
        self.edit("Texto de relleno", |tab| {
            for id in ids {
                if let Some(Node { kind: Kind::Text(t), .. }) = tab.doc.get(id) {
                    let sid = t.story;
                    if let Some(s) = tab.doc.story_mut(sid) {
                        let fmt = s.paras.first().map(|p| p.fmt_at(0).clone()).unwrap_or_default();
                        let pf = s.paras.first().map(|p| (p.style.clone(), p.fmt.clone())).unwrap_or(("[Párrafo básico]".into(), ParaFmt::default()));
                        s.paras = (0..6).map(|_| Para::new(LOREM, &pf.0, fmt.clone(), pf.1.clone())).collect();
                    }
                }
            }
        });
    }

}
