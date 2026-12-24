//! Símbolos: «Editar» and «Crear copia» in the palette, and the window where a symbol is edited.
//!
//! «Editar» opens the symbol on a Lienzo of its own, in a window: its objects drawn with the
//! app's own canvas, the tools of Draw (Selección, Pluma, formas, Texto…) in a strip beside it and
//! Estilo, Color, Capas and Transformar on the other side. «Guardar» makes the symbol what is on
//! that Lienzo and redoes every copy of it in the document, each one where it was, as one undo
//! step; «Cancelar» leaves everything as it was. «Crear copia» makes another symbol like it (with
//! objects of its own), to change without touching the first.
//!
//! The window keeps a document of its own (the symbol's objects on one Lienzo, with the
//! document's colours, styles and stories round them). While the window is drawn that document
//! stands in for the one in front, so every tool, palette and command works on it as it does on
//! any document, and is put back as soon as the window has been drawn.

use crate::app::{App, DocTab, Persona, ViewMode};
use crate::dialogs::Dialog;
use crate::menus::Action;
use crate::model::*;
use crate::theme::Tip;
use crate::tools::{Drag, Tool};
use eframe::egui::{self, RichText, Sense, Stroke, Vec2};
use kurbo::Affine;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

/// The symbol chosen in the palette: «Editar» and «Crear copia» act on it.
static PICKED: Mutex<Option<u64>> = Mutex::new(None);

pub fn picked() -> Option<u64> {
    PICKED.lock().ok().and_then(|p| *p)
}

pub fn pick(id: Option<u64>) {
    if let Ok(mut p) = PICKED.lock() {
        *p = id;
    }
}

/// Whether a symbol's window is standing in for the document in front (what can't act on it,
/// such as making a symbol of a symbol's objects, is dimmed).
static EDITING: AtomicBool = AtomicBool::new(false);

pub fn editing() -> bool {
    EDITING.load(Ordering::Relaxed)
}

/// The tools of the window's strip, in order.
const TOOLS: [Tool; 12] = [Tool::Move, Tool::Pen, Tool::Pencil, Tool::Rect, Tool::Ellipse, Tool::Polygon, Tool::Star, Tool::Line, Tool::ArtText, Tool::Eyedropper, Tool::Hand, Tool::Zoom];

/// What the app had before the window took its place (put back when it is drawn).
struct Away {
    persona: Persona,
    rulers: bool,
    mode: ViewMode,
    rect: egui::Rect,
}

/// The window's state.
pub struct SymbolEdit {
    pub sid: u64,
    pub name: String,
    /// The symbol's own document: its objects on one Lienzo.
    pub(crate) tab: DocTab,
    /// How far the symbol's box sits from the Lienzo's corner.
    pub(crate) margin: f64,
    /// The card beside the Lienzo: 0 Estilo, 1 Color, 2 Capas, 3 Transformar.
    side: u8,
    /// The tool Draw had, given back when the window closes.
    was_tool: Tool,
    away: Option<Away>,
    shown: u32,
}

// ---------------------------------------------------------------------------------------------
// What changes the document (without the app, so the self test checks it)

/// A name for a copy of a symbol: «Nombre copia», «Nombre copia 2»…
fn copy_name(doc: &Document, base: &str) -> String {
    let first = format!("{base} copia");
    if !doc.symbols.iter().any(|s| s.name == first) {
        return first;
    }
    (2..).map(|n| format!("{base} copia {n}")).find(|c| !doc.symbols.iter().any(|s| &s.name == c)).unwrap_or(first)
}

/// Another symbol like `sid`, with objects (and texts) of its own. Its id.
pub fn duplicate(doc: &mut Document, sid: u64) -> Option<u64> {
    let sym = doc.symbols.iter().find(|s| s.id == sid)?.clone();
    let name = copy_name(doc, &sym.name);
    let mut next = doc.next_id + 1;
    let mut nodes = sym.nodes.clone();
    for n in &mut nodes {
        n.reassign_ids(&mut next);
    }
    doc.next_id = next;
    // Each text its own story, so changing one symbol's words leaves the other's.
    for n in &mut nodes {
        n.walk_mut(&mut |c| {
            if let Kind::Text(t) = &mut c.kind {
                if let Some(s) = doc.story(t.story).cloned() {
                    let nsid = doc.new_id();
                    doc.stories.push(Story { id: nsid, paras: s.paras, frames: vec![c.id], notes: s.notes });
                    t.story = nsid;
                }
            }
        });
    }
    let id = doc.new_id();
    doc.symbols.push(Symbol { id, name, nodes, w: sym.w, h: sym.h });
    Some(id)
}

/// The document a symbol is edited in: `doc` with one Lienzo holding the symbol's objects (room
/// all round them) in place of its pages. Returns it with the margin round the symbol's box.
pub fn edit_document(doc: &Document, sid: u64) -> Option<(Document, f64)> {
    let sym = doc.symbols.iter().find(|s| s.id == sid)?;
    let mut d = doc.clone();
    d.kind = DocKind::Vector;
    d.facing = false;
    d.masters.clear();
    d.tocs.clear();
    d.auto_frame = None;
    d.font = None;
    d.deck = None;
    d.bleed = 0.0;
    d.start_number = 1;
    d.look = GuideLook::default();
    let m = (sym.w.max(sym.h) * 0.3).clamp(24.0, 200.0);
    let pid = d.new_id();
    let mut page = Page::new(pid, "Símbolo", sym.w + 2.0 * m, sym.h + 2.0 * m);
    page.margins = [0.0; 4];
    let lid = d.new_id();
    let mut layer = Node::new(lid, "Capa 1", Kind::Group);
    for n in &sym.nodes {
        let mut c = n.clone();
        c.transform_by(Affine::translate((m, m)));
        layer.children.push(c);
    }
    page.layers.push(layer);
    d.pages = vec![page];
    Some((d, m))
}

/// «Guardar»: symbol `sid` made of what is on `edited`'s Lienzo (`margin`: where its box was
/// there), under `name`, and every copy of it redone — each keeps its place and its size, and
/// what was not changed stays where it was. Returns how many copies there are, or why the
/// symbol can't be saved.
pub fn apply_edit(doc: &mut Document, sid: u64, edited: &Document, margin: f64, name: &str) -> Result<usize, &'static str> {
    let page = edited.pages.first().ok_or("no hay Lienzo")?;
    let mut nodes: Vec<Node> = vec![];
    for l in page.layers.iter().filter(|l| l.visible) {
        nodes.extend(l.children.iter().cloned());
    }
    if nodes.is_empty() {
        return Err("Un símbolo necesita al menos un objeto.");
    }
    let bb = nodes.iter().filter_map(|n| n.box_page_bounds()).reduce(|a, b| a.union(b)).ok_or("Los objetos no tienen tamaño.")?;
    if bb.width() <= 0.0 && bb.height() <= 0.0 {
        return Err("Los objetos no tienen tamaño.");
    }
    if !doc.symbols.iter().any(|s| s.id == sid) {
        return Err("El símbolo ya no está en el documento.");
    }
    // The texts' stories (kept in the document, not in the symbol's objects).
    let mut story_ids = vec![];
    for n in &nodes {
        n.walk(&mut |c| {
            if let Kind::Text(t) = &c.kind {
                story_ids.push(t.story);
            }
        });
    }
    for id in story_ids {
        if let Some(s) = edited.story(id) {
            match doc.stories.iter().position(|x| x.id == id) {
                Some(i) => doc.stories[i] = s.clone(),
                None => doc.stories.push(s.clone()),
            }
        }
    }
    // What the objects were made with, if it was made while editing.
    doc.swatches = edited.swatches.clone();
    doc.styles = edited.styles.clone();
    doc.library = edited.library.clone();
    doc.para_styles = edited.para_styles.clone();
    doc.char_styles = edited.char_styles.clone();
    doc.next_id = doc.next_id.max(edited.next_id);
    // The symbol's box starts at its objects' corner (0, 0).
    let shift = Affine::translate(-bb.origin().to_vec2());
    for n in &mut nodes {
        n.transform_by(shift);
    }
    let sym = doc.symbols.iter_mut().find(|s| s.id == sid).ok_or("El símbolo ya no está en el documento.")?;
    sym.nodes = nodes;
    sym.w = bb.width().max(1e-3);
    sym.h = bb.height().max(1e-3);
    if !name.trim().is_empty() {
        sym.name = name.trim().to_string();
    }
    // The corner of the new box, in the old box's units: the copies move by as much, so every
    // object that was not changed stays where it was on the Lienzo.
    let by = kurbo::Vec2::new(bb.x0 - margin, bb.y0 - margin);
    let copies = crate::styles::refresh_instances_by(doc, sid, by);
    crate::ops::tidy_stories(doc);
    Ok(copies)
}

// ---------------------------------------------------------------------------------------------
// The palette's commands

impl App {
    /// «Ventana» ▸ a palette, «Objeto» ▸ «Panel Símbolos»: the palette opens beside the options (or
    /// is brought into view where it is kept); Capas, Lienzos and Estilos are the right bar's tabs.
    pub fn show_tab(&mut self, panel: u8) {
        use crate::studio::*;
        match panel {
            P_LAYERS => {
                self.settings.left_open = true;
                self.left_tab = 0;
            }
            P_PAGES => {
                self.settings.left_open = true;
                self.left_tab = 1;
            }
            P_STYLES if !crate::sidebar::palettes(self.persona).contains(&P_STYLES) => {
                if !self.editing_picture() {
                    self.settings.left_open = true;
                    self.left_tab = 2;
                }
            }
            _ => self.open_palette(panel),
        }
    }

    /// «Crear copia»: another symbol like `sid`, to change without touching it.
    pub fn duplicate_symbol(&mut self, sid: u64, now: f64) {
        if self.tab().is_none_or(|t| !t.doc.symbols.iter().any(|s| s.id == sid)) {
            return;
        }
        let mut made = None;
        self.edit("Crear copia del símbolo", |t| made = duplicate(&mut t.doc, sid));
        if let Some(id) = made {
            pick(Some(id));
            let name = self.tab().and_then(|t| t.doc.symbols.iter().find(|s| s.id == id).map(|s| s.name.clone())).unwrap_or_default();
            self.notify(format!("Símbolo «{name}» creado: es una copia aparte, que se cambia sin tocar el original."), now);
        }
    }

    /// «Editar»: the symbol in its window.
    pub fn edit_symbol(&mut self, sid: u64, now: f64) {
        if self.dialog.is_some() {
            return;
        }
        let Some((doc, margin)) = self.tab().and_then(|t| edit_document(&t.doc, sid)) else { return };
        let name = self.tab().and_then(|t| t.doc.symbols.iter().find(|s| s.id == sid).map(|s| s.name.clone())).unwrap_or_default();
        let mut tab = DocTab::new(doc, None);
        tab.page = 0;
        pick(Some(sid));
        let ed = SymbolEdit { sid, name, tab, margin, side: 0, was_tool: self.tools[Persona::Vector.idx()], away: None, shown: 0 };
        self.dialog = Some(Dialog::Symbol(Box::new(ed)));
        let _ = now;
    }

    // -----------------------------------------------------------------------------------------
    // The window

    /// Puts the symbol's document in the place of the one in front.
    fn symbol_enter(&mut self, ed: &mut SymbolEdit) {
        let ai = self.active;
        if ai >= self.docs.len() || ed.away.is_some() {
            return;
        }
        std::mem::swap(&mut self.docs[ai], &mut ed.tab);
        EDITING.store(true, Ordering::Relaxed);
        ed.away = Some(Away { persona: self.persona, rulers: self.settings.rulers, mode: self.view_mode, rect: self.canvas_rect });
        self.persona = Persona::Vector;
        self.settings.rulers = false;
        self.view_mode = ViewMode::Vector;
        if ed.shown == 0 {
            self.tools[Persona::Vector.idx()] = Tool::Move;
        }
    }

    /// Gives the document in front back.
    fn symbol_leave(&mut self, ed: &mut SymbolEdit) {
        let Some(away) = ed.away.take() else { return };
        let ai = self.active;
        if ai < self.docs.len() {
            std::mem::swap(&mut self.docs[ai], &mut ed.tab);
        }
        EDITING.store(false, Ordering::Relaxed);
        self.persona = away.persona;
        self.settings.rulers = away.rulers;
        self.view_mode = away.mode;
        self.canvas_rect = away.rect;
    }

    /// The window, one frame of it; true when it should close.
    pub(crate) fn symbol_window(&mut self, ctx: &egui::Context, ed: &mut SymbolEdit) -> bool {
        let pal = self.pal;
        let now = ctx.input(|i| i.time);
        let screen = ctx.content_rect();
        let w = (screen.width() - 60.0).clamp(640.0, 1010.0);
        let body_h = (screen.height() - 190.0).clamp(300.0, 560.0);
        let (mut close, mut save) = (false, false);
        let frame = egui::Frame::popup(&ctx.global_style()).inner_margin(egui::Margin::same(16)).corner_radius(14);
        self.symbol_enter(ed);
        crate::movewin::show(ctx, egui::Id::unique("yadesign-symbol-edit"), "symbol", frame, |ui| {
            ui.set_width(w);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Editar símbolo").font(crate::theme::semibold(16.0)).color(pal.ink));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add(egui::TextEdit::singleline(&mut ed.name).desired_width(220.0)).tip("El nombre del símbolo en la paleta");
                    ui.label(RichText::new("Nombre").size(12.0).color(pal.muted));
                });
            });
            ui.add_space(8.0);
            let side_w = crate::sidebar::CARD_W - 12.0;
            let tools_w = 34.0;
            let canvas_w = w - tools_w - side_w - 20.0;
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                // The tools.
                ui.vertical(|ui| {
                    ui.set_width(tools_w);
                    ui.spacing_mut().item_spacing.y = 2.0;
                    let now_tool = self.tool();
                    for t in TOOLS {
                        let info = crate::tools::info(t);
                        if crate::theme::icon_button(ui, &pal, info.icon, 32.0, now_tool == t, info.name).clicked() {
                            self.set_tool(t);
                        }
                    }
                });
                // Its Lienzo, drawn by the app's own canvas.
                let (rect, _) = ui.allocate_exact_size(Vec2::new(canvas_w, body_h), Sense::hover());
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect));
                child.set_clip_rect(rect.intersect(ui.clip_rect()));
                self.canvas(&mut child);
                ui.painter().rect_stroke(rect, 8.0, Stroke::new(1.0, pal.line), egui::StrokeKind::Inside);
                // Estilo, Color, Capas and Transformar.
                ui.vertical(|ui| {
                    ui.set_width(side_w);
                    crate::theme::segmented(ui, &pal, &mut ed.side, &[(0u8, "Estilo"), (1u8, "Color"), (2u8, "Capas"), (3u8, "Transformar")], side_w);
                    ui.add_space(6.0);
                    egui::ScrollArea::vertical().id_salt("symbol-edit-side").max_height(body_h - 34.0).auto_shrink([false, false]).show(ui, |ui| {
                        ui.set_width(side_w - 12.0);
                        ui.spacing_mut().item_spacing = Vec2::new(6.0, 5.0);
                        use crate::studio::*;
                        self.panel(ui, [P_STYLE, P_COLOR, P_LAYERS, P_TRANSFORM][ed.side as usize % 4]);
                    });
                });
            });
            // A colour field clicked in Estilo: the Color card shows, as the Color palette would.
            if crate::colorui::take_open_request(ui.ctx()) {
                ed.side = 1;
            }
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                let (can_undo, can_redo) = self.tab().map(|t| (!t.undo.is_empty(), !t.redo.is_empty())).unwrap_or((false, false));
                ui.add_enabled_ui(can_undo, |ui| {
                    if crate::theme::icon_button(ui, &pal, "undo-2", 26.0, false, "Deshacer").clicked() {
                        self.action(Action::Undo, ui.ctx());
                    }
                });
                ui.add_enabled_ui(can_redo, |ui| {
                    if crate::theme::icon_button(ui, &pal, "redo-2", 26.0, false, "Rehacer").clicked() {
                        self.action(Action::Redo, ui.ctx());
                    }
                });
                ui.add_space(8.0);
                if crate::theme::icon_button(ui, &pal, "minus", 26.0, false, "Alejar").clicked() {
                    if let Some(t) = self.tab_mut() {
                        crate::canvas::set_zoom_center(t, t.zoom / 1.25);
                    }
                }
                if crate::theme::icon_button(ui, &pal, "plus", 26.0, false, "Acercar").clicked() {
                    if let Some(t) = self.tab_mut() {
                        crate::canvas::set_zoom_center(t, t.zoom * 1.25);
                    }
                }
                if crate::theme::icon_button(ui, &pal, "maximize", 26.0, false, "Ajustar el símbolo a la ventana").clicked() {
                    if let Some(t) = self.tab_mut() {
                        t.need_fit = true;
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if crate::dialogs_ui::primary_tip(ui, &pal, "Guardar", "Guarda los cambios: el símbolo y todas sus copias en el documento cambian.") {
                        save = true;
                    }
                    if crate::dialogs_ui::secondary(ui, "Cancelar") {
                        close = true;
                    }
                });
            });
            crate::theme::note_overflow("Ventana «Editar símbolo»", ui.min_rect().width() - w);
            if self.symbol_keys(ui.ctx()) {
                close = true;
            }
        });
        self.symbol_leave(ed);
        ed.shown += 1;
        // Whatever a command in the window asked the app for (another window, a file) was meant
        // for the document in front: it is let go.
        if self.dialog.is_some() {
            self.dialog = None;
        }
        self.file_ask = None;
        if save {
            let changed = !ed.tab.undo.is_empty() || ed.name != self.tab().and_then(|t| t.doc.symbols.iter().find(|s| s.id == ed.sid).map(|s| s.name.clone())).unwrap_or_default();
            if !changed {
                close = true;
            } else {
                match self.symbol_save(ed, now) {
                    Ok(()) => close = true,
                    Err(msg) => self.notify(msg, now),
                }
            }
        }
        if close {
            self.tools[Persona::Vector.idx()] = ed.was_tool;
            self.drag = Drag::None;
            self.hover_id = None;
            self.node_sel = None;
            self.node_more.clear();
        }
        ctx.request_repaint();
        close
    }

    /// «Guardar»: the symbol and its copies, one undo step.
    pub(crate) fn symbol_save(&mut self, ed: &SymbolEdit, now: f64) -> Result<(), &'static str> {
        let Some(tab) = self.tab() else { return Err("No hay documento.") };
        // Tried on a copy first: when the symbol can't be saved the document isn't touched.
        let mut probe = tab.doc.clone();
        apply_edit(&mut probe, ed.sid, &ed.tab.doc, ed.margin, &ed.name)?;
        let mut copies = 0;
        self.edit("Editar símbolo", |t| copies = apply_edit(&mut t.doc, ed.sid, &ed.tab.doc, ed.margin, &ed.name).unwrap_or(0));
        let name = ed.name.trim();
        let msg = match copies {
            0 => format!("Símbolo «{name}» guardado."),
            1 => format!("Símbolo «{name}» guardado: su copia en el documento ha cambiado."),
            n => format!("Símbolo «{name}» guardado: sus {n} copias en el documento han cambiado."),
        };
        self.notify(msg, now);
        Ok(())
    }

    /// The keys the window answers (the shortcuts of the whole app are not for it: it works on a
    /// document of its own). Returns true when Esc asks to leave and nothing was changed.
    fn symbol_keys(&mut self, ctx: &egui::Context) -> bool {
        use egui::{Key, Modifiers};
        if self.text_keys(ctx) || ctx.egui_wants_keyboard_input() {
            return false;
        }
        let typing = self.tab().is_some_and(|t| t.text.is_some());
        let shortcut = |ctx: &egui::Context, m: Modifiers, k: Key| ctx.input_mut(|i| i.consume_key(m, k));
        if shortcut(ctx, Modifiers::COMMAND | Modifiers::SHIFT, Key::Z) || shortcut(ctx, Modifiers::COMMAND, Key::Y) {
            self.action(Action::Redo, ctx);
            return false;
        }
        if shortcut(ctx, Modifiers::COMMAND, Key::Z) {
            self.action(Action::Undo, ctx);
            return false;
        }
        if shortcut(ctx, Modifiers::COMMAND | Modifiers::SHIFT, Key::G) {
            self.action(Action::Ungroup, ctx);
            return false;
        }
        for (k, a) in [(Key::G, Action::Group), (Key::A, Action::SelectAll), (Key::D, Action::Duplicate)] {
            if shortcut(ctx, Modifiers::COMMAND, k) {
                self.action(a, ctx);
                return false;
            }
        }
        // Copy, cut and paste come as events of their own.
        let clip: Option<Action> = ctx.input(|i| {
            i.events.iter().find_map(|e| match e {
                egui::Event::Copy => Some(Action::Copy),
                egui::Event::Cut => Some(Action::Cut),
                egui::Event::Paste(_) => Some(Action::Paste),
                _ => None,
            })
        });
        if let (Some(a), false) = (clip, typing) {
            self.action(a, ctx);
            return false;
        }
        let keys: Vec<Key> = ctx.input(|i| i.events.iter().filter_map(|e| if let egui::Event::Key { key, pressed: true, modifiers, .. } = e { (!modifiers.command && !modifiers.ctrl).then_some(*key) } else { None }).collect());
        let shift = ctx.input(|i| i.modifiers.shift);
        let mut leave = false;
        for key in keys {
            match key {
                Key::Escape => {
                    if self.tool() == Tool::Node {
                        self.node_sel = None;
                        self.node_more.clear();
                        self.set_tool(Tool::Move);
                    } else if self.tab().is_some_and(|t| t.pen.is_some()) {
                        self.finish_pen();
                    } else if self.tab().is_some_and(|t| !t.sel.is_empty()) {
                        if let Some(t) = self.tab_mut() {
                            t.sel.clear();
                        }
                    } else {
                        leave = self.tab().is_some_and(|t| t.undo.is_empty());
                    }
                }
                Key::Enter => {
                    let drawing = self.tool() == Tool::Pen && self.tab().is_some_and(|t| t.pen.is_some());
                    self.finish_pen();
                    if drawing && self.tab().is_some_and(|t| !t.sel.is_empty()) {
                        self.set_tool(Tool::Move);
                    }
                }
                Key::Backspace | Key::Delete => {
                    if let (Tool::Node, Some(_)) = (self.tool(), self.node_sel) {
                        let mut chosen = self.chosen_keys();
                        chosen.sort();
                        chosen.reverse();
                        self.edit("Eliminar nodo", |t| {
                            for (id, si, ni) in chosen {
                                if let Some(Node { kind: Kind::Shape(ShapeData { geom: Geom::Path(p), .. }), .. }) = t.doc.get_mut(id) {
                                    if let Some(s) = p.subs.get_mut(si) {
                                        crate::pennodes::delete_node(s, ni);
                                    }
                                }
                            }
                        });
                        self.node_sel = None;
                        self.node_more.clear();
                    } else {
                        self.action(Action::Delete, ctx);
                    }
                }
                Key::ArrowLeft | Key::ArrowRight | Key::ArrowUp | Key::ArrowDown => {
                    let step = if shift { 10.0 } else { 1.0 };
                    let d = match key {
                        Key::ArrowLeft => (-step, 0.0),
                        Key::ArrowRight => (step, 0.0),
                        Key::ArrowUp => (0.0, -step),
                        _ => (0.0, step),
                    };
                    if !self.nudge_nodes(d.0, d.1) {
                        self.nudge(d.0, d.1);
                    }
                }
                _ => {}
            }
        }
        leave
    }
}

// ---------------------------------------------------------------------------------------------
// Checks

/// The self test's checks of «Editar» and «Crear copia».
pub fn selftest_checks(fonts: &crate::text::FontDb) -> Vec<(String, bool)> {
    let mut out: Vec<(String, bool)> = vec![];
    let mut ck = |name: &str, ok: bool| out.push((name.to_string(), ok));
    let mut doc = crate::sample::new_document(&crate::sample::NewDoc {
        title: "Símbolos".into(),
        kind: DocKind::Vector,
        w: 400.0,
        h: 300.0,
        pages: 1,
        facing: false,
        margins: 0.0,
        columns: 1,
        gutter: 0.0,
        bleed: 0.0,
        dpi: 72.0,
        unit: Unit::Pt,
        color: ColorMode::Rgb,
        profile: None,
        transparent: false,
    });
    let red = Rgba { r: 1.0, g: 0.0, b: 0.0, a: 1.0 };
    let blue = Rgba { r: 0.0, g: 0.0, b: 1.0, a: 1.0 };
    let rect = |doc: &mut Document, w: f64, h: f64, at: (f64, f64), c: Rgba| crate::sample::shape_node(doc, "Rect", Geom::Rect { w, h, r: 0.0, rc: None, ck: None }, at.0, at.1, Paint::Solid(c), StrokeStyle::default());
    // A symbol of two rectangles (a 40 × 20 box at the origin) and two copies of it.
    let a = rect(&mut doc, 40.0, 20.0, (0.0, 0.0), red);
    let b = rect(&mut doc, 10.0, 10.0, (30.0, 10.0), blue);
    let sid = doc.new_id();
    doc.symbols.push(Symbol { id: sid, name: "Mi símbolo".into(), nodes: vec![a, b], w: 40.0, h: 20.0 });
    let sym = doc.symbols[0].clone();
    for at in [(100.0, 100.0), (200.0, 150.0)] {
        let inst = crate::styles::make_instance(&mut doc, &sym, Affine::translate(at));
        doc.pages[0].layers[0].children.push(inst);
    }
    let instances = |doc: &Document| {
        let mut v = vec![];
        for l in &doc.pages[0].layers {
            l.walk(&mut |n| {
                if n.symbol.is_some_and(|s| s.id == sid) {
                    v.push(n.clone());
                }
            });
        }
        v
    };
    ck("símbolo con dos copias en el documento", instances(&doc).len() == 2);

    // «Editar»: the symbol on a Lienzo of its own, with room round its box.
    let before = doc.clone();
    let edited = edit_document(&doc, sid);
    ck("Editar: el símbolo en un Lienzo propio, con sus objetos y un margen", edited.as_ref().is_some_and(|(d, m)| d.pages.len() == 1 && d.pages[0].layers[0].children.len() == 2 && *m >= 24.0 && d.pages[0].w > 40.0 && d.kind == DocKind::Vector));
    let Some((mut ed_doc, margin)) = edited else { return out };
    let first = ed_doc.pages[0].layers[0].children[0].id;
    // Recoloured and one object moved far to the left (outside the box) while editing.
    if let Some(Node { kind: Kind::Shape(s), .. }) = ed_doc.get_mut(first) {
        s.fill = Paint::Solid(Rgba { r: 0.0, g: 1.0, b: 0.0, a: 1.0 });
    }
    let second = ed_doc.pages[0].layers[0].children[1].id;
    if let Some(n) = ed_doc.get_mut(second) {
        n.transform_by(Affine::translate((-50.0, 0.0)));
    }
    // Cancelar: nothing of it reaches the document.
    ck("Cancelar: lo hecho en la ventana no cambia el documento", doc == before);
    // Guardar.
    let copies = apply_edit(&mut doc, sid, &ed_doc, margin, "Mi símbolo (editado)");
    ck("Guardar: las 2 copias se rehacen", copies == Ok(2));
    let green = |n: &Node| matches!(&n.kind, Kind::Shape(s) if matches!(&s.fill, Paint::Solid(c) if c.g > 0.9 && c.r < 0.1));
    let blue_one = |n: &Node| matches!(&n.kind, Kind::Shape(s) if matches!(&s.fill, Paint::Solid(c) if c.b > 0.9 && c.r < 0.1));
    let all_green = instances(&doc).iter().all(|i| i.children.iter().any(green));
    ck("Guardar: todas las copias llevan el cambio de color", all_green);
    ck(
        "Guardar: el símbolo tiene su nombre nuevo y sus objetos desde (0, 0), 60 de ancho",
        doc.symbols[0].name == "Mi símbolo (editado)" && doc.symbols[0].nodes.iter().filter_map(|n| n.box_page_bounds()).reduce(|a, b| a.union(b)).is_some_and(|b| b.x0.abs() < 1e-6 && b.y0.abs() < 1e-6 && (b.width() - 60.0).abs() < 1e-6 && (doc.symbols[0].w - 60.0).abs() < 1e-6),
    );
    // What was not moved stays where it was on the page: the first rectangle's left edge was at
    // x = 100 in the first copy (and 200 in the second); the one moved 50 to the left is at 80
    // (and 180).
    let edge = |pred: &dyn Fn(&Node) -> bool| -> Vec<f64> { instances(&doc).iter().filter_map(|i| i.children.iter().find(|c| pred(c)).and_then(|c| c.box_page_bounds()).map(|b| b.x0)).collect() };
    let (xs, bs) = (edge(&green), edge(&blue_one));
    ck("Guardar: lo que no se movió sigue donde estaba en cada copia", xs.len() == 2 && (xs[0] - 100.0).abs() < 1e-6 && (xs[1] - 200.0).abs() < 1e-6);
    ck("Guardar: lo que se movió está donde se dejó en cada copia", bs.len() == 2 && (bs[0] - 80.0).abs() < 1e-6 && (bs[1] - 180.0).abs() < 1e-6);
    ck("Guardar: cada copia sigue enlazada al símbolo, con su nueva posición", instances(&doc).iter().all(|i| i.symbol.is_some_and(|l| (l.xf.a().translation().y - i.children.iter().filter_map(|c| c.box_page_bounds()).fold(f64::MAX, |m, b| m.min(b.y0))).abs() < 1e-6)));
    // A symbol with nothing in it can't be saved.
    let mut empty = ed_doc.clone();
    empty.pages[0].layers[0].children.clear();
    ck("Guardar: un símbolo vacío no se guarda", apply_edit(&mut doc, sid, &empty, margin, "x").is_err());

    // «Crear copia»: another symbol, its own objects, a name that isn't taken.
    let n0 = doc.symbols.len();
    let c1 = duplicate(&mut doc, sid);
    let c2 = duplicate(&mut doc, sid);
    ck("Crear copia: dos símbolos más, con nombres distintos", doc.symbols.len() == n0 + 2 && c1.is_some() && c2.is_some() && doc.symbols[n0].name != doc.symbols[n0 + 1].name && doc.symbols[n0].name.ends_with("copia"));
    let ids: std::collections::HashSet<u64> = doc.symbols.iter().flat_map(|s| s.nodes.iter().map(|n| n.id)).collect();
    ck("Crear copia: sus objetos tienen números propios", ids.len() == doc.symbols.iter().map(|s| s.nodes.len()).sum::<usize>());
    // Editing the copy leaves the first alone.
    if let Some(cid) = c1 {
        if let Some((mut d2, m2)) = edit_document(&doc, cid) {
            let f = d2.pages[0].layers[0].children[0].id;
            if let Some(Node { kind: Kind::Shape(s), .. }) = d2.get_mut(f) {
                s.fill = Paint::Solid(red);
            }
            let _ = apply_edit(&mut doc, cid, &d2, m2, "");
        }
        ck("Crear copia: cambiar la copia no cambia el original ni sus copias", instances(&doc).iter().all(|i| i.children.iter().any(green)));
    }
    // A text in a symbol keeps its story while the document is tidied.
    let (frame, _) = crate::sample::text_node(&mut doc, "Texto", 0.0, 0.0, 60.0, 20.0, vec![Para::new("Hola", "[Párrafo básico]", CharFmt::default(), ParaFmt::default())], 1);
    let tid = frame.id;
    let ssid = match &frame.kind {
        Kind::Text(t) => t.story,
        _ => 0,
    };
    let sym2 = doc.new_id();
    doc.symbols.push(Symbol { id: sym2, name: "Con texto".into(), nodes: vec![frame], w: 60.0, h: 20.0 });
    crate::ops::tidy_stories(&mut doc);
    ck("un texto dentro de un símbolo no pierde su historia al ordenar el documento", doc.story(ssid).is_some_and(|s| s.frames.contains(&tid)));
    let _ = fonts;
    out
}
