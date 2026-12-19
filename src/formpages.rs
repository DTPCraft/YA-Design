//! Form's Lienzos the way professional page layout keeps them:
//! - sections (Documento ▸ Numeración y secciones…): from the Lienzo a section starts on, its
//!   Lienzos are numbered in its style (1, 01, 001, i, I, a, A), from its own start or on from
//!   the section before, with its prefix; its marker is a text field (a chapter's name in a
//!   running head);
//! - spreads that follow the numbers: Lienzos with even numbers on the left, odd ones on the
//!   right (page 1 alone);
//! - master items overridden on a Lienzo (a copy of its own, to change there) or hidden there;
//! - the Lienzos panel: the masters, dragged onto a Lienzo to apply them; the spreads with their
//!   labels, master letters and section marks, dragged to put the Lienzos in another order.
//!
//! A Lienzo's key number stays `Document::page_number` (the document's start plus its place):
//! it's unique, so whatever carries it (the renderer's master numbering, contents entries) finds
//! the Lienzo again and shows its label from here.

use crate::app::App;
use crate::menus::Action;
use crate::model::*;
use crate::theme::Tip;
use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Pos2, Rect, RichText, Sense, Stroke, Vec2};
use serde::{Deserialize, Serialize};

/// How a section numbers its Lienzos.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum PageNumStyle {
    #[default]
    Arabic,
    /// 01, 02, 03…
    Arabic2,
    /// 001, 002, 003…
    Arabic3,
    LowerRoman,
    UpperRoman,
    LowerAlpha,
    UpperAlpha,
}

impl PageNumStyle {
    pub const ALL: [PageNumStyle; 7] = [PageNumStyle::Arabic, PageNumStyle::Arabic2, PageNumStyle::Arabic3, PageNumStyle::LowerRoman, PageNumStyle::UpperRoman, PageNumStyle::LowerAlpha, PageNumStyle::UpperAlpha];
    pub fn name(self) -> &'static str {
        match self {
            PageNumStyle::Arabic => "1, 2, 3, 4…",
            PageNumStyle::Arabic2 => "01, 02, 03…",
            PageNumStyle::Arabic3 => "001, 002, 003…",
            PageNumStyle::LowerRoman => "i, ii, iii, iv…",
            PageNumStyle::UpperRoman => "I, II, III, IV…",
            PageNumStyle::LowerAlpha => "a, b, c, d…",
            PageNumStyle::UpperAlpha => "A, B, C, D…",
        }
    }
    /// The number `n` in this style.
    pub fn format(self, n: u32) -> String {
        match self {
            PageNumStyle::Arabic => n.to_string(),
            PageNumStyle::Arabic2 => format!("{n:02}"),
            PageNumStyle::Arabic3 => format!("{n:03}"),
            PageNumStyle::LowerRoman => crate::compose::list_number(n, NumStyle::LowerRoman),
            PageNumStyle::UpperRoman => crate::compose::list_number(n, NumStyle::UpperRoman),
            PageNumStyle::LowerAlpha => crate::compose::list_number(n, NumStyle::LowerAlpha),
            PageNumStyle::UpperAlpha => crate::compose::list_number(n, NumStyle::UpperAlpha),
        }
    }
    /// PDF's name for it (/PageLabels): the zero-padded ones read as plain numbers there.
    fn pdf(self) -> &'static str {
        match self {
            PageNumStyle::Arabic | PageNumStyle::Arabic2 | PageNumStyle::Arabic3 => "/D",
            PageNumStyle::LowerRoman => "/r",
            PageNumStyle::UpperRoman => "/R",
            PageNumStyle::LowerAlpha => "/a",
            PageNumStyle::UpperAlpha => "/A",
        }
    }
}

/// A section: its Lienzos from the one it starts on up to the next section's.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Section {
    /// The number of its first Lienzo; None: numbering goes on from the Lienzo before.
    pub start: Option<u32>,
    pub style: PageNumStyle,
    /// Before each number in the Lienzos panel (and in the number fields with
    /// `prefix_in_numbers`): «A-», «Anexo ».
    pub prefix: String,
    /// What the «Marcador de sección» field shows on its Lienzos (a chapter's name).
    pub marker: String,
    pub prefix_in_numbers: bool,
}

impl Default for Section {
    fn default() -> Self {
        Section { start: Some(1), style: PageNumStyle::Arabic, prefix: String::new(), marker: String::new(), prefix_in_numbers: false }
    }
}

/// The first Lienzo's number: its section's start, else the document's.
fn first_number(doc: &Document) -> u32 {
    doc.pages.first().and_then(|p| p.section.as_ref()).and_then(|s| s.start).unwrap_or(doc.start_number)
}

/// Every Lienzo's section (the index of the Lienzo it starts on) and number in it.
pub fn all_numbers(doc: &Document) -> Vec<(usize, u32)> {
    let mut out = Vec::with_capacity(doc.pages.len());
    let (mut sec, mut n) = (0usize, first_number(doc));
    for (k, p) in doc.pages.iter().enumerate() {
        if k > 0 {
            match &p.section {
                Some(s) => {
                    sec = k;
                    n = s.start.unwrap_or(n.saturating_add(1));
                }
                None => n = n.saturating_add(1),
            }
        }
        out.push((sec, n));
    }
    out
}

/// Lienzo `i`'s section (the index of the Lienzo it starts on) and its number in it.
fn number_at(doc: &Document, i: usize) -> (usize, u32) {
    let (mut sec, mut n) = (0usize, first_number(doc));
    for (k, p) in doc.pages.iter().enumerate().take(i + 1).skip(1) {
        match &p.section {
            Some(s) => {
                sec = k;
                n = s.start.unwrap_or(n.saturating_add(1));
            }
            None => n = n.saturating_add(1),
        }
    }
    (sec, n)
}

/// Lienzo `i`'s number in its section (what decides odd and even, left and right).
pub fn number_value(doc: &Document, i: usize) -> u32 {
    number_at(doc, i).1
}

/// The section that starts on Lienzo `s` (the first one has one even when none was set).
fn section_from(doc: &Document, s: usize) -> Section {
    doc.pages.get(s).and_then(|p| p.section.clone()).unwrap_or_else(|| Section { start: Some(doc.start_number), ..Default::default() })
}

/// The section Lienzo `i` is in.
pub fn section_of(doc: &Document, i: usize) -> Section {
    section_from(doc, number_at(doc, i).0)
}

/// Lienzo `i` as the Lienzos panel and the info bar name it: its prefix and number in its style.
pub fn label(doc: &Document, i: usize) -> String {
    let (s, n) = number_at(doc, i);
    let sec = section_from(doc, s);
    format!("{}{}", sec.prefix, sec.style.format(n))
}

/// Every Lienzo's label at once.
pub fn all_labels(doc: &Document) -> Vec<String> {
    let mut secs: Vec<(usize, Section)> = vec![];
    all_numbers(doc)
        .into_iter()
        .map(|(s, n)| {
            if secs.last().is_none_or(|(k, _)| *k != s) {
                secs.push((s, section_from(doc, s)));
            }
            let sec = &secs.last().expect("a section").1;
            format!("{}{}", sec.prefix, sec.style.format(n))
        })
        .collect()
}

/// What the «Número de Lienzo» field (and contents and index entries) show for Lienzo `i`: the
/// number in its style, with the prefix when the section says so.
pub fn number_text(doc: &Document, i: usize) -> String {
    let (s, n) = number_at(doc, i);
    let sec = section_from(doc, s);
    if sec.prefix_in_numbers {
        format!("{}{}", sec.prefix, sec.style.format(n))
    } else {
        sec.style.format(n)
    }
}

/// What the «Marcador de sección» field shows on Lienzo `i`.
pub fn marker(doc: &Document, i: usize) -> String {
    section_of(doc, i).marker
}

/// The Lienzo whose key number (`Document::page_number`) is `n`.
pub fn index_of_number(doc: &Document, n: u32) -> Option<usize> {
    n.checked_sub(doc.start_number).map(|k| k as usize).filter(|k| *k < doc.pages.len())
}

/// `number_text` of the Lienzo with key number `n` (the number itself when there's none).
pub fn number_text_for(doc: &Document, n: u32) -> String {
    index_of_number(doc, n).map(|i| number_text(doc, i)).unwrap_or_else(|| n.to_string())
}

/// `marker` of the Lienzo with key number `n`.
pub fn marker_for(doc: &Document, n: u32) -> String {
    index_of_number(doc, n).map(|i| marker(doc, i)).unwrap_or_default()
}

/// The Lienzos side by side (facing Lienzos): each spread's Lienzos in order. A Lienzo with an
/// even number is a left-hand one and starts a spread; one with an odd number joins the
/// left-hand Lienzo before it, or stands alone on the right. Without facing Lienzos, one each.
pub fn spreads(doc: &Document) -> Vec<Vec<usize>> {
    let n = doc.pages.len();
    if !doc.facing {
        return (0..n).map(|i| vec![i]).collect();
    }
    let left: Vec<bool> = all_numbers(doc).iter().map(|(_, v)| v % 2 == 0).collect();
    let mut out: Vec<Vec<usize>> = vec![];
    for i in 0..n {
        match out.last_mut() {
            Some(s) if !left[i] && s.len() == 1 && left[s[0]] => s.push(i),
            _ => out.push(vec![i]),
        }
    }
    out
}

/// Text with a page number or section marker the renderer fills in for master items.
pub fn has_page_fields(s: &Story) -> bool {
    s.paras.iter().any(|p| p.text.contains(|c: char| c == '#' || c == FIELD_PAGE || c == FIELD_SECTION))
}

/// A master item's story as it shows on the Lienzo with key number `n`: "#" and the «Número de
/// Lienzo» field as its number, the «Marcador de sección» field as its section's marker.
pub fn numbered_story(doc: &Document, s: &Story, n: u32) -> Story {
    let mut s = s.clone();
    let num = number_text_for(doc, n);
    let mark = marker_for(doc, n);
    for p in &mut s.paras {
        let mut from = 0usize;
        while let Some(ci) = p.text.chars().skip(from).position(|c| c == '#' || c == FIELD_PAGE || c == FIELD_SECTION).map(|k| k + from) {
            let section = p.text.chars().nth(ci) == Some(FIELD_SECTION);
            let with = if section { &mark } else { &num };
            let f = p.fmt_at(ci).clone();
            p.delete(ci, ci + 1);
            if !with.is_empty() {
                p.insert(ci, with, f);
            }
            from = ci + with.chars().count();
        }
    }
    s
}

/// The master's layers as page `page` shows them: none without a master or with its items
/// hidden there; the items overridden on the page left unseen (kept in place, so paths into the
/// master stay right).
pub fn master_layers<'a>(doc: &'a Document, page: &Page) -> Option<std::borrow::Cow<'a, Vec<Node>>> {
    if page.hide_master {
        return None;
    }
    let m = page.master.and_then(|mi| doc.masters.get(mi))?;
    if page.overrides.is_empty() {
        return Some(std::borrow::Cow::Borrowed(&m.layers));
    }
    let mut layers = m.layers.clone();
    for l in &mut layers {
        l.walk_mut(&mut |n| {
            if page.overrides.iter().any(|(mid, _)| *mid == n.id) {
                n.visible = false;
            }
        });
    }
    Some(std::borrow::Cow::Owned(layers))
}

/// Copies Lienzo `pi`'s master items onto it (every one, or the top-level item holding `only`):
/// each goes into the Lienzo's layer named as the master's layer (one is made at the bottom when
/// there's none), under the Lienzo's own objects, and the master's item isn't drawn there any
/// more. Page-number marks ("#") become the «Número de Lienzo» field, which shows the same.
/// Returns the copies' ids.
pub fn override_items(doc: &mut Document, pi: usize, only: Option<u64>) -> Vec<u64> {
    let Some(page) = doc.pages.get(pi) else { return vec![] };
    let Some(master) = page.master.and_then(|m| doc.masters.get(m)) else { return vec![] };
    let done: Vec<u64> = page.overrides.iter().map(|o| o.0).collect();
    let holds = |n: &Node, id: u64| {
        let mut has = false;
        n.walk(&mut |c| has |= c.id == id);
        has
    };
    // (the master layer's name, the item)
    let mut items: Vec<(String, Node)> = vec![];
    // The items of the master's layers (its layers themselves stay the master's).
    for l in master.layers.iter().filter(|l| l.is_group() && l.visible) {
        for c in &l.children {
            if c.visible && !done.contains(&c.id) && only.is_none_or(|id| holds(c, id)) {
                items.push((l.name.clone(), c.clone()));
            }
        }
    }
    let mut copies = vec![];
    // How many copies each layer already took (they keep the master's order, at its bottom).
    let mut placed: Vec<(u64, usize)> = vec![];
    for (layer_name, mut item) in items {
        let master_id = item.id;
        let mut next = doc.next_id + 1;
        item.reassign_ids(&mut next);
        doc.next_id = doc.next_id.max(next);
        let copy_id = item.id;
        let found = doc.pages[pi].layers.iter().find(|l| l.is_group() && (l.name == layer_name || layer_name.is_empty())).map(|l| l.id);
        let lid = match found {
            Some(id) => id,
            None => {
                let id = doc.new_id();
                let name = if layer_name.is_empty() { "Capa 1".to_string() } else { layer_name.clone() };
                doc.pages[pi].layers.insert(0, Node::new(id, &name, Kind::Group));
                id
            }
        };
        let at = match placed.iter_mut().find(|(l, _)| *l == lid) {
            Some((_, k)) => {
                *k += 1;
                *k - 1
            }
            None => {
                placed.push((lid, 1));
                0
            }
        };
        if let Some(l) = doc.get_mut(lid) {
            let at = at.min(l.children.len());
            l.children.insert(at, item);
        }
        crate::tools::duplicate_stories(doc, &[copy_id]);
        // Its texts' page-number marks, as fields of the Lienzo.
        let mut stories = vec![];
        if let Some(n) = doc.get(copy_id) {
            n.walk(&mut |c| {
                if let Kind::Text(t) = &c.kind {
                    stories.push(t.story);
                }
            });
        }
        for sid in stories {
            if let Some(s) = doc.story_mut(sid) {
                for p in &mut s.paras {
                    if p.text.contains('#') {
                        p.text = p.text.replace('#', &FIELD_PAGE.to_string());
                    }
                }
            }
        }
        doc.pages[pi].overrides.push((master_id, copy_id));
        copies.push(copy_id);
    }
    copies
}

/// Takes away Lienzo `pi`'s copies of master items (those still there) and shows the master's
/// own again. How many there were.
pub fn remove_overrides(doc: &mut Document, pi: usize) -> usize {
    let Some(page) = doc.pages.get(pi) else { return 0 };
    let copies: Vec<u64> = page.overrides.iter().map(|o| o.1).collect();
    let n = copies.len();
    crate::ops::remove_nodes(doc, &copies);
    crate::ops::tidy_stories(doc);
    doc.pages[pi].overrides.clear();
    n
}

/// After a Lienzo was copied (`new` from `old`, ids given again in the same order): its
/// overrides point at its own copies, and it starts no section of its own.
pub fn after_duplicate(old: &Page, new: &mut Page) {
    new.section = None;
    if new.overrides.is_empty() {
        return;
    }
    let mut a = vec![];
    let mut b = vec![];
    for l in &old.layers {
        l.walk(&mut |n| a.push(n.id));
    }
    for l in &new.layers {
        l.walk(&mut |n| b.push(n.id));
    }
    let map = |id: u64| a.iter().position(|x| *x == id).and_then(|k| b.get(k).copied());
    new.overrides = new.overrides.iter().filter_map(|(m, c)| map(*c).map(|c| (*m, c))).collect();
}

/// Moves Lienzo `from` to slot `to` (before Lienzo `to`, or at the end with the number of
/// Lienzos); a section starting on it goes with it. The Lienzo's new index.
pub fn move_page(doc: &mut Document, from: usize, to: usize) -> usize {
    let n = doc.pages.len();
    if from >= n {
        return from;
    }
    let to = to.min(n);
    if to == from || to == from + 1 {
        return from;
    }
    let p = doc.pages.remove(from);
    let at = if to > from { to - 1 } else { to };
    doc.pages.insert(at, p);
    crate::ops::renumber(doc);
    at
}

/// Puts `count` new Lienzos at index `at` (0..=n), set up like Lienzo `like` (size, margins,
/// columns, paper) and using `master` (its setup comes with it). The index of the first one.
pub fn insert_pages(doc: &mut Document, at: usize, count: usize, master: Option<usize>, like: usize) -> usize {
    let at = at.min(doc.pages.len());
    let base = doc.pages.get(like.min(doc.pages.len().saturating_sub(1))).cloned();
    for k in 0..count {
        let id = doc.new_id();
        let (w, h) = base.as_ref().map(|b| (b.w, b.h)).unwrap_or((595.0, 842.0));
        let mut p = Page::new(id, "", w, h);
        if let Some(b) = &base {
            p.margins = b.margins;
            p.columns = b.columns;
            p.gutter = b.gutter;
            p.bg = b.bg;
            p.origin = b.origin;
        }
        p.master = master.filter(|m| *m < doc.masters.len());
        if let Some(m) = p.master.and_then(|m| doc.masters.get(m)) {
            p.origin = m.origin;
        }
        let lid = doc.new_id();
        p.layers.push(Node::new(lid, "Capa 1", Kind::Group));
        doc.pages.insert(at + k, p);
    }
    crate::ops::renumber(doc);
    doc.sync_masters();
    at
}

/// /PageLabels for a PDF of `pages` (indices into the document's Lienzos, in the file's order):
/// readers show the Lienzos' own numbers (roman, letters, prefixes). Empty when they're the
/// plain 1, 2, 3.
pub fn pdf_page_labels(doc: &Document, pages: &[usize]) -> String {
    let plain = doc.start_number == 1 && doc.pages.iter().all(|p| p.section.is_none());
    if plain || doc.kind != DocKind::Layout || pages.is_empty() {
        return String::new();
    }
    let nums = all_numbers(doc);
    let mut parts = vec![];
    let mut last: Option<(usize, usize)> = None;
    let pages: Vec<usize> = pages.iter().copied().filter(|i| *i < doc.pages.len()).collect();
    for (k, &i) in pages.iter().enumerate() {
        let Some(&(s, n)) = nums.get(i) else { continue };
        // Again where a section starts or the Lienzos written skip some.
        let fresh = match last {
            None => true,
            Some((ls, li)) => ls != s || i != li + 1,
        };
        if fresh {
            let sec = section_from(doc, s);
            let prefix = if sec.prefix.is_empty() { String::new() } else { format!(" /P {}", pdf_text(&sec.prefix)) };
            parts.push(format!("{k} << /S {}{prefix} /St {} >>", sec.style.pdf(), n.max(1)));
        }
        last = Some((s, i));
    }
    format!(" /PageLabels << /Nums [{}] >>", parts.join(" "))
}

/// A PDF text string: plain ASCII in parentheses, anything else in UTF-16.
fn pdf_text(s: &str) -> String {
    if s.chars().all(|c| c.is_ascii() && !c.is_ascii_control()) {
        let esc: String = s.chars().map(|c| if matches!(c, '(' | ')' | '\\') { format!("\\{c}") } else { c.to_string() }).collect();
        format!("({esc})")
    } else {
        let mut hex = String::from("<FEFF");
        for u in s.encode_utf16() {
            hex.push_str(&format!("{u:04X}"));
        }
        hex.push('>');
        hex
    }
}

/// Form's page commands (`Action::FormCmd`): 0 «Numeración y sección…» of the Lienzo in view, 1
/// override all its master items, 2 take its overrides away, 3 hide or show its master items.
pub const CMD_SECTION: u8 = 0;
pub const CMD_OVERRIDE: u8 = 1;
pub const CMD_UNOVERRIDE: u8 = 2;
pub const CMD_HIDE_MASTER: u8 = 3;

/// Whether `Action::FormCmd(k)` can act now.
pub fn cmd_enabled(app: &App, k: u8) -> bool {
    let Some(t) = app.tab() else { return false };
    if t.doc.kind != DocKind::Layout {
        return false;
    }
    let pg = (!t.masters_view).then(|| t.doc.pages.get(t.page)).flatten();
    match k {
        CMD_SECTION => !t.masters_view,
        CMD_OVERRIDE => pg.is_some_and(|p| !p.hide_master && p.master.and_then(|m| t.doc.masters.get(m)).is_some_and(|m| m.layers.iter().any(|l| l.children.iter().any(|c| c.visible && !p.overrides.iter().any(|o| o.0 == c.id))))),
        CMD_UNOVERRIDE => pg.is_some_and(|p| !p.overrides.is_empty()),
        CMD_HIDE_MASTER => pg.is_some_and(|p| p.master.is_some()),
        _ => false,
    }
}

/// Whether the Lienzo in view hides its master's items (the menu's tick).
pub fn master_hidden(app: &App) -> bool {
    app.tab().is_some_and(|t| !t.masters_view && t.doc.pages.get(t.page).is_some_and(|p| p.hide_master))
}

/// What's being dragged in the Lienzos panel.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Dragging {
    Page(usize),
    /// A master (None: «Ninguno»).
    Master(Option<usize>),
}

fn drag_key() -> egui::Id {
    egui::Id::unique("form-pages-drag")
}

impl App {
    /// `Action::FormCmd(k)`.
    pub(crate) fn form_cmd(&mut self, k: u8, now: f64) {
        let Some(t) = self.tab() else { return };
        let pi = t.page;
        if t.masters_view && k != CMD_SECTION {
            return;
        }
        match k {
            CMD_SECTION => self.open_section_dialog(pi),
            CMD_OVERRIDE => {
                let mut n = 0;
                self.edit("Anular elementos del maestro", |t| {
                    n = override_items(&mut t.doc, pi, None).len();
                    t.sel.clear();
                });
                self.notify(match n {
                    0 => "No quedaban elementos del maestro por anular.".to_string(),
                    1 => "1 elemento del maestro es ahora de este Lienzo.".to_string(),
                    n => format!("{n} elementos del maestro son ahora de este Lienzo."),
                }, now);
            }
            CMD_UNOVERRIDE => self.edit("Quitar anulaciones locales", |t| {
                remove_overrides(&mut t.doc, pi);
                t.sel.retain(|id| t.doc.find(*id).is_some());
            }),
            CMD_HIDE_MASTER => self.edit("Ocultar elementos del maestro", |t| {
                if let Some(p) = t.doc.pages.get_mut(pi) {
                    p.hide_master = !p.hide_master;
                }
            }),
            _ => {}
        }
    }

    /// ⇧⌘ click on a master item seen on a Lienzo (Selección, Form): it becomes the Lienzo's own
    /// (overridden) and is chosen. True when the click was taken.
    pub(crate) fn master_item_click(&mut self, resp: &egui::Response) -> bool {
        if !resp.clicked() || self.tool() != crate::tools::Tool::Move {
            return false;
        }
        let mods = resp.ctx.input(|i| i.modifiers);
        if !(mods.command && mods.shift) {
            return false;
        }
        let Some(pos) = resp.interact_pointer_pos() else { return false };
        self.override_at(pos)
    }

    /// The master item under screen point `pos` on a Lienzo (none of the Lienzo's own objects
    /// there) becomes the Lienzo's own, overridden, and is chosen. True when there was one.
    pub(crate) fn override_at(&mut self, pos: Pos2) -> bool {
        let Some(tab) = self.tab() else { return false };
        if tab.masters_view || tab.doc.kind != DocKind::Layout {
            return false;
        }
        let (page, pt) = self.page_point(tab, pos);
        let tol = 4.0 / tab.zoom.max(0.01);
        let Some(pg) = tab.doc.pages.get(page) else { return false };
        // An object of the Lienzo's own there is chosen as ⇧⌘ always does.
        if crate::tools::hit_test(pg, pt, tol, false).is_some() || pg.hide_master {
            return false;
        }
        let Some(layers) = master_layers(&tab.doc, pg) else { return false };
        let probe = Page { layers: layers.into_owned(), ..Page::new(0, "", pg.w, pg.h) };
        let Some(hit) = crate::tools::hit_test(&probe, pt, tol, false) else { return false };
        let mut copies = vec![];
        self.edit("Anular elemento del maestro", |t| {
            copies = override_items(&mut t.doc, page, Some(hit));
            t.page = page;
            t.sel = copies.clone();
        });
        !copies.is_empty()
    }

    /// Form's Lienzos panel, with the Lienzos in view: the masters to drag onto a Lienzo, the
    /// spreads with their labels, master letters and section marks; a Lienzo dragged elsewhere
    /// changes its place, a click goes to it, its menu has its master, overrides and section.
    pub(crate) fn form_pages_panel(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        let ctx = ui.ctx().clone();
        let mut act: Option<Action> = None;
        let Some(ai) = (!self.docs.is_empty()).then_some(self.active) else { return };
        // The title and buttons, as in the other modes.
        let orientation = self.docs[ai].pages().get(self.docs[ai].page).and_then(crate::actions::orientation_of);
        let mut orient: Option<bool> = None;
        ui.horizontal(|ui| {
            ui.label(RichText::new("Lienzos").font(crate::theme::semibold(13.0)).color(pal.ink));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if crate::theme::icon_button(ui, &pal, "file-minus", 22.0, false, "Borrar este Lienzo").clicked() {
                    act = Some(Action::DeletePage);
                }
                if crate::theme::icon_button(ui, &pal, "copy", 22.0, false, "Duplicar Lienzo").clicked() {
                    act = Some(Action::DuplicatePage);
                }
                if crate::theme::icon_button(ui, &pal, "file-plus", 22.0, false, "Nuevo Lienzo").clicked() {
                    act = Some(Action::AddPage);
                }
                ui.add_space(4.0);
                if crate::theme::icon_button(ui, &pal, "lienzo-apaisado", 22.0, orientation == Some(true), "Lienzo apaisado\nTodos los Lienzos, más anchos que altos").clicked() {
                    orient = Some(true);
                }
                if crate::theme::icon_button(ui, &pal, "lienzo-vertical", 22.0, orientation == Some(false), "Lienzo vertical\nTodos los Lienzos, más altos que anchos").clicked() {
                    orient = Some(false);
                }
            });
        });
        if let Some(l) = orient {
            self.turn_lienzos(l);
        }
        ui.horizontal(|ui| {
            let mut mv = false;
            crate::theme::segmented(ui, &pal, &mut mv, &[(false, "Lienzos"), (true, "Maestros")], ui.available_width());
            if mv {
                act = Some(Action::MasterView);
            }
        });
        ui.add_space(4.0);
        self.form_master_strip(ui, ai, &mut act);
        ui.add_space(2.0);
        let (labels, spreads, facing, n) = {
            let d = &self.docs[ai].doc;
            (all_labels(d), spreads(d), d.facing, d.pages.len())
        };
        let mut rects: Vec<(usize, Rect)> = vec![];
        let mut clip = Rect::NOTHING;
        let mut budget = 2;
        let footer_h = 18.0;
        egui::ScrollArea::vertical().id_salt("form-pages-scroll").auto_shrink(false).max_height((ui.available_height() - footer_h).max(60.0)).show(ui, |ui| {
            clip = ui.clip_rect();
            let w = ui.available_width();
            let thumb_w = if facing { ((w - 28.0) / 2.0).clamp(36.0, 96.0) } else { (w * 0.46).clamp(36.0, 110.0) };
            for spread in &spreads {
                let heights: Vec<f32> = spread
                    .iter()
                    .map(|&pi| {
                        let p = &self.docs[ai].doc.pages[pi];
                        thumb_w * (p.h / p.w.max(1.0)) as f32
                    })
                    .collect();
                let h = heights.iter().copied().fold(0.0, f32::max);
                let (row, _) = ui.allocate_exact_size(Vec2::new(w, h + 26.0), Sense::hover());
                let top = row.top() + 8.0;
                let on_row = spread.contains(&self.docs[ai].page);
                for (k, &pi) in spread.iter().enumerate() {
                    let x0 = if facing {
                        if self.docs[ai].doc.is_left_page(pi) {
                            row.center().x - thumb_w
                        } else {
                            row.center().x
                        }
                    } else {
                        row.center().x - thumb_w / 2.0
                    };
                    let r = Rect::from_min_size(egui::pos2(x0, top), Vec2::new(thumb_w, heights[k]));
                    rects.push((pi, r));
                    if !ui.is_rect_visible(r.expand(20.0)) {
                        continue;
                    }
                    let tex = self.form_thumb(&ctx, false, pi, &mut budget);
                    self.paint_page_thumb(ui, ai, pi, r, tex, &labels, &mut act);
                }
                let text = spread.iter().map(|&pi| labels[pi].clone()).collect::<Vec<_>>().join("–");
                ui.painter().text(egui::pos2(row.center().x, top + h + 9.0), Align2::CENTER_CENTER, text, FontId::proportional(10.5), if on_row { pal.ink } else { pal.muted });
            }
        });
        let count = if facing && n > 0 { format!("{n} Lienzo{} en {} pliego{}", if n == 1 { "" } else { "s" }, spreads.len(), if spreads.len() == 1 { "" } else { "s" }) } else { format!("{n} Lienzo{}", if n == 1 { "" } else { "s" }) };
        ui.add_space(2.0);
        ui.label(RichText::new(count).size(10.5).color(pal.muted));
        rects.retain(|(_, r)| r.intersects(clip));
        // Where each Lienzo is in the panel (the captures drag them: src/formtest.rs).
        ctx.data_mut(|d| d.insert_temp(egui::Id::unique("form-pages-rects"), rects.clone()));
        self.form_panel_drop(&ctx, ai, &rects, clip, facing, &labels, &mut act);
        if let Some(a) = act {
            self.action(a, &ctx);
        }
    }

    /// The masters as chips, to drag onto a Lienzo (or a double click to edit one), and a new one.
    fn form_master_strip(&mut self, ui: &mut egui::Ui, ai: usize, act: &mut Option<Action>) {
        let pal = self.pal;
        let ctx = ui.ctx().clone();
        let masters: Vec<String> = self.docs[ai].doc.masters.iter().map(|m| m.name.clone()).collect();
        ui.horizontal(|ui| {
            ui.label(RichText::new("Maestros").size(11.0).color(pal.muted)).tip("Arrastra un maestro sobre un Lienzo para aplicarlo; doble clic lo edita");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if crate::theme::icon_button(ui, &pal, "plus", 20.0, false, "Nuevo Lienzo maestro").clicked() {
                    *act = Some(Action::NewMaster);
                }
            });
        });
        let mut budget = 1;
        let mut chips: Vec<(Option<usize>, Rect)> = vec![];
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
            for m in std::iter::once(None).chain((0..masters.len()).map(Some)) {
                let name = m.map(|k| masters[k].clone()).unwrap_or_else(|| "Ninguno".into());
                let tw = crate::theme::text_w(ui, &name, 11.0);
                let w = (tw + if m.is_some() { 30.0 } else { 14.0 }).min(ui.available_width().max(40.0));
                let (r, resp) = ui.allocate_exact_size(Vec2::new(w, 22.0), Sense::click_and_drag());
                chips.push((m, r));
                let hot = resp.hovered() || resp.dragged();
                ui.painter().rect_filled(r, CornerRadius::same(6), if hot { pal.hover } else { pal.field });
                ui.painter().rect_stroke(r, CornerRadius::same(6), Stroke::new(1.0, pal.line), egui::StrokeKind::Inside);
                let mut x = r.left() + 7.0;
                if let Some(k) = m {
                    let icon = Rect::from_min_size(egui::pos2(r.left() + 5.0, r.top() + 3.0), Vec2::new(12.0, 16.0));
                    ui.painter().rect_filled(icon, 1.0, Color32::WHITE);
                    if let Some(t) = self.form_thumb(&ctx, true, k, &mut budget) {
                        ui.painter().image(t.id(), icon, Rect::from_min_max(Pos2::ZERO, egui::pos2(1.0, 1.0)), Color32::WHITE);
                    }
                    ui.painter().rect_stroke(icon, 1.0, Stroke::new(0.8, pal.line), egui::StrokeKind::Outside);
                    x = icon.right() + 6.0;
                }
                ui.painter().with_clip_rect(r.shrink(2.0)).text(egui::pos2(x, r.center().y), Align2::LEFT_CENTER, &name, FontId::proportional(11.0), if m.is_some() { pal.ink } else { pal.muted });
                let tip = match m {
                    Some(_) => format!("{name}\nArrástralo sobre un Lienzo para aplicarlo; doble clic lo edita"),
                    None => "Sin maestro\nArrástralo sobre un Lienzo para quitarle el suyo".to_string(),
                };
                let resp = resp.tip(tip);
                if resp.drag_started() {
                    ctx.data_mut(|d| d.insert_temp(drag_key(), Some(Dragging::Master(m))));
                }
                if let Some(k) = m {
                    if resp.double_clicked() {
                        let t = &mut self.docs[ai];
                        t.masters_view = true;
                        t.page = k;
                        t.sel.clear();
                        t.need_fit = true;
                        t.touch();
                    }
                }
                resp.context_menu(|ui| {
                    if let Some(k) = m {
                        if ui.button("Editar este maestro").clicked() {
                            let t = &mut self.docs[ai];
                            t.masters_view = true;
                            t.page = k;
                            t.sel.clear();
                            t.need_fit = true;
                            t.touch();
                            ui.close();
                        }
                    }
                    if ui.button("Aplicar al Lienzo actual").clicked() {
                        *act = Some(Action::ApplyMaster(m));
                        ui.close();
                    }
                    if ui.button("Aplicar a todos los Lienzos").clicked() {
                        *act = Some(Action::ApplyMasterAll(m));
                        ui.close();
                    }
                });
            }
        });
        ctx.data_mut(|d| d.insert_temp(egui::Id::unique("form-master-chips"), chips));
    }

    /// One Lienzo's thumbnail in the panel: its picture, the current one ringed, its master's
    /// letter (struck through when its items are hidden), a mark where a section starts; a click
    /// goes to it, a drag moves it, its menu has what a Lienzo can do.
    #[allow(clippy::too_many_arguments)]
    fn paint_page_thumb(&mut self, ui: &mut egui::Ui, ai: usize, pi: usize, r: Rect, tex: Option<egui::TextureHandle>, labels: &[String], act: &mut Option<Action>) {
        let pal = self.pal;
        let ctx = ui.ctx().clone();
        let resp = ui.interact(r, ui.scope_id().with(("form-page", pi)), Sense::click_and_drag());
        let p = ui.painter();
        p.rect_filled(r, 0.0, Color32::WHITE);
        if let Some(t) = &tex {
            p.image(t.id(), r, Rect::from_min_max(Pos2::ZERO, egui::pos2(1.0, 1.0)), Color32::WHITE);
        }
        let tab = &self.docs[ai];
        let on = tab.page == pi;
        p.rect_stroke(r, 0.0, Stroke::new(if on { 2.0 } else { 1.0 }, if on { pal.accent } else if resp.hovered() { pal.muted } else { pal.line }), egui::StrokeKind::Outside);
        let pg = &tab.doc.pages[pi];
        let master = pg.master.and_then(|m| tab.doc.masters.get(m)).map(|m| m.name.clone());
        let left = tab.doc.is_left_page(pi);
        // The master's letter at the Lienzo's outer top corner.
        if let Some(name) = &master {
            let letter: String = name.chars().next().map(|c| c.to_string()).unwrap_or_default();
            let b = if left { Rect::from_min_size(r.min + Vec2::new(2.0, 2.0), Vec2::splat(12.0)) } else { Rect::from_min_size(egui::pos2(r.right() - 14.0, r.top() + 2.0), Vec2::splat(12.0)) };
            p.rect_filled(b, CornerRadius::same(3), Color32::from_rgba_unmultiplied(0x3A, 0x3A, 0x3C, 200));
            p.text(b.center(), Align2::CENTER_CENTER, &letter, FontId::proportional(8.5), Color32::WHITE);
            if pg.hide_master {
                p.line_segment([b.left_bottom(), b.right_top()], Stroke::new(1.2, Color32::from_rgb(0xFF, 0x6B, 0x5A)));
            }
        }
        // A section starts here: a small triangle over its corner.
        if pg.section.is_some() {
            let c = egui::pos2(r.left() + 5.0, r.top() - 4.0);
            p.add(egui::Shape::convex_polygon(vec![c + Vec2::new(-4.0, -3.0), c + Vec2::new(4.0, -3.0), c + Vec2::new(0.0, 3.0)], pal.accent, Stroke::NONE));
        }
        let mut tip = format!("Lienzo {}", labels.get(pi).cloned().unwrap_or_default());
        if let Some(m) = &master {
            tip.push_str(&format!(" · {m}"));
        }
        if let Some(s) = &pg.section {
            tip.push_str(&format!("\nEmpieza una sección{}", if s.marker.trim().is_empty() { String::new() } else { format!(": «{}»", s.marker.trim()) }));
        }
        if !pg.overrides.is_empty() {
            tip.push_str(&format!("\n{} elemento{} del maestro anulado{}", pg.overrides.len(), if pg.overrides.len() == 1 { "" } else { "s" }, if pg.overrides.len() == 1 { "" } else { "s" }));
        }
        tip.push_str("\nArrástralo para moverlo");
        let resp = resp.tip(tip);
        if resp.drag_started() {
            ctx.data_mut(|d| d.insert_temp(drag_key(), Some(Dragging::Page(pi))));
        }
        if resp.clicked() {
            let t = &mut self.docs[ai];
            t.page = pi;
            t.need_fit = true;
            t.sel.clear();
        }
        let (masters, has_master, overrides, hidden) = {
            let t = &self.docs[ai];
            let pg = &t.doc.pages[pi];
            (t.doc.masters.iter().map(|m| m.name.clone()).collect::<Vec<_>>(), pg.master.is_some(), !pg.overrides.is_empty(), pg.hide_master)
        };
        resp.context_menu(|ui| {
            let mut pick = |ui: &mut egui::Ui, label: &str, a: Action, enabled: bool| {
                if ui.add_enabled(enabled, egui::Button::new(label)).clicked() {
                    self.docs[ai].page = pi;
                    *act = Some(a);
                    ui.close();
                }
            };
            pick(ui, "Insertar Lienzos…", Action::InsertPages, true);
            pick(ui, "Duplicar Lienzo", Action::DuplicatePage, true);
            pick(ui, "Eliminar Lienzo", Action::DeletePage, true);
            ui.separator();
            pick(ui, "Aplicar [Ninguno]", Action::ApplyMaster(None), has_master);
            for (mi, m) in masters.iter().enumerate() {
                pick(ui, &format!("Aplicar «{m}»"), Action::ApplyMaster(Some(mi)), true);
            }
            ui.separator();
            pick(ui, "Anular todos los elementos del maestro", Action::FormCmd(CMD_OVERRIDE), has_master && !hidden);
            pick(ui, "Quitar las anulaciones locales", Action::FormCmd(CMD_UNOVERRIDE), overrides);
            pick(ui, if hidden { "Mostrar los elementos del maestro" } else { "Ocultar los elementos del maestro" }, Action::FormCmd(CMD_HIDE_MASTER), has_master);
            ui.separator();
            pick(ui, "Numeración y sección…", Action::FormCmd(CMD_SECTION), true);
            pick(ui, "Tomar como Lienzo Maestro", Action::MasterFromPage, true);
        });
    }

    /// A Lienzo's (or master's) picture for the panel, made again after changes (at most
    /// `budget` a frame).
    fn form_thumb(&mut self, ctx: &egui::Context, master: bool, i: usize, budget: &mut u32) -> Option<egui::TextureHandle> {
        let ai = self.active;
        let tab = &self.docs[ai];
        let key = (master, i);
        if let Some((r, t)) = tab.thumbs.get(&key) {
            if *r == tab.rev || *budget == 0 {
                return Some(t.clone());
            }
        }
        if *budget == 0 {
            return None;
        }
        *budget -= 1;
        let pg = tab.doc.page_list(master).get(i)?;
        let scale = (200.0 / pg.w.max(pg.h)).min(1.0);
        let rctx = crate::render::Ctx { doc: &tab.doc, fonts: &self.fonts, layouts: &tab.layouts, outline: false, draft: true, page_number: std::cell::Cell::new(if master { None } else { Some(tab.doc.page_number(i)) }), grid: None, stitches: false };
        let pm = crate::render::render_page_image(&rctx, pg, scale, false)?;
        let img = egui::ColorImage::from_rgba_premultiplied([pm.width() as usize, pm.height() as usize], pm.data());
        let tex = ctx.load_texture(format!("thumb-{ai}-{}-{i}", if master { "m" } else { "p" }), img, egui::TextureOptions::LINEAR);
        let rev = tab.rev;
        self.docs[ai].thumbs.insert(key, (rev, tex.clone()));
        Some(tex)
    }

    /// What's dragged in the panel: where a Lienzo would go (a line between Lienzos) or which
    /// Lienzo a master would go on (ringed), and what happens when it's let go.
    #[allow(clippy::too_many_arguments)]
    fn form_panel_drop(&mut self, ctx: &egui::Context, ai: usize, rects: &[(usize, Rect)], clip: Rect, facing: bool, labels: &[String], act: &mut Option<Action>) {
        let Some(dr) = ctx.data(|d| d.get_temp::<Option<Dragging>>(drag_key())).flatten() else { return };
        let pal = self.pal;
        let pos = ctx.input(|i| i.pointer.latest_pos());
        let released = ctx.input(|i| i.pointer.any_released() || !i.pointer.any_down());
        let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("form-pages-drop")));
        let over = |p: Pos2| clip.contains(p);
        let ghost = match dr {
            Dragging::Page(from) => {
                let slot = pos.filter(|p| over(*p)).and_then(|p| {
                    let (pi, r) = rects.iter().find(|(_, r)| r.expand2(Vec2::new(8.0, 12.0)).contains(p)).copied()?;
                    let after = if facing { p.x > r.center().x } else { p.y > r.center().y };
                    Some((if after { pi + 1 } else { pi }, r, after))
                });
                if let Some((s, r, after)) = slot {
                    if s != from && s != from + 1 {
                        let line = if facing {
                            let x = if after { r.right() } else { r.left() };
                            [egui::pos2(x, r.top() - 4.0), egui::pos2(x, r.bottom() + 4.0)]
                        } else {
                            let y = if after { r.bottom() + 4.0 } else { r.top() - 5.0 };
                            [egui::pos2(r.left() - 8.0, y), egui::pos2(r.right() + 8.0, y)]
                        };
                        painter.line_segment(line, Stroke::new(2.5, pal.accent));
                    }
                }
                if released {
                    if let Some((s, _, _)) = slot.filter(|(s, _, _)| *s != from && *s != from + 1) {
                        self.edit("Mover Lienzo", |t| {
                            let at = move_page(&mut t.doc, from, s);
                            t.page = at;
                            t.need_fit = true;
                            t.thumbs.retain(|k, _| k.0);
                        });
                    }
                }
                labels.get(from).cloned().unwrap_or_default()
            }
            Dragging::Master(m) => {
                let target = pos.filter(|p| over(*p)).and_then(|p| rects.iter().find(|(_, r)| r.expand(3.0).contains(p)).copied());
                if let Some((_, r)) = target {
                    painter.rect_stroke(r.expand(2.0), CornerRadius::same(2), Stroke::new(2.5, pal.accent), egui::StrokeKind::Outside);
                }
                if released {
                    if let Some((pi, _)) = target {
                        self.docs[ai].page = pi;
                        *act = Some(Action::ApplyMaster(m));
                    }
                }
                m.and_then(|k| self.docs[ai].doc.masters.get(k)).map(|x| x.name.clone()).unwrap_or_else(|| "Ninguno".into())
            }
        };
        if released {
            ctx.data_mut(|d| d.insert_temp::<Option<Dragging>>(drag_key(), None));
        } else if let Some(p) = pos {
            // What's carried, beside the pointer.
            let g = painter.layout_no_wrap(ghost, FontId::proportional(11.0), pal.ink);
            let r = Rect::from_min_size(p + Vec2::new(14.0, 10.0), g.size() + Vec2::new(14.0, 8.0));
            painter.rect_filled(r, CornerRadius::same(6), pal.card);
            painter.rect_stroke(r, CornerRadius::same(6), Stroke::new(1.0, pal.accent), egui::StrokeKind::Inside);
            painter.galley(r.min + Vec2::new(7.0, 4.0), g, pal.ink);
            ctx.request_repaint();
        }
    }
}
