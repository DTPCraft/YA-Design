//! Deck, más herramientas: la consola del presentador (la vista de ahora, la siguiente, las notas y
//! el cronómetro), la vista general con todas las vistas, la pantalla negra y la pausa del avance
//! automático mientras se presenta; la tira de vistas con miniaturas que se reordenan arrastrando;
//! el recorrido total; y la exportación a PDF con una diapositiva por vista.

use crate::app::App;
use crate::deck::{Cam, Deck, DeckFrame};
use crate::theme::Pal;
use eframe::egui::{self, Color32, Pos2, Rect, RichText, Vec2};

/// Lo que la presentación muestra además de la vista: la consola del presentador, la pantalla
/// negra, la vista general y si el avance automático está en pausa.
#[derive(Clone, Debug)]
pub struct ShowMore {
    pub presenter: bool,
    pub black: bool,
    pub overview: bool,
    pub paused: bool,
    /// Cuándo empezó el cronómetro (negativo: aún no).
    pub t0: f64,
    /// El tamaño de la letra de las notas.
    pub notes_size: f32,
}

impl Default for ShowMore {
    fn default() -> Self {
        ShowMore { presenter: false, black: false, overview: false, paused: false, t0: -1.0, notes_size: 18.0 }
    }
}

/// Un tiempo como «3:07» o «1:02:15».
pub fn clock(secs: f64) -> String {
    let s = secs.max(0.0).floor() as u64;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, (s / 60) % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

/// Lo que dura el recorrido: los segundos de vuelo y los de espera de las vistas que avanzan
/// solas (la propia o la de `auto_default`). El segundo número es 0 si alguna vista espera a una
/// tecla (no se puede saber cuánto tarda).
pub fn total_time(d: &Deck) -> (f64, f64) {
    let flights: f64 = d.frames.iter().skip(1).map(|f| if f.transition == crate::deck::Transition::Cut { 0.0 } else { f.duration.max(0.0) }).sum();
    let waits: Vec<f64> = d.frames.iter().map(|f| if f.auto > 0.0 { f.auto } else { d.auto_default }).collect();
    let all_auto = !waits.is_empty() && waits.iter().all(|w| *w > 0.0);
    (flights, if all_auto { waits.iter().sum::<f64>() + flights } else { 0.0 })
}

/// El texto de «Recorrido»: lo que tarda lo que se sabe.
pub fn total_text(d: &Deck) -> String {
    if d.frames.is_empty() {
        return "Sin vistas".into();
    }
    let (flights, all) = total_time(d);
    if all > 0.0 {
        format!("{} vistas · recorrido de {}", d.frames.len(), clock(all))
    } else {
        format!("{} vistas · {} de vuelos; las demás esperan una tecla", d.frames.len(), clock(flights))
    }
}

/// La vista de `cam` de un Lienzo (`tex` su dibujo, `pw`×`ph` su tamaño en puntos) en `rect`, sobre
/// `bg`: llena el rectángulo con las proporciones de la presentación.
#[allow(clippy::too_many_arguments)]
pub fn draw_view(painter: &egui::Painter, rect: Rect, cam: &Cam, aspect: f64, tex: &egui::TextureHandle, pw: f64, ph: f64, bg: Color32) {
    painter.rect_filled(rect, 0.0, bg);
    let p = painter.with_clip_rect(rect.intersect(painter.clip_rect()));
    let xf = cam.to_screen(rect, aspect);
    let q = |x: f64, y: f64| {
        let pt = xf * kurbo::Point::new(x, y);
        Pos2::new(pt.x as f32, pt.y as f32)
    };
    let mut mesh = egui::Mesh::with_texture(tex.id());
    for (pos, uv) in [(q(0.0, 0.0), Pos2::new(0.0, 0.0)), (q(pw, 0.0), Pos2::new(1.0, 0.0)), (q(pw, ph), Pos2::new(1.0, 1.0)), (q(0.0, ph), Pos2::new(0.0, 1.0))] {
        mesh.vertices.push(egui::epaint::Vertex { pos, uv, color: Color32::WHITE });
    }
    mesh.indices.extend([0, 1, 2, 0, 2, 3]);
    p.add(egui::Shape::mesh(mesh));
}

pub fn bg_color(d: &Deck) -> Color32 {
    Color32::from_rgb((d.background.r * 255.0) as u8, (d.background.g * 255.0) as u8, (d.background.b * 255.0) as u8)
}

/// Un rectángulo de `aspect` que cabe en `r`, centrado.
fn fit_rect(r: Rect, aspect: f32) -> Rect {
    let (w, h) = if r.width() / r.height().max(1.0) > aspect { (r.height() * aspect, r.height()) } else { (r.width(), r.width() / aspect) };
    Rect::from_center_size(r.center(), Vec2::new(w, h))
}

/// Lo que se pidió en la consola o en la vista general.
#[derive(Clone, Debug, PartialEq)]
pub enum ShowAct {
    Next,
    Jump(usize),
    Close,
    End,
    TogglePause,
    ResetTimer,
    NotesBigger,
    NotesSmaller,
    CloseOverview,
}

/// La consola del presentador sobre toda la ventana: la vista de ahora (con sus vuelos), la
/// siguiente, las notas y el cronómetro.
#[allow(clippy::too_many_arguments)]
pub fn console(ctx: &egui::Context, screen: Rect, pal: &Pal, d: &Deck, at: usize, cam: &Cam, pages: &[Option<(egui::TextureHandle, f64)>], more: &ShowMore, elapsed: f64, next_in: Option<f64>) -> Vec<ShowAct> {
    let mut acts = vec![];
    let f = &d.frames[at.min(d.frames.len() - 1)];
    let aspect = d.aspect.max(0.1);
    egui::Area::new(egui::Id::unique("deck-console")).order(egui::Order::Tooltip).fixed_pos(screen.min).show(ctx, |ui| {
        let (rect, _) = ui.allocate_exact_size(screen.size(), egui::Sense::hover());
        let p = ui.painter().clone();
        let ink = Color32::from_rgb(0xEE, 0xEE, 0xF0);
        let muted = Color32::from_rgb(0x9A, 0x9A, 0xA2);
        p.rect_filled(rect, 0.0, Color32::from_rgb(0x16, 0x16, 0x18));
        // The top bar: where we are, the stopwatch and the buttons.
        let bar = Rect::from_min_size(rect.min, Vec2::new(rect.width(), 52.0));
        p.text(bar.left_center() + Vec2::new(18.0, 0.0), egui::Align2::LEFT_CENTER, format!("Vista {} de {}{}", at + 1, d.frames.len(), if f.name.is_empty() { String::new() } else { format!(" · {}", f.name) }), crate::theme::semibold(15.0), ink);
        let plan = d.plan_minutes * 60.0;
        let over = plan > 0.0 && elapsed > plan;
        let tcol = if over { Color32::from_rgb(0xFF, 0x6B, 0x5B) } else if plan > 0.0 && elapsed > plan * 0.85 { Color32::from_rgb(0xFF, 0xB8, 0x4D) } else { ink };
        let timer = if plan > 0.0 { format!("{} / {}", clock(elapsed), clock(plan)) } else { clock(elapsed) };
        p.text(bar.center(), egui::Align2::CENTER_CENTER, timer, egui::FontId::monospace(26.0), tcol);
        let mut x = bar.right() - 16.0;
        let btn = |ui: &mut egui::Ui, x: &mut f32, label: &str, w: f32| -> bool {
            let r = Rect::from_min_size(Pos2::new(*x - w, bar.center().y - 13.0), Vec2::new(w, 26.0));
            *x -= w + 8.0;
            ui.put(r, egui::Button::new(RichText::new(label).size(12.0))).clicked()
        };
        if btn(ui, &mut x, "Terminar (Esc)", 104.0) {
            acts.push(ShowAct::End);
        }
        if btn(ui, &mut x, "Cerrar consola (P)", 124.0) {
            acts.push(ShowAct::Close);
        }
        if btn(ui, &mut x, "Reiniciar reloj", 98.0) {
            acts.push(ShowAct::ResetTimer);
        }
        if btn(ui, &mut x, if more.paused { "Seguir solo (A)" } else { "Pausar avance (A)" }, 118.0) {
            acts.push(ShowAct::TogglePause);
        }
        // The layout: the view of now on the left, the next one and the notes on the right.
        let body = Rect::from_min_max(rect.min + Vec2::new(18.0, 66.0), rect.max - Vec2::new(18.0, 44.0));
        let left_w = (body.width() * 0.60).floor();
        let left = Rect::from_min_size(body.min, Vec2::new(left_w, body.height()));
        let right = Rect::from_min_max(Pos2::new(left.right() + 18.0, body.top()), body.max);
        let cur_r = fit_rect(left, aspect as f32);
        let page_tex = |page: usize| pages.get(page).and_then(|x| x.as_ref()).map(|(t, s)| (t, t.size()[0] as f64 / s, t.size()[1] as f64 / s));
        match page_tex(f.page) {
            Some((t, pw, ph)) => draw_view(&p, cur_r, cam, aspect, t, pw, ph, bg_color(d)),
            None => {
                p.rect_filled(cur_r, 0.0, bg_color(d));
            }
        }
        p.rect_stroke(cur_r, 0.0, egui::Stroke::new(1.0, Color32::from_white_alpha(40)), egui::StrokeKind::Outside);
        // A click on the view moves on; the auto-advance says how long is left.
        let click = ui.interact(cur_r, egui::Id::unique("deck-console-view"), egui::Sense::click());
        if click.clicked() {
            acts.push(ShowAct::Next);
        }
        let status = if d.frames.len() < 2 {
            "Una sola vista".to_string()
        } else if more.paused && (f.auto > 0.0 || d.auto_default > 0.0) {
            "Avance automático en pausa".to_string()
        } else if let Some(s) = next_in {
            format!("Pasa sola a la siguiente en {} s", s.ceil() as i64)
        } else {
            "Espera una tecla o un clic".to_string()
        };
        p.text(Pos2::new(cur_r.left(), cur_r.bottom() + 16.0), egui::Align2::LEFT_CENTER, status, egui::FontId::proportional(12.0), muted);
        // The next view.
        let next = (at + 1 < d.frames.len()).then_some(at + 1).or_else(|| (d.loops && d.frames.len() > 1).then_some(0));
        p.text(right.min + Vec2::new(0.0, 8.0), egui::Align2::LEFT_CENTER, "Siguiente", crate::theme::semibold(12.0), muted);
        let nrect = fit_rect(Rect::from_min_size(right.min + Vec2::new(0.0, 22.0), Vec2::new(right.width(), (right.width() / aspect as f32).min(right.height() * 0.38))), aspect as f32);
        let nrect = Rect::from_min_size(Pos2::new(right.left(), nrect.top()), nrect.size());
        match next.and_then(|n| d.frames.get(n)) {
            Some(nf) => {
                match page_tex(nf.page) {
                    Some((t, pw, ph)) => draw_view(&p, nrect, &Cam::of(nf), aspect, t, pw, ph, bg_color(d)),
                    None => {
                        p.rect_filled(nrect, 0.0, bg_color(d));
                    }
                }
                p.rect_stroke(nrect, 0.0, egui::Stroke::new(1.0, Color32::from_white_alpha(40)), egui::StrokeKind::Outside);
                let r = ui.interact(nrect, egui::Id::unique("deck-console-next"), egui::Sense::click());
                if r.clicked() {
                    acts.push(ShowAct::Next);
                }
                p.text(Pos2::new(nrect.left(), nrect.bottom() + 12.0), egui::Align2::LEFT_CENTER, format!("{}{}", next.map(|n| n + 1).unwrap_or(0), if nf.name.is_empty() { String::new() } else { format!(" · {}", nf.name) }), egui::FontId::proportional(12.0), muted);
            }
            None => {
                p.rect_filled(nrect, 6.0, Color32::from_white_alpha(14));
                p.text(nrect.center(), egui::Align2::CENTER_CENTER, "Fin de la presentación", egui::FontId::proportional(13.0), muted);
            }
        }
        // The notes of this view, large and scrolling.
        let notes_top = nrect.bottom() + 30.0;
        p.text(Pos2::new(right.left(), notes_top), egui::Align2::LEFT_CENTER, "Notas", crate::theme::semibold(12.0), muted);
        let r1 = Rect::from_min_size(Pos2::new(right.right() - 26.0, notes_top - 11.0), Vec2::new(24.0, 22.0));
        let r0 = Rect::from_min_size(Pos2::new(right.right() - 54.0, notes_top - 11.0), Vec2::new(24.0, 22.0));
        let smaller = ui.put(r0, egui::Button::new(RichText::new("A−").size(11.0))).on_hover_text("Letra más pequeña").clicked();
        let bigger = ui.put(r1, egui::Button::new(RichText::new("A+").size(11.0))).on_hover_text("Letra más grande").clicked();
        if bigger {
            acts.push(ShowAct::NotesBigger);
        }
        if smaller {
            acts.push(ShowAct::NotesSmaller);
        }
        let notes_r = Rect::from_min_max(Pos2::new(right.left(), notes_top + 14.0), right.max);
        p.rect_filled(notes_r, 8.0, Color32::from_white_alpha(10));
        ui.scope_builder(egui::UiBuilder::new().max_rect(notes_r.shrink(10.0)), |ui| {
            egui::ScrollArea::vertical().id_salt("deck-console-notes").auto_shrink([false, false]).show(ui, |ui| {
                if f.notes.trim().is_empty() {
                    ui.label(RichText::new("Esta vista no tiene notas.").size(more.notes_size * 0.8).color(muted));
                } else {
                    ui.add(egui::Label::new(RichText::new(&f.notes).size(more.notes_size).color(ink)).wrap());
                }
            });
        });
        // The progress and the keys.
        let prog = Rect::from_min_size(Pos2::new(rect.left() + 18.0, rect.bottom() - 30.0), Vec2::new(rect.width() - 36.0, 3.0));
        p.rect_filled(prog, 1.5, Color32::from_white_alpha(28));
        let k = (at as f32 + 1.0) / d.frames.len().max(1) as f32;
        p.rect_filled(Rect::from_min_size(prog.min, Vec2::new(prog.width() * k, 3.0)), 1.5, pal.accent);
        p.text(Pos2::new(rect.center().x, rect.bottom() - 14.0), egui::Align2::CENTER_CENTER, "← → avanzar · G todas las vistas · B pantalla negra · P cerrar la consola · Esc terminar", egui::FontId::proportional(11.0), muted);
    });
    acts
}

/// La vista general: todas las vistas como miniaturas; un clic va a una.
pub fn overview(ctx: &egui::Context, screen: Rect, d: &Deck, at: usize, pages: &[Option<(egui::TextureHandle, f64)>]) -> Vec<ShowAct> {
    let mut acts = vec![];
    let aspect = d.aspect.max(0.1);
    egui::Area::new(egui::Id::unique("deck-overview")).order(egui::Order::Tooltip).fixed_pos(screen.min).show(ctx, |ui| {
        let (rect, resp) = ui.allocate_exact_size(screen.size(), egui::Sense::click());
        let p = ui.painter().clone();
        p.rect_filled(rect, 0.0, Color32::from_black_alpha(232));
        if resp.clicked() {
            acts.push(ShowAct::CloseOverview);
        }
        let n = d.frames.len();
        let cols = ((n as f32 * 1.6).sqrt().ceil() as usize).clamp(2, 6).min(n.max(1));
        let gap = 18.0;
        let cw = ((rect.width() - 80.0 - gap * (cols as f32 - 1.0)) / cols as f32).floor();
        let ch = cw / aspect as f32;
        p.text(Pos2::new(rect.center().x, rect.top() + 28.0), egui::Align2::CENTER_CENTER, "Todas las vistas", crate::theme::semibold(15.0), Color32::from_rgb(0xEE, 0xEE, 0xF0));
        let area = Rect::from_min_max(rect.min + Vec2::new(40.0, 56.0), rect.max - Vec2::new(40.0, 24.0));
        ui.scope_builder(egui::UiBuilder::new().max_rect(area), |ui| {
            egui::ScrollArea::vertical().id_salt("deck-overview-scroll").auto_shrink([false, false]).show(ui, |ui| {
                for row in 0..n.div_ceil(cols) {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(gap, gap);
                        for i in (row * cols)..((row + 1) * cols).min(n) {
                            let f = &d.frames[i];
                            let (r, resp) = ui.allocate_exact_size(Vec2::new(cw, ch + 22.0), egui::Sense::click());
                            let tr = Rect::from_min_size(r.min, Vec2::new(cw, ch));
                            let pt = ui.painter();
                            match pages.get(f.page).and_then(|x| x.as_ref()) {
                                Some((t, s)) => draw_view(pt, tr, &Cam::of(f), aspect, t, t.size()[0] as f64 / s, t.size()[1] as f64 / s, bg_color(d)),
                                None => {
                                    pt.rect_filled(tr, 0.0, bg_color(d));
                                }
                            }
                            let on = i == at;
                            pt.rect_stroke(tr, 0.0, egui::Stroke::new(if on { 3.0 } else if resp.hovered() { 2.0 } else { 1.0 }, if on { Color32::from_rgb(0x0A, 0x84, 0xFF) } else { Color32::from_white_alpha(if resp.hovered() { 160 } else { 50 }) }), egui::StrokeKind::Outside);
                            pt.text(Pos2::new(r.left(), r.bottom() - 8.0), egui::Align2::LEFT_CENTER, format!("{}{}", i + 1, if f.name.is_empty() { String::new() } else { format!(" · {}", f.name) }), egui::FontId::proportional(12.0), Color32::from_rgb(0xC8, 0xC8, 0xCE));
                            if resp.clicked() {
                                acts.push(ShowAct::Jump(i));
                            }
                        }
                    });
                }
            });
        });
    });
    acts
}

// ---------------------------------------------------------------------------------------------
// La tira de vistas

/// Lo que se pidió en la tira.
#[derive(Clone, Debug, PartialEq)]
pub enum StripAct {
    Select(usize),
    /// La vista `from` pasa al lugar `to`.
    Move(usize, usize),
    Duplicate(usize),
    Remove(usize),
    PresentFrom(usize),
}

/// Mueve la vista `from` al lugar `to` (las demás se corren), y devuelve dónde queda.
pub fn move_frame(frames: &mut Vec<DeckFrame>, from: usize, to: usize) -> usize {
    if from >= frames.len() || frames.is_empty() {
        return from;
    }
    let to = to.min(frames.len() - 1);
    let f = frames.remove(from);
    frames.insert(to, f);
    to
}

/// Una copia de la vista `i` justo después (con «copia» en su nombre) y su lugar.
pub fn duplicate_frame(frames: &mut Vec<DeckFrame>, i: usize) -> Option<usize> {
    let mut f = frames.get(i)?.clone();
    f.name = if f.name.trim().is_empty() { format!("Vista {}", i + 1) } else { f.name.clone() };
    f.name = format!("{} (copia)", f.name.trim_end_matches(" (copia)"));
    frames.insert(i + 1, f);
    Some(i + 1)
}

/// La tira: una miniatura por vista (dos por fila) con su número y su nombre; un clic la elige, se
/// arrastra a otro lugar para reordenar y el menú del botón derecho duplica, sube, baja o quita.
/// `pages`: el dibujo de cada Lienzo con su tamaño en puntos.
pub fn strip(ui: &mut egui::Ui, pal: &Pal, d: &Deck, sel: Option<usize>, pages: &[Option<(egui::TextureHandle, f64, f64)>]) -> Vec<StripAct> {
    let mut acts = vec![];
    let aspect = d.aspect.max(0.1) as f32;
    let n = d.frames.len();
    let gap = 6.0;
    let cols = 2usize;
    let cw = ((ui.available_width() - gap * (cols as f32 - 1.0)) / cols as f32).floor().max(40.0);
    let th = (cw / aspect).max(16.0);
    let drag_key = ui.scope_id().with("deck-strip-drag");
    let mut dragging: Option<usize> = ui.data(|x| x.get_temp(drag_key));
    let mut cells: Vec<Rect> = vec![];
    for row in 0..n.div_ceil(cols) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(gap, gap);
            for i in (row * cols)..((row + 1) * cols).min(n) {
                let f = &d.frames[i];
                let (r, resp) = ui.allocate_exact_size(Vec2::new(cw, th + 18.0), egui::Sense::click_and_drag());
                cells.push(r);
                let tr = Rect::from_min_size(r.min, Vec2::new(cw, th));
                let p = ui.painter();
                match pages.get(f.page).and_then(|x| x.as_ref()) {
                    Some((t, pw, ph)) => draw_view(p, tr, &Cam::of(f), aspect as f64, t, *pw, *ph, bg_color(d)),
                    None => {
                        p.rect_filled(tr, 0.0, bg_color(d));
                        p.text(tr.center(), egui::Align2::CENTER_CENTER, format!("Lienzo {}", f.page + 1), egui::FontId::proportional(10.0), Color32::from_white_alpha(120));
                    }
                }
                let on = sel == Some(i);
                p.rect_stroke(tr, 2.0, egui::Stroke::new(if on { 2.0 } else { 1.0 }, if on { pal.accent } else if resp.hovered() { pal.muted } else { pal.line }), egui::StrokeKind::Outside);
                let badge = Rect::from_min_size(tr.min + Vec2::new(3.0, 3.0), Vec2::new(18.0, 14.0));
                p.rect_filled(badge, 4.0, if on { pal.accent } else { Color32::from_black_alpha(160) });
                p.text(badge.center(), egui::Align2::CENTER_CENTER, format!("{}", i + 1), egui::FontId::proportional(10.0), Color32::WHITE);
                if f.auto > 0.0 || d.auto_default > 0.0 {
                    let a = if f.auto > 0.0 { f.auto } else { d.auto_default };
                    p.text(Pos2::new(tr.right() - 4.0, tr.top() + 10.0), egui::Align2::RIGHT_CENTER, format!("{}s", if (a - a.round()).abs() < 0.05 { format!("{}", a.round() as i64) } else { format!("{a:.1}") }), egui::FontId::proportional(10.0), Color32::WHITE);
                }
                let label = if f.name.trim().is_empty() { format!("Vista {}", i + 1) } else { f.name.clone() };
                let mut job = egui::text::LayoutJob::simple_singleline(label, egui::FontId::proportional(11.0), if on { pal.ink } else { pal.muted });
                job.wrap = egui::text::TextWrapping::truncate_at_width(cw - 2.0);
                let g = p.layout_job(job);
                p.galley(Pos2::new(r.left(), r.bottom() - 15.0), g, pal.muted);
                if resp.clicked() {
                    acts.push(StripAct::Select(i));
                }
                if resp.drag_started() {
                    dragging = Some(i);
                    acts.push(StripAct::Select(i));
                }
                let tip = resp.on_hover_text("Un clic la elige; arrástrala para cambiarla de lugar");
                tip.context_menu(|ui| {
                    if ui.button("Presentar desde aquí").clicked() {
                        acts.push(StripAct::PresentFrom(i));
                        ui.close();
                    }
                    if ui.button("Duplicar").clicked() {
                        acts.push(StripAct::Duplicate(i));
                        ui.close();
                    }
                    if ui.add_enabled(i > 0, egui::Button::new("Subir")).clicked() {
                        acts.push(StripAct::Move(i, i - 1));
                        ui.close();
                    }
                    if ui.add_enabled(i + 1 < n, egui::Button::new("Bajar")).clicked() {
                        acts.push(StripAct::Move(i, i + 1));
                        ui.close();
                    }
                    ui.separator();
                    if ui.button("Quitar").clicked() {
                        acts.push(StripAct::Remove(i));
                        ui.close();
                    }
                });
            }
        });
    }
    // Dragging: a ghost follows the pointer, the place it lands is marked, and letting go moves it.
    if let Some(from) = dragging {
        let (pos, released) = ui.input(|i| (i.pointer.interact_pos(), i.pointer.any_released()));
        if let Some(pos) = pos {
            let target = cells.iter().position(|c| c.expand(gap / 2.0).contains(pos));
            if let Some(t) = target.filter(|t| *t != from) {
                let c = cells[t];
                // A bar on the side it will land on.
                let x = if t > from { c.right() + gap / 2.0 } else { c.left() - gap / 2.0 };
                ui.painter().line_segment([Pos2::new(x, c.top()), Pos2::new(x, c.top() + th)], egui::Stroke::new(3.0, pal.accent));
            }
            let ghost = Rect::from_center_size(pos, Vec2::new(cw * 0.6, th * 0.6));
            ui.painter().rect_filled(ghost, 3.0, pal.accent.gamma_multiply(0.45));
            ui.painter().text(ghost.center(), egui::Align2::CENTER_CENTER, format!("{}", from + 1), egui::FontId::proportional(13.0), Color32::WHITE);
            if released {
                if let Some(t) = target.filter(|t| *t != from) {
                    acts.push(StripAct::Move(from, t));
                }
                dragging = None;
            }
            ui.ctx().request_repaint();
        } else if released {
            dragging = None;
        }
    }
    ui.data_mut(|x| match dragging {
        Some(i) => {
            x.insert_temp(drag_key, i);
        }
        None => {
            x.remove::<usize>(drag_key);
        }
    });
    acts
}

// ---------------------------------------------------------------------------------------------
// El PDF de diapositivas

/// Un PDF con una página por imagen JPEG (`slides`: sus bytes y sus píxeles), de `page_w` × `page_h`
/// puntos.
pub fn slides_pdf(slides: &[(Vec<u8>, u32, u32)], page_w: f64, page_h: f64, title: &str) -> Vec<u8> {
    let mut out: Vec<u8> = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let mut offsets: Vec<usize> = vec![];
    let n = slides.len();
    // Objects: 1 catalog, 2 pages, 3 info, then per slide: page, content, image.
    let pages_ids: Vec<usize> = (0..n).map(|i| 4 + i * 3).collect();
    let write_obj = |out: &mut Vec<u8>, offsets: &mut Vec<usize>, body: Vec<u8>| {
        offsets.push(out.len());
        let id = offsets.len();
        out.extend(format!("{id} 0 obj\n").as_bytes());
        out.extend(body);
        out.extend(b"\nendobj\n");
    };
    write_obj(&mut out, &mut offsets, b"<< /Type /Catalog /Pages 2 0 R >>".to_vec());
    let kids: Vec<String> = pages_ids.iter().map(|i| format!("{i} 0 R")).collect();
    write_obj(&mut out, &mut offsets, format!("<< /Type /Pages /Count {n} /Kids [{}] >>", kids.join(" ")).into_bytes());
    let safe: String = title.chars().filter(|c| c.is_ascii_alphanumeric() || *c == ' ').collect();
    write_obj(&mut out, &mut offsets, format!("<< /Title ({}) /Producer (YA! Design) >>", safe.trim()).into_bytes());
    for (i, (jpeg, w, h)) in slides.iter().enumerate() {
        let id = 4 + i * 3;
        write_obj(&mut out, &mut offsets, format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {page_w:.2} {page_h:.2}] /Contents {} 0 R /Resources << /XObject << /Im0 {} 0 R >> >> >>", id + 1, id + 2).into_bytes());
        let content = format!("q {page_w:.2} 0 0 {page_h:.2} 0 0 cm /Im0 Do Q");
        write_obj(&mut out, &mut offsets, format!("<< /Length {} >>\nstream\n{}\nendstream", content.len(), content).into_bytes());
        let mut img = format!("<< /Type /XObject /Subtype /Image /Width {w} /Height {h} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode /Length {} >>\nstream\n", jpeg.len()).into_bytes();
        img.extend(jpeg);
        img.extend(b"\nendstream");
        write_obj(&mut out, &mut offsets, img);
    }
    let xref = out.len();
    out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", offsets.len() + 1).as_bytes());
    for o in &offsets {
        out.extend(format!("{o:010} 00000 n \n").as_bytes());
    }
    out.extend(format!("trailer\n<< /Size {} /Root 1 0 R /Info 3 0 R >>\nstartxref\n{xref}\n%%EOF\n", offsets.len() + 1).as_bytes());
    out
}

impl App {
    /// El dibujo de un Lienzo de la presentación para las miniaturas (la tira): se vuelve a hacer
    /// cuando el Lienzo cambia, y no más de dos veces por segundo mientras se arrastra algo.
    /// Devuelve la textura y el tamaño del Lienzo en puntos.
    pub(crate) fn deck_page_tex(&self, ctx: &egui::Context, page: usize) -> Option<(egui::TextureHandle, f64, f64)> {
        let tab = self.tab()?;
        let pg = tab.doc.pages.get(page)?;
        let key = egui::Id::unique(("deck-page-tex", self.active, page));
        let now = ctx.input(|i| i.time);
        let cached: Option<(u64, f64, egui::TextureHandle)> = ctx.data(|d| d.get_temp(key));
        if let Some((rev, at, tex)) = &cached {
            if *rev == tab.rev {
                return Some((tex.clone(), pg.w, pg.h));
            }
            if now - *at < 0.5 {
                ctx.request_repaint_after(std::time::Duration::from_millis(520));
                return Some((tex.clone(), pg.w, pg.h));
            }
        }
        let scale = (1500.0 / pg.w.max(pg.h).max(1.0)).min(2.0);
        let c = crate::render::Ctx { doc: &tab.doc, fonts: &self.fonts, layouts: &tab.layouts, outline: false, draft: true, page_number: std::cell::Cell::new(Some(page as u32 + 1)), grid: None, stitches: false };
        let pm = crate::render::render_page_image(&c, pg, scale, false)?;
        let img = egui::ColorImage::from_rgba_premultiplied([pm.width() as usize, pm.height() as usize], pm.data());
        let tex = ctx.load_texture(format!("deck-strip-page-{page}"), img, egui::TextureOptions::LINEAR);
        ctx.data_mut(|d| d.insert_temp(key, (tab.rev, now, tex.clone())));
        Some((tex, pg.w, pg.h))
    }

    /// Cada vista como una imagen de `width` píxeles de ancho (con el fondo de la presentación),
    /// para el PDF y las pruebas.
    pub(crate) fn deck_slide_images(&self, width: u32) -> Vec<(tiny_skia::Pixmap, u32, u32)> {
        let Some(tab) = self.tab() else { return vec![] };
        let d = tab.doc.deck.as_deref().cloned().unwrap_or_default();
        let h = ((width as f64) / d.aspect.max(0.1)).round().max(2.0) as u32;
        let mut out = vec![];
        for f in &d.frames {
            let page = f.page.min(tab.doc.pages.len().saturating_sub(1));
            let Some(pg) = tab.doc.pages.get(page) else { continue };
            let Some(mut pm) = tiny_skia::Pixmap::new(width.max(2), h) else { continue };
            pm.fill(tiny_skia::Color::from_rgba8((d.background.r * 255.0) as u8, (d.background.g * 255.0) as u8, (d.background.b * 255.0) as u8, 255));
            let r = Rect::from_min_size(Pos2::ZERO, Vec2::new(width as f32, h as f32));
            let xf = Cam::of(f).to_screen(r, d.aspect);
            let c = crate::render::Ctx { doc: &tab.doc, fonts: &self.fonts, layouts: &tab.layouts, outline: false, draft: false, page_number: std::cell::Cell::new(Some(page as u32 + 1)), grid: None, stitches: false };
            crate::render::render_page(&c, pg, &mut pm, xf, true);
            out.push((pm, width, h));
        }
        out
    }

    /// Las diapositivas como un PDF (una página por vista).
    pub(crate) fn deck_pdf_bytes(&self, width: u32) -> Result<Vec<u8>, String> {
        let tab = self.tab().ok_or("No hay documento.")?;
        let d = tab.doc.deck.as_deref().cloned().unwrap_or_default();
        if d.frames.is_empty() {
            return Err("Marca al menos una vista para exportar.".into());
        }
        let mut slides = vec![];
        for (pm, w, h) in self.deck_slide_images(width) {
            slides.push((crate::export::jpeg(&pm, 90)?, w, h));
        }
        // A page 960 points wide (13,3 in): slides at the usual size.
        let pw = 960.0;
        Ok(slides_pdf(&slides, pw, pw / d.aspect.max(0.1), &tab.doc.title))
    }

    /// «Exportar PDF…»: where to write the slides.
    pub(crate) fn deck_export_pdf(&mut self) {
        let now = self.graph.now;
        let name = self.tab().map(|t| t.doc.html_safe_title()).unwrap_or_else(|| "Presentación".into());
        let width = self.tab().and_then(|t| t.doc.deck.as_deref().map(|d| d.pdf_width)).filter(|w| *w >= 640).unwrap_or(1920);
        let bytes = match self.deck_pdf_bytes(width) {
            Ok(b) => b,
            Err(e) => {
                self.notify(e, now);
                return;
            }
        };
        let Some(path) = crate::fileio::pick_save(&name, "pdf") else { return };
        match std::fs::write(&path, bytes) {
            Ok(()) => self.notify("Presentación guardada como PDF (una página por vista).", now),
            Err(e) => self.notify(format!("No se pudo guardar: {e}"), now),
        }
    }

    /// La tira de vistas de las opciones, con lo que se pida en ella aplicado a `d`.
    pub(crate) fn deck_strip_card(&mut self, ui: &mut egui::Ui, d: &mut Deck) -> Option<usize> {
        let pal = self.pal;
        let ctx = ui.ctx().clone();
        let n_pages = self.tab().map(|t| t.doc.pages.len()).unwrap_or(0);
        let used: std::collections::BTreeSet<usize> = d.frames.iter().map(|f| f.page).collect();
        let mut pages: Vec<Option<(egui::TextureHandle, f64, f64)>> = vec![None; n_pages.max(1)];
        for p in used {
            if p < pages.len() {
                pages[p] = self.deck_page_tex(&ctx, p);
            }
        }
        let acts = strip(ui, &pal, d, self.deck_sel, &pages);
        let mut present = None;
        for a in acts {
            match a {
                StripAct::Select(i) => self.deck_sel = Some(i),
                StripAct::Move(from, to) => {
                    let at = move_frame(&mut d.frames, from, to);
                    self.deck_sel = Some(at);
                }
                StripAct::Duplicate(i) => {
                    self.deck_sel = duplicate_frame(&mut d.frames, i);
                }
                StripAct::Remove(i) => {
                    if i < d.frames.len() {
                        d.frames.remove(i);
                        self.deck_sel = None;
                    }
                }
                StripAct::PresentFrom(i) => present = Some(i),
            }
        }
        present
    }
}

/// Las comprobaciones de --selftest de Deck: la tira, el recorrido, el PDF y la página web.
pub fn selftest_checks(fonts: &crate::text::FontDb) -> Vec<(String, bool)> {
    let mut out = vec![];
    // Reordenar y duplicar.
    let mk = |n: &str| DeckFrame { name: n.into(), ..Default::default() };
    let mut v = vec![mk("A"), mk("B"), mk("C"), mk("D")];
    let at = move_frame(&mut v, 0, 2);
    let order1: String = v.iter().map(|f| f.name.as_str()).collect();
    let at2 = move_frame(&mut v, 3, 0);
    let order2: String = v.iter().map(|f| f.name.as_str()).collect();
    let dup = duplicate_frame(&mut v, 1);
    let dup_name = v.get(2).map(|f| f.name.clone()).unwrap_or_default();
    let dup_again = duplicate_frame(&mut v, 2).and_then(|i| v.get(i).map(|f| f.name.clone())).unwrap_or_default();
    out.push((format!("Deck: la tira reordena (ABCD→{order1}→{order2}) y duplica una vista tras la original ({dup_name}; otra copia: {dup_again})"), at == 2 && order1 == "BCAD" && at2 == 0 && order2 == "DBCA" && dup == Some(2) && dup_name == "B (copia)" && dup_again == "B (copia)"));
    // El recorrido: vuelos y esperas.
    let mut d = Deck { frames: vec![DeckFrame { duration: 1.0, ..Default::default() }, DeckFrame { duration: 2.0, ..Default::default() }, DeckFrame { duration: 1.5, transition: crate::deck::Transition::Cut, ..Default::default() }], ..Default::default() };
    let (fl, all) = total_time(&d);
    d.auto_default = 4.0;
    let (fl2, all2) = total_time(&d);
    d.frames[1].auto = 10.0;
    let (_, all3) = total_time(&d);
    out.push((format!("Deck: el recorrido suma los vuelos ({fl:.1} s; un corte no cuenta) y, con avance automático en todas, las esperas ({all2:.1} s, con una de 10 s: {all3:.1} s)"), (fl - 2.0).abs() < 1e-9 && all == 0.0 && (fl2 - 2.0).abs() < 1e-9 && (all2 - 14.0).abs() < 1e-9 && (all3 - 20.0).abs() < 1e-9 && clock(75.0) == "1:15" && clock(3725.0) == "1:02:05" && total_text(&d).contains("recorrido de 0:20")));
    // El PDF: una página por vista, cada una con su imagen JPEG.
    let doc = crate::sample::sample_document();
    let (w, h) = doc.pages.first().map(|p| (p.w, p.h)).unwrap_or((595.0, 842.0));
    let deck = Deck { frames: vec![DeckFrame { name: "Todo".into(), cx: w / 2.0, cy: h / 2.0, w: w * 1.2, ..Default::default() }, DeckFrame { name: "Arriba".into(), cx: w / 2.0, cy: h * 0.25, w: w * 0.7, angle: -6.0, ..Default::default() }], ..Default::default() };
    let mut tab = crate::app::DocTab::new(doc, None);
    tab.doc.deck = Some(Box::new(deck.clone()));
    tab.relayout(fonts);
    let slide = |f: &DeckFrame, width: u32| -> Option<tiny_skia::Pixmap> {
        let hh = ((width as f64) / deck.aspect).round() as u32;
        let mut pm = tiny_skia::Pixmap::new(width, hh)?;
        pm.fill(tiny_skia::Color::from_rgba8(17, 17, 17, 255));
        let r = Rect::from_min_size(Pos2::ZERO, Vec2::new(width as f32, hh as f32));
        let c = crate::render::Ctx { doc: &tab.doc, fonts, layouts: &tab.layouts, outline: false, draft: false, page_number: std::cell::Cell::new(Some(1)), grid: None, stitches: false };
        crate::render::render_page(&c, &tab.doc.pages[0], &mut pm, Cam::of(f).to_screen(r, deck.aspect), true);
        Some(pm)
    };
    let imgs: Vec<_> = deck.frames.iter().filter_map(|f| slide(f, 640)).collect();
    let mut jpegs = vec![];
    for pm in &imgs {
        if let Ok(j) = crate::export::jpeg(pm, 85) {
            jpegs.push((j, pm.width(), pm.height()));
        }
    }
    let pdf = slides_pdf(&jpegs, 960.0, 540.0, "Prueba");
    let text = String::from_utf8_lossy(&pdf).to_string();
    // The two slides differ (the second is turned), and the PDF is well formed: a header, two pages,
    // a cross-reference table whose first entry points at object 1.
    let differ = imgs.len() == 2 && imgs[0].data() != imgs[1].data();
    let startxref: usize = text.rsplit("startxref\n").next().and_then(|t| t.lines().next()).and_then(|l| l.parse().ok()).unwrap_or(0);
    let xref_ok = pdf.get(startxref..startxref + 4) == Some(b"xref");
    // The table is plain text at the end (the pictures before it are not).
    let tail = pdf.get(startxref..).map(|b| String::from_utf8_lossy(b).to_string()).unwrap_or_default();
    let first_off: usize = tail.lines().nth(3).and_then(|l| l.split_whitespace().next()).and_then(|o| o.parse().ok()).unwrap_or(0);
    let obj1 = pdf.get(first_off..first_off + 7) == Some(b"1 0 obj");
    out.push((format!("Deck: el PDF de diapositivas tiene una página por vista con su imagen, su tabla de referencias es correcta y las dos vistas se dibujan distintas ({} bytes)", pdf.len()), jpegs.len() == 2 && pdf.starts_with(b"%PDF-1.4") && text.matches("/Type /Page ").count() == 2 && text.contains("/Count 2") && text.matches("/DCTDecode").count() == 2 && differ && xref_ok && obj1 && pdf.ends_with(b"%%EOF\n")));
    // La página web: toques, notas, avance automático y barra de progreso.
    let mut d2 = deck.clone();
    d2.frames[0].notes = "Dar la bienvenida".into();
    d2.auto_default = 5.0;
    d2.html_notes = true;
    let page = crate::deck::html(&tab, &d2);
    // Left in the temporary folder, to be opened in a browser.
    let _ = std::fs::write(std::env::temp_dir().join("deck-prueba.html"), &page);
    let no_notes = crate::deck::html(&tab, &Deck { html_notes: false, ..d2.clone() });
    out.push(("Deck: la página web lleva los gestos de deslizar, el avance automático por omisión, la barra de progreso y las notas solo si se piden".into(), page.contains("touchstart") && page.contains("AUTO=5.000") && page.contains("id=\"prog\"") && page.contains("Dar la bienvenida") && !no_notes.contains("Dar la bienvenida") && page.contains("const F=[{cx:") && page.contains("MOUSE=true")));
    out
}
