//! More of the Trazado panel: arrowheads at the line's ends and markers on its nodes (with the
//! arrowhead editor), a rough edge, and motifs along the line (pattern, art and scatter
//! brushes).

use crate::app::App;
use crate::arrowedit::{arrow_choices, centred, marker_preview};
use crate::model::*;
use eframe::egui::{self, RichText, Vec2};
use crate::theme::Tip;

/// What the panel asks for after drawing (it can't while the stroke is being edited).
pub enum StrokeAsk {
    EditArrow(u8),
    /// The motif editor on this motif (src/motifedit.rs).
    EditMotif(Box<Motif>),
    /// The motif editor for a new motif («Crear motivo»).
    NewMotif,
    /// An arrowhead (and node marker) made from the objects chosen.
    ArrowFromSelection,
}

/// A line's arrowhead or marker as shown: its own marker, or its built-in arrowhead.
fn current_mark(st: &StrokeStyle, place: u8) -> Option<Marker> {
    match place {
        0 => st.start_marker.clone().or_else(|| (st.start_arrow != ArrowHead::None).then(|| Marker::from_arrow(st.start_arrow))),
        1 => st.end_marker.clone().or_else(|| (st.end_arrow != ArrowHead::None).then(|| Marker::from_arrow(st.end_arrow))),
        _ => st.mid_marker.clone(),
    }
}

/// Puts a marker chosen from the list (a built-in arrowhead stays one) on an end or the nodes.
fn put_mark(st: &mut StrokeStyle, place: u8, m: Option<Marker>) {
    let builtin = m.as_ref().and_then(|m| ArrowHead::ALL.iter().copied().find(|a| *a != ArrowHead::None && Marker::from_arrow(*a).path == m.path && Marker::from_arrow(*a).name == m.name));
    match place {
        0 => {
            st.start_arrow = builtin.unwrap_or(ArrowHead::None);
            st.start_marker = if builtin.is_some() { None } else { m };
        }
        1 => {
            st.end_arrow = builtin.unwrap_or(ArrowHead::None);
            st.end_marker = if builtin.is_some() { None } else { m };
        }
        _ => st.mid_marker = m.map(|m| centred(Marker { size: 0.7, ..m })),
    }
}

impl App {
    /// Arrowheads, node markers, the rough edge and the motif of the line being edited.
    pub(crate) fn stroke_more(&mut self, ui: &mut egui::Ui, st: &mut StrokeStyle, lib: &StrokeLibrary) -> Option<StrokeAsk> {
        let pal = self.pal;
        let mut ask = None;
        let choices = arrow_choices(lib);
        crate::theme::section_title(ui, &pal, "Puntas y marcadores");
        // One row each, as wide as the card: name, picture, list and the editor's button.
        let full = ui.available_width();
        for (place, label, tip) in [(0u8, "Inicio", "La punta del principio de la línea"), (1, "Final", "La punta del final de la línea"), (2, "Nodos", "Una marca en cada nodo entre los extremos")] {
            let current = current_mark(st, place);
            let shown = current.as_ref().map(|m| if m.name.is_empty() { "Personalizada".to_string() } else { m.name.clone() }).unwrap_or_else(|| "Ninguna".into());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                ui.add_sized(Vec2::new(44.0, 20.0), egui::Label::new(RichText::new(label).size(12.0))).tip(tip);
                let (pr, _) = ui.allocate_exact_size(Vec2::new(32.0, 18.0), egui::Sense::hover());
                if let Some(m) = &current {
                    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(pr));
                    marker_preview(&mut child, m, pr.size(), pal.ink);
                }
                let combo_w = (full - 44.0 - 32.0 - 26.0 - 16.0).max(70.0);
                crate::theme::combo(("stroke-mark", place)).width(combo_w).selected_text(shown).show_ui(ui, |ui| {
                    if ui.selectable_label(current.is_none(), "Ninguna").clicked() {
                        put_mark(st, place, None);
                    }
                    for c in &choices {
                        ui.horizontal(|ui| {
                            let pic = marker_preview(ui, c, Vec2::new(46.0, 18.0), pal.ink);
                            let on = current.as_ref().is_some_and(|m| m.path == c.path && m.name == c.name);
                            if ui.selectable_label(on, &c.name).clicked() || pic.clicked() {
                                put_mark(st, place, Some(c.clone()));
                            }
                        });
                    }
                });
                if crate::theme::icon_button(ui, &pal, "square-pen", 22.0, false, "Editor de puntas: sus nodos, tamaño, posición, giro y forma").clicked() {
                    ask = Some(StrokeAsk::EditArrow(place));
                }
            });
        }
        // The objects chosen as a new arrowhead or marker (vector objects only), and the
        // arrowheads' libraries: icons with their names on hover (asked for on 2026-12-29).
        let can = self.arrow_source_ok();
        let mut lib_act = None;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            if ui.add_enabled_ui(can, |ui| crate::theme::icon_button(ui, &pal, "square-plus", 22.0, false, "Crear punta con la selección: el contorno de los objetos elegidos se guarda en el documento como punta, para el inicio, el final o los nodos")).inner.on_disabled_hover_text("Crear punta con la selección: elige formas, trazados o textos (no imágenes)").clicked() {
                ask = Some(StrokeAsk::ArrowFromSelection);
            }
            if crate::theme::icon_button(ui, &pal, "book-plus", 22.0, false, &crate::libraries::LibKind::Arrows.save_tip()).clicked() {
                lib_act = Some(true);
            }
            if crate::theme::icon_button(ui, &pal, "book-open", 22.0, false, &crate::libraries::LibKind::Arrows.open_tip()).clicked() {
                lib_act = Some(false);
            }
        });
        let now = ui.input(|i| i.time);
        match lib_act {
            Some(true) => self.create_library(crate::libraries::LibKind::Arrows, now),
            Some(false) => self.open_library(crate::libraries::LibKind::Arrows),
            None => {}
        }
        // The rough edge is in «Dibujo», after «Línea».
        // Motifs along the line, of every kind, with their editor (src/motifedit.rs).
        ui.add_space(2.0);
        if let Some(a) = self.motif_fold(ui, st, lib) {
            ask = Some(a);
        }
        ask
    }
}
