//! Graph's «Vista 3D» in the options and on the Lienzo (src/graph3d.rs builds the picture), the
//! same card and turn control as a chart's (src/view3dui.rs): the card (on or off, the views to
//! start from, turn, tilt, perspective, the nodes' thickness and whether the diagram lies on the
//! floor, the light and its look, bevel and shadow) and the round handle at the middle of a chosen
//! diagram in 3D — dragged across, the diagram turns round its upright axis; up and down, it tilts
//! (⇧: one way only), «Giro · Inclinación» beside it; one step to undo each drag.

use crate::app::App;
use crate::chartplus::view3dui::{self, Common3D, Knob, Spec};
use crate::graph::{self, Diagram3D};
use crate::theme::Tip;
use crate::tools::Tool;
use eframe::egui::{self, Pos2, Rect};

/// The turn control being dragged: the diagram and its camera when the drag began.
#[derive(Clone, Debug, PartialEq)]
pub struct Orbit {
    pub diagram: u64,
    pub yaw: f64,
    pub pitch: f64,
}

impl App {
    /// «Vista 3D»: the diagram in 3D, its camera, thickness, light, bevel and shadow (for the
    /// kinds it makes sense for), as a chart's card shows them.
    pub(crate) fn graph_view3d_card(&mut self, ui: &mut egui::Ui, did: u64) {
        use crate::theme::pslider;
        let Some(d) = self.graph_diagram(did).filter(|d| graph::has_3d(d.kind)).cloned() else { return };
        let pal = self.pal;
        let mut on = d.view3d.on;
        let mut v = d.view3d.clone();
        let upright = graph::upright(d.kind);
        let (yaws, pitches) = v.limits(d.kind);
        let mut cv = Common3D { yaw: v.yaw, pitch: v.pitch, perspective: v.perspective, lighting: v.lighting, light: v.light, light_k: v.light_k, bevel: v.bevel, shadow: v.shadow };
        let spec = Spec {
            presets: &graph::PRESETS_3D,
            which: v.which(),
            yaws,
            pitches,
            turn_tip: "Gira el diagrama a izquierda o derecha",
            bevel: (!upright).then_some((0.0, 20.0, " pt", 1, "El borde inclinado alrededor de la cara de cada nodo")),
        };
        let (mut depth, mut floor) = (v.depth, v.floor);
        let out = view3dui::card(
            ui,
            &pal,
            &mut on,
            &spec,
            &mut cv,
            |ui| {
                let (mut live, mut step) = (false, false);
                if !upright {
                    live |= pslider(ui, "Profundidad", &mut depth, 2.0..=120.0, " pt", 0, false).tip("El grosor de los nodos").changed();
                    step |= crate::theme::checkbox(ui, &mut floor, "Tumbado sobre el suelo").tip("Los nodos se levantan del suelo\nen vez de salir hacia delante").changed();
                }
                (live, step)
            },
            |_| (false, false),
        );
        (v.depth, v.floor) = (depth, floor);
        (v.yaw, v.pitch, v.perspective, v.lighting, v.light, v.light_k, v.bevel, v.shadow) = (cv.yaw, cv.pitch, cv.perspective, cv.lighting, cv.light, cv.light_k, cv.bevel, cv.shadow);
        let mut step = out.step;
        if let Some(i) = out.preset {
            v = v.preset(i);
            step = true;
        }
        if on != d.view3d.on {
            let nv = Diagram3D { on, ..d.view3d.clone() };
            self.graph_change(did, if on { "Vista 3D" } else { "Vista plana" }, false, move |dg| dg.view3d = nv);
        } else if step || out.live {
            self.graph_change(did, "Vista 3D", out.live && !step, move |dg| dg.view3d = v);
        }
    }

    /// The chosen diagram in 3D (with the selection or Diagram tool, nothing being typed) and
    /// where its turn control goes on the screen: the middle of what it shows, as a chart's.
    pub(crate) fn graph_orbit_at(&self) -> Option<(u64, Pos2)> {
        if !matches!(self.tool(), Tool::Move | Tool::Diagram) {
            return None;
        }
        let tab = self.tab()?;
        if tab.text.is_some() {
            return None;
        }
        let [did] = tab.sel.as_slice() else { return None };
        let (d, xf, page) = self.diagram_of(*did)?;
        if !(d.view3d.on && graph::has_3d(d.kind)) {
            return None;
        }
        let b = d.laid.as_ref()?.bounds;
        let pts: Vec<Pos2> = [kurbo::Point::new(b.x0, b.y0), kurbo::Point::new(b.x1, b.y0), kurbo::Point::new(b.x1, b.y1), kurbo::Point::new(b.x0, b.y1)].iter().map(|p| crate::canvas::page_to_screen(tab, self.canvas_rect, page, xf * *p)).collect();
        let at = Rect::from_points(&pts).center();
        self.canvas_rect.shrink(24.0).contains(at).then_some((*did, at))
    }

    /// Once a frame: the turn control over a chosen diagram in 3D (view3dui.rs, a chart's too):
    /// dragging it turns the diagram (across: round its upright axis; up and down: tilting it),
    /// ⇧ keeps to one of them, the turn and tilt show beside it while it moves and the card's
    /// sliders follow; one step to undo per drag.
    pub(crate) fn graph_turn_control(&mut self, ctx: &egui::Context) {
        let Some((did, at)) = self.graph_orbit_at() else {
            self.graph.orbit = None;
            return;
        };
        let Some((limits, yaw, pitch)) = self.graph_diagram(did).map(|d| (d.view3d.limits(d.kind), d.view3d.yaw, d.view3d.pitch)) else { return };
        let pal = self.pal;
        let Knob { started, moved, ended, .. } = view3dui::knob(ctx, "graph", at, &pal);
        if started {
            self.graph.orbit = Some(Orbit { diagram: did, yaw, pitch });
            if let Some(t) = self.tab_mut() {
                t.snapshot("Girar la vista 3D");
            }
        }
        if let (Some((x, y)), Some(o)) = (moved, self.graph.orbit.clone()) {
            if o.diagram == did {
                let (ny, np) = view3dui::turn_by(o.yaw, o.pitch, x, y, false, limits.0, limits.1);
                if (ny, np) != (yaw, pitch) {
                    if let Some(t) = self.tab_mut() {
                        if let Some(dg) = super::diag_mut(t, did) {
                            dg.view3d.yaw = ny;
                            dg.view3d.pitch = np;
                        }
                        t.dirty = true;
                        t.touch();
                    }
                }
            }
        }
        // The turn and tilt beside it while it moves.
        if self.graph.orbit.as_ref().is_some_and(|o| o.diagram == did) {
            let (y, p) = self.graph_diagram(did).map(|d| (d.view3d.yaw, d.view3d.pitch)).unwrap_or((yaw, pitch));
            view3dui::readout(ctx, "graph", at, &pal, y, p);
        }
        if ended {
            self.graph.orbit = None;
        }
    }
}
