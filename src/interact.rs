//! What the tools do on the canvas: pointer presses, drags and releases for every tool.

use crate::app::{App, DocTab, Persona, TextEdit};
use crate::model::*;
use crate::raster::{BrushMode, BrushParams, SelOp, Selection, StrokeBuf};
use crate::tools::*;
use eframe::egui::{self, Pos2, Rect, Vec2};
use kurbo::{Affine, BezPath, Point, Shape as _};

impl App {
    pub(crate) fn page_point(&self, tab: &DocTab, pos: Pos2) -> (usize, Point) {
        let board = crate::canvas::screen_to_board(tab, self.canvas_rect, pos);
        // Outside every Lienzo: the Lienzo of what's chosen or of the object there (src/selbox.rs).
        if let Some(at) = crate::selbox::pasteboard_page(tab, board) {
            return at;
        }
        let page = crate::canvas::page_at(tab, board);
        let o = tab.origins()[page];
        (page, Point::new(board.x - o.x, board.y - o.y))
    }

    pub(crate) fn to_page(&self, page: usize, pos: Pos2) -> Point {
        let tab = &self.docs[self.active];
        let b = crate::canvas::screen_to_board(tab, self.canvas_rect, pos);
        let origins = tab.origins();
        let o = origins[page.min(origins.len().saturating_sub(1))];
        Point::new(b.x - o.x, b.y - o.y)
    }

    /// Pointer work on the canvas for the current tool.
    pub fn canvas_input(&mut self, ui: &mut egui::Ui, resp: &egui::Response) {
        let ctx = ui.ctx().clone();
        let tool = if self.space_down { Tool::Hand } else { self.tool() };
        // Relleno and Trazado keep the chosen object in edit mode on the Lienzo: it moves,
        // scales, turns and has its centre point as with the selection, while the options show
        // only the tool's own.
        let near_page_handle = |app: &App| -> bool {
            let Some(pos) = resp.hover_pos().or_else(|| resp.interact_pointer_pos()) else { return false };
            let Some(tab) = app.docs.get(app.active) else { return false };
            let (page, p) = app.page_point(tab, pos);
            app.page_handles(page).into_iter().any(|(_, q)| q.distance(p) <= 9.0 / tab.zoom)
        };
        // The eyedropper keeps the chosen objects in edit mode too: on their handles, their centre
        // point or on them, the pointer moves, scales, turns, reflects and slants them; anywhere
        // else it takes colours.
        let has_sel = self.docs.get(self.active).is_some_and(|t| !t.sel.is_empty());
        let eyedrop_grab = |app: &App| -> bool {
            let down = ctx.input(|i| i.pointer.any_down());
            let at = if down { ctx.input(|i| i.pointer.press_origin()) } else { resp.hover_pos() };
            at.is_some_and(|p| app.sel_grab_at(p))
        };
        let tool = match tool {
            Tool::Gradient | Tool::Outline if self.draw_like() => Tool::Move,
            Tool::PageTool if has_sel && !matches!(self.drag, Drag::PageResize { .. }) && !near_page_handle(self) => Tool::Move,
            Tool::Eyedropper if has_sel && (!matches!(self.drag, Drag::None) || eyedrop_grab(self)) => Tool::Move,
            t => t,
        };
        let mods = ctx.input(|i| i.modifiers);
        self.mods_now = mods;
        let Some(tab) = self.docs.get(self.active) else { return };
        let tol = 4.0 / tab.zoom;
        let hover = resp.hover_pos();
        if let Some(p) = hover {
            let (page, pt) = self.page_point(tab, p);
            self.cursor_pt = Some((page, pt));
            // (The knife works on the chosen objects alone: no others light up under it.)
            self.hover_id = if matches!(tool, Tool::Move | Tool::Node | Tool::Fill) && matches!(self.drag, Drag::None) {
                // Inside an opened picture (Pixel): its layers, not the picture itself.
                match tab.open_hit(page, pt, tol) {
                    Some(h) => (tab.open_pic != Some(h)).then_some(h),
                    // (On the handles of what's chosen in it, nothing behind lights up.)
                    None if tab.open_pic.is_some() && self.sel_grab_at(p) => None,
                    None => tab.pages().get(page).and_then(|pg| hit_test(pg, pt, tol, mods.command)),
                }
            } else {
                None
            };
        } else {
            self.cursor_pt = None;
            self.hover_id = None;
        }
        if let Some((page, pt)) = self.cursor_pt {
            self.hover_extra(page, pt);
        }
        self.set_cursor(&ctx, tool);
        // The pen, pencil, line, crop, knife and erasers are their own pointer on the Lienzo:
        // painted when the Lienzo is drawn, unless something on it asked for another pointer.
        if let Some(h) = hover.filter(|_| tool != Tool::Eyedropper && pointer_icon(tool).is_some() && self.dialog.is_none()) {
            let frame = self.frame_no;
            ctx.data_mut(|d| d.insert_temp(egui::Id::unique("tool-pointer"), (tool, h, frame)));
        }
        // Deck's viewer: the wheel and the pinch move and zoom the view in it, not the Lienzo
        // (src/deckview.rs).
        let viewer = resp.hovered() && {
            let (scroll, zdelta) = ctx.input(|i| (i.smooth_scroll_delta, i.zoom_delta()));
            self.deck_viewer_wheel(scroll, zdelta, hover)
        };
        if resp.hovered() && !viewer {
            let (scroll, zdelta) = ctx.input(|i| (i.smooth_scroll_delta, i.zoom_delta()));
            let rect = self.canvas_rect;
            let tab = &mut self.docs[self.active];
            if zdelta != 1.0 {
                if let Some(p) = hover {
                    let z = tab.zoom * zdelta as f64;
                    crate::canvas::zoom_at(tab, rect, p, z);
                }
            } else if scroll != Vec2::ZERO {
                tab.pan += scroll;
            }
        }
        if resp.drag_started_by(egui::PointerButton::Middle) {
            let tab = &self.docs[self.active];
            self.drag = Drag::Pan { start_pan: tab.pan, start: resp.interact_pointer_pos().unwrap_or_default() };
        }
        let pos = resp.interact_pointer_pos().or(hover);
        // ⌥ with a mesh node or a gradient colour chosen: the pointer is an eyedropper with a
        // cross (the tool stays), and a click takes the colour under it for that node or colour.
        // Not with the Pen, where ⌥ makes a cusp node.
        if mods.alt && tool != Tool::Pen && self.alt_pick_on() {
            if let Some(h) = hover {
                paint_eyedropper(ui, h, true);
            }
            if resp.clicked() || resp.drag_started_by(egui::PointerButton::Primary) {
                if let Some(p) = ctx.input(|i| i.pointer.press_origin()).or(pos) {
                    let (page, pt) = self.page_point(&self.docs[self.active], p);
                    if let Some(c) = self.sample_color(page, pt) {
                        self.alt_pick_apply(c);
                    }
                }
                return;
            }
            if resp.dragged() {
                return;
            }
        }
        // The eyedropper: the pointer is one. A click takes the colour under it (for the chosen
        // objects, or as the current colour); dragged, the colour it takes goes along, like a
        // colour from the Color palette, to fill (or, on an edge or with ⌥, stroke) any object it
        // is let go on.
        if tool == Tool::Eyedropper {
            if let Some(h) = hover.filter(|_| !egui::DragAndDrop::has_any_payload(&ctx)) {
                paint_eyedropper(ui, h, false);
            }
            {
                if resp.drag_started_by(egui::PointerButton::Primary) {
                    if let Some(p) = ctx.input(|i| i.pointer.press_origin()).or(pos) {
                        let (page, pt) = self.page_point(&self.docs[self.active], p);
                        if let Some(c) = self.sample_color(page, pt) {
                            self.fill = Paint::Solid(c);
                            egui::DragAndDrop::set_payload(&ctx, crate::dropstyle::StyleDrop::Color(c));
                        }
                    }
                    return;
                }
                if resp.dragged() || resp.drag_stopped() {
                    return;
                }
            }
        }
        if resp.drag_started_by(egui::PointerButton::Primary) {
            // Where the button went down: egui only calls it a drag once the pointer has moved a
            // few points, and from there small targets (nodes, handles, the page's edges) would
            // be missed.
            if let Some(p) = ctx.input(|i| i.pointer.press_origin()).or(pos) {
                self.press(&ctx, tool, p, mods);
            }
        } else if resp.clicked() {
            if let Some(p) = pos {
                self.press(&ctx, tool, p, mods);
                self.release(tool, p, mods);
            }
        }
        if resp.dragged() {
            if let Some(p) = pos {
                self.drag_to(p, mods);
            }
        }
        if resp.drag_stopped() {
            match pos {
                Some(p) => self.release(tool, p, mods),
                None => self.drag = Drag::None,
            }
        }
        if resp.double_clicked() {
            if let Some(p) = pos {
                self.double_click(tool, p);
            }
        }
    }

    fn set_cursor(&self, ctx: &egui::Context, tool: Tool) {
        use egui::CursorIcon as C;
        // A chosen table's lines and tabs.
        if matches!(self.drag, Drag::None | Drag::TableLine { .. }) {
            if let Some(c) = ctx.input(|i| i.pointer.hover_pos()).filter(|h| self.canvas_rect.contains(*h)).and_then(|h| self.table_cursor(h)) {
                ctx.set_cursor_icon(c);
                return;
            }
        }
        let c = match tool {
            Tool::Hand => {
                if matches!(self.drag, Drag::Pan { .. }) {
                    C::Grabbing
                } else {
                    C::Grab
                }
            }
            Tool::Zoom => C::ZoomIn,
            Tool::ArtText | Tool::FrameText => C::Text,
            Tool::Move if self.hover_id.is_some() => C::Move,
            Tool::Move | Tool::Node => C::Default,
            Tool::Eyedropper | Tool::Fill | Tool::Bucket => C::PointingHand,
            // Trace: a hand over the pictures; the cross while picking the background's colour.
            Tool::Trace if !self.trace.picking => C::PointingHand,
            // Graph: the arrow over diagrams (a click on the Lienzo makes one); the cross links.
            Tool::Diagram => C::Default,
            Tool::GraphLink => C::Crosshair,
            // Chart: a hand over charts (picks a series), the cross to draw a new one.
            Tool::Chart if self.hover_id.is_some() => C::PointingHand,
            _ => C::Crosshair,
        };
        if let Some(p) = ctx.input(|i| i.pointer.hover_pos()) {
            if self.canvas_rect.contains(p) && self.dialog.is_none() {
                ctx.set_cursor_icon(c);
            }
        }
    }

    fn press(&mut self, ctx: &egui::Context, tool: Tool, pos: Pos2, mods: egui::Modifiers) {
        // Another tool on the Lienzo ends the formula being edited.
        if self.math_edit.is_some() && tool != Tool::Formula {
            self.math_end();
        }
        // A text of Graph or Chart being typed in: the caret, or a sweep (src/richedit.rs).
        if self.rich_press(pos, mods) {
            return;
        }
        // «Anclar a texto» waiting for its text: the click anchors there (src/anchors.rs).
        if self.anchor_pick.is_some() && tool != Tool::Hand {
            let now = ctx.input(|i| i.time);
            self.anchor_pick_press(pos, now);
            return;
        }
        // A wrap contour being edited: its nodes move, its line takes new ones; a press anywhere
        // else ends it and goes on to the tool.
        if self.wrap_edit.is_some() && tool != Tool::Hand && self.wrap_edit_press(pos, mods.alt) {
            return;
        }
        // A guide in rotation mode: its centre point and handles; a press anywhere else ends it
        // (panning with Space keeps it).
        if tool != Tool::Hand && self.guide_turn_press(pos, mods) {
            return;
        }
        // A press anywhere but on a guide it moves lets the chosen guide go: it shows in its own
        // colour again.
        if tool != Tool::Hand {
            let on_guide = tool == Tool::Move && self.movable_guide_at(pos);
            self.guide_ui.pressed(on_guide);
        }
        let now = ctx.input(|i| i.time);
        let Some(tab) = self.docs.get(self.active) else { return };
        let (page, pt) = self.page_point(tab, pos);
        let tol = 4.0 / tab.zoom;
        // A press on the Lienzo lets a chosen gradient colour go (a click on a colour chooses it
        // again when it is let go).
        self.grad_stop = None;
        // Pixel: a click outside the opened picture closes it (back to object editing); brushes,
        // pixel selections and the view's tools leave it open. Its layers' handles just outside
        // its edge still count as inside, and so do the boxes and handles of its layers that
        // reach out of it.
        let tab = &self.docs[self.active];
        if tab.open_pic.is_some() && !crate::picture::keeps_open(tool) && !tab.in_open(page, pt, 14.0 / tab.zoom) && !self.reaches_open(tool, page, pt, pos) {
            self.close_picture();
        }
        // A click outside the text being edited ends editing (except with the text tools).
        if !matches!(tool, Tool::ArtText | Tool::FrameText) {
            self.docs[self.active].text = None;
        }
        // Graph's and Chart's tools pick any other object under them (chosen with the selection,
        // ready to move, scale or edit), so everything on the page answers in these modes too.
        let tool = if matches!(tool, Tool::Diagram | Tool::GraphLink | Tool::Chart | Tool::Cell | Tool::Pack) {
            let hit = self.docs[self.active].pages().get(page).and_then(|pg| crate::tools::hit_test(pg, pt, tol, false));
            let own = hit.and_then(|id| self.docs[self.active].doc.get(id)).is_some_and(|n| match (&n.kind, tool) {
                (Kind::Shape(s), Tool::Chart) => matches!(s.geom, Geom::Chart(_)),
                (Kind::Shape(s), Tool::Cell) => matches!(s.geom, Geom::Table(_)),
                (Kind::Shape(s), Tool::Pack) => matches!(s.geom, Geom::Pack(_)),
                (Kind::Shape(s), _) => matches!(s.geom, Geom::Diagram(_)),
                _ => false,
            });
            if hit.is_some() && !own {
                self.set_tool(Tool::Move);
                Tool::Move
            } else {
                tool
            }
        } else {
            tool
        };
        // Recortar, Cuchilla, Borrador, Silueta and Mezcla keep the chosen objects' box: its
        // handles scale, turn and slant them; with nothing chosen they do nothing.
        if self.cut_box(tool) {
            // Objetos en trazado: its path's handles first.
            if tool == Tool::OnPath && self.onpath_press_handle(pos) {
                return;
            }
            if self.press_handles(page, pt, pos) || self.cut_needs_choice(tool, page, now) {
                return;
            }
        }
        // Fórmula: the chosen picture, formula or graph keeps its box (not while a formula is
        // typed): its handles scale, turn and slant it.
        if tool == Tool::Formula && self.math_edit.is_none() && self.press_handles(page, pt, pos) {
            return;
        }
        // The tools of interact2.rs (3-point shapes, connectors, tables, effects, pages...).
        if self.press_extra(tool, page, pt, mods) {
            return;
        }
        match tool {
            Tool::Hand => {
                let tab = &self.docs[self.active];
                self.drag = Drag::Pan { start_pan: tab.pan, start: pos };
            }
            // Trace: the picture to trace, or (picking) the background's colour on it.
            Tool::Trace => self.trace_press(page, pt, pos),
            Tool::Zoom => self.drag = Drag::ZoomRect { start: pos, cur: pos },
            Tool::Move => self.press_move(page, pt, pos, mods),
            Tool::Node => self.press_node(page, pt, pos, mods, ctx.input(|i| i.pointer.primary_down())),
            Tool::Pen => {
                // ⌘ held with the Pen chooses a smooth node: it doesn't turn snapping off too. The
                // stretch from the last node may also meet a path square or touch a curve.
                let from = crate::snapping::pen_last(&self.docs[self.active]).filter(|l| l.0 == page).map(|l| l.1);
                let pt = self.snapped_from(page, pt, from, &[], egui::Modifiers { command: false, ..mods });
                self.press_pen(page, pt, pos)
            }
            // The Pencil's line starts where it snaps (and ends where it snaps, when let go).
            Tool::Pencil => {
                let pt = self.snapped(page, pt, &[], mods);
                self.drag = Drag::Free { page, tool, pts: vec![pt] };
            }
            Tool::VBrush | Tool::Calligraphic => self.drag = Drag::Free { page, tool, pts: vec![pt] },
            // Every shape of «Formas y figuras» is dragged out like the rectangle (a click makes it
            // 100 points wide).
            Tool::Rect | Tool::Ellipse | Tool::Polygon | Tool::Star | Tool::Shape(_) | Tool::Line | Tool::RectFrame | Tool::EllipseFrame => {
                // What was just drawn keeps its box: its handles resize it, its corners turn it,
                // and its own handles (corners, points) change it.
                if self.press_shape_handle(pt, pos, mods) || self.press_handles(page, pt, pos) {
                    return;
                }
                let pt = self.snapped(page, pt, &[], mods);
                self.drag = Drag::Create { page, tool, start: pt, node: None };
            }
            Tool::FrameText | Tool::ArtText => {
                let tab = &self.docs[self.active];
                // Inside an opened picture (Pixel): its texts.
                let hit = tab.open_hit(page, pt, tol).or_else(|| tab.pages().get(page).and_then(|pg| hit_test(pg, pt, tol, true)));
                let hit_text = hit.filter(|id| matches!(tab.doc.get(*id).map(|n| &n.kind), Some(Kind::Text(_))));
                let hit_table = hit.is_some_and(|id| matches!(tab.doc.get(id).map(|n| &n.kind), Some(Kind::Shape(s)) if matches!(s.geom, Geom::Table(_))));
                if hit_table {
                    // A table (in a text frame or on its own): its cells, as in Board — a click
                    // types into one, a drag chooses several.
                    self.docs[self.active].text = None;
                    self.cell_press(page, pt, mods.shift);
                } else if hit_text.is_none() && hit.is_some_and(|id| self.edit_text_at_object(id)) {
                    // An object anchored in a text (with its paragraph or as a character): chosen
                    // as text there, for the paragraph's options (2026-12-26).
                } else if let Some(id) = hit_text {
                    self.begin_text_edit(id, Some(pt), mods.shift);
                    self.drag = Drag::TextSelect { node: id };
                } else if self.text_tool_pick(page, pt) {
                    // A chart's or a diagram's text: taken for Carácter and Párrafo (modetext.rs).
                } else if self.type_on_outline(page, pt, tol * 1.5) {
                    // On the edge of a shape or a line: text along it (text on a path).
                } else {
                    // The Text tool: dragging draws a text frame; a click (let go without moving)
                    // makes artistic text there instead (see release), or, outside a text being
                    // edited, ends its editing (the tool stays chosen). Where it starts snaps to
                    // guides, the grid and other objects, as shapes do.
                    self.text_click_ends = self.docs[self.active].text.is_some();
                    self.docs[self.active].text = None;
                    let start = self.snapped(page, pt, &[], mods);
                    self.drag = Drag::Create { page, tool: Tool::FrameText, start, node: None };
                }
            }
            // On the chosen object's gradient, its ends and stops are dragged; elsewhere a drag
            // lays a new gradient.
            Tool::Gradient => {
                // A pattern, texture, dots or procedural fill: its tile's handles first.
                if !self.press_grad_handle(pos) && !self.press_fill_gizmo(pos) {
                    self.drag = Drag::GradientDrag { page, start: pt, cur: pt };
                }
            }
            Tool::Fill => {
                let fill = self.fill.clone();
                let tab = &self.docs[self.active];
                // Inside an opened picture (Pixel): its layers.
                if let Some(id) = tab.open_hit(page, pt, tol).or_else(|| tab.pages().get(page).and_then(|pg| hit_test(pg, pt, tol, true))) {
                    self.edit("Relleno", |t| {
                        if let Some(n) = t.doc.get_mut(id) {
                            match &mut n.kind {
                                Kind::Shape(s) => s.fill = fill,
                                Kind::Text(tx) => tx.fill = fill,
                                _ => {}
                            }
                        }
                    });
                }
            }
            // In every studio: a line dragged across the chosen objects splits them, straight, or
            // following the pointer with ⌥ held (a click on a chosen curve still cuts it there).
            Tool::Knife => {
                self.drag = if mods.alt { Drag::KnifeFree { page, pts: vec![pt] } } else { Drag::KnifeLine { page, start: pt, cur: pt } };
            }
            // In every mode as in Draw and Form: the chosen objects take the colour (their fill,
            // or their outline with ⌥); in Pixel the brushes paint with it too (the main colour,
            // or the second one with ⌥).
            Tool::Eyedropper => {
                if let Some(c) = self.sample_exact(page, pt) {
                    if mods.alt {
                        self.stroke.paint = Paint::Solid(c);
                        self.apply_paint_to_selection(false);
                    } else {
                        self.fill = Paint::Solid(c);
                        self.apply_paint_to_selection(true);
                    }
                    if self.persona == Persona::Pixel {
                        if mods.alt {
                            self.bg = c;
                        } else {
                            self.fg = c;
                        }
                    }
                }
            }
            Tool::MarqueeRect | Tool::MarqueeEllipse | Tool::Lasso => {
                let op = sel_op(mods, self.sel_opts.op);
                self.drag = Drag::SelShape { page, tool, start: pt, pts: vec![pt], op };
            }
            Tool::PolyLasso => {
                let op = sel_op(mods, self.sel_opts.op);
                match &mut self.drag {
                    Drag::SelShape { tool: Tool::PolyLasso, pts, .. } => pts.push(pt),
                    _ => self.drag = Drag::SelShape { page, tool, start: pt, pts: vec![pt, pt], op },
                }
            }
            Tool::Wand => {
                let op = sel_op(mods, self.sel_opts.op);
                self.magic_wand(page, pt, op);
            }
            Tool::Crop => {
                self.drag = Drag::CropDrag { page, start: pt };
                self.crop = Some((page, kurbo::Rect::from_points(pt, pt)));
            }
            Tool::Bucket => self.bucket_fill(page, pt, now),
            t if is_pixel_brush(t) => {
                if t == Tool::Clone && mods.alt {
                    if let Some(lid) = self.ensure_pixel_layer(page, false) {
                        if let Some(lp) = self.layer_px(lid, pt) {
                            self.clone_src = Some((lid, lp.0, lp.1));
                            self.notify("Origen del tampón definido", now);
                        }
                    }
                    return;
                }
                self.begin_paint(page, pt, t);
            }
            _ => {}
        }
    }

    /// A page's own guide within 3 points of the pointer where it shows (guides shown), as (page,
    /// index): the nearest, the page under the pointer first (src/guides.rs).
    pub(crate) fn guide_at(&self, pos: Pos2) -> Option<(usize, usize)> {
        if !self.settings.guides {
            return None;
        }
        let tab = self.docs.get(self.active)?;
        let (under, _) = self.page_point(tab, pos);
        let mut best: Option<((usize, usize), f32)> = None;
        for (page, pg) in tab.pages().iter().enumerate() {
            let a = crate::canvas::xf_to_screen(tab, self.canvas_rect, page);
            let zone = crate::guides::guide_zone(tab, page);
            for (i, g) in pg.guides.iter().enumerate() {
                let Some(d) = crate::guides::guide_on_screen(a, g, zone, self.canvas_rect).map(|(s, e)| crate::guides::seg_dist(pos, s, e)).filter(|d| *d <= 3.0) else { continue };
                let d = if page == under { d - 0.01 } else { d };
                if best.is_none_or(|b| d < b.1) {
                    best = Some(((page, i), d));
                }
            }
        }
        best.map(|b| b.0)
    }

    /// The selection's box under the pointer (Move and the drawing tools show it): its centre
    /// point moves, a handle scales, just outside a corner turns it about the centre point. True
    /// when one was taken.
    fn press_handles(&mut self, page: usize, pt: Point, pos: Pos2) -> bool {
        let rect = self.canvas_rect;
        let tab = &self.docs[self.active];
        let (Some((frame, b)), Some(sp)) = (tab.sel_box(), tab.sel_page()) else { return false };
        if sp != page || tab.text.is_some() {
            return false;
        }
        // The box as it is on screen: one object's turns and slants with it.
        let corners = crate::tools::box_corners(crate::canvas::xf_to_screen(tab, rect, sp) * frame, b);
        let center = tab.pivot_point().unwrap_or(frame * b.center());
        // (The Cut group's tools show no centre point: a drag from the middle is theirs.)
        if !crate::tools::box_without_centre(self.tool()) && crate::canvas::page_to_screen(tab, rect, sp, center).distance(pos) <= 7.0 {
            self.drag = Drag::Pivot { page };
            return true;
        }
        let orig: Vec<(u64, Node)> = tab.sel.iter().filter_map(|id| tab.doc.get(*id).map(|n| (*id, n.clone()))).collect();
        match crate::tools::handle_zone(&corners, pos) {
            Some(crate::tools::HandleZone::Scale(i)) => {
                self.docs[self.active].snapshot("Escalar");
                // A paragraph frame's content, kept for ⇧⌘ (src/framescale.rs).
                let ids: Vec<u64> = orig.iter().map(|(id, _)| *id).collect();
                self.keep_frame_content(&ids);
                self.drag = Drag::Scale { page, handle: i, frame, bounds: b, orig };
                true
            }
            Some(crate::tools::HandleZone::Rotate(_)) => {
                let a = (pt.y - center.y).atan2(pt.x - center.x);
                self.docs[self.active].snapshot("Rotar");
                self.drag = Drag::Rotate { page, center, start_angle: a, orig };
                true
            }
            Some(crate::tools::HandleZone::Skew(i)) => {
                self.docs[self.active].snapshot("Inclinar");
                self.drag = Drag::Skew { page, handle: i, frame, bounds: b, start: pt, orig };
                true
            }
            None => false,
        }
    }

    pub(crate) fn press_move(&mut self, page: usize, pt: Point, pos: Pos2, mods: egui::Modifiers) {
        // A guide under the pointer is moved (on every page with ⌥ or when the page options link
        // them); dropped on a ruler it goes away. A locked one stays. An object under the pointer
        // comes first: an edge snapped onto a guide picks the object, not the guide.
        let over_object = {
            let tab = &self.docs[self.active];
            let tol = 4.0 / tab.zoom;
            tab.pages().get(page).and_then(|pg| hit_test(pg, pt, tol, true)).is_some()
        };
        if !over_object && self.guide_press(pos, mods) {
            return;
        }
        // Relleno on a mesh fill: its nodes come first.
        if self.mesh_press(pt) {
            return;
        }
        // The chosen object's effects show their handles on it (a transparency's ends, a shadow's
        // offset, an extrusion, an envelope, a perspective, a warp): they come first.
        if self.docs[self.active].sel.len() == 1 {
            let zoom = self.docs[self.active].zoom;
            if let Some((id, kind, idx, _)) = self.live_fx_handles().into_iter().find(|h| h.3.distance(pt) <= 8.0 / zoom) {
                let tab = &mut self.docs[self.active];
                if let Some(orig) = tab.doc.get(id).cloned() {
                    tab.snapshot(match kind {
                        4 => "Transparencia",
                        5 => "Sombra",
                        3 => "Extrusión",
                        2 => "Deformación",
                        1 => "Perspectiva",
                        _ => "Envoltura",
                    });
                    self.drag = Drag::FxHandle { node: id, kind, idx, orig };
                }
                return;
            }
        }
        // The chosen object's gradient shows on it: its ends turn and stretch it, its stops slide
        // along it (drawn over the box's handles, they come first).
        if self.docs[self.active].sel.len() == 1 && (self.press_repeat_handle(pos) || self.press_grad_handle(pos) || self.press_fill_gizmo(pos)) {
            return;
        }
        // A chosen table's tabs, corner and «=» «||» handles, round it, come before the box's
        // turning and slanting zones (not its handles).
        if self.table_chrome_at(pos).is_some() && self.table_press(page, pt, pos, mods) {
            return;
        }
        if self.press_handles(page, pt, pos) {
            return;
        }
        // A chosen table: its tabs, the lines between its cells and (pressed again) its cells.
        if self.table_press(page, pt, pos, mods) {
            return;
        }
        // A chosen diagram pressed again on one of its nodes: that node moves on its own.
        if self.graph_press_inside(page, pt, mods) {
            return;
        }
        // A chart: its texts are chosen (and its titles and legend dragged) on their own, its
        // values choose their series; empty space chooses the whole chart.
        if self.chart_press_inside(page, pt, mods) {
            return;
        }
        let tab = &self.docs[self.active];
        let tol = 4.0 / tab.zoom;
        // Inside an opened picture (Pixel): its layer under the pointer. On its own pixels it is
        // chosen (its bottom layer) and a drag frames its layers; it doesn't move.
        let inside = tab.open_hit(page, pt, tol);
        if inside.is_some() && inside == tab.open_pic {
            let tab = &mut self.docs[self.active];
            if !mods.shift {
                tab.sel = inside.into_iter().collect();
            }
            tab.page = page;
            self.drag = Drag::Marquee { page, start: pt, cur: pt, add: mods.shift };
            return;
        }
        // ⌘ (Ctrl) on the chosen object inside a clipping mask (or a frame), under the pointer:
        // that object is dragged inside it (asked for on 2026-12-27); a ⌘-click that doesn't move
        // still goes down the stack, when let go.
        let held_inner = match tab.sel.as_slice() {
            [only] if mods.command && !mods.shift && inside.is_none() => {
                let only = *only;
                (in_clip_mask(tab, only) && tab.doc.get(only).is_some_and(|n| crate::tools::node_hit(n, pt, tol))).then_some(only)
            }
            _ => None,
        };
        let hit = held_inner.or(inside).or_else(|| {
            tab.pages().get(page).and_then(|pg| {
                // ⌘-clicks (Ctrl) at one spot go down the stack: each one picks the object under
                // the one chosen, and after the bottom one, the top one again.
                if mods.command && !mods.shift {
                    let under = crate::tools::hits_at(pg, pt, tol);
                    if let [only] = tab.sel.as_slice() {
                        if let Some(i) = under.iter().position(|x| x == only) {
                            return under.get((i + 1) % under.len()).copied();
                        }
                    }
                }
                hit_test(pg, pt, tol, mods.command)
            })
        });
        // A frame or clipping mask already chosen, pressed again on what it holds: that content
        // is chosen, to move, turn, flip, scale or bend it inside the frame.
        let hit = match hit {
            Some(id) if tab.sel == [id] && !mods.shift => tab
                .doc
                .get(id)
                .and_then(|n| match &n.kind {
                    Kind::Shape(_) if !n.children.is_empty() => n.children.iter().rev().find(|c| c.visible && !c.locked && crate::tools::node_hit(c, pt, tol)).map(|c| c.id),
                    _ => None,
                })
                .or(Some(id)),
            h => h,
        };
        self.cmd_cycle = held_inner.map(|_| (page, pt));
        let tab = &mut self.docs[self.active];
        match hit {
            Some(id) => {
                if mods.shift {
                    if let Some(i) = tab.sel.iter().position(|x| *x == id) {
                        tab.sel.remove(i);
                        return;
                    }
                    tab.sel.push(id);
                } else if !tab.sel.contains(&id) {
                    tab.sel = vec![id];
                }
                tab.page = page;
                let mut ids = tab.sel.clone();
                // (An opened picture stays where it is: its layers move.)
                ids.retain(|i| tab.page_of(*i) == Some(page) && tab.open_pic != Some(*i));
                let dirty_before = tab.dirty;
                if mods.alt {
                    tab.snapshot("Duplicar");
                    let mut copies = vec![];
                    for id in &ids {
                        if let Some(p) = tab.doc.find(*id) {
                            let mut n = tab.doc.node(&p).unwrap().clone();
                            let mut next = tab.doc.next_id + 1;
                            n.reassign_ids(&mut next);
                            tab.doc.next_id = next;
                            let nid = n.id;
                            if let Some((list, i)) = tab.doc.siblings_mut(&p) {
                                list.insert(i + 1, n);
                            }
                            copies.push(nid);
                        }
                    }
                    duplicate_stories(&mut tab.doc, &copies);
                    tab.sel = copies.clone();
                    ids = copies;
                } else {
                    tab.snapshot("Mover");
                }
                let orig: Vec<(u64, Node)> = ids.iter().filter_map(|id| tab.doc.get(*id).map(|n| (*id, n.clone()))).collect();
                let bounds = orig.iter().filter_map(|(_, n)| n.page_bounds()).reduce(|a, b| a.union(b)).unwrap_or(kurbo::Rect::ZERO);
                self.drag = Drag::MoveSel { page, start: pt, orig, bounds, moved: false, was_dirty: dirty_before };
            }
            None => {
                if !mods.shift {
                    tab.sel.clear();
                }
                tab.page = page;
                self.drag = Drag::Marquee { page, start: pt, cur: pt, add: mods.shift };
            }
        }
    }

    /// The nodes of object `id` chosen with the Node tool (sub-path, node), the last clicked first.
    pub(crate) fn nodes_chosen(&self, id: u64) -> Vec<(usize, usize)> {
        let mut v: Vec<(usize, usize)> = vec![];
        for (n, s, i) in self.node_sel.iter().chain(self.node_more.iter()) {
            if *n == id && !v.contains(&(*s, *i)) {
                v.push((*s, *i));
            }
        }
        v
    }

    fn node_chosen(&self, key: (u64, usize, usize)) -> bool {
        self.node_sel == Some(key) || self.node_more.contains(&key)
    }

    /// A live shape's own handle under the pointer (a rectangle's corner, a star's points): its
    /// drag starts. ⇧ on a corner adds it to the corners chosen (or takes it out).
    pub(crate) fn press_shape_handle(&mut self, pt: Point, pos: Pos2, mods: egui::Modifiers) -> bool {
        let rect = self.canvas_rect;
        let tab = &self.docs[self.active];
        for id in tab.sel.clone() {
            let Some(n) = tab.doc.get(id) else { continue };
            let Kind::Shape(s) = &n.kind else { continue };
            if !crate::tools::has_shape_handles(&s.geom) {
                continue;
            }
            let Some(sp) = tab.page_of(id) else { continue };
            let a = s.xf.a();
            let scale = a.determinant().abs().sqrt().max(1e-6) * tab.zoom;
            for (h, lp) in crate::tools::shape_handles(s, 12.0 / scale) {
                let sq = crate::canvas::page_to_screen(tab, rect, sp, a * lp);
                if sq.distance(pos) > 7.0 {
                    continue;
                }
                if let crate::tools::ShapeHandle::Corner(i) = h {
                    let key = (id, i);
                    self.corner_sel.retain(|k| k.0 == id);
                    if mods.shift {
                        if let Some(k) = self.corner_sel.iter().position(|k| *k == key) {
                            self.corner_sel.remove(k);
                        } else {
                            self.corner_sel.push(key);
                        }
                        return true;
                    } else if !self.corner_sel.contains(&key) {
                        self.corner_sel.clear();
                    }
                }
                let orig = n.clone();
                let tab = &mut self.docs[self.active];
                tab.snapshot("Ajustar la forma");
                self.drag = Drag::ShapeHandle { node: id, handle: h, start: pt, orig };
                return true;
            }
        }
        false
    }

    /// A press with the Node tool (`dragging`: the button is still down, a drag begins; else it
    /// was a click).
    fn press_node(&mut self, page: usize, pt: Point, pos: Pos2, mods: egui::Modifiers, dragging: bool) {
        // An artistic text chosen: its characters' nodes and box (src/charnodes.rs).
        if self.char_nodes_press(pos, mods) {
            return;
        }
        // The chosen nodes' box (⌥ double click on them): its handles and centre point; a press
        // anywhere else but on those nodes ends it (src/pennodes.rs).
        if self.press_node_box(pos) {
            return;
        }
        if self.press_shape_handle(pt, pos, mods) {
            return;
        }
        let rect = self.canvas_rect;
        let tab = &self.docs[self.active];
        let tol = 4.0 / tab.zoom;
        for id in tab.sel.clone() {
            let Some(n) = tab.doc.get(id) else { continue };
            let Kind::Shape(s) = &n.kind else { continue };
            // Rectangles, polygons and stars keep their own handles (convert them to curves for
            // their nodes).
            if crate::tools::has_shape_handles(&s.geom) {
                continue;
            }
            let Some(sp) = tab.page_of(id) else { continue };
            let path = match &s.geom {
                Geom::Path(p) => p.clone(),
                g => VPath::from_bez(&g.to_bez()),
            };
            let xf = s.xf.a();
            for (si, sub) in path.subs.iter().enumerate() {
                for (ni, nd) in sub.nodes.iter().enumerate() {
                    for (part, q) in [(NodePart::In, nd.cin), (NodePart::Out, nd.cout), (NodePart::Anchor, nd.p)] {
                        if part != NodePart::Anchor && q == nd.p {
                            continue;
                        }
                        let sq = crate::canvas::page_to_screen(tab, rect, sp, xf * Point::new(q[0], q[1]));
                        if sq.distance(pos) <= 7.0 {
                            // A ⇧ drag on a chosen node moves it with the others chosen (in
                            // steps of 5°); only a ⇧ click takes it out of them.
                            let shift_drag = dragging && mods.shift && part == NodePart::Anchor && self.node_chosen((id, si, ni));
                            // ⇧ on a chosen node with others lying on it (the ends of two parts
                            // that meet): the next of those is added, so both can be chosen.
                            if part == NodePart::Anchor && mods.shift && !shift_drag && self.node_chosen((id, si, ni)) {
                                if let Some(k) = self.unchosen_beneath((id, si, ni)) {
                                    if let Some(p) = self.node_sel {
                                        self.node_more.push(p);
                                    }
                                    self.node_sel = Some(k);
                                    return;
                                }
                            }
                            let mut orig = n.clone();
                            if let Kind::Shape(s2) = &mut orig.kind {
                                s2.geom = Geom::Path(path.clone());
                            }
                            let key = (id, si, ni);
                            if part != NodePart::Anchor {
                                self.node_sel = Some(key);
                            } else if mods.shift && !shift_drag {
                                // ⇧ adds the node to the ones chosen, or takes it out.
                                if self.node_sel == Some(key) {
                                    self.node_sel = self.node_more.pop();
                                } else if let Some(k) = self.node_more.iter().position(|x| *x == key) {
                                    self.node_more.remove(k);
                                } else {
                                    if let Some(p) = self.node_sel {
                                        self.node_more.push(p);
                                    }
                                    self.node_sel = Some(key);
                                }
                            } else if self.node_chosen(key) {
                                // One of those chosen: they all move together.
                                if let Some(p) = self.node_sel.filter(|p| *p != key) {
                                    self.node_more.push(p);
                                }
                                self.node_more.retain(|x| *x != key);
                                self.node_sel = Some(key);
                            } else {
                                self.node_sel = Some(key);
                                self.node_more.clear();
                            }
                            // ⇧ keeps the nodes chosen in the other paths being edited (two ends
                            // of two paths can be joined); a drag edits this path's own.
                            if !(mods.shift && part == NodePart::Anchor) {
                                self.node_more.retain(|x| x.0 == id);
                            }
                            if !self.node_chosen(key) && part == NodePart::Anchor {
                                return;
                            }
                            let tab = &mut self.docs[self.active];
                            tab.snapshot("Editar nodos");
                            replace_node(&mut tab.doc, id, orig.clone());
                            self.drag = Drag::NodeEdit { node: id, sub: si, idx: ni, part, start: pt, orig };
                            return;
                        }
                    }
                }
            }
        }
        // Off the nodes: a stretch between two of them is dragged (the path stays where it is);
        // inside a path being edited (its fill) or off any object, with a shape chosen, a box
        // picks nodes (src/pennodes.rs).
        let press = crate::pennodes::node_press(tab, rect, page, pt, pos);
        // A guide there (off the nodes and stretches of the paths being edited, and off other
        // objects) is chosen and moved, as with the selection.
        if matches!(press, crate::pennodes::NodePress::Marquee { .. }) && self.guide_press(pos, mods) {
            return;
        }
        match press {
            crate::pennodes::NodePress::Segment(id, s, k, t) => {
                self.press_segment(id, s, k, t, pos, mods);
                return;
            }
            crate::pennodes::NodePress::Marquee { on } => {
                if !mods.shift {
                    self.node_sel = None;
                    self.node_more.clear();
                }
                self.drag = Drag::NodeMarquee { page, start: pt, cur: pt, add: mods.shift, on };
                return;
            }
            crate::pennodes::NodePress::Other => {}
        }
        let tab = &self.docs[self.active];
        let hit = tab.pages().get(page).and_then(|pg| hit_test(pg, pt, tol, true));
        // Outside the paths being edited (on another object, on nothing, on another Lienzo):
        // node editing goes on, only a double click outside ends it. A drag draws a box that
        // chooses nodes of the paths being edited alone (no object under or over them is
        // picked); a click lets the nodes go, a ⇧ click on another path edits its nodes too.
        if crate::pennodes::editing_paths(tab) && hit.is_none_or(|id| !tab.sel.contains(&id)) {
            if !mods.shift {
                self.node_sel = None;
                self.node_more.clear();
            }
            self.drag = Drag::NodeMarquee { page, start: pt, cur: pt, add: mods.shift, on: false };
            return;
        }
        self.node_sel = None;
        self.node_more.clear();
        // Another object, or nothing: the path's editing ends and it's back to the Selection,
        // which picks it (or nothing).
        if hit.is_none_or(|id| !tab.sel.contains(&id)) && !mods.shift {
            self.set_tool(Tool::Move);
            self.press_move(page, pt, pos, mods);
            return;
        }
        let tab = &mut self.docs[self.active];
        match hit {
            Some(id) => {
                if mods.shift {
                    if !tab.sel.contains(&id) {
                        tab.sel.push(id);
                    }
                } else {
                    tab.sel = vec![id];
                }
                tab.page = page;
                let orig: Vec<(u64, Node)> = tab.sel.iter().filter_map(|i| tab.doc.get(*i).map(|n| (*i, n.clone()))).collect();
                let bounds = orig.iter().filter_map(|(_, n)| n.page_bounds()).reduce(|a, b| a.union(b)).unwrap_or(kurbo::Rect::ZERO);
                let was_dirty = tab.dirty;
                tab.snapshot("Mover");
                self.drag = Drag::MoveSel { page, start: pt, orig, bounds, moved: false, was_dirty };
            }
            None => {
                tab.sel.clear();
                self.drag = Drag::Marquee { page, start: pt, cur: pt, add: false };
            }
        }
    }

    fn press_pen(&mut self, page: usize, pt: Point, pos: Pos2) {
        let rect = self.canvas_rect;
        let stroke = if self.stroke.visible() { self.stroke.clone() } else { StrokeStyle::solid(Rgba::BLACK, 1.0) };
        let tab = &mut self.docs[self.active];
        if let Some(id) = tab.pen {
            // On the first node (where the close cue shows): a click closes the curve and a drag
            // also shapes that node's handles; then the curve stays chosen with the selection.
            if crate::pennodes::pen_close_target(tab, rect, pos).is_some() {
                tab.snapshot("Cerrar curva");
                let mut orig = None;
                if let Some(Node { kind: Kind::Shape(ShapeData { geom: Geom::Path(p), .. }), .. }) = tab.doc.get_mut(id) {
                    if let Some(s) = p.subs.last_mut() {
                        s.closed = true;
                        orig = s.nodes.first().copied();
                    }
                }
                tab.pen = None;
                tab.touch();
                match orig {
                    Some(orig) => self.drag = Drag::PenClose { node: id, orig },
                    None => self.set_tool(Tool::Move),
                }
                return;
            }
            tab.snapshot("Pluma");
            if let Some(Node { kind: Kind::Shape(ShapeData { geom: Geom::Path(p), .. }), .. }) = tab.doc.get_mut(id) {
                if let Some(s) = p.subs.last_mut() {
                    s.nodes.push(PNode::corner(pt.x, pt.y));
                }
            }
            tab.touch();
            self.drag = Drag::PenDrag { node: id };
        } else {
            tab.snapshot("Pluma");
            let id = tab.doc.new_id();
            let node = Node::new(id, "Curva", Kind::Shape(ShapeData { geom: Geom::Path(VPath { subs: vec![SubPath { nodes: vec![PNode::corner(pt.x, pt.y)], closed: false }] }), fill: Paint::None, stroke, xf: Xf::default(), frame: false }));
            tab.insert(page, node);
            tab.pen = Some(id);
            self.drag = Drag::PenDrag { node: id };
        }
    }

    /// A point on page `page` snapped with the person's snapping choices (⌘ held turns snapping
    /// off for the moment), the objects in `skip` left out; what it hit is remembered to show.
    pub(crate) fn snapped(&mut self, page: usize, p: Point, skip: &[u64], mods: egui::Modifiers) -> Point {
        self.snapped_from(page, p, None, skip, mods)
    }

    /// `snapped`, for a line drawn from `from`: it may also meet a path square or touch a curve
    /// (perpendicular and tangent snapping).
    pub(crate) fn snapped_from(&mut self, page: usize, p: Point, from: Option<Point>, skip: &[u64], mods: egui::Modifiers) -> Point {
        let hit = self.snap_hit(page, p, from, skip, mods);
        self.show_snap(page, hit.as_ref());
        hit.map_or(p, |h| h.at)
    }

    /// A point snapped to guides, objects (their edges and middles) and their nodes, whatever
    /// else the magnet's list has (for reference points: the repeat's centre and axis).
    pub(crate) fn snapped_to_refs(&mut self, page: usize, p: Point, skip: &[u64], mods: egui::Modifiers) -> Point {
        let saved = self.settings.snap_to;
        let mut o = saved;
        o.guides = true;
        o.bounds = true;
        o.centers = true;
        o.nodes = true;
        o.show = true;
        self.settings.snap_to = o;
        let q = self.snapped(page, p, skip, mods);
        self.settings.snap_to = saved;
        q
    }

    fn drag_to(&mut self, pos: Pos2, mods: egui::Modifiers) {
        if self.rich_drag(pos) {
            return;
        }
        if self.drag_extra(pos, mods) {
            return;
        }
        // Node editing: a stretch, the chosen nodes' box (src/pennodes.rs).
        if self.node_drag_to(pos, mods) {
            return;
        }
        // Guides: moved, turned, their centre point slid (src/guides.rs).
        if self.guide_drag_to(pos, mods) {
            return;
        }
        let mut drag = std::mem::replace(&mut self.drag, Drag::None);
        let ai = self.active;
        let zoom = self.docs[ai].zoom;
        match &mut drag {
            Drag::Pan { start_pan, start } => {
                self.docs[ai].pan = *start_pan + (pos - *start);
            }
            // A node of a wrap contour (src/anchors.rs).
            Drag::WrapNode { page, id, index } => {
                let (id, index) = (*id, *index);
                let pt = self.to_page(*page, pos);
                self.wrap_node_drag(id, index, pt);
            }
            Drag::Skew { page, handle, frame, bounds, start, orig } => {
                // Slanted in the box's own units (a turned object slants along its own sides).
                let inv = frame.inverse();
                let pt = inv * self.to_page(*page, pos);
                let fixed = mods.alt.then(|| inv * self.docs[ai].pivot_in_box(*frame, *bounds));
                let (k, deg) = crate::tools::skew_affine(*bounds, *handle, inv * *start, pt, fixed, mods.shift);
                let m = *frame * k * inv;
                let tab = &mut self.docs[ai];
                for (id, n) in orig.iter() {
                    let mut c = n.clone();
                    c.transform_by(m);
                    replace_node(&mut tab.doc, *id, c);
                }
                tab.touch();
                self.hint = format!("Inclinación {deg:.1}°");
            }
            Drag::ShapeHandle { node, handle, start, orig } => {
                // From the shape as it was when pressed, in its own units.
                let corners: Vec<usize> = if mods.alt {
                    match handle {
                        crate::tools::ShapeHandle::Corner(i) => vec![*i],
                        _ => vec![],
                    }
                } else {
                    self.corner_sel.iter().filter(|k| k.0 == *node).map(|k| k.1).collect()
                };
                if let Some(sp) = self.docs[ai].page_of(*node) {
                    let p = self.to_page(sp, pos);
                    let mut n = orig.clone();
                    if let Kind::Shape(s) = &mut n.kind {
                        let inv = s.xf.a().inverse();
                        let (lp, ls) = (inv * p, inv * *start);
                        let mut xf = s.xf;
                        crate::tools::drag_shape_handle(&mut s.geom, *handle, ls, lp, &corners, &mut xf);
                        s.xf = xf;
                    }
                    let tab = &mut self.docs[ai];
                    replace_node(&mut tab.doc, *node, n);
                    tab.touch();
                }
            }
            Drag::Pivot { page } => {
                // It snaps like everything else, to the selection's own corners, middle and nodes too.
                let page = *page;
                let raw = self.to_page(page, pos);
                let p = self.snapped(page, raw, &[], mods);
                self.docs[ai].set_pivot(p);
            }
            Drag::ZoomRect { cur, .. } => *cur = pos,
            Drag::Marquee { page, cur, .. } => *cur = self.to_page(*page, pos),
            Drag::NodeMarquee { page, cur, .. } => *cur = self.to_page(*page, pos),
            Drag::MoveSel { page, start, orig, bounds, moved, .. } => {
                let pt = self.to_page(*page, pos);
                let mut d = pt - *start;
                if mods.shift {
                    if d.x.abs() > d.y.abs() {
                        d.y = 0.0;
                    } else {
                        d.x = 0.0;
                    }
                }
                let skip: Vec<u64> = orig.iter().map(|(i, _)| *i).collect();
                let mut hit = None;
                if self.settings.snap && !mods.command {
                    let o = self.settings.snap_to;
                    let t = crate::tools::snap_targets(&self.docs[ai], *page, &skip, &o, self.settings.grid);
                    let (sd, h) = t.moved_hit(*bounds, d, o.radius as f64 / zoom);
                    // Artistic text: its baselines onto guides too, its box on a guide named (src/selbox.rs).
                    let (sd, h) = if o.guides { crate::selbox::text_onto_guides(&self.docs[ai], *page, orig, *bounds, d, (sd, h), o.radius as f64 / zoom) } else { (sd, h) };
                    d = sd;
                    hit = Some(h);
                }
                self.show_snap(*page, hit.as_ref());
                if d.hypot() > 0.0 {
                    *moved = true;
                }
                let tab = &mut self.docs[ai];
                for (id, n) in orig.iter() {
                    let mut m = n.clone();
                    m.transform_by(Affine::translate(d));
                    replace_node(&mut tab.doc, *id, m);
                }
                tab.touch();
            }
            Drag::Scale { page, handle, frame, bounds, orig } => {
                let skip: Vec<u64> = orig.iter().map(|(i, _)| *i).collect();
                let raw = self.to_page(*page, pos);
                // Everything below is in the box's own units: one object scales along its own
                // sides, turned or slanted as it is.
                let (frame, inv) = (*frame, frame.inverse());
                let pt = inv * self.snapped(*page, raw, &skip, mods);
                let b = *bounds;
                // ⇧ keeps the proportion (by a corner or a side; pictures and groups keep it by a
                // corner anyway), ⌥ grows or shrinks the box round its centre (src/selbox.rs).
                let corner = matches!(handle, 0 | 2 | 4 | 6);
                let proportional_default = orig.iter().any(|(_, n)| matches!(n.kind, Kind::Pixel(_)) || n.is_group());
                let to = crate::selbox::scaled_box(b, *handle, pt, mods.shift || (corner && proportional_default), mods.alt);
                let (x0, y0, x1, y1) = (to.x0, to.y0, to.x1, to.y1);
                // The box reaches the outline's outer edge, and the outline keeps its width: the
                // geometry fills the new box less the outline, so the box ends exactly where dragged.
                let one = orig.len() == 1 && orig[0].1.own_box().map(|(f, _)| f == frame).unwrap_or(false);
                let gb = if one {
                    orig[0].1.geom_box().unwrap_or(b)
                } else {
                    orig.iter().filter_map(|(_, n)| n.geom_page_bounds()).reduce(|a, c| a.union(c)).unwrap_or(b)
                };
                // ⇧: the whole object grows or shrinks, its strokes, corners, effects and what it
                // holds (groups, masks, frames) in proportion.
                let whole = mods.shift;
                let m = if whole {
                    let (sx, sy) = (to.width() / b.width().max(1e-9), to.height() / b.height().max(1e-9));
                    frame * Affine::translate((to.x0, to.y0)) * Affine::scale_non_uniform(sx, sy) * Affine::translate((-b.x0, -b.y0)) * inv
                } else {
                    frame * crate::tools::outline_resize(gb, b, to) * inv
                };
                let k = m.determinant().abs().sqrt();
                let tab = &mut self.docs[ai];
                for (id, n) in orig.iter() {
                    let mut c = n.clone();
                    resize_node(&mut c, m, true);
                    if whole {
                        crate::tools::scale_whole(&mut c, m, k);
                    }
                    replace_node(&mut tab.doc, *id, c);
                }
                tab.touch();
                // Its sides as long as they are on the page.
                let k = tab.doc.unit.pts(tab.doc.dpi);
                let (wv, hv) = (frame * kurbo::Point::new(x1 - x0, 0.0) - frame * kurbo::Point::ZERO, frame * kurbo::Point::new(0.0, y1 - y0) - frame * kurbo::Point::ZERO);
                self.hint = format!("An {:.1}  Al {:.1} {}", wv.hypot() / k, hv.hypot() / k, tab.doc.unit.short());
                // ⇧⌘ (⇧ Ctrl): a paragraph frame's text, tables, charts and pictures grow or
                // shrink with it (asked for on 2026-12-26); without, it flows again as before.
                if self.scale_text_orig.is_some() {
                    let (sx, sy) = (to.width() / b.width().max(1e-9), to.height() / b.height().max(1e-9));
                    self.scale_frame_content(mods.shift && mods.command, sx, sy);
                }
            }
            Drag::Rotate { page, center, start_angle, orig } => {
                let pt = self.to_page(*page, pos);
                let mut a = (pt.y - center.y).atan2(pt.x - center.x) - *start_angle;
                if mods.shift {
                    let step = std::f64::consts::PI / 12.0;
                    a = (a / step).round() * step;
                }
                let r = Affine::translate(center.to_vec2()) * Affine::rotate(a) * Affine::translate(-center.to_vec2());
                let tab = &mut self.docs[ai];
                for (id, n) in orig.iter() {
                    let mut c = n.clone();
                    c.transform_by(r);
                    replace_node(&mut tab.doc, *id, c);
                }
                tab.touch();
                self.hint = format!("Rotación {:.1}°", a.to_degrees());
            }
            Drag::Create { page, tool, start, node } => {
                let raw = self.to_page(*page, pos);
                let skip: Vec<u64> = node.iter().copied().collect();
                // A line may also meet a path square or touch a curve.
                let from = (*tool == Tool::Line).then_some(*start);
                let pt = self.snapped_from(*page, raw, from, &skip, mods);
                let (r, end) = if *tool == Tool::Line {
                    let mut e = pt;
                    if mods.shift {
                        let d = pt - *start;
                        let ang = (d.y.atan2(d.x) / (std::f64::consts::PI / 4.0)).round() * std::f64::consts::PI / 4.0;
                        e = *start + kurbo::Vec2::new(ang.cos(), ang.sin()) * d.hypot();
                    }
                    (kurbo::Rect::from_points(*start, e), e)
                } else {
                    (constrain(*start, pt, mods.shift, mods.alt), pt)
                };
                // One of the person's shapes: ⇧ keeps its own proportions.
                let user = if matches!(*tool, Tool::Shape(_)) { self.user_shape().cloned() } else { None };
                let r = match &user {
                    Some(us) if mods.shift => crate::shapelib::keep_aspect(*start, pt, us.aspect, mods.alt),
                    _ => r,
                };
                let (fill, stroke, opts) = (self.fill.clone(), self.stroke.clone(), self.shape_opts);
                let tab = &mut self.docs[ai];
                if node.is_none() && (pt - *start).hypot() * zoom > 3.0 {
                    tab.snapshot(info(*tool).name);
                    let id = tab.doc.new_id();
                    let mut n = new_shape_node(id, *tool, r, &fill, &stroke, &opts, &mut tab.doc);
                    if let Some(us) = &user {
                        n.name = us.name.clone();
                    }
                    tab.insert(*page, n);
                    *node = Some(id);
                }
                if let Some(id) = node {
                    if let Some(n) = tab.doc.get_mut(*id) {
                        update_created(n, *tool, end, r);
                        // Línea: its ends as wide as the pen pressed (src/pressure.rs).
                        self.pressure.line_update(n, *tool);
                        if let (Some(us), Kind::Shape(s)) = (&user, &mut n.kind) {
                            let (g, xf) = crate::shapelib::shape_geom(us, r);
                            s.geom = g;
                            s.xf = xf;
                        }
                    }
                    tab.touch();
                }
                let k = tab.doc.unit.pts(tab.doc.dpi);
                self.hint = format!("An {:.1}  Al {:.1} {}", r.width() / k, r.height() / k, tab.doc.unit.short());
            }
            // The node's type from the key held (⇧ simétrico, ⌥ cúspide, ⌘ or none suavizado);
            // back on the node, a corner.
            Drag::PenDrag { node } => {
                if let Some(sp) = self.docs[ai].page_of(*node) {
                    let pt = self.to_page(sp, pos);
                    let tab = &mut self.docs[ai];
                    if let Some(Node { kind: Kind::Shape(ShapeData { geom: Geom::Path(p), .. }), .. }) = tab.doc.get_mut(*node) {
                        if let Some(last) = p.subs.last_mut().and_then(|s| s.nodes.last_mut()) {
                            let back = (pt.x - last.p[0]).hypot(pt.y - last.p[1]) * zoom < 2.0;
                            crate::pennodes::pen_drag(last, [pt.x, pt.y], crate::pennodes::pen_type(mods), back);
                        }
                    }
                    tab.touch();
                }
            }
            Drag::PenClose { node, orig } => {
                if let Some(sp) = self.docs[ai].page_of(*node) {
                    let pt = self.to_page(sp, pos);
                    let tab = &mut self.docs[ai];
                    if let Some(Node { kind: Kind::Shape(ShapeData { geom: Geom::Path(p), .. }), .. }) = tab.doc.get_mut(*node) {
                        if let Some(first) = p.subs.last_mut().and_then(|s| s.nodes.first_mut()) {
                            let back = (pt.x - orig.p[0]).hypot(pt.y - orig.p[1]) * zoom < 2.0;
                            crate::pennodes::pen_close_drag(first, orig, [pt.x, pt.y], crate::pennodes::pen_type(mods), back);
                        }
                    }
                    tab.touch();
                }
            }
            Drag::Free { page, pts, tool } => {
                let pt = self.to_page(*page, pos);
                // The Pencil: where its end would snap shows as it goes.
                if *tool == Tool::Pencil {
                    let _ = self.snapped(*page, pt, &[], mods);
                }
                if pts.last().map(|l| (*l - pt).hypot() * zoom > 1.5).unwrap_or(true) {
                    pts.push(pt);
                    // The pen's pressure there (src/pressure.rs).
                    self.pressure.free_point(*tool, pts.len());
                }
            }
            Drag::NodeEdit { node, sub, idx, part, start, orig } => {
                if let Some(sp) = self.docs[ai].page_of(*node) {
                    let raw = self.to_page(sp, pos);
                    // The anchor lands where it snaps: its offset from the press point is kept.
                    let pt = if *part == NodePart::Anchor {
                        let anchor = if let Kind::Shape(s) = &orig.kind {
                            if let Geom::Path(p) = &s.geom {
                                p.subs.get(*sub).and_then(|s| s.nodes.get(*idx)).map(|n| s.xf.a() * Point::new(n.p[0], n.p[1]))
                            } else {
                                None
                            }
                        } else {
                            None
                        };
                        match anchor {
                            // With ⇧ the node (and the others chosen with it) goes from where it
                            // was across, down or at 45° (2026-12-27; src/pennodes.rs).
                            Some(_) if mods.shift => {
                                self.show_snap(sp, None);
                                crate::pennodes::in_steps_of_45(*start, raw)
                            }
                            Some(a) => {
                                // It snaps as any point, and to its own path's nodes that stay.
                                let off = a - *start;
                                let mut moving: Vec<(usize, usize)> = self.node_more.iter().filter(|k| k.0 == *node).map(|k| (k.1, k.2)).collect();
                                moving.push((*sub, *idx));
                                self.snapped_node(sp, raw + off, *node, &moving, mods) - off
                            }
                            None => raw,
                        }
                    } else {
                        raw
                    };
                    // The other nodes chosen with it move along.
                    let more: Vec<(usize, usize)> = self.node_more.iter().filter(|k| k.0 == *node && (k.1, k.2) != (*sub, *idx)).map(|k| (k.1, k.2)).collect();
                    let mut n = orig.clone();
                    if let Kind::Shape(s) = &mut n.kind {
                        let inv = s.xf.a().inverse();
                        let lp = inv * pt;
                        let d = lp - inv * *start;
                        if let Geom::Path(p) = &mut s.geom {
                            if *part == NodePart::Anchor {
                                for (si, ni) in more {
                                    if let Some(nd) = p.subs.get_mut(si).and_then(|s| s.nodes.get_mut(ni)) {
                                        for q in [&mut nd.p, &mut nd.cin, &mut nd.cout] {
                                            q[0] += d.x;
                                            q[1] += d.y;
                                        }
                                    }
                                }
                            }
                            if let Some(nd) = p.subs.get_mut(*sub).and_then(|s| s.nodes.get_mut(*idx)) {
                                match part {
                                    NodePart::Anchor => {
                                        for q in [&mut nd.p, &mut nd.cin, &mut nd.cout] {
                                            q[0] += d.x;
                                            q[1] += d.y;
                                        }
                                    }
                                    NodePart::In | NodePart::Out => {
                                        // Smooth: the other handle stays in line (its own length);
                                        // symmetric: it mirrors this one; ⌥ breaks them apart.
                                        let center = nd.p;
                                        let smooth = nd.smooth && !mods.alt;
                                        let sym = nd.sym;
                                        let connector = nd.connector && !mods.alt;
                                        let (mine, other) = if *part == NodePart::In { (&mut nd.cin, &mut nd.cout) } else { (&mut nd.cout, &mut nd.cin) };
                                        if connector {
                                            // A connector's handle keeps the line's direction:
                                            // only its length changes.
                                            let (dx, dy) = (mine[0] - center[0], mine[1] - center[1]);
                                            let l = dx.hypot(dy);
                                            if l > 1e-9 {
                                                let t = ((lp.x - center[0]) * dx + (lp.y - center[1]) * dy) / l;
                                                *mine = [center[0] + dx / l * t.max(0.0), center[1] + dy / l * t.max(0.0)];
                                            }
                                        } else {
                                            *mine = [lp.x, lp.y];
                                        }
                                        if smooth && !connector {
                                            let v = (lp.x - center[0], lp.y - center[1]);
                                            let len = v.0.hypot(v.1).max(1e-9);
                                            let olen = if sym { len } else { (other[0] - center[0]).hypot(other[1] - center[1]) };
                                            *other = [center[0] - v.0 / len * olen, center[1] - v.1 / len * olen];
                                        }
                                        if mods.alt {
                                            nd.smooth = false;
                                            nd.sym = false;
                                            nd.connector = false;
                                        }
                                    }
                                }
                            }
                        }
                    }
                    let tab = &mut self.docs[ai];
                    replace_node(&mut tab.doc, *node, n);
                    tab.touch();
                }
            }
            Drag::Paint { layer } => {
                let lid = *layer;
                if let Some(p) = self.docs[ai].page_of(lid) {
                    let pt = self.to_page(p, pos);
                    let (brush, fg) = (self.brush, self.fg);
                    self.paint_to(lid, pt, brush, fg);
                }
            }
            Drag::SelShape { page, tool, pts, .. } => {
                let pt = self.to_page(*page, pos);
                match tool {
                    Tool::PolyLasso => {
                        if let Some(l) = pts.last_mut() {
                            *l = pt;
                        }
                    }
                    Tool::Lasso => pts.push(pt),
                    _ => {
                        if pts.len() < 2 {
                            pts.push(pt);
                        } else {
                            pts[1] = pt;
                        }
                    }
                }
            }
            Drag::CropDrag { page, start } => {
                let pt = self.to_page(*page, pos);
                self.crop = Some((*page, constrain(*start, pt, mods.shift, false)));
            }
            Drag::GradientDrag { page, cur, .. } => *cur = self.to_page(*page, pos),
            Drag::GradHandle { page, part, .. } => {
                let (page, part) = (*page, *part);
                let p = self.to_page(page, pos);
                self.drag_grad_handle(page, part, p);
            }
            Drag::TextSelect { node } => {
                let node = *node;
                if let Some(sp) = self.docs[ai].page_of(node) {
                    let pt = self.to_page(sp, pos);
                    let tab = &mut self.docs[ai];
                    if let Some(te) = tab.text.clone() {
                        let mut hit = None;
                        let frames = tab.doc.story(te.story).map(|s| s.frames.clone()).unwrap_or_default();
                        for fid in frames {
                            if tab.page_of(fid) != Some(sp) {
                                continue;
                            }
                            if let Some(Kind::Text(ft)) = tab.doc.get(fid).map(|n| &n.kind) {
                                let flp = ft.xf.a().inverse() * pt;
                                if fid == node || kurbo::Rect::new(0.0, 0.0, ft.w, ft.h).contains(flp) {
                                    if let Some(c) = tab.layouts.get(&te.story).and_then(|l| l.hit(fid, flp)) {
                                        hit = Some(c);
                                    }
                                }
                            }
                        }
                        if let (Some(c), Some(t)) = (hit, tab.text.as_mut()) {
                            t.caret = c;
                        }
                    }
                }
            }
            Drag::None => {}
            _ => {}
        }
        if matches!(self.drag, Drag::None) {
            self.drag = drag;
        }
    }

    fn release(&mut self, tool: Tool, pos: Pos2, mods: egui::Modifiers) {
        // What it snapped to shows no more once the button is let go (whatever the drag was).
        self.show_snap(0, None);
        if self.rich_release() {
            return;
        }
        if self.release_extra(tool, pos, mods) {
            return;
        }
        if self.node_release() {
            return;
        }
        if self.guide_release(pos) {
            return;
        }
        let drag = std::mem::replace(&mut self.drag, Drag::None);
        self.snap_lines.clear();
        self.snap_node = None;
        if self.docs.get(self.active).is_none() {
            return;
        }
        let rect = self.canvas_rect;
        let ai = self.active;
        match drag {
            // Turned about the centre point, which stays where it was (in the new box).
            Drag::Rotate { center, .. } => {
                self.docs[ai].set_pivot(center);
                self.hint.clear();
                self.docs[ai].touch();
            }
            // The nodes inside the box are chosen (of the paths being edited alone); a click lets
            // the nodes go and node editing goes on (a double click outside the paths ends it).
            Drag::NodeMarquee { page, start, cur, add, on } => {
                let tab = &self.docs[ai];
                let r = kurbo::Rect::from_points(start, cur);
                if r.width() * tab.zoom < 3.0 && r.height() * tab.zoom < 3.0 {
                    if !add {
                        self.node_sel = None;
                        self.node_more.clear();
                    } else if !on {
                        // ⇧ click on another path: its nodes are edited too.
                        self.edit_path_too(page, start);
                    }
                } else {
                    // The nodes shown (a rectangle, polygon or star keeps its own handles).
                    let found = crate::pennodes::nodes_in_box(tab, r, page);
                    // The nodes of every path being edited (two ends of two paths can be joined).
                    if !found.is_empty() {
                        if !add {
                            self.node_sel = None;
                            self.node_more.clear();
                        }
                        for k in found {
                            if !self.node_chosen(k) {
                                if let Some(p) = self.node_sel {
                                    self.node_more.push(p);
                                }
                                self.node_sel = Some(k);
                            }
                        }
                    }
                }
            }
            Drag::ZoomRect { start, cur } => {
                let tab = &mut self.docs[ai];
                if (cur - start).length() < 4.0 {
                    let z = if mods.alt { tab.zoom / 2.0 } else { tab.zoom * 2.0 };
                    crate::canvas::zoom_at(tab, rect, pos, z);
                } else {
                    let r = Rect::from_two_pos(start, cur);
                    let a = crate::canvas::screen_to_board(tab, rect, r.min);
                    let b = crate::canvas::screen_to_board(tab, rect, r.max);
                    crate::canvas::fit_rect(tab, rect, kurbo::Rect::from_points(a, b));
                }
            }
            Drag::Marquee { page, start, cur, add } => {
                let tab = &mut self.docs[ai];
                let r = kurbo::Rect::from_points(start, cur);
                if r.width() * tab.zoom > 2.0 || r.height() * tab.zoom > 2.0 {
                    if let Some(pg) = tab.pages().get(page) {
                        let mut found = vec![];
                        // Inside an opened picture (Pixel): its layers.
                        let open: Option<&Node> = tab.open_picture().filter(|p| tab.page_of(*p) == Some(page)).and_then(|p| tab.doc.get(p));
                        let pic_layers = Node { children: open.map(|n| n.children.clone()).unwrap_or_default(), ..Node::new(0, "", Kind::Group) };
                        let scope: Vec<&Node> = if open.is_some() { vec![&pic_layers] } else { pg.layers.iter().collect() };
                        for l in scope {
                            if !l.visible || l.locked {
                                continue;
                            }
                            let items: Vec<&Node> = if l.is_group() { l.children.iter().collect() } else { vec![l] };
                            for c in items {
                                if !c.visible || c.locked {
                                    continue;
                                }
                                if let Some(b) = c.page_bounds() {
                                    if r.intersect(b).area() > 0.0 {
                                        found.push(c.id);
                                    }
                                }
                            }
                        }
                        // Nothing of this Lienzo: another Lienzo's objects there, as on the pasteboard (src/selbox.rs).
                        if let Some((j, ids)) = crate::selbox::marquee_elsewhere(tab, page, r).filter(|_| found.is_empty() && open.is_none() && (!add || tab.sel.is_empty())) {
                            (tab.page, found) = (j, ids);
                        }
                        if add {
                            for f in found {
                                if !tab.sel.contains(&f) {
                                    tab.sel.push(f);
                                }
                            }
                        } else {
                            tab.sel = found;
                        }
                    }
                }
            }
            Drag::MoveSel { moved, was_dirty, orig, .. } => {
                let cycle = self.cmd_cycle.take();
                let tab = &mut self.docs[ai];
                // A click that only chose: no step in the history, and the document is as it was.
                if !moved {
                    if matches!(tab.undo.last(), Some((l, _)) if l == "Mover") {
                        tab.undo.pop();
                        tab.dirty = was_dirty;
                    }
                    // A ⌘-click on the chosen object inside a mask, without moving it: the object
                    // under it, as ⌘-clicks go down the stack.
                    if let Some((page, pt)) = cycle {
                        let tol = 4.0 / tab.zoom;
                        let next = (|| {
                            let pg = tab.pages().get(page)?;
                            let only = *tab.sel.first()?;
                            let under = crate::tools::hits_at(pg, pt, tol);
                            let i = under.iter().position(|x| *x == only)?;
                            under.get((i + 1) % under.len()).copied()
                        })();
                        if let Some(n) = next {
                            tab.sel = vec![n];
                        }
                    }
                } else {
                    // Let go over another Lienzo: they go to it (in the same step of the history).
                    let ids: Vec<u64> = orig.iter().map(|(id, _)| *id).collect();
                    crate::pagemove::rehome(tab, &ids);
                }
                tab.touch();
            }
            Drag::Scale { orig, .. } => {
                self.hint.clear();
                self.scale_text_orig = None;
                // An artistic text scaled: its letters take the size it shows (Tamaño says it).
                let mut arts = vec![];
                for (_, n) in &orig {
                    n.walk(&mut |c| {
                        if matches!(&c.kind, Kind::Text(t) if t.kind == TextKind::Artistic) {
                            arts.push(c.id);
                        }
                    });
                }
                let tab = &mut self.docs[ai];
                for id in arts {
                    crate::tools::bake_artistic_scale(&mut tab.doc, id);
                }
                tab.touch();
            }
            Drag::Create { page, tool: t, start, node: None } if t == Tool::FrameText && self.tool() == Tool::ArtText => {
                // The Text tool, clicked: artistic text where the click was; outside a text being
                // edited, the editing ends there (2026-12-26), the next click makes new text.
                self.hint.clear();
                if std::mem::take(&mut self.text_click_ends) {
                    if let Some(t) = self.tab_mut() {
                        t.sel.clear();
                    }
                } else {
                    self.create_art_text(page, start);
                }
            }
            Drag::Create { page, tool: t, start, node } => {
                self.hint.clear();
                let id = match node {
                    Some(id) => Some(id),
                    None if t != Tool::Line => {
                        // One of the person's shapes keeps its proportions (100 points across).
                        let user = if matches!(t, Tool::Shape(_)) { self.user_shape().cloned() } else { None };
                        let size = if t == Tool::FrameText {
                            (240.0, 120.0)
                        } else if t == Tool::Chart {
                            (420.0, 280.0)
                        } else if let Some(us) = &user {
                            if us.aspect >= 1.0 { (100.0, 100.0 / us.aspect.max(1e-6)) } else { (100.0 * us.aspect, 100.0) }
                        } else {
                            (100.0, 100.0)
                        };
                        let r = kurbo::Rect::new(start.x, start.y, start.x + size.0, start.y + size.1);
                        let (fill, stroke, opts) = (self.fill.clone(), self.stroke.clone(), self.shape_opts);
                        let tab = &mut self.docs[ai];
                        tab.snapshot(info(t).name);
                        let id = tab.doc.new_id();
                        let mut n = new_shape_node(id, t, r, &fill, &stroke, &opts, &mut tab.doc);
                        if let (Some(us), Kind::Shape(s)) = (&user, &mut n.kind) {
                            let (g, xf) = crate::shapelib::shape_geom(us, r);
                            s.geom = g;
                            s.xf = xf;
                            n.name = us.name.clone();
                        }
                        tab.insert(page, n);
                        Some(id)
                    }
                    None => None,
                };
                if t == Tool::FrameText {
                    if let Some(id) = id {
                        self.begin_text_edit(id, None, false);
                    }
                } else if t == Tool::Chart {
                    // A chart made with Gráfico stays chosen with Gráfico while the work goes on
                    // inside it (a click away from it goes back to the selection: asked for on
                    // 2026-12-27).
                    if let Some(id) = id {
                        self.chart.series = Some((id, 0));
                        self.chart.point = None;
                        self.chart.part = None;
                    }
                } else if id.is_some() {
                    // What was drawn stays chosen with the selection tool: its box to scale,
                    // turn or flip it at once.
                    self.set_tool(Tool::Move);
                }
            }
            Drag::Free { page, tool: t, mut pts } => {
                // The Pencil's line ends where it snaps.
                if t == Tool::Pencil && pts.len() >= 2 {
                    let end = self.to_page(page, pos);
                    if let Some(h) = self.snap_hit(page, end, None, &[], mods).filter(|h| h.snapped()) {
                        if let Some(l) = pts.last_mut() {
                            *l = h.at;
                        }
                    }
                }
                if pts.len() >= 2 {
                    let (stroke0, fill0, vw) = (self.stroke.clone(), self.fill.clone(), self.shape_opts.vbrush_width);
                    // Drawn with a pen: its pressure along the line, as width points.
                    let pen = self.pressure.free_widths(t, &pts);
                    let tab = &mut self.docs[ai];
                    let acc = (1.2 / tab.zoom).max(0.2);
                    let path = fit_freehand(&pts, acc);
                    tab.snapshot(info(t).name);
                    let id = tab.doc.new_id();
                    let ink = if stroke0.paint.is_none() { fill0 } else { stroke0.paint.clone() };
                    let stroke = if t == Tool::VBrush {
                        // A brush line tapers at both ends (artistic media).
                        StrokeStyle { cap: Cap::Round, join: Join::Round, paint: ink, width: vw, widths: vec![WidthPoint::new(0.0, 0.12), WidthPoint::new(0.5, 1.0), WidthPoint::new(1.0, 0.12)], ..Default::default() }
                    } else if t == Tool::Calligraphic {
                        StrokeStyle { cap: Cap::Round, join: Join::Round, paint: ink, width: vw, nib: Some(Nib { angle: 40.0, thin: 0.15 }), ..Default::default() }
                    } else if stroke0.visible() {
                        stroke0
                    } else {
                        StrokeStyle::solid(Rgba::BLACK, 1.0)
                    };
                    let stroke = crate::pressure::with_widths(stroke, pen);
                    let name = match t {
                        Tool::VBrush => "Línea de pincel",
                        Tool::Calligraphic => "Línea caligráfica",
                        _ => "Curva a mano alzada",
                    };
                    tab.insert(page, Node::new(id, name, Kind::Shape(ShapeData { geom: Geom::Path(path), fill: Paint::None, stroke, xf: Xf::default(), frame: false })));
                    self.set_tool(Tool::Move);
                }
            }
            Drag::PenDrag { .. } | Drag::NodeEdit { .. } => self.docs[ai].touch(),
            // The closed curve stays chosen with the selection tool.
            Drag::PenClose { .. } => {
                self.docs[ai].touch();
                self.set_tool(Tool::Move);
            }
            Drag::Paint { .. } => {
                self.stroke_buf = None;
                self.docs[ai].touch();
            }
            Drag::SelShape { page, tool: t, start, pts, op } => {
                if t == Tool::PolyLasso {
                    self.drag = Drag::SelShape { page, tool: t, start, pts, op };
                    return;
                }
                let end = pts.last().copied().unwrap_or(start);
                if (end - start).hypot() * self.docs[ai].zoom < 2.0 && t != Tool::Lasso {
                    if op == SelOp::New {
                        self.docs[ai].psel = None;
                    }
                    return;
                }
                let path = match t {
                    Tool::MarqueeRect => kurbo::Rect::from_points(start, end).to_path(0.1),
                    Tool::MarqueeEllipse => kurbo::Ellipse::from_rect(kurbo::Rect::from_points(start, end)).to_path(0.05),
                    _ => poly_path(&pts),
                };
                self.select_shape(page, &path, op);
            }
            Drag::GradientDrag { page, start, cur } => {
                if (cur - start).hypot() > 0.5 {
                    self.apply_gradient_drag(page, start, cur, mods.alt);
                }
            }
            Drag::GradHandle { part, id, extra, .. } => self.release_grad_handle(part, id, extra),
            Drag::CropDrag { .. } | Drag::TextSelect { .. } | Drag::Pan { .. } | Drag::None => {}
            _ => {}
        }
        let _ = tool;
    }

    fn double_click(&mut self, tool: Tool, pos: Pos2) {
        // In a text of Graph or Chart being typed in: the word there (src/richedit.rs).
        if self.rich_double(pos) {
            return;
        }
        // A guide (with the selection): its rotation mode (its centre point and
        // two rotation handles on it).
        if tool == Tool::Move && self.guide_double_click(pos) {
            return;
        }
        // A formula: edited where it is, the caret where it was clicked.
        if matches!(tool, Tool::Move | Tool::Formula) {
            if let Some((page, p)) = self.tab().map(|t| self.page_point(t, pos)) {
                let tol = 4.0 / self.docs[self.active].zoom;
                let hit = self.object_at(page, p, tol).filter(|id| matches!(self.tab().and_then(|t| t.doc.get(*id)).map(|n| &n.kind), Some(Kind::Shape(s)) if matches!(s.geom, Geom::Math(_))));
                if let Some(id) = hit {
                    let local = self.tab().and_then(|t| t.doc.get(id)).and_then(|n| if let Kind::Shape(s) = &n.kind { Some(s.xf.a().inverse() * p) } else { None });
                    self.math_begin(id, local);
                    return;
                }
            }
        }
        // The eraser: a double click deletes the object under it.
        if self.tool() == Tool::VEraser {
            if let Some((page, p)) = self.tab().map(|t| self.page_point(t, pos)) {
                self.eraser_delete(page, p);
            }
            return;
        }
        // Relleno on a mesh: a double click inside it adds a row and a column there.
        if let Some((_, p)) = self.tab().map(|t| self.page_point(t, pos)) {
            if self.mesh_double_click(p) {
                return;
            }
        }
        // Extrusion: a double click on its depth handle puts it in front of the object or behind.
        if tool == Tool::Extrude {
            let zoom = self.tab().map(|t| t.zoom).unwrap_or(1.0);
            if let Some((page, p)) = self.tab().map(|t| self.page_point(t, pos)) {
                let _ = page;
                if let Some((id, 0, _)) = self.fx_handles(3).into_iter().find(|(_, _, q)| q.distance(p) <= 8.0 / zoom) {
                    self.edit("Extrusión delante o detrás", |t| {
                        if let Some(e) = t.doc.get_mut(id).and_then(|n| n.vfx.extrude.as_mut()) {
                            e.front = !e.front;
                        }
                    });
                    return;
                }
            }
        }
        let Some(tab) = self.docs.get(self.active) else { return };
        // A double click on the centre point puts it back in the middle of the selection.
        if crate::tools::shows_handles(tool) && !crate::tools::box_without_centre(tool) {
            if let (Some(c), Some(sp)) = (tab.pivot_point(), tab.sel_page()) {
                if crate::canvas::page_to_screen(tab, self.canvas_rect, sp, c).distance(pos) <= 9.0 {
                    let t = &mut self.docs[self.active];
                    t.pivot = Some((t.sel.clone(), kurbo::Point::new(0.5, 0.5)));
                    return;
                }
            }
        }
        let (page, pt) = self.page_point(tab, pos);
        let tol = 4.0 / tab.zoom;
        // A double click on a width point (selection tool) takes it away.
        if tool == Tool::Move && self.remove_width_point_at(pos) {
            return;
        }
        // Graph: typing into a node, or a line's label.
        if matches!(tool, Tool::Diagram | Tool::GraphLink) {
            self.graph_double_click(pos);
            return;
        }
        // Tabla: a double click in a cell types into it (with Celdas or the selection).
        if matches!(tool, Tool::Move | Tool::Cell) && self.cell_double_click(page, pt) {
            return;
        }
        // Chart: a double click on a chart opens its data table (with any tool that picks it).
        if matches!(tool, Tool::Move | Tool::Chart) && self.chart_double_click(page, pt) {
            return;
        }
        // A diagram's node or line, double clicked with the selection: typed into, as in Graph.
        if tool == Tool::Move && self.graph_double_click_selection(pos) {
            return;
        }
        let tab = &self.docs[self.active];
        match tool {
            Tool::Move => {
                // Inside an opened picture (Pixel): its layer under the pointer.
                let inside = tab.open_hit(page, pt, tol);
                let hit = inside.or_else(|| tab.pages().get(page).and_then(|pg| hit_test(pg, pt, tol, true)));
                // Inside a text used as a picture frame: the text itself.
                let hit = hit.map(|id| text_holding(&tab.doc, id).unwrap_or(id));
                if let Some(id) = hit {
                    match tab.doc.get(id).map(|n| &n.kind) {
                        // A text, artistic or in a frame: typed in with the Texto tool, which stays
                        // chosen on the bar.
                        Some(Kind::Text(_)) => {
                            self.set_tool(Tool::ArtText);
                            self.begin_text_edit(id, Some(pt), false);
                        }
                        // A double click on a shape edits its nodes (and a live shape's own
                        // handles: corners, points, sides), as in professional vector editors.
                        Some(Kind::Shape(s)) if !matches!(s.geom, Geom::Table(_)) => {
                            self.docs[self.active].sel = vec![id];
                            self.node_sel = None;
                            self.node_more.clear();
                            self.set_tool(Tool::Node);
                        }
                        // Pixel: a picture opens, to work in its layers (src/picture.rs).
                        Some(Kind::Pixel(_)) if self.persona == Persona::Pixel && inside.is_none() => self.open_picture(id),
                        _ => self.docs[self.active].sel = vec![id],
                    }
                }
            }
            // A double click on a node changes its type, round the three: cúspide → simétrico →
            // suavizado → cúspide (a connector counts as suavizado); the other nodes chosen with
            // it take the same type.
            Tool::Node => {
                // With ⌥ on the chosen nodes: their box to scale and turn them; on its centre
                // point, back to the middle; on a stretch, a new node there (src/pennodes.rs). On
                // an artistic text's character node, that character's box (src/charnodes.rs).
                if self.char_nodes_double(pos) || self.node_double_click(pos) {
                    return;
                }
                // Outside the paths being edited: node editing ends, and what is there gets the
                // selection's double click (another path's nodes, a text to type into...).
                if self.leave_node_editing_at(pos) {
                    self.double_click(Tool::Move, pos);
                    return;
                }
                if let Some((id, si, ni)) = self.node_sel {
                    let now = match self.docs[self.active].doc.get(id).map(|n| &n.kind) {
                        Some(Kind::Shape(ShapeData { geom: Geom::Path(p), .. })) => p.subs.get(si).and_then(|s| s.nodes.get(ni)).copied(),
                        _ => None,
                    };
                    if let Some(nd) = now {
                        let next = crate::palettes::next_node_type(&nd);
                        let chosen = self.nodes_chosen(id);
                        self.edit("Tipo de nodo", |t| {
                            if let Some(Node { kind: Kind::Shape(ShapeData { geom: Geom::Path(p), .. }), .. }) = t.doc.get_mut(id) {
                                for (s, i) in chosen {
                                    crate::palettes::node_op(p, s, Some(i), next);
                                }
                            }
                        });
                    }
                }
            }
            Tool::FrameText | Tool::ArtText => self.select_word(),
            // A double click on the gradient's line adds a stop with the colour it had there.
            Tool::Gradient => {
                self.add_grad_stop(pos, None);
            }
            Tool::PolyLasso => self.close_poly_lasso(),
            Tool::Outline => {
                self.remove_width_point_at(pos);
            }
            _ => {}
        }
    }

    pub fn close_poly_lasso(&mut self) {
        if let Drag::SelShape { page, pts, op, tool: Tool::PolyLasso, .. } = std::mem::replace(&mut self.drag, Drag::None) {
            if pts.len() >= 3 {
                self.select_shape(page, &poly_path(&pts), op);
            }
        }
    }

    // ------------------------------------------------------------------------------------------
    // Text

    pub(crate) fn create_art_text(&mut self, page: usize, pt: Point) {
        let fmt = CharFmt { color: self.fill.main_color().unwrap_or(Rgba::BLACK), ..self.text_fmt.clone() };
        let tab = &mut self.docs[self.active];
        tab.snapshot("Texto artístico");
        let sid = tab.doc.new_id();
        let id = tab.doc.new_id();
        tab.doc.stories.push(Story::new(sid, vec![Para::new("", "[Párrafo básico]", fmt.clone(), ParaFmt::default())], vec![id]));
        let t = TextData { kind: TextKind::Artistic, w: 10.0, h: fmt.size * 1.2, xf: Xf::translate(pt.x, pt.y - fmt.size * 0.9), story: sid, columns: 1, gutter: 0.0, inset: 0.0, valign: VAlign::Top, fill: Paint::None, stroke: StrokeStyle::default(), opts: FrameOpts::default() };
        tab.insert(page, Node::new(id, "Texto artístico", Kind::Text(t)));
        tab.text = Some(TextEdit { node: id, story: sid, caret: (0, 0), anchor: (0, 0) });
        tab.typing_snap = true;
    }

    pub fn begin_text_edit(&mut self, id: u64, at: Option<Point>, extend: bool) {
        let tab = &mut self.docs[self.active];
        let Some(Kind::Text(t)) = tab.doc.get(id).map(|n| n.kind.clone()) else { return };
        let story = t.story;
        let caret = at
            .and_then(|pt| {
                let lp = t.xf.a().inverse() * pt;
                tab.layouts.get(&story).and_then(|l| l.hit(id, lp))
            })
            .unwrap_or_else(|| {
                let s = tab.doc.story(story);
                let last = s.map(|s| s.paras.len().saturating_sub(1)).unwrap_or(0);
                let len = s.and_then(|s| s.paras.last()).map(|p| p.len()).unwrap_or(0);
                (last, len)
            });
        let anchor = match (&tab.text, extend) {
            (Some(te), true) if te.story == story => te.anchor,
            _ => caret,
        };
        tab.text = Some(TextEdit { node: id, story, caret, anchor });
        tab.sel = vec![id];
        tab.typing_snap = false;
        if let Some(p) = tab.page_of(id) {
            tab.page = p;
        }
    }

    // ------------------------------------------------------------------------------------------
    // Pixels

    /// The pixel layer brushes work on: the selected one; with none selected, the top visible pixel
    /// layer of the page (an opened photo's), which becomes the selected one;
    /// else (when `create`) a new one covering the page.
    pub fn ensure_pixel_layer(&mut self, page: usize, create: bool) -> Option<u64> {
        // An opened picture: its chosen pixel layer, or a new one in it (src/picture.rs).
        if let Some(layer) = self.picture_pixel_layer(page, create) {
            return layer;
        }
        let tab = &mut self.docs[self.active];
        if let Some(id) = tab.active_pixel() {
            if tab.page_of(id) == Some(page) {
                return Some(id);
            }
        }
        // A layer chosen in Capas (a new one, say), or the current layer with nothing chosen:
        // brushes, the pencil, the eraser and the bucket paint in it — on its topmost pixels, or
        // on new ones made in it, an object of that layer (asked for on 2026-12-29: they painted
        // on another layer's pixels).
        let master = tab.masters_view;
        let top_layer = |tab: &crate::app::DocTab, id: u64| tab.doc.find(id).is_some_and(|p| p.idx.len() == 1 && p.page == page && p.master == master) && tab.doc.get(id).is_some_and(|n| n.is_group());
        let chosen_layer = match tab.first_selected().map(|n| n.id) {
            Some(id) => top_layer(tab, id).then_some(id),
            None => tab.layer.filter(|id| top_layer(tab, *id)),
        };
        if let Some(lid) = chosen_layer {
            let (visible, locked, own) = match tab.doc.get(lid) {
                Some(l) => (l.visible, l.locked, l.children.iter().rev().find(|c| c.visible && !c.locked && matches!(c.kind, Kind::Pixel(_))).map(|c| c.id)),
                None => (false, true, None),
            };
            if visible && !locked {
                if let Some(id) = own {
                    tab.sel = vec![id];
                    return Some(id);
                }
                if !create {
                    return None;
                }
                let pg = tab.pages().get(page)?.clone();
                let s = (tab.doc.dpi / 72.0).min(4096.0 / pg.w.max(pg.h).max(1.0));
                let r = Raster::new((pg.w * s).round() as u32, (pg.h * s).round() as u32);
                let id = tab.doc.new_id();
                let node = Node::new(id, "Píxeles", Kind::Pixel(PixelData { raster: r, xf: Xf::from(Affine::scale(1.0 / s)), source: None }));
                tab.layer = Some(lid);
                tab.sel.clear();
                tab.insert(page, node);
                return Some(id);
            }
        }
        let top = tab.pages().get(page).and_then(|pg| {
            pg.layers.iter().rev().find_map(|l| {
                let usable = |n: &Node| n.visible && !n.locked && matches!(n.kind, Kind::Pixel(_));
                if usable(l) {
                    Some(l.id)
                } else if l.visible && !l.locked {
                    l.children.iter().rev().find(|c| usable(c)).map(|c| c.id)
                } else {
                    None
                }
            })
        });
        if let Some(id) = top {
            tab.sel = vec![id];
            return Some(id);
        }
        if !create {
            return None;
        }
        let pg = tab.pages().get(page)?.clone();
        let s = (tab.doc.dpi / 72.0).min(4096.0 / pg.w.max(pg.h).max(1.0));
        let r = Raster::new((pg.w * s).round() as u32, (pg.h * s).round() as u32);
        let id = tab.doc.new_id();
        let node = Node::new(id, "Capa de píxeles", Kind::Pixel(PixelData { raster: r, xf: Xf::from(Affine::scale(1.0 / s)), source: None }));
        tab.insert(page, node);
        Some(id)
    }

    /// «Nueva capa de píxeles»: new transparent pixels covering Lienzo `page`, in the current layer
    /// (an opened picture: one of its layers), chosen. Its id.
    pub fn new_pixel_object(&mut self, page: usize) -> Option<u64> {
        if let Some(layer) = self.picture_pixel_layer(page, true) {
            return layer;
        }
        let tab = &mut self.docs[self.active];
        let pg = tab.pages().get(page)?.clone();
        let s = (tab.doc.dpi / 72.0).min(4096.0 / pg.w.max(pg.h).max(1.0));
        let r = Raster::new((pg.w * s).round() as u32, (pg.h * s).round() as u32);
        let id = tab.doc.new_id();
        let node = Node::new(id, "Capa de píxeles", Kind::Pixel(PixelData { raster: r, xf: Xf::from(Affine::scale(1.0 / s)), source: None }));
        tab.insert(page, node);
        Some(id)
    }

    /// Page point → pixel position in layer `id`.
    pub fn layer_px(&self, id: u64, pt: Point) -> Option<(f32, f32)> {
        let tab = self.tab()?;
        let Kind::Pixel(p) = &tab.doc.get(id)?.kind else { return None };
        let lp = p.xf.a().inverse() * pt;
        Some((lp.x as f32, lp.y as f32))
    }

    fn begin_paint(&mut self, page: usize, pt: Point, t: Tool) {
        self.docs[self.active].snapshot(info(t).name);
        let Some(lid) = self.ensure_pixel_layer(page, true) else { return };
        let tab = &self.docs[self.active];
        let Some(Node { kind: Kind::Pixel(p), .. }) = tab.doc.get(lid) else { return };
        // The pixels at the stroke's start are the ones the step to undo holds: shared, not copied.
        let mut sb = StrokeBuf::shared(std::sync::Arc::clone(&p.raster.0));
        if t == Tool::Clone {
            if let (Some((_, sx, sy)), Some((x, y))) = (self.clone_src, self.layer_px(lid, pt)) {
                sb.clone_offset = (sx - x, sy - y);
            }
        }
        self.stroke_buf = Some(sb);
        // Only the channels checked in Canales, when they aren't all (src/pixfx.rs).
        self.channel_stroke_begin(lid);
        self.drag = Drag::Paint { layer: lid };
        let (brush, fg) = (self.brush, self.fg);
        self.paint_to(lid, pt, brush, fg);
    }

    fn paint_to(&mut self, lid: u64, pt: Point, b: BrushSettings, fg: Rgba) {
        let tool = self.tool();
        let mode = match tool {
            Tool::Eraser => BrushMode::Erase,
            Tool::Clone => BrushMode::Clone,
            Tool::Blur => BrushMode::Blur,
            Tool::Sharpen => BrushMode::Sharpen,
            Tool::Smudge => BrushMode::Smudge,
            Tool::Dodge => BrushMode::Dodge,
            Tool::Burn => BrushMode::Burn,
            Tool::Sponge => BrushMode::Sponge,
            Tool::Heal => BrushMode::Heal,
            Tool::Solarize => BrushMode::Solarize,
            _ => BrushMode::Paint,
        };
        let Some((x, y)) = self.layer_px(lid, pt) else { return };
        let pencil = tool == Tool::PixelPencil;
        // The pen's pressure: the dabs' size and opacity (src/pressure.rs).
        let pen = self.pen_dabs(tool);
        // The pixel pencil stays crisp: no grain and no scatter.
        let bp = BrushParams { size: b.size, hardness: if pencil { 1.0 } else { b.hardness }, opacity: b.opacity, flow: if pencil { 1.0 } else { b.flow }, spacing: b.spacing, color: fg, mode, strength: b.strength, pen, grain: if pencil { 0.0 } else { b.grain }, scatter: if pencil { 0.0 } else { b.scatter } };
        let tab = &mut self.docs[self.active];
        let sel = tab.psel.clone();
        let Some(n) = tab.doc.get_mut(lid) else { return };
        let Kind::Pixel(p) = &mut n.kind else { return };
        let xf = p.xf.a();
        let cover = move |px: i32, py: i32| -> f32 {
            match &sel {
                None => 1.0,
                Some(s) => {
                    let q = xf * Point::new(px as f64 + 0.5, py as f64 + 0.5);
                    s.at_pt(q.x, q.y)
                }
            }
        };
        if let Some(sb) = self.stroke_buf.as_mut() {
            // On the channels checked in Canales (src/pixfx.rs).
            crate::pixfx::stroke_to(&mut self.channels, n, sb, x, y, &bp, &cover);
        }
        tab.touch();
    }

    fn bucket_fill(&mut self, page: usize, pt: Point, now: f64) {
        // In Pixel, a layer with no pixels yet gets them (the fill an object of that layer).
        let make = self.persona == Persona::Pixel;
        let Some(lid) = self.ensure_pixel_layer(page, false).or_else(|| make.then(|| self.ensure_pixel_layer(page, true)).flatten()) else {
            self.notify("Selecciona una capa de píxeles para rellenarla.", now);
            return;
        };
        let Some((x, y)) = self.layer_px(lid, pt) else { return };
        let (tol, cont, fg) = (self.sel_opts.tolerance, self.sel_opts.contiguous, self.fg);
        self.edit("Bote de pintura", |tab| {
            let psel = tab.psel.clone();
            if let Some(Node { kind: Kind::Pixel(p), .. }) = tab.doc.get_mut(lid) {
                let xf = p.xf.a();
                let pm = p.raster.make_mut();
                let mut mask = crate::raster::flood_mask(pm, x as i32, y as i32, tol, cont);
                if let Some(s) = psel {
                    let w = pm.width();
                    for (i, m) in mask.iter_mut().enumerate() {
                        if *m > 0 {
                            let q = xf * Point::new((i as u32 % w) as f64 + 0.5, (i as u32 / w) as f64 + 0.5);
                            *m = (*m as f32 * s.at_pt(q.x, q.y)) as u8;
                        }
                    }
                }
                crate::raster::fill_mask(pm, &mask, fg, 1.0);
            }
        });
    }

    fn magic_wand(&mut self, page: usize, pt: Point, op: SelOp) {
        let Some(tab) = self.docs.get(self.active) else { return };
        let Some(pg) = tab.pages().get(page) else { return };
        let scale = (tab.doc.dpi / 72.0).min(3000.0 / pg.w.max(pg.h).max(1.0));
        let Some(comp) = self.composite(page, scale) else { return };
        let mask = crate::raster::flood_mask(&comp, (pt.x * scale) as i32, (pt.y * scale) as i32, self.sel_opts.tolerance, self.sel_opts.contiguous);
        let feather = self.sel_opts.feather;
        let tab = &mut self.docs[self.active];
        let pg = tab.pages()[page].clone();
        let mut sel = match tab.psel.take() {
            Some(s) if s.page == page && (s.scale - scale).abs() < 1e-9 && op != SelOp::New => s,
            _ => Selection::empty(page, pg.w, pg.h, scale),
        };
        let fit: Vec<u8> = if mask.len() == sel.data.len() { mask } else { vec![0; sel.data.len()] };
        sel.combine(&fit, op);
        if feather > 0.0 {
            sel.feather(feather);
        }
        tab.psel = if sel.is_empty() { None } else { Some(sel) };
    }

    pub fn select_shape(&mut self, page: usize, path: &BezPath, op: SelOp) {
        let feather = self.sel_opts.feather;
        let tab = &mut self.docs[self.active];
        let Some(pg) = tab.pages().get(page).cloned() else { return };
        let scale = (tab.doc.dpi / 72.0).min(3000.0 / pg.w.max(pg.h).max(1.0));
        let mut sel = match tab.psel.take() {
            Some(s) if s.page == page && (s.scale - scale).abs() < 1e-9 && op != SelOp::New => s,
            _ => Selection::empty(page, pg.w, pg.h, scale),
        };
        let shape = sel.rasterize(path);
        sel.combine(&shape, op);
        if feather > 0.0 {
            sel.feather(feather);
        }
        tab.psel = if sel.is_empty() { None } else { Some(sel) };
    }

    /// The page's composite at `scale` pixels per point (kept until the document changes).
    pub fn composite(&mut self, page: usize, scale: f64) -> Option<std::sync::Arc<tiny_skia::Pixmap>> {
        let tab = self.docs.get(self.active)?;
        if let Some((rev, p, pm)) = &self.composite_cache {
            if *rev == tab.rev && *p == page && ((pm.width() as f64) - (tab.pages()[page].w * scale).round()).abs() < 1.0 {
                return Some(pm.clone());
            }
        }
        let ctx = crate::render::Ctx { doc: &tab.doc, fonts: &self.fonts, layouts: &tab.layouts, outline: false, draft: false, page_number: std::cell::Cell::new(None), grid: None, stitches: false };
        let pm = std::sync::Arc::new(crate::render::composite_at(&ctx, &tab.pages()[page], scale)?);
        self.composite_cache = Some((tab.rev, page, pm.clone()));
        Some(pm)
    }

    /// The tools work as in Draw and Form: in every mode but Pixel, and in Pixel when objects
    /// (shapes, text, groups — also inside a picture being edited) are chosen; with a picture or a
    /// pixel layer chosen, Pixel's own ways stay (gradients painted on the pixels, the Lienzo
    /// cropped).
    pub(crate) fn draw_like(&self) -> bool {
        self.persona != Persona::Pixel || self.tab().is_some_and(|t| t.selected().iter().any(|n| !matches!(n.kind, Kind::Pixel(_) | Kind::Adjust(_))))
    }

    /// The Cuentagotas' colour at `pt` (asked for on 2026-12-27): the colour of the object there
    /// exactly as it was given (`object_color_at`) when it is one plain colour; else as drawn
    /// (pictures, pixel layers, gradients and patterns).
    pub(crate) fn sample_exact(&mut self, page: usize, pt: Point) -> Option<Rgba> {
        if let Some(c) = self.tab().and_then(|tab| object_color_at(tab, page, pt)) {
            return Some(c);
        }
        self.sample_color(page, pt)
    }

    pub(crate) fn sample_color(&mut self, page: usize, pt: Point) -> Option<Rgba> {
        let comp = self.composite(page, 1.0)?;
        let (x, y) = (pt.x.floor() as i64, pt.y.floor() as i64);
        if x < 0 || y < 0 || x >= comp.width() as i64 || y >= comp.height() as i64 {
            return None;
        }
        let c = crate::raster::unpremul(comp.pixel(x as u32, y as u32)?);
        Some(Rgba { r: c[0], g: c[1], b: c[2], a: 1.0 })
    }

    fn apply_gradient_drag(&mut self, page: usize, start: Point, end: Point, radial: bool) {
        let tab = &self.docs[self.active];
        if self.persona == Persona::Pixel || tab.active_pixel().is_some() {
            let Some(lid) = self.ensure_pixel_layer(page, true) else { return };
            let (fg, bg) = (self.fg, self.bg);
            let (Some(a), Some(b)) = (self.layer_px(lid, start), self.layer_px(lid, end)) else { return };
            self.edit("Degradado", |tab| {
                let psel = tab.psel.clone();
                if let Some(Node { kind: Kind::Pixel(p), .. }) = tab.doc.get_mut(lid) {
                    let xf = p.xf.a();
                    let g = Gradient::linear(fg, bg);
                    let cover = move |px: i32, py: i32| -> f32 {
                        match &psel {
                            None => 1.0,
                            Some(s) => {
                                let q = xf * Point::new(px as f64 + 0.5, py as f64 + 0.5);
                                s.at_pt(q.x, q.y)
                            }
                        }
                    };
                    crate::raster::fill_gradient(p.raster.make_mut(), &g, a, b, radial, 1.0, &cover);
                }
            });
            return;
        }
        // With nothing selected, the object the drag starts on (it becomes the selection).
        let ids = if tab.sel.is_empty() {
            let hit = tab.pages().get(page).and_then(|pg| hit_test(pg, start, 4.0 / tab.zoom, false));
            hit.into_iter().collect::<Vec<_>>()
        } else {
            tab.sel.clone()
        };
        if ids.is_empty() {
            return;
        }
        let cur = self.fill.clone();
        self.edit("Degradado", |tab| {
            tab.sel = ids.clone();
            for id in ids {
                if let Some(Node { kind: Kind::Shape(s), .. }) = tab.doc.get_mut(id) {
                    let bb = s.local_bounds();
                    let inv = s.xf.a().inverse();
                    let (ls, le) = (inv * start, inv * end);
                    let u = |p: Point| [(p.x - bb.x0) / bb.width().max(1e-6), (p.y - bb.y0) / bb.height().max(1e-6)];
                    // Patterns, textures, dots and procedural fills: the drag starts the motif where
                    // it starts, and sets its size (and angle) by its length (and direction).
                    let d = le - ls;
                    let (len, deg) = (d.hypot().max(2.0), d.y.atan2(d.x).to_degrees());
                    match &mut s.fill {
                        Paint::Pattern(p) => {
                            p.offset = [ls.x, ls.y];
                            p.angle = deg;
                            p.scale = len;
                            continue;
                        }
                        Paint::Texture(t) => {
                            t.offset = [ls.x, ls.y];
                            t.scale = len;
                            continue;
                        }
                        Paint::Dots(dt) => {
                            dt.offset = [ls.x, ls.y];
                            dt.angle = deg;
                            dt.spacing = len.max(dt.size * 0.5);
                            continue;
                        }
                        Paint::Procedural(pf) => {
                            pf.offset = [ls.x, ls.y];
                            pf.angle = deg;
                            pf.scale = len;
                            continue;
                        }
                        Paint::Mesh(_) => continue,
                        _ => {}
                    }
                    let stops = match (s.fill.gradient(), cur.gradient(), &s.fill) {
                        (Some(g), _, _) => g.stops.clone(),
                        (_, Some(g), _) => g.stops.clone(),
                        (_, _, Paint::Solid(c)) => vec![(0.0, *c), (1.0, Rgba::WHITE)],
                        _ => vec![(0.0, Rgba::BLACK), (1.0, Rgba::WHITE)],
                    };
                    let g = Gradient { mids: vec![], stops, start: u(ls), end: u(le) };
                    // The interactive fill keeps the gradient's type (linear, radial, conical,
                    // square, shaped); ⌥ makes a new one radial.
                    s.fill = match &s.fill {
                        Paint::Radial(_) => Paint::Radial(g),
                        Paint::Conical(_) => Paint::Conical(g),
                        Paint::Square(_) => Paint::Square(g),
                        Paint::Shaped(_) => Paint::Shaped(g),
                        _ if radial => Paint::Radial(g),
                        _ => Paint::Linear(g),
                    };
                }
            }
        });
    }

    /// Gives the selection the current fill (or stroke) colour.
    pub fn apply_paint_to_selection(&mut self, fill: bool) {
        let (f, s) = (self.fill.clone(), self.stroke.clone());
        let Some(tab) = self.tab() else { return };
        if tab.sel.is_empty() {
            return;
        }
        let editing_text = tab.text.is_some();
        let ids = tab.sel.clone();
        if !editing_text {
            self.edit(if fill { "Relleno" } else { "Trazo" }, |tab| {
                for id in ids {
                    if let Some(n) = tab.doc.get_mut(id) {
                        n.walk_mut(&mut |n| {
                            if let Kind::Shape(sh) = &mut n.kind {
                                if fill {
                                    sh.fill = f.clone();
                                } else {
                                    sh.stroke.paint = s.paint.clone();
                                    if sh.stroke.width <= 0.0 {
                                        sh.stroke.width = s.width.max(1.0);
                                    }
                                }
                            }
                        });
                    }
                }
            });
        }
        // Text gets the fill colour.
        if fill {
            if let Some(c) = self.fill.main_color() {
                self.format_text("Color de texto", &move |cf: &mut CharFmt| cf.color = c);
            }
        }
    }
}

fn poly_path(pts: &[Point]) -> BezPath {
    let mut b = BezPath::new();
    if let Some(f) = pts.first() {
        b.move_to(*f);
        for p in &pts[1..] {
            b.line_to(*p);
        }
        b.close_path();
    }
    b
}

/// Whether object `id` is inside a clipping mask or a frame (a shape holding objects), rather
/// than right in a layer or a group.
pub(crate) fn in_clip_mask(tab: &DocTab, id: u64) -> bool {
    tab.doc
        .find(id)
        .filter(|p| p.idx.len() >= 3)
        .and_then(|p| {
            let parent = NodePath { master: p.master, page: p.page, idx: p.idx[..p.idx.len() - 1].to_vec() };
            tab.doc.node(&parent).map(|n| matches!(n.kind, Kind::Shape(_)) && !n.children.is_empty())
        })
        .unwrap_or(false)
}

/// The colour of the object at `pt` on page `page` exactly as it was given, for the Cuentagotas
/// (asked for on 2026-12-27; reading the drawn pixel gave a colour a little off, its edges
/// smoothed, its colours managed and rounded to 8 bits): a shape's line where the pointer is on
/// it, else its fill; a text's, the letter's under the pointer (or the text's fill over it). None
/// when that is not one plain colour (a gradient, a pattern, a picture): it is read as drawn then.
pub(crate) fn object_color_at(tab: &DocTab, page: usize, pt: Point) -> Option<Rgba> {
    let pg = tab.pages().get(page)?;
    let tol = 4.0 / tab.zoom.max(1e-6);
    let id = hit_test(pg, pt, tol, true)?;
    let n = tab.doc.get(id)?;
    let solid = |p: &Paint| if let Paint::Solid(c) = p { Some(*c) } else { None };
    match &n.kind {
        Kind::Shape(s) if n.children.is_empty() => {
            // On its line: how far from its outline the pointer is, against half the line's width
            // (as drawn, scaled with the shape).
            if s.stroke.visible() {
                if let Some(path) = crate::booleans::node_outline(n) {
                    use kurbo::ParamCurveNearest as _;
                    let d = path.segments().map(|sg| sg.nearest(pt, 1e-6).distance_sq).fold(f64::INFINITY, f64::min).sqrt();
                    let k = s.xf.a().determinant().abs().sqrt();
                    if d <= s.stroke.width * k / 2.0 + tol * 0.5 {
                        return solid(&s.stroke.paint);
                    }
                }
            }
            if matches!(s.fill, Paint::None) {
                return s.stroke.visible().then(|| solid(&s.stroke.paint)).flatten();
            }
            solid(&s.fill)
        }
        Kind::Text(t) => {
            // A plain fill added over the letters is what shows.
            if let Some(c) = n.appearance.iter().rev().find_map(|a| if let Appearance::Fill(p) = a { solid(p) } else { None }) {
                return Some(c);
            }
            let fl = tab.layouts.get(&t.story)?.frame(n.id)?;
            let lp = t.xf.a().inverse() * pt;
            // The letter nearest the pointer (by its middle), its own colour.
            let g = fl.glyphs.iter().min_by(|a, b| {
                let d = |g: &crate::compose::LGlyph| (Point::new(g.x + g.size * 0.25, g.y - g.size * 0.35) - lp).hypot2();
                d(a).total_cmp(&d(b))
            })?;
            Some(g.color)
        }
        _ => None,
    }
}

/// The text that holds `id` as its picture (a text used as a picture frame), if any.
fn text_holding(doc: &Document, id: u64) -> Option<u64> {
    fn find(n: &Node, id: u64, text: Option<u64>) -> Option<u64> {
        let here = if matches!(n.kind, Kind::Text(_)) && !n.children.is_empty() { Some(n.id) } else { text };
        for c in &n.children {
            if c.id == id {
                return here;
            }
            if let Some(t) = find(c, id, here) {
                return Some(t);
            }
        }
        None
    }
    for page in doc.pages.iter().chain(doc.masters.iter()) {
        for l in &page.layers {
            if let Some(t) = find(l, id, None) {
                return Some(t);
            }
        }
    }
    None
}

/// The tools whose icon is their pointer on the Lienzo, and the icon's working tip (in its 18
/// units): the pen's, pencil's, knife's and dropper's point, the line's first end, the crossing
/// where a crop starts and the middle of the erasers' rubbing end.
pub(crate) fn pointer_icon(tool: Tool) -> Option<(&'static str, Vec2)> {
    Some(match tool {
        Tool::Pen => ("tool-pen", Vec2::new(2.07, 15.93)),
        Tool::Pencil => ("tool-pencil", Vec2::new(2.11, 15.89)),
        Tool::Line => ("tool-line", Vec2::new(3.6, 14.4)),
        Tool::Crop => ("tool-crop", Vec2::new(4.5, 4.5)),
        Tool::Knife => ("tool-knife", Vec2::new(0.62, 14.55)),
        Tool::Eraser => ("tool-eraser", Vec2::new(4.05, 13.95)),
        Tool::VEraser => ("tool-eraser-vector", Vec2::new(5.04, 12.96)),
        Tool::Eyedropper => ("tool-eyedropper", Vec2::new(2.04, 15.97)),
        _ => return None,
    })
}

/// The pointer of a tool that has one (`pointer_icon`) at `p`, in place of the system's.
pub(crate) fn paint_tool_pointer(ctx: &egui::Context, tool: Tool, p: Pos2) {
    let Some((icon, tip)) = pointer_icon(tool) else { return };
    ctx.set_cursor_icon(egui::CursorIcon::None);
    let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("tool-pointer")));
    crate::icons::paint_pointer(&painter, ctx, icon, p, tip);
}

/// The eyedropper pointer at `p`: the tool's icon with its tip there (a light edge keeps it seen
/// on any colour) and, with `cross`, a small cross marking the exact point it takes the colour
/// from.
pub(crate) fn paint_eyedropper(ui: &egui::Ui, p: Pos2, cross: bool) {
    let ctx = ui.ctx();
    let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("tool-pointer")));
    let (white, ink) = (egui::Color32::WHITE, egui::Color32::from_gray(24));
    // The tip goes on the point (or just above and to the right of the cross).
    let tip = if cross { p + Vec2::new(5.0, -5.0) } else { p };
    paint_tool_pointer(ctx, Tool::Eyedropper, tip);
    if cross {
        for (a, b) in [(Vec2::new(-7.0, 0.0), Vec2::new(7.0, 0.0)), (Vec2::new(0.0, -7.0), Vec2::new(0.0, 7.0))] {
            painter.line_segment([p + a, p + b], egui::Stroke::new(3.0, white));
            painter.line_segment([p + a, p + b], egui::Stroke::new(1.2, ink));
        }
    }
}

impl App {
    /// Whether a press at `pos` takes hold of the chosen objects: their box's handles, their
    /// centre point, or one of them.
    pub(crate) fn sel_grab_at(&self, pos: Pos2) -> bool {
        let Some(tab) = self.docs.get(self.active) else { return false };
        if tab.sel.is_empty() || tab.text.is_some() {
            return false;
        }
        let (page, pt) = self.page_point(tab, pos);
        let (Some((frame, b)), Some(sp)) = (tab.sel_box(), tab.sel_page()) else { return false };
        if sp != page {
            return false;
        }
        let rect = self.canvas_rect;
        let corners = crate::tools::box_corners(crate::canvas::xf_to_screen(tab, rect, sp) * frame, b);
        let center = tab.pivot_point().unwrap_or(frame * b.center());
        if crate::canvas::page_to_screen(tab, rect, sp, center).distance(pos) <= 7.0 || crate::tools::handle_zone(&corners, pos).is_some() {
            return true;
        }
        let tol = 4.0 / tab.zoom;
        tab.pages().get(page).and_then(|pg| hit_test(pg, pt, tol, false)).is_some_and(|id| tab.sel.contains(&id) || tab.sel.iter().any(|s| tab.doc.find(*s).is_some_and(|f| tab.doc.find(id).is_some_and(|g| f.page == g.page && f.idx.starts_with(&g.idx)))))
    }

    /// Whether ⌥ makes the pointer an eyedropper: a mesh node or a gradient colour is chosen.
    pub(crate) fn alt_pick_on(&self) -> bool {
        let mesh = self.mesh_edit_on() && self.mesh_sel.is_some_and(|s| Some(s.0) == self.mesh_target());
        mesh || self.grad_stop.is_some()
    }

    /// The colour taken with ⌥ goes to the chosen mesh node, or to the chosen gradient colour.
    pub(crate) fn alt_pick_apply(&mut self, c: Rgba) {
        if let Some((nid, cc, rr)) = self.mesh_sel.filter(|s| self.mesh_edit_on() && Some(s.0) == self.mesh_target()) {
            self.live_edit("Color del nodo de malla", |t| {
                if let Some(Node { kind: Kind::Shape(s), .. }) = t.doc.get_mut(nid) {
                    if let Paint::Mesh(m) = &mut s.fill {
                        let cols = m.cols;
                        if let Some(k) = m.colors.get_mut(rr * cols + cc) {
                            *k = c;
                        }
                    }
                }
            });
            self.mesh_bind = true;
        } else if let Some((id, extra, k)) = self.grad_stop {
            self.set_grad_stop(id, extra, k, c);
        }
    }
}
