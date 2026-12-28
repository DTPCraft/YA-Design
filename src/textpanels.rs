//! The Character and Paragraph panels (character, paragraph, OpenType typography, justification,
//! hyphenation, tabs, paragraph rules and shading, keep options), in YA! Design's look: rows of a
//! name and its field across the card, groups that fold. A change goes only where it changed, so
//! a selection of mixed sizes keeps them when its colour changes.

use crate::app::App;
use crate::model::*;
use crate::studio::small_label;
use crate::theme::{fold_section, icon_button};
use eframe::egui::{self, RichText};
use crate::theme::Tip;

/// Languages for hyphenation and the fonts' local forms: (ISO code, name).
pub const LANGS: [(&str, &str); 9] = [("es", "Español"), ("en", "English"), ("pt", "Português"), ("fr", "Français"), ("de", "Deutsch"), ("it", "Italiano"), ("ca", "Català"), ("gl", "Galego"), ("nl", "Nederlands")];

thread_local! {
    /// While a text's own Carácter panel is drawn: it has no «Color» row (the text's colour is its
    /// fill's: the Color palette and its Relleno chip set it, also for the characters chosen or
    /// typed in). The windows of a style and the texts of a chart, a diagram or a table keep it.
    static NO_COLOR_ROW: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// A row: a name at the left, then its fields at the right of the card (asked for on 2026-12-27:
/// the fields lined up at the right).
fn row(ui: &mut egui::Ui, label: &str, add: impl FnOnce(&mut egui::Ui)) {
    row_n(ui, label, 1, add);
}

/// `row` holding `boxes` boxes side by side.
fn row_n(ui: &mut egui::Ui, label: &str, boxes: usize, add: impl FnOnce(&mut egui::Ui)) {
    ui.scope(|ui| {
        // A mode's object keeps only part of the format: what it can't keep is dimmed (unify.rs).
        if !crate::unify::takes(label) {
            ui.disable();
        }
        crate::theme::field_row_n(ui, label, boxes, add);
    });
}

fn num(ui: &mut egui::Ui, v: &mut f64, range: std::ops::RangeInclusive<f64>, suffix: &str) -> egui::Response {
    crate::theme::num_field!(ui, v, range, ui.add(crate::units::Num::new(v).range(range.clone()).speed(0.2).max_decimals(2).suffix(suffix)))
}

/// `num` as wide as every box of the rows (asked for on 2026-12-27).
fn num_box(ui: &mut egui::Ui, v: &mut f64, range: std::ops::RangeInclusive<f64>, suffix: &str) -> egui::Response {
    crate::theme::box_num(ui, |ui| num(ui, v, range, suffix))
}

/// «Estilo»: a rule's or a border's line style (unbroken, dotted, dashed, double…) in a box.
fn line_style_row(ui: &mut egui::Ui, id: impl std::hash::Hash + std::fmt::Debug, style: &mut LineKind) {
    row(ui, "Estilo", |ui| {
        crate::theme::box_combo(id).selected_text(style.name()).show_ui(ui, |ui| {
            for k in LineKind::ALL {
                ui.selectable_value(style, k, k.name());
            }
        });
    });
}

/// Four values — top, right, bottom, left — as two rows of two boxes each (2026-12-27: they ran
/// past the card in one row).
fn four_sides(ui: &mut egui::Ui, label: &str, v: &mut [f64; 4], range: std::ops::RangeInclusive<f64>) {
    let names = ["Arriba", "Derecha", "Abajo", "Izquierda"];
    row_n(ui, label, 2, |ui| {
        num_box(ui, &mut v[0], range.clone(), " pt").tip(names[0]);
        num_box(ui, &mut v[2], range.clone(), " pt").tip(names[2]);
    });
    row_n(ui, "", 2, |ui| {
        num_box(ui, &mut v[3], range.clone(), " pt").tip(names[3]);
        num_box(ui, &mut v[1], range.clone(), " pt").tip(names[1]);
    });
}

/// A whole number in a box.
fn int_box<N: egui::emath::Numeric>(ui: &mut egui::Ui, v: &mut N, range: std::ops::RangeInclusive<N>, suffix: &str) -> egui::Response {
    crate::theme::box_num(ui, |ui| ui.add(crate::units::Num::new(v).range(range).suffix(suffix)))
}

/// The four ways of writing letters (asked for on 2026-12-27: drawn as they look, each named in
/// its pop-up help): «Aa» as written, «AA» all capitals, a capital and a small capital for small
/// capitals, two small capitals for all small capitals.
fn caps_buttons(ui: &mut egui::Ui, pal: &crate::theme::Pal, value: &mut Caps, width: f32) -> bool {
    use eframe::egui::{FontId, Pos2, Rect, Sense, Vec2};
    let h = 24.0;
    let options = [(Caps::Normal, "Normal"), (Caps::All, "Todo en mayúsculas"), (Caps::Small, "Versalitas"), (Caps::AllSmall, "Todo en versalitas")];
    let n = options.len() as f32;
    let width = width.min(ui.available_width()).max(30.0 * n);
    let (rect, base) = ui.allocate_exact_size(Vec2::new(width, h), Sense::hover());
    crate::theme::capsule_track(ui.painter(), rect, pal);
    let w = rect.width() / n;
    let (big, small) = (13.0, 10.0);
    let mut changed = false;
    for (i, (v, tip)) in options.iter().enumerate() {
        let r = Rect::from_min_size(Pos2::new(rect.left() + w * i as f32, rect.top()), Vec2::new(w, h)).shrink(2.0);
        let resp = ui.interact(r, base.id.with(("caps", i)), Sense::click());
        let on = *value == *v;
        if on {
            crate::theme::capsule_knob(ui.painter(), r, pal, false);
        } else if resp.hovered() {
            ui.painter().rect_filled(r, egui::CornerRadius::same((r.height() / 2.0) as u8), pal.hover);
        }
        let col = if on { pal.ink } else { pal.muted };
        // Each letter on the line the others stand on: the small capitals as tall as a lower-case
        // letter, the capitals as tall as a capital.
        let parts: [(&str, f32); 2] = match v {
            Caps::Normal => [("A", big), ("a", big)],
            Caps::All => [("A", big), ("A", big)],
            Caps::Small => [("A", big), ("A", small)],
            Caps::AllSmall => [("A", small), ("A", small)],
        };
        let galleys: Vec<_> = parts.iter().map(|(t, s)| ui.painter().layout_no_wrap(t.to_string(), FontId::proportional(*s), col)).collect();
        let total: f32 = galleys.iter().map(|g| g.size().x).sum::<f32>() + 0.5;
        // The line the letters stand on: the big letters' baseline, centred in the segment.
        let base_y = r.center().y + big * 0.36;
        let mut x = r.center().x - total / 2.0;
        for g in galleys {
            // Where its baseline is in its galley.
            let baseline = g.rows.first().and_then(|row| row.row.glyphs.first().map(|gl| row.pos.y + gl.pos.y)).unwrap_or(g.size().y * 0.8);
            let gw = g.size().x;
            ui.painter().galley(Pos2::new(x, base_y - baseline), g, col);
            x += gw + 0.5;
        }
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, *tip));
        let resp = resp.tip(*tip);
        if resp.clicked() && !on {
            *value = *v;
            changed = true;
        }
    }
    changed
}

/// Three values side by side (minimum, desired, maximum).
fn triple(ui: &mut egui::Ui, v: &mut [f64; 3], range: std::ops::RangeInclusive<f64>) {
    for x in v.iter_mut() {
        crate::theme::num_field!(ui, x, range.clone(), ui.add(crate::units::Num::new(x).range(range.clone()).speed(0.5).max_decimals(0).suffix("%")));
    }
}

/// The character fields that differ between `a` and `b`, put on `f`.
pub(crate) fn char_changes(a: &CharFmt, b: &CharFmt, f: &mut CharFmt) {
    macro_rules! take {
        ($($x:ident),*) => {
            $( if a.$x != b.$x { f.$x = b.$x.clone(); } )*
        };
    }
    take!(family, style, size, color, tracking, baseline, underline, strike, caps, position, kerning, kern, hscale, vscale, skew, lang, nobreak, highlight, under, strike_opts, link);
    // OpenType features one by one, so mixed text keeps what wasn't touched.
    macro_rules! take_ot {
        ($($x:ident),*) => {
            $( if a.ot.$x != b.ot.$x { f.ot.$x = b.ot.$x.clone(); } )*
        };
    }
    take_ot!(liga, dlig, calt, swsh, frac, ordn, zero, salt, figures);
    if a.ot.ss != b.ot.ss {
        let changed = a.ot.ss ^ b.ot.ss;
        f.ot.ss = (f.ot.ss & !changed) | (b.ot.ss & changed);
    }
}

/// The paragraph fields that differ between `a` and `b`, put on `p`.
pub(crate) fn para_changes(a: &ParaFmt, b: &ParaFmt, p: &mut ParaFmt) {
    macro_rules! take {
        ($($x:ident),*) => {
            $( if a.$x != b.$x { p.$x = b.$x.clone(); } )*
        };
    }
    take!(align, first_indent, left_indent, right_indent, last_indent, space_before, space_after, leading, drop_lines, drop_chars, list, hyphenate, keep_next, keep_together, keep_start, start, hyph, justify, composer, rule_above, rule_below, shading, tabs, tab_every, list_style, hang, list_level, restart, grid, border, nested, grep);
}

impl App {
    pub(crate) fn panel_character(&mut self, ui: &mut egui::Ui) {
        // Lengths of text show in the document's text unit.
        let unit = self.tab().map(|t| t.doc.units.text).unwrap_or(crate::model::Unit::Pt);
        crate::units::scope(unit, || self.panel_character_body(ui))
    }

    fn panel_character_body(&mut self, ui: &mut egui::Ui) {
        // A chart's, a diagram's, a table's or a formula's text chosen (src/unify.rs).
        if self.host_character(ui) {
            return;
        }
        let cf = self.current_char_fmt();
        let mut v = cf.clone();
        let before = NO_COLOR_ROW.with(|c| c.replace(true));
        let picked = self.char_fields(ui, &mut v);
        NO_COLOR_ROW.with(|c| c.set(before));
        if let Some((fam, sty)) = picked {
            self.format_text("Fuente", &move |f| {
                f.family = fam.clone();
                f.style = sty.clone();
            });
            return;
        }
        if v != cf {
            // Manual kerning at a caret goes between the two letters there.
            let kern_only = v.kern != cf.kern && { let mut a = cf.clone(); a.kern = v.kern; a == v };
            if kern_only && self.tab().and_then(|t| t.text.as_ref()).is_some_and(|te| !te.has_sel()) {
                let k = v.kern;
                self.format_before_caret("Interletraje", &move |f| f.kern = k);
            } else {
                let (a, b) = (cf.clone(), v.clone());
                self.format_text("Carácter", &move |f| char_changes(&a, &b, f));
            }
        }
    }

    /// The Character panel's fields on `v` (also the paragraph style window's): a font chosen in
    /// the list comes back on its own.
    pub(crate) fn char_fields(&mut self, ui: &mut egui::Ui, v: &mut CharFmt) -> Option<(String, String)> {
        let pal = self.pal;
        let cf = v.clone();
        let mut picked = None;
        // The font row's place, kept at the top; it's drawn after the rest (see the end).
        let font_row = ui.allocate_exact_size(egui::vec2(ui.available_width(), 24.0), egui::Sense::hover()).0;
        // Each number with a chevron after it that lists its usual values, in one box
        // (src/presetfield.rs); every box of the rows as wide and as tall as the others, lined up
        // at the right (asked for on 2026-12-27).
        use crate::theme::{box_combo, box_num, box_num_before_chevron};
        row(ui, "Tamaño", |ui| {
            if let Some(x) = crate::presetfield::sizes(ui, v.size, |ui| box_num_before_chevron(ui, |ui| num(ui, &mut v.size, 1.0..=1296.0, " pt"))) {
                v.size = x;
            }
        });
        row_n(ui, "Interletraje", 2, |ui| {
            box_combo("kerning").selected_text(match v.kerning {
                Kerning::None => "Ninguno",
                Kerning::Optical => "Óptico",
                Kerning::Metrics => "Métrico",
            }).show_ui(ui, |ui| {
                ui.selectable_value(&mut v.kerning, Kerning::Metrics, "Métrico").tip("Los pares de la fuente");
                ui.selectable_value(&mut v.kerning, Kerning::Optical, "Óptico").tip("Calculado con la forma de las letras");
                ui.selectable_value(&mut v.kerning, Kerning::None, "Ninguno");
            });
            if let Some(x) = crate::presetfield::kerns(ui, v.kern, |ui| box_num_before_chevron(ui, |ui| ui.add(crate::units::Num::new(&mut v.kern).range(-500.0..=1000.0).speed(1.0).max_decimals(0))).tip("Interletraje manual tras la letra (milésimas de eme): con el cursor entre dos letras, solo ese par")) {
                v.kern = x;
            }
        });
        row(ui, "Espaciado", |ui| {
            if let Some(x) = crate::presetfield::tracking(ui, v.tracking, |ui| box_num_before_chevron(ui, |ui| ui.add(crate::units::Num::new(&mut v.tracking).range(-500.0..=2000.0).speed(1.0).max_decimals(0))).tip("Milésimas de eme entre todas las letras")) {
                v.tracking = x;
            }
        });
        row_n(ui, "Escala H / V", 2, |ui| {
            box_num(ui, |ui| ui.add(crate::units::Num::new(&mut v.hscale).range(1.0..=1000.0).speed(0.5).max_decimals(1).suffix("%"))).tip("Escala horizontal");
            box_num(ui, |ui| ui.add(crate::units::Num::new(&mut v.vscale).range(1.0..=1000.0).speed(0.5).max_decimals(1).suffix("%"))).tip("Escala vertical");
        });
        row(ui, "Línea base", |ui| {
            if let Some(x) = crate::presetfield::baselines(ui, v.baseline, |ui| box_num_before_chevron(ui, |ui| num(ui, &mut v.baseline, -200.0..=200.0, " pt"))) {
                v.baseline = x;
            }
        });
        row(ui, "Inclinación", |ui| {
            box_num(ui, |ui| ui.add(crate::units::Num::new(&mut v.skew).range(-60.0..=60.0).speed(0.2).max_decimals(1).suffix("°"))).tip("Cursiva falsa: inclina las letras");
        });
        if !NO_COLOR_ROW.with(|c| c.get()) {
            row(ui, "Color", |ui| {
                crate::colorui::edit(ui, &mut v.color);
            });
        }
        // Its colour well is always there (dimmed while the highlight is off); the one last used
        // comes back when it's turned on again.
        row(ui, "Resaltado", |ui| {
            let kept = egui::Id::unique("char-highlight-colour");
            let mut on = v.highlight.is_some();
            let mut c = v.highlight.or_else(|| ui.data(|d| d.get_temp::<Rgba>(kept))).unwrap_or(Rgba::hex(0xFFF176));
            if crate::theme::checkbox(ui, &mut on, "").tip("Un color detrás de las letras, como un rotulador").changed() {
                v.highlight = on.then_some(c);
            }
            ui.add_enabled_ui(on, |ui| {
                if crate::colorui::edit(ui, &mut c) {
                    v.highlight = Some(c);
                }
            });
            if on {
                ui.data_mut(|d| d.insert_temp(kept, c));
            }
        });
        row(ui, "Idioma", |ui| {
            let code = if v.lang.is_empty() { "es".to_string() } else { v.lang.clone() };
            let name = LANGS.iter().find(|(c, _)| *c == code).map(|(_, n)| *n).unwrap_or("Español");
            box_combo("lang").selected_text(name).show_ui(ui, |ui| {
                for (c, n) in LANGS {
                    if ui.selectable_label(code == c, n).clicked() {
                        v.lang = c.to_string();
                    }
                }
            });
        });
        let w = ui.available_width();
        // What a mode's object can't keep is dimmed (unify.rs).
        let more = crate::unify::takes("Más");
        ui.add_enabled_ui(more, |ui| caps_buttons(ui, &pal, &mut v.caps, w));
        ui.add_enabled_ui(more, |ui| crate::theme::segmented(ui, &pal, &mut v.position, &[(0i8, "Normal"), (1i8, "Superíndice"), (-1i8, "Subíndice")], w));
        ui.add_enabled_ui(more, |ui| ui.horizontal_wrapped(|ui| {
            crate::theme::checkbox(ui, &mut v.underline, "Subrayado");
            crate::theme::checkbox(ui, &mut v.strike, "Tachado");
            crate::theme::checkbox(ui, &mut v.nobreak, "No separar").tip("Nunca se parte al final de una línea");
        }));
        // OpenType: what the font offers is listed with its stylistic sets.
        let font = self.fonts.face(&cf.family, &cf.style);
        ui.add_enabled_ui(more, |ui| fold_section(ui, &pal, "char-ot", "Tipografía (OpenType)", false, |ui| {
            let has = |t: &[u8; 4]| font.as_ref().map(|f| f.has_feature(t)).unwrap_or(true);
            let tick = |ui: &mut egui::Ui, on: &mut bool, label: &str, tag: &[u8; 4]| {
                let offered = has(tag);
                ui.add_enabled_ui(offered || *on, |ui| crate::theme::checkbox(ui, on, label)).response.tip(if offered { "La fuente lo ofrece" } else { "Esta fuente no lo tiene" });
            };
            tick(ui, &mut v.ot.liga, "Ligaduras estándar", b"liga");
            tick(ui, &mut v.ot.dlig, "Ligaduras discrecionales", b"dlig");
            tick(ui, &mut v.ot.calt, "Alternativas contextuales", b"calt");
            tick(ui, &mut v.ot.swsh, "Rasgos (swash)", b"swsh");
            tick(ui, &mut v.ot.salt, "Alternativas estilísticas", b"salt");
            tick(ui, &mut v.ot.frac, "Fracciones", b"frac");
            tick(ui, &mut v.ot.ordn, "Ordinales", b"ordn");
            tick(ui, &mut v.ot.zero, "Cero barrado", b"zero");
            row(ui, "Cifras", |ui| {
                let names = [(Figures::Default, "Predeterminadas"), (Figures::TabularLining, "Tabulares de caja alta"), (Figures::ProportionalOldstyle, "Elzevirianas proporcionales"), (Figures::ProportionalLining, "Proporcionales de caja alta"), (Figures::TabularOldstyle, "Elzevirianas tabulares")];
                let shown = names.iter().find(|(f, _)| *f == v.ot.figures).map(|(_, n)| *n).unwrap_or("Predeterminadas");
                crate::theme::box_combo("figures").selected_text(shown).show_ui(ui, |ui| {
                    for (f, n) in names {
                        ui.selectable_value(&mut v.ot.figures, f, n);
                    }
                });
            });
            // The font's stylistic sets.
            let sets: Vec<u32> = (0..20u32).filter(|i| font.as_ref().map(|f| f.has_feature(format!("ss{:02}", i + 1).as_bytes().try_into().unwrap_or(&[0; 4]))).unwrap_or(false)).collect();
            if sets.is_empty() {
                small_label(ui, &pal, "Esta fuente no tiene conjuntos estilísticos.");
            } else {
                ui.label(RichText::new("Conjuntos estilísticos").size(11.0).color(pal.muted));
                ui.horizontal_wrapped(|ui| {
                    for i in sets {
                        let mut on = v.ot.ss & (1 << i) != 0;
                        if ui.toggle_value(&mut on, format!("{:02}", i + 1)).changed() {
                            v.ot.ss ^= 1 << i;
                        }
                    }
                });
            }
        }));
        // Underline and strikethrough options.
        ui.add_enabled_ui(more, |ui| fold_section(ui, &pal, "char-lines", "Subrayado y tachado", false, |ui| {
            for (title, o) in [("Subrayado", &mut v.under), ("Tachado", &mut v.strike_opts)] {
                ui.label(RichText::new(title).size(11.0).color(pal.muted));
                row(ui, "Grosor", |ui| {
                    num_box(ui, &mut o.weight, 0.0..=100.0, " pt").tip("0: el de la fuente");
                });
                row(ui, "Desplazamiento", |ui| {
                    num_box(ui, &mut o.offset, -100.0..=100.0, " pt");
                });
                row(ui, "Color", |ui| {
                    let mut own = o.color.is_some();
                    if crate::theme::checkbox(ui, &mut own, "").tip("Sin marcar: el color del texto").changed() {
                        o.color = own.then_some(v.color);
                    }
                    // Its well always there (dimmed while it's the text's colour).
                    let mut c = o.color.unwrap_or(v.color);
                    if ui.add_enabled_ui(own, |ui| crate::colorui::edit(ui, &mut c)).inner {
                        o.color = Some(c);
                    }
                });
                crate::theme::checkbox(ui, &mut o.double, "Doble");
            }
        }));
        // The font row, drawn last into its place: its family and style lists are the panel's
        // last controls, so nothing under them answers for them (Accessibility's hit test, which
        // font managers such as YA! Font use to pick a style, goes by that order).
        ui.scope_builder(egui::UiBuilder::new().max_rect(font_row).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
            picked = self.font_picker(ui, &cf);
        });
        picked
    }

    pub(crate) fn panel_paragraph(&mut self, ui: &mut egui::Ui) {
        // Lengths of text show in the document's text unit.
        let unit = self.tab().map(|t| t.doc.units.text).unwrap_or(crate::model::Unit::Pt);
        crate::units::scope(unit, || self.panel_paragraph_body(ui))
    }

    fn panel_paragraph_body(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        if self.host_paragraph(ui) {
            return;
        }
        let Some((pf, _)) = self.current_para() else {
            crate::theme::empty_state(ui, &pal, "Sin texto elegido", "Haz clic en un texto o selecciona un marco de texto.");
            return;
        };
        let mut v = pf.clone();
        self.para_fields(ui, &mut v);
        if v != pf {
            let (a, b) = (pf.clone(), v.clone());
            self.format_para("Párrafo", &move |p| para_changes(&a, &b, p));
        }
    }

    /// The Paragraph panel's fields on `v` (also the paragraph style window's).
    pub(crate) fn para_fields(&mut self, ui: &mut egui::Ui, v: &mut ParaFmt) {
        let pal = self.pal;
        let char_styles: Vec<String> = self.tab().map(|t| t.doc.char_styles.iter().map(|c| c.name.clone()).collect()).unwrap_or_default();
        // Alignment: all nine as buttons with their icons, as layout applications show them
        // (asked for on 2026-12-27): left, centre, right; justified with the last line at the
        // left, centred, at the right, or justified too; towards the spine and away from it.
        let aligns = [
            ("text-align-start", Align::Left, "Alinear a la izquierda"),
            ("text-align-center", Align::Center, "Centrar"),
            ("text-align-end", Align::Right, "Alinear a la derecha"),
            ("text-justify-left", Align::Justify, "Justificar con la última línea a la izquierda"),
            ("text-justify-center", Align::JustifyCenter, "Justificar con la última línea centrada"),
            ("text-justify-right", Align::JustifyRight, "Justificar con la última línea a la derecha"),
            ("text-justify-all", Align::JustifyAll, "Justificar todas las líneas"),
            ("text-to-spine", Align::ToSpine, "Alinear hacia el lomo"),
            ("text-from-spine", Align::AwayFromSpine, "Alinear lejos del lomo"),
        ];
        let room = ui.available_width();
        ui.horizontal(|ui| {
            // Close together, all of one size, so the row fits the palette kept in the narrower
            // sidebar too.
            ui.spacing_mut().item_spacing.x = 2.0;
            let size = ((room - 8.0 * 2.0) / 9.0).floor().clamp(20.0, 28.0);
            for (k, (icon, a, tip)) in aligns.iter().enumerate() {
                if k == 3 || k == 7 {
                    // A little room between the groups.
                    ui.add_space(((room - 9.0 * size - 8.0 * 2.0) / 2.0).clamp(0.0, 6.0));
                }
                // A mode's object keeps only some alignments (unify.rs).
                if ui.add_enabled_ui(crate::unify::takes_align(*a), |ui| icon_button(ui, &pal, icon, size, v.align == *a, tip)).inner.clicked() {
                    v.align = *a;
                }
            }
        });
        // Every box of the rows as wide and as tall as the others, lined up at the right (asked for
        // on 2026-12-27).
        row(ui, "Sangría izquierda", |ui| {
            num_box(ui, &mut v.left_indent, 0.0..=500.0, " pt");
        });
        row(ui, "Sangría derecha", |ui| {
            num_box(ui, &mut v.right_indent, 0.0..=500.0, " pt");
        });
        row(ui, "Primera línea", |ui| {
            num_box(ui, &mut v.first_indent, -200.0..=500.0, " pt");
        });
        row(ui, "Última línea", |ui| {
            num_box(ui, &mut v.last_indent, 0.0..=500.0, " pt").tip("Sangría derecha de la última línea");
        });
        let mut auto = matches!(v.leading, Leading::Auto(_));
        let mut val = match v.leading {
            Leading::Auto(p) | Leading::Fixed(p) => p,
        };
        row(ui, "Interlineado", |ui| {
            // The chevron lists «Auto», the percentages (while the field is in %) and the leadings
            // (no checkbox of its own for «Auto» since 2026-12-27: the list has it).
            let was_auto = auto;
            let (now_auto, now_val) = (auto, val);
            let field = |ui: &mut egui::Ui| crate::theme::box_num_before_chevron(ui, |ui| ui.add(crate::units::Num::new(&mut val).range(1.0..=1000.0).speed(0.2).max_decimals(1).suffix(if now_auto { " %" } else { " pt" })));
            match crate::presetfield::leadings(ui, now_auto, now_val, field) {
                Some(crate::presetfield::LeadingPick::Auto) if !was_auto => {
                    auto = true;
                    val = 120.0;
                }
                Some(crate::presetfield::LeadingPick::Percent(p)) => {
                    auto = true;
                    val = p;
                }
                Some(crate::presetfield::LeadingPick::Points(p)) => {
                    auto = false;
                    val = p;
                }
                _ => {}
            }
        });
        v.leading = if auto { Leading::Auto(val) } else { Leading::Fixed(val) };
        row(ui, "Espacio antes", |ui| {
            num_box(ui, &mut v.space_before, 0.0..=500.0, " pt");
        });
        row(ui, "Espacio después", |ui| {
            num_box(ui, &mut v.space_after, 0.0..=500.0, " pt");
        });
        row_n(ui, "Capitular", 2, |ui| {
            int_box(ui, &mut v.drop_lines, 0..=10, " líneas");
            int_box(ui, &mut v.drop_chars, 0..=10, " letras");
        });
        // Lists: bullets (their mark) or numbers (style, separator, start), and the mark's room.
        let w = ui.available_width();
        ui.add_enabled_ui(crate::unify::takes("Lista"), |ui| crate::theme::segmented(ui, &pal, &mut v.list, &[(ListKind::None, "Sin lista"), (ListKind::Bullet, "• Viñetas"), (ListKind::Number, "1. Números")], w));
        match v.list {
            ListKind::Bullet => {
                // The marks side by side in their capsule, as wide as the card (seven buttons in a
                // row ran past it).
                let bullets = ["•", "–", "▪", "◦", "✓", "★", "→"];
                let mut b = bullets.iter().position(|b| *b == v.list_style.bullet).unwrap_or(usize::MAX);
                let opts: Vec<(usize, &str)> = bullets.iter().enumerate().map(|(i, s)| (i, *s)).collect();
                ui.add_enabled_ui(crate::unify::takes("Viñeta"), |ui| {
                    if crate::theme::segmented(ui, &pal, &mut b, &opts, w) {
                        if let Some(s) = bullets.get(b) {
                            v.list_style.bullet = s.to_string();
                        }
                    }
                });
            }
            ListKind::Number => {
                row(ui, "Números", |ui| {
                    let names = [(NumStyle::Arabic, "1, 2, 3"), (NumStyle::LowerAlpha, "a, b, c"), (NumStyle::UpperAlpha, "A, B, C"), (NumStyle::LowerRoman, "i, ii, iii"), (NumStyle::UpperRoman, "I, II, III")];
                    let shown = names.iter().find(|(s, _)| *s == v.list_style.numbers).map(|(_, n)| *n).unwrap_or("1, 2, 3");
                    crate::theme::box_combo("numstyle").selected_text(shown).show_ui(ui, |ui| {
                        for (s, n) in names {
                            ui.selectable_value(&mut v.list_style.numbers, s, n);
                        }
                    });
                });
                row(ui, "Tras el número", |ui| {
                    ui.add_sized([crate::theme::BOX_W, crate::theme::BOX_H], egui::TextEdit::singleline(&mut v.list_style.sep).align(egui::Align2::CENTER_CENTER)).tip("Lo que sigue al número: «.», «)», «.-»…");
                });
                row(ui, "Empieza en", |ui| {
                    int_box(ui, &mut v.list_style.start, 1..=9999, "");
                });
            }
            ListKind::None => {}
        }
        if v.list != ListKind::None {
            row(ui, "Sangría de la marca", |ui| {
                num_box(ui, &mut v.list_style.indent, 0.0..=200.0, " pt").tip("0: según el tamaño del texto");
            });
            row(ui, "Nivel", |ui| {
                let mut lv = v.list_level + 1;
                if int_box(ui, &mut lv, 1..=9, "").changed() {
                    v.list_level = lv.clamp(1, 9) - 1;
                }
            });
            if v.list == ListKind::Number {
                ui.horizontal_wrapped(|ui| {
                    crate::theme::checkbox(ui, &mut v.list_style.chain, "Con los niveles superiores").tip("1.1, 1.2, 1.2.1…");
                    crate::theme::checkbox(ui, &mut v.restart, "Reiniciar la numeración");
                });
            }
        }
        // The rest, dimmed for a mode's object (its paragraphs keep no more; unify.rs).
        if !crate::unify::takes("Más") {
            ui.disable();
        }
        ui.horizontal_wrapped(|ui| {
            crate::theme::checkbox(ui, &mut v.hyphenate, "Separación de sílabas");
            crate::theme::checkbox(ui, &mut v.hang, "Puntuación colgante").tip("Comillas, guiones y puntos quedan fuera del margen (alineación óptica)");
        });
        fold_section(ui, &pal, "para-hyph", "Separación de sílabas", false, |ui| {
            row(ui, "Palabras de", |ui| {
                int_box(ui, &mut v.hyph.min_word, 2..=30, " letras o más");
            });
            row(ui, "Tras las primeras", |ui| {
                int_box(ui, &mut v.hyph.before, 1..=10, " letras");
            });
            row(ui, "Antes de las últimas", |ui| {
                int_box(ui, &mut v.hyph.after, 1..=10, " letras");
            });
            row(ui, "Guiones seguidos", |ui| {
                crate::theme::box_num(ui, |ui| ui.add(crate::units::Num::new(&mut v.hyph.limit).range(0..=20).custom_formatter(|x, _| if x < 1.0 { "sin límite".into() } else { format!("{x:.0} como máximo") })));
            });
            crate::theme::checkbox(ui, &mut v.hyph.caps, "Separar palabras en mayúsculas");
        });
        fold_section(ui, &pal, "para-just", "Justificación", false, |ui| {
            ui.label(RichText::new("Mínimo · deseado · máximo").size(11.0).color(pal.muted));
            row(ui, "Entre palabras", |ui| triple(ui, &mut v.justify.word, 0.0..=1000.0));
            row(ui, "Entre letras", |ui| triple(ui, &mut v.justify.letter, -100.0..=500.0));
            row(ui, "Escala de glifos", |ui| triple(ui, &mut v.justify.glyph, 50.0..=200.0));
            row(ui, "Una sola palabra", |ui| {
                let names = [(Align::Left, "A la izquierda"), (Align::Center, "Al centro"), (Align::Right, "A la derecha"), (Align::Justify, "Justificada")];
                let shown = names.iter().find(|(a, _)| *a == v.justify.single).map(|(_, n)| *n).unwrap_or("A la izquierda");
                crate::theme::box_combo("single-word").selected_text(shown).show_ui(ui, |ui| {
                    for (a, n) in names {
                        ui.selectable_value(&mut v.justify.single, a, n);
                    }
                });
            });
            let w = ui.available_width();
            ui.label(RichText::new("Composición").size(11.0).color(pal.muted));
            crate::theme::segmented(ui, &pal, &mut v.composer, &[(Composer::Paragraph, "De párrafo"), (Composer::SingleLine, "Línea a línea")], w);
        });
        fold_section(ui, &pal, "para-tabs", "Tabulaciones", false, |ui| {
            let mut del = None;
            for (i, t) in v.tabs.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    num(ui, &mut t.pos, 0.0..=5000.0, " pt");
                    let names = [(TabAlign::Left, "Izq."), (TabAlign::Center, "Centro"), (TabAlign::Right, "Der."), (TabAlign::Decimal, "Decimal")];
                    let shown = names.iter().find(|(a, _)| *a == t.align).map(|(_, n)| *n).unwrap_or("Izq.");
                    crate::theme::combo(("tab-align", i)).width(64.0).selected_text(shown).show_ui(ui, |ui| {
                        for (a, n) in names {
                            ui.selectable_value(&mut t.align, a, n);
                        }
                    });
                    ui.add(egui::TextEdit::singleline(&mut t.leader).desired_width(26.0).hint_text("…")).tip("Relleno: «.» para puntos");
                    if icon_button(ui, &pal, "minus", 20.0, false, "Quitar la tabulación").clicked() {
                        del = Some(i);
                    }
                });
            }
            if let Some(i) = del {
                v.tabs.remove(i);
            }
            ui.horizontal(|ui| {
                if ui.button("+ Tabulación").clicked() {
                    let next = v.tabs.iter().map(|t| t.pos).fold(0.0, f64::max) + 72.0;
                    v.tabs.push(TabStop { pos: next, align: TabAlign::Left, leader: String::new() });
                }
                ui.label(RichText::new("Por defecto cada").size(11.0).color(pal.muted));
                num(ui, &mut v.tab_every, 4.0..=500.0, " pt");
            });
        });
        fold_section(ui, &pal, "para-rules", "Filetes, sombreado y borde", false, |ui| {
            for (title, rule) in [("Filete superior", &mut v.rule_above), ("Filete inferior", &mut v.rule_below)] {
                let mut on = rule.is_some();
                if crate::theme::checkbox(ui, &mut on, title).changed() {
                    *rule = on.then(ParaRule::default);
                }
                if let Some(r) = rule {
                    row_n(ui, "Grosor · color", 2, |ui| {
                        num_box(ui, &mut r.weight, 0.1..=50.0, " pt");
                        crate::colorui::stroke_fields(true, || crate::colorui::edit(ui, &mut r.color));
                    });
                    row(ui, "Desplazamiento", |ui| {
                        num_box(ui, &mut r.offset, -100.0..=200.0, " pt");
                    });
                    row_n(ui, "Sangrías", 2, |ui| {
                        num_box(ui, &mut r.left, -100.0..=500.0, " pt").tip("Izquierda");
                        num_box(ui, &mut r.right, -100.0..=500.0, " pt").tip("Derecha");
                    });
                    // Its style (asked for on 2026-12-27: what the paragraph decorations lacked).
                    line_style_row(ui, ("rule-style", title), &mut r.style);
                    crate::theme::checkbox(ui, &mut r.column, "Ancho de la columna (si no, del texto)");
                }
            }
            let mut on = v.shading.is_some();
            if crate::theme::checkbox(ui, &mut on, "Sombreado").changed() {
                v.shading = on.then(Shading::default);
            }
            if let Some(s) = &mut v.shading {
                row(ui, "Color", |ui| {
                    crate::colorui::edit(ui, &mut s.color);
                });
                four_sides(ui, "Margen", &mut s.pad, 0.0..=100.0);
                row(ui, "Esquinas", |ui| {
                    num_box(ui, &mut s.radius, 0.0..=100.0, " pt").tip("Su redondeo");
                });
                crate::theme::checkbox(ui, &mut s.text_width, "Ancho del texto (si no, de la columna)");
                crate::theme::checkbox(ui, &mut s.merge, "Unir con los párrafos vecinos").tip("Los párrafos seguidos con el mismo sombreado lo comparten, también el espacio entre ellos");
            }
            // Paragraph border: each side its own weight.
            let mut on = v.border.is_some();
            if crate::theme::checkbox(ui, &mut on, "Borde").changed() {
                v.border = on.then(ParaBorder::default);
            }
            if let Some(b) = &mut v.border {
                row(ui, "Color", |ui| {
                    crate::colorui::stroke_fields(true, || crate::colorui::edit(ui, &mut b.color));
                });
                four_sides(ui, "Grosor", &mut b.weight, 0.0..=50.0);
                line_style_row(ui, "border-style", &mut b.style);
                four_sides(ui, "Margen", &mut b.pad, 0.0..=100.0);
                row(ui, "Esquinas", |ui| {
                    num_box(ui, &mut b.radius, 0.0..=100.0, " pt").tip("Su redondeo (con el mismo grosor en los cuatro lados)");
                });
                crate::theme::checkbox(ui, &mut b.text_width, "Ancho del texto (si no, de la columna)");
                crate::theme::checkbox(ui, &mut b.merge, "Unir con los párrafos vecinos").tip("Los párrafos seguidos con el mismo borde quedan dentro de uno solo");
            }
        });
        fold_section(ui, &pal, "para-keep", "Opciones de conservación", false, |ui| {
            row(ui, "Con las siguientes", |ui| {
                int_box(ui, &mut v.keep_next, 0..=5, " líneas");
            });
            row(ui, "Al inicio, al menos", |ui| {
                int_box(ui, &mut v.keep_start, 0..=10, " líneas");
            });
            crate::theme::checkbox(ui, &mut v.keep_together, "Mantener todas las líneas juntas");
            row(ui, "Empieza", |ui| {
                let names = [(ParaStart::Anywhere, "En cualquier lugar"), (ParaStart::NextColumn, "En la columna siguiente"), (ParaStart::NextFrame, "En el marco siguiente"), (ParaStart::NextPage, "En el Lienzo siguiente"), (ParaStart::OddPage, "En el siguiente Lienzo impar"), (ParaStart::EvenPage, "En el siguiente Lienzo par")];
                let shown = names.iter().find(|(s, _)| *s == v.start).map(|(_, n)| *n).unwrap_or("En cualquier lugar");
                crate::theme::box_combo("para-start").selected_text(shown).show_ui(ui, |ui| {
                    for (s, n) in names {
                        ui.selectable_value(&mut v.start, s, n);
                    }
                });
            });
        });
        // The document's baseline grid.
        fold_section(ui, &pal, "para-grid", "Cuadrícula base", false, |ui| {
            let w = ui.available_width();
            crate::theme::segmented(ui, &pal, &mut v.grid, &[(GridAlign::None, "No alinear"), (GridAlign::All, "Todas las líneas"), (GridAlign::First, "Solo la primera")], w);
        });
        // Nested styles: character styles on the start.
        fold_section(ui, &pal, "para-nested", "Estilos anidados", false, |ui| {
            if char_styles.is_empty() {
                small_label(ui, &pal, "Crea un estilo de carácter para usarlo aquí.");
            }
            let mut del = None;
            for (i, ns) in v.nested.iter_mut().enumerate() {
                ui.horizontal_wrapped(|ui| {
                    crate::theme::combo(("nested-style", i)).width(92.0).selected_text(if ns.style.is_empty() { "[Ninguno]" } else { ns.style.as_str() }).show_ui(ui, |ui| {
                        ui.selectable_value(&mut ns.style, String::new(), "[Ninguno]");
                        for c in &char_styles {
                            ui.selectable_value(&mut ns.style, c.clone(), c);
                        }
                    });
                    crate::theme::combo(("nested-through", i)).width(56.0).selected_text(if ns.through { "hasta, incl." } else { "hasta" }).show_ui(ui, |ui| {
                        ui.selectable_value(&mut ns.through, true, "hasta, incluido");
                        ui.selectable_value(&mut ns.through, false, "hasta, sin incluir");
                    });
                    crate::theme::num_field!(ui, &mut ns.count, 1..=999, ui.add(crate::units::Num::new(&mut ns.count).range(1..=999)));
                    let units = [NestUnit::Words, NestUnit::Chars, NestUnit::Letters, NestUnit::Digits, NestUnit::Sentences, NestUnit::Tabs, NestUnit::Char(":".into())];
                    crate::theme::combo(("nested-unit", i)).width(74.0).selected_text(ns.unit.name()).show_ui(ui, |ui| {
                        for u in units {
                            let on = std::mem::discriminant(&u) == std::mem::discriminant(&ns.unit);
                            if ui.selectable_label(on, u.name()).clicked() && !on {
                                ns.unit = u;
                            }
                        }
                    });
                    if let NestUnit::Char(c) = &mut ns.unit {
                        ui.add(egui::TextEdit::singleline(c).desired_width(22.0)).tip("Los caracteres que lo terminan");
                    }
                    if icon_button(ui, &pal, "minus", 20.0, false, "Quitar").clicked() {
                        del = Some(i);
                    }
                });
            }
            if let Some(i) = del {
                v.nested.remove(i);
            }
            if ui.button("+ Estilo anidado").clicked() {
                v.nested.push(NestedStyle { style: char_styles.first().cloned().unwrap_or_default(), count: 1, unit: NestUnit::Words, through: true });
            }
        });
        // GREP styles: a character style on what a pattern finds.
        fold_section(ui, &pal, "para-grep", "Estilos GREP", false, |ui| {
            let mut del = None;
            for (i, gs) in v.grep.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    crate::theme::combo(("grep-style", i)).width(92.0).selected_text(if gs.style.is_empty() { "[Ninguno]" } else { gs.style.as_str() }).show_ui(ui, |ui| {
                        for c in &char_styles {
                            ui.selectable_value(&mut gs.style, c.clone(), c);
                        }
                    });
                    let ok = gs.pattern.is_empty() || crate::compose::grep_regex(&gs.pattern).is_some();
                    let w = (ui.available_width() - 30.0).max(60.0);
                    ui.add(egui::TextEdit::singleline(&mut gs.pattern).desired_width(w).hint_text("\\d+").text_color_opt((!ok).then_some(pal.warn))).tip(if ok { "Patrón (GREP): \\d+ cifras, [A-Z]+ mayúsculas, \\bpalabra\\b…" } else { "El patrón no es válido" });
                    if icon_button(ui, &pal, "minus", 20.0, false, "Quitar").clicked() {
                        del = Some(i);
                    }
                });
            }
            if let Some(i) = del {
                v.grep.remove(i);
            }
            if ui.button("+ Estilo GREP").clicked() {
                v.grep.push(GrepStyle { style: char_styles.first().cloned().unwrap_or_default(), pattern: String::new() });
            }
        });
    }
}
