//! Gantt charts that are easy to change (asked for on 2026-12-19: «El diagrama de Gantt no se
//! está pudiendo editar»). In the options, the «Tareas» card: the tasks as a table (name, the day
//! each starts and how many days it lasts, with steppers), the chosen one's progress, end,
//! milestone, automatic start and what it waits for, and buttons to add tasks, milestones and
//! phases, move them up and down, into and out of a phase, and remove them; and the
//! «Calendario» card: dates, the grid's scale (days, weeks, months), widths, today's line and
//! weekends. On the Lienzo a bar dragged moves its task (a phase's, all of its tasks), its ends
//! dragged change when it starts or ends, and a task's name dragged up or down puts it elsewhere
//! in the list or into another phase — each drag one step to undo.

use super::diag_mut;
use crate::app::App;
use crate::graph::{self, Diagram, DiagramKind, GanttScale};
use crate::theme::Tip;
use crate::tools::{Drag, Tool};
use eframe::egui::{self, Color32, Pos2, RichText, Stroke, Vec2};
use kurbo::{Point, Rect};

/// Which part of a bar is dragged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarPart {
    /// The whole bar: its task (a phase's: all its tasks) starts sooner or later.
    Move,
    /// Its start: it starts sooner or later and still ends on the same day.
    Start,
    /// Its end: it lasts more or fewer days.
    End,
}

/// A bar being dragged on the Lienzo: which part; every task it moves, with its first day when
/// the drag began; the dragged one's first day and days then.
#[derive(Clone, Debug, PartialEq)]
pub struct GanttDrag {
    pub part: BarPart,
    pub tasks: Vec<(u32, f64)>,
    pub start: f64,
    pub days: f64,
}

/// Where a task's name dragged up or down goes: before or after another row (as its sibling),
/// or into it (as its last task).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowDrop {
    Before(u32),
    After(u32),
    Into(u32),
}

/// What a button of the «Tareas» card does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TaskOp {
    Task,
    Milestone,
    Phase,
    Up,
    Down,
    In,
    Out,
    Remove,
}

impl TaskOp {
    fn step(self) -> &'static str {
        match self {
            TaskOp::Task => "Añadir tarea",
            TaskOp::Milestone => "Añadir hito",
            TaskOp::Phase => "Añadir fase",
            TaskOp::Up => "Subir tarea",
            TaskOp::Down => "Bajar tarea",
            TaskOp::In => "Meter en la fase",
            TaskOp::Out => "Sacar de la fase",
            TaskOp::Remove => "Quitar tarea",
        }
    }
}

/// A change typed in a row of the table.
enum Cell {
    Name(String),
    Start(f64),
    Days(f64),
}

const MONTHS3: [&str; 12] = ["ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sep", "oct", "nov", "dic"];

/// Every node in the order the rows show them, with how deep each is.
pub fn tree_order(d: &Diagram) -> Vec<(u32, u32)> {
    fn walk(d: &Diagram, id: u32, depth: u32, out: &mut Vec<(u32, u32)>) {
        if out.len() > d.nodes.len() || out.iter().any(|(i, _)| *i == id) {
            return;
        }
        out.push((id, depth));
        for k in d.kids(id) {
            walk(d, k, depth + 1, out);
        }
    }
    let mut out = vec![];
    for r in d.roots() {
        walk(d, r, 0, &mut out);
    }
    out
}

/// The tasks under a node (itself when it has none).
fn leaves(d: &Diagram, id: u32) -> Vec<u32> {
    let kids = d.kids(id);
    if kids.is_empty() {
        return vec![id];
    }
    kids.into_iter().flat_map(|k| leaves(d, k)).collect()
}

/// A day of the project as the table shows it: its date («12 dic», with the year when it's
/// most of a year after the first day) or, without dates, its number («día 5»).
pub fn day_text(first: Option<i64>, v: f64) -> String {
    let i = v.round() as i64;
    match first {
        Some(f) => {
            let (y, m, dd) = graph::civil_from_days(f + i);
            if i < 300 {
                format!("{dd} {}", MONTHS3[(m - 1) as usize])
            } else {
                format!("{dd} {} {y}", MONTHS3[(m - 1) as usize])
            }
        }
        None => format!("día {}", i + 1),
    }
}

/// A date in full: «19 dic 2026».
fn full_date(v: i64) -> String {
    let (y, m, dd) = graph::civil_from_days(v);
    format!("{dd} {} {y}", MONTHS3[(m - 1) as usize])
}

/// A number of days as written: «4 d», «2,5 d», «hito» (none).
pub fn days_text(v: f64) -> String {
    if v <= 0.0 {
        return "hito".into();
    }
    if (v - v.round()).abs() < 1e-9 {
        format!("{} d", v.round() as i64)
    } else {
        format!("{v:.1} d").replace('.', ",")
    }
}

/// A date written in any usual way (2026-12-19, 19/12/2026, 19/12, 19 dic, 19 de diciembre de
/// 2026, or the day alone) as days since 1970; what's left out is `near`'s.
pub fn parse_date(t: &str, near: i64) -> Option<i64> {
    if let Some(v) = graph::parse_day(t) {
        return Some(v);
    }
    let low = t.trim().to_lowercase();
    let words: Vec<&str> = low.split(|c: char| c.is_whitespace() || matches!(c, '/' | '-' | '.' | ',')).filter(|w| !w.is_empty() && !matches!(*w, "de" | "del")).collect();
    let (ny, nm, _) = graph::civil_from_days(near);
    let day: i64 = words.first()?.parse().ok()?;
    let month = match words.get(1) {
        Some(w) => w.parse::<i64>().ok().or_else(|| MONTHS3.iter().position(|m| w.starts_with(m)).map(|i| i as i64 + 1))?,
        None => nm,
    };
    let year = match words.get(2).and_then(|w| w.parse::<i64>().ok()) {
        Some(y) if y < 100 => 2000 + y,
        Some(y) => y,
        None => ny,
    };
    ((1..=12).contains(&month) && (1..=31).contains(&day)).then(|| graph::days_from_civil(year, month, day))
}

/// A day of the project typed in the table: a date, or without dates its number («5», «día 5»).
fn parse_project_day(first: Option<i64>, t: &str, near: f64) -> Option<f64> {
    match first {
        Some(f) => parse_date(t, f + near.round() as i64).map(|v| (v - f) as f64),
        None => {
            let s = t.trim().to_lowercase();
            let s = s.trim_start_matches("día").trim_start_matches("dia").trim();
            s.replace(',', ".").parse::<f64>().ok().map(|n| n - 1.0)
        }
    }
}

/// How many days were typed: «5», «5 d», «5 días», «2 semanas», «1 mes», «hito».
fn parse_days(t: &str) -> Option<f64> {
    let s = t.trim().to_lowercase().replace(',', ".");
    if s.starts_with("hito") {
        return Some(0.0);
    }
    let num: String = s.chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
    let v: f64 = num.parse().ok()?;
    let rest = s[num.len()..].trim();
    Some(if rest.starts_with("sem") || rest == "s" {
        v * 7.0
    } else if rest.starts_with("mes") {
        v * 30.0
    } else {
        v
    })
}

/// A day of the project in a field `w` wide, with its stepper (a day a click): its date or its
/// number, typed as either.
fn day_field(ui: &mut egui::Ui, w: f32, v: &mut f64, first: Option<i64>) -> egui::Response {
    let near = *v;
    crate::theme::fit_num(ui, w, |ui| {
        crate::theme::num_field!(ui, &mut *v, 0.0..=36500.0, ui.add(crate::units::Num::new(&mut *v).range(0.0..=36500.0).speed(0.15).custom_formatter(move |x, _| day_text(first, x)).custom_parser(move |t| parse_project_day(first, t, near))))
    })
}

/// How many days a task lasts, in a field `w` wide with its stepper.
fn days_field(ui: &mut egui::Ui, w: f32, v: &mut f64) -> egui::Response {
    crate::theme::fit_num(ui, w, |ui| crate::theme::num_field!(ui, &mut *v, 0.0..=3650.0, ui.add(crate::units::Num::new(&mut *v).range(0.0..=3650.0).speed(0.1).max_decimals(1).custom_formatter(|x, _| days_text(x)).custom_parser(parse_days))))
}

/// The part of a task's bar at `q` (diagram units): its ends stretch it (a task's, not a
/// milestone's or a phase's), the rest moves it.
fn part_at(d: &Diagram, nid: u32, bar: Rect, q: Point, zoom: f64) -> BarPart {
    let leaf = d.kids(nid).is_empty();
    let milestone = d.node(nid).is_some_and(|n| n.days == Some(0.0));
    if !leaf || milestone {
        return BarPart::Move;
    }
    let grip = (6.0 / zoom).min(bar.width() / 3.0);
    if q.x <= bar.x0 + grip {
        BarPart::Start
    } else if q.x >= bar.x1 - grip {
        BarPart::End
    } else {
        BarPart::Move
    }
}

/// Whether `op` can do anything with `sel` chosen.
fn can(d: &Diagram, op: TaskOp, sel: Option<u32>) -> bool {
    let Some(s) = sel.filter(|s| d.node(*s).is_some()) else { return matches!(op, TaskOp::Task | TaskOp::Milestone | TaskOp::Phase) };
    let parent = d.node(s).and_then(|n| n.parent);
    let sibs: Vec<u32> = match parent {
        Some(p) => d.kids(p),
        None => d.roots(),
    };
    let i = sibs.iter().position(|x| *x == s).unwrap_or(0);
    match op {
        TaskOp::Task | TaskOp::Milestone | TaskOp::Phase | TaskOp::Remove => true,
        TaskOp::Up | TaskOp::In => i > 0,
        TaskOp::Down => i + 1 < sibs.len(),
        TaskOp::Out => parent.and_then(|p| d.node(p)).and_then(|p| p.parent).is_some(),
    }
}

/// Does what a button of the «Tareas» card says with `sel` chosen; the row to choose after.
pub fn apply_op(d: &mut Diagram, op: TaskOp, sel: Option<u32>) -> Option<u32> {
    let sel = sel.filter(|s| d.node(*s).is_some());
    let root = d.roots().first().copied();
    let new_task = |d: &mut Diagram, under_or_after: u32, text: &str, days: f64| {
        let phase = !d.kids(under_or_after).is_empty() || d.node(under_or_after).is_some_and(|n| n.parent.is_none());
        let id = if phase { d.add_child(under_or_after) } else { d.add_sibling(under_or_after) };
        if let Some(n) = d.node_mut(id) {
            n.text = text.into();
            n.days = Some(days);
        }
        id
    };
    match op {
        TaskOp::Task => Some(new_task(d, sel.or(root)?, "Tarea", 3.0)),
        TaskOp::Milestone => Some(new_task(d, sel.or(root)?, "Hito", 0.0)),
        TaskOp::Phase => {
            // After the phase the chosen row is in (one under the project), with its first task.
            let root = root?;
            let mut top = sel.unwrap_or(root);
            while let Some(p) = d.node(top).and_then(|n| n.parent).filter(|p| *p != root) {
                top = p;
            }
            let phase = if top == root { d.add_child(root) } else { d.add_sibling(top) };
            if let Some(n) = d.node_mut(phase) {
                n.text = "Fase".into();
                n.days = None;
                n.start = None;
            }
            let task = d.add_child(phase);
            if let Some(n) = d.node_mut(task) {
                n.text = "Tarea".into();
                n.days = Some(3.0);
            }
            Some(phase)
        }
        TaskOp::Up | TaskOp::Down => {
            let s = sel?;
            d.move_among_siblings(s, if op == TaskOp::Up { -1 } else { 1 });
            Some(s)
        }
        TaskOp::In => {
            let s = sel?;
            let parent = d.node(s)?.parent;
            let sibs = match parent {
                Some(p) => d.kids(p),
                None => d.roots(),
            };
            let i = sibs.iter().position(|x| *x == s)?;
            let above = *sibs.get(i.checked_sub(1)?)?;
            d.reparent(s, Some(above));
            Some(s)
        }
        TaskOp::Out => {
            let s = sel?;
            let p = d.node(s)?.parent?;
            let g = d.node(p)?.parent?;
            if d.reparent(s, Some(g)) {
                // Right after the phase it was in.
                let sibs = d.kids(g);
                let (ip, is) = (sibs.iter().position(|x| *x == p)?, sibs.iter().position(|x| *x == s)?);
                for _ in (ip + 1)..is {
                    d.move_among_siblings(s, -1);
                }
            }
            Some(s)
        }
        TaskOp::Remove => {
            let s = sel?;
            let order = tree_order(d);
            let i = order.iter().position(|(x, _)| *x == s)?;
            let next = order[..i].iter().rev().map(|(x, _)| *x).find(|x| !d.is_under(*x, s));
            d.remove(s);
            next.filter(|x| d.node(*x).is_some()).or_else(|| d.roots().first().copied())
        }
    }
}

/// Puts `nid` where a drag of its name said.
pub fn apply_drop(d: &mut Diagram, nid: u32, drop: RowDrop) -> bool {
    match drop {
        RowDrop::Into(t) => d.reparent(nid, Some(t)),
        RowDrop::Before(t) | RowDrop::After(t) => {
            let Some(p) = d.node(t).and_then(|n| n.parent) else { return false };
            if !d.reparent(nid, Some(p)) {
                return false;
            }
            let sibs = d.kids(p);
            let (Some(it), Some(is)) = (sibs.iter().position(|x| *x == t), sibs.iter().position(|x| *x == nid)) else { return false };
            let want = if matches!(drop, RowDrop::Before(_)) { it } else { it + 1 };
            for _ in want..is {
                d.move_among_siblings(nid, -1);
            }
            true
        }
    }
}

impl App {
    /// Gantt's cards in the options, with a Gantt chosen: its tasks and its calendar.
    pub(crate) fn gantt_cards(&mut self, ui: &mut egui::Ui, did: u64) {
        let Some(d) = self.graph_diagram(did).filter(|d| d.kind == DiagramKind::Gantt).cloned() else { return };
        let pal = self.pal;
        crate::theme::section(ui, &pal, "Tareas", None, |ui| self.gantt_tasks_card(ui, did, &d));
        crate::theme::section(ui, &pal, "Calendario", None, |ui| self.gantt_calendar_card(ui, did, &d));
    }

    /// The «Tareas» card: the buttons, the table and the chosen task's details.
    fn gantt_tasks_card(&mut self, ui: &mut egui::Ui, did: u64, d: &Diagram) {
        let pal = self.pal;
        let order = tree_order(d);
        let span = graph::gantt_days(d);
        let first = graph::parse_day(&d.day0);
        let chosen = self.graph.sel.filter(|s| s.0 == did).map(|s| s.1).filter(|id| d.node(*id).is_some());
        // The buttons.
        let mut op = None;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            let s = ((ui.available_width() - 14.0) / 8.0).clamp(16.0, 26.0);
            for (icon, tip, o) in [
                ("plus", "Añadir una tarea (↩)", TaskOp::Task),
                ("diamond", "Añadir un hito: un día señalado, sin duración", TaskOp::Milestone),
                ("folder-plus", "Añadir una fase con su primera tarea", TaskOp::Phase),
                ("arrow-up", "Subir", TaskOp::Up),
                ("arrow-down", "Bajar", TaskOp::Down),
                ("chevron-right", "Meter en la fase de arriba", TaskOp::In),
                ("chevron-left", "Sacar de su fase", TaskOp::Out),
                ("trash-2", "Quitar", TaskOp::Remove),
            ] {
                let on = can(d, o, chosen);
                if ui.add_enabled_ui(on, |ui| crate::theme::icon_button(ui, &pal, icon, s, false, tip)).inner.clicked() {
                    op = Some(o);
                }
            }
        });
        // The table: a row a task, its name, the day it starts and its days.
        let gap = 4.0;
        let (start_w, days_w) = (64.0_f32, 50.0_f32);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            let name_w = (ui.available_width() - start_w - days_w - 2.0 * gap).max(30.0);
            for (t, w) in [("Tarea", name_w), ("Empieza", start_w), ("Dura", days_w)] {
                crate::theme::fit_label(ui, w, RichText::new(t).size(10.5).color(pal.muted));
            }
        });
        let mut edits: Vec<(u32, Cell)> = vec![];
        let mut pick: Option<u32> = None;
        // (A scroll area never grows past the room it's given: it asks for its rows' height.)
        let need = (order.len() as f32 * 28.0).min(300.0);
        egui::ScrollArea::vertical().id_salt(("gantt-tasks", did)).max_height(300.0).min_scrolled_height(need).auto_shrink([false, true]).show(ui, |ui| {
            for (id, depth) in &order {
                let Some(n) = d.node(*id) else { continue };
                let phase = !d.kids(*id).is_empty();
                let (s, e) = span.get(id).copied().unwrap_or((0.0, 3.0));
                let bg = ui.painter().add(egui::Shape::Noop);
                let row = ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    let ind = (*depth as f32 * 8.0).min(32.0);
                    if ind > 0.0 {
                        ui.add_space(ind - gap);
                    }
                    let name_w = (ui.available_width() - start_w - days_w - 2.0 * gap).max(30.0);
                    let mut text = n.text.replace('\n', " / ");
                    let font = if phase || *depth == 0 { crate::theme::semibold(12.0) } else { egui::FontId::proportional(12.0) };
                    let r = ui.add_sized([name_w, 20.0], egui::TextEdit::singleline(&mut text).font(font).hint_text("Tarea"));
                    if r.gained_focus() || r.clicked() {
                        pick = Some(*id);
                    }
                    if r.changed() {
                        edits.push((*id, Cell::Name(text.replace(" / ", "\n"))));
                    }
                    if phase {
                        crate::theme::fit_label(ui, start_w, RichText::new(day_text(first, s)).size(11.5).color(pal.muted)).tip("Las fechas de una fase salen de las de sus tareas");
                        crate::theme::fit_label(ui, days_w, RichText::new(days_text(e - s)).size(11.5).color(pal.muted));
                    } else {
                        let mut sv = s;
                        let r = day_field(ui, start_w, &mut sv, first).tip("El día en que empieza");
                        if r.gained_focus() || r.drag_started() || r.clicked() {
                            pick = Some(*id);
                        }
                        if r.changed() && (sv.round() - s).abs() > 1e-9 {
                            edits.push((*id, Cell::Start(sv.round().max(0.0))));
                        }
                        let mut dv = n.days.unwrap_or(e - s);
                        let r = days_field(ui, days_w, &mut dv).tip("Los días que dura; 0: un hito");
                        if r.gained_focus() || r.drag_started() || r.clicked() {
                            pick = Some(*id);
                        }
                        if r.changed() {
                            edits.push((*id, Cell::Days(dv.max(0.0))));
                        }
                    }
                });
                if chosen == Some(*id) {
                    ui.painter().set(bg, egui::Shape::rect_filled(row.response.rect.expand2(Vec2::new(2.0, 1.0)), 4.0, pal.sel));
                }
            }
        });
        if let Some(p) = pick {
            self.graph_choose(did, Some(p));
        }
        for (id, cell) in edits {
            let step = match cell {
                Cell::Name(_) => "Nombre de la tarea",
                Cell::Start(_) => "Inicio de la tarea",
                Cell::Days(_) => "Duración de la tarea",
            };
            self.graph_change(did, step, true, move |dg| {
                if let Some(n) = dg.node_mut(id) {
                    match cell {
                        Cell::Name(t) => n.text = t,
                        Cell::Start(v) => n.start = Some(v),
                        Cell::Days(v) => n.days = Some(v),
                    }
                }
            });
        }
        // The chosen task: what's done, its end, milestone or not, when it starts, what it
        // waits for.
        if let Some(nid) = chosen {
            ui.add_space(4.0);
            let n = d.node(nid).cloned().unwrap_or_default();
            let (s, e) = span.get(&nid).copied().unwrap_or((0.0, 3.0));
            if !d.kids(nid).is_empty() {
                ui.label(RichText::new(format!("{} – {} · {}", day_text(first, s), day_text(first, (e - 1.0).max(s)), days_text(e - s))).size(11.5).color(pal.muted)).tip("Las fechas de una fase salen de las de sus tareas");
            } else {
                let mut pct = n.done * 100.0;
                if crate::theme::pslider(ui, "Hecho", &mut pct, 0.0..=100.0, " %", 0, false).tip("Lo que ya está hecho: la parte más oscura de su barra").changed() {
                    self.graph_change(did, "Avance de la tarea", true, |dg| {
                        if let Some(m) = dg.node_mut(nid) {
                            m.done = (pct / 100.0).clamp(0.0, 1.0);
                        }
                    });
                }
                let milestone = n.days == Some(0.0);
                if !milestone {
                    let mut end = (e - 1.0).max(s).ceil();
                    let mut changed = false;
                    ui.horizontal(|ui| {
                        let lw = crate::theme::text_w(ui, "Termina", 12.0) + 4.0;
                        crate::theme::fit_label(ui, lw, RichText::new("Termina").size(12.0));
                        let w = (ui.available_width() - 4.0).clamp(60.0, 120.0);
                        changed = day_field(ui, w, &mut end, first).tip("El último día de la tarea").changed();
                    });
                    if changed {
                        let days = (end.round() - s + 1.0).max(1.0);
                        self.graph_change(did, "Duración de la tarea", true, |dg| {
                            if let Some(m) = dg.node_mut(nid) {
                                m.days = Some(days);
                            }
                        });
                    }
                }
                let (mut ms, mut auto) = (milestone, n.start.is_none());
                let (mut ms_ch, mut auto_ch) = (false, false);
                ui.horizontal_wrapped(|ui| {
                    ms_ch = crate::theme::checkbox(ui, &mut ms, "Hito").tip("Un día señalado, sin duración: un rombo").changed();
                    auto_ch = crate::theme::checkbox(ui, &mut auto, "Tras la anterior").tip("Empieza al acabar la tarea de antes o las que espera").changed();
                });
                if ms_ch {
                    self.graph_change(did, "Hito", false, |dg| {
                        if let Some(m) = dg.node_mut(nid) {
                            m.days = Some(if ms { 0.0 } else { 1.0 });
                        }
                    });
                }
                if auto_ch {
                    self.graph_change(did, "Inicio de la tarea", false, |dg| {
                        if let Some(m) = dg.node_mut(nid) {
                            m.start = if auto { None } else { Some(s) };
                        }
                    });
                }
            }
            // What it waits for: it starts when they end.
            let waits: Vec<u32> = d.links.iter().filter(|l| l.to == nid).map(|l| l.from).collect();
            let name = |id: u32| d.node(id).map(|n| n.text.replace('\n', " ")).unwrap_or_default();
            let shown = if waits.is_empty() { "Nada".to_string() } else { waits.iter().map(|w| name(*w)).collect::<Vec<_>>().join(", ") };
            let mut toggle: Option<(u32, bool)> = None;
            ui.horizontal(|ui| {
                let lw = crate::theme::text_w(ui, "Espera a", 12.0) + 4.0;
                crate::theme::fit_label(ui, lw, RichText::new("Espera a").size(12.0)).tip("Empieza cuando acaban las tareas marcadas (una flecha las une)");
                crate::theme::combo(("gantt-waits", did, nid)).width((ui.available_width() - 4.0).max(60.0)).selected_text(shown).height(320.0).show_ui(ui, |ui| {
                    for (id, depth) in &order {
                        if *id == nid || d.is_under(nid, *id) || d.is_under(*id, nid) {
                            continue;
                        }
                        let mut on = waits.contains(id);
                        ui.horizontal(|ui| {
                            ui.add_space(*depth as f32 * 8.0);
                            if crate::theme::checkbox(ui, &mut on, name(*id)).changed() {
                                toggle = Some((*id, on));
                            }
                        });
                    }
                });
            });
            if let Some((from, on)) = toggle {
                self.graph_change(did, "Tarea que espera", false, |dg| {
                    if on {
                        dg.add_link(from, nid);
                    } else {
                        dg.links.retain(|l| !(l.from == from && l.to == nid));
                    }
                });
            }
        }
        if let Some(o) = op {
            let mut next = None;
            self.graph_change(did, o.step(), false, |dg| next = apply_op(dg, o, chosen));
            self.graph_choose(did, next);
        }
    }

    /// The «Calendario» card: dates or day numbers, the first day, the grid's scale and widths,
    /// today's line and the weekends.
    fn gantt_calendar_card(&mut self, ui: &mut egui::Ui, did: u64, d: &Diagram) {
        let pal = self.pal;
        let first = graph::parse_day(&d.day0);
        let mut dated = first.is_some();
        if crate::theme::checkbox(ui, &mut dated, "Fechas del calendario").tip("Los días del proyecto como fechas;\nsin ellas van por número").changed() {
            let v = if dated { graph::today_iso() } else { String::new() };
            self.graph_change(did, "Fechas del proyecto", false, |dg| dg.day0 = v);
        }
        if let Some(f) = first {
            let mut v = f as f64;
            let (mut typed, mut today) = (false, false);
            ui.horizontal(|ui| {
                let lw = crate::theme::text_w(ui, "Primer día", 12.0) + 4.0;
                crate::theme::fit_label(ui, lw, RichText::new("Primer día").size(12.0));
                let hoy_w = 44.0;
                let fw = (ui.available_width() - hoy_w - 8.0).max(60.0);
                typed = crate::theme::fit_num(ui, fw, |ui| crate::theme::num_field!(ui, &mut v, -1.0e6..=1.0e6, ui.add(crate::units::Num::new(&mut v).range(-1.0e6..=1.0e6).speed(0.15).custom_formatter(|x, _| full_date(x.round() as i64)).custom_parser(move |t| parse_date(t, f).map(|x| x as f64)))))
                    .tip("El día en que empieza el proyecto: las tareas se mueven con él")
                    .changed();
                today = crate::theme::fit_button(ui, hoy_w, "Hoy").tip("El proyecto empieza hoy").clicked();
            });
            let set = if today { Some(graph::today_day()) } else if typed { Some(v.round() as i64) } else { None };
            if let Some(day) = set.filter(|x| *x != f) {
                let (y, m, dd) = graph::civil_from_days(day);
                let iso = format!("{y:04}-{m:02}-{dd:02}");
                self.graph_change(did, "Primer día del proyecto", typed, |dg| dg.day0 = iso);
            }
        }
        // The grid's scale: a column a day, a week or a month.
        let mut scale = d.gantt.scale;
        let opts: Vec<(GanttScale, &str)> = GanttScale::ALL.iter().map(|s| (*s, s.name())).collect();
        let mut picked = false;
        ui.horizontal(|ui| {
            let lw = crate::theme::text_w(ui, "Escala", 12.0) + 4.0;
            crate::theme::fit_label(ui, lw, RichText::new("Escala").size(12.0)).tip("Lo que muestra cada columna: un día, una semana o un mes");
            let w = (ui.available_width() - 4.0).max(90.0);
            picked = crate::theme::segmented(ui, &pal, &mut scale, &opts, w);
        });
        if picked && scale != d.gantt.scale {
            self.graph_change(did, "Escala del calendario", false, |dg| {
                dg.gantt.scale = scale;
                dg.level_gap = scale.day_w();
            });
        }
        let each = d.gantt.scale.span();
        let (name, range) = match d.gantt.scale {
            GanttScale::Days => ("Ancho de un día", 6.0..=80.0),
            GanttScale::Weeks => ("Ancho de una semana", 14.0..=200.0),
            GanttScale::Months => ("Ancho de un mes", 24.0..=300.0),
        };
        let mut col = (d.level_gap.clamp(0.5, 80.0) * each).round();
        if crate::theme::pslider(ui, name, &mut col, range, " pt", 0, false).changed() {
            self.graph_change(did, "Ancho del calendario", true, |dg| dg.level_gap = col / each);
        }
        let mut gap = d.gap;
        if crate::theme::pslider(ui, "Aire en las filas", &mut gap, 0.0..=40.0, " pt", 0, false).changed() {
            self.graph_change(did, "Aire en las filas", true, |dg| dg.gap = gap);
        }
        let mut today = d.gantt.today;
        let today_ch = ui.add_enabled_ui(first.is_some(), |ui| crate::theme::checkbox(ui, &mut today, "Línea de hoy").tip("Una línea roja en la fecha de hoy\n(con fechas del calendario)")).inner.changed();
        if today_ch {
            self.graph_change(did, "Línea de hoy", false, |dg| dg.gantt.today = today);
        }
        let mut weekends = !d.gantt.plain_weekends;
        if crate::theme::checkbox(ui, &mut weekends, "Fines de semana sombreados").changed() {
            self.graph_change(did, "Fines de semana", false, |dg| dg.gantt.plain_weekends = !weekends);
        }
    }

    /// A press on a Gantt's task (`pt`, a page point): on its bar (`free`), the drag that moves or
    /// stretches it is set up — Some(true); on its name (or with ⌥), Some(false): it goes up or
    /// down the list. None when the diagram isn't a Gantt.
    pub(crate) fn gantt_grab(&mut self, did: u64, nid: u32, pt: Point, free: bool) -> Option<bool> {
        self.graph.gantt = None;
        let (d, xf, _) = self.diagram_of(did)?;
        if d.kind != DiagramKind::Gantt {
            return None;
        }
        let l = d.laid.clone()?;
        let q = xf.inverse() * pt;
        let on_name = l.node(nid).is_some_and(|n| n.rect.contains(q));
        let Some(bar) = l.bars.get(&nid).copied().filter(|_| free && !on_name) else { return Some(false) };
        let zoom = self.tab().map(|t| t.zoom).unwrap_or(1.0) * xf.determinant().abs().sqrt().max(1e-6);
        let part = part_at(d, nid, bar, q, zoom);
        let span = graph::gantt_days(d);
        let (s, e) = span.get(&nid).copied().unwrap_or((0.0, 3.0));
        let tasks = leaves(d, nid).into_iter().map(|id| (id, span.get(&id).map(|x| x.0).unwrap_or(0.0))).collect();
        self.graph.gantt = Some(GanttDrag { part, tasks, start: s, days: e - s });
        Some(true)
    }

    /// The name of the step to undo a bar's drag.
    pub(crate) fn gantt_step_name(&self) -> Option<&'static str> {
        self.graph.gantt.as_ref().map(|g| match g.part {
            BarPart::Move => "Mover la tarea",
            BarPart::Start => "Inicio de la tarea",
            BarPart::End => "Fin de la tarea",
        })
    }

    /// A bar dragged from `start` to `cur` (page points): its tasks moved, or it stretched, by
    /// whole days; the hint says when it starts and ends.
    pub(crate) fn gantt_drag_to(&mut self, did: u64, nid: u32, start: Point, cur: Point) {
        let Some(g) = self.graph.gantt.clone() else { return };
        let Some((d, xf, _)) = self.diagram_of(did) else { return };
        let dw = d.level_gap.clamp(0.5, 80.0);
        let inv = xf.inverse();
        let mut delta = (((inv * cur) - (inv * start)).x / dw).round();
        let first = graph::parse_day(&d.day0);
        let (mut s, mut days) = (g.start, g.days);
        match g.part {
            BarPart::Move => {
                let lo = g.tasks.iter().map(|t| t.1).fold(f64::MAX, f64::min);
                delta = delta.max(-lo.max(0.0));
                s += delta;
            }
            BarPart::Start => {
                let end = g.start + g.days;
                s = (g.start + delta).clamp(0.0, (end - 1.0).max(0.0));
                days = end - s;
            }
            BarPart::End => days = (g.days + delta).max(1.0),
        }
        if let Some(t) = self.tab_mut() {
            if let Some(dg) = diag_mut(t, did) {
                match g.part {
                    BarPart::Move => {
                        for (id, s0) in &g.tasks {
                            if let Some(n) = dg.node_mut(*id) {
                                n.start = Some((s0 + delta).max(0.0));
                            }
                        }
                    }
                    BarPart::Start => {
                        if let Some(n) = dg.node_mut(nid) {
                            n.start = Some(s);
                            n.days = Some(days);
                        }
                    }
                    BarPart::End => {
                        if let Some(n) = dg.node_mut(nid) {
                            n.days = Some(days);
                        }
                    }
                }
            }
            t.touch();
        }
        let last = (s + days - 1.0).max(s);
        self.hint = if days <= 0.0 {
            day_text(first, s)
        } else {
            format!("{} – {} · {}", day_text(first, s), day_text(first, last), days_text(days))
        };
    }

    /// A bar let go.
    pub(crate) fn gantt_release(&mut self) {
        self.graph.gantt = None;
        self.hint.clear();
    }

    /// Where a task's name dragged to `at` (a page point) would go.
    pub(crate) fn gantt_row_drop(&self, did: u64, nid: u32, at: Point) -> Option<RowDrop> {
        let (d, xf, _) = self.diagram_of(did)?;
        let l = d.laid.as_ref()?;
        let q = xf.inverse() * at;
        let row = l.nodes.iter().find(|n| q.y >= n.rect.y0 && q.y < n.rect.y1 && q.x <= l.bounds.x1)?;
        if row.id == nid || d.is_under(row.id, nid) {
            return None;
        }
        let t = (q.y - row.rect.y0) / row.rect.height().max(1e-6);
        let top = d.node(row.id)?.parent.is_none();
        Some(if top || (0.3..=0.7).contains(&t) {
            RowDrop::Into(row.id)
        } else if t < 0.3 {
            RowDrop::Before(row.id)
        } else {
            RowDrop::After(row.id)
        })
    }

    /// A task's name let go at `at` (a page point): it goes where it shows (the step to undo was
    /// taken when the drag began).
    pub(crate) fn gantt_drop_row(&mut self, did: u64, nid: u32, at: Point) {
        let Some(drop) = self.gantt_row_drop(did, nid, at) else { return };
        if let Some(t) = self.tab_mut() {
            if let Some(dg) = diag_mut(t, did) {
                apply_drop(dg, nid, drop);
            }
            t.dirty = true;
            t.touch();
        }
        self.graph.sel = Some((did, nid));
    }

    /// The part of a Gantt's bar under the pointer (screen), when a bar is there.
    fn gantt_part_under(&self, h: Pos2) -> Option<BarPart> {
        let tab = self.tab()?;
        if !self.canvas_rect.contains(h) {
            return None;
        }
        let (page, pt) = self.page_point(tab, h);
        let (did, crate::graphui::Hit::Node(nid)) = self.graph_hit(page, pt)? else { return None };
        let (d, xf, _) = self.diagram_of(did)?;
        if d.kind != DiagramKind::Gantt {
            return None;
        }
        let l = d.laid.as_ref()?;
        let q = xf.inverse() * pt;
        if l.node(nid).is_some_and(|n| n.rect.contains(q)) {
            return None;
        }
        let bar = l.bars.get(&nid)?;
        let zoom = tab.zoom * xf.determinant().abs().sqrt().max(1e-6);
        Some(part_at(d, nid, *bar, q, zoom))
    }

    /// Gantt's marks on the Lienzo: the chosen task's bar outlined with grips at its ends, the
    /// pointer over a bar (a hand) or its ends (⇔), and where a task's name dragged would go.
    pub(crate) fn paint_gantt(&self, painter: &egui::Painter, hover: Option<Pos2>) {
        let Some(tab) = self.tab() else { return };
        let accent = self.pal.accent;
        let screen = |page: usize, xf: kurbo::Affine, p: Point| crate::canvas::page_to_screen(tab, self.canvas_rect, page, xf * p);
        let on_screen = |page: usize, xf: kurbo::Affine, r: Rect| egui::Rect::from_two_pos(screen(page, xf, Point::new(r.x0, r.y0)), screen(page, xf, Point::new(r.x1, r.y1)));
        // The chosen task's bar.
        if let Some((did, nid)) = self.graph.sel {
            if let Some((d, xf, page)) = self.diagram_of(did).filter(|(d, _, _)| d.kind == DiagramKind::Gantt) {
                if let Some(bar) = d.laid.as_ref().and_then(|l| l.bars.get(&nid)) {
                    let r = on_screen(page, xf, *bar).expand(2.0);
                    painter.rect_stroke(r, 4.0, Stroke::new(1.5, accent), egui::StrokeKind::Outside);
                    if d.kids(nid).is_empty() && d.node(nid).is_some_and(|n| n.days != Some(0.0)) {
                        for x in [r.left(), r.right()] {
                            let g = egui::Rect::from_center_size(egui::pos2(x, r.center().y), Vec2::new(5.0, (r.height() + 4.0).max(12.0)));
                            painter.rect_filled(g, 2.0, Color32::WHITE);
                            painter.rect_stroke(g, 2.0, Stroke::new(1.2, accent), egui::StrokeKind::Inside);
                        }
                    }
                }
            }
        }
        // The pointer: ⇔ on a bar's ends, a hand on a bar.
        if matches!(self.tool(), Tool::Move | Tool::Diagram) {
            let part = match (&self.drag, &self.graph.gantt) {
                (Drag::GraphNode { free: true, .. }, Some(g)) => Some((g.part, true)),
                (Drag::None, _) => hover.and_then(|h| self.gantt_part_under(h)).map(|p| (p, false)),
                _ => None,
            };
            if let Some((p, held)) = part {
                painter.ctx().set_cursor_icon(match p {
                    BarPart::Move if held => egui::CursorIcon::Grabbing,
                    BarPart::Move => egui::CursorIcon::Grab,
                    _ => egui::CursorIcon::ResizeHorizontal,
                });
            }
        }
        // A task's name dragged up or down: a line where it goes, or a ring round its new phase.
        if let Drag::GraphNode { diagram, node, cur, moved: true, free: false, .. } = &self.drag {
            if let Some((d, xf, page)) = self.diagram_of(*diagram).filter(|(d, _, _)| d.kind == DiagramKind::Gantt) {
                if let (Some(drop), Some(l)) = (self.gantt_row_drop(*diagram, *node, *cur), d.laid.as_ref()) {
                    let right = l.bounds.x1;
                    let row = |id: u32| l.node(id).map(|n| n.rect);
                    match drop {
                        RowDrop::Into(t) => {
                            if let Some(r) = row(t) {
                                painter.rect_stroke(on_screen(page, xf, Rect::new(r.x0, r.y0, right, r.y1)), 4.0, Stroke::new(2.5, accent), egui::StrokeKind::Inside);
                            }
                        }
                        RowDrop::Before(t) | RowDrop::After(t) => {
                            // After a phase: below the last of its rows.
                            let y = match drop {
                                RowDrop::Before(_) => row(t).map(|r| r.y0),
                                _ => l.nodes.iter().filter(|n| n.id == t || d.is_under(n.id, t)).map(|n| n.rect.y1).reduce(f64::max),
                            };
                            if let (Some(y), Some(r)) = (y, row(t)) {
                                let (a, b) = (screen(page, xf, Point::new(r.x0, y)), screen(page, xf, Point::new(right, y)));
                                painter.line_segment([a, b], Stroke::new(2.5, accent));
                                painter.circle_stroke(a, 4.0, Stroke::new(2.0, accent));
                            }
                        }
                    }
                }
            }
        }
    }
}
