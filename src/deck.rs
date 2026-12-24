//! The Deck mode: presentations of views of a Lienzo. The content is laid out freely on the
//! Lienzo; the presentation is a list of views, each a viewer of it (src/deckview.rs): its camera
//! (where it looks and how close) and the layers it shows, each with its own zoom and place, so
//! each view shows only the parts of the Lienzo wanted there. The presentation goes from view to
//! view by flying the camera or by one of many transitions, each with its duration and rhythm,
//! and optionally moves on by itself. It is projected from YA! Design (full screen, the keys and
//! clicks move on, with a presenter's console), exported as a PDF with the PDF's own transitions,
//! and as a web page with a Control page for the presenter (src/deckweb.rs).
//!
//! The tools (asked for on 2026-12-24): Selección (the Lienzo fitted in the window), Vistas (the
//! chosen view as its viewer), Mano and Zoom.

use crate::app::App;
use crate::deckview::{Look, Texes};
use crate::model::*;
use crate::theme::Tip;
use eframe::egui::{self, Color32, Pos2, Rect, RichText, Vec2};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;

/// A layer of the Lienzo as one view shows it: shown or not, its own zoom (percent, round the
/// middle of what it holds) and how far it's moved (Lienzo units).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ViewLayer {
    pub id: u64,
    pub visible: bool,
    pub zoom: f64,
    pub dx: f64,
    pub dy: f64,
}

impl Default for ViewLayer {
    fn default() -> Self {
        ViewLayer { id: 0, visible: true, zoom: 100.0, dx: 0.0, dy: 0.0 }
    }
}

/// One view of the presentation.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DeckFrame {
    pub name: String,
    /// The Lienzo it shows.
    pub page: usize,
    /// Its camera: its centre and width (its height follows the presentation's proportions), on
    /// the Lienzo.
    pub cx: f64,
    pub cy: f64,
    pub w: f64,
    /// Its turn, degrees (older presentations; new views are upright).
    pub angle: f64,
    /// The way to it: seconds and rhythm (see `EASES`).
    pub duration: f64,
    pub ease: u8,
    /// Seconds before moving on by itself (0: waits for a key or a click).
    pub auto: f64,
    pub notes: String,
    /// How the presentation gets to it.
    pub transition: Transition,
    /// A flight's zoom on the way (a relative zoom): how far the camera goes out (positive)
    /// or in (negative) halfway, in percent.
    pub zoom: f64,
    /// Listed in the player's list of views.
    pub in_list: bool,
    /// The layers it shows its own way (a layer not listed shows as on the Lienzo).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub layers: Vec<ViewLayer>,
}

impl Default for DeckFrame {
    fn default() -> Self {
        DeckFrame { name: String::new(), page: 0, cx: 0.0, cy: 0.0, w: 400.0, angle: 0.0, duration: 1.0, ease: 1, auto: 0.0, notes: String::new(), transition: Transition::Flight, zoom: 50.0, in_list: true, layers: vec![] }
    }
}

impl DeckFrame {
    /// How this view shows layer `id` (`shown`: whether the Lienzo shows it, for a layer it
    /// doesn't list).
    pub fn layer(&self, id: u64, shown: bool) -> ViewLayer {
        self.layers.iter().find(|l| l.id == id).cloned().unwrap_or(ViewLayer { id, visible: shown, ..ViewLayer::default() })
    }
    /// The same, to change.
    pub fn layer_mut(&mut self, id: u64, shown: bool) -> &mut ViewLayer {
        if let Some(i) = self.layers.iter().position(|l| l.id == id) {
            return &mut self.layers[i];
        }
        self.layers.push(ViewLayer { id, visible: shown, ..ViewLayer::default() });
        let last = self.layers.len() - 1;
        &mut self.layers[last]
    }
}

/// How the presentation moves on to a view.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Transition {
    /// The camera flies there, going out on the way.
    #[default]
    Flight,
    /// The camera goes straight there.
    Direct,
    /// The view appears over the last one.
    Fade,
    /// Through black.
    FadeBlack,
    /// At once.
    Cut,
    /// It comes from the middle, a whole turn as it grows.
    Spin,
    /// It falls from above and bounces to rest.
    Bounce,
    /// It shows and the picture trembles.
    Shake,
    /// Ink blots spreading.
    Ink,
    /// A screen of dots growing till they join.
    Halftone,
    /// Swept in from the left.
    Wipe,
    /// A circle opening from the middle.
    Iris,
    /// Strips opening.
    Blinds,
    /// The new view pushes the last one out.
    Push,
    /// The new view slides over the last one.
    Cover,
    /// It grows from the middle.
    Zoom,
    /// Squares appearing here and there.
    Dissolve,
}

impl Transition {
    pub const ALL: [Transition; 17] = [
        Transition::Flight,
        Transition::Direct,
        Transition::Fade,
        Transition::FadeBlack,
        Transition::Cut,
        Transition::Spin,
        Transition::Bounce,
        Transition::Shake,
        Transition::Ink,
        Transition::Halftone,
        Transition::Wipe,
        Transition::Iris,
        Transition::Blinds,
        Transition::Push,
        Transition::Cover,
        Transition::Zoom,
        Transition::Dissolve,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Transition::Flight => "Vuelo",
            Transition::Direct => "Directa",
            Transition::Fade => "Fundido",
            Transition::FadeBlack => "Fundido a negro",
            Transition::Cut => "Corte",
            Transition::Spin => "Giro 360°",
            Transition::Bounce => "Rebote",
            Transition::Shake => "Temblor",
            Transition::Ink => "Desleído de tinta",
            Transition::Halftone => "Trama de semitonos",
            Transition::Wipe => "Barrido",
            Transition::Iris => "Círculo",
            Transition::Blinds => "Persianas",
            Transition::Push => "Empujar",
            Transition::Cover => "Cubrir",
            Transition::Zoom => "Acercar",
            Transition::Dissolve => "Píxeles",
        }
    }
    /// Its number in the web page's player.
    pub fn code(self) -> u8 {
        Transition::ALL.iter().position(|t| *t == self).unwrap_or(0) as u8
    }
    /// Whether the camera makes it (it flies over the Lienzo; the others work on the pictures
    /// of the two views).
    pub fn camera(self) -> bool {
        matches!(self, Transition::Flight | Transition::Direct)
    }
    /// The PDF's own transition nearest to it (PDF 1.5 /Trans), as every reader shows them.
    pub fn pdf(self) -> &'static str {
        match self {
            Transition::Flight => "/S /Fly /Di /None /SS 0.25",
            Transition::Direct => "/S /Push /Di 180",
            Transition::Fade | Transition::FadeBlack => "/S /Fade",
            Transition::Cut => "/S /R",
            Transition::Spin => "/S /Fly /Di /None /SS 0.01",
            Transition::Bounce => "/S /Cover /Di 270",
            Transition::Shake => "/S /Glitter /Di 0",
            Transition::Ink => "/S /Dissolve",
            Transition::Halftone => "/S /Glitter /Di 315",
            Transition::Wipe => "/S /Wipe /Di 0",
            Transition::Iris => "/S /Box /M /O",
            Transition::Blinds => "/S /Blinds /Dm /H",
            Transition::Push => "/S /Push /Di 180",
            Transition::Cover => "/S /Cover /Di 180",
            Transition::Zoom => "/S /Fly /Di /None /SS 0.35",
            Transition::Dissolve => "/S /Dissolve",
        }
    }
}

/// A presentation: its views, its proportions and how it's shown (presentation options).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Deck {
    pub frames: Vec<DeckFrame>,
    /// Width over height (16:9 by default).
    pub aspect: f64,
    /// After the last view, back to the first.
    pub loops: bool,
    /// What new views took in older presentations (no longer offered).
    pub default_transition: Transition,
    pub default_duration: f64,
    pub default_ease: u8,
    /// The web page's player: its bar, its list of views, and zooming and moving with the
    /// mouse (the wheel and dragging) between views.
    pub nav_bar: bool,
    pub frame_list: bool,
    pub mouse_nav: bool,
    /// Behind the Lienzo.
    pub background: Rgba,
    /// Seconds each view stays before moving on by itself, for the views without a time of their
    /// own (0: they wait for a key or a click).
    pub auto_default: f64,
    /// A thin progress line along the bottom, shown and in the web page.
    pub progress: bool,
    /// The web page's presentation window shows the views' notes too (N). The Control page
    /// always has them.
    pub html_notes: bool,
    /// The time planned for the whole presentation, in minutes (0: none): the presenter's clock
    /// shows it and turns amber and red as it runs out.
    pub plan_minutes: f64,
    /// The PDF's slides, pixels wide.
    pub pdf_width: u32,
}

impl Default for Deck {
    fn default() -> Self {
        Deck { frames: vec![], aspect: 16.0 / 9.0, loops: false, default_transition: Transition::Flight, default_duration: 1.0, default_ease: 1, nav_bar: true, frame_list: true, mouse_nav: true, background: Rgba::hex(0x111111), auto_default: 0.0, progress: true, html_notes: false, plan_minutes: 0.0, pdf_width: 1920 }
    }
}

/// The proportions offered (width, height).
pub const ASPECTS: [(f64, f64); 7] = [(16.0, 9.0), (16.0, 10.0), (4.0, 3.0), (3.2, 2.0), (21.0, 9.0), (1.0, 1.0), (9.0, 16.0)];

/// The transitions' timing functions.
pub const EASES: [&str; 6] = ["Lineal", "Suave", "Con rebote", "Acelerar", "Frenar", "Acelerar y frenar"];

pub fn ease(kind: u8, t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    match kind {
        0 => t,
        2 => {
            // Out-back: a slight overshoot as it arrives.
            let c = 1.6;
            1.0 + (c + 1.0) * (t - 1.0).powi(3) + c * (t - 1.0).powi(2)
        }
        3 => t * t * t,
        4 => 1.0 - (1.0 - t).powi(3),
        5 => {
            if t < 0.5 {
                4.0 * t * t * t
            } else {
                1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
            }
        }
        _ => t * t * (3.0 - 2.0 * t),
    }
}

/// A camera: where it looks (centre), how wide and turned.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cam {
    pub cx: f64,
    pub cy: f64,
    pub w: f64,
    pub angle: f64,
}

impl Cam {
    pub(crate) fn of(f: &DeckFrame) -> Cam {
        Cam { cx: f.cx, cy: f.cy, w: f.w.max(1.0), angle: f.angle }
    }
    /// Between two cameras: the zoom by its logarithm, so the flight feels even (and goes out
    /// a little when the two are far apart: `zoom` percent, 0 straight).
    pub(crate) fn lerp(a: Cam, b: Cam, t: f64, zoom: f64) -> Cam {
        let dist = ((b.cx - a.cx).powi(2) + (b.cy - a.cy).powi(2)).sqrt();
        let k = (zoom / 100.0).clamp(-0.9, 2.0);
        let lift = (1.0 + (dist / a.w.max(b.w)).min(2.0) * k * (std::f64::consts::PI * t).sin()).max(0.1);
        let mut da = b.angle - a.angle;
        while da > 180.0 {
            da -= 360.0;
        }
        while da < -180.0 {
            da += 360.0;
        }
        Cam { cx: a.cx + (b.cx - a.cx) * t, cy: a.cy + (b.cy - a.cy) * t, w: (a.w.ln() + (b.w.ln() - a.w.ln()) * t).exp() * lift, angle: a.angle + da * t }
    }
    /// From the Lienzo to a screen rectangle `r` (the view filling it, its proportions kept).
    pub(crate) fn to_screen(&self, r: Rect, aspect: f64) -> kurbo::Affine {
        let h = self.w / aspect.max(0.1);
        let s = (r.width() as f64 / self.w).min(r.height() as f64 / h);
        kurbo::Affine::translate((r.center().x as f64, r.center().y as f64)) * kurbo::Affine::scale(s) * kurbo::Affine::rotate(-self.angle.to_radians()) * kurbo::Affine::translate((-self.cx, -self.cy))
    }
}

/// The presentation being shown.
pub struct Show {
    pub at: usize,
    /// Where it's coming from: the camera, what it showed then and its view.
    from: Cam,
    from_look: Option<Look>,
    from_at: usize,
    started: f64,
    /// Each Lienzo drawn for the flights and the console (its paper and each layer apart).
    texes: HashMap<usize, Arc<Texes>>,
    /// The last views drawn whole at the screen's size.
    sharp: Vec<(usize, egui::TextureHandle)>,
    /// Each view's look, made when it started.
    looks: Vec<Look>,
    /// The presenter's console, the black screen, the overview and the clock (src/deckmore.rs).
    pub more: crate::deckmore::ShowMore,
}

/// The presentation as a web page (src/deckweb.rs).
pub fn html(tab: &crate::app::DocTab, deck: &Deck) -> String {
    crate::deckweb::html(tab, deck)
}

impl App {
    /// The deck of the document in view (made when first wanted).
    pub(crate) fn deck(&self) -> Option<Deck> {
        self.tab().map(|t| t.doc.deck.as_deref().cloned().unwrap_or_default())
    }

    fn deck_set(&mut self, label: &str, d: Deck) {
        self.live_edit(label, |t| t.doc.deck = Some(Box::new(d.clone())));
    }

    /// A new view of the whole Lienzo `page` (each layer as the Lienzo shows it), chosen.
    pub(crate) fn deck_add(&mut self, page: usize) {
        let Some(mut d) = self.deck() else { return };
        let Some(pg) = self.tab().and_then(|t| t.doc.pages.get(page)) else { return };
        let w = crate::deckview::fit_width(pg, d.aspect);
        let n = d.frames.len() + 1;
        d.frames.push(DeckFrame { name: format!("Vista {n}"), page, cx: pg.w / 2.0, cy: pg.h / 2.0, w, ..Default::default() });
        self.deck_sel = Some(d.frames.len() - 1);
        crate::deckview::choose_layer(None);
        self.deck_set("Nueva vista", d);
    }

    /// The Vistas tool on the Lienzo's place: its viewer (src/deckview.rs).
    pub(crate) fn deck_press(&mut self, page: usize, p: kurbo::Point) -> bool {
        let Some(tab) = self.tab() else { return false };
        let pos = crate::canvas::page_to_screen(tab, self.canvas_rect, page, p);
        self.deck_viewer_press(pos)
    }

    /// The Vistas tool's viewer over the Lienzo's place.
    pub(crate) fn deck_overlay(&self, painter: &egui::Painter, view: Rect) {
        if self.deck_viewer_on() {
            self.deck_viewer_paint(painter, view);
        }
    }

    /// Deck's options: the presentation (projecting it, exporting it, its proportions), the
    /// views (their order, a new one, the chosen one deleted), with the Vistas tool the chosen
    /// view's layers, and the chosen view's name, transition and notes.
    pub(crate) fn deck_options(&mut self, ui: &mut egui::Ui) {
        use crate::theme::{pslider, section};
        let pal = self.pal;
        let Some(mut d) = self.deck() else { return };
        let before = d.clone();
        let page = self.tab().map(|t| t.page).unwrap_or(0);
        let mut present = false;
        let mut present_notes = false;
        let mut present_from: Option<usize> = None;
        let mut export = false;
        let mut export_pdf = false;
        let mut dup_sel = false;
        let mut remove_sel = false;
        let mut add_view = false;
        section(ui, &pal, "Presentación", None, |ui| {
            ui.horizontal_wrapped(|ui| {
                if crate::dialogs_ui::primary(ui, &pal, "Presentar") {
                    present = true;
                }
                if ui.button("Con notas").tip("Presenta con la consola del presentador: la vista de ahora, la siguiente, las notas y el reloj (tecla P)").clicked() {
                    present_notes = true;
                }
            });
            ui.horizontal_wrapped(|ui| {
                if ui.button("Página web…").tip("Dos páginas enlazadas: Control, para el presentador,\ny la presentación, en otra ventana").clicked() {
                    export = true;
                }
                if ui.button("PDF…").tip("Una diapositiva por vista, con transiciones de PDF").clicked() {
                    export_pdf = true;
                }
            });
            // The presentation's proportions (every view keeps them).
            ui.horizontal(|ui| {
                ui.label("Proporción");
                let names = ["16:9", "16:10", "4:3", "3:2", "21:9", "1:1", "9:16"];
                let k = ASPECTS.iter().position(|(w, h)| (d.aspect - w / h).abs() < 0.005);
                let shown = k.map(|k| names[k].to_string()).unwrap_or_else(|| format!("{:.2}:1", d.aspect));
                crate::theme::combo("deck-aspect").width((ui.available_width() - 4.0).max(80.0)).selected_text(shown).show_ui(ui, |ui| {
                    for (i, (w, h)) in ASPECTS.iter().enumerate() {
                        if ui.selectable_label(k == Some(i), names[i]).clicked() {
                            d.aspect = w / h;
                        }
                    }
                });
            });
            let mut ratio = d.aspect as f32;
            if pslider(ui, "Proporción personalizada", &mut ratio, 0.4..=3.0, ":1", 2, false).tip("Ancho entre alto de las vistas").changed() {
                d.aspect = ratio as f64;
            }
            crate::theme::checkbox(ui, &mut d.loops, "Al terminar, volver al principio");
            pslider(ui, "Avanzar sola cada", &mut d.auto_default, 0.0..=60.0, " s", 0, false).tip("Las vistas pasan solas tras este tiempo (cada una puede tener el suyo).\n0: esperan una tecla o un clic");
            pslider(ui, "Tiempo previsto", &mut d.plan_minutes, 0.0..=180.0, " min", 0, false).tip("El reloj del presentador se pone ámbar y rojo al acercarse y pasar este tiempo. 0: sin plan");
            ui.label(RichText::new(crate::deckmore::total_text(&d)).size(11.0).color(pal.muted));
        });
        crate::theme::fold_section(ui, &pal, "deck-player", "Reproductor", false, |ui| {
            for (label, v, tip) in [
                ("Barra de navegación", &mut d.nav_bar, "Anterior, siguiente y pantalla completa al pasar el puntero"),
                ("Lista de vistas", &mut d.frame_list, "Un menú con las vistas para saltar a cualquiera"),
                ("Zoom y desplazamiento con el ratón", &mut d.mouse_nav, "La rueda acerca y aleja; arrastrar mueve la vista"),
                ("Barra de progreso", &mut d.progress, "Una línea fina abajo que avanza con las vistas"),
                ("Notas en la presentación web", &mut d.html_notes, "La ventana de la presentación muestra las notas con la tecla N (la página Control siempre las tiene)"),
            ] {
                crate::theme::checkbox(ui, v, label).on_hover_text(tip);
            }
            ui.horizontal(|ui| {
                ui.label("Fondo");
                crate::colorui::edit(ui, &mut d.background);
            });
        });
        section(ui, &pal, "Vistas", None, |ui| {
            if d.frames.is_empty() {
                crate::theme::empty_state(ui, &pal, "Ninguna vista todavía", "Crea una con «Nueva vista».");
            } else {
                present_from = self.deck_strip_card(ui, &mut d);
            }
            ui.horizontal(|ui| {
                if ui.button("Nueva vista").tip("Una vista de todo el Lienzo").clicked() {
                    add_view = true;
                }
                let can = self.deck_sel.is_some_and(|i| i < d.frames.len());
                if ui.add_enabled(can, egui::Button::new("Borrar vista")).tip("Borra la vista elegida").clicked() {
                    remove_sel = true;
                }
            });
        });
        // The chosen view's layers: with the Vistas tool, which show and how large.
        if self.tool() == crate::tools::Tool::Deck {
            section(ui, &pal, "Capas", None, |ui| self.deck_layers_card(ui, &mut d));
        }
        if let Some(i) = self.deck_sel.filter(|i| *i < d.frames.len()) {
            section(ui, &pal, "Vista elegida", None, |ui| {
                let f = &mut d.frames[i];
                ui.horizontal(|ui| {
                    crate::theme::fit_label(ui, 48.0, "Nombre");
                    ui.add(egui::TextEdit::singleline(&mut f.name).desired_width(ui.available_width()).hint_text(format!("Vista {}", i + 1)));
                });
                ui.horizontal(|ui| {
                    ui.label("Transición");
                    crate::theme::combo("deck-trans").width((ui.available_width() - 4.0).max(90.0)).selected_text(f.transition.name()).show_ui(ui, |ui| {
                        for t in Transition::ALL {
                            ui.selectable_value(&mut f.transition, t, t.name());
                        }
                    });
                });
                ui.add_enabled_ui(f.transition != Transition::Cut, |ui| {
                    pslider(ui, "Duración", &mut f.duration, 0.0..=6.0, " s", 1, false).tip("Lo que tarda en llegar a esta vista");
                });
                ui.add_enabled_ui(f.transition == Transition::Flight, |ui| {
                    pslider(ui, "Alejamiento", &mut f.zoom, -90.0..=200.0, " %", 0, false).tip("Cuánto se aleja (o se acerca, en negativo) la cámara a mitad del vuelo");
                });
                ui.add_enabled_ui(!matches!(f.transition, Transition::Cut | Transition::Bounce), |ui| {
                    ui.horizontal(|ui| {
                        ui.label("Ritmo");
                        crate::theme::combo("deck-ease").selected_text(EASES[(f.ease as usize).min(EASES.len() - 1)]).show_ui(ui, |ui| {
                            for (k, e) in EASES.iter().enumerate() {
                                ui.selectable_value(&mut f.ease, k as u8, *e);
                            }
                        });
                    });
                });
                crate::theme::checkbox(ui, &mut f.in_list, "En la lista de vistas");
                pslider(ui, "Avanzar sola a los", &mut f.auto, 0.0..=60.0, " s", 0, false).tip("0: espera a una tecla o un clic");
                ui.label(RichText::new("Notas").size(11.0).color(pal.muted));
                ui.add(egui::TextEdit::multiline(&mut f.notes).desired_rows(2).desired_width(f32::INFINITY));
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Duplicar").tip("Una copia de esta vista justo después").clicked() {
                        dup_sel = true;
                    }
                    if ui.button("Presentar desde aquí").tip("Empieza la presentación en esta vista").clicked() {
                        present_from = Some(i);
                    }
                });
            });
        }
        if dup_sel {
            if let Some(i) = self.deck_sel {
                self.deck_sel = crate::deckmore::duplicate_frame(&mut d.frames, i);
            }
        }
        if remove_sel {
            if let Some(i) = self.deck_sel.filter(|i| *i < d.frames.len()) {
                d.frames.remove(i);
                self.deck_sel = if d.frames.is_empty() { None } else { Some(i.min(d.frames.len() - 1)) };
                crate::deckview::choose_layer(None);
            }
        }
        if d != before {
            self.deck_set(if remove_sel { "Borrar vista" } else { "Vistas" }, d.clone());
        }
        if add_view {
            self.deck_add(page);
        }
        if present {
            self.deck_start(0);
        }
        if present_notes {
            self.deck_start(0);
            if let Some(s) = self.deck_show.as_mut() {
                s.more.presenter = true;
            }
        }
        if let Some(i) = present_from {
            self.deck_start(i);
        }
        if export {
            self.deck_export();
        }
        if export_pdf {
            self.deck_export_pdf();
        }
    }

    /// Projects the presentation from view `at`.
    pub(crate) fn deck_start(&mut self, at: usize) {
        let Some(d) = self.deck() else { return };
        let now = self.graph.now;
        if d.frames.is_empty() {
            self.notify("Crea al menos una vista para presentar.", now);
            return;
        }
        let at = at.min(d.frames.len() - 1);
        let looks = self.deck_looks(&d);
        let f = &d.frames[at];
        self.deck_show = Some(Show { at, from: Cam::of(f), from_look: None, from_at: at, started: now - 10.0, texes: HashMap::new(), sharp: vec![], looks, more: crate::deckmore::ShowMore::default() });
    }

    /// Each view's look on its Lienzo.
    pub(crate) fn deck_looks(&self, d: &Deck) -> Vec<Look> {
        let Some(tab) = self.tab() else { return vec![] };
        let last = tab.doc.pages.len().saturating_sub(1);
        d.frames.iter().map(|f| tab.doc.pages.get(f.page.min(last)).map(|pg| crate::deckview::look_of(f, pg)).unwrap_or(Look { cam: Cam::of(f), layers: vec![] })).collect()
    }

    fn deck_export(&mut self) {
        let now = self.graph.now;
        let Some(tab) = self.tab() else { return };
        let d = tab.doc.deck.as_deref().cloned().unwrap_or_default();
        if d.frames.is_empty() {
            self.notify("Crea al menos una vista para exportar.", now);
            return;
        }
        let page = tab.doc.html_safe_title();
        let text = html(tab, &d);
        let Some(path) = crate::fileio::pick_save(&page, "html") else { return };
        match std::fs::write(&path, text) {
            Ok(()) => self.notify("Presentación guardada como página web: se abre en Control y abre la presentación en otra ventana.", now),
            Err(e) => self.notify(format!("No se pudo guardar: {e}"), now),
        }
    }

    /// The presentation over everything, while it's shown: the camera flying between the views
    /// or the transitions; the arrows, space, a click and the wheel move on, Esc ends it.
    pub(crate) fn deck_show_ui(&mut self, ctx: &egui::Context) {
        let Some(mut show) = self.deck_show.take() else { return };
        let Some(d) = self.deck() else { return };
        if d.frames.is_empty() {
            return;
        }
        let now = ctx.input(|i| i.time);
        let screen = ctx.content_rect();
        let n_frames = d.frames.len();
        show.at = show.at.min(n_frames - 1);
        if show.looks.len() != n_frames {
            show.looks = self.deck_looks(&d);
        }
        let last_page = self.tab().map(|t| t.doc.pages.len().saturating_sub(1)).unwrap_or(0);
        let target = &d.frames[show.at];
        let page = target.page.min(last_page);
        let from_page = d.frames.get(show.from_at).map(|f| f.page.min(last_page)).unwrap_or(page);
        let instant = target.duration <= 0.0 || target.transition == Transition::Cut;
        let k = if instant { 1.0 } else { ((now - show.started) / target.duration).clamp(0.0, 1.0) };
        let e = ease(target.ease, k);
        let resting = k >= 1.0;
        // Flights fly (straight ones without going out) over one Lienzo; the rest work on the
        // pictures of the two views.
        let camera_way = target.transition.camera() && from_page == page;
        let cam = if camera_way && !resting {
            Cam::lerp(show.from, Cam::of(target), e, if target.transition == Transition::Flight { target.zoom } else { 0.0 })
        } else {
            Cam::of(target)
        };
        let to_look = show.looks.get(show.at).cloned().unwrap_or(Look { cam: Cam::of(target), layers: vec![] });
        let look_now = if camera_way && !resting { crate::deckview::lerp_look(show.from_look.as_ref().unwrap_or(&to_look), &to_look, cam, e) } else { to_look.clone() };
        // The clock starts with the first view shown.
        if show.more.t0 < 0.0 {
            show.more.t0 = now;
        }
        // The keys and clicks. Besides moving on: P the presenter's console, B a black screen, G
        // (or Tab) all the views, A pauses moving on by itself, R sets the clock to zero.
        let mut next: Option<isize> = None;
        let mut jump: Option<usize> = None;
        let mut close = false;
        let (mut toggle_p, mut toggle_b, mut toggle_o, mut toggle_pause, mut reset_clock, mut clicked) = (false, false, false, false, false, false);
        ctx.input(|i| {
            for e in &i.events {
                if let egui::Event::Key { key, pressed: true, modifiers, .. } = e {
                    use egui::Key as K;
                    if modifiers.command || modifiers.ctrl || modifiers.alt {
                        continue;
                    }
                    match key {
                        K::ArrowRight | K::ArrowDown | K::Space | K::PageDown | K::Enter => next = Some(1),
                        K::ArrowLeft | K::ArrowUp | K::PageUp | K::Backspace => next = Some(-1),
                        K::Home => next = Some(-(show.at as isize)),
                        K::End => next = Some(n_frames as isize - 1 - show.at as isize),
                        K::Escape if show.more.overview => toggle_o = true,
                        K::Escape => close = true,
                        K::P => toggle_p = true,
                        K::B => toggle_b = true,
                        K::G | K::Tab => toggle_o = true,
                        K::A => toggle_pause = true,
                        K::R => reset_clock = true,
                        _ => {}
                    }
                }
            }
            // A click moves on, except where the console or the overview take it.
            if i.pointer.primary_clicked() && !show.more.presenter && !show.more.overview {
                next = Some(if i.modifiers.shift { -1 } else { 1 });
                clicked = true;
            }
        });
        // The time each view waits (its own, else the presentation's), and how long is left.
        let wait = if target.auto > 0.0 { target.auto } else { d.auto_default };
        let next_in = (resting && wait > 0.0 && (show.at + 1 < n_frames || d.loops)).then(|| (target.duration + wait - (now - show.started)).max(0.0));
        if resting && wait > 0.0 && !show.more.paused && !show.more.black && now - show.started >= target.duration + wait && (show.at + 1 < n_frames || d.loops) {
            next = next.or(Some(1));
        }
        if close {
            return;
        }
        if toggle_p {
            show.more.presenter = !show.more.presenter;
            show.more.overview = false;
        }
        if toggle_o {
            show.more.overview = !show.more.overview;
            show.more.presenter = false;
        }
        if toggle_b {
            show.more.black = !show.more.black;
        }
        if toggle_pause {
            show.more.paused = !show.more.paused;
        }
        if reset_clock {
            show.more.t0 = now;
        }
        // Over a black screen a click only brings the view back; a key does what it says too.
        if show.more.black && next.is_some() && !toggle_b {
            show.more.black = false;
            if clicked {
                next = None;
            }
        }
        // The Lienzos drawn for the flights; with the console or the overview, every Lienzo the
        // views are on.
        let mut needed = vec![page];
        if show.more.presenter || show.more.overview {
            needed.extend(d.frames.iter().map(|f| f.page.min(last_page)));
        }
        let side = crate::memoria::sharp_side().min(4096.0);
        for p in needed {
            if let std::collections::hash_map::Entry::Vacant(v) = show.texes.entry(p) {
                if let Some(t) = self.deck_texes(ctx, p, side) {
                    v.insert(t);
                }
            }
        }
        // A view drawn whole at the screen's size (the last few are kept).
        let ppp = ctx.pixels_per_point();
        let (pw, ph) = ((screen.width() * ppp).max(2.0) as u32, (screen.height() * ppp).max(2.0) as u32);
        let sharp_of = |i: usize, show: &mut Show| -> Option<egui::TextureHandle> {
            if let Some((_, t)) = show.sharp.iter().find(|(j, _)| *j == i) {
                return Some(t.clone());
            }
            let pm = self.deck_compose(&d, d.frames.get(i)?, pw, ph)?;
            let img = egui::ColorImage::from_rgba_premultiplied([pm.width() as usize, pm.height() as usize], pm.data());
            let t = ctx.load_texture(format!("deck-sharp-{i}"), img, egui::TextureOptions::LINEAR);
            show.sharp.push((i, t.clone()));
            if show.sharp.len() > 4 {
                let _ = show.sharp.remove(0);
            }
            Some(t)
        };
        let showing_slide = !show.more.presenter && !show.more.black;
        let layer = egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("deck-show"));
        let painter = ctx.layer_painter(layer);
        painter.rect_filled(screen, 0.0, if show.more.black { Color32::BLACK } else { crate::deckmore::bg_color(&d) });
        if showing_slide {
            if resting {
                if let Some(t) = sharp_of(show.at, &mut show) {
                    painter.image(t.id(), screen, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
                }
            } else if camera_way {
                if let Some(t) = show.texes.get(&page) {
                    crate::deckview::draw_look(&painter.with_clip_rect(screen), screen, &look_now, d.aspect, t, 1.0);
                }
            } else {
                let from = sharp_of(show.from_at, &mut show);
                let to = sharp_of(show.at, &mut show);
                if let (Some(a), Some(b)) = (from, to) {
                    crate::deckview::draw_transition(&painter.with_clip_rect(screen), screen, target.transition, k as f32, e as f32, &a, &b);
                }
            }
        }
        // Where it is, faintly, at the bottom, and the thin line of how far it has gone.
        if showing_slide {
            let paused = if show.more.paused && wait > 0.0 { " · avance en pausa" } else { "" };
            let label = format!("{} / {}{}{}", show.at + 1, d.frames.len(), if target.name.is_empty() { String::new() } else { format!(" · {}", target.name) }, paused);
            painter.text(Pos2::new(screen.center().x, screen.bottom() - 18.0), egui::Align2::CENTER_CENTER, label, egui::FontId::proportional(12.0), Color32::from_white_alpha(90));
            if d.progress {
                let w = screen.width() * (show.at as f32 + 1.0) / d.frames.len().max(1) as f32;
                painter.rect_filled(Rect::from_min_size(Pos2::new(screen.left(), screen.bottom() - 3.0), Vec2::new(w, 3.0)), 0.0, Color32::from_rgba_unmultiplied(0x0A, 0x84, 0xFF, 200));
            }
        }
        // The presentation takes the keys and the pointer while it's shown.
        egui::Area::new(egui::Id::unique("deck-show-catch")).order(egui::Order::Foreground).fixed_pos(screen.min).show(ctx, |ui| {
            ui.allocate_exact_size(screen.size(), egui::Sense::click());
        });
        // The presenter's console or the overview of all the views, over everything.
        let pages: Vec<usize> = d.frames.iter().map(|f| f.page.min(last_page)).collect();
        let scene = crate::deckmore::Scene { texes: &show.texes, looks: &show.looks, pages: &pages };
        let acts = if show.more.black {
            vec![]
        } else if show.more.presenter {
            crate::deckmore::console(ctx, screen, &self.pal, &d, show.at, &look_now, &scene, &show.more, now - show.more.t0, next_in)
        } else if show.more.overview {
            crate::deckmore::overview(ctx, screen, &d, show.at, &scene)
        } else {
            vec![]
        };
        for a in acts {
            use crate::deckmore::ShowAct as A;
            match a {
                A::Next => next = Some(1),
                A::Jump(i) => {
                    jump = Some(i);
                    show.more.overview = false;
                }
                A::Close => show.more.presenter = false,
                A::CloseOverview => show.more.overview = false,
                A::End => return,
                A::TogglePause => show.more.paused = !show.more.paused,
                A::ResetTimer => show.more.t0 = now,
                A::NotesBigger => show.more.notes_size = (show.more.notes_size + 2.0).min(48.0),
                A::NotesSmaller => show.more.notes_size = (show.more.notes_size - 2.0).max(10.0),
            }
        }
        // Moving on (after drawing, so a view never shows a frame ahead of its way).
        let mut go_to = None;
        if let Some(step) = next {
            let n = n_frames as isize;
            let mut to = show.at as isize + step;
            if to >= n {
                to = if d.loops { 0 } else { n - 1 };
            }
            go_to = Some(to.max(0) as usize);
        }
        if let Some(j) = jump.filter(|j| *j < n_frames) {
            go_to = Some(j);
        }
        if let Some(to) = go_to.filter(|to| *to != show.at) {
            show.from = cam;
            show.from_look = Some(look_now);
            show.from_at = show.at;
            show.at = to;
            show.started = now;
        }
        ctx.request_repaint();
        self.deck_show = Some(show);
    }
}

impl Document {
    /// The document's title as a file name.
    pub fn html_safe_title(&self) -> String {
        let t: String = self.title.chars().map(|c| if c.is_alphanumeric() || c == ' ' || c == '-' { c } else { '_' }).collect();
        if t.trim().is_empty() { "Presentación".into() } else { t.trim().to_string() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flights() {
        let a = Cam { cx: 0.0, cy: 0.0, w: 100.0, angle: 170.0 };
        let b = Cam { cx: 100.0, cy: 0.0, w: 400.0, angle: -170.0 };
        let m = Cam::lerp(a, b, 0.5, 50.0);
        // The short way round, and the zoom by its logarithm (lifted midway; straight: not).
        assert!((m.angle - 180.0).abs() < 1e-9);
        assert!(m.w > 200.0);
        assert!((Cam::lerp(a, b, 0.5, 0.0).w - 200.0).abs() < 1e-6);
        assert!((ease(1, 0.5) - 0.5).abs() < 1e-9);
        assert!(EASES.iter().enumerate().all(|(k, _)| (ease(k as u8, 1.0) - 1.0).abs() < 1e-9 && ease(k as u8, 0.0).abs() < 1e-9));
    }
}
