//! Draw's own «Carácter» and «Párrafo» for the texts of Chart's and Graph's objects (asked for
//! on 2026-12-19): a chart's piece (its title, a legend's entry, a value's label...) or the whole
//! chart, a diagram's node, a line's label or the whole diagram, chosen with the selection,
//! show the same two cards a text of Draw shows — the same fields in the same order, the family
//! and its real styles, size, tracking, scales, baseline, capitals, lines, OpenType…, alignment,
//! indents, line spacing and the room round it — right after the card of what's chosen, and
//! no copies of them elsewhere in the mode's cards. What a piece of one line can't keep of
//! Párrafo is dimmed; a piece with no paragraph (a value's label, a legend's entry) shows only
//! Carácter, as an artistic text of Draw's does. The Estilo palette and the Texto tool's options
//! show the very same cards (src/unify.rs, src/palettes.rs).

use crate::app::App;
use crate::chart::Chart;
use crate::unify::Host;
use eframe::egui;
use kurbo::Point;

impl App {
    /// The Texto tool's click on a chart or a diagram (src/interact.rs): as on a text of Draw's, it
    /// takes that text — the chart's piece under the pointer (its title, a legend's entry…) or the
    /// whole chart, the diagram's node or line there or the whole diagram — so Carácter and Párrafo
    /// act on it. False when there's neither under the pointer.
    pub(crate) fn text_tool_pick(&mut self, page: usize, pt: Point) -> bool {
        let Some(tab) = self.tab() else { return false };
        let Some(id) = tab.pages().get(page).and_then(|pg| crate::tools::hit_test(pg, pt, 4.0 / tab.zoom, false)) else { return false };
        if let Some((c, xf, _)) = self.chart_of(id) {
            let part = c.pick_part(xf.inverse() * pt).map(|(p, _)| p);
            if let Some(t) = self.tab_mut() {
                t.sel = vec![id];
                t.text = None;
            }
            self.chart.part = part.map(|p| (id, p));
            self.chart.deep = part.map(|p| (id, p));
            return true;
        }
        if self.diagram_of(id).is_some() {
            let hit = self.graph_hit(page, pt).filter(|(d, _)| *d == id).map(|(_, h)| h);
            let line = match &hit {
                Some(crate::graphui::Hit::Edge(i)) => self.diagram_of(id).and_then(|(d, _, _)| d.laid.as_ref().and_then(|l| l.edges.get(*i)).map(|e| (id, e.from, e.to, e.link))),
                _ => None,
            };
            if let Some(t) = self.tab_mut() {
                t.sel = vec![id];
                t.text = None;
            }
            self.graph.sel = match hit {
                Some(crate::graphui::Hit::Node(n)) => Some((id, n)),
                _ => None,
            };
            self.graph.line = line;
            return true;
        }
        false
    }

    /// Whether the text of `h` has a paragraph Párrafo acts on (besides being dimmed).
    pub(crate) fn host_has_paragraphs(&self, h: Host) -> bool {
        match h {
            Host::Chart(_, part) => {
                let (aligns, rows) = Chart::para_takes(part);
                aligns.iter().any(|a| *a) || !rows.is_empty()
            }
            Host::Diagram(..) | Host::DiagramLine(_) | Host::Table(..) => true,
            Host::Formula(_) => false,
        }
    }

    /// Draw's «Carácter» and «Párrafo» cards for the text of `h` (a chart's piece or the whole
    /// chart, a diagram's node, line label or the whole diagram), as a text of Draw's shows them.
    pub(crate) fn mode_text_cards(&mut self, ui: &mut egui::Ui, h: Host) {
        let pal = self.pal;
        // (The captures' «+parrafo» shows Párrafo unfolded, Carácter folded: src/textos3dtest.rs.)
        let para_open = std::env::var("YADESIGN_TX").is_ok_and(|s| s.contains("+parrafo"));
        crate::theme::fold_section(ui, &pal, "mode-char", "Carácter", !para_open, |ui| self.host_character_of(ui, h));
        if self.host_has_paragraphs(h) {
            crate::theme::fold_section(ui, &pal, "mode-para", "Párrafo", para_open, |ui| self.host_paragraph_of(ui, h));
        }
    }
}
