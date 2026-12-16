//! Draw's text, colour and shape options in every mode (asked for on 2026-12-16). The tools every
//! mode shares are in tools.rs (`shared_groups`) and the palettes in sidebar.rs (`palettes`);
//! here: which colours Pixel's Color palette and chips edit (its own main and secondary colours,
//! or Draw's fill and stroke for the vector objects made there), and the texts the modes' objects
//! hold — a chart's title, legend and labels, a diagram's nodes and line labels, a table's cells,
//! a formula — under Draw's «Carácter» and «Párrafo», which act on them as far as each object
//! keeps such a thing: what it can't keep is dimmed. The checks are in unifytest.rs.

use crate::app::{App, Persona};
use crate::chart::{Chart, Part};
use crate::graph::Diagram;
use crate::mathobj::Formula;
use crate::model::*;
use crate::model_ext::CellFont;
use crate::tools::Tool;
use eframe::egui::{self, RichText};
use std::cell::Cell;

/// A mode's object whose text Draw's Carácter and Párrafo act on, and what of it is chosen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Host {
    /// A chart: all its texts (None), or one piece of it (its title, legend, labels...).
    Chart(u64, Option<Part>),
    /// A diagram: all its nodes (None), or one node.
    Diagram(u64, Option<u32>),
    /// A diagram's line, whose label is in the diagram's type.
    DiagramLine(u64),
    /// A table: all of it (None), or the chosen cells (first row and column, last row and column).
    Table(u64, Option<(usize, usize, usize, usize)>),
    Formula(u64),
}

impl Host {
    pub fn id(self) -> u64 {
        match self {
            Host::Chart(id, _) | Host::Diagram(id, _) | Host::DiagramLine(id) | Host::Table(id, _) | Host::Formula(id) => id,
        }
    }
    /// What it is, above its options in Estilo.
    pub fn title(self) -> String {
        match self {
            Host::Chart(_, Some(p)) => format!("Gráfico: {}", p.name().to_lowercase()),
            Host::Chart(_, None) => "Texto del gráfico".into(),
            Host::Diagram(_, Some(_)) => "Texto del nodo".into(),
            Host::Diagram(_, None) => "Texto del diagrama".into(),
            Host::DiagramLine(_) => "Etiqueta de la línea".into(),
            Host::Table(_, Some(_)) => "Texto de las celdas".into(),
            Host::Table(_, None) => "Texto de la tabla".into(),
            Host::Formula(_) => "Fórmula".into(),
        }
    }
}

/// What of Draw's Carácter and Párrafo an object keeps.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Takes {
    pub family: bool,
    pub style: bool,
    pub size: bool,
    pub color: bool,
    /// Left, centre, right and justified.
    pub align: [bool; 4],
}

impl Takes {
    /// Whether it has paragraphs to align.
    pub fn paragraphs(&self) -> bool {
        self.align.iter().any(|a| *a)
    }
}

thread_local! {
    /// While Carácter and Párrafo are drawn for a mode's object: what it keeps.
    static TAKES: Cell<Option<Takes>> = const { Cell::new(None) };
}

/// Whether the Carácter or Párrafo field named `what` acts: always for texts; for a mode's
/// object, only what it keeps («Tamaño», «Color», the font's «Estilo»; the rest is dimmed).
pub fn takes(what: &str) -> bool {
    match TAKES.with(|t| t.get()) {
        None => true,
        Some(t) => match what {
            "Tamaño" => t.size,
            "Color" => t.color,
            "Estilo" => t.style,
            _ => false,
        },
    }
}

/// Whether the paragraph alignment `a` acts (see `takes`).
pub fn takes_align(a: Align) -> bool {
    match TAKES.with(|t| t.get()) {
        None => true,
        Some(t) => align_kept(&t, a),
    }
}

fn align_kept(t: &Takes, a: Align) -> bool {
    match a {
        Align::Left => t.align[0],
        Align::Center => t.align[1],
        Align::Right => t.align[2],
        Align::Justify => t.align[3],
        _ => false,
    }
}

/// Runs `f` with Carácter and Párrafo keeping to what `t` says.
pub fn keeping<R>(t: Takes, f: impl FnOnce() -> R) -> R {
    let before = TAKES.with(|c| c.replace(Some(t)));
    let out = f();
    TAKES.with(|c| c.set(before));
    out
}

/// Whether a style's name says bold, and italic.
pub fn style_flags(style: &str) -> (bool, bool) {
    let s = style.to_lowercase();
    let bold = ["bold", "black", "heavy", "negrita"].iter().any(|w| s.contains(w));
    let italic = ["italic", "oblique", "cursiva"].iter().any(|w| s.contains(w));
    (bold, italic)
}

fn plain_name(bold: bool, italic: bool) -> &'static str {
    match (bold, italic) {
        (false, false) => "Regular",
        (true, false) => "Bold",
        (false, true) => "Italic",
        (true, true) => "Bold Italic",
    }
}

/// What changed in Carácter or Párrafo, as an object can keep it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Change {
    pub family: Option<String>,
    pub style: Option<String>,
    pub size: Option<f64>,
    pub color: Option<Rgba>,
    pub align: Option<Align>,
}

impl Change {
    /// What went from `a` to `b`, of what `t` keeps.
    pub fn between(a: &CharFmt, b: &CharFmt, t: &Takes) -> Change {
        Change {
            family: (t.family && a.family != b.family).then(|| b.family.clone()),
            style: (t.style && a.style != b.style).then(|| b.style.clone()),
            size: (t.size && a.size != b.size).then_some(b.size),
            color: (t.color && a.color != b.color).then_some(b.color),
            align: None,
        }
    }
    pub fn is_empty(&self) -> bool {
        *self == Change::default()
    }
    fn flags(&self) -> Option<(bool, bool)> {
        self.style.as_deref().map(style_flags)
    }
}

/// A chart's text as Draw's format: one piece's own, or the chart's (its labels' size and ink).
/// Its family is the whole chart's.
pub fn chart_fmt(c: &Chart, part: Option<Part>) -> (CharFmt, Takes) {
    let mut f = CharFmt { family: c.font.clone(), style: "Regular".into(), size: c.size, color: c.ink, ..CharFmt::default() };
    let mut t = Takes { family: true, size: true, color: true, ..Takes::default() };
    if let Some(p) = part {
        let l = c.look(p);
        // As the chart sets them: the title larger and bold, the legend and axis titles a little
        // smaller.
        let k = match p {
            Part::Title => 1.45,
            Part::Legend | Part::XTitle | Part::YTitle => 0.95,
            _ => 1.0,
        };
        f.size = l.size.unwrap_or(c.size * k);
        f.color = l.color.unwrap_or(c.ink);
        f.style = plain_name(l.bold.unwrap_or(p == Part::Title), false).into();
        t.style = true;
    }
    (f, t)
}

pub fn chart_set(c: &mut Chart, part: Option<Part>, ch: &Change) {
    if let Some(f) = &ch.family {
        c.font = f.clone();
    }
    match part {
        Some(p) => {
            let mut l = c.look(p);
            if let Some((bold, _)) = ch.flags() {
                l.bold = Some(bold);
            }
            if let Some(s) = ch.size {
                l.size = Some(s);
            }
            if let Some(col) = ch.color {
                l.color = Some(col);
            }
            c.set_look(p, l);
        }
        None => {
            if let Some(s) = ch.size {
                c.size = s;
            }
            if let Some(col) = ch.color {
                c.ink = col;
            }
        }
    }
}

/// A diagram's node alignment (0 centre, 1 left, 2 right) as a paragraph's.
fn node_align(a: u8) -> Align {
    match a {
        1 => Align::Left,
        2 => Align::Right,
        _ => Align::Center,
    }
}

fn align_node(a: Align) -> u8 {
    match a {
        Align::Left => 1,
        Align::Right => 2,
        _ => 0,
    }
}

/// A diagram's text as Draw's formats: one node's, or the whole diagram's (its type, and the
/// first node's look); a line's label is in the diagram's type.
pub fn diagram_fmt(d: &Diagram, node: Option<u32>, line: bool) -> (CharFmt, ParaFmt, Takes) {
    let mut f = CharFmt { family: d.font.clone(), style: "Regular".into(), size: d.size, color: Rgba::BLACK, ..CharFmt::default() };
    if line {
        return (f, ParaFmt::default(), Takes { family: true, size: true, ..Takes::default() });
    }
    let n = node.and_then(|id| d.node(id)).or(d.nodes.first());
    let ink = n.and_then(|n| d.laid.as_ref().and_then(|l| l.node(n.id)).map(|l| l.ink));
    let mut p = ParaFmt::default();
    if let Some(n) = n {
        if node.is_some() {
            f.family = n.font.clone().unwrap_or_else(|| d.font.clone());
            f.size = n.font_size.unwrap_or(d.size);
        }
        f.style = plain_name(n.bold.unwrap_or(false), n.italic).into();
        f.color = n.ink.or(ink).unwrap_or(Rgba::BLACK);
        p.align = node_align(n.align);
    }
    (f, p, Takes { family: true, style: true, size: true, color: true, align: [true, true, true, false] })
}

pub fn diagram_set(d: &mut Diagram, node: Option<u32>, line: bool, ch: &Change) {
    if line || node.is_none() {
        // The diagram's own type (every node's, which then has none of its own).
        if let Some(f) = &ch.family {
            d.font = f.clone();
        }
        if let Some(s) = ch.size {
            d.size = s;
        }
        if line {
            return;
        }
    }
    let flags = ch.flags();
    for n in d.nodes.iter_mut().filter(|n| node.is_none_or(|id| n.id == id)) {
        if node.is_some() {
            if let Some(f) = &ch.family {
                n.font = Some(f.clone());
            }
            if let Some(s) = ch.size {
                n.font_size = Some(s);
            }
        } else {
            if ch.family.is_some() {
                n.font = None;
            }
            if ch.size.is_some() {
                n.font_size = None;
            }
        }
        if let Some((bold, italic)) = flags {
            n.bold = Some(bold);
            n.italic = italic;
        }
        if let Some(c) = ch.color {
            n.ink = Some(c);
        }
        if let Some(a) = ch.align {
            n.align = align_node(a);
        }
    }
}

/// A table's text as Draw's formats: the chosen cells' (the first's), or the table's.
pub fn table_fmt(t: &TableData, range: Option<(usize, usize, usize, usize)>) -> (CharFmt, ParaFmt, Takes) {
    let ((family, style, size, color), align) = match range {
        Some((ra, ca, _, _)) => {
            let (ar, ac) = t.anchor(ra, ca);
            (t.cell_font(ar, ac), t.cell_align(ar, ac).0)
        }
        None => ((t.family.clone(), t.style.clone(), t.size, t.color), t.align),
    };
    let f = CharFmt { family, style, size, color, ..CharFmt::default() };
    (f, ParaFmt { align, ..ParaFmt::default() }, Takes { family: true, style: true, size: true, color: true, align: [true; 4] })
}

pub fn table_set(t: &mut TableData, range: Option<(usize, usize, usize, usize)>, ch: &Change) {
    match range {
        Some((ra, ca, rb, cb)) => {
            for r in ra..=rb.min(t.rows.saturating_sub(1)) {
                for c in ca..=cb.min(t.cols.saturating_sub(1)) {
                    if t.covered(r, c) {
                        continue;
                    }
                    let l = t.look_mut(r, c);
                    if let Some(a) = ch.align {
                        l.halign = Some(a);
                    }
                    if ch.family.is_some() || ch.style.is_some() || ch.size.is_some() || ch.color.is_some() {
                        let f = l.font.get_or_insert_with(CellFont::default);
                        if let Some(v) = &ch.family {
                            f.family = Some(v.clone());
                        }
                        if let Some(v) = &ch.style {
                            f.style = Some(v.clone());
                        }
                        if let Some(v) = ch.size {
                            f.size = Some(v);
                        }
                        if let Some(v) = ch.color {
                            f.color = Some(v);
                        }
                    }
                }
            }
        }
        None => {
            // The whole table: its own type, which every cell then takes (as a text frame's
            // format goes to all its letters).
            if let Some(v) = &ch.family {
                t.family = v.clone();
            }
            if let Some(v) = &ch.style {
                t.style = v.clone();
            }
            if let Some(v) = ch.size {
                t.size = v;
            }
            if let Some(v) = ch.color {
                t.color = v;
            }
            if let Some(a) = ch.align {
                t.align = a;
            }
            for l in &mut t.cell_looks {
                if ch.align.is_some() {
                    l.halign = None;
                }
                if let Some(f) = &mut l.font {
                    if ch.family.is_some() {
                        f.family = None;
                    }
                    if ch.style.is_some() {
                        f.style = None;
                    }
                    if ch.size.is_some() {
                        f.size = None;
                    }
                    if ch.color.is_some() {
                        f.color = None;
                    }
                }
                if l.font.as_ref().is_some_and(|f| f.is_plain()) {
                    l.font = None;
                }
            }
        }
    }
    t.tidy_looks();
}

/// A formula's type as Draw's format (its colour is its object's fill).
pub fn formula_fmt(g: &Formula, fill: &Paint, family: String) -> (CharFmt, Takes) {
    let f = CharFmt { family: if g.family.is_empty() { family } else { g.family.clone() }, style: "Regular".into(), size: g.size, color: fill.main_color().unwrap_or(Rgba::BLACK), ..CharFmt::default() };
    (f, Takes { family: true, size: true, color: true, ..Takes::default() })
}

pub fn formula_set(g: &mut Formula, ch: &Change) {
    if let Some(f) = &ch.family {
        g.family = f.clone();
    }
    if let Some(s) = ch.size {
        g.size = s;
    }
    g.built = None;
}

impl App {
    /// Whether the Color palette and the tools bar's chips are Pixel's main and secondary colours
    /// (for its brushes, selections and pictures) rather than Draw's fill and stroke, which the
    /// vector objects made in Pixel (text, shapes, lines) take as in Draw.
    pub(crate) fn pixel_paints(&self) -> bool {
        if self.persona != Persona::Pixel {
            return false;
        }
        let t = self.tool();
        let pixel_tool = crate::tools::is_pixel_brush(t) || matches!(t, Tool::Bucket | Tool::MarqueeRect | Tool::MarqueeEllipse | Tool::Lasso | Tool::PolyLasso | Tool::Wand);
        let vector_tool = crate::tools::is_form_tool(t)
            || matches!(t, Tool::ArtText | Tool::FrameText | Tool::Line | Tool::Pen | Tool::Pencil | Tool::VBrush | Tool::Calligraphic | Tool::Outline | Tool::Mesh | Tool::Fill | Tool::ShapeBuilder | Tool::Knife | Tool::VEraser | Tool::Contour | Tool::Blend | Tool::OnPath | Tool::Dimension | Tool::Node);
        let typing = self.tab().is_some_and(|t| t.text.is_some());
        pixel_tool || !(vector_tool || typing || self.draw_like())
    }

    /// The mode's object whose text Carácter and Párrafo act on: the one object chosen, when it's
    /// a chart, a diagram, a table or a formula (and no text is being typed), with what of it is
    /// chosen (a chart's piece, a diagram's node or line, a table's cells).
    pub(crate) fn text_host(&self) -> Option<Host> {
        let tab = self.tab()?;
        if tab.text.is_some() {
            return None;
        }
        let [id] = tab.sel.as_slice() else { return None };
        let id = *id;
        let Kind::Shape(s) = &tab.doc.get(id)?.kind else { return None };
        match &s.geom {
            Geom::Chart(_) => Some(Host::Chart(id, self.chart.part.filter(|(c, _)| *c == id).map(|(_, p)| p))),
            Geom::Diagram(_) => Some(match (self.graph.sel, self.graph.line) {
                (Some((d, n)), _) if d == id => Host::Diagram(id, Some(n)),
                (_, Some((d, ..))) if d == id => Host::DiagramLine(id),
                _ => Host::Diagram(id, None),
            }),
            Geom::Table(_) => Some(Host::Table(id, self.cell_range().filter(|r| r.0 == id).map(|r| (r.1, r.2, r.3, r.4)))),
            Geom::Math(_) => Some(Host::Formula(id)),
            _ => None,
        }
    }

    /// The text of `h` as Draw's formats, and what it keeps.
    pub(crate) fn host_formats(&self, h: Host) -> Option<(CharFmt, ParaFmt, Takes)> {
        let tab = self.tab()?;
        let Kind::Shape(s) = &tab.doc.get(h.id())?.kind else { return None };
        let (mut f, p, t) = match (&s.geom, h) {
            (Geom::Chart(c), Host::Chart(_, part)) => {
                let (f, t) = chart_fmt(c, part);
                (f, ParaFmt::default(), t)
            }
            (Geom::Diagram(d), Host::Diagram(_, node)) => diagram_fmt(d, node, false),
            (Geom::Diagram(d), Host::DiagramLine(_)) => diagram_fmt(d, None, true),
            (Geom::Table(tb), Host::Table(_, range)) => table_fmt(tb, range),
            (Geom::Math(g), Host::Formula(_)) => {
                let (f, t) = formula_fmt(g, &s.fill, crate::mathobj::default_family(&self.fonts));
                (f, ParaFmt::default(), t)
            }
            _ => return None,
        };
        // Bold and italic shown by the family's own name for them.
        if t.style && !matches!(h, Host::Table(..)) {
            let (bold, italic) = style_flags(&f.style);
            let styles = self.fonts.styles(&f.family);
            if let Some(s) = styles.iter().find(|s| style_flags(s) == (bold, italic) && (s.as_str() == plain_name(bold, italic) || styles.iter().all(|o| o.as_str() != plain_name(bold, italic)))) {
                f.style = s.clone();
            }
        }
        Some((f, p, t))
    }

    /// `ch` on the text of `h` (one step to undo, a field dragged included).
    pub(crate) fn host_apply(&mut self, h: Host, label: &str, ch: &Change) {
        if ch.is_empty() {
            return;
        }
        let ch = ch.clone();
        self.live_edit(label, |t| {
            let Some(Kind::Shape(s)) = t.doc.get_mut(h.id()).map(|n| &mut n.kind) else { return };
            match (&mut s.geom, h) {
                (Geom::Chart(c), Host::Chart(_, part)) => chart_set(c, part, &ch),
                (Geom::Diagram(d), Host::Diagram(_, node)) => diagram_set(d, node, false, &ch),
                (Geom::Diagram(d), Host::DiagramLine(_)) => diagram_set(d, None, true, &ch),
                (Geom::Table(tb), Host::Table(_, range)) => table_set(tb, range, &ch),
                (Geom::Math(g), Host::Formula(_)) => {
                    formula_set(g, &ch);
                    if let Some(c) = ch.color {
                        s.fill = Paint::Solid(c);
                    }
                }
                _ => {}
            }
        });
    }

    /// Draw's Carácter for the mode's object chosen (`text_host`): false when there's none.
    pub(crate) fn host_character(&mut self, ui: &mut egui::Ui) -> bool {
        let Some(h) = self.text_host() else { return false };
        self.host_character_of(ui, h);
        true
    }

    /// Draw's Párrafo for the mode's object chosen: false when there's none.
    pub(crate) fn host_paragraph(&mut self, ui: &mut egui::Ui) -> bool {
        let Some(h) = self.text_host() else { return false };
        self.host_paragraph_of(ui, h);
        true
    }

    /// Draw's Carácter fields on the text of `h`, what it can't keep dimmed.
    pub(crate) fn host_character_of(&mut self, ui: &mut egui::Ui, h: Host) {
        let Some((cf, _, t)) = self.host_formats(h) else { return };
        let unit = self.tab().map(|t| t.doc.units.text).unwrap_or(Unit::Pt);
        let mut v = cf.clone();
        // No preview of the families under the pointer: that shows on Draw's texts.
        let quiet = std::mem::replace(&mut self.no_font_preview, true);
        let picked = crate::units::scope(unit, || keeping(t, || self.char_fields(ui, &mut v)));
        self.no_font_preview = quiet;
        let mut ch = Change::between(&cf, &v, &t);
        if let Some((fam, sty)) = picked {
            ch.family = (fam != cf.family).then_some(fam);
            ch.style = t.style.then_some(sty);
        }
        self.host_apply(h, "Carácter", &ch);
    }

    /// Draw's Párrafo fields on the text of `h`: its alignment, when it has paragraphs; the rest
    /// dimmed.
    pub(crate) fn host_paragraph_of(&mut self, ui: &mut egui::Ui, h: Host) {
        let Some((_, pf, t)) = self.host_formats(h) else { return };
        let unit = self.tab().map(|t| t.doc.units.text).unwrap_or(Unit::Pt);
        let mut v = pf.clone();
        crate::units::scope(unit, || keeping(t, || ui.scope(|ui| self.para_fields(ui, &mut v))));
        if v.align != pf.align && align_kept(&t, v.align) {
            self.host_apply(h, "Párrafo", &Change { align: Some(v.align), ..Change::default() });
        }
    }

    /// The text of `h` inside a mode's own card (a diagram's node): Draw's Carácter fields, then
    /// its paragraph alignment with Draw's buttons.
    pub(crate) fn host_text_of(&mut self, ui: &mut egui::Ui, h: Host) {
        let pal = self.pal;
        self.host_character_of(ui, h);
        let Some((_, pf, t)) = self.host_formats(h) else { return };
        if !t.paragraphs() {
            return;
        }
        let mut a = pf.align;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            for (icon, al, tip) in [("text-align-start", Align::Left, "Izquierda"), ("text-align-center", Align::Center, "Centro"), ("text-align-end", Align::Right, "Derecha"), ("text-align-justify", Align::Justify, "Justificar")] {
                let r = ui.add_enabled_ui(align_kept(&t, al), |ui| crate::theme::icon_button(ui, &pal, icon, 28.0, a == al, tip)).inner;
                if r.clicked() {
                    a = al;
                }
            }
        });
        if a != pf.align {
            self.host_apply(h, "Párrafo", &Change { align: Some(a), ..Change::default() });
        }
    }

    /// Draw's «Carácter» and «Párrafo» for the mode's object chosen, as folding cards (Board's
    /// cells, under their properties).
    pub(crate) fn host_text_cards(&mut self, ui: &mut egui::Ui) {
        let Some(h) = self.text_host() else { return };
        let pal = self.pal;
        crate::theme::fold_section(ui, &pal, "host-char", "Carácter", false, |ui| self.host_character_of(ui, h));
        crate::theme::fold_section(ui, &pal, "host-para", "Párrafo", false, |ui| self.host_paragraph_of(ui, h));
    }

    /// Estilo: the text of the mode's object chosen, with Draw's Carácter (and Párrafo, when it
    /// has paragraphs to align).
    pub(crate) fn host_style_cards(&mut self, ui: &mut egui::Ui) {
        let Some(h) = self.text_host() else { return };
        let Some((_, _, t)) = self.host_formats(h) else { return };
        let pal = self.pal;
        ui.label(RichText::new(h.title()).font(crate::theme::semibold(12.0)).color(pal.accent));
        crate::theme::fold_section(ui, &pal, "style-host-char", "Carácter", true, |ui| self.host_character_of(ui, h));
        if t.paragraphs() {
            crate::theme::fold_section(ui, &pal, "style-host-para", "Párrafo", true, |ui| self.host_paragraph_of(ui, h));
        }
    }
}
