//! Board's pointers on a chosen table: two light rails of tabs floating just off it, over its
//! columns (A, B, C…) and beside its rows (1, 2, 3…). The chosen cells' tabs are a pill in the
//! accent's tint (solid accent when whole columns or rows are chosen); the tab under the pointer
//! lifts as a white pill with its arrow — a click chooses the column or row, ⇧ or a drag over
//! them more, the line between two tabs dragged widens a column or heightens a row — and, while
//! the pointer is on that line, a small «+» appears just outside the rail: a click inserts a
//! column (row) after it — and the arrow opens a menu that inserts, deletes, sorts and fits.
//! The round handle in the rails'
//! corner chooses the whole table (dragged, it moves it), «=» under the rows adds or takes away
//! rows and «||» after the columns columns. The chosen cells have a crisp ring with a soft glow
//! and a handle at two corners that, dragged, takes in more cells or fewer (their name, «B3:C4»,
//! in a small pill beside it while it moves). Inside, the lines
//! between cells are dragged too, a press (with the selection, on a chosen table) chooses cells
//! and a drag sweeps over them, and ⌥ drags a cell's picture or graphic inside it. Merged cells
//! are one cell: no line inside them answers, and choosing them chooses all of them. Everything
//! is drawn at its size on screen, whatever the zoom, in the light and dark looks.

use crate::app::App;
use crate::model::TableData;
use crate::tools::{Drag, Tool};
use eframe::egui::{self, emath::GuiRounding, Color32, Pos2, Stroke, Vec2};
use kurbo::{Affine, Point};

/// What the pointer is over on a chosen table.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum TableSpot {
    ColTab(usize),
    RowTab(usize),
    /// The line after column (row) i: dragged, it widens (heightens) it.
    ColLine(usize),
    RowLine(usize),
    Cell(usize, usize),
    /// The round handle at the top-left corner: a click chooses the whole table, a drag moves it.
    Corner,
    /// «=» under the table (rows) and «||» beside it (columns): dragged, they add or take away.
    GrowRows,
    GrowCols,
    /// The arrow of a column's (row's) tab: its menu.
    ColMenu(usize),
    RowMenu(usize),
    /// The chosen cells' handles, at their first and last corners: dragged, they take in more
    /// cells or fewer (the other corner stays).
    RangeStart,
    RangeEnd,
    /// The «+» that shows beside a rail's line while the pointer is on it: a click inserts a
    /// column (row) after the one the line follows.
    InsertCol(usize),
    InsertRow(usize),
}

/// Sizes on screen (points): the column rail's height and the gap between the rails and the
/// table; the round of the rails' corners; how far in from a rail's edges a pill (chosen or
/// under the pointer) sits and how far in its separators stop; the corner handle's radius; the
/// «=» and «||» buttons' radius and how far out from the table their middle is; a tab's arrow,
/// its radius and how far in from the tab's end its middle is; the chosen cells' handles'
/// radius; the «+»'s radius and how far out from its rail its middle is.
const TAB_H: f64 = 18.0;
const GAP: f64 = 3.0;
const ROUND: f64 = 6.0;
const PILL_IN: f64 = 2.0;
const TICK_IN: f64 = 5.0;
const KNOB_R: f32 = 4.5;
const GROW_R: f64 = 8.0;
const GROW_OUT: f64 = 13.0;
const ARROW_R: f64 = 6.0;
const ARROW_IN: f64 = 9.0;
const HANDLE_R: f64 = 4.5;
const PLUS_R: f64 = 7.0;
const PLUS_OUT: f64 = 5.0;

/// The row rail's width on screen: room for the last row's number and the arrow.
fn row_tab_w(rows: usize) -> f64 {
    (19.0 + 6.0 * rows.max(1).to_string().len() as f64).max(28.0)
}

/// A tab's menu, open: its table, columns or rows, the one whose arrow was clicked, the first and
/// last chosen, and the arrow on screen (the menu opens under it).
#[derive(Clone, Copy, Debug)]
struct TabMenu {
    table: u64,
    cols: bool,
    index: usize,
    from: usize,
    to: usize,
    at: egui::Rect,
}

static TAB_MENU: std::sync::Mutex<Option<TabMenu>> = std::sync::Mutex::new(None);

fn tab_menu() -> Option<TabMenu> {
    TAB_MENU.lock().ok().and_then(|m| *m)
}

fn set_tab_menu(m: Option<TabMenu>) {
    if let Ok(mut g) = TAB_MENU.lock() {
        *g = m;
    }
}

/// The line of a rail the «+» shows by (table, columns or rows, the line after that one): set
/// while the pointer is on the line or on the «+» itself, so the «+» answers only when it's
/// there to be seen.
static PLUS_ARM: std::sync::Mutex<Option<(u64, bool, usize)>> = std::sync::Mutex::new(None);

fn plus_arm() -> Option<(u64, bool, usize)> {
    PLUS_ARM.lock().ok().and_then(|m| *m)
}

fn set_plus_arm(a: Option<(u64, bool, usize)>) {
    if let Ok(mut g) = PLUS_ARM.lock() {
        *g = a;
    }
}

impl App {
    /// The chosen table (alone), with its map to the page, its page and the screen's points per
    /// table unit.
    fn chosen_table(&self) -> Option<(u64, Affine, usize, f64)> {
        let tab = self.tab()?;
        if tab.sel.len() != 1 || !matches!(self.tool(), Tool::Move | Tool::Cell) {
            return None;
        }
        let id = tab.sel[0];
        let (_, xf, page) = self.table_of(id)?;
        let k = tab.zoom * xf.determinant().abs().sqrt().max(1e-9);
        Some((id, xf, page, k))
    }

    /// What of the chosen table is under a screen point, and whether it's round it (its tabs,
    /// corner and handles) rather than on it.
    fn spot_at(&self, pos: Pos2) -> Option<(u64, TableSpot, bool)> {
        let (id, xf, page, k) = self.chosen_table()?;
        let (full, _, _) = self.table_of(id)?;
        let q = xf.inverse() * self.to_page(page, pos);
        Self::spot_in(id, &full.shown(), q, k, self.cell_range(), plus_arm())
    }

    /// What of table `id` is at `q` (its own units; `k`: the screen's points per unit), with the
    /// chosen cells `range` and the line the «+» shows by `plus`: it needs no more than the table
    /// itself, so the self test asks it too.
    pub(crate) fn spot_in(id: u64, t: &TableData, q: Point, k: f64, range: Option<(u64, usize, usize, usize, usize)>, plus: Option<(u64, bool, usize)>) -> Option<(u64, TableSpot, bool)> {
        let px = |v: f64| v / k;
        let tol = px(4.0);
        // The rails' reach out from the table (the gap between belongs to them).
        let (th, rw) = (px(GAP + TAB_H), px(GAP + row_tab_w(t.rows)));
        let (w, h) = (t.w, t.h);
        // How far from a point of the table, in screen points.
        let dist = |c: Point| (q - c).hypot() * k;
        let col_of = |x: f64| (0..t.cols).find(|&c| x <= t.col_x(c + 1)).unwrap_or(t.cols - 1);
        let row_of = |y: f64| (0..t.rows).find(|&r| y <= t.row_y(r + 1)).unwrap_or(t.rows - 1);
        let near_col = |x: f64| (0..t.cols).find(|&c| (x - t.col_x(c + 1)).abs() <= tol);
        let near_row = |y: f64| (0..t.rows).find(|&r| (y - t.row_y(r + 1)).abs() <= tol);
        // The chosen cells' handles, over everything else.
        if let Some((_, r0, c0, r1, c1)) = range.filter(|x| x.0 == id && x.3 < t.rows && x.4 < t.cols) {
            if dist(Point::new(t.col_x(c1 + 1), t.row_y(r1 + 1))) <= HANDLE_R + 3.0 {
                return Some((id, TableSpot::RangeEnd, false));
            }
            if dist(Point::new(t.col_x(c0), t.row_y(r0))) <= HANDLE_R + 3.0 {
                return Some((id, TableSpot::RangeStart, false));
            }
        }
        // The «+» by the rail's line the pointer was on (a little beyond what's drawn).
        if let Some((_, cols, i)) = plus.filter(|a| a.0 == id) {
            if cols && i < t.cols && dist(Point::new(t.col_x(i + 1), -px(GAP + TAB_H + PLUS_OUT))) <= PLUS_R + 2.0 {
                return Some((id, TableSpot::InsertCol(i), true));
            }
            if !cols && i < t.rows && dist(Point::new(-px(GAP + row_tab_w(t.rows) + PLUS_OUT), t.row_y(i + 1))) <= PLUS_R + 2.0 {
                return Some((id, TableSpot::InsertRow(i), true));
            }
        }
        // «=» under the row rail, «||» after the column rail.
        let (mid_x, mid_y) = (-px(GAP + row_tab_w(t.rows) / 2.0), -px(GAP + TAB_H / 2.0));
        if dist(Point::new(mid_x, h + px(GROW_OUT))) <= GROW_R + 2.0 {
            return Some((id, TableSpot::GrowRows, true));
        }
        if dist(Point::new(w + px(GROW_OUT), mid_y)) <= GROW_R + 2.0 {
            return Some((id, TableSpot::GrowCols, true));
        }
        // The corner where the rails meet, with its round handle.
        if q.x >= -rw && q.x < 0.0 && q.y >= -th && q.y < 0.0 {
            return Some((id, TableSpot::Corner, true));
        }
        // The column tabs over the table: the line between two, the arrow of the one under the
        // pointer, the tab.
        if q.y >= -th && q.y < 0.0 && q.x >= -tol && q.x <= w + tol {
            if let Some(c) = near_col(q.x) {
                return Some((id, TableSpot::ColLine(c), true));
            }
            let c = col_of(q.x);
            if dist(Point::new(t.col_x(c + 1) - px(ARROW_IN), mid_y)) <= ARROW_R + 1.5 {
                return Some((id, TableSpot::ColMenu(c), true));
            }
            return Some((id, TableSpot::ColTab(c), true));
        }
        // The row tabs at its left.
        if q.x >= -rw && q.x < 0.0 && q.y >= -tol && q.y <= h + tol {
            if let Some(r) = near_row(q.y) {
                return Some((id, TableSpot::RowLine(r), true));
            }
            let r = row_of(q.y);
            if dist(Point::new(-px(GAP + ARROW_IN), (t.row_y(r) + t.row_y(r + 1)) / 2.0)) <= ARROW_R + 1.5 {
                return Some((id, TableSpot::RowMenu(r), true));
            }
            return Some((id, TableSpot::RowTab(r), true));
        }
        if q.x < -tol || q.y < -tol || q.x > w + tol || q.y > h + tol {
            return None;
        }
        // The lines between cells — not inside merged cells, where there's none (the outer left
        // and top edges move the table).
        let (r_at, c_at) = (row_of(q.y.clamp(0.0, h)), col_of(q.x.clamp(0.0, w)));
        if let Some(c) = near_col(q.x) {
            if q.y > tol && (c + 1 >= t.cols || t.anchor(r_at, c) != t.anchor(r_at, c + 1)) {
                return Some((id, TableSpot::ColLine(c), false));
            }
        }
        if let Some(r) = near_row(q.y) {
            if q.x > tol && (r + 1 >= t.rows || t.anchor(r, c_at) != t.anchor(r + 1, c_at)) {
                return Some((id, TableSpot::RowLine(r), false));
            }
        }
        if q.x > tol && q.y > tol {
            let (r, c) = t.anchor(r_at, c_at);
            return Some((id, TableSpot::Cell(r, c), false));
        }
        None
    }

    /// What of the chosen table is under a screen point.
    pub(crate) fn table_spot(&self, pos: Pos2) -> Option<(u64, TableSpot)> {
        self.spot_at(pos).map(|(id, s, _)| (id, s))
    }

    /// The chosen table's tabs, corner and «=» «||» handles under a screen point (round the
    /// table: they come before the selection box's turning and slanting zones, but not before
    /// its handles).
    pub(crate) fn table_chrome_at(&self, pos: Pos2) -> Option<(u64, TableSpot)> {
        let (id, spot, outside) = self.spot_at(pos)?;
        if !outside {
            return None;
        }
        let tab = self.tab()?;
        if crate::tools::shows_handles(self.tool()) {
            if let (Some((frame, b)), Some(sp)) = (tab.sel_box(), tab.sel_page()) {
                let corners = crate::tools::box_corners(crate::canvas::xf_to_screen(tab, self.canvas_rect, sp) * frame, b);
                if matches!(crate::tools::handle_zone(&corners, pos), Some(crate::tools::HandleZone::Scale(_))) {
                    return None;
                }
            }
        }
        Some((id, spot))
    }

    /// The columns (rows) a tab's menu speaks of: the chosen whole columns (rows) when the tab is
    /// one of them, else its own.
    fn tab_run(&self, id: u64, cols: bool, index: usize) -> (usize, usize) {
        let Some((t, _, _)) = self.table_of(id) else { return (index, index) };
        let Some((_, r, c)) = self.table_cell.filter(|x| x.0 == id) else { return (index, index) };
        let (er, ec) = self.table_cell_end.unwrap_or((r, c));
        let (r0, r1, c0, c1) = (r.min(er), r.max(er), c.min(ec), c.max(ec));
        if cols && r0 == 0 && r1 + 1 >= t.rows && (c0..=c1).contains(&index) {
            (c0, c1)
        } else if !cols && c0 == 0 && c1 + 1 >= t.cols && (r0..=r1).contains(&index) {
            (r0, r1)
        } else {
            (index, index)
        }
    }

    /// A press on the chosen table's tabs, corner, handles, lines or cells (true when it took it).
    pub(crate) fn table_press(&mut self, page: usize, pt: Point, pos: Pos2, mods: egui::Modifiers) -> bool {
        let Some((id, spot)) = self.table_spot(pos) else { return false };
        let Some((t, xf, _)) = self.table_of(id) else { return false };
        let (rows, cols) = (t.rows, t.cols);
        let q = xf.inverse() * pt;
        match spot {
            TableSpot::ColTab(c) => {
                let from = if mods.shift { self.table_cell.filter(|x| x.0 == id).map(|x| x.2).unwrap_or(c) } else { c };
                self.table_cell = Some((id, 0, from.min(c)));
                self.table_cell_end = Some((rows - 1, from.max(c)));
                self.drag = Drag::TableTabs { table: id, page, cols: true, from };
            }
            TableSpot::RowTab(r) => {
                let from = if mods.shift { self.table_cell.filter(|x| x.0 == id).map(|x| x.1).unwrap_or(r) } else { r };
                self.table_cell = Some((id, from.min(r), 0));
                self.table_cell_end = Some((from.max(r), cols - 1));
                self.drag = Drag::TableTabs { table: id, page, cols: false, from };
            }
            TableSpot::ColLine(c) => {
                let sizes = t.col_widths();
                if let Some(tb) = self.tab_mut() {
                    tb.snapshot("Ancho de columna");
                }
                self.drag = Drag::TableLine { table: id, page, cols: true, index: c, start: q.x, sizes };
            }
            TableSpot::RowLine(r) => {
                let sizes = t.row_heights();
                if let Some(tb) = self.tab_mut() {
                    tb.snapshot("Altura de fila");
                }
                self.drag = Drag::TableLine { table: id, page, cols: false, index: r, start: q.y, sizes };
            }
            TableSpot::Cell(r, c) => {
                // ⌥ on a cell's picture or graphic moves it inside the cell.
                if mods.alt {
                    if let Some(o) = t.object_at(r, c) {
                        let (dx, dy) = (o.dx, o.dy);
                        if let Some(tb) = self.tab_mut() {
                            tb.snapshot("Mover el contenido de la celda");
                        }
                        self.table_cell = Some((id, r, c));
                        self.table_cell_end = None;
                        self.drag = Drag::CellObject { table: id, page, row: r, col: c, start: q, from: (dx, dy) };
                        return true;
                    }
                }
                self.cell_press(page, pt, mods.shift);
            }
            // The whole table chosen (no cells); dragged, it moves.
            TableSpot::Corner => {
                self.table_cell = None;
                self.table_cell_end = None;
                self.cell_typing = None;
                let Some(tb) = self.tab_mut() else { return true };
                let Some(n) = tb.doc.get(id).cloned() else { return true };
                let was_dirty = tb.dirty;
                tb.sel = vec![id];
                tb.page = page;
                tb.snapshot("Mover");
                let bounds = n.page_bounds().unwrap_or(kurbo::Rect::ZERO);
                self.drag = Drag::MoveSel { page, start: pt, orig: vec![(id, n)], bounds, moved: false, was_dirty };
            }
            // A handle of the chosen cells: the other corner stays, the drag takes the cells up to
            // the one under the pointer (as a drag over the cells does).
            TableSpot::RangeStart | TableSpot::RangeEnd => {
                let Some((_, r0, c0, r1, c1)) = self.cell_range().filter(|x| x.0 == id) else { return false };
                let (from, to) = if spot == TableSpot::RangeEnd { ((r0, c0), (r1, c1)) } else { ((r1, c1), (r0, c0)) };
                self.cell_typing = None;
                self.table_cell = Some((id, from.0, from.1));
                self.table_cell_end = Some(to);
                self.drag = Drag::CellRange { table: id, page };
            }
            TableSpot::GrowRows | TableSpot::GrowCols => {
                let along_cols = spot == TableSpot::GrowCols;
                let orig = Box::new(t.clone());
                if let Some(tb) = self.tab_mut() {
                    tb.snapshot(if along_cols { "Columnas de la tabla" } else { "Filas de la tabla" });
                }
                self.drag = Drag::TableGrow { table: id, page, cols: along_cols, start: if along_cols { q.x } else { q.y }, orig };
            }
            // The «+»: a column (row) after the line's, chosen once it's made (one step to undo).
            TableSpot::InsertCol(i) | TableSpot::InsertRow(i) => {
                let at = i + 1;
                self.cell_typing = None;
                if matches!(spot, TableSpot::InsertCol(_)) {
                    self.table_edit(id, "Insertar columna", |tb| {
                        let (w0, h0) = (tb.w, tb.h);
                        tb.insert_col(at);
                        tb.keep_box(w0, h0);
                    });
                    self.table_cell = Some((id, 0, at));
                    self.table_cell_end = Some((rows - 1, at));
                } else {
                    self.table_edit(id, "Insertar fila", |tb| {
                        let (w0, h0) = (tb.w, tb.h);
                        tb.insert_row(at);
                        tb.keep_box(w0, h0);
                    });
                    self.table_cell = Some((id, at, 0));
                    self.table_cell_end = Some((at, cols - 1));
                }
            }
            // Its column (row) chosen — or the chosen ones it's among — and its menu open under
            // the arrow.
            TableSpot::ColMenu(i) | TableSpot::RowMenu(i) => {
                let along_cols = matches!(spot, TableSpot::ColMenu(_));
                let (from, to) = self.tab_run(id, along_cols, i);
                if along_cols {
                    self.table_cell = Some((id, 0, from));
                    self.table_cell_end = Some((rows - 1, to));
                } else {
                    self.table_cell = Some((id, from, 0));
                    self.table_cell_end = Some((to, cols - 1));
                }
                self.cell_typing = None;
                if let Some(at) = self.tab_arrow_rect(id, along_cols, i) {
                    set_tab_menu(Some(TabMenu { table: id, cols: along_cols, index: i, from, to, at }));
                }
            }
        }
        true
    }

    /// A tab's arrow on screen.
    fn tab_arrow_rect(&self, id: u64, cols: bool, i: usize) -> Option<egui::Rect> {
        let (cid, xf, page, k) = self.chosen_table()?;
        if cid != id {
            return None;
        }
        let (full, _, _) = self.table_of(id)?;
        let t = full.shown();
        let tab = self.tab()?;
        let c = if cols { Point::new(t.col_x(i + 1) - ARROW_IN / k, -(GAP + TAB_H / 2.0) / k) } else { Point::new(-(GAP + ARROW_IN) / k, (t.row_y(i) + t.row_y(i + 1)) / 2.0) };
        let s = crate::canvas::page_to_screen(tab, self.canvas_rect, page, xf * c);
        Some(egui::Rect::from_center_size(s, Vec2::splat(ARROW_R as f32 * 2.0)))
    }

    /// Dragging over the tabs (several columns or rows), a line (a column's width, a row's
    /// height), «=» or «||» (rows or columns more or fewer) or a cell's content.
    pub(crate) fn table_pointer_drag(&mut self, pos: Pos2) -> bool {
        enum D {
            Tabs { table: u64, page: usize, cols: bool, from: usize },
            Line { table: u64, page: usize, cols: bool, index: usize, start: f64, sizes: Vec<f64> },
            Obj { table: u64, page: usize, row: usize, col: usize, start: Point, from: (f64, f64) },
            Grow { table: u64, page: usize, cols: bool, start: f64, orig: TableData },
        }
        let d = match &self.drag {
            Drag::TableTabs { table, page, cols, from } => D::Tabs { table: *table, page: *page, cols: *cols, from: *from },
            Drag::TableLine { table, page, cols, index, start, sizes } => D::Line { table: *table, page: *page, cols: *cols, index: *index, start: *start, sizes: sizes.clone() },
            Drag::CellObject { table, page, row, col, start, from } => D::Obj { table: *table, page: *page, row: *row, col: *col, start: *start, from: *from },
            Drag::TableGrow { table, page, cols, start, orig } => D::Grow { table: *table, page: *page, cols: *cols, start: *start, orig: (**orig).clone() },
            _ => return false,
        };
        match d {
            D::Tabs { table, page, cols, from } => {
                let Some((t, xf, _)) = self.table_of(table) else { return true };
                let q = xf.inverse() * self.to_page(page, pos);
                if cols {
                    let c = (0..t.cols).find(|&c| q.x <= t.col_x(c + 1)).unwrap_or(t.cols - 1);
                    let rows = t.rows;
                    self.table_cell = Some((table, 0, from.min(c)));
                    self.table_cell_end = Some((rows - 1, from.max(c)));
                } else {
                    let r = (0..t.rows).find(|&r| q.y <= t.row_y(r + 1)).unwrap_or(t.rows - 1);
                    let cols_n = t.cols;
                    self.table_cell = Some((table, from.min(r), 0));
                    self.table_cell_end = Some((from.max(r), cols_n - 1));
                }
                true
            }
            D::Line { table, page, cols, index, start, sizes } => {
                let Some((_, xf, _)) = self.table_of(table) else { return true };
                let q = xf.inverse() * self.to_page(page, pos);
                let d = if cols { q.x - start } else { q.y - start };
                let mut s = sizes.clone();
                if let Some(v) = s.get_mut(index) {
                    *v = (*v + d).max(4.0);
                }
                let size = s.get(index).copied().unwrap_or(0.0);
                if let Some(tb) = self.tab_mut() {
                    if let Some(t) = crate::tablemode::table_mut(tb, table) {
                        if cols {
                            t.set_col_widths(&s);
                        } else {
                            t.set_row_heights(&s);
                        }
                    }
                    tb.touch();
                    let k = tb.doc.unit.pts(tb.doc.dpi);
                    let u = tb.doc.unit.short();
                    self.hint = format!("{} {:.1} {u}", if cols { "Ancho" } else { "Alto" }, size / k);
                }
                true
            }
            D::Obj { table, page, row, col, start, from } => {
                let Some((_, xf, _)) = self.table_of(table) else { return true };
                let q = xf.inverse() * self.to_page(page, pos);
                let (dx, dy) = (from.0 + q.x - start.x, from.1 + q.y - start.y);
                if let Some(tb) = self.tab_mut() {
                    if let Some(t) = crate::tablemode::table_mut(tb, table) {
                        if let Some(o) = t.objects.iter_mut().find(|o| o.row == row && o.col == col) {
                            o.dx = dx;
                            o.dy = dy;
                        }
                    }
                    tb.touch();
                }
                true
            }
            // As many rows (columns) more as the last one's height (width) fits in the drag, or
            // as many fewer (only empty ones, and one stays), from the table as it was.
            D::Grow { table, page, cols, start, orig } => {
                let Some((_, xf, _)) = self.table_of(table) else { return true };
                let q = xf.inverse() * self.to_page(page, pos);
                let d = if cols { q.x - start } else { q.y - start };
                let step = if cols { orig.col_widths().last().copied() } else { orig.row_heights().last().copied() }.unwrap_or(20.0).max(4.0);
                let n = (d / step).round() as i64;
                let (w0, h0) = (orig.w, orig.h);
                let mut t = orig;
                if n > 0 {
                    for _ in 0..n.min(200) {
                        if cols {
                            if t.cols >= 50 {
                                break;
                            }
                            t.insert_col(t.cols);
                        } else {
                            if t.rows >= 1000 {
                                break;
                            }
                            t.insert_row(t.rows);
                        }
                    }
                } else {
                    for _ in 0..(-n).min(1000) {
                        if cols {
                            if t.cols <= 1 || !t.col_empty(t.cols - 1) {
                                break;
                            }
                            t.delete_col(t.cols - 1);
                        } else {
                            if t.rows <= 1 || !t.row_empty(t.rows - 1) {
                                break;
                            }
                            t.delete_row(t.rows - 1);
                        }
                    }
                }
                // The rows (columns) added or taken away share the box the table was made with.
                t.keep_box(w0, h0);
                let count = if cols { t.cols } else { t.rows };
                if let Some(tb) = self.tab_mut() {
                    if let Some(x) = crate::tablemode::table_mut(tb, table) {
                        if *x != t {
                            *x = t;
                            tb.touch();
                        }
                    }
                }
                self.hint = format!("{} {count}", if cols { "Columnas:" } else { "Filas:" });
                true
            }
        }
    }

    /// «=» or «||» let go: a click that changed nothing leaves no step in the history; the
    /// chosen cells stay inside the table.
    pub(crate) fn table_grow_done(&mut self, table: u64, orig: &TableData) {
        self.hint.clear();
        let same = self.table_of(table).is_some_and(|(t, _, _)| t == orig);
        let size = self.table_of(table).map(|(t, _, _)| (t.rows, t.cols));
        if same {
            if let Some(tb) = self.tab_mut() {
                if matches!(tb.undo.last(), Some((l, _)) if l == "Filas de la tabla" || l == "Columnas de la tabla") {
                    tb.undo.pop();
                }
            }
        }
        if let (Some((id, r, c)), Some((rows, cols))) = (self.table_cell.filter(|x| x.0 == table), size) {
            if r >= rows || c >= cols {
                self.table_cell = Some((id, r.min(rows - 1), c.min(cols - 1)));
            }
            if let Some((er, ec)) = self.table_cell_end {
                self.table_cell_end = Some((er.min(rows - 1), ec.min(cols - 1)));
            }
        }
    }

    /// The cursor over the chosen table: a resize cursor on its lines and on «=» «||», a hand on
    /// its tabs, arrows and «+», the move cursor on its corner, a slanted one on the chosen cells'
    /// handles (and while one is dragged).
    pub(crate) fn table_cursor(&self, pos: Pos2) -> Option<egui::CursorIcon> {
        let (_, spot) = self.table_spot(pos)?;
        Some(match spot {
            TableSpot::ColLine(_) => egui::CursorIcon::ResizeColumn,
            TableSpot::RowLine(_) => egui::CursorIcon::ResizeRow,
            TableSpot::ColTab(_) | TableSpot::RowTab(_) | TableSpot::ColMenu(_) | TableSpot::RowMenu(_) | TableSpot::InsertCol(_) | TableSpot::InsertRow(_) => egui::CursorIcon::PointingHand,
            TableSpot::Corner => egui::CursorIcon::Move,
            TableSpot::GrowRows => egui::CursorIcon::ResizeVertical,
            TableSpot::GrowCols => egui::CursorIcon::ResizeHorizontal,
            TableSpot::RangeStart | TableSpot::RangeEnd => egui::CursorIcon::ResizeNwSe,
            TableSpot::Cell(..) => egui::CursorIcon::Cell,
        })
    }

    /// The chosen table's rails: light rounded bars floating just off the table, over its columns
    /// and beside its rows, with a soft shadow and a hairline edge, small grey letters and
    /// numbers between short separators, and a chip where they meet holding the round handle
    /// that chooses the whole table. The chosen cells' tabs are one pill for each run, in the
    /// accent's tint and lettered in it — the accent itself, lettered white, when whole columns
    /// or rows are chosen; the tab under the pointer lifts as a white pill showing its arrow.
    /// Then «=» and «||», and the line under the pointer or being dragged, with a grip on its
    /// rail.
    pub(crate) fn paint_table_tabs(&self, painter: &egui::Painter, view: egui::Rect) {
        use std::f64::consts::PI;
        let Some((id, xf, page, k)) = self.chosen_table() else {
            set_plus_arm(None);
            return;
        };
        let Some((full, _, _)) = self.table_of(id) else { return };
        let t = full.shown();
        let Some(tab) = self.tab() else { return };
        let pal = self.pal;
        // Table units to the screen; on whole pixels when the table isn't turned or slanted.
        let m = crate::canvas::xf_to_screen(tab, view, page) * xf;
        let co = m.as_coeffs();
        let upright = co[1].abs() < 1e-9 && co[2].abs() < 1e-9 && co[0] > 0.0 && co[3] > 0.0;
        let angle = co[1].atan2(co[0]) as f32;
        let ppp = painter.pixels_per_point();
        let to = |p: Point| {
            let s = m * p;
            Pos2::new(s.x as f32, s.y as f32)
        };
        let px = |v: f64| v / k;
        // Screen points per table unit across and down; a table x (y) moved to the nearest edge
        // between two pixels, when upright.
        let (kx, ky) = if upright { (co[0], co[3]) } else { (k, k) };
        let snap_x = |x: f64| if upright { ((co[0] * x + co[4]).round_to_pixels(ppp) - co[4]) / co[0] } else { x };
        let snap_y = |y: f64| if upright { ((co[3] * y + co[5]).round_to_pixels(ppp) - co[5]) / co[3] } else { y };
        // The rails (table units): the columns' over the table and the rows' at its left, a gap
        // off it; their middle lines.
        let (col_y0, col_y1) = (-px(GAP + TAB_H), -px(GAP));
        let (row_x0, row_x1) = (-px(GAP + row_tab_w(t.rows)), -px(GAP));
        let (mid_y, mid_x) = ((col_y0 + col_y1) / 2.0, (row_x0 + row_x1) / 2.0);
        // A box from a to b (table units, a its top left), on pixels, its corners rounded by r
        // on screen (at most half its sides), `inset` screen points inside its edges.
        let rounded = |a: Point, b: Point, r: f64, inset: f64| -> Vec<Pos2> {
            let (a, b) = (Point::new(snap_x(a.x) + inset / kx, snap_y(a.y) + inset / ky), Point::new(snap_x(b.x) - inset / kx, snap_y(b.y) - inset / ky));
            let r = (r - inset).min((b.x - a.x) * kx / 2.0).min((b.y - a.y) * ky / 2.0).max(0.0);
            let mut pts = Vec::with_capacity(36);
            for (p, dx, dy, a0) in [(a, 1.0, 1.0, PI), (Point::new(b.x, a.y), -1.0, 1.0, 1.5 * PI), (b, -1.0, -1.0, 0.0), (Point::new(a.x, b.y), 1.0, -1.0, 0.5 * PI)] {
                if r > 0.05 {
                    let c = Point::new(p.x + dx * r / kx, p.y + dy * r / ky);
                    for i in 0..=8 {
                        let s = a0 + i as f64 * PI / 16.0;
                        pts.push(to(Point::new(c.x + r / kx * s.cos(), c.y + r / ky * s.sin())));
                    }
                } else {
                    pts.push(to(p));
                }
            }
            pts
        };
        // A soft shadow under a box, `down` points lower (blurred when the table is upright).
        let shade = |a: Point, b: Point, r: f64, c: Color32, blur: f32, down: f32| {
            if upright {
                let rect = egui::Rect::from_two_pos(to(Point::new(snap_x(a.x), snap_y(a.y))), to(Point::new(snap_x(b.x), snap_y(b.y)))).translate(Vec2::new(0.0, down));
                painter.add(egui::epaint::RectShape::filled(rect, egui::CornerRadius::same(r.round().clamp(0.0, 60.0) as u8), c).with_blur_width(blur));
            } else {
                let pts: Vec<Pos2> = rounded(a, b, r, 0.0).into_iter().map(|p| p + Vec2::new(0.0, down)).collect();
                painter.add(egui::Shape::convex_polygon(pts, c.gamma_multiply(0.5), Stroke::NONE));
            }
        };
        // A box filled, with a hairline just inside its edge (none when `edge` is clear).
        let chip = |a: Point, b: Point, r: f64, fill: Color32, edge: Color32| {
            painter.add(egui::Shape::convex_polygon(rounded(a, b, r, 0.0), fill, Stroke::NONE));
            if edge.a() > 0 {
                painter.add(egui::Shape::closed_line(rounded(a, b, r, 0.5 / ppp as f64), Stroke::new(1.0 / ppp, edge)));
            }
        };
        // A hairline — one pixel of the screen — from a to b (on a pixel's middle when upright).
        let hair = |a: Point, b: Point, c: Color32| {
            let (mut p, mut q) = (to(a), to(b));
            if upright {
                if (p.x - q.x).abs() < 0.01 {
                    p.x = p.x.round_to_pixel_center(ppp);
                    q.x = p.x;
                } else {
                    p.y = p.y.round_to_pixel_center(ppp);
                    q.y = p.y;
                }
            }
            painter.line_segment([p, q], Stroke::new(1.0 / ppp, c));
        };
        // A tab's letters or number about `at`, left out where they'd be wider than `room`.
        let label = |at: Point, s: &str, c: Color32, bold: bool, room: f64| {
            let font = if bold { crate::theme::semibold(10.0) } else { egui::FontId::proportional(10.0) };
            let g = painter.layout_no_wrap(s.to_string(), font, c);
            if g.size().x as f64 > room - 2.0 {
                return;
            }
            let center = to(at);
            let pos = center - g.size() / 2.0;
            if upright {
                painter.galley(pos.round_to_pixels(ppp), g, c);
            } else {
                painter.add(egui::epaint::TextShape::new(pos, g, c).with_angle_and_anchor(angle, egui::Align2::CENTER_CENTER));
            }
        };
        let mix = |a: Color32, b: Color32, f: f32| {
            let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * f).round() as u8;
            Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
        };
        // Light greys in both looks (the rails sit on the page), a touch deeper in the dark one,
        // where their shadow is stronger too: the rails, their edge and shadow, the separators,
        // the letters, the handles' rings. A run of chosen tabs is a pill in the accent's tint,
        // or the accent itself when whole columns or rows are chosen.
        let rgb = Color32::from_rgb;
        let (rail, edge, under, tick, ink, ring) = if pal.dark {
            (rgb(0xEA, 0xEA, 0xEF), Color32::from_black_alpha(46), Color32::from_black_alpha(110), Color32::from_black_alpha(30), rgb(0x5E, 0x5E, 0x64), rgb(0x9C, 0x9C, 0xA2))
        } else {
            (rgb(0xF2, 0xF2, 0xF5), Color32::from_black_alpha(24), Color32::from_black_alpha(40), Color32::from_black_alpha(24), rgb(0x86, 0x86, 0x8B), rgb(0xB0, 0xB0, 0xB6))
        };
        let accent = pal.accent;
        let tint = mix(Color32::WHITE, accent, 0.16);
        let range = self.cell_range().filter(|x| x.0 == id).map(|x| (x.1, x.2, x.3, x.4));
        let whole_cols = range.is_some_and(|(r0, _, r1, _)| r0 == 0 && r1 + 1 >= full.rows);
        let whole_rows = range.is_some_and(|(_, c0, _, c1)| c0 == 0 && c1 + 1 >= full.cols);
        // The tabs of the chosen cells — not every row's when whole columns are chosen (nor every
        // column's for whole rows): that says nothing.
        let col_on = |c: usize| range.is_some_and(|(_, c0, _, c1)| c >= c0 && c <= c1) && (whole_cols || !whole_rows);
        let row_on = |r: usize| range.is_some_and(|(r0, _, r1, _)| r >= r0 && r <= r1) && (whole_rows || !whole_cols);
        // What the pointer is over (nothing while dragging), and the menu open on this table.
        let hover = painter.ctx().input(|i| i.pointer.hover_pos()).filter(|h| view.contains(*h));
        let hot_full = if matches!(self.drag, Drag::None) { hover.and_then(|h| self.spot_at(h)).filter(|s| s.0 == id) } else { None };
        let hot = hot_full.map(|s| s.1);
        // The «+» shows by the line of a rail the pointer is on, and stays while it's on the «+».
        let plus = match hot_full {
            Some((_, TableSpot::ColLine(i) | TableSpot::InsertCol(i), true)) => Some((true, i)),
            Some((_, TableSpot::RowLine(i) | TableSpot::InsertRow(i), true)) => Some((false, i)),
            _ => None,
        }
        .filter(|(cols, i)| *i < if *cols { t.cols } else { t.rows });
        set_plus_arm(plus.map(|(cols, i)| (id, cols, i)));
        let menu = tab_menu().filter(|m| m.table == id);
        let col_hot = match hot {
            Some(TableSpot::ColTab(i) | TableSpot::ColMenu(i)) => Some(i),
            _ => menu.filter(|m| m.cols).map(|m| m.index),
        };
        let row_hot = match hot {
            Some(TableSpot::RowTab(i) | TableSpot::RowMenu(i)) => Some(i),
            _ => menu.filter(|m| !m.cols).map(|m| m.index),
        };
        // The column (row) a tab the pointer is on belongs to, in a faint wash of the accent: what a
        // click there would choose.
        let wash = |a: Point, b: Point| {
            let q = vec![to(a), to(Point::new(b.x, a.y)), to(b), to(Point::new(a.x, b.y))];
            painter.add(egui::Shape::convex_polygon(q, accent.gamma_multiply(0.07), Stroke::NONE));
        };
        if let Some(c) = col_hot.filter(|c| *c < t.cols && !col_on(*c)) {
            wash(Point::new(t.col_x(c), 0.0), Point::new(t.col_x(c + 1), t.h));
        }
        if let Some(r) = row_hot.filter(|r| *r < t.rows && !row_on(*r)) {
            wash(Point::new(0.0, t.row_y(r)), Point::new(t.w, t.row_y(r + 1)));
        }
        // The rails and the chip where they meet, each on its soft shadow.
        let (cols_a, cols_b) = (Point::new(0.0, col_y0), Point::new(t.w, col_y1));
        let (rows_a, rows_b) = (Point::new(row_x0, 0.0), Point::new(row_x1, t.h));
        let (corner_a, corner_b) = (Point::new(row_x0, col_y0), Point::new(row_x1, col_y1));
        for (a, b) in [(cols_a, cols_b), (rows_a, rows_b), (corner_a, corner_b)] {
            shade(a, b, ROUND, under, 5.0, 1.0);
        }
        for (a, b) in [(cols_a, cols_b), (rows_a, rows_b), (corner_a, corner_b)] {
            chip(a, b, ROUND, rail, edge);
        }
        // The pills: each run of chosen tabs, and the tab under the pointer (or whose menu is
        // open) lifted in white when it isn't chosen.
        let pill_r = TAB_H / 2.0 - PILL_IN;
        let runs = |n: usize, on: &dyn Fn(usize) -> bool| -> Vec<(usize, usize)> {
            let mut out: Vec<(usize, usize)> = vec![];
            for i in (0..n).filter(|i| on(*i)) {
                match out.last_mut() {
                    Some(r) if r.1 + 1 == i => r.1 = i,
                    _ => out.push((i, i)),
                }
            }
            out
        };
        let pill_fill = |whole: bool, over: bool| match (whole, over) {
            (true, false) => accent,
            (true, true) => mix(accent, Color32::BLACK, 0.10),
            (false, false) => tint,
            (false, true) => mix(tint, accent, 0.10),
        };
        for (c0, c1) in runs(t.cols, &col_on) {
            let over = col_hot.is_some_and(|i| (c0..=c1).contains(&i));
            let (a, b) = (Point::new(t.col_x(c0) + px(1.0), col_y0 + px(PILL_IN)), Point::new(t.col_x(c1 + 1) - px(1.0), col_y1 - px(PILL_IN)));
            if whole_cols {
                shade(a, b, pill_r, Color32::from_black_alpha(40), 3.0, 0.5);
            }
            chip(a, b, pill_r, pill_fill(whole_cols, over), Color32::TRANSPARENT);
        }
        for (r0, r1) in runs(t.rows, &row_on) {
            let over = row_hot.is_some_and(|i| (r0..=r1).contains(&i));
            let (a, b) = (Point::new(row_x0 + px(PILL_IN), t.row_y(r0) + px(1.0)), Point::new(row_x1 - px(PILL_IN), t.row_y(r1 + 1) - px(1.0)));
            if whole_rows {
                shade(a, b, pill_r, Color32::from_black_alpha(40), 3.0, 0.5);
            }
            chip(a, b, pill_r, pill_fill(whole_rows, over), Color32::TRANSPARENT);
        }
        if let Some(c) = col_hot.filter(|c| *c < t.cols && !col_on(*c)) {
            let (a, b) = (Point::new(t.col_x(c) + px(1.0), col_y0 + px(PILL_IN)), Point::new(t.col_x(c + 1) - px(1.0), col_y1 - px(PILL_IN)));
            shade(a, b, pill_r, Color32::from_black_alpha(46), 3.0, 0.5);
            chip(a, b, pill_r, Color32::WHITE, Color32::from_black_alpha(14));
        }
        if let Some(r) = row_hot.filter(|r| *r < t.rows && !row_on(*r)) {
            let (a, b) = (Point::new(row_x0 + px(PILL_IN), t.row_y(r) + px(1.0)), Point::new(row_x1 - px(PILL_IN), t.row_y(r + 1) - px(1.0)));
            shade(a, b, pill_r, Color32::from_black_alpha(46), 3.0, 0.5);
            chip(a, b, pill_r, Color32::WHITE, Color32::from_black_alpha(14));
        }
        // Short separators between the tabs, none beside a pill.
        let col_pill = |c: usize| col_on(c) || col_hot == Some(c);
        let row_pill = |r: usize| row_on(r) || row_hot == Some(r);
        let tin = px(TICK_IN);
        for c in 1..t.cols {
            if !col_pill(c - 1) && !col_pill(c) {
                hair(Point::new(t.col_x(c), col_y0 + tin), Point::new(t.col_x(c), col_y1 - tin), tick);
            }
        }
        for r in 1..t.rows {
            if !row_pill(r - 1) && !row_pill(r) && (t.row_y(r + 1) - t.row_y(r)) * k >= 2.0 * TICK_IN {
                hair(Point::new(row_x0 + tin, t.row_y(r)), Point::new(row_x1 - tin, t.row_y(r)), tick);
            }
        }
        // A tab's arrow: a small chevron, on a soft disc under the pointer, on a disc of its own
        // (the accent, or white on an accent pill) while its menu is open.
        let arrow = |c: Point, over: bool, open: bool, on_accent: bool, ink: Color32| {
            let mut p = to(c);
            if upright {
                p = p.round_to_pixels(ppp);
            }
            let r = ARROW_R as f32 - 0.5;
            let (disc, chev) = match (open, on_accent) {
                (true, true) => (Some(Color32::WHITE), accent),
                (true, false) => (Some(accent), Color32::WHITE),
                (false, true) => (over.then(|| Color32::from_white_alpha(70)), ink),
                (false, false) => (over.then(|| Color32::from_black_alpha(20)), ink),
            };
            if let Some(d) = disc {
                painter.circle_filled(p, r, d);
            }
            crate::theme::chevron(painter, p + Vec2::new(0.0, 0.5), 5.5, crate::theme::Dir::Down, chev);
        };
        // The letters and numbers: grey, in the accent on a tinted pill, white on an accent one.
        let ink_of = |on: bool, whole: bool| if on && whole { Color32::WHITE } else if on { accent } else { ink };
        for c in 0..t.cols {
            let (a, b) = (t.col_x(c), t.col_x(c + 1));
            let (on, shows_arrow) = (col_on(c), col_hot == Some(c));
            let open = menu.is_some_and(|m| m.cols && m.index == c);
            let text = ink_of(on, whole_cols);
            let w = (b - a) * k;
            let narrow = w < 2.0 * (ARROW_IN + ARROW_R) + 16.0;
            let lx = if shows_arrow && narrow { (a + b - px(ARROW_IN + ARROW_R)) / 2.0 } else { (a + b) / 2.0 };
            let room = if shows_arrow && narrow { w - ARROW_IN - ARROW_R } else { w };
            label(Point::new(lx, mid_y), &crate::formulas::col_name(c), text, on, room);
            if shows_arrow {
                arrow(Point::new(b - px(ARROW_IN), mid_y), hot == Some(TableSpot::ColMenu(c)), open, on && whole_cols, text);
            }
        }
        let rail_w = row_tab_w(t.rows);
        for r in 0..t.rows {
            let (a, b) = (t.row_y(r), t.row_y(r + 1));
            let (on, shows_arrow) = (row_on(r), row_hot == Some(r));
            let open = menu.is_some_and(|m| !m.cols && m.index == r);
            let text = ink_of(on, whole_rows);
            let lx = if shows_arrow { (row_x0 + row_x1 - px(ARROW_IN + ARROW_R)) / 2.0 } else { mid_x };
            if (b - a) * k >= 11.0 {
                label(Point::new(lx, (a + b) / 2.0), &(r + 1).to_string(), text, on, if shows_arrow { rail_w - ARROW_IN - ARROW_R } else { rail_w });
            }
            if shows_arrow {
                arrow(Point::new(row_x1 - px(ARROW_IN), (a + b) / 2.0), hot == Some(TableSpot::RowMenu(r)), open, on && whole_rows, text);
            }
        }
        // The round handle: the whole table — white with a fine ring, the accent with a white
        // dot under the pointer or while it moves the table.
        let mut knob = to(Point::new(mid_x, mid_y));
        if upright {
            knob = knob.round_to_pixels(ppp);
        }
        let knob_hot = hot == Some(TableSpot::Corner) || matches!(&self.drag, Drag::MoveSel { orig, .. } if orig.len() == 1 && orig[0].0 == id && range.is_none());
        let kr = KNOB_R + if knob_hot { 1.0 } else { 0.0 };
        painter.add(egui::epaint::RectShape::filled(egui::Rect::from_center_size(knob + Vec2::new(0.0, 0.8), Vec2::splat(kr * 2.0)), egui::CornerRadius::same(kr.round() as u8), Color32::from_black_alpha(if pal.dark { 120 } else { 70 })).with_blur_width(2.5));
        if knob_hot {
            painter.circle_filled(knob, kr, accent);
            painter.circle_filled(knob, 1.6, Color32::WHITE);
        } else {
            painter.circle_filled(knob, kr, Color32::WHITE);
            painter.circle_stroke(knob, kr - 0.5 / ppp, Stroke::new(1.0 / ppp, ring));
        }
        // «=» under the row rail, «||» after the column rail: white buttons on a soft shadow
        // with two short rounded bars, the accent under the pointer or while dragged.
        let grow = |c: Point, across: bool, on: bool| {
            let mut p = to(c);
            if upright {
                p = p.round_to_pixels(ppp);
            }
            let r = GROW_R as f32 - if on { 0.0 } else { 1.0 };
            painter.add(egui::epaint::RectShape::filled(egui::Rect::from_center_size(p + Vec2::new(0.0, 1.0), Vec2::splat(r * 2.0)), egui::CornerRadius::same(r.round() as u8), Color32::from_black_alpha(if pal.dark { 110 } else { 60 })).with_blur_width(4.0));
            painter.circle_filled(p, r, if on { accent } else { Color32::WHITE });
            if !on {
                painter.circle_stroke(p, r - 0.5 / ppp, Stroke::new(1.0 / ppp, ring));
            }
            for d in [-1.6f32, 1.6] {
                let bar = if across { egui::Rect::from_center_size(p + Vec2::new(0.0, d), Vec2::new(7.0, 1.4)) } else { egui::Rect::from_center_size(p + Vec2::new(d, 0.0), Vec2::new(1.4, 7.0)) };
                painter.rect_filled(bar, 0.7, if on { Color32::WHITE } else { ink });
            }
        };
        let growing = |cols: bool| matches!(&self.drag, Drag::TableGrow { table, cols: c, .. } if *table == id && *c == cols);
        grow(Point::new(mid_x, t.h + px(GROW_OUT)), true, hot == Some(TableSpot::GrowRows) || growing(false));
        grow(Point::new(t.w + px(GROW_OUT), mid_y), false, hot == Some(TableSpot::GrowCols) || growing(true));
        // The line being dragged or under the pointer: a grip on its rail and the line through
        // the table, but not across merged cells (there's no line there); between two pixels
        // when upright.
        let line = match &self.drag {
            Drag::TableLine { table, cols, index, .. } if *table == id => Some((*cols, *index)),
            _ => hot.and_then(|s| match s {
                TableSpot::ColLine(c) | TableSpot::InsertCol(c) => Some((true, c)),
                TableSpot::RowLine(r) | TableSpot::InsertRow(r) => Some((false, r)),
                _ => None,
            }),
        };
        if let Some((cols, i)) = line {
            let s = Stroke::new(2.0, accent);
            if cols {
                let x = snap_x(t.col_x(i + 1));
                painter.line_segment([to(Point::new(x, col_y1)), to(Point::new(x, 0.0))], s);
                for r in 0..t.rows {
                    if i + 1 >= t.cols || t.anchor(r, i) != t.anchor(r, i + 1) {
                        painter.line_segment([to(Point::new(x, t.row_y(r))), to(Point::new(x, t.row_y(r + 1)))], s);
                    }
                }
                let (a, b) = (Point::new(x - px(2.5), col_y0 + px(3.0)), Point::new(x + px(2.5), col_y1 - px(3.0)));
                shade(a, b, 2.5, Color32::from_black_alpha(50), 2.0, 0.5);
                chip(a, b, 2.5, accent, Color32::TRANSPARENT);
            } else {
                let y = snap_y(t.row_y(i + 1));
                painter.line_segment([to(Point::new(row_x1, y)), to(Point::new(0.0, y))], s);
                for c in 0..t.cols {
                    if i + 1 >= t.rows || t.anchor(i, c) != t.anchor(i + 1, c) {
                        painter.line_segment([to(Point::new(t.col_x(c), y)), to(Point::new(t.col_x(c + 1), y))], s);
                    }
                }
                let (a, b) = (Point::new(row_x0 + px(3.0), y - px(2.5)), Point::new(row_x1 - px(3.0), y + px(2.5)));
                shade(a, b, 2.5, Color32::from_black_alpha(50), 2.0, 0.5);
                chip(a, b, 2.5, accent, Color32::TRANSPARENT);
            }
        }
        // The «+»: an accent disc with a white ring just outside the rail, by the line under the
        // pointer; a click inserts a column (row) after it. A touch larger and deeper under the
        // pointer.
        if let Some((cols, i)) = plus {
            let at = if cols { Point::new(snap_x(t.col_x(i + 1)), -px(GAP + TAB_H + PLUS_OUT)) } else { Point::new(-px(GAP + row_tab_w(t.rows) + PLUS_OUT), snap_y(t.row_y(i + 1))) };
            let mut p = to(at);
            if upright {
                p = p.round_to_pixels(ppp);
            }
            let on = matches!(hot, Some(TableSpot::InsertCol(_) | TableSpot::InsertRow(_)));
            let r = PLUS_R as f32 + if on { 1.0 } else { 0.0 };
            painter.add(egui::epaint::RectShape::filled(egui::Rect::from_center_size(p + Vec2::new(0.0, 1.0), Vec2::splat(r * 2.0)), egui::CornerRadius::same(r.round() as u8), Color32::from_black_alpha(if pal.dark { 120 } else { 70 })).with_blur_width(4.0));
            painter.circle_filled(p, r + 1.25, Color32::WHITE);
            painter.circle_filled(p, r, if on { mix(accent, Color32::BLACK, 0.12) } else { accent });
            for size in [Vec2::new(7.0, 1.6), Vec2::new(1.6, 7.0)] {
                painter.rect_filled(egui::Rect::from_center_size(p, size), 0.8, Color32::WHITE);
            }
        }
    }

    /// The chosen cells on the Lienzo: the accent's light tint over them, a crisp ring with a soft
    /// glow round them and, while the table answers the pointer, a handle at their first and last
    /// corners (bigger under the pointer or while dragged, with the cells' name in a pill beside
    /// it).
    pub(crate) fn paint_cell_ring(&self, painter: &egui::Painter, view: egui::Rect) {
        let Some((id, a, b, c, d)) = self.cell_range() else { return };
        let Some((t, xf, page)) = self.table_of(id) else { return };
        let Some(tab) = self.tab() else { return };
        if !tab.sel.contains(&id) {
            return;
        }
        let m = crate::canvas::xf_to_screen(tab, view, page) * xf;
        let co = m.as_coeffs();
        let upright = co[1].abs() < 1e-9 && co[2].abs() < 1e-9 && co[0] > 0.0 && co[3] > 0.0;
        let ppp = painter.pixels_per_point();
        let accent = self.pal.accent;
        let r = kurbo::Rect::new(t.col_x(b), t.row_y(a), t.col_x(d + 1), t.row_y(c + 1));
        let q = [Point::new(r.x0, r.y0), Point::new(r.x1, r.y0), Point::new(r.x1, r.y1), Point::new(r.x0, r.y1)].map(|p| {
            let s = m * p;
            Pos2::new(s.x as f32, s.y as f32)
        });
        let (first, last) = if upright {
            // On whole pixels: the ring two pixels across the cells' edge.
            let rect = egui::Rect::from_two_pos(q[0], q[2]).round_to_pixels(ppp);
            painter.rect_filled(rect, 0.0, accent.gamma_multiply(0.10));
            painter.add(egui::epaint::RectShape::stroke(rect, 3, Stroke::new(2.5, accent.gamma_multiply(0.40)), egui::StrokeKind::Outside).with_blur_width(6.0));
            painter.add(egui::epaint::RectShape::stroke(rect, 0, Stroke::new(2.0, accent), egui::StrokeKind::Middle));
            (rect.min, rect.max)
        } else {
            // Turned or slanted: the ring along its sides, its glow in fading rings outside it.
            painter.add(egui::Shape::convex_polygon(q.to_vec(), accent.gamma_multiply(0.10), Stroke::NONE));
            let centre = q.iter().fold(Vec2::ZERO, |s, p| s + p.to_vec2()) / 4.0;
            for (o, alpha) in [(2.0f32, 0.22f32), (3.5, 0.12), (5.0, 0.05)] {
                let out: Vec<Pos2> = q.iter().map(|p| *p + (p.to_vec2() - centre).normalized() * o * std::f32::consts::SQRT_2).collect();
                painter.add(egui::Shape::closed_line(out, Stroke::new(1.5, accent.gamma_multiply(alpha))));
            }
            painter.add(egui::Shape::closed_line(q.to_vec(), Stroke::new(2.0, accent)));
            (q[0], q[2])
        };
        // The handles, only while the table answers (chosen, with Selección or Celdas).
        if !self.chosen_table().is_some_and(|x| x.0 == id) {
            return;
        }
        let hover = painter.ctx().input(|i| i.pointer.hover_pos());
        let hot = if matches!(self.drag, Drag::None) { hover.and_then(|h| self.table_spot(h)).filter(|s| s.0 == id).map(|s| s.1) } else { None };
        let dragging = matches!(self.drag, Drag::CellRange { table, .. } if table == id);
        // While one is dragged, the one the pointer's corner is at (the first, else the last).
        let first_moving = dragging && (a, b) != (c, d) && self.table_cell_end == Some((a, b));
        for (p, on) in [(first, hot == Some(TableSpot::RangeStart) || first_moving), (last, hot == Some(TableSpot::RangeEnd) || (dragging && !first_moving))] {
            let hr = (HANDLE_R + if on { 1.0 } else { 0.0 }) as f32;
            painter.add(egui::epaint::RectShape::filled(egui::Rect::from_center_size(p + Vec2::new(0.0, 0.8), Vec2::splat(hr * 2.0)), egui::CornerRadius::same(hr.round() as u8), Color32::from_black_alpha(70)).with_blur_width(3.0));
            painter.circle_filled(p, hr, Color32::WHITE);
            painter.circle_stroke(p, hr - 0.75, Stroke::new(1.5, accent));
            if on {
                painter.circle_filled(p, 1.8, accent);
            }
        }
        // While a handle is dragged: the cells' name («B3:C4», one cell «B3») in a small dark pill
        // down and to the right of the last corner, kept inside the Lienzo.
        if dragging {
            let name = |r: usize, k: usize| format!("{}{}", crate::formulas::col_name(k), r + 1);
            let text = if (a, b) == (c, d) { name(a, b) } else { format!("{}:{}", name(a, b), name(c, d)) };
            let g = painter.layout_no_wrap(text, crate::theme::semibold(10.5), Color32::WHITE);
            let size = g.size() + Vec2::new(14.0, 8.0);
            let at = last + Vec2::new(12.0, 12.0);
            let at = Pos2::new(at.x.min(view.right() - size.x - 4.0).max(view.left() + 4.0), at.y.min(view.bottom() - size.y - 4.0).max(view.top() + 4.0));
            let pill = egui::Rect::from_min_size(at, size);
            painter.add(egui::epaint::RectShape::filled(pill.translate(Vec2::new(0.0, 1.0)), egui::CornerRadius::same(7), Color32::from_black_alpha(60)).with_blur_width(5.0));
            painter.rect_filled(pill, 7.0, Color32::from_black_alpha(200));
            painter.galley(pill.min + Vec2::new(7.0, 4.0), g, Color32::WHITE);
        }
    }

    /// A tab's menu, while it's open (under its arrow): insert columns (rows) before and after,
    /// delete them, sort the table by the column and fit them to what they hold — what can't act
    /// now is dimmed.
    pub(crate) fn table_tab_menu(&mut self, ctx: &egui::Context) {
        if self.frame_no == 75 && std::env::var("YADESIGN_TEST").as_deref() == Ok("tablemode") {
            self.test_table_extras(ctx);
        }
        let Some(m) = tab_menu() else { return };
        // It goes with its table, or when the table isn't chosen any more.
        let Some(t) = self.table_of(m.table).map(|x| x.0.clone()).filter(|_| self.chosen_table().is_some_and(|c| c.0 == m.table)) else {
            set_tab_menu(None);
            return;
        };
        let id = m.table;
        let count = if m.cols { t.cols } else { t.rows };
        if m.index >= count {
            set_tab_menu(None);
            return;
        }
        let (from, to) = (m.from.min(count - 1), m.to.min(count - 1));
        let n = to - from + 1;
        let mut open = true;
        let mut act: Option<u8> = None;
        egui::Popup::new(egui::Id::unique("table-tab-menu"), ctx.clone(), m.at, egui::LayerId::background())
            .kind(egui::PopupKind::Menu)
            .layout(egui::Layout::top_down_justified(egui::Align::Min))
            .style(egui::containers::menu::menu_style)
            .gap(4.0)
            .open_bool(&mut open)
            .show(|ui| {
                ui.set_min_width(200.0);
                let plural = if n > 1 { "s" } else { "" };
                if m.cols {
                    if ui.button(format!("Insertar columna{plural} antes")).clicked() {
                        act = Some(0);
                    }
                    if ui.button(format!("Insertar columna{plural} después")).clicked() {
                        act = Some(1);
                    }
                    if ui.add_enabled(n < t.cols, egui::Button::new(format!("Eliminar columna{plural}"))).clicked() {
                        act = Some(2);
                    }
                    ui.separator();
                    let sortable = t.can_sort();
                    if ui.add_enabled(sortable, egui::Button::new("Ordenar de forma ascendente")).clicked() {
                        act = Some(3);
                    }
                    if ui.add_enabled(sortable, egui::Button::new("Ordenar de forma descendente")).clicked() {
                        act = Some(4);
                    }
                    ui.separator();
                    if ui.button("Ajustar ancho al contenido").clicked() {
                        act = Some(5);
                    }
                } else {
                    if ui.button(format!("Insertar fila{plural} encima")).clicked() {
                        act = Some(0);
                    }
                    if ui.button(format!("Insertar fila{plural} debajo")).clicked() {
                        act = Some(1);
                    }
                    if ui.add_enabled(n < t.rows, egui::Button::new(format!("Eliminar fila{plural}"))).clicked() {
                        act = Some(2);
                    }
                    ui.separator();
                    if ui.button("Ajustar altura al contenido").clicked() {
                        act = Some(5);
                    }
                }
            });
        if act.is_some() || !open {
            set_tab_menu(None);
        }
        let Some(a) = act else { return };
        let (rows, cols) = (t.rows, t.cols);
        match (a, m.cols) {
            (0 | 1, true) => {
                let at = if a == 0 { from } else { to + 1 };
                self.table_edit(id, if n > 1 { "Insertar columnas" } else { "Insertar columna" }, |tb| {
                    let (w0, h0) = (tb.w, tb.h);
                    for _ in 0..n {
                        tb.insert_col(at);
                    }
                    tb.keep_box(w0, h0);
                });
                self.table_cell = Some((id, 0, at));
                self.table_cell_end = Some((rows - 1, at + n - 1));
            }
            (0 | 1, false) => {
                let at = if a == 0 { from } else { to + 1 };
                self.table_edit(id, if n > 1 { "Insertar filas" } else { "Insertar fila" }, |tb| {
                    let (w0, h0) = (tb.w, tb.h);
                    for _ in 0..n {
                        tb.insert_row(at);
                    }
                    tb.keep_box(w0, h0);
                });
                self.table_cell = Some((id, at, 0));
                self.table_cell_end = Some((at + n - 1, cols - 1));
            }
            (2, along_cols) => {
                self.table_edit(id, if along_cols { "Eliminar columnas" } else { "Eliminar filas" }, |tb| {
                    for _ in 0..n {
                        if along_cols {
                            tb.delete_col(from);
                        } else {
                            tb.delete_row(from);
                        }
                    }
                });
                self.table_cell = None;
                self.table_cell_end = None;
            }
            (3 | 4, _) => {
                let col = m.index;
                self.table_edit(id, "Ordenar", |tb| {
                    tb.sort_rows(col, a == 3);
                });
            }
            (_, along_cols) => {
                if along_cols {
                    let best = self.optimal_widths(&t);
                    let mut ws = t.col_widths();
                    for i in from..=to {
                        ws[i] = best[i];
                    }
                    self.table_edit(id, "Ajustar ancho al contenido", |tb| tb.set_col_widths(&ws));
                } else {
                    let best = self.optimal_heights(&t);
                    let mut hs = t.row_heights();
                    for i in from..=to {
                        hs[i] = best[i];
                    }
                    self.table_edit(id, "Ajustar altura al contenido", |tb| tb.set_row_heights(&hs));
                }
            }
        }
    }

    /// For captures (src/pulidotest.rs): the Lienzo at zoom `z` round the chosen table's
    /// top-left corner.
    pub(crate) fn table_zoom_for_test(&mut self, z: f64) {
        let Some((_, xf, page, _)) = self.chosen_table() else { return };
        let rect = self.canvas_rect;
        let at = self.tab().map(|tab| crate::canvas::page_to_screen(tab, rect, page, xf * Point::ZERO));
        if let (Some(at), Some(tab)) = (at, self.tab_mut()) {
            crate::canvas::zoom_at(tab, rect, at, z);
        }
    }

    /// For captures: the second column's menu open.
    pub(crate) fn table_menu_for_test(&mut self) {
        let Some((id, ..)) = self.chosen_table() else { return };
        let (from, to) = self.tab_run(id, true, 1);
        if let Some(at) = self.tab_arrow_rect(id, true, 1) {
            set_tab_menu(Some(TabMenu { table: id, cols: true, index: 1, from, to, at }));
        }
    }

    /// For captures and checks: whether a tab's menu is open.
    pub(crate) fn table_menu_open_for_test(&self) -> bool {
        tab_menu().is_some()
    }

    /// For captures: where a marker of the chosen table is on the screen — «sobrecol» column C's
    /// tab, «sobrefila» row 4's, «sobreesquina» the corner handle, «sobrefilas» and
    /// «sobrecolumnas» the handles that add rows and columns, «sobretirador» the chosen cells'
    /// handle, «sobrelinea» the line after column B, «sobremas» and «sobremasfila» the line after
    /// column B (row 3) and then, once it shows it, the «+» by it.
    pub(crate) fn table_marker_for_test(&self, which: &str) -> Option<Pos2> {
        let (id, xf, page, k) = self.chosen_table()?;
        let (full, _, _) = self.table_of(id)?;
        let t = full.shown();
        let px = |v: f64| v / k;
        // The rails' middle lines.
        let (mid_x, mid_y) = (-px(GAP + row_tab_w(t.rows) / 2.0), -px(GAP + TAB_H / 2.0));
        let mid_col = |c: usize| (t.col_x(c) + t.col_x(c + 1)) / 2.0;
        let mid_row = |r: usize| (t.row_y(r) + t.row_y(r + 1)) / 2.0;
        let p = match which {
            "sobrecol" => Point::new(mid_col(2.min(t.cols - 1)) - px(8.0), mid_y),
            "sobrefila" => Point::new(mid_x - px(4.0), mid_row(3.min(t.rows - 1))),
            "sobreesquina" => Point::new(mid_x, mid_y),
            "sobrefilas" => Point::new(mid_x, t.h + px(GROW_OUT)),
            "sobrecolumnas" => Point::new(t.w + px(GROW_OUT), mid_y),
            "sobretirador" => {
                let (_, _, _, r1, c1) = self.cell_range().filter(|x| x.0 == id)?;
                Point::new(t.col_x(c1 + 1), t.row_y(r1 + 1))
            }
            "sobrelinea" => Point::new(t.col_x(2), mid_y),
            "sobremas" => match plus_arm().filter(|a| a.0 == id && a.1) {
                Some((_, _, i)) => Point::new(t.col_x(i + 1), -px(GAP + TAB_H + PLUS_OUT)),
                None => Point::new(t.col_x(2), mid_y),
            },
            "sobremasfila" => match plus_arm().filter(|a| a.0 == id && !a.1) {
                Some((_, _, i)) => Point::new(-px(GAP + row_tab_w(t.rows) + PLUS_OUT), t.row_y(i + 1)),
                None => Point::new(mid_x, t.row_y(3.min(t.rows - 1))),
            },
            // «col:2» column C's tab, «row:1» row 2's, «line:1» the line after column B,
            // «linerow:2» the one after row 3, «menu:1» column B's arrow, «cell:5:3» a cell's
            // middle (and «plus» the «+» now shown).
            other => {
                let mut it = other.split(':');
                let name = it.next().unwrap_or("");
                let n: Vec<usize> = it.filter_map(|v| v.parse().ok()).collect();
                let at = |i: usize| n.get(i).copied();
                match name {
                    "col" => Point::new(mid_col(at(0)?.min(t.cols - 1)) - px(8.0), mid_y),
                    "row" => Point::new(mid_x - px(4.0), mid_row(at(0)?.min(t.rows - 1))),
                    "line" => Point::new(t.col_x(at(0)? + 1), mid_y),
                    "linerow" => Point::new(mid_x, t.row_y(at(0)? + 1)),
                    "menu" => Point::new(t.col_x(at(0)? + 1) - px(ARROW_IN), mid_y),
                    "cell" => Point::new(mid_col(at(1)?.min(t.cols - 1)), mid_row(at(0)?.min(t.rows - 1))),
                    "plus" => match plus_arm().filter(|a| a.0 == id)? {
                        (_, true, i) => Point::new(t.col_x(i + 1), -px(GAP + TAB_H + PLUS_OUT)),
                        (_, false, i) => Point::new(-px(GAP + row_tab_w(t.rows) + PLUS_OUT), t.row_y(i + 1)),
                    },
                    _ => return None,
                }
            }
        };
        let tab = self.tab()?;
        Some(crate::canvas::page_to_screen(tab, self.canvas_rect, page, xf * p))
    }

    /// YADESIGN_TEST=tablemode with YADESIGN_TABLE: a section in view («props», «estilo»,
    /// «pos»), a column's menu open («menu») and the Lienzo zoomed («zoom2.4»), once the palette
    /// is drawn.
    fn test_table_extras(&mut self, ctx: &egui::Context) {
        let opts = std::env::var("YADESIGN_TABLE").unwrap_or_default();
        let has = |k: &str| opts.split(',').any(|o| o.trim() == k);
        for (k, title) in [("props", "Propiedades de celda"), ("estilo", "Estilo"), ("pos", "Posición y tamaño")] {
            if has(k) {
                ctx.data_mut(|d| d.insert_temp(egui::Id::unique("section-reveal"), title.to_string()));
            }
        }
        // «zoom2.4»: that zoom, round the table's top-left corner.
        if let Some(z) = opts.split(',').find_map(|o| o.trim().strip_prefix("zoom").and_then(|v| v.parse::<f64>().ok())) {
            if let Some((_, xf, page, _)) = self.chosen_table() {
                let rect = self.canvas_rect;
                let at = self.tab().map(|tab| crate::canvas::page_to_screen(tab, rect, page, xf * Point::ZERO));
                if let (Some(at), Some(tab)) = (at, self.tab_mut()) {
                    crate::canvas::zoom_at(tab, rect, at, z);
                }
            }
        }
        if has("menu") {
            if let Some((id, ..)) = self.chosen_table() {
                let i = 1;
                let (from, to) = self.tab_run(id, true, i);
                if let Some(at) = self.tab_arrow_rect(id, true, i) {
                    set_tab_menu(Some(TabMenu { table: id, cols: true, index: i, from, to, at }));
                }
            }
        }
    }
}
