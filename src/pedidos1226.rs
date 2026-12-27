//! Self-checks of the requests of 26 December 2026: «Fondo marco 2» and on with their own opacity
//! and blend mode (on the Lienzo, in PDF and SVG), «Relleno texto 2» and on taking any kind of fill
//! with its own opacity, a Deck layer's effect lasting as long as asked, number fields reading
//! units typed after the number, and the web page's Control keeping the views' proportions.
//! (Anchoring and wrapping: src/anchors.rs; ⇧⌘ resizing: src/framescale.rs; exact outlines of
//! bent shapes: src/pedidos1224.rs.)

use crate::app::{App, DocTab};
use crate::model::*;
use crate::text::FontDb;

/// Paragraphs to fill a frame in the captures.
const SAMPLE: [&str; 3] = [
    "El texto rodea los objetos que tiene encima según su ajuste: su cuadro, su forma, saltándolos o con un contorno propio que se edita en el Lienzo como un trazado.",
    "Un objeto anclado viaja con su texto: con un párrafo, como un carácter dentro de una línea o junto a la caja de texto, a otras columnas y cajas enlazadas.",
    "Las imágenes, los gráficos y las tablas conservan todas sus propiedades y efectos mientras están anclados, y se sueltan con «Desanclar de texto».",
];

impl App {
    /// Captures of the requests of 26 December (`YADESIGN_TEST=m2-p1226-…`): «campos» the
    /// Selección options with a shape chosen (number fields, padlock), «ajuste» a shape's own wrap
    /// contour being edited over a text with its palette, «anclar» choosing the paragraph to
    /// anchor to with the pointer over one.
    pub(crate) fn p1226_step(&mut self, h: &str, n: u64) {
        let scene = h.trim_start_matches("p1226-");
        if n == 30 {
            match scene {
                "campos" => {
                    self.set_tool(crate::tools::Tool::Move);
                    if let Some(t) = self.tab_mut() {
                        let first = t.pages().get(t.page).and_then(|pg| pg.layers.iter().flat_map(|l| l.children.iter()).find(|c| matches!(c.kind, Kind::Shape(_))).map(|c| c.id));
                        t.sel = first.into_iter().collect();
                    }
                }
                "ajuste" | "anclar" => {
                    if let Some(t) = self.tab_mut() {
                        let page = t.page;
                        // Everything else on the Lienzo hidden, so the scene shows alone.
                        if let Some(pg) = t.pages_mut().get_mut(page) {
                            for l in &mut pg.layers {
                                for c in &mut l.children {
                                    c.visible = false;
                                }
                            }
                        }
                        let cf = CharFmt { family: crate::text::DEFAULT_FAMILY.into(), style: "Regular".into(), size: 15.0, color: Rgba::hex(0x1D1D1F), ..CharFmt::default() };
                        let paras: Vec<Para> = SAMPLE.iter().map(|s| Para::new(s, "[Párrafo básico]", cf.clone(), ParaFmt { space_after: 8.0, ..ParaFmt::default() })).collect();
                        let (frame, _) = crate::sample::text_node(&mut t.doc, "Texto", 40.0, 60.0, 460.0, 520.0, paras, 1);
                        t.insert(page, frame);
                        let id = t.doc.new_id();
                        let geom = if scene == "ajuste" { Geom::Ellipse { w: 150.0, h: 150.0 } } else { Geom::Rect { w: 90.0, h: 60.0, r: 8.0, rc: None, ck: None } };
                        let at = if scene == "ajuste" { (190.0, 110.0) } else { (380.0, 520.0) };
                        let mut shape = Node::new(id, "Objeto", Kind::Shape(ShapeData { geom, fill: Paint::Solid(Rgba::hex(0xFF9F0A)), stroke: StrokeStyle::default(), xf: Xf::translate(at.0, at.1), frame: false }));
                        if scene == "ajuste" {
                            shape.wrap = WrapMode::Contour;
                            shape.wrap_offset = 10.0;
                        }
                        t.insert(page, shape);
                        t.sel = vec![id];
                        t.touch();
                    }
                    if scene == "ajuste" {
                        self.open_palette(crate::studio::P_WRAP);
                    }
                }
                _ => {}
            }
        }
        if n == 40 {
            match scene {
                "ajuste" => self.wrap_edit_start(0.0),
                "anclar" => self.anchor_start(0, 0.0),
                _ => {}
            }
        }
        // The pointer over the second paragraph while choosing where to anchor.
        if n == 46 && scene == "anclar" {
            let at = self.tab().and_then(|t| {
                let (fid, sid, xf) = t.pages().get(t.page)?.layers.iter().flat_map(|l| l.children.iter()).find_map(|c| match &c.kind {
                    Kind::Text(x) if c.visible => Some((c.id, x.story, x.xf.a())),
                    _ => None,
                })?;
                let line = t.layouts.get(&sid)?.frame(fid)?.lines.iter().find(|l| l.para == 1)?.clone();
                let p = xf * kurbo::Point::new(120.0, (line.top + line.bottom) / 2.0);
                Some(crate::canvas::page_to_screen(t, self.canvas_rect, t.page, p))
            });
            if let Some(pos) = at {
                self.pending_events.push(eframe::egui::Event::PointerMoved(pos));
            }
        }
    }
}

fn render(tab: &DocTab, fonts: &FontDb) -> Option<tiny_skia::Pixmap> {
    let ctx = crate::render::Ctx { doc: &tab.doc, fonts, layouts: &tab.layouts, outline: false, draft: false, page_number: std::cell::Cell::new(None), grid: None, stitches: false };
    crate::render::render_page_image(&ctx, &tab.doc.pages[0], 1.0, false)
}

/// A paragraph frame with `s`, set up by `setup`, laid out.
fn frame_tab(fonts: &FontDb, s: &str, ink: Rgba, setup: impl FnOnce(&mut Node)) -> (DocTab, u64) {
    let mut tab = crate::pennodes::check_tab();
    let cf = CharFmt { family: crate::text::DEFAULT_FAMILY.into(), style: "Bold".into(), size: 60.0, color: ink, ..CharFmt::default() };
    let (mut n, _) = crate::sample::text_node(&mut tab.doc, "Texto", 30.0, 60.0, 340.0, 180.0, vec![Para::new(s, "[Párrafo básico]", cf, ParaFmt::default())], 1);
    setup(&mut n);
    let id = n.id;
    tab.insert(0, n);
    tab.touch();
    tab.relayout(fonts);
    (tab, id)
}

pub fn selftest_checks(fonts: &FontDb) -> Vec<(String, bool)> {
    let mut out = vec![];
    // «Fondo marco 2» red at 50 %: pink on the white paper (and its opacity in SVG and PDF).
    {
        let (tab, id) = frame_tab(fonts, "", Rgba::BLACK, |n| {
            if let Kind::Text(t) = &mut n.kind {
                t.opts.push_back(Paint::Solid(Rgba::hex(0xFF0000)));
                t.opts.set_back_mix(0, Mix { opacity: 0.5, ..Mix::default() });
            }
        });
        let px = tab.doc.get(id).and_then(|n| n.page_bounds()).and_then(|b| render(&tab, fonts).and_then(|pm| pm.pixel((b.x0 + 20.0) as u32, (b.y1 - 20.0) as u32)).map(|p| p.demultiply()));
        let pink = px.is_some_and(|p| p.red() > 240 && (110..=145).contains(&p.green()));
        let svg = crate::export::svg_page(&tab, 0).contains("opacity=\"0.500\"");
        let kept = tab.doc.get(id).is_some_and(|n| matches!(&n.kind, Kind::Text(t) if t.opts.back_mix_of(0).opacity == 0.5));
        out.push((format!("fondo marco 2 con su opacidad: rosa al 50 % ({:?}), en SVG ({svg}), guardada ({kept})", px.map(|p| (p.red(), p.green(), p.blue()))), pink && svg && kept));
    }
    // «Fondo marco 2» goes down to «Fondo marco 1» with its opacity, and back up with the other's.
    {
        let mut o = FrameOpts::default();
        o.push_back(Paint::Solid(Rgba::hex(0x00FF00)));
        o.push_back(Paint::Solid(Rgba::hex(0x0000FF)));
        o.set_back_mix(1, Mix { opacity: 0.3, blend: Blend::Multiply, blur: 0.0 });
        o.swap_backs(0, 1);
        let moved = o.back_mix_of(0).opacity == 0.3 && o.back_mix_of(0).blend == Blend::Multiply && o.back_mix_of(1).opacity == 1.0;
        o.remove_back(0);
        let removed = o.backs.len() == 1 && o.back_mix.iter().all(Mix::plain);
        out.push((format!("los fondos de marco llevan su opacidad y fusión al reordenarse ({moved}) y al quitarse ({removed})"), moved && removed));
    }
    // «Relleno texto 2» with a gradient at 40 % over white letters: they show both its colours,
    // paler (never dark).
    {
        let grad = Gradient::linear(Rgba::hex(0xFF0000), Rgba::hex(0x0000FF));
        let (tab, _) = frame_tab(fonts, "MMMM", Rgba::WHITE, |n| {
            if let Kind::Text(t) = &mut n.kind {
                t.fill = Paint::None;
            }
            n.appearance.push(Appearance::Fill(Paint::Linear(grad)));
            n.set_mix(0, Mix { opacity: 0.4, ..Mix::default() });
        });
        let (mut reddish, mut bluish, mut darkest) = (0usize, 0usize, 255u8);
        if let Some(pm) = render(&tab, fonts) {
            for p in pm.pixels() {
                let c = p.demultiply();
                let (r, g, b) = (c.red() as i32, c.green() as i32, c.blue() as i32);
                if r > b + 40 && g < 200 {
                    reddish += 1;
                }
                if b > r + 40 && g < 200 {
                    bluish += 1;
                }
                darkest = darkest.min(c.green());
            }
        }
        out.push((format!("relleno texto 2 con un degradado al 40 %: rojizo ({reddish} px) y azulado ({bluish} px) sobre las letras, sin llegar a oscuro (verde mínimo {darkest})"), reddish > 50 && bluish > 50 && darkest > 60));
    }
    // A Deck layer's effect lasting 2.5 s; without a time of its own, its effect's.
    {
        let tab = crate::pennodes::check_tab();
        let page = &tab.doc.pages[0];
        let lid = page.layers[0].id;
        let mut f = crate::deck::DeckFrame::default();
        f.layer_mut(lid, true).effect = crate::deck::LayerFx::Spin;
        let default_secs = crate::deckview::layer_effects(&f, page).0.first().map(|e| e.3).unwrap_or(0.0);
        f.layer_mut(lid, true).fx_secs = 2.5;
        let (list, total) = crate::deckview::layer_effects(&f, page);
        let secs = list.first().map(|e| e.3).unwrap_or(0.0);
        out.push((format!("duración del efecto de una capa en Deck: {secs:.1} s pedidos (en total {total:.1} s), {default_secs:.1} s sin la suya"), (secs - 2.5).abs() < 1e-9 && (total - 2.5).abs() < 1e-9 && (default_secs - crate::deck::LayerFx::Spin.secs()).abs() < 1e-9));
    }
    // Number fields read units typed after the number, in whatever unit the field shows.
    {
        let mm = 25.4 / 72.0;
        let near = |a: Option<f64>, b: f64| a.is_some_and(|a| (a - b).abs() < 1e-6);
        let ok = near(crate::units::parse_field("5pc", " mm", 72.0), 60.0 * mm) && near(crate::units::parse_field("6pt", " mm", 72.0), 6.0 * mm) && near(crate::units::parse_field("5cm", " pt", 72.0), 50.0 / mm) && near(crate::units::parse_field("5mm", " pt", 72.0), 5.0 / mm) && near(crate::units::parse_field("1in", " px", 144.0), 144.0);
        out.push(("los campos numéricos leen 5pc, 6pt, 5cm, 5mm y 1in en la unidad del campo".into(), ok));
    }
    // The web page's Control: the active, previous and next views sized to the presentation's
    // proportions.
    {
        let tab = crate::pennodes::check_tab();
        let html = crate::deckweb::control_page_checks(&tab);
        out.push(("la página web de Deck: el Control ajusta las vistas a la proporción de la presentación y, bajo la vista activa, su nombre, reloj, Pausar y Reiniciar reloj, y debajo Anterior, Siguiente, Abrir presentación, Pantalla completa y Terminar".into(), html));
    }
    out
}
