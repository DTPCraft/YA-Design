//! Checks of the second request of 27 December 2026 (`--selftest`): the numbers of every field
//! with only the decimals they have, the colour profiles that applications bring inside them
//! (macOS), the boxes of the options' rows all one width.
//!
//! `YADESIGN_TEST=herramientasdentro`: Chart's and Graph's tools, clicked inside their chart or
//! diagram, stay; a click away from it goes back to the selection; a chart drawn with Gráfico
//! leaves Gráfico chosen. What it sees is printed (`YADESIGN_DENTRO: …`) and the window closes.

use crate::app::{App, Persona};
use crate::tools::Tool;
use eframe::egui;

impl App {
    /// Where the first object of the page in view is on the screen (its middle), and a point of
    /// the canvas away from every object.
    fn first_object_and_away(&self) -> Option<(egui::Pos2, egui::Pos2)> {
        let tab = self.tab()?;
        let pg = tab.pages().get(tab.page)?;
        let n = pg.layers.iter().flat_map(|l| l.children.iter()).find(|n| n.page_bounds().is_some())?;
        let b = n.page_bounds()?;
        let mid = crate::canvas::page_to_screen(tab, self.canvas_rect, tab.page, b.center());
        // The canvas's top left, a little inside: no object there in these samples.
        let away = self.canvas_rect.left_top() + egui::vec2(24.0, 24.0);
        Some((mid, away))
    }

    fn click_at(&mut self, at: egui::Pos2, down: bool) {
        if down {
            self.pending_events.push(egui::Event::PointerMoved(at));
        }
        self.pending_events.push(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: down, modifiers: egui::Modifiers::NONE });
    }

    /// One frame of `YADESIGN_TEST=herramientasdentro` (every frame); `YADESIGN_TEST=acerca`
    /// opens «Acerca de YA! Design» for a capture.
    pub(crate) fn tools_inside_test_step(&mut self) {
        if std::env::var("YADESIGN_TEST").as_deref() == Ok("acerca") && self.frame_no == 30 {
            self.dialog = Some(crate::dialogs::Dialog::About);
        }
        if std::env::var("YADESIGN_TEST").as_deref() != Ok("herramientasdentro") {
            return;
        }
        let f = self.frame_no;
        let name = |app: &App| crate::tools::info(app.tool()).name.to_string();
        match f {
            // Chart: its sample, a chart chosen with Gráfico.
            40 => {
                self.set_persona(Persona::Chart);
                let tab = self.chart_sample_tab();
                self.docs.push(tab);
                self.active = self.docs.len() - 1;
                self.set_tool(Tool::Chart);
            }
            60 | 120 | 200 => {
                if let Some((mid, _)) = self.first_object_and_away() {
                    self.click_at(mid, true);
                }
            }
            61 | 121 | 201 => {
                if let Some((mid, _)) = self.first_object_and_away() {
                    self.click_at(mid, false);
                }
            }
            80 => println!("YADESIGN_DENTRO: Chart, clic dentro del gráfico: {}", name(self)),
            90 | 220 => {
                if let Some((_, away)) = self.first_object_and_away() {
                    self.click_at(away, true);
                }
            }
            91 | 221 => {
                if let Some((_, away)) = self.first_object_and_away() {
                    self.click_at(away, false);
                }
            }
            110 => {
                println!("YADESIGN_DENTRO: Chart, clic fuera: {}", name(self));
                // Gráfico again with nothing chosen: a click away draws a new chart, and the tool stays.
                if let Some(t) = self.tab_mut() {
                    t.sel.clear();
                }
                self.set_tool(Tool::Chart);
            }
            // (120/121: a click on the chart chooses it again; then a new chart away from it.)
            130 => {
                if let Some(t) = self.tab_mut() {
                    t.sel.clear();
                }
                if let Some((_, away)) = self.first_object_and_away() {
                    self.click_at(away + egui::vec2(10.0, 10.0), true);
                }
            }
            131 => {
                if let Some((_, away)) = self.first_object_and_away() {
                    self.click_at(away + egui::vec2(10.0, 10.0), false);
                }
            }
            150 => {
                let charts = self.tab().map(|t| t.doc.pages.iter().flat_map(|p| p.layers.iter().flat_map(|l| l.children.iter())).filter(|n| self.chart_of(n.id).is_some()).count()).unwrap_or(0);
                println!("YADESIGN_DENTRO: Chart, gráfico nuevo dibujado ({charts} gráficos): {}", name(self));
            }
            // Graph: its sample, a diagram chosen with Diagrama.
            170 => {
                self.set_persona(Persona::Graph);
                let tab = self.graph_sample_tab();
                self.docs.push(tab);
                self.active = self.docs.len() - 1;
                self.set_tool(Tool::Diagram);
            }
            210 => println!("YADESIGN_DENTRO: Graph, clic dentro del diagrama: {}", name(self)),
            240 => println!("YADESIGN_DENTRO: Graph, clic fuera: {}", name(self)),
            280 => std::process::exit(0),
            _ => {}
        }
    }
}

/// The checks, each with what it saw.
pub fn selftest_checks() -> Vec<(String, bool)> {
    let mut out: Vec<(String, bool)> = vec![];
    // Numbers: 100 %, not 100.0 %; a value typed with decimals keeps them.
    {
        let shown = [crate::units::shown_number(100.0, 0, 1), crate::units::shown_number(10.5, 0, 2), crate::units::shown_number(0.0, 0, 2), crate::units::shown_number(4.2333, 0, 2), crate::units::shown_number(12.0, 0, 3)];
        let ok = shown == ["100", "10.5", "0", "4.23", "12"];
        out.push((format!("números sin decimales de más: {}", shown.join(" · ")), ok));
    }
    // Colour profiles inside an application (its Resources and the folders right inside them),
    // not in its translations or deeper folders.
    {
        let root = std::env::temp_dir().join("yad-apps-prueba");
        let res = root.join("Prueba.app/Contents/Resources");
        let lproj = res.join("es.lproj");
        let deep = res.join("etc/colour");
        let made = [&res, &lproj, &deep].iter().all(|d| std::fs::create_dir_all(d).is_ok());
        let bytes = crate::icc::bytes("Display P3").unwrap_or_default();
        let files = [res.join("Perfil de prueba.icc"), lproj.join("Traducido.icc"), deep.join("Hondo.icc")];
        let written = !bytes.is_empty() && files.iter().all(|f| std::fs::write(f, &bytes).is_ok());
        let found = crate::icc::scan_apps(&root);
        for f in &files {
            let _ = std::fs::remove_file(f);
        }
        for d in [&deep, &res.join("etc"), &lproj, &res, &root.join("Prueba.app/Contents"), &root.join("Prueba.app"), &root] {
            let _ = std::fs::remove_dir(d);
        }
        let only_top = found.len() == 1 && found[0].path.ends_with("Perfil de prueba.icc");
        // On this computer: the ones its applications bring are listed with the system's.
        let from_apps = crate::icc::installed().iter().filter(|p| p.path.starts_with("/Applications")).count();
        out.push((format!("perfiles ICC que traen las aplicaciones: el de su carpeta de recursos se lista ({}), no los de traducciones ni carpetas hondas; {from_apps} de aplicaciones en este equipo, {} en total", found.len(), crate::icc::installed().len()), made && written && only_top));
    }
    // The boxes of the options' rows: one width and one height, and the options card wide enough
    // for a name and two of them.
    {
        let (w, h) = (crate::theme::BOX_W, crate::theme::BOX_H);
        // The card's inside: its margins (2 + 10 at the left, 2 + 8 at the right) and a section's
        // (10 + 10); a row's longest usual name («Escala H / V», 59 pt), two gaps and two boxes.
        let inside = crate::sidebar::OPTIONS_W - 4.0 - 18.0 - 20.0;
        let two = 62.0 + 2.0 * 6.0 + 2.0 * w;
        out.push((format!("cajas de las opciones: {w} × {h} pt, la de un campo con su lista igual que la de una lista; dos por fila caben ({two} de {inside} pt)"), w >= 80.0 && h == 22.0 && crate::theme::RIGHT_FIELD_W == w && two <= inside));
    }
    out
}
