//! Las pruebas de Deck, Font, Pack y AI de este trabajo: ganchos de YADESIGN_TEST=m2-… que
//! preparan cada modo para las capturas de pantalla (una por novedad), sin enviar nada a ningún
//! servicio. Se llaman desde `fn ui` (app.rs) con una línea; las comprobaciones de --selftest
//! están en cada módulo (`selftest_checks`) y se reúnen en `selftest_checks` de aquí.

use crate::app::{App, DocTab, Persona};
use crate::model::*;

/// El gancho pedido (lo que sigue a «m2-»), si lo hay.
fn hook() -> Option<String> {
    std::env::var("YADESIGN_TEST").ok().and_then(|t| t.strip_prefix("m2-").map(str::to_string))
}

/// Un documento de Draw con un texto y un rectángulo (el material de las pruebas de AI).
fn ai_document(fonts: &crate::text::FontDb) -> DocTab {
    let mut doc = crate::sample::new_document(&crate::sample::NewDoc {
        title: "Con el asistente".into(),
        kind: DocKind::Vector,
        w: 595.0,
        h: 842.0,
        pages: 1,
        facing: false,
        margins: 36.0,
        columns: 1,
        gutter: 12.0,
        bleed: 0.0,
        dpi: 300.0,
        unit: Unit::Mm,
        color: ColorMode::Cmyk,
        profile: None,
        transparent: false,
    });
    let cf = CharFmt { size: 22.0, ..Default::default() };
    let paras = vec![
        Para::new("Bienvenida a YA! Design: ilustracion, maquetacion e imagen en una sola aplicacion.", "[Párrafo básico]", cf.clone(), ParaFmt::default()),
    ];
    let (t, _) = crate::sample::text_node(&mut doc, "Título", 48.0, 96.0, 480.0, 90.0, paras, 1);
    let rid = doc.new_id();
    let rect = Node::new(rid, "Fondo azul", Kind::Shape(ShapeData { geom: Geom::Rect { w: 480.0, h: 160.0, r: 8.0, rc: None, ck: None }, fill: Paint::Solid(Rgba::hex(0x2E5B8A)), stroke: StrokeStyle::default(), xf: Xf::translate(48.0, 220.0), frame: false }));
    let tid = t.id;
    let mut tab = DocTab::new(doc, None);
    tab.insert(0, rect);
    tab.insert(0, t);
    tab.sel = vec![tid];
    tab.relayout(fonts);
    tab.need_fit = true;
    tab
}

impl App {
    /// Cada cuadro: los ganchos YADESIGN_TEST=m2-… de las capturas (ver arriba).
    pub(crate) fn modulos2_test_step(&mut self, _ctx: &eframe::egui::Context) {
        let Some(h) = hook() else { return };
        let n = self.frame_no;
        if h.starts_with("ai") {
            self.m2_ai_step(&h, n);
        }
        if h.starts_with("deck") {
            self.m2_deck_step(&h, n);
        }
        if h.starts_with("pack") {
            self.m2_pack_step(&h, n);
        }
        if h.starts_with("font") {
            self.m2_font_step(&h, n);
        }
        // The requests of 26 December (src/pedidos1226.rs).
        if h.starts_with("p1226") {
            self.p1226_step(&h, n);
        }
    }

    /// Deck: the sample with six named views, notes and times; then the strip of views, the
    /// presenter's console, the overview or the black screen.
    fn m2_deck_step(&mut self, h: &str, n: u64) {
        match n {
            8 => {
                self.docs.clear();
                self.open_sample(Persona::Deck);
                self.set_persona(Persona::Deck);
                self.set_tool(crate::tools::Tool::Deck);
                if let Some(d) = self.tab_mut().and_then(|t| t.doc.deck.as_deref_mut()) {
                    let base = d.frames.clone();
                    let names = ["Portada", "El problema", "La idea", "Cómo funciona", "Resultados", "Gracias"];
                    d.frames = names
                        .iter()
                        .enumerate()
                        .map(|(i, name)| {
                            let mut f = base[i % base.len()].clone();
                            f.name = name.to_string();
                            f.cx += 14.0 * i as f64;
                            f.notes = format!("«{name}»: decir lo importante en dos frases y esperar las preguntas.\nEnseñar el ejemplo antes de pasar a la vista siguiente.");
                            f
                        })
                        .collect();
                    d.auto_default = 8.0;
                    d.plan_minutes = 10.0;
                    d.html_notes = true;
                }
                self.deck_sel = Some(2);
            }
            // m2-deck-mano: Mano with a view chosen and its top layer chosen in «Capas»: that
            // layer moved through the view (2026-12-26).
            40 if h == "deck-mano" => {
                self.set_tool(crate::tools::Tool::Hand);
                let top = self.tab().and_then(|t| t.doc.pages.get(t.page)).and_then(|pg| pg.layers.last()).map(|l| l.id);
                crate::deckview::choose_layer(top);
                if let Some(t) = self.tab() {
                    let page = t.page;
                    let p = kurbo::Point::new(200.0, 200.0);
                    if self.deck_press(page, p, false) {
                        let ai = self.active;
                        let pos = crate::canvas::page_to_screen(&self.docs[ai], self.canvas_rect, page, p);
                        let to = pos + eframe::egui::vec2(-120.0, -40.0);
                        let moved = match &self.drag {
                            crate::tools::Drag::DeckLayer { index, layer, start, dx, dy } => Some((*index, *start, Some((*layer, *dx, *dy)), (0.0, 0.0))),
                            crate::tools::Drag::DeckPan { index, start, cx, cy } => Some((*index, *start, None, (*cx, *cy))),
                            _ => None,
                        };
                        if let Some((index, start, layer, cam)) = moved {
                            self.deck_viewer_drag(index, to, start, layer, cam);
                        }
                        self.drag = crate::tools::Drag::None;
                    }
                }
            }
            // m2-deck-efecto / m2-deck-transicion: a layer's effect («Fundido a negro») or a view's
            // transition (Desleído de tinta) just chosen, playing in the view (2026-12-26); with
            // YADESIGN_PREVIEW_AT=<seconds> the picture of that moment of it.
            40 if h == "deck-efecto" || h == "deck-transicion" => {
                self.set_tool(crate::tools::Tool::Deck);
                let top = self.tab().and_then(|t| t.doc.pages.get(t.page)).and_then(|pg| pg.layers.last()).map(|l| (l.id, l.visible));
                crate::deckview::choose_layer(top.map(|t| t.0));
                let effect = h == "deck-efecto";
                if let Some(f) = self.tab_mut().and_then(|t| t.doc.deck.as_deref_mut()).and_then(|d| d.frames.get_mut(2)) {
                    if effect {
                        if let Some((id, shown)) = top {
                            f.layer_mut(id, shown).effect = crate::deck::LayerFx::FadeBlack;
                        }
                    } else {
                        f.transition = crate::deck::Transition::Ink;
                        f.duration = 2.0;
                    }
                }
                if let Some(t) = self.tab_mut() {
                    t.touch();
                }
                crate::deckview::preview(2, 0.0, !effect);
            }
            // m2-deck-show: the presentation itself, in this window (as where there's one window),
            // its view's layers coming in with effects of their own.
            40 if h == "deck-show" => {
                if let Some(d) = self.tab_mut().and_then(|t| t.doc.deck.as_deref_mut()) {
                    for f in &mut d.frames {
                        f.transition = crate::deck::Transition::Cut;
                    }
                }
                let ids: Vec<(u64, bool)> = self.tab().and_then(|t| t.doc.pages.first()).map(|pg| pg.layers.iter().map(|l| (l.id, l.visible)).collect()).unwrap_or_default();
                if let Some(f) = self.tab_mut().and_then(|t| t.doc.deck.as_deref_mut()).and_then(|d| d.frames.get_mut(2)) {
                    for (k, (id, shown)) in ids.iter().enumerate() {
                        f.layer_mut(*id, *shown).effect = if k % 2 == 0 { crate::deck::LayerFx::Spin } else { crate::deck::LayerFx::FromLeft };
                    }
                }
                self.deck_start(2);
                if let Some(s) = self.deck_show.as_mut() {
                    s.more.window = false;
                    s.more.presenter = false;
                }
            }
            40 => {
                let start = match h {
                    "deck-console" => 1,
                    "deck-overview" | "deck-black" => 2,
                    _ => return,
                };
                self.deck_start(start);
                if let Some(s) = self.deck_show.as_mut() {
                    match h {
                        "deck-console" => s.more.presenter = true,
                        "deck-overview" => s.more.overview = true,
                        _ => s.more.black = true,
                    }
                }
            }
            _ => {}
        }
    }

    /// Pack: the sample box with a card open (the production sheet, the art of each face), or the
    /// new templates (the sleeve and the hang tag) folded in 3D.
    fn m2_pack_step(&mut self, h: &str, n: u64) {
        if n != 8 {
            return;
        }
        self.docs.clear();
        match h {
            "pack-sleeve" => self.test_pack_3d(Some(crate::pack::PackKind::ALL.iter().position(|k| *k == crate::pack::PackKind::Sleeve).unwrap_or(0))),
            "pack-tag" => self.test_pack_3d(Some(crate::pack::PackKind::ALL.iter().position(|k| *k == crate::pack::PackKind::HangTag).unwrap_or(0))),
            _ => {
                self.open_sample(Persona::Pack);
                self.set_persona(Persona::Pack);
                self.set_tool(crate::tools::Tool::Move);
            }
        }
    }

    /// AI: un texto elegido, las acciones rápidas, un resultado, el estado sin conexión.
    fn m2_ai_step(&mut self, h: &str, n: u64) {
        use crate::aimode::Provider;
        match n {
            8 => {
                self.docs.clear();
                let tab = ai_document(&self.fonts);
                self.docs.push(tab);
                self.active = 0;
                self.persona = Persona::Ai;
                self.set_persona(Persona::Ai);
                self.set_tool(crate::tools::Tool::Move);
            }
            12 => {
                // Sin clave por omisión; «ready», «headlines», «offline» y «library» la tienen.
                let key = h != "ai-nokey";
                self.ai.key_known = Some((Provider::Anthropic, key));
                if h == "ai-multi" {
                    // Un texto y la caja a la vez: «Reemplazar» ya no se ofrece.
                    if let Some(t) = self.tab_mut() {
                        let ids: Vec<u64> = t.doc.pages[0].layers.iter().flat_map(|l| l.children.iter().map(|c| c.id)).collect();
                        t.sel = ids;
                    }
                }
            }
            40 => match h {
                "ai-ready" => self.ai_quick(crate::aimore::QuickAction::Translate),
                "ai-headlines" => self.ai_quick(crate::aimore::QuickAction::Headlines),
                "ai-correct" => self.ai_quick(crate::aimore::QuickAction::Correct),
                "ai-offline" => {
                    self.ai.more.test_reply = Some(Err("curl: (6) Could not resolve host: api.anthropic.com".into()));
                    self.ai_quick(crate::aimore::QuickAction::Summarize);
                }
                "ai-library" => {
                    let mut lib = crate::aimore::Library::default();
                    lib.add("Cartel con QR", "Haz un cartel con un título grande, un subtítulo y un código QR");
                    lib.add("Paleta cálida", "Pasa los colores del Lienzo a una paleta cálida");
                    lib.add("Pie de foto", "Escribe un pie de foto de una línea para la imagen elegida");
                    self.ai.more.lib = Some(lib);
                    self.ai.input = "Escribe un eslogan corto para la caja azul".into();
                    self.ai.more.new_title = "Eslogan".into();
                }
                _ => {}
            },
            // «Insertar» y «Reemplazar» de la prueba: el texto cambia ante la captura.
            90 if h == "ai-correct" => {
                let last = self.ai.chat.last().map(|l| l.text.clone());
                if let Some(t) = last {
                    self.edit("Reemplazar texto con el asistente", |tab| {
                        if let Some(id) = crate::aimore::single_text(tab) {
                            crate::aimore::replace_text(tab, id, &t);
                        }
                    });
                }
            }
            _ => {}
        }
    }
}

/// Las comprobaciones de --selftest de este trabajo.
pub fn selftest_checks(fonts: &crate::text::FontDb) -> Vec<(String, bool)> {
    let mut out = vec![];
    out.extend(crate::aimore::selftest_checks(fonts));
    out.extend(crate::deckmore::selftest_checks(fonts));
    out.extend(crate::packmore::selftest_checks(fonts));
    out.extend(crate::fontmoretest::selftest_checks());
    out
}
