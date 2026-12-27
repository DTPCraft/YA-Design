//! Deck, más herramientas: la consola del presentador (la vista de ahora, la siguiente, las notas y
//! el cronómetro), la vista general con todas las vistas, la pantalla negra y la pausa del avance
//! automático mientras se presenta; la tira de vistas con miniaturas que se reordenan arrastrando;
//! el recorrido total; y la exportación a PDF con una diapositiva por vista y las transiciones
//! propias del PDF.

use crate::app::App;
use crate::deck::{Deck, DeckFrame};
use crate::deckview::{Look, Texes};
use crate::theme::Pal;
use eframe::egui::{self, Color32, Pos2, Rect, RichText, Vec2};
use std::collections::HashMap;
use std::sync::Arc;

/// Con qué se dibujan las vistas: cada Lienzo dibujado (src/deckview.rs), el aspecto de cada vista
/// y su Lienzo.
pub struct Scene<'a> {
    pub texes: &'a HashMap<usize, Arc<Texes>>,
    pub looks: &'a [Look],
    pub pages: &'a [usize],
}

impl Scene<'_> {
    /// Un aspecto `look` del Lienzo `page` dibujado en `rect` sobre `bg`.
    pub fn draw(&self, p: &egui::Painter, rect: Rect, aspect: f64, look: &Look, page: usize, bg: Color32) {
        p.rect_filled(rect, 0.0, bg);
        let clipped = p.with_clip_rect(rect.intersect(p.clip_rect()));
        if let Some(t) = self.texes.get(&page) {
            crate::deckview::draw_look(&clipped, rect, look, aspect, t, 1.0);
        }
    }
    /// La vista `i` dibujada en `rect` sobre `bg`.
    pub fn view(&self, p: &egui::Painter, rect: Rect, aspect: f64, i: usize, bg: Color32) {
        match (self.looks.get(i), self.pages.get(i)) {
            (Some(l), Some(pg)) => self.draw(p, rect, aspect, l, *pg, bg),
            _ => {
                p.rect_filled(rect, 0.0, bg);
            }
        }
    }
}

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
    /// La presentación en una ventana propia, que siguen los Controles de esta (pedido del
    /// 24 de diciembre de 2026), si esa ventana está abierta y si está a pantalla completa.
    pub window: bool,
    pub open: bool,
    pub fullscreen: bool,
    /// La ventana de la presentación pasa al frente en el próximo fotograma (al abrirla, y con
    /// «Abrir presentación» si ya está abierta).
    pub focus: bool,
    /// El reloj detenido con «Pausar»: el tiempo que marcaba (pedido del 27 de diciembre de 2026,
    /// como en la página Control del archivo HTML).
    pub held: Option<f64>,
}

impl Default for ShowMore {
    fn default() -> Self {
        ShowMore { presenter: false, black: false, overview: false, paused: false, t0: -1.0, notes_size: 20.0, window: false, open: true, fullscreen: false, focus: true, held: None }
    }
}

impl ShowMore {
    /// Lo que marca el reloj en `now`.
    pub fn elapsed(&self, now: f64) -> f64 {
        self.held.unwrap_or(if self.t0 < 0.0 { 0.0 } else { now - self.t0 })
    }
    /// «Pausar» o «Continuar»: el avance automático y el reloj, detenidos o en marcha.
    pub fn toggle_pause(&mut self, now: f64) {
        if self.paused {
            if let Some(h) = self.held.take() {
                self.t0 = now - h;
            }
            self.paused = false;
        } else {
            self.held = Some(self.elapsed(now));
            self.paused = true;
        }
    }
    /// «Reiniciar reloj»: a cero (detenido si estaba en pausa).
    pub fn reset_clock(&mut self, now: f64) {
        self.t0 = now;
        if self.paused {
            self.held = Some(0.0);
        }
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

pub fn bg_color(d: &Deck) -> Color32 {
    Color32::from_rgb((d.background.r * 255.0) as u8, (d.background.g * 255.0) as u8, (d.background.b * 255.0) as u8)
}

/// Lo que se pidió en la consola o en la vista general.
#[derive(Clone, Debug, PartialEq)]
pub enum ShowAct {
    Next,
    Prev,
    /// La ventana de la presentación a pantalla completa, o de vuelta.
    ToggleFullscreen,
    /// La ventana de la presentación abierta de nuevo (si se cerró).
    Open,
    Jump(usize),
    Close,
    End,
    TogglePause,
    ResetTimer,
    NotesBigger,
    NotesSmaller,
    CloseOverview,
}

/// Un trozo de una fila de la consola: un texto, o un botón (su estilo: 0 normal, 1 el principal
/// en azul, 2 encendido en ámbar, 3 el de terminar, en rojo) con lo que pide y su ayuda.
enum Piece {
    Text(Arc<egui::Galley>),
    Button(String, u8, Option<ShowAct>, &'static str),
}

/// La consola del presentador (los Controles) sobre toda la ventana, dispuesta como la página
/// Control del archivo HTML (pedido del 27 de diciembre de 2026): la vista activa en ¾ del ancho,
/// tan grande como quepa en sus proporciones, y debajo, en dos filas centradas, su nombre, dónde
/// está, el reloj, «Pausar» y «Reiniciar reloj»; luego «Anterior», «Siguiente», «Abrir
/// presentación», «Pantalla completa» y «Terminar». En el ¼ restante, la vista anterior, la
/// siguiente debajo y las notas en todo el alto que queda (con barra de desplazamiento si no
/// caben).
#[allow(clippy::too_many_arguments)]
pub fn console(ctx: &egui::Context, screen: Rect, pal: &Pal, d: &Deck, title: &str, at: usize, now_look: &Look, scene: &Scene, more: &ShowMore, elapsed: f64, next_in: Option<f64>) -> Vec<ShowAct> {
    let mut acts = vec![];
    let n = d.frames.len();
    let at = at.min(n - 1);
    let f = &d.frames[at];
    let aspect = d.aspect.max(0.1);
    egui::Area::new(egui::Id::unique("deck-console")).order(egui::Order::Tooltip).fixed_pos(screen.min).show(ctx, |ui| {
        let (rect, _) = ui.allocate_exact_size(screen.size(), egui::Sense::hover());
        let p = ui.painter().clone();
        let ink = Color32::from_rgb(0xEE, 0xEE, 0xF0);
        let muted = Color32::from_rgb(0x9A, 0x9A, 0xA2);
        let line = egui::Stroke::new(1.0, Color32::from_white_alpha(36));
        p.rect_filled(rect, 0.0, Color32::from_rgb(0x16, 0x16, 0x18));
        // Two columns, three quarters and one, 18 points apart (as the page's grid).
        let body = Rect::from_min_max(rect.min + Vec2::new(18.0, 14.0), rect.max - Vec2::new(18.0, 14.0));
        let gap = 18.0;
        let left_w = ((body.width() - gap) * 0.75).floor();
        let left = Rect::from_min_size(body.min, Vec2::new(left_w, body.height()));
        let right = Rect::from_min_max(Pos2::new(left.right() + gap, body.top()), body.max);
        let prev = at.checked_sub(1).or_else(|| (d.loops && n > 1).then_some(n - 1));
        let next = (at + 1 < n).then_some(at + 1).or_else(|| (d.loops && n > 1).then_some(0));
        // The rows under the active view: its name, where it is (and when it moves on by
        // itself), the clock and the time of day, «Pausar» and «Reiniciar reloj»; then the
        // buttons.
        let plan = d.plan_minutes * 60.0;
        let tcol = if plan > 0.0 && elapsed > plan { Color32::from_rgb(0xFF, 0x6B, 0x5B) } else if plan > 0.0 && elapsed > plan * 0.85 { Color32::from_rgb(0xFF, 0xB8, 0x4D) } else { ink };
        let timer = if plan > 0.0 { format!("{} / {}", clock(elapsed), clock(plan)) } else { clock(elapsed) };
        let name = if f.name.trim().is_empty() { format!("Vista {}", at + 1) } else { f.name.trim().to_string() };
        let mut job = egui::text::LayoutJob::simple_singleline(name, crate::theme::semibold(20.0), ink);
        job.wrap = egui::text::TextWrapping::truncate_at_width(left_w * 0.46);
        let auto = f.auto > 0.0 || d.auto_default > 0.0;
        let state = if more.paused && auto && n > 1 {
            " · en pausa".to_string()
        } else if let Some(s) = next_in {
            format!(" · sigue en {} s", s.ceil() as i64)
        } else {
            String::new()
        };
        let hour = {
            let t = local_time();
            format!("{:02}:{:02}", t.0, t.1)
        };
        let row1 = vec![
            Piece::Text(p.layout_job(job)),
            Piece::Text(p.layout_no_wrap(format!("{} de {}{}", at + 1, n, state), egui::FontId::proportional(13.0), muted)),
            Piece::Text(p.layout_no_wrap(timer, egui::FontId::monospace(24.0), tcol)),
            Piece::Text(p.layout_no_wrap(hour, egui::FontId::proportional(14.0), muted)),
            Piece::Button(if more.paused { "Continuar".into() } else { "Pausar".into() }, if more.paused { 2 } else { 0 }, Some(ShowAct::TogglePause), "Detiene el reloj y el avance automático, o los sigue (A)"),
            Piece::Button("Reiniciar reloj".into(), 0, Some(ShowAct::ResetTimer), "El reloj a cero (R)"),
        ];
        let mut row2 = vec![
            Piece::Button("‹ Anterior".into(), 0, prev.map(|_| ShowAct::Prev), "Vista anterior (←)"),
            Piece::Button("Siguiente ›".into(), 1, next.map(|_| ShowAct::Next), "Vista siguiente (→)"),
        ];
        if more.window {
            row2.push(Piece::Button("Abrir presentación".into(), 0, Some(ShowAct::Open), "La ventana de la presentación, al frente (o abierta de nuevo si se cerró)"));
            row2.push(Piece::Button("Pantalla completa".into(), 0, Some(ShowAct::ToggleFullscreen), "La ventana de la presentación a pantalla completa, o como estaba (F)"));
        } else {
            row2.push(Piece::Button("Cerrar consola".into(), 0, Some(ShowAct::Close), "Solo las vistas (P)"));
        }
        row2.push(Piece::Button("Terminar".into(), 3, Some(ShowAct::End), "Termina la presentación (Esc)"));
        // Each row in lines centred under the view, 10 points apart, the next line where they
        // don't fit (as the page's rows wrap).
        let btn_font = egui::FontId::proportional(14.0);
        let width_of = |pc: &Piece| match pc {
            Piece::Text(g) => g.size().x,
            Piece::Button(label, ..) => p.layout_no_wrap(label.clone(), btn_font.clone(), ink).size().x + 32.0,
        };
        let split = |pieces: Vec<Piece>| -> Vec<Vec<(Piece, f32)>> {
            let mut lines: Vec<Vec<(Piece, f32)>> = vec![vec![]];
            let mut used = 0.0;
            for pc in pieces {
                let w = width_of(&pc);
                let last = lines.last_mut().expect("a line");
                if !last.is_empty() && used + 10.0 + w > left_w {
                    lines.push(vec![]);
                    used = 0.0;
                }
                let last = lines.last_mut().expect("a line");
                used += if last.is_empty() { w } else { 10.0 + w };
                last.push((pc, w));
            }
            lines
        };
        let rows = [split(row1), split(row2)];
        let line_h = 34.0;
        let rows_h: f32 = rows.iter().map(|r| r.len() as f32 * (line_h + 6.0)).sum();
        // The active view: as wide as its column, or as tall as the room left, its proportions
        // kept, centred.
        let label_h = 22.0;
        let room_h = (left.height() - label_h - rows_h).max(40.0);
        let (bw, bh) = if left_w / aspect as f32 > room_h { (room_h * aspect as f32, room_h) } else { (left_w, left_w / aspect as f32) };
        let cur_r = Rect::from_min_size(Pos2::new(left.center().x - bw / 2.0, left.top() + label_h), Vec2::new(bw, bh));
        p.text(Pos2::new(left.left(), left.top() + 8.0), egui::Align2::LEFT_CENTER, "Vista activa", egui::FontId::proportional(12.0), muted);
        scene.draw(&p, cur_r, aspect, now_look, scene.pages.get(at).copied().unwrap_or(f.page), bg_color(d));
        p.rect_stroke(cur_r, 6.0, egui::Stroke::new(2.0, pal.accent), egui::StrokeKind::Outside);
        // A click on it moves on.
        if ui.interact(cur_r, egui::Id::unique("deck-console-view"), egui::Sense::click()).clicked() {
            acts.push(ShowAct::Next);
        }
        let mut y = cur_r.bottom() + 6.0;
        for row in rows {
            for line in row {
                let total: f32 = line.iter().map(|(_, w)| *w).sum::<f32>() + 10.0 * line.len().saturating_sub(1) as f32;
                let mut x = left.center().x - total / 2.0;
                let mid = y + line_h / 2.0;
                for (pc, w) in line {
                    match pc {
                        Piece::Text(g) => {
                            let at_y = mid - g.size().y / 2.0;
                            p.galley(Pos2::new(x, at_y), g, ink);
                        }
                        Piece::Button(label, kind, act, tip) => {
                            let (fill, edge, text) = match kind {
                                1 => (pal.accent, pal.accent, Color32::WHITE),
                                2 => (Color32::from_rgb(0xFF, 0x9F, 0x0A), Color32::from_rgb(0xFF, 0x9F, 0x0A), Color32::from_rgb(0x1C, 0x1C, 0x1E)),
                                3 => (Color32::from_rgb(0x2C, 0x2C, 0x30), Color32::from_rgb(0xFF, 0x45, 0x3A), Color32::from_rgb(0xFF, 0x6B, 0x5B)),
                                _ => (Color32::from_rgb(0x2C, 0x2C, 0x30), Color32::from_rgb(0x3A, 0x3A, 0x40), ink),
                            };
                            let b = egui::Button::new(RichText::new(label).font(btn_font.clone()).color(text)).fill(fill).stroke(egui::Stroke::new(1.0, edge)).corner_radius(8.0).wrap_mode(egui::TextWrapMode::Extend);
                            let r = Rect::from_min_size(Pos2::new(x, mid - 16.0), Vec2::new(w, 32.0));
                            if ui.put(r, b).on_hover_text(tip).clicked() {
                                if let Some(a) = act {
                                    acts.push(a);
                                }
                            }
                        }
                    }
                    x += w + 10.0;
                }
                y += line_h + 6.0;
            }
        }
        // The one before and the one after, as large as fits in the column while the notes keep
        // some room, centred; each with its name under it.
        let small = |s: &str| p.layout_no_wrap(s.to_string(), egui::FontId::proportional(12.0), muted).size().y + 6.0;
        let notes_bar = 26.0;
        let labels = (small("Vista anterior") + small("1")) * 2.0;
        let room = right.height() - notes_bar - 60.0 - 12.0 * 3.0 - labels;
        let each_h = (right.width() / aspect as f32).min(room / 2.0).max(20.0);
        let each_w = each_h * aspect as f32;
        let mut y = right.top();
        let mut thumb = |ui: &mut egui::Ui, y: &mut f32, title: &str, which: Option<usize>, act: ShowAct, none: &str| {
            p.text(Pos2::new(right.left(), *y + 8.0), egui::Align2::LEFT_CENTER, title, egui::FontId::proportional(12.0), muted);
            let r = Rect::from_min_size(Pos2::new(right.center().x - each_w / 2.0, *y + 20.0), Vec2::new(each_w, each_h));
            match which.and_then(|i| d.frames.get(i).map(|vf| (i, vf))) {
                Some((i, vf)) => {
                    scene.view(&p, r, aspect, i, bg_color(d));
                    p.rect_stroke(r, 6.0, line, egui::StrokeKind::Outside);
                    if ui.interact(r, egui::Id::unique(("deck-console-thumb", title)), egui::Sense::click()).clicked() {
                        acts.push(act);
                    }
                    p.text(Pos2::new(right.left(), r.bottom() + 11.0), egui::Align2::LEFT_CENTER, format!("{}{}", i + 1, if vf.name.is_empty() { String::new() } else { format!(" · {}", vf.name) }), egui::FontId::proportional(12.0), muted);
                }
                None => {
                    p.rect_filled(r, 6.0, Color32::from_rgb(0x20, 0x20, 0x24));
                    p.rect_stroke(r, 6.0, line, egui::StrokeKind::Outside);
                    p.text(r.center(), egui::Align2::CENTER_CENTER, none, egui::FontId::proportional(13.0), muted);
                }
            }
            *y = r.bottom() + 26.0;
        };
        thumb(ui, &mut y, "Vista anterior", prev, ShowAct::Prev, "Es la primera");
        thumb(ui, &mut y, "Vista siguiente", next, ShowAct::Next, "Fin de la presentación");
        // The notes of the active view, in all the height left (scrolling when they don't fit).
        let notes_top = y + 8.0;
        p.text(Pos2::new(right.left(), notes_top), egui::Align2::LEFT_CENTER, "Notas", crate::theme::semibold(12.0), muted);
        let small_btn = |label: &str| egui::Button::new(RichText::new(label).size(13.0).color(ink)).fill(Color32::from_rgb(0x2C, 0x2C, 0x30)).stroke(egui::Stroke::new(1.0, Color32::from_rgb(0x3A, 0x3A, 0x40))).corner_radius(8.0).wrap_mode(egui::TextWrapMode::Extend);
        let r1 = Rect::from_min_size(Pos2::new(right.right() - 42.0, notes_top - 13.0), Vec2::new(42.0, 26.0));
        let r0 = Rect::from_min_size(Pos2::new(right.right() - 92.0, notes_top - 13.0), Vec2::new(42.0, 26.0));
        if ui.put(r0, small_btn("A−")).on_hover_text("Letra más pequeña").clicked() {
            acts.push(ShowAct::NotesSmaller);
        }
        if ui.put(r1, small_btn("A+")).on_hover_text("Letra más grande").clicked() {
            acts.push(ShowAct::NotesBigger);
        }
        let notes_r = Rect::from_min_max(Pos2::new(right.left(), notes_top + 18.0), Pos2::new(right.right(), right.bottom().max(notes_top + 78.0)));
        p.rect_filled(notes_r, 10.0, Color32::from_white_alpha(13));
        ui.scope_builder(egui::UiBuilder::new().max_rect(notes_r.shrink2(Vec2::new(16.0, 12.0))), |ui| {
            egui::ScrollArea::vertical().id_salt("deck-console-notes").auto_shrink([false, false]).show(ui, |ui| {
                if f.notes.trim().is_empty() {
                    ui.label(RichText::new("Esta vista no tiene notas.").size(more.notes_size).color(muted));
                } else {
                    ui.add(egui::Label::new(RichText::new(&f.notes).size(more.notes_size).color(ink)).wrap());
                }
            });
        });
        let _ = title;
    });
    acts
}

/// La hora del día (horas y minutos, la hora local del sistema), para el reloj de la consola,
/// como el de la página Control.
pub fn local_time() -> (u32, u32) {
    use std::ffi::c_int;
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    #[cfg(unix)]
    {
        use std::ffi::{c_char, c_long};
        // The C library's broken-down time (the same fields on macOS, iOS, Linux and Android).
        #[repr(C)]
        struct Tm {
            sec: c_int,
            min: c_int,
            hour: c_int,
            mday: c_int,
            mon: c_int,
            year: c_int,
            wday: c_int,
            yday: c_int,
            isdst: c_int,
            gmtoff: c_long,
            zone: *const c_char,
        }
        extern "C" {
            fn localtime_r(t: *const c_long, out: *mut Tm) -> *mut Tm;
        }
        let t = secs as c_long;
        let mut tm = Tm { sec: 0, min: 0, hour: 0, mday: 0, mon: 0, year: 0, wday: 0, yday: 0, isdst: 0, gmtoff: 0, zone: std::ptr::null() };
        // SAFETY: localtime_r reads the time given and writes only into `tm`, which is as large
        // as the library's own struct.
        if !unsafe { localtime_r(&t, &mut tm) }.is_null() {
            return (tm.hour.clamp(0, 23) as u32, tm.min.clamp(0, 59) as u32);
        }
    }
    #[cfg(windows)]
    {
        #[repr(C)]
        struct Tm {
            sec: c_int,
            min: c_int,
            hour: c_int,
            mday: c_int,
            mon: c_int,
            year: c_int,
            wday: c_int,
            yday: c_int,
            isdst: c_int,
        }
        extern "C" {
            fn _localtime64_s(out: *mut Tm, t: *const i64) -> c_int;
        }
        let mut tm = Tm { sec: 0, min: 0, hour: 0, mday: 0, mon: 0, year: 0, wday: 0, yday: 0, isdst: 0 };
        // SAFETY: _localtime64_s reads the time given and writes only into `tm`.
        if unsafe { _localtime64_s(&mut tm, &secs) } == 0 {
            return (tm.hour.clamp(0, 23) as u32, tm.min.clamp(0, 59) as u32);
        }
    }
    let day = secs.rem_euclid(86_400);
    ((day / 3600) as u32, ((day / 60) % 60) as u32)
}

/// La vista general: todas las vistas como miniaturas; un clic va a una.
pub fn overview(ctx: &egui::Context, screen: Rect, d: &Deck, at: usize, scene: &Scene) -> Vec<ShowAct> {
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
                            scene.view(pt, tr, aspect, i, bg_color(d));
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
/// `scene`: con qué se dibuja cada vista (sus capas, cada una con su zoom y su sitio).
pub fn strip(ui: &mut egui::Ui, pal: &Pal, d: &Deck, sel: Option<usize>, scene: &Scene) -> Vec<StripAct> {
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
                scene.view(p, tr, aspect as f64, i, bg_color(d));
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

/// Cómo llega el PDF a cada diapositiva: su transición (lo de dentro de /Trans: /S y sus opciones),
/// cuántos segundos dura y cuántos se queda antes de pasar sola (0: espera).
#[derive(Clone, Debug, PartialEq)]
pub struct SlideWay {
    pub trans: &'static str,
    pub secs: f64,
    pub stays: f64,
}

/// Un PDF con una página por imagen JPEG (`slides`: sus bytes y sus píxeles), de `page_w` × `page_h`
/// puntos, que se abre a pantalla completa y pasa de una a otra con las transiciones propias del PDF
/// (`ways`, una por diapositiva), las que cualquier lector de PDF sabe mostrar.
pub fn slides_pdf(slides: &[(Vec<u8>, u32, u32)], page_w: f64, page_h: f64, title: &str, ways: &[SlideWay]) -> Vec<u8> {
    let mut out: Vec<u8> = b"%PDF-1.5\n%\xE2\xE3\xCF\xD3\n".to_vec();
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
    // A presentation: it opens full screen, a page at a time, where readers play the
    // transitions (its title shown in the window).
    write_obj(&mut out, &mut offsets, b"<< /Type /Catalog /Pages 2 0 R /PageMode /FullScreen /PageLayout /SinglePage /ViewerPreferences << /NonFullScreenPageMode /UseNone /DisplayDocTitle true >> >>".to_vec());
    let kids: Vec<String> = pages_ids.iter().map(|i| format!("{i} 0 R")).collect();
    write_obj(&mut out, &mut offsets, format!("<< /Type /Pages /Count {n} /Kids [{}] >>", kids.join(" ")).into_bytes());
    let safe: String = title.chars().filter(|c| c.is_ascii_alphanumeric() || *c == ' ').collect();
    write_obj(&mut out, &mut offsets, format!("<< /Title ({}) /Producer (YA! Design) >>", safe.trim()).into_bytes());
    for (i, (jpeg, w, h)) in slides.iter().enumerate() {
        let id = 4 + i * 3;
        // Its transition (the first page has none to arrive by) and how long it stays.
        let way = ways.get(i).map(|w| {
            let trans = if i == 0 { String::new() } else { format!(" /Trans << /Type /Trans {} /D {:.2} >>", w.trans, w.secs.clamp(0.0, 10.0)) };
            let dur = if w.stays > 0.0 { format!(" /Dur {:.2}", w.stays) } else { String::new() };
            format!("{trans}{dur}")
        }).unwrap_or_default();
        write_obj(&mut out, &mut offsets, format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {page_w:.2} {page_h:.2}] /Contents {} 0 R /Resources << /XObject << /Im0 {} 0 R >> >>{way} >>", id + 1, id + 2).into_bytes());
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

/// Cómo llega el PDF a cada vista: su transición propia del PDF más parecida, su duración y lo que
/// se queda (la suya, o la de toda la presentación) antes de pasar sola.
pub fn slide_ways(d: &Deck) -> Vec<SlideWay> {
    d.frames
        .iter()
        .map(|f| SlideWay { trans: f.transition.pdf(), secs: if f.transition == crate::deck::Transition::Cut { 0.0 } else { f.duration.max(0.0) }, stays: if f.auto > 0.0 { f.auto } else { d.auto_default.max(0.0) } })
        .collect()
}

impl App {
    /// Cada vista como una imagen de `width` píxeles de ancho (con el fondo de la presentación, sus
    /// capas con su zoom y su sitio), para el PDF y las pruebas.
    pub(crate) fn deck_slide_images(&self, width: u32) -> Vec<(tiny_skia::Pixmap, u32, u32)> {
        let Some(tab) = self.tab() else { return vec![] };
        let d = tab.doc.deck.as_deref().cloned().unwrap_or_default();
        let h = ((width as f64) / d.aspect.max(0.1)).round().max(2.0) as u32;
        d.frames.iter().filter_map(|f| self.deck_compose(&d, f, width, h).map(|pm| (pm, width.max(2), h.max(2)))).collect()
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
        Ok(slides_pdf(&slides, pw, pw / d.aspect.max(0.1), &tab.doc.title, &slide_ways(&d)))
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
            Ok(()) => self.notify("Presentación guardada como PDF: una página por vista, con sus transiciones a pantalla completa.", now),
            Err(e) => self.notify(format!("No se pudo guardar: {e}"), now),
        }
    }

    /// La tira de vistas de las opciones, con lo que se pida en ella aplicado a `d`.
    pub(crate) fn deck_strip_card(&mut self, ui: &mut egui::Ui, d: &mut Deck) -> Option<usize> {
        let pal = self.pal;
        let ctx = ui.ctx().clone();
        let last = self.tab().map(|t| t.doc.pages.len().saturating_sub(1)).unwrap_or(0);
        let pages: Vec<usize> = d.frames.iter().map(|f| f.page.min(last)).collect();
        let mut texes: HashMap<usize, Arc<Texes>> = HashMap::new();
        for p in &pages {
            if !texes.contains_key(p) {
                if let Some(t) = self.deck_texes(&ctx, *p, 1200.0) {
                    texes.insert(*p, t);
                }
            }
        }
        let looks = self.deck_looks(d);
        let scene = Scene { texes: &texes, looks: &looks, pages: &pages };
        let acts = strip(ui, &pal, d, self.deck_sel, &scene);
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
    // A Lienzo with two layers: the sample's, and one more with a square.
    let mut doc = crate::sample::sample_document();
    let (w, h) = doc.pages.first().map(|p| (p.w, p.h)).unwrap_or((595.0, 842.0));
    let extra = doc.new_id();
    let sq = doc.new_id();
    let mut layer = crate::model::Node::new(extra, "Cuadro", crate::model::Kind::Group);
    layer.children.push(crate::model::Node::new(sq, "Cuadro", crate::model::Kind::Shape(crate::model::ShapeData { geom: crate::model::Geom::Rect { w: w * 0.3, h: w * 0.3, r: 0.0, rc: None, ck: None }, fill: crate::model::Paint::Solid(crate::model::Rgba::hex(0xFF2D55)), stroke: crate::model::StrokeStyle::default(), xf: crate::model::Xf::translate(w * 0.35, h * 0.4), frame: false })));
    if let Some(pg) = doc.pages.first_mut() {
        pg.layers.push(layer);
    }
    let first_layer = doc.pages.first().and_then(|p| p.layers.first()).map(|l| l.id).unwrap_or(0);
    let all = DeckFrame { name: "Todo".into(), cx: w / 2.0, cy: h / 2.0, w: w * 1.2, transition: crate::deck::Transition::Fade, auto: 5.0, ..Default::default() };
    // The second view: the sample's layer hidden, the square at 200 % and moved.
    let mut only = DeckFrame { name: "Cuadro".into(), cx: w / 2.0, cy: h / 2.0, w: w * 1.2, transition: crate::deck::Transition::Ink, ..Default::default() };
    only.layer_mut(first_layer, true).visible = false;
    let vl = only.layer_mut(extra, true);
    vl.zoom = 200.0;
    vl.dx = 20.0;
    let deck = Deck { frames: vec![all.clone(), only.clone()], ..Default::default() };
    let mut tab = crate::app::DocTab::new(doc, None);
    tab.doc.deck = Some(Box::new(deck.clone()));
    tab.relayout(fonts);
    // Views by layers: the square's transform (its zoom round its middle, then its move), a flight
    // halfway between 100 % and 200 %, and the two views drawn differently.
    let pg = &tab.doc.pages[0];
    let look_all = crate::deckview::look_of(&all, pg);
    let look_only = crate::deckview::look_of(&only, pg);
    let sq_xf = |l: &crate::deckview::Look| l.layers.iter().find(|(i, ..)| *i == extra).map(|(_, x, a)| (x.as_coeffs()[0], x.as_coeffs()[4], *a));
    let hidden = look_only.layers.iter().find(|(i, ..)| *i == first_layer).map(|(.., a)| *a) == Some(0.0) && look_all.layers.iter().all(|(.., a)| *a == 1.0);
    let zoomed = sq_xf(&look_only).is_some_and(|(k, _, _)| (k - 2.0).abs() < 1e-9) && sq_xf(&look_all).is_some_and(|(k, _, _)| (k - 1.0).abs() < 1e-9);
    let mid = crate::deckview::lerp_look(&look_all, &look_only, crate::deck::Cam::of(&only), 0.5);
    let half = sq_xf(&mid).is_some_and(|(k, _, _)| (k - 1.5).abs() < 1e-9) && mid.layers.iter().find(|(i, ..)| *i == first_layer).is_some_and(|(.., a)| (*a - 0.5).abs() < 1e-6);
    let imgs: Vec<_> = deck.frames.iter().filter_map(|f| crate::deckview::compose(&tab, fonts, &deck, f, 640, 360)).collect();
    let differ = imgs.len() == 2 && imgs[0].data() != imgs[1].data();
    // The square's red shows in the middle of the second view (at 200 %) and the zoom field of the
    // whole view reads 100 % for a view of the whole Lienzo.
    let red_mid = imgs.get(1).and_then(|pm| pm.pixel(320, 180)).is_some_and(|p| p.red() > 200 && p.green() < 90);
    let fit = crate::deck::DeckFrame { w: crate::deckview::fit_width(pg, deck.aspect), ..all.clone() };
    let z100 = (crate::deckview::view_zoom(&fit, pg, deck.aspect) - 100.0).abs() < 1e-9;
    out.push((format!("Deck: cada vista muestra sus capas (una oculta: {hidden}), cada una con su zoom (200 %: {zoomed}) y su sitio; un vuelo las lleva a medias (150 %: {half}); las vistas se dibujan distintas ({differ}), el cuadro rojo en el centro ({red_mid}); 100 % es todo el Lienzo ({z100})"), hidden && zoomed && half && differ && red_mid && z100));
    // The transitions: their names, each with the PDF's own nearest.
    let names: std::collections::BTreeSet<&str> = crate::deck::Transition::ALL.iter().map(|t| t.name()).collect();
    let new_ones = ["Giro 360°", "Rebote", "Temblor", "Desleído de tinta", "Trama de semitonos"].iter().all(|n| names.contains(n));
    let pdfs = crate::deck::Transition::ALL.iter().all(|t| t.pdf().starts_with("/S /"));
    out.push((format!("Deck: {} transiciones distintas, con Giro 360°, Rebote, Temblor, Desleído de tinta y Trama de semitonos ({new_ones}), cada una con su transición de PDF ({pdfs})", names.len()), names.len() == crate::deck::Transition::ALL.len() && names.len() >= 15 && new_ones && pdfs));
    // El PDF: una página por vista con su imagen, sus transiciones de PDF y su tiempo.
    let mut jpegs = vec![];
    for pm in &imgs {
        if let Ok(j) = crate::export::jpeg(pm, 85) {
            jpegs.push((j, pm.width(), pm.height()));
        }
    }
    let pdf = slides_pdf(&jpegs, 960.0, 540.0, "Prueba", &slide_ways(&deck));
    let text = String::from_utf8_lossy(&pdf).to_string();
    // Well formed: a header, two pages, a cross-reference table whose first entry is object 1.
    let startxref: usize = text.rsplit("startxref\n").next().and_then(|t| t.lines().next()).and_then(|l| l.parse().ok()).unwrap_or(0);
    let xref_ok = pdf.get(startxref..startxref + 4) == Some(b"xref");
    // The table is plain text at the end (the pictures before it are not).
    let tail = pdf.get(startxref..).map(|b| String::from_utf8_lossy(b).to_string()).unwrap_or_default();
    let first_off: usize = tail.lines().nth(3).and_then(|l| l.split_whitespace().next()).and_then(|o| o.parse().ok()).unwrap_or(0);
    let obj1 = pdf.get(first_off..first_off + 7) == Some(b"1 0 obj");
    let trans_ok = text.contains("/PageMode /FullScreen") && text.contains("/Trans << /Type /Trans /S /Dissolve /D 1.00 >>") && text.matches("/Trans <<").count() == 1 && text.contains("/Dur 5.00");
    out.push((format!("Deck: el PDF tiene una página por vista con su imagen, se abre a pantalla completa con transiciones de PDF y el tiempo de cada vista ({trans_ok}); su tabla de referencias es correcta ({} bytes)", pdf.len()), jpegs.len() == 2 && pdf.starts_with(b"%PDF-1.5") && text.matches("/Type /Page ").count() == 2 && text.contains("/Count 2") && text.matches("/DCTDecode").count() == 2 && trans_ok && xref_ok && obj1 && pdf.ends_with(b"%%EOF\n")));
    // La página web: Control (las vistas anterior, activa y siguiente, notas, reloj, abrir y pantalla
    // completa) y la presentación en otra ventana, enlazadas.
    let mut d2 = deck.clone();
    d2.frames[0].notes = "Dar la bienvenida".into();
    d2.auto_default = 5.0;
    let page = crate::deck::html(&tab, &d2);
    // Left in the temporary folder, to be opened in a browser.
    let _ = std::fs::write(std::env::temp_dir().join("deck-prueba.html"), &page);
    let control = ["function control()", "Vista anterior", "Vista activa", "Vista siguiente", "Abrir presentación", "Pantalla completa", "Reiniciar reloj", "id=\"notes\""].iter().all(|s| page.contains(s));
    let linked = page.contains("#presentacion") && page.contains("window.open(") && page.contains("send({k:'go'") && page.contains("opener.postMessage({k:'at'") && page.contains("requestFullscreen");
    let data = page.contains("Dar la bienvenida") && page.contains(&format!("\"{extra}\":[1,200.0,20.0,0.0]")) && page.contains(&format!("id=\"L{extra}\"")) && page.contains("\"auto\":5.0");
    let player = page.contains("touchstart") && page.contains("id=\"prog\"") && page.contains("function presentation()") && page.contains("case 8:") && page.contains("case 16:");
    out.push((format!("Deck: la página web abre Control ({control}) y la presentación en otra ventana enlazada ({linked}), con las capas de cada vista y las notas ({data}) y sus transiciones ({player})"), control && linked && data && player));
    out
}
