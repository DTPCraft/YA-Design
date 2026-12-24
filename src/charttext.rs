//! Chart texts in Draw's «Carácter» and «Párrafo» (asked for on 2026-12-16): every text of a
//! chart — its title and subtitle, the axes' titles and labels (the second axis's apart), the
//! legend and each of its entries, the data labels of each series and of each value, the hole's
//! total, the trend lines' equations, the notes and the data table — keeps a type of its own
//! (family and that family's real styles, size, colour, letter spacing, kerning, scale, slant,
//! baseline, capitals, super- and subscript, underline and strike-through with their options,
//! highlight, OpenType features) and, where it has one, its paragraph's alignment and spacing.
//!
//! What a piece doesn't set it takes from the piece it belongs to (an entry from its legend, a
//! value from its series' labels and those from all the data labels), and all of them from the
//! whole chart; a change to a piece that holds others is taken by all of those (they forget
//! their own), as a change to the whole chart is by every piece. Charts made before keep their
//! look: a piece's size, colour and weight of old are read as its own format.
//!
//! A text set beyond the chart's family in regular or bold is laid out here — glyphs, highlight,
//! underline and strike-through — the same way for the Lienzo, the PDF, print and «Convertir en
//! objetos»; the SVG writes it as real text with the same attributes.

use super::*;
use crate::model::{Align, Caps, CharFmt, Kerning, Leading, LineOpts, OtFeatures, ParaFmt};

// ---------------------------------------------------------------------------------------------
// A piece's own format

/// A chart text's own format over what it takes from the piece it belongs to (None: taken).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TextFmt {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub family: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub style: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<Rgba>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tracking: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kern: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kerning: Option<Kerning>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hscale: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vscale: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub baseline: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub skew: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lang: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub caps: Option<Caps>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub position: Option<i8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub underline: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub strike: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nobreak: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ot: Option<OtFeatures>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub under: Option<LineOpts>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub strike_opts: Option<LineOpts>,
    /// A colour behind the letters (a clear one: none, over a piece it belongs to that has one).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub highlight: Option<Rgba>,
    /// Its paragraph: alignment and the room before and after it (points).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub align: Option<Align>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub space_before: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub space_after: Option<f64>,
    /// Its lines' spacing (a title's, a note's, the legend's rows) and its indents: left, right
    /// and the first line's (points).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub leading: Option<Leading>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub left_indent: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub right_indent: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first_indent: Option<f64>,
}

/// The character fields a format can set (all but the highlight, which is apart).
macro_rules! char_fields {
    ($m:ident) => {
        $m!(family, style, size, color, tracking, kern, kerning, hscale, vscale, baseline, skew, lang, caps, position, underline, strike, nobreak, ot, under, strike_opts)
    };
}

impl TextFmt {
    pub fn is_empty(&self) -> bool {
        *self == TextFmt::default()
    }
    /// Puts what it sets over the character format `f`.
    pub fn over(&self, f: &mut CharFmt) {
        macro_rules! put {
            ($($x:ident),*) => { $( if let Some(v) = &self.$x { f.$x = v.clone(); } )* };
        }
        char_fields!(put);
        if let Some(h) = self.highlight {
            f.highlight = (h.a > 0.0).then_some(h);
        }
    }
    /// The character fields that differ from `a` to `b`, as a format.
    pub fn between(a: &CharFmt, b: &CharFmt) -> TextFmt {
        let mut t = TextFmt::default();
        macro_rules! take {
            ($($x:ident),*) => { $( if a.$x != b.$x { t.$x = Some(b.$x.clone()); } )* };
        }
        char_fields!(take);
        if a.highlight != b.highlight {
            t.highlight = Some(b.highlight.unwrap_or(Rgba::CLEAR));
        }
        t
    }
    /// Takes what `o` sets.
    pub fn merge(&mut self, o: &TextFmt) {
        macro_rules! put {
            ($($x:ident),*) => { $( if o.$x.is_some() { self.$x = o.$x.clone(); } )* };
        }
        char_fields!(put);
        put!(highlight, align, space_before, space_after, leading, left_indent, right_indent, first_indent);
    }
    /// Forgets what `o` sets.
    pub fn forget(&mut self, o: &TextFmt) {
        macro_rules! clear {
            ($($x:ident),*) => { $( if o.$x.is_some() { self.$x = None; } )* };
        }
        char_fields!(clear);
        clear!(highlight, align, space_before, space_after, leading, left_indent, right_indent, first_indent);
    }
    /// The paragraph fields that differ from `a` to `b` (of the rows `rows` of Párrafo a piece
    /// keeps), as a format.
    pub fn para_between(a: &ParaFmt, b: &ParaFmt, rows: &[&str]) -> TextFmt {
        let mut t = TextFmt::default();
        let keeps = |r: &str| rows.contains(&r);
        if a.space_before != b.space_before && keeps("Espacio antes") {
            t.space_before = Some(b.space_before);
        }
        if a.space_after != b.space_after && keeps("Espacio después") {
            t.space_after = Some(b.space_after);
        }
        if a.leading != b.leading && keeps("Interlineado") {
            t.leading = Some(b.leading);
        }
        if a.left_indent != b.left_indent && keeps("Sangría izquierda") {
            t.left_indent = Some(b.left_indent);
        }
        if a.right_indent != b.right_indent && keeps("Sangría derecha") {
            t.right_indent = Some(b.right_indent);
        }
        if a.first_indent != b.first_indent && keeps("Primera línea") {
            t.first_indent = Some(b.first_indent);
        }
        t
    }
}

/// A line spacing in points for type `size`.
pub fn lead_pt(l: Leading, size: f64) -> f64 {
    match l {
        Leading::Auto(p) => size * p.clamp(1.0, 1000.0) / 100.0,
        Leading::Fixed(v) => v.clamp(0.5, 2000.0),
    }
}

/// A paragraph alignment as a text's (0 left, 0.5 centre, 1 right).
pub fn align_k(a: Align) -> f64 {
    match a {
        Align::Right | Align::JustifyRight => 1.0,
        Align::Center | Align::JustifyCenter => 0.5,
        _ => 0.0,
    }
}

fn title_align_of(a: Align) -> chartfinish::TitleAlign {
    match align_k(a) {
        k if k > 0.75 => chartfinish::TitleAlign::Right,
        k if k > 0.25 => chartfinish::TitleAlign::Center,
        _ => chartfinish::TitleAlign::Left,
    }
}

fn align_of_title(a: chartfinish::TitleAlign) -> Align {
    match a {
        chartfinish::TitleAlign::Left => Align::Left,
        chartfinish::TitleAlign::Center => Align::Center,
        chartfinish::TitleAlign::Right => Align::Right,
    }
}

/// A piece's natural line spacing (% of its size): the legend's rows as they always were, the
/// lines of a title or a note as Draw's texts.
fn default_leading(p: Option<Part>) -> f64 {
    match p {
        Some(Part::Legend | Part::LegendEntry(_)) => 155.0,
        _ => 120.0,
    }
}

/// Whether a style's name says bold (for the plain drawing, which has a regular and a bold).
pub fn style_bold(style: &str) -> bool {
    let s = style.to_lowercase();
    ["bold", "black", "heavy", "negrita", "semibold", "demi"].iter().any(|w| s.contains(w))
}

impl Part {
    /// The piece this one belongs to: it takes that one's format and look where it has none.
    pub fn parent(self) -> Option<Part> {
        match self {
            Part::Y2Labels => Some(Part::YLabels),
            Part::Y2Title => Some(Part::YTitle),
            Part::LegendEntry(_) => Some(Part::Legend),
            Part::SeriesValues(_) | Part::Total | Part::Equation(_) => Some(Part::Values),
            Part::PointValue(s, _) => Some(Part::SeriesValues(s)),
            _ => None,
        }
    }
    /// Itself and the pieces it belongs to, from itself up.
    pub fn chain(self) -> Vec<Part> {
        let mut out = vec![self];
        let mut p = self;
        while let Some(q) = p.parent() {
            out.push(q);
            p = q;
        }
        out
    }
    /// Whether `other` is this piece or one of the pieces it holds.
    pub fn covers(self, other: Part) -> bool {
        other.chain().contains(&self)
    }
    /// What a click on it chooses first: a legend entry its legend, a value its series' labels;
    /// a second click goes one piece in.
    pub fn first_pick(self) -> Part {
        match self {
            Part::LegendEntry(_) => Part::Legend,
            Part::PointValue(s, _) => Part::SeriesValues(s),
            p => p,
        }
    }
    /// The size its text has by default (a share of the chart's), whether it's bold and dimmed.
    fn defaults(self) -> (f64, bool, bool) {
        match self {
            Part::Title => (1.45, true, false),
            Part::Subtitle => (1.0, false, true),
            Part::Legend | Part::LegendEntry(_) => (0.95, false, false),
            Part::XLabels | Part::YLabels | Part::Y2Labels => (0.92, false, true),
            Part::XTitle | Part::YTitle | Part::Y2Title => (0.95, false, true),
            Part::Values | Part::SeriesValues(_) | Part::PointValue(..) => (0.92, false, false),
            Part::Total => (2.0, true, false),
            Part::Equation(_) => (0.85, false, false),
            Part::Note(_) => (1.0, false, false),
            Part::Table => (0.85, false, false),
        }
    }
}

impl Chart {
    /// A piece's own format, when it has one.
    pub fn own_fmt(&self, p: Part) -> Option<&TextFmt> {
        self.fmts.iter().find(|(q, _)| *q == p).map(|(_, f)| f)
    }
    fn own_fmt_mut(&mut self, p: Part) -> &mut TextFmt {
        if let Some(i) = self.fmts.iter().position(|(q, _)| *q == p) {
            return &mut self.fmts[i].1;
        }
        self.fmts.push((p, TextFmt::default()));
        let last = self.fmts.len() - 1;
        &mut self.fmts[last].1
    }
    /// A piece's look with what it takes from the pieces it belongs to: hidden when any of them
    /// is, moved by all their moves.
    pub fn chain_look(&self, p: Part) -> PartLook {
        let mut out = PartLook::default();
        for q in p.chain() {
            let l = self.look(q);
            out.hidden |= l.hidden;
            out.dx += l.dx;
            out.dy += l.dy;
        }
        out
    }
    /// The format a text of piece `p` (None: the whole chart) has of its own and from the
    /// pieces it belongs to, over the whole chart's: what a piece of old set (size, colour,
    /// weight) read as its own.
    pub fn fmt_of(&self, p: Option<Part>) -> TextFmt {
        let mut out = self.text.clone();
        if let Some(p) = p {
            for q in p.chain().into_iter().rev() {
                let l = self.look(q);
                out.merge(&TextFmt { size: l.size, color: l.color, style: l.bold.map(|b| if b { "Bold".to_string() } else { "Regular".to_string() }), ..TextFmt::default() });
                if let Some(f) = self.own_fmt(q) {
                    out.merge(f);
                }
            }
        }
        out
    }
    /// What a piece shows by default: its size, weight and colour.
    pub fn part_defaults(&self, p: Option<Part>) -> (f64, bool, Rgba) {
        let (k, bold, dim) = p.map(|p| p.defaults()).unwrap_or((1.0, false, false));
        (self.size * k, bold, if dim { with_alpha(self.ink, 0.62) } else { self.ink })
    }
    /// A piece's format in full, as Carácter shows it (None: the whole chart's).
    pub fn char_fmt(&self, p: Option<Part>) -> CharFmt {
        let (size, bold, color) = self.part_defaults(p);
        let mut f = CharFmt { family: self.font.clone(), style: if bold { "Bold".into() } else { "Regular".into() }, size, color, ..CharFmt::default() };
        self.fmt_of(p).over(&mut f);
        f
    }
    /// A piece's paragraph, as Párrafo shows it: its alignment, its lines' spacing, its indents
    /// and the room round it.
    pub fn para_fmt(&self, p: Option<Part>) -> ParaFmt {
        let t = self.fmt_of(p);
        let align = match p {
            None | Some(Part::Title | Part::Subtitle | Part::Legend | Part::LegendEntry(_)) => t.align.unwrap_or(align_of_title(self.finish.title_align)),
            _ => t.align.unwrap_or(Align::Center),
        };
        ParaFmt {
            align,
            space_before: t.space_before.unwrap_or(0.0),
            space_after: t.space_after.unwrap_or(0.0),
            leading: t.leading.unwrap_or(Leading::Auto(default_leading(p))),
            left_indent: t.left_indent.unwrap_or(0.0),
            right_indent: t.right_indent.unwrap_or(0.0),
            first_indent: t.first_indent.unwrap_or(0.0),
            ..ParaFmt::default()
        }
    }
    /// What of Párrafo a piece keeps: which alignments (left, centre, right, justified) and its
    /// rows besides — the ones that act on it (a piece of one line, a value's label, keeps none).
    pub fn para_takes(p: Option<Part>) -> ([bool; 4], &'static [&'static str]) {
        const LINES: &[&str] = &["Sangría izquierda", "Sangría derecha", "Primera línea", "Interlineado"];
        const TITLES: &[&str] = &["Sangría izquierda", "Sangría derecha", "Primera línea", "Interlineado", "Espacio antes", "Espacio después"];
        const LEGEND: &[&str] = &["Sangría izquierda", "Sangría derecha", "Interlineado", "Espacio antes", "Espacio después"];
        match p {
            None => ([true, true, true, false], LINES),
            Some(Part::Title | Part::Subtitle) => ([true, true, true, false], TITLES),
            Some(Part::Note(_)) => ([true, true, true, false], LINES),
            Some(Part::Legend) => ([true, true, true, false], LEGEND),
            Some(Part::XTitle | Part::YTitle | Part::Y2Title) => ([true, true, true, false], &[]),
            Some(_) => ([false; 4], &[]),
        }
    }
    /// The line spacing of a piece's text of type `size`, in points (its own, the pieces' it
    /// belongs to, the whole chart's, or its natural one).
    pub fn lead_of(&self, p: Option<Part>, size: f64) -> f64 {
        lead_pt(self.fmt_of(p).leading.unwrap_or(Leading::Auto(default_leading(p))), size)
    }
    /// A piece's indents: left, right and its first line's.
    pub fn indents_of(&self, p: Option<Part>) -> (f64, f64, f64) {
        let t = self.fmt_of(p);
        (t.left_indent.unwrap_or(0.0), t.right_indent.unwrap_or(0.0), t.first_indent.unwrap_or(0.0))
    }
    /// `ch` on piece `p` (None: the whole chart): what it sets becomes that piece's own and the
    /// pieces it holds forget theirs (for the whole chart: every piece), so all of them show it.
    pub fn set_fmt(&mut self, p: Option<Part>, ch: &TextFmt) {
        if ch.is_empty() {
            return;
        }
        let held = |q: Part| match p {
            None => true,
            Some(p) => p.covers(q) && q != p,
        };
        // The pieces inside forget what it now sets (their old size, colour and weight too).
        for (q, f) in self.fmts.iter_mut() {
            if held(*q) {
                f.forget(ch);
            }
        }
        for (q, l) in self.looks.iter_mut() {
            if held(*q) || Some(*q) == p {
                if ch.size.is_some() {
                    l.size = None;
                }
                if ch.color.is_some() {
                    l.color = None;
                }
                if ch.style.is_some() {
                    l.bold = None;
                }
            }
        }
        self.fmts.retain(|(_, f)| !f.is_empty());
        self.looks.retain(|(_, l)| !l.is_plain());
        // The words of the pieces it covers (itself too) let go of what it sets by parts.
        let keys: Vec<String> = serde_json::to_value(ch).ok().and_then(|v| v.as_object().map(|m| m.keys().cloned().collect())).unwrap_or_default();
        for (q, r) in self.rich.iter_mut() {
            if p.is_none_or(|p| p.covers(*q)) {
                r.forget(&keys, &[]);
            }
        }
        self.rich.retain(|(_, r)| !r.is_empty());
        match p {
            Some(p) => self.own_fmt_mut(p).merge(ch),
            None => {
                // The whole chart's family, size and ink are its own fields; its alignment is its
                // title's place; the rest its format.
                let mut rest = ch.clone();
                if let Some(f) = rest.family.take() {
                    self.font = f;
                }
                if let Some(s) = rest.size.take() {
                    self.size = s.clamp(2.0, 200.0);
                }
                if let Some(c) = rest.color.take() {
                    self.ink = c;
                }
                if let Some(a) = rest.align.take() {
                    self.finish.title_align = title_align_of(a);
                }
                rest.space_before = None;
                rest.space_after = None;
                self.text.merge(&rest);
            }
        }
        self.fmts.retain(|(_, f)| !f.is_empty());
    }
    /// A piece back to the chart's type: its own format and that of the pieces it holds
    /// forgotten, with their size, colour and weight of old (their places and whether they show
    /// stay).
    pub fn reset_fmt(&mut self, p: Part) {
        self.fmts.retain(|(q, _)| !p.covers(*q));
        self.rich.retain(|(q, _)| !p.covers(*q));
        for (q, l) in self.looks.iter_mut() {
            if p.covers(*q) {
                l.size = None;
                l.color = None;
                l.bold = None;
            }
        }
        self.looks.retain(|(_, l)| !l.is_plain());
    }
    /// Whether a piece (or one it holds) has a format of its own.
    pub fn has_own_fmt(&self, p: Part) -> bool {
        self.fmts.iter().any(|(q, _)| p.covers(*q)) || self.rich.iter().any(|(q, r)| p.covers(*q) && !r.is_empty()) || self.looks.iter().any(|(q, l)| p.covers(*q) && (l.size.is_some() || l.color.is_some() || l.bold.is_some()))
    }
    /// The formats by parts of a piece's words (src/richruns.rs), when it has them.
    pub fn rich_of(&self, p: Part) -> Option<&crate::richruns::Rich> {
        self.rich.iter().find(|(q, r)| *q == p && !r.is_empty()).map(|(_, r)| r)
    }
    /// Puts the formats by parts of a piece's words (none: its words in one format).
    pub fn set_rich(&mut self, p: Part, r: crate::richruns::Rich) {
        self.rich.retain(|(q, _)| *q != p);
        if !r.is_empty() {
            self.rich.push((p, r));
        }
    }
}

/// Whether a piece's words are typed in on the Lienzo and formatted by parts: the titles,
/// the axes' titles and the notes.
pub fn typed_part(p: Part) -> bool {
    matches!(p, Part::Title | Part::Subtitle | Part::XTitle | Part::YTitle | Part::Y2Title | Part::Note(_))
}

/// A line of a piece's words as it was set (src/richedit.rs puts the caret on it): the piece,
/// where its first letter is in the piece's words and how many it shows, from its baseline's left
/// end (`xf`: x along it, y down) in chart units, its runs of one format (letters of the line,
/// each run's format) and how far its letters reach above and below the baseline.
#[derive(Clone, Debug, PartialEq)]
pub struct TextSpot {
    pub part: Part,
    pub from: usize,
    pub len: usize,
    pub xf: Affine,
    pub runs: Vec<(usize, usize, Arc<CharFmt>)>,
    pub ascent: f64,
    pub descent: f64,
}

impl TextSpot {
    /// Where the caret goes across the line before each of its letters and after the last (from
    /// its left end), set as the chart sets it.
    pub fn carets(&self, fonts: &FontDb, text: &[char]) -> Vec<f64> {
        let mut out = vec![0.0];
        let mut x = 0.0;
        for (a, b, f) in &self.runs {
            let run: Vec<char> = text.get(*a..*b).map(|s| s.to_vec()).unwrap_or_default();
            for k in 1..=run.len() {
                let s: String = run[..k].iter().collect();
                out.push(x + lay(fonts, f, &s).width);
            }
            x += lay(fonts, f, &run.iter().collect::<String>()).width;
        }
        out.resize(self.len + 1, x);
        out
    }
}

// ---------------------------------------------------------------------------------------------
// A piece of several lines

impl B<'_> {
    /// A text of piece `part` that can have several lines (a title, a note): its lines one under
    /// another as far apart as its line spacing says, each moved along its line by the piece's
    /// indents as its alignment `align` asks (the first one by its first line's indent too) and,
    /// given the room `fit` (points), cut to what's left of it between the indents; the first
    /// line's baseline at `at`. Returns how far the last line's baseline is below the first's.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn lines_text(&mut self, part: Part, s: &str, at: Point, size: f64, color: Rgba, bold: bool, align: f64, angle: f64, fit: Option<f64>) -> f64 {
        let lead = self.c.lead_of(Some(part), self.psize(part, size));
        let (left, right, first) = self.c.indents_of(Some(part));
        let lines: Vec<&str> = s.split('\n').map(|l| l.trim_end()).collect();
        // Where each line starts in the piece's words (they may have been trimmed).
        let words = crate::chartplus::part_words(self.c, part).unwrap_or_default();
        let lead_in = words.find(s).map(|b| words[..b].chars().count()).unwrap_or(0);
        let mut starts = vec![];
        let mut at_char = lead_in;
        for raw in s.split('\n') {
            starts.push(at_char);
            at_char += raw.chars().count() + 1;
        }
        let turn = Affine::rotate(angle);
        for (i, line) in lines.iter().enumerate() {
            let lft = left + if i == 0 { first } else { 0.0 };
            let dx = lft * (1.0 - align) - right * align;
            let t = match fit {
                Some(w) => self.fit_part(part, line, size, bold, (w - lft - right).max(size)),
                None => line.to_string(),
            };
            let off = (turn * Point::new(dx, i as f64 * lead)).to_vec2();
            self.line_from = starts.get(i).copied();
            self.ptext(part, &t, at + off, size, color, bold, align, angle);
            self.line_from = None;
        }
        lines.len().saturating_sub(1) as f64 * lead
    }

    /// A line `s` of a piece's words typed on the Lienzo, starting at letter `from` of them: set a
    /// run a format (its formats by parts over the piece's own, `fmt`, or its size, colour and
    /// weight), aligned as `align` says on `at`, turned `angle`; where it is kept to pick it and
    /// for the caret. None when the line isn't the words as they are (cut to fit): it is set as
    /// any other text.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn typed_line(&mut self, part: Part, s: &str, from: usize, at: Point, size: f64, ink: Rgba, bold: bool, align: f64, angle: f64, fmt: &Option<Arc<CharFmt>>) -> Option<f64> {
        let words: Vec<char> = crate::chartplus::part_words(self.c, part)?.chars().collect();
        let line: Vec<char> = s.chars().collect();
        if words.get(from..from + line.len()) != Some(&line[..]) {
            return None;
        }
        let base = fmt.as_deref().cloned().unwrap_or_else(|| CharFmt { family: self.c.font.clone(), style: if bold { "Bold".into() } else { "Regular".into() }, size, color: ink, ..CharFmt::default() });
        // Its runs: the letters of one format by parts.
        let letters = self.c.rich_of(part).map(|r| r.letters(&words.iter().collect::<String>()));
        let mut runs: Vec<(usize, usize, crate::richruns::Patch)> = vec![];
        for k in 0..line.len() {
            let p = letters.as_ref().and_then(|l| l.get(from + k)).cloned().unwrap_or_default();
            match runs.last_mut() {
                Some(r) if r.2 == p => r.1 = k + 1,
                _ => runs.push((k, k + 1, p)),
            }
        }
        let parts = runs.iter().any(|r| !r.2.is_empty());
        let runs: Vec<(usize, usize, Arc<CharFmt>)> = runs.into_iter().map(|(a, b, p)| (a, b, Arc::new(crate::richruns::char_on(&base, &p)))).collect();
        let tallest = runs.iter().map(|r| r.2.size).fold(size, f64::max);
        let turn = Affine::translate(at.to_vec2()) * Affine::rotate(angle);
        let w = if parts {
            // A run a format, one after another, the whole line aligned.
            let widths: Vec<f64> = runs.iter().map(|(a, b, f)| lay(self.db, f, &line[*a..*b].iter().collect::<String>()).width).collect();
            let total: f64 = widths.iter().sum();
            let mut x = -align * total;
            for ((a, b, f), w) in runs.iter().zip(&widths) {
                let text: String = line[*a..*b].iter().collect();
                if !text.trim().is_empty() {
                    let p = turn * Point::new(x, 0.0);
                    self.prims.push(Prim::Text(TextPrim { text, at: p, size: f.size, color: f.color, bold: style_bold(&f.style), align: 0.0, angle, width: *w, fmt: Some(f.clone()) }));
                }
                x += w;
            }
            total
        } else {
            self.text_in(s, at, size, ink, bold, align, angle, fmt.clone())
        };
        let x0 = -align * w;
        let r = Rect::new(x0, -tallest * 0.85, x0 + w, tallest * 0.3);
        self.regions.push(Region { part, rect: turn.transform_rect_bbox(r), index: None });
        self.spots.push(TextSpot { part, from, len: line.len(), xf: turn * Affine::translate((x0, 0.0)), runs, ascent: tallest * 0.92, descent: tallest * 0.28 });
        Some(w)
    }
}

// ---------------------------------------------------------------------------------------------
// Laying out a line

/// A glyph of a chart text laid out.
#[derive(Clone)]
pub struct Glyph {
    pub face: Arc<FontData>,
    pub gid: u16,
    /// Its origin from the text's start on its baseline (x right, y down), points.
    pub x: f64,
    pub y: f64,
    /// Type size, horizontal and vertical scale, and slant (the tangent of its angle).
    pub size: f64,
    pub sx: f64,
    pub sy: f64,
    pub skew: f64,
}

impl Glyph {
    /// From the glyph's outline (em units, y down) to the text's space.
    pub fn affine(&self) -> Affine {
        Affine::translate((self.x, self.y)) * Affine::new([1.0, 0.0, -self.skew, 1.0, 0.0, 0.0]) * Affine::scale_non_uniform(self.size * self.sx, self.size * self.sy)
    }
}

/// A chart text laid out on one line: its glyphs, its width, and the rectangles under its letters
/// (the highlight) and over them (underline, strike-through), in the text's space.
#[derive(Clone, Default)]
pub struct Laid {
    pub width: f64,
    pub glyphs: Vec<Glyph>,
    pub under: Vec<(Rect, Rgba)>,
    pub over: Vec<(Rect, Rgba)>,
    /// How far its letters go above and below the baseline.
    pub ascent: f64,
    pub descent: f64,
}

/// The OpenType features a format asks for (on or off), as Draw's texts take them.
pub fn features(f: &CharFmt, font: &FontData, small: bool) -> Vec<([u8; 4], u32)> {
    let o = &f.ot;
    let mut v: Vec<([u8; 4], u32)> = vec![];
    // Optical kerning leaves the font's pairs out and works out its own (src/optkern.rs).
    if f.kerning != Kerning::Metrics {
        v.push((*b"kern", 0));
    }
    if !o.liga {
        v.push((*b"liga", 0));
        v.push((*b"clig", 0));
    }
    if o.dlig {
        v.push((*b"dlig", 1));
    }
    if !o.calt {
        v.push((*b"calt", 0));
    }
    for (on, tag) in [(o.swsh, b"swsh"), (o.frac, b"frac"), (o.ordn, b"ordn"), (o.zero, b"zero"), (o.salt, b"salt")] {
        if on {
            v.push((*tag, 1));
        }
    }
    for i in 0..20u32 {
        if o.ss & (1 << i) != 0 {
            let t = format!("ss{:02}", i + 1);
            let b = t.as_bytes();
            v.push(([b[0], b[1], b[2], b[3]], 1));
        }
    }
    match o.figures {
        crate::model::Figures::Default => {}
        crate::model::Figures::TabularLining => v.extend([(*b"tnum", 1), (*b"lnum", 1)]),
        crate::model::Figures::ProportionalOldstyle => v.extend([(*b"pnum", 1), (*b"onum", 1)]),
        crate::model::Figures::ProportionalLining => v.extend([(*b"pnum", 1), (*b"lnum", 1)]),
        crate::model::Figures::TabularOldstyle => v.extend([(*b"tnum", 1), (*b"onum", 1)]),
    }
    if small {
        v.push((*b"smcp", 1));
        if f.caps == Caps::AllSmall && font.has_feature(b"c2sc") {
            v.push((*b"c2sc", 1));
        }
    }
    if f.position > 0 && font.has_feature(b"sups") {
        v.push((*b"sups", 1));
    } else if f.position < 0 && font.has_feature(b"subs") {
        v.push((*b"subs", 1));
    }
    v
}

fn upper(c: char) -> char {
    let mut u = c.to_uppercase();
    let first = u.next().unwrap_or(c);
    if u.next().is_some() {
        c
    } else {
        first
    }
}

/// The face of a format (the default family's when it's missing).
pub fn face_of(fonts: &FontDb, f: &CharFmt) -> Option<Arc<FontData>> {
    fonts.face(&f.family, &f.style).or_else(|| fonts.face(crate::text::DEFAULT_FAMILY, "Regular"))
}

/// `text` in format `f`, on one line, as Draw's texts set it: small capitals (the font's own or
/// made), super- and subscript, letter spacing and kerning, scale, slant, baseline, features,
/// characters the font lacks from one that has them, highlight, underline and strike-through.
pub fn lay(fonts: &FontDb, f: &CharFmt, text: &str) -> Laid {
    let mut out = Laid::default();
    let Some(font) = face_of(fonts, f) else { return out };
    let size = if f.position != 0 { f.size * 0.62 } else { f.size };
    let (sx, sy, skew) = (f.hscale.clamp(1.0, 1000.0) / 100.0, f.vscale.clamp(1.0, 1000.0) / 100.0, f.skew.clamp(-60.0, 60.0).to_radians().tan());
    let track = (f.tracking + f.kern) / 1000.0 * size;
    let shift = f.baseline + if f.position > 0 && !font.has_feature(b"sups") { f.size * 0.33 } else if f.position < 0 && !font.has_feature(b"subs") { -f.size * 0.12 } else { 0.0 };
    let small = matches!(f.caps, Caps::Small | Caps::AllSmall);
    let real_small = small && font.has_feature(b"smcp");
    let feats = features(f, &font, real_small);
    let chars: Vec<char> = text.chars().collect();
    // Pieces of one size: made small capitals set lowercase letters smaller.
    let mut pieces: Vec<(usize, usize, bool)> = vec![];
    for (ci, c) in chars.iter().enumerate() {
        let shrink = small && !real_small && (c.is_lowercase() || f.caps == Caps::AllSmall && c.is_alphabetic());
        match pieces.last_mut() {
            Some(last) if last.2 == shrink => last.1 = ci + 1,
            _ => pieces.push((ci, ci + 1, shrink)),
        }
    }
    let mut pen = 0.0;
    let mut first = true;
    for (a, b, shrink) in pieces {
        let sz = size * if shrink { 0.7 } else { 1.0 };
        let piece: Vec<char> = chars[a..b].iter().map(|c| if f.caps == Caps::All || shrink { upper(*c) } else { *c }).collect();
        let s: String = piece.iter().collect();
        let shaped = font.shape_with(&s, &feats);
        let lacks = shaped.iter().any(|g| g.gid == 0) && piece.iter().any(|c| !c.is_whitespace() && !font.has_char(*c));
        if !lacks {
            let mut last_cluster = usize::MAX;
            // The letter before (its glyph and advance, em), for optical kerning.
            let mut before: Option<(u16, f64)> = None;
            for g in shaped.iter() {
                if g.cluster != last_cluster {
                    if !first {
                        pen += track;
                    }
                    // Optical kerning: the pair moved for the room their shapes leave
                    // (src/optkern.rs).
                    let white = piece.get(g.cluster).is_none_or(|c| c.is_whitespace());
                    if let (Kerning::Optical, Some((pg, padv)), false) = (f.kerning, before, white) {
                        if let Some(k) = crate::optkern::pair(&font, pg, padv as f32, g.gid) {
                            pen += k as f64 * sz * sx;
                        }
                    }
                    first = false;
                    last_cluster = g.cluster;
                }
                out.glyphs.push(Glyph { face: font.clone(), gid: g.gid, x: pen + g.dx * sz * sx, y: -g.dy * sz - shift, size: sz, sx, sy, skew });
                pen += g.adv * sz * sx;
                let white = piece.get(g.cluster).is_none_or(|c| c.is_whitespace());
                before = (!white && g.gid != 0).then_some((g.gid, g.adv));
            }
        } else {
            // Letter by letter, each from a font that has it.
            for c in piece {
                let face = if c.is_whitespace() || font.has_char(c) { font.clone() } else { fonts.fallback_for(c).unwrap_or_else(|| font.clone()) };
                if !first {
                    pen += track;
                }
                first = false;
                for g in face.shape_with(&c.to_string(), &feats).iter() {
                    out.glyphs.push(Glyph { face: face.clone(), gid: g.gid, x: pen + g.dx * sz * sx, y: -g.dy * sz - shift, size: sz, sx, sy, skew });
                    pen += g.adv * sz * sx;
                }
            }
        }
    }
    out.width = pen;
    out.ascent = (font.ascent * size * sy).max(f.size * 0.75) + shift.max(0.0);
    out.descent = (font.descent * size * sy).max(f.size * 0.2) - shift.min(0.0);
    if pen <= 0.0 {
        return out;
    }
    if let Some(h) = f.highlight.filter(|h| h.a > 0.0) {
        out.under.push((Rect::new(-size * 0.08, -out.ascent, pen + size * 0.08, out.descent), h));
    }
    let mut line = |o: &LineOpts, y: f64, up: bool| {
        let thick = if o.weight > 0.0 { o.weight } else { (font.underline_thick * size).max(0.5) };
        let y = if up { y - o.offset } else { y + o.offset };
        let color = o.color.unwrap_or(f.color);
        if o.double {
            let t = (thick * 0.6).max(0.4);
            for yy in [y - thick * 0.7, y + thick * 0.7] {
                out.over.push((Rect::new(0.0, yy - t / 2.0, pen, yy + t / 2.0), color));
            }
        } else {
            out.over.push((Rect::new(0.0, y - thick / 2.0, pen, y + thick / 2.0), color));
        }
    };
    if f.underline {
        line(&f.under, font.underline_pos * size - shift, false);
    }
    if f.strike {
        line(&f.strike_opts, -font.cap * size * 0.45 - shift, true);
    }
    out
}

/// A text primitive's laid-out line, when it has a format of its own.
pub fn laid(fonts: &FontDb, t: &TextPrim) -> Option<Laid> {
    let f = t.fmt.as_ref()?;
    Some(lay(fonts, f, &t.text))
}

/// Where a text primitive's line starts (its baseline's left end), turned as it is.
pub fn text_affine(t: &TextPrim) -> Affine {
    Affine::translate(t.at.to_vec2()) * Affine::rotate(t.angle) * Affine::translate((-t.align * t.width, 0.0))
}

/// A text with a format of its own drawn into a picture with transform `a` (chart units to
/// pixels): its highlight, letters, underline and strike-through.
pub fn paint(target: &mut tiny_skia::Pixmap, fonts: &FontDb, t: &TextPrim, a: Affine, clip: Option<&tiny_skia::Mask>) -> bool {
    use crate::render::{skia_color, skia_xf};
    let Some(l) = laid(fonts, t) else { return false };
    let at = a * text_affine(t);
    let mut paint = tiny_skia::Paint { anti_alias: true, ..Default::default() };
    let rect = |target: &mut tiny_skia::Pixmap, paint: &mut tiny_skia::Paint, r: &Rect, c: Rgba| {
        if let Some(p) = crate::render::to_skia_path(&r.to_path(0.1)) {
            paint.set_color(skia_color(c));
            target.fill_path(&p, paint, tiny_skia::FillRule::Winding, skia_xf(at), clip);
        }
    };
    for (r, c) in &l.under {
        rect(target, &mut paint, r, *c);
    }
    paint.set_color(skia_color(t.color));
    for g in &l.glyphs {
        if let Some(gp) = g.face.glyph_path(g.gid) {
            target.fill_path(&gp, &paint, tiny_skia::FillRule::Winding, skia_xf(at * g.affine()), clip);
        }
    }
    for (r, c) in &l.over {
        rect(target, &mut paint, r, *c);
    }
    true
}

/// A text with a format of its own as filled shapes in chart units (the PDF's and «Convertir en
/// objetos»'s): its highlight, its letters in one shape, its lines.
pub fn outlines(fonts: &FontDb, t: &TextPrim) -> Option<Vec<(BezPath, Rgba)>> {
    let l = laid(fonts, t)?;
    let at = text_affine(t);
    let mut out = vec![];
    let rect = |r: &Rect| {
        let mut p = r.to_path(0.1);
        p.apply_affine(at);
        p
    };
    for (r, c) in &l.under {
        out.push((rect(r), *c));
    }
    let mut letters = BezPath::new();
    for g in &l.glyphs {
        if let Some(gp) = g.face.glyph_path(g.gid) {
            let mut b = crate::strokes::skia_to_bez(&gp);
            b.apply_affine(at * g.affine());
            letters.extend(b);
        }
    }
    out.push((letters, t.color));
    for (r, c) in &l.over {
        out.push((rect(r), *c));
    }
    Some(out)
}

/// The weight a style's name says, as CSS numbers it (SVG).
pub fn css_weight(style: &str) -> u32 {
    let s = style.to_lowercase();
    if s.contains("black") || s.contains("heavy") {
        900
    } else if s.contains("extrabold") || s.contains("ultrabold") {
        800
    } else if s.contains("semibold") || s.contains("demi") {
        600
    } else if s.contains("bold") || s.contains("negrita") {
        700
    } else if s.contains("medium") {
        500
    } else if s.contains("extralight") || s.contains("ultralight") {
        200
    } else if s.contains("light") {
        300
    } else if s.contains("thin") || s.contains("hairline") {
        100
    } else {
        400
    }
}

/// A text with a format of its own as SVG: real text in its family, weight and style, letter
/// spacing, capitals, decorations, baseline and scale, on its highlight.
pub fn svg(t: &TextPrim, colour: &dyn Fn(Rgba) -> String) -> Option<String> {
    let f = t.fmt.as_ref()?;
    let esc = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;");
    let mut out = String::new();
    let x0 = -t.align * t.width;
    let turn = if t.angle.abs() > 1e-6 { format!(" rotate({:.3})", t.angle.to_degrees()) } else { String::new() };
    out.push_str(&format!("<g transform=\"translate({:.2} {:.2}){turn}\">", t.at.x, t.at.y));
    if let Some(h) = f.highlight.filter(|h| h.a > 0.0) {
        out.push_str(&format!("<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill={}/>", x0 - 1.0, -f.size * 0.8, t.width + 2.0, f.size * 1.02, colour(h)));
    }
    let text: String = match f.caps {
        Caps::All => t.text.to_uppercase(),
        _ => t.text.clone(),
    };
    let size = if f.position != 0 { f.size * 0.62 } else { f.size };
    let mut attrs = format!(" font-family=\"{}\" font-size=\"{:.2}\" font-weight=\"{}\"", esc(&f.family), size, css_weight(&f.style));
    let st = f.style.to_lowercase();
    if st.contains("italic") || st.contains("oblique") || st.contains("cursiva") {
        attrs.push_str(" font-style=\"italic\"");
    }
    let track = (f.tracking + f.kern) / 1000.0 * size;
    if track.abs() > 1e-6 {
        attrs.push_str(&format!(" letter-spacing=\"{track:.3}\""));
    }
    if matches!(f.caps, Caps::Small | Caps::AllSmall) {
        attrs.push_str(" font-variant=\"small-caps\"");
    }
    let deco: Vec<&str> = [(f.underline, "underline"), (f.strike, "line-through")].iter().filter(|(on, _)| *on).map(|(_, n)| *n).collect();
    if !deco.is_empty() {
        attrs.push_str(&format!(" text-decoration=\"{}\"", deco.join(" ")));
    }
    if f.kerning == Kerning::None {
        attrs.push_str(" font-kerning=\"none\"");
    }
    let shift = f.baseline + if f.position > 0 { f.size * 0.33 } else if f.position < 0 { -f.size * 0.12 } else { 0.0 };
    let (sx, sy) = (f.hscale / 100.0, f.vscale / 100.0);
    let mut xf = format!("translate({x0:.2} {:.2})", -shift);
    if f.skew.abs() > 1e-6 {
        xf.push_str(&format!(" skewX({:.2})", -f.skew));
    }
    if (sx - 1.0).abs() > 1e-6 || (sy - 1.0).abs() > 1e-6 {
        xf.push_str(&format!(" scale({sx:.4} {sy:.4})"));
    }
    out.push_str(&format!("<text transform=\"{xf}\"{attrs} fill={}>{}</text></g>", colour(t.color), esc(&text)));
    Some(out)
}
