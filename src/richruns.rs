//! The texts of Graph's and Chart's objects with formats by part (asked for on 2026-12-23): a
//! node's name in one type and its post in another, a chart's title in two styles. A text keeps
//! its words where it always did (a node's text, a label, a chart's title); beside them, pieces
//! that spell it letter for letter (its line breaks too), each with Draw's character fields it
//! sets over the text's own format, and each paragraph's own Párrafo fields. Written anew
//! elsewhere (a card's field, «Desde texto»), the pieces follow what stayed the same: the letters
//! kept keep their format, the new ones take the one of the letters they replace (or of the one
//! before them). Documents made before have no pieces: their texts keep one format.

use crate::model::{CharFmt, Para, ParaFmt};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::hash::{Hash, Hasher};

/// Draw's character or paragraph fields set (their names as Draw saves them; null: back to the
/// field's default).
pub type Patch = Map<String, Value>;

/// Letters of a text with the same format of their own.
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Piece {
    pub text: String,
    #[serde(skip_serializing_if = "Map::is_empty")]
    pub fmt: Patch,
}

/// A text's own formats by part: its pieces and its paragraphs' own Párrafo (by number).
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Rich {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub pieces: Vec<Piece>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub paras: Vec<Patch>,
}

// ---------------------------------------------------------------------------------------------
// Formats over formats

/// `base` with the fields of `patch` over it (a null field: back to its default).
pub fn overlay<T: Serialize + serde::de::DeserializeOwned + Clone>(base: &T, patch: &Patch) -> T {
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

/// The fields that differ from `a` to `b`, with their values in `b` (null: left out of `b`); a
/// character style's name means nothing here.
pub fn diff<T: Serialize>(a: &T, b: &T) -> Patch {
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
    out.remove("char_style");
    out
}

pub fn char_on(base: &CharFmt, patch: &Patch) -> CharFmt {
    overlay(base, patch)
}

pub fn para_on(base: &ParaFmt, patch: &Patch) -> ParaFmt {
    overlay(base, patch)
}

// ---------------------------------------------------------------------------------------------
// The pieces

/// A text's paragraphs: where each starts (in letters) and how many letters it has.
pub fn para_spans(text: &str) -> Vec<(usize, usize)> {
    let mut out = vec![];
    let mut start = 0;
    let mut n = 0;
    for c in text.chars() {
        if c == '\n' {
            out.push((start, n));
            start += n + 1;
            n = 0;
        } else {
            n += 1;
        }
    }
    out.push((start, n));
    out
}

impl Rich {
    /// Whether it sets nothing (the text in one format, as before).
    pub fn is_empty(&self) -> bool {
        self.pieces.iter().all(|p| p.fmt.is_empty()) && self.paras.iter().all(|p| p.is_empty())
    }
    /// The text its pieces spell.
    pub fn text(&self) -> String {
        self.pieces.iter().map(|p| p.text.as_str()).collect()
    }
    pub fn hash_into(&self, h: &mut impl Hasher) {
        if !self.is_empty() {
            serde_json::to_string(self).unwrap_or_default().hash(h);
        }
    }
    /// From each letter's format and each paragraph's (of `text`), kept tidy: pieces of one
    /// format joined, nothing kept when nothing is set.
    pub fn from_letters(text: &str, letters: &[Patch], paras: &[Patch]) -> Rich {
        let mut pieces: Vec<Piece> = vec![];
        for (i, c) in text.chars().enumerate() {
            let f = letters.get(i).cloned().unwrap_or_default();
            match pieces.last_mut() {
                Some(p) if p.fmt == f => p.text.push(c),
                _ => pieces.push(Piece { text: c.to_string(), fmt: f }),
            }
        }
        let mut paras: Vec<Patch> = paras.iter().take(para_spans(text).len()).cloned().collect();
        while paras.last().is_some_and(|p| p.is_empty()) {
            paras.pop();
        }
        let r = Rich { pieces, paras };
        if r.is_empty() {
            Rich::default()
        } else {
            r
        }
    }
    /// Each letter's own format for `text` (the pieces following it when it was written anew).
    pub fn letters(&self, text: &str) -> Vec<Patch> {
        let new: Vec<char> = text.chars().collect();
        if self.pieces.is_empty() {
            return vec![Patch::new(); new.len()];
        }
        let mut old_chars: Vec<char> = vec![];
        let mut old_fmt: Vec<usize> = vec![];
        for (k, p) in self.pieces.iter().enumerate() {
            for c in p.text.chars() {
                old_chars.push(c);
                old_fmt.push(k);
            }
        }
        let fmt = |i: usize| -> Patch { old_fmt.get(i).and_then(|k| self.pieces.get(*k)).map(|p| p.fmt.clone()).unwrap_or_default() };
        if old_chars == new {
            return (0..new.len()).map(fmt).collect();
        }
        let (pre, suf) = common_ends(&old_chars, &new);
        let mut out = Vec::with_capacity(new.len());
        for i in 0..pre {
            out.push(fmt(i));
        }
        // What was written in the middle takes the format of the first letter it replaced, or
        // of the one before it when only added (the first letter's at the start).
        let replaced = old_chars.len() - pre - suf;
        let mid = if replaced > 0 {
            fmt(pre)
        } else if pre > 0 {
            fmt(pre - 1)
        } else {
            fmt(0)
        };
        for _ in pre..new.len() - suf {
            out.push(mid.clone());
        }
        for k in 0..suf {
            out.push(fmt(old_chars.len() - suf + k));
        }
        out
    }
    /// Each paragraph's own Párrafo for `text` (following its paragraphs when it was written
    /// anew: one whose start stayed keeps its own).
    pub fn paragraphs(&self, text: &str) -> Vec<Patch> {
        let n = para_spans(text).len();
        if self.paras.is_empty() {
            return vec![Patch::new(); n];
        }
        let old_text = self.text();
        if old_text == text || self.pieces.is_empty() {
            let mut v: Vec<Patch> = self.paras.iter().take(n).cloned().collect();
            v.resize(n, Patch::new());
            return v;
        }
        let (old_c, new_c): (Vec<char>, Vec<char>) = (old_text.chars().collect(), text.chars().collect());
        let (pre, suf) = common_ends(&old_c, &new_c);
        let mut out = vec![Patch::new(); n];
        for (pi, (start, _)) in para_spans(&old_text).into_iter().enumerate() {
            let Some(p) = self.paras.get(pi).filter(|p| !p.is_empty()) else { continue };
            let to = if start <= pre {
                start
            } else if start >= old_c.len() - suf {
                start + new_c.len() - old_c.len()
            } else {
                continue;
            };
            let k = new_c[..to.min(new_c.len())].iter().filter(|c| **c == '\n').count();
            if let Some(o) = out.get_mut(k) {
                if o.is_empty() {
                    *o = p.clone();
                }
            }
        }
        out
    }
    /// The same formats for `text` (written anew elsewhere).
    pub fn adapted(&self, text: &str) -> Rich {
        if self.is_empty() {
            return Rich::default();
        }
        if self.text() == text {
            return self.clone();
        }
        Rich::from_letters(text, &self.letters(text), &self.paragraphs(text))
    }
    /// Its letters and paragraphs let go of these fields (the whole text, or what holds it,
    /// took them).
    pub fn forget(&mut self, chars: &[String], para: &[String]) {
        for p in &mut self.pieces {
            for k in chars {
                p.fmt.remove(k);
            }
        }
        for p in &mut self.paras {
            for k in para {
                p.remove(k);
            }
        }
        if self.is_empty() {
            *self = Rich::default();
        } else {
            let text = self.text();
            *self = Rich::from_letters(&text, &self.letters(&text), &self.paras.clone());
        }
    }
    /// Its paragraphs of `text` as Draw's (`paras`, made from it a paragraph a line or as
    /// `spans` says: where each starts in `text` and how many of its letters it holds) with the
    /// letters' and paragraphs' own formats over theirs.
    pub fn apply(&self, text: &str, paras: &mut [Para], spans: &[(usize, usize)]) {
        if self.is_empty() {
            return;
        }
        let letters = self.letters(text);
        let own_paras = self.paragraphs(text);
        let chars: Vec<char> = text.chars().collect();
        let lines = para_spans(text);
        for (i, p) in paras.iter_mut().enumerate() {
            let Some(&(start, len)) = spans.get(i) else { continue };
            // Its paragraph's own Párrafo: the one of the line it starts in.
            let line = chars[..start.min(chars.len())].iter().filter(|c| **c == '\n').count();
            if let Some(pp) = own_paras.get(line).filter(|pp| !pp.is_empty()) {
                p.fmt = para_on(&p.fmt, pp);
            }
            let plen = p.len();
            if plen == 0 || len == 0 {
                // An empty line keeps the format of its break (what's typed there takes it).
                let at = lines.get(line).map(|l| l.0).unwrap_or(start);
                if let Some(f) = empty_line_fmt(&chars, &letters, at).filter(|f| !f.is_empty()) {
                    p.format_range(0, plen, &|cf: &mut CharFmt| *cf = char_on(cf, &f));
                }
                continue;
            }
            let mut k = 0;
            while k < len.min(plen) {
                let f = letters.get(start + k).cloned().unwrap_or_default();
                let mut e = k + 1;
                while e < len.min(plen) && letters.get(start + e) == Some(&f) {
                    e += 1;
                }
                if !f.is_empty() {
                    p.format_range(k, e, &|cf: &mut CharFmt| *cf = char_on(cf, &f));
                }
                k = e;
            }
        }
    }
}

/// The format an empty line at `at` keeps: its break's (after it, or the one before it).
pub fn empty_line_fmt(chars: &[char], letters: &[Patch], at: usize) -> Option<Patch> {
    if chars.get(at) == Some(&'\n') {
        return letters.get(at).cloned();
    }
    if at > 0 && chars.get(at - 1) == Some(&'\n') {
        return letters.get(at - 1).cloned();
    }
    None
}

/// How many letters two texts share at their start, and at their end (not overlapping).
fn common_ends(a: &[char], b: &[char]) -> (usize, usize) {
    let max = a.len().min(b.len());
    let mut pre = 0;
    while pre < max && a[pre] == b[pre] {
        pre += 1;
    }
    let mut suf = 0;
    while suf < max - pre && a[a.len() - 1 - suf] == b[b.len() - 1 - suf] {
        suf += 1;
    }
    (pre, suf)
}

// ---------------------------------------------------------------------------------------------
// A text being typed in: its letters, each one's format and each paragraph's

/// A text and its formats, letter by letter, while it's typed in on the Lienzo.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Buf {
    pub chars: Vec<char>,
    pub fmts: Vec<Patch>,
    pub paras: Vec<Patch>,
}

impl Buf {
    pub fn new(text: &str, rich: &Rich) -> Buf {
        let chars: Vec<char> = text.chars().collect();
        let fmts = rich.letters(text);
        let paras = rich.paragraphs(text);
        Buf { chars, fmts, paras }
    }
    pub fn text(&self) -> String {
        self.chars.iter().collect()
    }
    pub fn rich(&self) -> Rich {
        Rich::from_letters(&self.text(), &self.fmts, &self.paras)
    }
    pub fn len(&self) -> usize {
        self.chars.len()
    }
    /// The paragraph a letter's place is in.
    pub fn para_of(&self, at: usize) -> usize {
        self.chars[..at.min(self.chars.len())].iter().filter(|c| **c == '\n').count()
    }
    /// Where the paragraph holding `at` starts and ends (its break not counted).
    pub fn para_range(&self, at: usize) -> (usize, usize) {
        let at = at.min(self.chars.len());
        let mut a = at;
        while a > 0 && self.chars[a - 1] != '\n' {
            a -= 1;
        }
        let mut b = at;
        while b < self.chars.len() && self.chars[b] != '\n' {
            b += 1;
        }
        (a, b)
    }
    /// The format typing at `at` takes: the letter before it in its paragraph, else its first
    /// letter, else (an empty line) its break's.
    pub fn typing_fmt(&self, at: usize) -> Patch {
        let at = at.min(self.chars.len());
        if at > 0 && self.chars[at - 1] != '\n' {
            return self.fmts[at - 1].clone();
        }
        if at < self.chars.len() && self.chars[at] != '\n' {
            return self.fmts[at].clone();
        }
        empty_line_fmt(&self.chars, &self.fmts, at).unwrap_or_default()
    }
    /// `s` put at `at` in format `fmt` (a line break starts a paragraph with the same Párrafo);
    /// where it ends.
    pub fn insert(&mut self, at: usize, s: &str, fmt: &Patch) -> usize {
        let mut at = at.min(self.chars.len());
        for c in s.chars() {
            if c == '\n' {
                let pi = self.para_of(at);
                let pf = self.paras.get(pi).cloned().unwrap_or_default();
                while self.paras.len() <= pi {
                    self.paras.push(Patch::new());
                }
                self.paras.insert(pi + 1, pf);
            }
            self.chars.insert(at, c);
            self.fmts.insert(at, fmt.clone());
            at += 1;
        }
        at
    }
    /// The letters from `a` to `b` taken out (a paragraph joined to the one before keeps that
    /// one's Párrafo); an emptied line keeps the format its first letter had.
    pub fn delete(&mut self, a: usize, b: usize) {
        let (a, b) = (a.min(b).min(self.chars.len()), a.max(b).min(self.chars.len()));
        if a == b {
            return;
        }
        let first = self.fmts[a].clone();
        let pi = self.para_of(a);
        let breaks = self.chars[a..b].iter().filter(|c| **c == '\n').count();
        for _ in 0..breaks {
            if self.paras.len() > pi + 1 {
                self.paras.remove(pi + 1);
            }
        }
        self.chars.drain(a..b);
        self.fmts.drain(a..b);
        // A line left empty remembers the format on its break.
        let (s, e) = self.para_range(a);
        if s == e && !first.is_empty() {
            if e < self.chars.len() {
                self.fmts[e] = first;
            } else if s > 0 {
                self.fmts[s - 1] = first;
            }
        }
    }
    /// `ch` put on the letters from `a` to `b` (an empty range: on its empty line's break).
    pub fn format(&mut self, a: usize, b: usize, ch: &Patch) {
        let (a, b) = (a.min(b).min(self.chars.len()), a.max(b).min(self.chars.len()));
        if a == b {
            let (s, e) = self.para_range(a);
            if s == e {
                let at = if e < self.chars.len() { Some(e) } else { s.checked_sub(1) };
                if let Some(k) = at {
                    self.fmts[k].extend(ch.clone());
                }
            }
            return;
        }
        for f in &mut self.fmts[a..b] {
            f.extend(ch.clone());
        }
    }
    /// `ch` put on the Párrafo of the paragraphs from the one holding `a` to the one holding `b`.
    pub fn format_paras(&mut self, a: usize, b: usize, ch: &Patch) {
        let (pa, pb) = (self.para_of(a.min(b)), self.para_of(a.max(b)));
        while self.paras.len() <= pb {
            self.paras.push(Patch::new());
        }
        for p in &mut self.paras[pa..=pb] {
            p.extend(ch.clone());
        }
    }
    /// The word round `at`: where it starts and ends.
    pub fn word_at(&self, at: usize) -> (usize, usize) {
        let w = |c: char| c.is_alphanumeric() || c == '_' || c == '\'';
        let at = at.min(self.chars.len());
        let mut a = at;
        while a > 0 && w(self.chars[a - 1]) {
            a -= 1;
        }
        let mut b = at;
        while b < self.chars.len() && w(self.chars[b]) {
            b += 1;
        }
        if a == b && b < self.chars.len() && self.chars[b] != '\n' {
            b += 1;
        }
        (a, b)
    }
    /// The place a word left (⌥←) or right (⌥→) of `at`.
    pub fn word_step(&self, at: usize, right: bool) -> usize {
        let w = |c: char| c.is_alphanumeric() || c == '_' || c == '\'';
        let mut i = at.min(self.chars.len());
        if right {
            while i < self.chars.len() && !w(self.chars[i]) {
                i += 1;
            }
            while i < self.chars.len() && w(self.chars[i]) {
                i += 1;
            }
        } else {
            while i > 0 && !w(self.chars[i - 1]) {
                i -= 1;
            }
            while i > 0 && w(self.chars[i - 1]) {
                i -= 1;
            }
        }
        i
    }
}

/// Checks of the pieces (the self-test's).
pub fn self_checks() -> Vec<(String, bool)> {
    let mut out = vec![];
    let bold = |k: &str, v: Value| -> Patch {
        let mut m = Patch::new();
        m.insert(k.into(), v);
        m
    };
    // Typed: «Ana Ruiz⏎Dirección» with the post in light italics 10 pt.
    let mut b = Buf::new("Ana Ruiz\nDirección", &Rich::default());
    let mut post = bold("style", Value::from("Light Italic"));
    post.insert("size".into(), Value::from(10.0));
    b.format(9, 18, &post);
    let r = b.rich();
    let pieces_ok = r.pieces.len() == 2 && r.pieces[1].text == "Dirección" && r.text() == "Ana Ruiz\nDirección";
    // Written anew elsewhere: a letter added to the name keeps the post's format where it was.
    let moved = r.adapted("Ana M. Ruiz\nDirección");
    let follow_ok = moved.letters("Ana M. Ruiz\nDirección").iter().skip(12).all(|f| f.get("size") == Some(&Value::from(10.0))) && moved.letters("Ana M. Ruiz\nDirección")[2].is_empty();
    // Typing at the end of the post continues its format; the name's stays plain.
    let mut t = Buf::new(&r.text(), &r);
    let f = t.typing_fmt(18);
    let end = t.insert(18, " general", &f);
    let typed_ok = end == 26 && t.rich().pieces.last().is_some_and(|p| p.text == "Dirección general");
    // A paragraph's own alignment follows it when a line is added above.
    let mut pb = Buf::new("Uno\nDos", &Rich::default());
    pb.format_paras(5, 5, &bold("align", Value::from("Right")));
    let pr = pb.rich();
    let para_ok = pr.paragraphs("Cero\nUno\nDos").get(2).is_some_and(|p| p.contains_key("align")) && pr.paragraphs("Cero\nUno\nDos")[1].is_empty();
    // Forgotten fields: the whole text took them.
    let mut ff = r.clone();
    ff.forget(&["size".into(), "style".into()], &[]);
    out.push((format!("texto con formatos por partes: tramos ({pieces_ok}), reescrito fuera conserva el formato ({follow_ok}), escribir sigue el formato ({typed_ok}), párrafos ({para_ok}), olvidar campos ({})", ff.is_empty()), pieces_ok && follow_ok && typed_ok && para_ok && ff.is_empty()));
    out
}
