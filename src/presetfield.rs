//! Lists that open from a chevron inside a field's box (asked for on 2026-12-23; the chevron in
//! the same box, as the font's style list has it, on 2026-12-24).
//!
//! - The font's family: the field keeps typing and searching, and the chevron at the right of its
//!   box opens the list of every family installed (the list itself is `font_picker`'s,
//!   src/studio2.rs).
//! - The font's style, and every other list of the app: a pop-up button with a single chevron
//!   down inside its box (src/theme.rs, `combo_icon`).
//! - Numbers: Tamaño, Interletraje, Espaciado, Interlineado and Línea base keep their field to type
//!   in, drag or step, and the chevron at the right of the same box opens the values in common
//!   use. Lengths in points show in the document's text unit when it isn't points, as the fields
//!   do.
//!
//! The Carácter and Párrafo fields (src/textpanels.rs) are the same ones the Estilo palette, the
//! Texto tool's options, the style windows and the text cards of Chart and Graph show, so all of
//! them get the chevrons. `YADESIGN_LISTA=<field>` opens that list for a capture (`presets_step`).

use crate::app::App;
use crate::model::Unit;
use crate::theme::{chevron, Dir, Tip};
use eframe::egui::{self, Color32, Context, Id, Rect, Response, Sense, SetOpenCommand, Stroke, Ui, Vec2};
use std::cell::Cell;

/// The width of the chevron's part of a field's box.
pub const CHEVRON_W: f32 = 18.0;
/// The gap between a field and its chevron: none, they share one box.
pub const TIGHT: f32 = 0.0;
/// The narrowest a list of values is.
const MIN_W: f32 = 78.0;

/// Type sizes, in points: the ones the layout applications list.
pub const SIZES: [f64; 16] = [6.0, 7.0, 8.0, 9.0, 10.0, 11.0, 12.0, 14.0, 18.0, 24.0, 30.0, 36.0, 48.0, 60.0, 72.0, 96.0];
/// Manual kerning and tracking, in thousandths of an em.
pub const KERNS: [f64; 14] = [-100.0, -75.0, -50.0, -25.0, -10.0, -5.0, 0.0, 5.0, 10.0, 25.0, 50.0, 75.0, 100.0, 200.0];
/// Fixed leadings, in points (the list starts with «Auto»).
pub const LEADINGS: [f64; 14] = [6.0, 8.0, 9.0, 10.0, 11.0, 12.0, 14.0, 18.0, 24.0, 30.0, 36.0, 48.0, 60.0, 72.0];
/// Automatic leadings, in percent of the type size (offered while the field is in %).
pub const AUTO_LEADINGS: [f64; 11] = [90.0, 100.0, 110.0, 115.0, 120.0, 125.0, 130.0, 140.0, 150.0, 175.0, 200.0];
/// Baseline shifts, in points.
pub const BASELINES: [f64; 13] = [-12.0, -9.0, -6.0, -3.0, -2.0, -1.0, 0.0, 1.0, 2.0, 3.0, 6.0, 9.0, 12.0];

/// What a choice in the leading's list stands for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LeadingPick {
    /// «Auto»: the automatic leading (the one in use if it already is).
    Auto,
    /// An automatic leading of this many percent.
    Percent(f64),
    /// A fixed leading of this many points.
    Points(f64),
}

/// One line of a list.
#[derive(Clone, Debug, PartialEq)]
pub enum Line {
    /// Its text, and whether it is the one in use now.
    Row(String, bool),
    /// A hairline between two groups of rows.
    Sep,
}

fn same(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

/// A number's text in a list: no decimals worth showing, a true minus sign.
fn plain_text(v: f64) -> String {
    egui::emath::format_with_decimals_in_range(v, 0..=2).replace('-', "−")
}

/// The decimals a length shows in `unit`, as the number fields do (src/units.rs).
fn decimals_in(unit: Unit, dpi: f64) -> usize {
    let k = unit.pts(dpi);
    let extra = if k <= 1.5 { 0 } else { k.log10().ceil() as usize };
    (2 + extra).min(6)
}

/// A length in points as the fields show it, with its unit: in `unit` (the document's text unit;
/// None: points) at `dpi` pixels to the inch.
pub fn length_text_in(pt: f64, unit: Option<Unit>, dpi: f64) -> String {
    match unit.filter(|u| *u != Unit::Pt) {
        None => format!("{} pt", plain_text(pt)),
        Some(Unit::FtIn) => crate::units::ft_in_text(pt / 72.0, decimals_in(Unit::FtIn, dpi)).replace('-', "−"),
        Some(u) => {
            let d = decimals_in(u, dpi);
            format!("{} {}", egui::emath::format_with_decimals_in_range(pt / u.pts(dpi), 0..=d).replace('-', "−"), u.short())
        }
    }
}

/// A length in points as the fields now show it (in the text unit of the scope it is drawn in).
pub fn length_text(pt: f64) -> String {
    length_text_in(pt, crate::units::scope_unit(), crate::units::dpi())
}

// ---------------------------------------------------------------------------------------------
// What the lists share with the rest of the window: a capture's request, and the Esc key.
// ---------------------------------------------------------------------------------------------

fn key_request() -> Id {
    Id::unique("presetfield-open-request")
}
fn key_open() -> Id {
    Id::unique("presetfield-open-now")
}
fn key_esc() -> Id {
    Id::unique("presetfield-esc")
}

/// Asks the list of the field called `field` to open (the captures' `YADESIGN_LISTA`).
pub fn request_open(ctx: &Context, field: &str) {
    ctx.data_mut(|d| d.insert_temp(key_request(), field.to_string()));
}

/// Whether `field`'s list was asked to open (the ask is answered).
pub fn take_request(ctx: &Context, field: &str) -> bool {
    ctx.data_mut(|d| match d.get_temp::<String>(key_request()) {
        Some(f) if f.eq_ignore_ascii_case(field) => {
            d.remove::<String>(key_request());
            true
        }
        _ => false,
    })
}

/// A list of these is open now (drawn open this frame): while it is, Esc closes it and goes no
/// further. `popup` is the pop-up's id when egui keeps its state (the window closes it).
pub fn mark_open(ctx: &Context, popup: Option<Id>) {
    ctx.data_mut(|d| {
        let mut v: Vec<Option<Id>> = d.get_temp(key_open()).unwrap_or_default();
        v.push(popup);
        d.insert_temp(key_open(), v);
    });
}

/// Called at the start of every frame, before the shortcuts read the keys (src/app.rs): Esc with
/// one of these lists open closes it and is taken away, so the shortcut for «deselect» never
/// sees it (the object whose text is being formatted stays chosen).
pub fn frame(ctx: &Context) {
    let open: Vec<Option<Id>> = ctx.data_mut(|d| d.remove_temp(key_open())).unwrap_or_default();
    let esc = !open.is_empty() && ctx.input(|i| i.key_pressed(egui::Key::Escape));
    if esc {
        ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        for id in open.into_iter().flatten() {
            egui::Popup::close_id(ctx, id);
        }
    }
    ctx.data_mut(|d| d.insert_temp(key_esc(), esc));
}

/// Whether Esc closed a list of these this frame ([`frame`] took the key).
pub fn esc_taken(ctx: &Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(key_esc())).unwrap_or(false)
}

thread_local! {
    /// Set by the checks: lists keep where their chevron and their rows are drawn.
    static RECORD: Cell<bool> = const { Cell::new(false) };
}

/// Where the chevron and the rows of the list of `field` were drawn last (for the checks that
/// click them): the chevron's rect, then each row's.
fn record(ctx: &Context, field: &str, chevron: Rect, rows: &[Rect]) {
    if RECORD.with(|r| r.get()) {
        ctx.data_mut(|d| d.insert_temp(Id::unique(("presetfield-places", field)), (chevron, rows.to_vec())));
    }
}

fn places(ctx: &Context, field: &str) -> Option<(Rect, Vec<Rect>)> {
    ctx.data(|d| d.get_temp(Id::unique(("presetfield-places", field))))
}

// ---------------------------------------------------------------------------------------------
// The chevron button.
// ---------------------------------------------------------------------------------------------

/// A field and its chevron in one box, as a pop-up button with a single chevron has (the font's
/// style list): `field` adds the field (a number field, the family's text) without a frame of its
/// own, the chevron goes at the right inside the same box, and the box is drawn round both (as a
/// field's, its edge lit while it's typed in or its list is open). `open`: whether its list is
/// open now (None: the chevron's own pop-up). Returns the field's response and the chevron's; a
/// click on the chevron is for the caller to answer.
pub fn field_and_chevron(ui: &mut Ui, tip: &str, open: Option<bool>, field: impl FnOnce(&mut Ui) -> Response) -> (Response, Response) {
    // The box goes behind both: its place is kept now, it's drawn once they're laid out.
    let behind = ui.painter().add(egui::Shape::Noop);
    let (f, c) = ui
        .scope(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            frameless(ui.visuals_mut());
            // The chevron opens its list: no ▲▼ in the field beside it (asked for on 2026-12-27).
            let f = crate::theme::without_stepper(|| field(ui));
            let c = chevron_button(ui, tip, open, f.rect.height());
            (f, c)
        })
        .inner;
    let open_now = open.unwrap_or_else(|| egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&c)));
    let rect = f.rect.union(c.rect);
    let vis = ui.visuals();
    let w = if open_now || f.has_focus() {
        vis.widgets.open
    } else if f.hovered() || c.hovered() {
        vis.widgets.hovered
    } else {
        vis.widgets.inactive
    };
    let stroke = if f.has_focus() { vis.selection.stroke } else { w.bg_stroke };
    ui.painter().set(behind, egui::epaint::RectShape::new(rect, w.corner_radius, w.weak_bg_fill, stroke, egui::StrokeKind::Inside));
    (f, c)
}

/// No frame of their own for the widgets inside a field's box (their text and value stay).
fn frameless(v: &mut egui::Visuals) {
    for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
        w.bg_fill = Color32::TRANSPARENT;
        w.weak_bg_fill = Color32::TRANSPARENT;
        w.bg_stroke = Stroke::NONE;
        w.expansion = 0.0;
    }
    v.extreme_bg_color = Color32::TRANSPARENT;
    v.text_edit_bg_color = Some(Color32::TRANSPARENT);
    v.selection.stroke = Stroke::NONE;
}

/// The chevron's part of a field's box: a chevron down, `h` points tall. `open`: whether its list
/// is open now (None: its own pop-up is asked).
pub fn chevron_button(ui: &mut Ui, tip: &str, open: Option<bool>, h: f32) -> Response {
    let size = Vec2::new(CHEVRON_W, h.max(ui.spacing().interact_size.y));
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let open = open.unwrap_or_else(|| egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&resp)));
    if ui.is_rect_visible(rect) {
        let v = ui.style().interact(&resp);
        chevron(ui.painter(), rect.center() - Vec2::new(2.0, 0.0), 8.0, Dir::Down, v.fg_stroke.color);
    }
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), tip));
    // While its list is open the help would hide the first rows.
    if open {
        resp
    } else {
        resp.tip(tip)
    }
}

/// A pop-up list with one down chevron inside its box, as the font's style has: the same as
/// [`crate::theme::combo`] (every list of the app has it).
pub fn style_combo(id: impl std::hash::Hash + std::fmt::Debug) -> egui::ComboBox<'static> {
    crate::theme::combo(id)
}

/// What the window needs to know of a pop-up button's list (what `show_ui` gave back): that Esc
/// closes it without going further, and that a capture asked for `field` opens it.
pub fn after_combo<R>(ctx: &Context, field: &str, shown: &egui::InnerResponse<Option<R>>) {
    let id = egui::Popup::default_response_id(&shown.response);
    if shown.inner.is_some() {
        mark_open(ctx, Some(id));
    } else if take_request(ctx, field) {
        egui::Popup::open_id(ctx, id);
    }
}

// ---------------------------------------------------------------------------------------------
// The lists of values.
// ---------------------------------------------------------------------------------------------

/// The list a chevron opens, under `anchor` (the field with its chevron). `command`: what the
/// chevron was asked (a click toggles it). Returns the index in `lines` of the row chosen and
/// where each row is. ↑ ↓ move, ↩ chooses, Esc closes; the one in use is marked and holds the
/// keyboard when the list opens.
pub fn list(ctx: &Context, chev: &Response, anchor: Rect, lines: &[Line], command: Option<SetOpenCommand>) -> (Option<usize>, Vec<Rect>) {
    let popup = egui::Popup::default_response_id(chev);
    let focused_key = popup.with("focused");
    let mut picked: Option<usize> = None;
    let mut rects: Vec<Rect> = vec![];
    let width = anchor.width().max(MIN_W);
    // As tall as the room above or below the field leaves (a long list scrolls).
    let screen = ctx.content_rect();
    let max_h = ((screen.bottom() - anchor.bottom()).max(anchor.top() - screen.top()) - 16.0).clamp(120.0, 700.0);
    // The row that takes the keyboard when the list opens: the one in use, else the first.
    let start = lines.iter().position(|l| matches!(l, Line::Row(_, true))).or_else(|| lines.iter().position(|l| matches!(l, Line::Row(..))));
    // Opened again: the one in use takes the keyboard again.
    if !egui::Popup::is_id_open(ctx, popup) {
        ctx.data_mut(|d| d.remove::<bool>(focused_key));
    }
    let first = !ctx.data(|d| d.get_temp::<bool>(focused_key)).unwrap_or(false);
    let focused_now = Cell::new(false);
    let shown = egui::Popup::menu(chev).open_memory(command).anchor(anchor).width(width).show(|ui| {
        ui.set_min_width(width);
        egui::ScrollArea::vertical().max_height(max_h).auto_shrink([true, true]).show(ui, |ui| {
            for (i, line) in lines.iter().enumerate() {
                match line {
                    Line::Sep => {
                        ui.separator();
                    }
                    Line::Row(text, on) => {
                        let r = ui.selectable_label(*on, text.as_str());
                        rects.push(r.rect);
                        if first && !ui.is_sizing_pass() && Some(i) == start {
                            r.request_focus();
                            r.scroll_to_me(None);
                            focused_now.set(true);
                        } else if r.gained_focus() {
                            r.scroll_to_me(None);
                        }
                        if r.clicked() {
                            picked = Some(i);
                            ui.close();
                        }
                    }
                }
            }
        });
    });
    match shown {
        Some(_) => {
            mark_open(ctx, Some(popup));
            if focused_now.get() {
                ctx.data_mut(|d| d.insert_temp(focused_key, true));
            }
        }
        None => ctx.data_mut(|d| {
            d.remove::<bool>(focused_key);
        }),
    }
    (picked, rects)
}

/// A number field with its chevron and the list of rows it opens (`rows` builds them, only when
/// the list is open): the value of the row chosen. `field_key` names the field (a capture asks
/// for it by that name).
fn with_list<T: Copy>(ui: &mut Ui, field_key: &str, tip: &str, field: impl FnOnce(&mut Ui) -> Response, rows: impl FnOnce() -> Vec<(Line, Option<T>)>) -> Option<T> {
    let (f, c) = field_and_chevron(ui, tip, None, field);
    let ctx = ui.ctx().clone();
    let was_open = egui::Popup::is_id_open(&ctx, egui::Popup::default_response_id(&c));
    let command = if take_request(&ctx, field_key) && ui.is_rect_visible(c.rect) {
        Some(SetOpenCommand::Bool(true))
    } else if c.clicked() {
        Some(SetOpenCommand::Toggle)
    } else {
        None
    };
    if !was_open && command.is_none() {
        record(&ctx, field_key, c.rect, &[]);
        return None;
    }
    let rows = rows();
    let lines: Vec<Line> = rows.iter().map(|(l, _)| l.clone()).collect();
    let (picked, rects) = list(&ctx, &c, f.rect.union(c.rect), &lines, command);
    record(&ctx, field_key, c.rect, &rects);
    // `rects` holds the rows only: the index among the lines counts the hairlines too.
    picked.and_then(|i| rows.get(i).and_then(|(_, v)| *v))
}

/// A list of lengths in points (shown in the text unit): the one in use marked.
fn points(ui: &mut Ui, field_key: &str, values: &[f64], now: f64, field: impl FnOnce(&mut Ui) -> Response) -> Option<f64> {
    with_list(ui, field_key, TIP, field, || values.iter().map(|v| (Line::Row(length_text(*v), same(*v, now)), Some(*v))).collect())
}

/// A list of plain numbers (thousandths of an em): the one in use marked.
fn plain(ui: &mut Ui, field_key: &str, values: &[f64], now: f64, field: impl FnOnce(&mut Ui) -> Response) -> Option<f64> {
    with_list(ui, field_key, TIP, field, || values.iter().map(|v| (Line::Row(plain_text(*v), same(*v, now)), Some(*v))).collect())
}

const TIP: &str = "Valores usuales";

/// Tamaño: the field `field` adds, and the chevron after it with the usual sizes (6 to 96 pt).
pub fn sizes(ui: &mut Ui, now: f64, field: impl FnOnce(&mut Ui) -> Response) -> Option<f64> {
    points(ui, "Tamaño", &SIZES, now, field)
}

/// Interletraje (the manual value): the usual values (−100 to 200).
pub fn kerns(ui: &mut Ui, now: f64, field: impl FnOnce(&mut Ui) -> Response) -> Option<f64> {
    plain(ui, "Interletraje", &KERNS, now, field)
}

/// Espaciado (the tracking, «interletreado»): the usual values (−100 to 200).
pub fn tracking(ui: &mut Ui, now: f64, field: impl FnOnce(&mut Ui) -> Response) -> Option<f64> {
    plain(ui, "Espaciado", &KERNS, now, field)
}

/// Línea base: the usual shifts (−12 to 12 pt).
pub fn baselines(ui: &mut Ui, now: f64, field: impl FnOnce(&mut Ui) -> Response) -> Option<f64> {
    points(ui, "Línea base", &BASELINES, now, field)
}

/// The rows of the leading's list: «Auto», the percentages (while the field is in %) and the
/// leadings in points. `auto`: the field is in % now; `now`: its value.
pub fn leading_rows(auto: bool, now: f64) -> Vec<(Line, Option<LeadingPick>)> {
    let mut rows = vec![(Line::Row("Auto".into(), auto), Some(LeadingPick::Auto))];
    if auto {
        rows.push((Line::Sep, None));
        for p in AUTO_LEADINGS {
            rows.push((Line::Row(format!("{} %", plain_text(p)), same(p, now)), Some(LeadingPick::Percent(p))));
        }
    }
    rows.push((Line::Sep, None));
    for p in LEADINGS {
        rows.push((Line::Row(length_text(p), !auto && same(p, now)), Some(LeadingPick::Points(p))));
    }
    rows
}

/// Interlineado: «Auto», the percentages when the field is in % and the leadings in points.
pub fn leadings(ui: &mut Ui, auto: bool, now: f64, field: impl FnOnce(&mut Ui) -> Response) -> Option<LeadingPick> {
    with_list(ui, "Interlineado", TIP, field, || leading_rows(auto, now))
}

/// The family field's chevron after `field` (the text field): returns both responses. `open`: the
/// list is open now. The list is `font_picker`'s own.
pub fn family_field(ui: &mut Ui, open: bool, field: impl FnOnce(&mut Ui) -> Response) -> (Response, Response) {
    let (f, c) = field_and_chevron(ui, "Todas las fuentes", Some(open), field);
    // Where it is and whether its list is open (for the capture that clicks it, `Fuente2`).
    ui.ctx().data_mut(|d| d.insert_temp(Id::unique("presetfield-family"), (c.rect, open)));
    (f, c)
}

// ---------------------------------------------------------------------------------------------
// Captures and checks.
// ---------------------------------------------------------------------------------------------

impl App {
    /// Every frame (src/app.rs, before the shortcuts read the keys): Esc with one of these lists
    /// open closes it and goes no further; and the captures' `YADESIGN_LISTA=<field>` (Fuente,
    /// Estilo, Tamaño, Interletraje, Espaciado, Interlineado or Línea base) opens that list at
    /// frame 200, with `YADESIGN_LISTA_UNIDAD=mm` (or any unit) putting the document's text unit
    /// in that unit first.
    pub(crate) fn presets_step(&mut self, ctx: &Context) {
        frame(ctx);
        let Ok(field) = std::env::var("YADESIGN_LISTA") else { return };
        // `Fuente2`: the family's chevron clicked (its list opens), a font chosen with ↩, the
        // chevron clicked again: the list opens once more (YADESIGN_LISTA_LOG says what it saw).
        if field == "Fuente2" {
            let (chev, open): (Rect, bool) = ctx.data(|d| d.get_temp(Id::unique("presetfield-family"))).unwrap_or((Rect::NOTHING, false));
            let button = |pressed: bool| egui::Event::PointerButton { pos: chev.center(), button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
            match self.frame_no {
                120 | 180 => self.pending_events.push(egui::Event::PointerMoved(chev.center())),
                121 | 181 => self.pending_events.push(button(true)),
                122 | 182 => self.pending_events.push(button(false)),
                150 => {
                    println!("YADESIGN_LISTA: Fuente2: abierta con el chevrón {open}");
                    self.pending_events.push(egui::Event::Key { key: egui::Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE });
                }
                170 => println!("YADESIGN_LISTA: Fuente2: cerrada tras elegir {}", !open),
                210 => println!("YADESIGN_LISTA: Fuente2: abierta otra vez {open}"),
                _ => {}
            }
            return;
        }
        match self.frame_no {
            40 => {
                if let Some(u) = std::env::var("YADESIGN_LISTA_UNIDAD").ok().and_then(|s| crate::units::unit_of(&s)) {
                    if let Some(t) = self.tab_mut() {
                        t.doc.units.text = u;
                    }
                }
            }
            200 => request_open(ctx, &field),
            _ => {}
        }
    }
}

/// One frame of a real egui without a window: `events` are what the person does, `add` draws.
struct Headless {
    ctx: Context,
    time: f64,
}

impl Headless {
    fn new() -> Headless {
        Headless { ctx: Context::default(), time: 0.0 }
    }

    fn pass(&mut self, events: Vec<egui::Event>, add: &mut dyn FnMut(&mut Ui)) -> egui::FullOutput {
        self.time += 1.0 / 60.0;
        let screen = Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(640.0, 900.0));
        let input = egui::RawInput { screen_rect: Some(screen), time: Some(self.time), events, ..Default::default() };
        let ctx = self.ctx.clone();
        let mut out = ctx.run_ui(input, |ui| {
            // As the window does, first of all.
            frame(&ctx);
            add(ui);
        });
        // No window takes the font textures: they are let go on purpose.
        out.textures_delta.clear();
        out
    }

    fn moved(&mut self, at: egui::Pos2, add: &mut dyn FnMut(&mut Ui)) {
        self.pass(vec![egui::Event::PointerMoved(at)], add);
    }

    /// A click at `at`: the pointer there, pressed, released.
    fn click(&mut self, at: egui::Pos2, add: &mut dyn FnMut(&mut Ui)) {
        let button = |pressed: bool| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
        self.moved(at, add);
        self.pass(vec![button(true)], add);
        self.pass(vec![button(false)], add);
    }

    fn key(&mut self, key: egui::Key, add: &mut dyn FnMut(&mut Ui)) {
        let event = |pressed: bool| egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: egui::Modifiers::NONE };
        self.pass(vec![event(true)], add);
        self.pass(vec![event(false)], add);
    }

    fn settle(&mut self, add: &mut dyn FnMut(&mut Ui)) {
        for _ in 0..3 {
            self.pass(vec![], add);
        }
    }
}

/// How many lines of three points — a chevron — a frame's drawing holds.
fn chevrons_in(shape: &egui::Shape) -> usize {
    match shape {
        egui::Shape::Path(p) => usize::from(p.points.len() == 3 && !p.closed),
        egui::Shape::Vec(v) => v.iter().map(chevrons_in).sum(),
        _ => 0,
    }
}

/// The checks of `--selftest`: the lists' values, the units they show in, the lists opening from
/// their chevron, choosing a row, the keyboard (↑ ↓ ↩ and Esc), the leading's «Auto» and the
/// style's single chevron.
pub fn selftest_checks() -> Vec<(String, bool)> {
    let mut out: Vec<(String, bool)> = vec![];
    // The values the person asked for, exactly.
    let sizes = SIZES == [6.0, 7.0, 8.0, 9.0, 10.0, 11.0, 12.0, 14.0, 18.0, 24.0, 30.0, 36.0, 48.0, 60.0, 72.0, 96.0];
    let kerns = KERNS == [-100.0, -75.0, -50.0, -25.0, -10.0, -5.0, 0.0, 5.0, 10.0, 25.0, 50.0, 75.0, 100.0, 200.0];
    let leads = LEADINGS == [6.0, 8.0, 9.0, 10.0, 11.0, 12.0, 14.0, 18.0, 24.0, 30.0, 36.0, 48.0, 60.0, 72.0];
    let bases = BASELINES == [-12.0, -9.0, -6.0, -3.0, -2.0, -1.0, 0.0, 1.0, 2.0, 3.0, 6.0, 9.0, 12.0];
    out.push((format!("listas de valores usuales: tamaños {sizes}, interletraje y espaciado {kerns}, interlineado {leads}, línea base {bases}"), sizes && kerns && leads && bases));

    // Lengths show in the document's text unit.
    let pt = length_text_in(12.0, None, 72.0) == "12 pt" && length_text_in(-3.0, Some(Unit::Pt), 72.0) == "−3 pt";
    let mm = length_text_in(12.0, Some(Unit::Mm), 72.0);
    let inch = length_text_in(72.0, Some(Unit::In), 72.0);
    let pica = length_text_in(6.0, Some(Unit::Pica), 72.0);
    let px = length_text_in(36.0, Some(Unit::Px), 144.0);
    check_units(&mut out, pt, &mm, &inch, &pica, &px);

    // The leading's list: «Auto» first; the percentages only while the field is in %; the
    // leading in use marked.
    {
        let fixed = leading_rows(false, 14.0);
        let auto = leading_rows(true, 120.0);
        let rows = |v: &[(Line, Option<LeadingPick>)]| v.iter().filter(|(l, _)| matches!(l, Line::Row(..))).count();
        let marked = |v: &[(Line, Option<LeadingPick>)]| v.iter().filter_map(|(l, p)| if let Line::Row(t, true) = l { Some((t.clone(), *p)) } else { None }).collect::<Vec<_>>();
        let first_auto = matches!(fixed.first(), Some((Line::Row(t, false), Some(LeadingPick::Auto))) if t == "Auto") && matches!(auto.first(), Some((Line::Row(t, true), Some(LeadingPick::Auto))) if t == "Auto");
        let counts = rows(&fixed) == 1 + LEADINGS.len() && rows(&auto) == 1 + AUTO_LEADINGS.len() + LEADINGS.len();
        let marks = marked(&fixed) == vec![("14 pt".to_string(), Some(LeadingPick::Points(14.0)))] && marked(&auto) == vec![("Auto".to_string(), Some(LeadingPick::Auto)), ("120 %".to_string(), Some(LeadingPick::Percent(120.0)))];
        out.push((format!("lista del interlineado: «Auto» primero, porcentajes solo con el campo en % y el valor en uso marcado (filas {} y {}; primero {first_auto}, marcas {marks})", rows(&fixed), rows(&auto)), first_auto && counts && marks));
    }

    let lists = lists_open_and_choose();
    out.push((format!("lista que se abre desde su chevron: elegir una fila pone el valor, también con el teclado; Esc la cierra sin elegir ni llegar a los atajos{}", lists.as_ref().err().map(|e| format!(" ({e})")).unwrap_or_default()), lists.is_ok()));
    let leading = leading_choices();
    out.push((format!("interlineado: «Auto» y los valores en puntos y en % se eligen desde su lista{}", leading.as_ref().err().map(|e| format!(" ({e})")).unwrap_or_default()), leading.is_ok()));
    let (single, picked) = style_combo_checks();
    out.push((format!("estilo de la fuente: un solo chevron (con la lista del campo y de la familia en el mismo sitio) y una fila de su lista se elige (chevrones {single}, elegida {picked})"), single == 1 && picked));
    out
}

fn check_units(out: &mut Vec<(String, bool)>, pt: bool, mm: &str, inch: &str, pica: &str, px: &str) {
    // (36 pt are half an inch: 72 pixels at 144 to the inch.)
    let ok = pt && mm == "4.233 mm" && inch == "1 in" && pica == "0.5 pc" && px == "72 px";
    out.push((format!("las listas muestran los valores en la unidad de texto del documento (12 pt: {mm}; 72 pt: {inch}; 6 pt: {pica}; 36 pt a 144 ppp: {px})"), ok));
}

/// A number field in a row, as the panels lay it: `value` shown, its chevron after it; a value
/// chosen in its list is put in the field, as the panels do.
fn sample_row(ui: &mut Ui, value: &mut f64, chosen: &mut Option<f64>, what: u8) {
    ui.horizontal(|ui| {
        ui.label("Tamaño");
        let now = *value;
        let mut typed = now;
        let drag = |ui: &mut Ui| ui.add(egui::DragValue::new(&mut typed).range(-1000.0..=1296.0));
        let picked = match what {
            0 => sizes(ui, now, drag),
            1 => kerns(ui, now, drag),
            2 => tracking(ui, now, drag),
            _ => baselines(ui, now, drag),
        };
        if let Some(x) = picked {
            *chosen = Some(x);
            *value = x;
        }
    });
}

/// One list opened from its chevron in a real egui (`what`: which; `name`: its field; `now`: the
/// value in use; `want`: the row clicked; `values`: its rows): the click on the row gives its value
/// and closes the list; opened again, ↓ and ↩ give the next one; Esc closes it without choosing
/// and what comes after it (the shortcuts) never sees the key.
fn one_list(what: u8, name: &str, now: f64, want: f64, values: &[f64]) -> Result<(), String> {
    // The field's value, the value chosen, and whether Esc reached past the lists.
    let s = std::cell::RefCell::new((now, None::<f64>, false));
    let mut add = |ui: &mut Ui| {
        let mut st = s.borrow_mut();
        let (value, chosen, esc) = &mut *st;
        *esc |= ui.input(|i| i.key_pressed(egui::Key::Escape));
        sample_row(ui, value, chosen, what);
    };
    let mut h = Headless::new();
    h.settle(&mut add);
    let open = |h: &Headless| egui::Popup::is_any_open(&h.ctx);
    let (chev, _) = places(&h.ctx, name).ok_or("sin chevrón")?;
    if open(&h) {
        return Err("abierta sin pedirlo".into());
    }
    // A click on the chevron, then on a row.
    h.click(chev.center(), &mut add);
    h.settle(&mut add);
    let (_, rows) = places(&h.ctx, name).ok_or("sin filas")?;
    if !open(&h) || rows.len() != values.len() {
        return Err(format!("abierta {}, filas {} de {}", open(&h), rows.len(), values.len()));
    }
    let i = values.iter().position(|v| same(*v, want)).ok_or("sin el valor")?;
    h.click(rows[i].center(), &mut add);
    h.settle(&mut add);
    if !s.borrow().1.is_some_and(|c| same(c, want)) || open(&h) {
        return Err(format!("clic en {want}: elegido {:?}, abierta {}", s.borrow().1, open(&h)));
    }
    // Again, by the keyboard: the one in use holds it, ↓ the next, ↩ chooses.
    s.borrow_mut().1 = None;
    h.click(chev.center(), &mut add);
    h.settle(&mut add);
    h.key(egui::Key::ArrowDown, &mut add);
    h.key(egui::Key::Enter, &mut add);
    h.settle(&mut add);
    let next = values.get(i + 1).copied().unwrap_or(want);
    if !s.borrow().1.is_some_and(|c| same(c, next)) || open(&h) {
        return Err(format!("↓ ↩: elegido {:?} (se esperaba {next}), abierta {}", s.borrow().1, open(&h)));
    }
    // Esc: closed, nothing chosen, and the key goes no further.
    s.borrow_mut().1 = None;
    h.click(chev.center(), &mut add);
    h.settle(&mut add);
    let was_open = open(&h);
    h.key(egui::Key::Escape, &mut add);
    h.settle(&mut add);
    let st = s.borrow();
    if !was_open || open(&h) || st.1.is_some() || st.2 {
        return Err(format!("Esc: abierta antes {was_open}, después {}, elegido {:?}, la tecla siguió {}", open(&h), st.1, st.2));
    }
    Ok(())
}

/// The lists opened by clicking their chevron in a real egui: a row clicked gives its value, the
/// keys ↓ and ↩ give the next one, Esc closes without choosing and the shortcuts never see it.
fn lists_open_and_choose() -> Result<(), String> {
    RECORD.with(|r| r.set(true));
    // Each of the four lists in turn: (what, the field's name, the value in use, the row to click).
    let lists: [(u8, &str, f64, f64, &[f64]); 4] = [(0, "Tamaño", 12.0, 24.0, &SIZES), (1, "Interletraje", 0.0, -25.0, &KERNS), (2, "Espaciado", 50.0, 100.0, &KERNS), (3, "Línea base", 0.0, 3.0, &BASELINES)];
    let out = lists.iter().try_for_each(|(what, name, now, want, values)| one_list(*what, name, *now, *want, values).map_err(|e| format!("{name}: {e}")));
    RECORD.with(|r| r.set(false));
    out
}

/// The leading's list in a real egui: «Auto» puts the automatic leading, a percentage (offered
/// while it is automatic) and a leading in points are put as they are.
fn leading_choices() -> Result<(), String> {
    RECORD.with(|r| r.set(true));
    // Automatic or not, the value, and the last row chosen.
    let s = std::cell::RefCell::new((false, 14.0f64, None::<LeadingPick>));
    let mut add = |ui: &mut Ui| {
        let mut st = s.borrow_mut();
        let (auto, val, picked) = &mut *st;
        ui.horizontal(|ui| {
            ui.label("Interlineado");
            let (a, v) = (*auto, *val);
            let mut typed = v;
            if let Some(p) = leadings(ui, a, v, |ui| ui.add(egui::DragValue::new(&mut typed))) {
                *picked = Some(p);
                (*auto, *val) = match p {
                    LeadingPick::Auto => (true, if a { v } else { 120.0 }),
                    LeadingPick::Percent(q) => (true, q),
                    LeadingPick::Points(q) => (false, q),
                };
            }
        });
    };
    let mut h = Headless::new();
    h.settle(&mut add);
    let mut choose = |row: usize, h: &mut Headless| -> Result<Option<LeadingPick>, String> {
        let (chev, _) = places(&h.ctx, "Interlineado").ok_or("sin chevrón")?;
        h.click(chev.center(), &mut add);
        h.settle(&mut add);
        let (_, rows) = places(&h.ctx, "Interlineado").ok_or("sin filas")?;
        let r = *rows.get(row).ok_or(format!("sin la fila {row} de {}", rows.len()))?;
        s.borrow_mut().2 = None;
        h.click(r.center(), &mut add);
        h.settle(&mut add);
        let picked = s.borrow().2;
        picked.map(Some).ok_or(format!("fila {row} de {} en {r:?} (primera {:?}, última {:?}): nada elegido", rows.len(), rows.first(), rows.last()))
    };
    // In points: «Auto», then the points.
    let fixed_rows = 1 + LEADINGS.len();
    let points = choose(1 + LEADINGS.iter().position(|p| same(*p, 24.0)).unwrap_or(0), &mut h);
    let auto = choose(0, &mut h);
    // In %: «Auto», the percentages, then the points.
    let percent = choose(1 + AUTO_LEADINGS.iter().position(|p| same(*p, 150.0)).unwrap_or(0), &mut h);
    // «Auto» again keeps the percentage in use.
    let back = choose(0, &mut h);
    RECORD.with(|r| r.set(false));
    let st = *s.borrow();
    let ok = points == Ok(Some(LeadingPick::Points(24.0))) && auto == Ok(Some(LeadingPick::Auto)) && percent == Ok(Some(LeadingPick::Percent(150.0))) && back == Ok(Some(LeadingPick::Auto)) && st.0 && same(st.1, 150.0);
    if ok {
        Ok(())
    } else {
        Err(format!("Auto {auto:?}, 150 % {percent:?}, 24 pt {points:?}, Auto otra vez {back:?} → {st:?} (filas en puntos {fixed_rows})"))
    }
}

/// The font's style pop-up button in a real egui: how many chevrons it draws (one), and whether a
/// style clicked in its list is put.
fn style_combo_checks() -> (usize, bool) {
    // The style in use, where the button is, and where each style's row is.
    let s = std::cell::RefCell::new(("Regular".to_string(), Rect::NOTHING, Vec::<(String, Rect)>::new()));
    let mut add = |ui: &mut Ui| {
        let mut st = s.borrow_mut();
        let (style, button, rows) = &mut *st;
        let shown = style_combo("estilo-de-prueba").width(140.0).selected_text(style.clone()).show_ui(ui, |ui| {
            rows.clear();
            for name in ["Regular", "Bold", "Italic"] {
                let r = ui.selectable_value(style, name.to_string(), name);
                rows.push((name.to_string(), r.rect));
            }
        });
        *button = shown.response.rect;
    };
    let mut h = Headless::new();
    h.settle(&mut add);
    let out = h.pass(vec![], &mut add);
    let single = out.shapes.iter().map(|c| chevrons_in(&c.shape)).sum::<usize>();
    let button = s.borrow().1;
    h.click(button.center(), &mut add);
    h.settle(&mut add);
    let bold = s.borrow().2.iter().find(|(n, _)| n == "Bold").map(|(_, r)| *r);
    if let Some(r) = bold {
        h.click(r.center(), &mut add);
        h.settle(&mut add);
    }
    let picked = s.borrow().0 == "Bold";
    (single, picked)
}
