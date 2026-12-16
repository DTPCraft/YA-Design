//! Checks of the tool options' widths and of the top bar's orientation buttons.
//!
//! Each runs with `YADESIGN_TEST=tool:<a tool>` (no scripted clicks then, src/selftest.rs) and a
//! variable of its own:
//! - `YADESIGN_TEST=tool:celdas YADESIGN_CELDAS=`: Board's sample with cells chosen with Celdas,
//!   «Propiedades de celda» at the top of the options; `YADESIGN_CELDAS=<points>` scrolls the
//!   options that far down instead (to see «Trazado de celda»); `=check` measures them.
//! - `YADESIGN_TEST=tool:selección YADESIGN_ORIENT=1`: the Lienzo in view laid on its side as the
//!   top bar's «Horizontal» button does (`=undo`: undone after); its size is printed each time.
//! - `YADESIGN_TEST=tool:selección YADESIGN_DOCK=<palette>`: the mode's sample (`--studio`), its
//!   first object chosen and that palette (its name: «estilo», «glifos»…) kept in the options
//!   sidebar, as the overflow check shows it; `YADESIGN_SCROLL=<points>` scrolls the options.
//!
//! `YADESIGN_ONTOP=1` keeps the window in front of the others: the overflow check
//! (`YADESIGN_TEST=overflow`) stops while the window is covered.

use crate::app::App;
use eframe::egui;

impl App {
    /// One frame of these checks (every frame).
    pub(crate) fn opciones_test_step(&mut self, ctx: &egui::Context) {
        if self.frame_no == 2 && std::env::var_os("YADESIGN_ONTOP").is_some() {
            ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(egui::WindowLevel::AlwaysOnTop));
        }
        let Ok(test) = std::env::var("YADESIGN_TEST") else { return };
        let f = self.frame_no;
        if let Ok(rest) = std::env::var("YADESIGN_CELDAS") {
            if rest == "check" {
                self.celdas_overflow_check(f);
                return;
            }
            match f {
                60 => self.test_table_mode(),
                // The pointer away again, so no pop-up help covers the options.
                100 if !rest.trim().is_empty() => self.pending_events.push(egui::Event::PointerMoved(egui::pos2(1300.0, 700.0))),
                // The options card's top, or the options scrolled down (the pointer over them).
                80 => match rest.trim().parse::<f32>().ok() {
                    Some(down) => {
                        let at = egui::pos2(200.0, 420.0);
                        self.pending_events.push(egui::Event::PointerMoved(at));
                        self.pending_events.push(egui::Event::MouseWheel {
                            unit: egui::MouseWheelUnit::Point,
                            delta: egui::vec2(0.0, -down),
                            phase: egui::TouchPhase::Move,
                            source: egui::MouseWheelSource::Unknown,
                            modifiers: egui::Modifiers::NONE,
                        });
                    }
                    None => {
                        ctx.data_mut(|d| d.insert_temp(egui::Id::unique("section-reveal"), "Propiedades de celda".to_string()));
                    }
                },
                _ => {}
            }
            return;
        }
        if !test.starts_with("tool:") {
            return;
        }
        if let Ok(name) = std::env::var("YADESIGN_DOCK") {
            // What doesn't fit, frame by frame after the palette is put in the sidebar (printed
            // at frame 120).
            if let Ok(mut a) = crate::theme::OVERFLOW_AT.lock() {
                *a = if (63..=90).contains(&f) { format!("fotograma {f}") } else { String::new() };
            }
            if f == 120 {
                for (at, what, over) in crate::theme::OVERFLOWS.lock().map(|v| v.clone()).unwrap_or_default() {
                    println!("✗ {at} · {what}: {over:.0} pt más ancho que su sitio");
                }
            }
            match f {
                60 => {
                    let p = self.persona;
                    self.docs.clear();
                    self.open_sample(p);
                    self.set_persona(p);
                    self.set_tool(crate::tools::Tool::Move);
                }
                62 => {
                    let first = self.tab().and_then(|t| t.pages().get(t.page)).and_then(|pg| pg.layers.iter().flat_map(|l| l.children.iter()).next().map(|n| n.id));
                    if let (Some(id), Some(t)) = (first, self.tab_mut()) {
                        t.sel = vec![id];
                    }
                    if let Some(id) = crate::sidebar::palettes(self.persona).into_iter().find(|id| crate::studio::panel_name(*id).0.to_lowercase() == name.to_lowercase()) {
                        self.settings.dock = vec![id];
                        self.dock_focus = Some(id);
                    }
                }
                80 => {
                    if let Some(down) = std::env::var("YADESIGN_SCROLL").ok().and_then(|s| s.trim().parse::<f32>().ok()) {
                        self.pending_events.push(egui::Event::PointerMoved(egui::pos2(200.0, 420.0)));
                        self.pending_events.push(egui::Event::MouseWheel {
                            unit: egui::MouseWheelUnit::Point,
                            delta: egui::vec2(0.0, -down),
                            phase: egui::TouchPhase::Move,
                            source: egui::MouseWheelSource::Unknown,
                            modifiers: egui::Modifiers::NONE,
                        });
                    }
                }
                100 => self.pending_events.push(egui::Event::PointerMoved(egui::pos2(1300.0, 700.0))),
                _ => {}
            }
            return;
        }
        if let Ok(orient) = std::env::var("YADESIGN_ORIENT") {
            let size = |app: &App| app.tab().and_then(|t| t.pages().get(t.page).map(|p| (p.w, p.h))).unwrap_or_default();
            match f {
                90 => println!("YADESIGN_LIENZO antes: {:.1} × {:.1}", size(self).0, size(self).1),
                100 => {
                    self.turn_lienzo(true);
                    println!("YADESIGN_LIENZO horizontal: {:.1} × {:.1}", size(self).0, size(self).1);
                }
                150 if orient == "undo" => {
                    let ai = self.active;
                    if let Some(t) = self.docs.get_mut(ai) {
                        t.undo();
                    }
                    println!("YADESIGN_LIENZO deshecho: {:.1} × {:.1}", size(self).0, size(self).1);
                }
                _ => {}
            }
        }
    }

    /// YADESIGN_CELDAS=check: what the overflow check doesn't reach in Board, judged the same
    /// way: Celdas with cells chosen, then with a cell holding a picture chosen (its «Contenido
    /// de la celda»); what didn't fit is printed.
    fn celdas_overflow_check(&mut self, f: u64) {
        let at = |s: &str| {
            if let Ok(mut a) = crate::theme::OVERFLOW_AT.lock() {
                *a = s.to_string();
            }
        };
        match f {
            60 => self.test_table_mode(),
            70 => at("Board · Celdas · celdas B3:C4"),
            90 => {
                at("");
                // The second table's picture cell (its first column, second row).
                let found = self.tab().and_then(|t| t.doc.pages.get(t.page)).and_then(|pg| pg.layers.iter().flat_map(|l| l.children.iter()).find(|n| n.name == "Fotos y gráficos").map(|n| n.id));
                if let Some(id) = found {
                    if let Some(t) = self.tab_mut() {
                        t.sel = vec![id];
                    }
                    self.table_cell = Some((id, 1, 0));
                    self.table_cell_end = None;
                }
            }
            100 => at("Board · Celdas · celda con imagen"),
            120 => {
                at("");
                let list = crate::theme::OVERFLOWS.lock().map(|v| v.clone()).unwrap_or_default();
                for (at, what, over) in &list {
                    println!("✗ {at} · {what}: {over:.0} pt más ancho que su sitio");
                }
                println!("Celdas: {} cosas no caben", list.len());
            }
            _ => {}
        }
    }
}
