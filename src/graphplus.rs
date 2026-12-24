//! Graph's options for every part of a diagram on its own (asked for on 2026-12-16): Draw's whole
//! Carácter and Párrafo on a node's text, a line label's and every node's (the whole diagram's,
//! which its nodes take unless they have their own); the checks of all of it are in
//! graphplustest.rs.

use crate::app::App;
use crate::graph::{self, Diagram, TextOf};
use crate::model::*;
use crate::theme::Tip;
use crate::unify::Host;
use eframe::egui;

#[path = "graphplustest.rs"]
pub(crate) mod test;
#[path = "graphganttui.rs"]
pub(crate) mod gantt;
#[path = "graph3dui.rs"]
pub(crate) mod view3d;

/// A diagram's object, mutable, inside a document tab.
pub(crate) fn diag_mut(t: &mut crate::app::DocTab, id: u64) -> Option<&mut Diagram> {
    match t.doc.get_mut(id).map(|n| &mut n.kind) {
        Some(Kind::Shape(ShapeData { geom: Geom::Diagram(d), .. })) => Some(d),
        _ => None,
    }
}

impl App {
    /// A diagram of the document shown.
    pub(crate) fn graph_diagram(&self, id: u64) -> Option<&Diagram> {
        match &self.tab()?.doc.get(id)?.kind {
            Kind::Shape(ShapeData { geom: Geom::Diagram(d), .. }) => Some(d),
            _ => None,
        }
    }

    /// A change to a diagram as one step to undo (`live`: a field being dragged keeps adding to
    /// the same step).
    pub(crate) fn graph_change(&mut self, did: u64, label: &str, live: bool, f: impl FnOnce(&mut Diagram)) {
        let g = |t: &mut crate::app::DocTab| {
            if let Some(d) = diag_mut(t, did) {
                f(d);
            }
        };
        if live {
            self.live_edit(label, g);
        } else {
            self.edit(label, g);
        }
    }

    /// Which text of a diagram Carácter and Párrafo act on for `h`: the node chosen, the whole
    /// diagram's nodes, or the chosen line's label.
    pub(crate) fn graph_text_of(&self, h: Host) -> Option<TextOf> {
        match h {
            Host::Diagram(_, Some(n)) => Some(TextOf::Node(n)),
            Host::Diagram(_, None) => Some(TextOf::All),
            Host::DiagramLine(did) => {
                let (_, _, to, link) = self.graph.line.filter(|l| l.0 == did)?;
                Some(link.map(TextOf::Link).unwrap_or(TextOf::Child(to)))
            }
            _ => None,
        }
    }

    /// Draw's Carácter (or, `para`, Párrafo) on a text of a diagram, every field acting: false
    /// when `h` isn't a diagram's (unify.rs asks first).
    pub(crate) fn graph_text_fields(&mut self, ui: &mut egui::Ui, h: Host, para: bool) -> bool {
        let Some(of) = self.graph_text_of(h) else { return false };
        self.graph_text_of_fields(ui, h.id(), of, para);
        true
    }

    /// Draw's Carácter or Párrafo fields on a text of the diagram `did`.
    pub(crate) fn graph_text_of_fields(&mut self, ui: &mut egui::Ui, did: u64, of: TextOf, para: bool) {
        // Typed in on the Lienzo: what is chosen of it (src/richedit.rs).
        if self.rich_fields(ui, crate::richedit::Target::Graph(did, of), para) {
            return;
        }
        let Some(d) = self.graph_diagram(did) else { return };
        let (cf, pf) = graph::formats_of(&self.fonts, d, of);
        let unit = self.tab().map(|t| t.doc.units.text).unwrap_or(Unit::Pt);
        if para {
            let mut v = pf.clone();
            crate::units::scope(unit, || ui.scope(|ui| self.para_fields(ui, &mut v)));
            if v != pf {
                self.graph_text_apply(did, of, "Párrafo", (cf.clone(), cf), (pf, v));
            }
        } else {
            let mut v = cf.clone();
            // No preview of the families under the pointer: that shows on Draw's texts.
            let quiet = std::mem::replace(&mut self.no_font_preview, true);
            let picked = crate::units::scope(unit, || self.char_fields(ui, &mut v));
            self.no_font_preview = quiet;
            if let Some((fam, sty)) = picked {
                v.family = fam;
                v.style = sty;
            }
            if v != cf {
                self.graph_text_apply(did, of, "Carácter", (cf, v), (pf.clone(), pf));
            }
        }
    }

    /// What changed in Carácter or Párrafo on a text of the diagram, as one step to undo (a field
    /// dragged included).
    fn graph_text_apply(&mut self, did: u64, of: TextOf, label: &str, c: (CharFmt, CharFmt), p: (ParaFmt, ParaFmt)) {
        self.graph_change(did, label, true, move |d| graph::set_formats(d, of, (&c.0, &c.1), (&p.0, &p.1)));
    }

    /// In a card of Graph's (a node's, a line's, the diagram's style), when that text has a format
    /// of its own: a way back to the diagram's (its Carácter and Párrafo are Draw's own cards,
    /// src/modetext.rs).
    pub(crate) fn graph_text_reset(&mut self, ui: &mut egui::Ui, did: u64, of: TextOf) {
        let own = self.graph_diagram(did).is_some_and(|d| graph::has_own(d, of));
        if own {
            let (name, tip) = match of {
                TextOf::All => ("Texto como al principio", "Quita el formato puesto a todo el diagrama"),
                _ => ("Texto como el diagrama", "Quita el formato propio: toma el de todo el diagrama"),
            };
            if ui.button(name).tip(tip).clicked() {
                self.graph_change(did, "Formato del texto", false, |d| graph::clear_own(d, of));
            }
        }
    }
}
