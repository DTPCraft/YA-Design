//! YA! Design's look: the same family as YA! Font (the person's font manager) — the system font,
//! macOS colours for the light and dark look, floating rounded cards with a soft shadow and a
//! hairline edge, neutral grey selections — and the controls a creative app needs (icon buttons,
//! segmented controls, compact number fields, colour chips) drawn to Apple's guidelines.

use eframe::egui::{self, Align2, Color32, CornerRadius, FontFamily, FontId, Pos2, Rect, Response, Sense, Shadow, Stroke, Ui, Vec2};

#[derive(Clone, Copy, PartialEq)]
pub struct Pal {
    pub dark: bool,
    pub accent: Color32,
    pub accent_soft: Color32,
    pub ink: Color32,
    pub muted: Color32,
    pub faint: Color32,
    pub line: Color32,
    /// The window background (toolbar, status bar, behind the cards).
    pub panel: Color32,
    /// The floating cards (tools, studio panels).
    pub card: Color32,
    pub hover: Color32,
    /// Selected rows and tools: neutral grey, as YA! Font shows its selection.
    pub sel: Color32,
    pub field: Color32,
    /// Behind the pages.
    pub pasteboard: Color32,
    pub warn: Color32,
    pub ok: Color32,
}

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

impl Pal {
    pub fn new(dark: bool) -> Pal {
        if dark {
            // macOS dark: content #1E1E1E, labels white 85 % / 55 %, separators white 10 %.
            let panel = Color32::from_rgb(0x1E, 0x1E, 0x1F);
            let accent = Color32::from_rgb(0x0A, 0x84, 0xFF);
            Pal {
                dark,
                accent,
                accent_soft: mix(panel, accent, 0.30),
                ink: Color32::from_rgb(0xE2, 0xE2, 0xE4),
                muted: Color32::from_rgb(0x9A, 0x9A, 0xA0),
                faint: Color32::from_rgb(0x62, 0x62, 0x68),
                line: Color32::from_rgb(0x34, 0x34, 0x37),
                panel,
                card: mix(panel, Color32::WHITE, 0.055),
                hover: mix(panel, Color32::WHITE, 0.10),
                sel: mix(panel, Color32::WHITE, 0.17),
                field: Color32::from_rgb(0x1F, 0x1F, 0x22),
                // The canvas: as dark as the window, so the lighter cards float on it.
                pasteboard: Color32::from_rgb(0x1A, 0x1A, 0x1B),
                warn: Color32::from_rgb(0xE8, 0x9A, 0x5A),
                ok: Color32::from_rgb(0x32, 0xD1, 0x5A),
            }
        } else {
            let panel = Color32::from_rgb(0xF4, 0xF4, 0xF6);
            let accent = Color32::from_rgb(0x00, 0x7A, 0xFF);
            Pal {
                dark,
                accent,
                accent_soft: mix(panel, accent, 0.16),
                ink: Color32::from_rgb(0x1D, 0x1D, 0x1F),
                muted: Color32::from_rgb(0x6E, 0x6E, 0x73),
                faint: Color32::from_rgb(0xAE, 0xAE, 0xB2),
                line: Color32::from_rgb(0xD9, 0xD9, 0xDE),
                panel,
                card: Color32::from_rgb(0xFF, 0xFF, 0xFF),
                hover: Color32::from_rgb(0xEA, 0xEA, 0xEE),
                sel: Color32::from_rgb(0xDE, 0xDE, 0xE3),
                field: Color32::WHITE,
                // The light canvas: a pale grey under the white cards.
                pasteboard: Color32::from_rgb(0xE2, 0xE2, 0xE7),
                warn: Color32::from_rgb(0xC0, 0x6A, 0x2B),
                ok: Color32::from_rgb(0x1E, 0x9E, 0x45),
            }
        }
    }

    pub fn visuals(&self) -> egui::Visuals {
        let mut v = if self.dark { egui::Visuals::dark() } else { egui::Visuals::light() };
        v.panel_fill = self.panel;
        v.window_fill = self.card;
        v.window_stroke = Stroke::new(1.0, self.line);
        v.window_corner_radius = CornerRadius::same(12);
        v.menu_corner_radius = CornerRadius::same(8);
        // Text fields sit a little below the card, with a hairline edge that is always visible;
        // the field being typed in gets a soft accent ring instead of a white outline (the same
        // colour marks selected text and chosen list rows, with readable text on it).
        v.extreme_bg_color = self.field;
        v.text_edit_bg_color = Some(self.field);
        v.faint_bg_color = self.hover;
        let focus = if self.dark { Color32::from_rgb(0x4C, 0x9A, 0xF5) } else { Color32::from_rgb(0x00, 0x62, 0xDB) };
        v.selection.bg_fill = if self.dark { mix(self.card, self.accent, 0.24) } else { mix(Color32::WHITE, self.accent, 0.20) };
        v.selection.stroke = Stroke::new(1.0, focus);
        v.hyperlink_color = self.accent;
        v.slider_trailing_fill = true;
        v.handle_shape = egui::style::HandleShape::Circle;
        v.window_shadow = Shadow { offset: [0, 8], blur: 28, spread: 0, color: Color32::from_black_alpha(if self.dark { 120 } else { 45 }) };
        v.popup_shadow = Shadow { offset: [0, 4], blur: 16, spread: 0, color: Color32::from_black_alpha(if self.dark { 110 } else { 40 }) };
        // Buttons and number fields: a quiet fill with an edge that reads in the dark look.
        let (fill, hover, press, border, border_hover) = if self.dark {
            (Color32::from_rgb(0x38, 0x38, 0x3D), Color32::from_rgb(0x42, 0x42, 0x47), Color32::from_rgb(0x4A, 0x4A, 0x50), Color32::from_rgb(0x55, 0x55, 0x5B), Color32::from_rgb(0x68, 0x68, 0x6F))
        } else {
            (Color32::WHITE, Color32::from_rgb(0xF6, 0xF6, 0xF8), Color32::from_rgb(0xE8, 0xE8, 0xEC), Color32::from_rgb(0xC4, 0xC4, 0xCA), Color32::from_rgb(0xAE, 0xAE, 0xB5))
        };
        for (w, f, b) in [(&mut v.widgets.inactive, fill, border), (&mut v.widgets.hovered, hover, border_hover), (&mut v.widgets.active, press, focus), (&mut v.widgets.open, press, border_hover)] {
            w.weak_bg_fill = f;
            w.bg_fill = f;
            w.bg_stroke = Stroke::new(1.0, b);
            w.corner_radius = CornerRadius::same(6);
            w.expansion = 0.0;
            w.fg_stroke = Stroke::new(1.0, self.ink);
        }
        v.widgets.inactive.bg_fill = if self.dark { Color32::from_rgb(0x3A, 0x3A, 0x3F) } else { Color32::from_rgb(0xDC, 0xDC, 0xE0) };
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, self.line);
        v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, self.ink);
        v.widgets.noninteractive.bg_fill = self.card;
        v.widgets.noninteractive.weak_bg_fill = self.card;
        v.widgets.noninteractive.corner_radius = CornerRadius::same(6);
        v
    }
}

/// The system's interface font (San Francisco on macOS, read in place), as YA! Font uses it; a
/// semibold cut for titles through the font's weight axis.
pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let candidates = ["/System/Library/Fonts/SFNS.ttf", "/System/Library/Fonts/HelveticaNeue.ttc", "C:\\Windows\\Fonts\\segoeui.ttf", "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"];
    for c in candidates {
        // The system's font is mapped, not read: only the pages the interface's text uses stay.
        if let Some(bytes) = crate::memoria::FileBytes::open(std::path::Path::new(c)) {
            let blob: std::sync::Arc<dyn AsRef<[u8]> + Send + Sync> = std::sync::Arc::new(bytes);
            fonts.font_data.insert("system".into(), std::sync::Arc::new(egui::FontData::from_blob(blob.clone(), 0)));
            let mut semi = egui::FontData::from_blob(blob, 0);
            semi.tweak.coords = egui::epaint::text::VariationCoords::new([(b"wght", 640.0)]);
            fonts.font_data.insert("system-semibold".into(), std::sync::Arc::new(semi));
            fonts.families.entry(FontFamily::Proportional).or_default().insert(0, "system".into());
            let mut semi_list = vec!["system-semibold".to_string()];
            semi_list.extend(fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default());
            fonts.families.insert(FontFamily::Name("semibold".into()), semi_list);
            break;
        }
    }
    if !fonts.families.contains_key(&FontFamily::Name("semibold".into())) {
        let p = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
        fonts.families.insert(FontFamily::Name("semibold".into()), p);
    }
    ctx.set_fonts(fonts);
}

pub fn semibold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("semibold".into()))
}

pub fn apply_style(ctx: &egui::Context, pal: &Pal) {
    ctx.set_theme(if pal.dark { egui::Theme::Dark } else { egui::Theme::Light });
    ctx.all_styles_mut(|s| {
        use egui::TextStyle;
        s.visuals = pal.visuals();
        s.spacing.button_padding = Vec2::new(8.0, 3.0);
        s.spacing.interact_size.y = 22.0;
        s.spacing.item_spacing = Vec2::new(6.0, 5.0);
        s.spacing.icon_width = 14.0;
        s.spacing.icon_width_inner = 9.0;
        s.spacing.combo_width = 110.0;
        s.spacing.slider_width = 120.0;
        s.spacing.menu_margin = egui::Margin::same(6);
        s.text_styles.insert(TextStyle::Body, FontId::proportional(13.0));
        s.text_styles.insert(TextStyle::Button, FontId::proportional(13.0));
        s.text_styles.insert(TextStyle::Small, FontId::proportional(11.0));
        s.text_styles.insert(TextStyle::Heading, semibold(17.0));
        s.text_styles.insert(TextStyle::Monospace, FontId::monospace(12.0));
        // Pop-up help shows once the pointer rests on a control and goes as soon as it moves
        // (`Tip`); moving on to the next control waits again instead of showing its help at once.
        s.interaction.tooltip_delay = TIP_DELAY;
        s.interaction.tooltip_grace_time = 0.0;
        s.interaction.show_tooltips_only_when_still = true;
        s.spacing.tooltip_width = TIP_WIDTH;
        s.animation_time = 0.12;
    });
}

/// How long the pointer rests on a control before its pop-up help shows.
pub const TIP_DELAY: f32 = 0.5;
/// The width pop-up help wraps at: four lines hold about 200 characters.
pub const TIP_WIDTH: f32 = 300.0;

/// Pop-up help (tooltips) by the person's rule: it shows when the pointer rests on the tool or
/// option, stays while the pointer keeps still, and goes as soon as the pointer moves or the tool
/// or option is chosen (a button pressed). egui alone keeps an open tooltip while the pointer
/// moves inside its control, so a frame with movement or a press shows none, and the next one
/// waits for the pointer to rest again.
pub trait Tip: Sized {
    fn tip(self, text: impl Into<egui::WidgetText>) -> Self;
}

impl Tip for Response {
    fn tip(self, text: impl Into<egui::WidgetText>) -> Self {
        if tips_hidden(&self.ctx) {
            if self.hovered() {
                // No more input may come once the pointer rests: look again when it has.
                self.ctx.request_repaint_after_secs(TIP_DELAY + 0.05);
            }
            return self;
        }
        self.on_hover_text(text)
    }
}

/// While the pointer moves or a button is down, no pop-up help shows.
pub fn tips_hidden(ctx: &egui::Context) -> bool {
    ctx.input(|i| i.pointer.delta().length_sq() > 0.01 || i.pointer.any_down() || i.pointer.any_pressed() || i.pointer.any_released())
}

/// The descriptions of a group of options, kept for its title's pop-up help: palettes show no
/// grey explanations any more (#F18), each one is the tooltip of the title of the group it's in.
#[derive(Clone, Default)]
struct NoteBook {
    pass: u64,
    /// The title the notes written now belong to.
    current: Option<egui::Id>,
    /// What each title's group wrote this pass (a group drawn this pass has an entry, even empty).
    now: std::collections::HashMap<egui::Id, Vec<String>>,
    /// What they wrote before (folded groups keep theirs).
    kept: std::collections::HashMap<egui::Id, Vec<String>>,
}

fn note_book<R>(ctx: &egui::Context, f: impl FnOnce(&mut NoteBook) -> R) -> R {
    let pass = ctx.cumulative_pass_nr();
    ctx.data_mut(|d| {
        let b = d.get_temp_mut_or_default::<NoteBook>(egui::Id::unique("theme-notes"));
        if b.pass != pass {
            let now = std::mem::take(&mut b.now);
            b.kept.extend(now);
            b.pass = pass;
            b.current = None;
        }
        f(b)
    })
}

/// A group's title: what is written with `note` from here on (until `notes_end`) is its pop-up
/// help. Returns the group that was open, for `notes_end`.
pub fn notes_begin(ui: &Ui, title: egui::Id) -> Option<egui::Id> {
    note_book(ui.ctx(), |b| {
        b.now.entry(title).or_default();
        b.current.replace(title)
    })
}

pub fn notes_end(ui: &Ui, before: Option<egui::Id>) {
    note_book(ui.ctx(), |b| b.current = before);
}

/// The pop-up help a group's title shows: what its group wrote (this pass, or the last time it
/// was open).
pub fn notes_of(ui: &Ui, title: egui::Id) -> Option<String> {
    note_book(ui.ctx(), |b| b.now.get(&title).or_else(|| b.kept.get(&title)).filter(|v| !v.is_empty()).map(|v| v.join("\n")))
}

/// A description in a palette: not shown as text but as the pop-up help of the title of the group
/// it's in (a section, a palette, the tool's options).
pub fn note(ui: &Ui, text: impl Into<String>) {
    let text = crate::keys::os(&text.into());
    note_book(ui.ctx(), |b| {
        if let Some(t) = b.current {
            let v = b.now.entry(t).or_default();
            if !v.contains(&text) {
                v.push(text);
            }
        }
    });
}

pub const CARD_RADIUS: u8 = 12;

/// YA! Font's floating card: soft shadow, fill and hairline edge.
pub fn paint_card(ui: &Ui, rect: Rect, pal: &Pal) {
    let p = ui.painter();
    let shadow = Shadow { offset: [0, 2], blur: 14, spread: 0, color: Color32::from_black_alpha(if pal.dark { 90 } else { 26 }) };
    p.add(shadow.as_shape(rect, CornerRadius::same(CARD_RADIUS)));
    p.rect_filled(rect, CornerRadius::same(CARD_RADIUS), pal.card);
    let edge = if pal.dark { Color32::from_white_alpha(22) } else { Color32::from_black_alpha(18) };
    p.rect_stroke(rect, CornerRadius::same(CARD_RADIUS), Stroke::new(1.0, edge), egui::StrokeKind::Inside);
}

/// A square icon button (tools, panel buttons). `on` draws it selected.
pub fn icon_button(ui: &mut Ui, pal: &Pal, icon: &str, size: f32, on: bool, tip: &str) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    if ui.is_rect_visible(rect) {
        let hovered = resp.hovered();
        if on {
            ui.painter().rect_filled(rect, CornerRadius::same(6), pal.sel);
        } else if hovered {
            ui.painter().rect_filled(rect, CornerRadius::same(6), pal.hover);
        }
        let col = if on { pal.ink } else if hovered { pal.ink } else { pal.muted };
        let isz = (size * 0.62).round().clamp(12.0, 22.0);
        crate::icons::paint(ui, icon, Rect::from_center_size(rect.center(), Vec2::splat(isz)), col);
    }
    let name = if tip.is_empty() { icon.to_string() } else { tip.lines().next().unwrap_or(tip).to_string() };
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, &name));
    if tip.is_empty() {
        resp
    } else {
        resp.tip(tip)
    }
}

/// A small text button with a hover fill, no border (toolbar style).
pub fn flat_button(ui: &mut Ui, pal: &Pal, text: &str, on: bool) -> Response {
    let font = FontId::proportional(13.0);
    let galley = ui.painter().layout_no_wrap(text.to_string(), font, pal.ink);
    let size = Vec2::new(galley.size().x + 16.0, 24.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    if ui.is_rect_visible(rect) {
        if on {
            ui.painter().rect_filled(rect, CornerRadius::same(6), pal.sel);
        } else if resp.hovered() {
            ui.painter().rect_filled(rect, CornerRadius::same(6), pal.hover);
        }
        ui.painter().galley(Pos2::new(rect.center().x - galley.size().x / 2.0, rect.center().y - galley.size().y / 2.0), galley, pal.ink);
    }
    resp
}

/// Which way a chevron points.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Dir {
    Up,
    Down,
    Left,
    Right,
}

/// The host system's chevron, drawn the way it draws its own: the thin, round-capped chevron of
/// macOS and iOS (SF Symbols), the lighter one of Windows (Fluent) and the heavier one of Linux
/// and Android (Adwaita and Material). `size` is the chevron's width across its arms.
pub fn chevron(p: &egui::Painter, c: Pos2, size: f32, dir: Dir, color: Color32) {
    let (stroke, depth) = if cfg!(any(target_os = "macos", target_os = "ios")) {
        (1.6, 0.5)
    } else if cfg!(windows) {
        (1.3, 0.5)
    } else {
        (1.9, 0.55)
    };
    let (half, d) = (size / 2.0, size * depth / 2.0);
    let pts = match dir {
        Dir::Down => [c + Vec2::new(-half, -d), c + Vec2::new(0.0, d), c + Vec2::new(half, -d)],
        Dir::Up => [c + Vec2::new(-half, d), c + Vec2::new(0.0, -d), c + Vec2::new(half, d)],
        Dir::Right => [c + Vec2::new(-d, -half), c + Vec2::new(d, 0.0), c + Vec2::new(-d, half)],
        Dir::Left => [c + Vec2::new(d, -half), c + Vec2::new(-d, 0.0), c + Vec2::new(d, half)],
    };
    let s = Stroke::new(stroke * (size / 9.0).clamp(0.55, 1.4), color);
    p.add(egui::Shape::line(pts.to_vec(), s));
    // Round caps and join, as the systems draw them.
    for q in pts {
        p.circle_filled(q, s.width / 2.0, color);
    }
}

/// The indicator of a pop-up menu, as the system draws it in its own pop-up buttons: the stacked
/// up and down chevrons of macOS, a single down chevron elsewhere. Used by every drop-down list.
pub fn combo_icon(ui: &Ui, rect: Rect, v: &egui::style::WidgetVisuals, _open: bool) {
    // One chevron down inside the box, as the font's style list has (asked for on 2026-12-23):
    // every list of the app the same.
    chevron(ui.painter(), rect.center(), 8.0, Dir::Down, v.fg_stroke.color);
}

/// A drop-down list with a single chevron inside its box ([`combo_icon`]). A chosen item's name
/// too long for the room left is cut short («…»), as the system's own pop-up buttons do, instead
/// of running past the card.
pub fn combo(id: impl std::hash::Hash + std::fmt::Debug) -> egui::ComboBox<'static> {
    egui::ComboBox::from_id_salt(id).icon(combo_icon).truncate()
}

/// The track of a group of related controls (the modes, the view options): a capsule a little
/// darker than the bar, with a hairline edge. Every group of
/// controls in YA! Design uses it.
pub fn capsule_track(p: &egui::Painter, r: Rect, pal: &Pal) {
    let radius = CornerRadius::same((r.height() / 2.0).round() as u8);
    let fill = if pal.dark { Color32::from_rgb(0x16, 0x16, 0x17) } else { Color32::from_rgb(0xE6, 0xE6, 0xEA) };
    p.rect_filled(r, radius, fill);
    let edge = if pal.dark { Color32::from_white_alpha(20) } else { Color32::from_black_alpha(22) };
    p.rect_stroke(r, radius, Stroke::new(1.0, edge), egui::StrokeKind::Inside);
}

/// The chosen item inside a capsule track: the accent (the chosen mode) or a raised neutral
/// knob (the chosen view and other options).
pub fn capsule_knob(p: &egui::Painter, r: Rect, pal: &Pal, accent: bool) {
    let radius = CornerRadius::same((r.height() / 2.0).round() as u8);
    if accent {
        p.rect_filled(r, radius, pal.accent);
    } else {
        p.add(Shadow { offset: [0, 1], blur: 3, spread: 0, color: Color32::from_black_alpha(if pal.dark { 70 } else { 35 }) }.as_shape(r, radius));
        p.rect_filled(r, radius, if pal.dark { Color32::from_rgb(0x4A, 0x4A, 0x4F) } else { Color32::WHITE });
    }
}

/// A hairline between two parts of one capsule (an icon and its chevron).
pub fn capsule_divider(p: &egui::Painter, x: f32, r: Rect, pal: &Pal) {
    let c = if pal.dark { Color32::from_white_alpha(34) } else { Color32::from_black_alpha(34) };
    p.line_segment([Pos2::new(x, r.top() + 6.0), Pos2::new(x, r.bottom() - 6.0)], Stroke::new(1.0, c));
}

/// The anchor of a resize: a small page with its eight reference points round it
/// and its centre; the chosen one filled, arrows from it to where the page grows. True when it
/// changed. `anchor` is (column, row), each 0..=2.
pub fn anchor_picker(ui: &mut Ui, pal: &Pal, anchor: &mut (u8, u8)) -> bool {
    match nine_points(ui, pal, *anchor, "Ancla: el contenido se queda en este punto") {
        Some(p) => {
            *anchor = p;
            true
        }
        None => false,
    }
}

/// The nine points of a box — its corners, the middles of its sides and its centre — on a small
/// page with no box round it, the chosen one filled in the accent: the content's anchor in the
/// document's setup and the reference point of «Posición y tamaño» are this same picker (asked
/// for on 2026-12-27: one design). `chosen` is (column, row), each 0..=2; `tip` each point's pop-up
/// help. Returns the point clicked when it's another.
pub fn nine_points(ui: &mut Ui, pal: &Pal, chosen: (u8, u8), tip: &str) -> Option<(u8, u8)> {
    let size = 66.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let page = rect.shrink(9.0);
    let p = ui.painter();
    p.rect_filled(page, CornerRadius::same(3), if pal.dark { Color32::from_gray(52) } else { Color32::from_gray(236) });
    p.rect_stroke(page, CornerRadius::same(3), Stroke::new(1.0, pal.faint), egui::StrokeKind::Inside);
    // Each point's id from this picker's own place (two pickers never share them).
    let base = ui.next_auto_id().with("nine-points");
    let mut picked = None;
    for row in 0..3u8 {
        for col in 0..3u8 {
            let c = egui::pos2(page.left() + page.width() * col as f32 / 2.0, page.top() + page.height() * row as f32 / 2.0);
            let hit = Rect::from_center_size(c, Vec2::splat(16.0));
            let resp = ui.interact(hit, base.with((col, row)), Sense::click());
            let on = chosen == (col, row);
            if on {
                ui.painter().circle_filled(c, 5.0, pal.accent);
            } else {
                ui.painter().circle_filled(c, 4.0, if resp.hovered() { pal.muted } else { pal.card });
                ui.painter().circle_stroke(c, 4.0, Stroke::new(1.2, pal.muted));
            }
            if resp.tip(tip).clicked() && !on {
                picked = Some((col, row));
            }
        }
    }
    picked
}

/// macOS segmented control in YA! Design's grouping style: options side by side in a capsule
/// track, the chosen one raised.
pub fn segmented<T: PartialEq + Copy>(ui: &mut Ui, pal: &Pal, value: &mut T, options: &[(T, &str)], width: f32) -> bool {
    let h = 24.0;
    let n = options.len().max(1) as f32;
    // Never wider than the room it is in (a card never grows past its sidebar); the labels get
    // smaller when the segments can't hold them.
    let width = width.min(ui.available_width()).max(30.0 * n);
    // Its segments' ids come from its own place in the layout: two controls with the same
    // options in sibling cards (which share `ui.id()`) no longer clash.
    let (rect, base) = ui.allocate_exact_size(Vec2::new(width, h), Sense::hover());
    capsule_track(ui.painter(), rect, pal);
    let w = rect.width() / n;
    let widest = options.iter().filter(|(_, l)| !l.starts_with("icon:")).map(|(_, l)| ui.painter().layout_no_wrap(l.to_string(), FontId::proportional(12.0), pal.ink).size().x).fold(0.0, f32::max);
    let size = if widest > w - 8.0 { (12.0 * (w - 8.0) / widest).max(9.0) } else { 12.0 };
    let mut changed = false;
    for (i, (v, label)) in options.iter().enumerate() {
        let r = Rect::from_min_size(Pos2::new(rect.left() + w * i as f32, rect.top()), Vec2::new(w, h)).shrink(2.0);
        let resp = ui.interact(r, base.id.with(("seg", i)), Sense::click());
        let on = *value == *v;
        if on {
            capsule_knob(ui.painter(), r, pal, false);
        } else if resp.hovered() {
            ui.painter().rect_filled(r, CornerRadius::same((r.height() / 2.0) as u8), pal.hover);
        }
        if let Some(icon) = label.strip_prefix("icon:") {
            let col = if on { pal.ink } else { pal.muted };
            crate::icons::paint(ui, icon, Rect::from_center_size(r.center(), Vec2::splat(15.0)), col);
        } else {
            ui.painter().text(r.center(), Align2::CENTER_CENTER, *label, FontId::proportional(size), if on { pal.ink } else { pal.muted });
        }
        if resp.clicked() && !on {
            *value = *v;
            changed = true;
        }
    }
    changed
}

/// Choices drawn as icons side by side in the app's capsule, each part the same size with its
/// icon the same size in it, its name as pop-up help (asked for on 2026-12-27: icons for the
/// stroke's corners, ends and place, and for a dimension's text). `options`: (value, icon, name).
/// `width` wide (`BOX_W` to line up with the rows' boxes). True when it changed.
pub fn icon_segmented<T: PartialEq + Copy>(ui: &mut Ui, pal: &Pal, value: &mut T, options: &[(T, &str, &str)], width: f32) -> bool {
    let h = BOX_H + 2.0;
    let n = options.len().max(1) as f32;
    let width = width.min(ui.available_width()).max(24.0 * n);
    let (rect, base) = ui.allocate_exact_size(Vec2::new(width, h), Sense::hover());
    capsule_track(ui.painter(), rect, pal);
    let w = rect.width() / n;
    let side = (h - 8.0).min(w - 8.0).max(10.0);
    let mut changed = false;
    for (i, (v, icon, name)) in options.iter().enumerate() {
        let r = Rect::from_min_size(Pos2::new(rect.left() + w * i as f32, rect.top()), Vec2::new(w, h)).shrink(2.0);
        let resp = ui.interact(r, base.id.with(("icon-seg", i)), Sense::click());
        let on = *value == *v;
        if on {
            capsule_knob(ui.painter(), r, pal, false);
        } else if resp.hovered() {
            ui.painter().rect_filled(r, CornerRadius::same((r.height() / 2.0) as u8), pal.hover);
        }
        crate::icons::paint(ui, icon, Rect::from_center_size(r.center(), Vec2::splat(side)), if on { pal.ink } else { pal.muted });
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), on, *name));
        if resp.tip(*name).clicked() && !on {
            *value = *v;
            changed = true;
        }
    }
    changed
}

/// An icon alone as a button (no box round it), BOX_H square: blue (the accent) while `on` (the
/// option it stands for is in use) or under the pointer, else the muted ink (asked for on
/// 2026-12-28 for the plot area's picture and its removal).
pub fn bare_icon(ui: &mut Ui, pal: &Pal, icon: &str, on: bool, tip: &str) -> Response {
    let (r, resp) = ui.allocate_exact_size(Vec2::splat(BOX_H), Sense::click());
    let lit = on || resp.hovered() || resp.is_pointer_button_down_on();
    crate::icons::paint(ui, icon, Rect::from_center_size(r.center(), Vec2::splat(17.0)), if lit { pal.accent } else { pal.muted });
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), on, tip));
    resp.tip(tip)
}

/// What the overflow check (YADESIGN_TEST=overflow) is looking at: the mode and what's open.
pub static OVERFLOW_AT: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
/// Cards, palettes and windows whose content ran past their right edge: where, which, and by
/// how many points (the most seen).
pub static OVERFLOWS: std::sync::Mutex<Vec<(String, String, f32)>> = std::sync::Mutex::new(Vec::new());

/// Notes that `what` (a card, a palette, a window) holds content `over` points wider than its
/// room: a row of buttons or a label that doesn't wrap. Only the overflow check reads the list.
pub fn note_overflow(what: &str, over: f32) {
    if over <= 1.5 {
        return;
    }
    let at = OVERFLOW_AT.lock().map(|s| s.clone()).unwrap_or_default();
    if at.is_empty() {
        return;
    }
    if let Ok(mut v) = OVERFLOWS.lock() {
        match v.iter_mut().find(|(a, w, _)| *a == at && w == what) {
            Some(e) => e.2 = e.2.max(over),
            None => v.push((at, what.to_string(), over)),
        }
    }
}

/// A group of options set apart in the tool options: a rounded card a
/// shade lighter than the panel, its title (and, when given, a checkbox that turns it on and off)
/// at the top. Returns what `add` returns, or None when the checkbox is off (the content is then
/// hidden).
pub fn section<R>(ui: &mut Ui, pal: &Pal, title: &str, switch: Option<&mut bool>, add: impl FnOnce(&mut Ui) -> R) -> Option<R> {
    let key = ui.scope_id().with(("section-open", title));
    let mut open = ui.data(|d| d.get_temp::<bool>(key)).unwrap_or(true);
    let reveal_key = egui::Id::unique("section-reveal");
    let reveal = ui.data(|d| d.get_temp::<String>(reveal_key)).is_some_and(|t| t == title);
    if reveal {
        open = true;
        ui.data_mut(|d| {
            d.insert_temp(key, true);
            d.remove::<String>(reveal_key);
        });
    }
    ui.add_space(3.0);
    in_place(ui, |ui| section_frame(pal)
        .show(ui, |ui| {
            if reveal {
                ui.scroll_to_cursor(Some(egui::Align::TOP));
            }
            ui.set_width(ui.available_width());
            let right = ui.max_rect().right();
            // The title row: the checkbox that turns it on and off (when it has one) before the
            // name, as Apple's apps put it, and, at the far right, the chevron that folds the
            // section away until it's clicked again.
            let (r, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 18.0), Sense::click());
            let name_x = if switch.is_some() { r.left() + CHECK_SIZE + 6.0 } else { r.left() };
            card_title(ui, title, Pos2::new(name_x, r.center().y), r.right() - 16.0 - name_x, pal.ink);
            chevron(ui.painter(), Pos2::new(r.right() - 6.0, r.center().y), 8.0, if open { Dir::Down } else { Dir::Right }, if resp.hovered() { pal.ink } else { pal.muted });
            let mut on = true;
            let mut on_switch = false;
            if let Some(sw) = switch {
                let sr = Rect::from_center_size(Pos2::new(r.left() + CHECK_SIZE / 2.0, r.center().y), Vec2::splat(CHECK_SIZE + 4.0));
                let sresp = toggle_in(ui, pal, sr, sw);
                on_switch = sresp.hovered() || sresp.clicked();
                on = *sw;
            }
            if resp.clicked() && !on_switch {
                open = !open;
                ui.data_mut(|d| d.insert_temp(key, open));
            }
            let notes = resp.id.with(title);
            let out = if on && open {
                ui.add_space(3.0);
                let before = notes_begin(ui, notes);
                let out = add(ui);
                notes_end(ui, before);
                note_overflow(title, ui.min_rect().right() - right);
                Some(out)
            } else {
                None
            };
            // Its description is the title's pop-up help.
            resp.tip(notes_of(ui, notes).unwrap_or_else(|| (if open { "Plegar" } else { "Desplegar" }).to_string()));
            out
        })
        .inner)
}

/// A card's title, its left end at `at`, in `room` points (up to its chevron): in 12-point type,
/// smaller (down to 10 points) when it's too long, and cut short («…») only if even that doesn't
/// fit.
fn card_title(ui: &Ui, title: &str, at: Pos2, room: f32, color: Color32) {
    let room = room.max(10.0);
    let full = ui.painter().layout_no_wrap(title.to_string(), semibold(12.0), color);
    let galley = if full.size().x <= room {
        full
    } else {
        let size = (12.0 * room / full.size().x).max(10.0);
        // Cut short even at 10 points: the overflow check hears of it.
        note_overflow(&format!("título «{title}»"), full.size().x * size / 12.0 - room);
        let mut job = egui::text::LayoutJob::simple_singleline(title.to_string(), semibold(size), color);
        job.wrap = egui::text::TextWrapping::truncate_at_width(room);
        ui.painter().layout_job(job)
    };
    ui.painter().galley(Pos2::new(at.x, at.y - galley.size().y / 2.0), galley, color);
}

/// Lays a card out where the cursor is, taking no more of `ui`'s width than there is: a card
/// whose content runs past its edge doesn't widen the cards after it.
fn in_place<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let room = ui.available_rect_before_wrap();
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(room).layout(*ui.layout()));
    let out = add(&mut child);
    let used = child.min_rect();
    ui.advance_cursor_after_rect(Rect::from_min_max(used.min, Pos2::new(used.max.x.min(room.right()), used.max.y)));
    out
}

/// The card every section of the sidebars is drawn in: a shade lighter than the sidebar, with a
/// hairline edge. Each one spans the sidebar's whole width, so they all line up.
pub fn section_frame(pal: &Pal) -> egui::Frame {
    let fill = if pal.dark { Color32::from_white_alpha(9) } else { Color32::from_black_alpha(9) };
    let edge = if pal.dark { Color32::from_white_alpha(14) } else { Color32::from_black_alpha(14) };
    egui::Frame::NONE.fill(fill).stroke(Stroke::new(1.0, edge)).corner_radius(10).inner_margin(egui::Margin { left: 10, right: 10, top: 8, bottom: 9 })
}

/// A section card whose title row folds it (the system's chevron at the right, pointing down
/// when open), remembered under `id`. Returns what `add` returns while it is open.
pub fn fold_section<R>(ui: &mut Ui, pal: &Pal, id: &str, title: &str, default_open: bool, add: impl FnOnce(&mut Ui) -> R) -> Option<R> {
    let key = ui.scope_id().with(("fold", id));
    let mut open = ui.data(|d| d.get_temp::<bool>(key)).unwrap_or(default_open);
    ui.add_space(3.0);
    in_place(ui, |ui| section_frame(pal)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let right = ui.max_rect().right();
            let (r, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 18.0), Sense::click());
            card_title(ui, title, r.left_center(), r.width() - 16.0, pal.ink);
            chevron(ui.painter(), Pos2::new(r.right() - 6.0, r.center().y), 8.0, if open { Dir::Down } else { Dir::Right }, if resp.hovered() { pal.ink } else { pal.muted });
            if resp.clicked() {
                open = !open;
                ui.data_mut(|d| d.insert_temp(key, open));
            }
            let notes = resp.id.with(title);
            let out = if open {
                ui.add_space(5.0);
                let before = notes_begin(ui, notes);
                let out = add(ui);
                notes_end(ui, before);
                note_overflow(title, ui.min_rect().right() - right);
                Some(out)
            } else {
                None
            };
            if let Some(t) = notes_of(ui, notes) {
                resp.tip(t);
            }
            out
        })
        .inner)
}

/// The checkbox drawn in a given place (over a row that answers clicks of its own: a section's
/// title row, which has one at most).
pub fn toggle_in(ui: &mut Ui, pal: &Pal, r: Rect, on: &mut bool) -> Response {
    // An id of its own place (sibling cards share `ui.id()`).
    let mut resp = ui.interact(r, ui.next_auto_id().with("section-switch"), Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, ui.is_enabled(), *on, ""));
    paint_check(ui, pal, Rect::from_center_size(r.center(), Vec2::splat(CHECK_SIZE)), *on, &resp);
    resp
}

/// The side of the checkbox's square.
pub const CHECK_SIZE: f32 = 14.0;

/// The app's checkbox, the one every on/off option uses: Apple's small rounded square, with a
/// hairline edge when off and filled with the accent colour, with a white tick, when on. Its name
/// (when it has one) sits at its right and answers clicks too.
pub struct Check<'a> {
    on: &'a mut bool,
    text: egui::WidgetText,
    mixed: bool,
}

impl<'a> Check<'a> {
    pub fn new(on: &'a mut bool, text: impl Into<egui::WidgetText>) -> Self {
        Check { on, text: text.into(), mixed: false }
    }
    /// Partly on (a dash instead of the tick): some of what it stands for is on and some isn't.
    pub fn mixed(mut self, mixed: bool) -> Self {
        self.mixed = mixed;
        self
    }
}

impl egui::Widget for Check<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let Check { on, text, mixed } = self;
        let gap = 6.0;
        let galley = (!text.is_empty()).then(|| text.into_galley(ui, None, (ui.available_width() - CHECK_SIZE - gap).max(10.0), egui::TextStyle::Body));
        let text_size = galley.as_ref().map(|g| g.size()).unwrap_or(Vec2::ZERO);
        let w = CHECK_SIZE + if galley.is_some() { gap + text_size.x } else { 0.0 };
        let h = text_size.y.max(ui.spacing().interact_size.y);
        let (rect, mut resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click());
        if resp.clicked() {
            *on = !*on;
            resp.mark_changed();
        }
        let label = galley.as_ref().map(|g| g.text().to_string()).unwrap_or_default();
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, ui.is_enabled(), *on, &label));
        if ui.is_rect_visible(rect) {
            let pal = Pal::new(ui.visuals().dark_mode);
            let square = Rect::from_center_size(Pos2::new(rect.left() + CHECK_SIZE / 2.0, rect.center().y), Vec2::splat(CHECK_SIZE));
            paint_check(ui, &pal, square, *on || mixed, &resp);
            if mixed && !*on {
                // The tick gives way to a dash.
                let fill = if resp.is_pointer_button_down_on() { mix(pal.accent, Color32::BLACK, 0.18) } else { pal.accent };
                ui.painter().rect_filled(square.shrink(2.0), CornerRadius::same(2), fill);
                let y = square.center().y;
                ui.painter().line_segment([Pos2::new(square.left() + 4.0, y), Pos2::new(square.right() - 4.0, y)], Stroke::new(1.8, Color32::WHITE));
            }
            if let Some(g) = galley {
                let pos = Pos2::new(square.right() + gap, rect.center().y - g.size().y / 2.0);
                ui.painter().galley(pos, g, ui.visuals().text_color());
            }
        }
        resp
    }
}

/// `ui.checkbox`, drawn as the app's checkbox ([`Check`]).
pub fn checkbox(ui: &mut Ui, on: &mut bool, text: impl Into<egui::WidgetText>) -> Response {
    ui.add(Check::new(on, text))
}

/// The checkbox's square: off, the field colour with a hairline edge (darker under the pointer);
/// on, the accent colour (darker while pressed) with a white tick. A disabled one is dimmed by
/// its `Ui`, like every other control.
fn paint_check(ui: &Ui, pal: &Pal, r: Rect, on: bool, resp: &Response) {
    let p = ui.painter();
    let radius = CornerRadius::same(4);
    if on {
        let fill = if resp.is_pointer_button_down_on() { mix(pal.accent, Color32::BLACK, 0.18) } else { pal.accent };
        p.rect_filled(r, radius, fill);
        let pt = |x: f32, y: f32| Pos2::new(r.left() + x * r.width(), r.top() + y * r.height());
        p.add(egui::Shape::line(vec![pt(0.25, 0.52), pt(0.43, 0.70), pt(0.76, 0.30)], Stroke::new(1.8, Color32::WHITE)));
    } else {
        let (fill, edge, edge_hover) = if pal.dark {
            (Color32::from_rgb(0x2C, 0x2C, 0x30), Color32::from_rgb(0x5E, 0x5E, 0x64), Color32::from_rgb(0x7C, 0x7C, 0x84))
        } else {
            (Color32::WHITE, Color32::from_rgb(0xB0, 0xB0, 0xB6), Color32::from_rgb(0x8E, 0x8E, 0x95))
        };
        let fill = if resp.is_pointer_button_down_on() { mix(fill, pal.accent, 0.15) } else { fill };
        p.rect(r, radius, fill, Stroke::new(1.0, if resp.hovered() { edge_hover } else { edge }), egui::StrokeKind::Inside);
    }
}

/// A section title inside a card, YA! Font's style: small, muted, sentence case.
pub fn section_title(ui: &mut Ui, pal: &Pal, title: &str) {
    ui.add_space(2.0);
    ui.label(egui::RichText::new(title).font(semibold(11.5)).color(pal.muted));
}

/// What a palette shows with nothing to work on: a short muted line, and what to do as its
/// pop-up help.
pub fn empty_state(ui: &mut Ui, pal: &Pal, label: &str, tip: &str) {
    ui.label(egui::RichText::new(label).size(11.0).color(pal.muted)).tip(crate::keys::os(tip));
}

/// `section_title` whose description is its pop-up help.
pub fn section_title_tip(ui: &mut Ui, pal: &Pal, title: &str, tip: &str) {
    ui.add_space(2.0);
    ui.label(egui::RichText::new(title).font(semibold(11.5)).color(pal.muted)).tip(tip);
}

/// A collapsible section header; returns whether it is open.
pub fn fold_header(ui: &mut Ui, pal: &Pal, id: &str, title: &str, default_open: bool) -> bool {
    let key = ui.scope_id().with(("fold", id));
    let mut open = ui.data(|d| d.get_temp::<bool>(key)).unwrap_or(default_open);
    let w = ui.available_width();
    // Sections are set apart by a hairline.
    ui.add_space(3.0);
    let (line, _) = ui.allocate_exact_size(Vec2::new(w, 1.0), Sense::hover());
    ui.painter().line_segment([line.left_center(), line.right_center()], Stroke::new(1.0, pal.line));
    ui.add_space(2.0);
    let (r, resp) = ui.allocate_exact_size(Vec2::new(w, 22.0), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(r, CornerRadius::same(5), pal.hover);
    }
    ui.painter().text(Pos2::new(r.left() + 4.0, r.center().y), Align2::LEFT_CENTER, title, semibold(12.0), pal.ink);
    chevron(ui.painter(), Pos2::new(r.right() - 7.0, r.center().y), 8.0, if open { Dir::Down } else { Dir::Right }, if resp.hovered() { pal.ink } else { pal.muted });
    if resp.clicked() {
        open = !open;
        ui.data_mut(|d| d.insert_temp(key, open));
    }
    // What's written below it while open is its pop-up help (until the next group's title).
    // (Drawn before them, it shows what they wrote the last time.)
    let notes = resp.id.with(title);
    if let Some(t) = notes_of(ui, notes) {
        resp.tip(t);
    }
    if open {
        notes_begin(ui, notes);
    }
    open
}

/// A labelled slider with its value field (brushes, adjustments, effects).
pub fn slider(ui: &mut Ui, label: &str, v: &mut f32, range: std::ops::RangeInclusive<f32>, suffix: &str) -> Response {
    pslider(ui, label, v, range, suffix, 1, false)
}

pub fn slider64(ui: &mut Ui, label: &str, v: &mut f64, range: std::ops::RangeInclusive<f64>, suffix: &str) -> Response {
    pslider(ui, label, v, range, suffix, 1, false)
}

/// Every slider of YA! Design: the name at the left
/// and the value at the right on one line (drag the value, or double-click it to type one), and
/// below, the card's whole width for a thin track filled up to a round white knob. A click on the
/// track sets the value there; `log` spaces it logarithmically (zoom). Returns the track's
/// response, marked changed when the value changed either way.
pub fn pslider<N: egui::emath::Numeric>(ui: &mut Ui, label: &str, v: &mut N, range: std::ops::RangeInclusive<N>, suffix: &str, decimals: usize, log: bool) -> Response {
    let w = ui.available_width().max(80.0);
    pslider_sized(ui, w, label, v, range, suffix, decimals, log)
}

/// [`pslider`] `width` points wide, for a row that holds other controls too.
#[allow(clippy::too_many_arguments)]
pub fn pslider_sized<N: egui::emath::Numeric>(ui: &mut Ui, width: f32, label: &str, v: &mut N, range: std::ops::RangeInclusive<N>, suffix: &str, decimals: usize, log: bool) -> Response {
    // In the tool options: the number field alone, at the right of its line, no slider (asked
    // for on 2026-12-27).
    if in_options_bar() {
        let speed = (range.end().to_f64() - range.start().to_f64()) / 400.0;
        let speed = if N::INTEGRAL { speed.max(0.05) } else { speed };
        return ui.allocate_ui_with_layout(Vec2::new(width, 22.0), egui::Layout::top_down(egui::Align::Min), |ui| right_num(ui, label, v, range, suffix, decimals, Some(speed))).inner;
    }
    ui.allocate_ui_with_layout(Vec2::new(width, 38.0), egui::Layout::top_down(egui::Align::Min), |ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        pslider_body(ui, width, label, v, range, suffix, decimals, log)
    })
    .inner
}

#[allow(clippy::too_many_arguments)]
fn pslider_body<N: egui::emath::Numeric>(ui: &mut Ui, w: f32, label: &str, v: &mut N, range: std::ops::RangeInclusive<N>, suffix: &str, decimals: usize, log: bool) -> Response {
    let (lo, hi) = (range.start().to_f64(), range.end().to_f64());
    let log = log && lo > 0.0 && hi > lo;
    let ink = ui.visuals().text_color();
    let mut changed = false;
    // The name, and the value: a number field like every other (it drags, takes typing with
    // units and has its arrows; 2026-12-26).
    ui.allocate_ui_with_layout(Vec2::new(w, 20.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
        if !label.is_empty() {
            ui.label(egui::RichText::new(label).size(12.0).color(ink));
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().interact_size.y = 20.0;
            let speed = (hi - lo) / 400.0;
            let dv = crate::units::Num::new(v).range(range.clone()).suffix(suffix).speed(if N::INTEGRAL { speed.max(0.05) } else { speed }).max_decimals(if N::INTEGRAL { 0 } else { decimals });
            if ui.add(dv).changed() {
                changed = true;
            }
        });
    });
    // The track and its knob.
    let (rect, mut resp) = ui.allocate_exact_size(Vec2::new(w, 16.0), Sense::click_and_drag());
    let to_t = |x: f64| -> f64 {
        let t = if log { (x.max(lo) / lo).ln() / (hi / lo).ln() } else if hi > lo { (x - lo) / (hi - lo) } else { 0.0 };
        t.clamp(0.0, 1.0)
    };
    let from_t = |t: f64| if log { lo * (hi / lo).powf(t) } else { lo + (hi - lo) * t };
    let (l, r) = (rect.left() + 7.0, rect.right() - 7.0);
    if resp.dragged() || resp.clicked() {
        if let Some(p) = resp.interact_pointer_pos() {
            let t = ((p.x - l) / (r - l).max(1.0)).clamp(0.0, 1.0) as f64;
            let mut nv = from_t(t);
            if N::INTEGRAL {
                nv = nv.round();
            }
            let nv = N::from_f64(nv.clamp(lo, hi));
            if nv.to_f64() != v.to_f64() {
                *v = nv;
                changed = true;
            }
        }
    }
    let dark = ui.visuals().dark_mode;
    let cy = rect.center().y;
    let x = l + (r - l) * to_t(v.to_f64()) as f32;
    let p = ui.painter();
    let track = if dark { Color32::from_white_alpha(46) } else { Color32::from_black_alpha(30) };
    let fill = if dark { Color32::from_white_alpha(170) } else { Color32::from_black_alpha(110) };
    p.rect_filled(Rect::from_min_max(Pos2::new(l, cy - 2.0), Pos2::new(r, cy + 2.0)), CornerRadius::same(2), track);
    p.rect_filled(Rect::from_min_max(Pos2::new(l, cy - 2.0), Pos2::new(x, cy + 2.0)), CornerRadius::same(2), fill);
    let rad = if resp.hovered() || resp.dragged() { 7.5 } else { 7.0 };
    p.add(Shadow { offset: [0, 1], blur: 4, spread: 0, color: Color32::from_black_alpha(90) }.as_shape(Rect::from_center_size(Pos2::new(x, cy), Vec2::splat(rad * 2.0 - 2.0)), CornerRadius::same(rad as u8)));
    p.circle(Pos2::new(x, cy), rad, Color32::WHITE, Stroke::new(0.5, Color32::from_black_alpha(50)));
    if changed {
        resp.mark_changed();
    }
    resp
}

/// The same track and knob alone, `width` points wide, for a slider whose value shows elsewhere
/// (the zoom). `t` goes from 0 to 1.
pub fn track_slider(ui: &mut Ui, t: &mut f32, width: f32) -> Response {
    let mut v = *t;
    let resp = ui.allocate_ui(Vec2::new(width, 16.0), |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        let (rect, mut resp) = ui.allocate_exact_size(Vec2::new(width, 16.0), Sense::click_and_drag());
        let (l, r) = (rect.left() + 7.0, rect.right() - 7.0);
        if resp.dragged() || resp.clicked() {
            if let Some(p) = resp.interact_pointer_pos() {
                v = ((p.x - l) / (r - l).max(1.0)).clamp(0.0, 1.0);
                resp.mark_changed();
            }
        }
        let dark = ui.visuals().dark_mode;
        let cy = rect.center().y;
        let x = l + (r - l) * v.clamp(0.0, 1.0);
        let p = ui.painter();
        p.rect_filled(Rect::from_min_max(Pos2::new(l, cy - 1.5), Pos2::new(r, cy + 1.5)), CornerRadius::same(2), if dark { Color32::from_white_alpha(46) } else { Color32::from_black_alpha(30) });
        p.rect_filled(Rect::from_min_max(Pos2::new(l, cy - 1.5), Pos2::new(x, cy + 1.5)), CornerRadius::same(2), if dark { Color32::from_white_alpha(170) } else { Color32::from_black_alpha(110) });
        p.add(Shadow { offset: [0, 1], blur: 3, spread: 0, color: Color32::from_black_alpha(80) }.as_shape(Rect::from_center_size(Pos2::new(x, cy), Vec2::splat(12.0)), CornerRadius::same(6)));
        p.circle(Pos2::new(x, cy), 6.5, Color32::WHITE, Stroke::new(0.5, Color32::from_black_alpha(40)));
        resp
    });
    *t = v;
    resp.inner
}

/// Checkerboard behind transparent colours.
pub fn checker(p: &egui::Painter, r: Rect, cell: f32) {
    p.rect_filled(r, 0.0, Color32::from_gray(250));
    let (nx, ny) = ((r.width() / cell).ceil() as i32, (r.height() / cell).ceil() as i32);
    for y in 0..ny {
        for x in 0..nx {
            if (x + y) % 2 == 1 {
                let c = Rect::from_min_size(Pos2::new(r.left() + x as f32 * cell, r.top() + y as f32 * cell), Vec2::splat(cell)).intersect(r);
                p.rect_filled(c, 0.0, Color32::from_gray(205));
            }
        }
    }
}

pub fn to_c32(c: crate::model::Rgba) -> Color32 {
    let [r, g, b, a] = c.to_u8();
    Color32::from_rgba_unmultiplied(r, g, b, a)
}

/// A colour chip (swatch); `none` draws the red slash of "no colour".
pub fn paint_chip(p: &egui::Painter, r: Rect, paint: &crate::model::Paint, radius: f32) {
    // Colours as the document in front shows them (a CMYK one as it will print).
    let screen_c32 = |c: crate::model::Rgba| to_c32(crate::colormgmt::screen(c));
    use crate::model::Paint;
    match paint {
        Paint::None => {
            p.rect_filled(r, radius, Color32::WHITE);
            p.line_segment([r.left_bottom() + Vec2::new(2.0, -2.0), r.right_top() + Vec2::new(-2.0, 2.0)], Stroke::new(1.6, Color32::from_rgb(0xE0, 0x30, 0x30)));
        }
        Paint::Solid(c) => {
            if c.a < 1.0 {
                checker(p, r, 4.0);
            }
            p.rect_filled(r, radius, screen_c32(*c));
        }
        Paint::Linear(g) => {
            let n = 24;
            for i in 0..n {
                let t0 = i as f32 / n as f32;
                let x0 = r.left() + r.width() * t0;
                let x1 = r.left() + r.width() * (i + 1) as f32 / n as f32;
                p.rect_filled(Rect::from_min_max(Pos2::new(x0, r.top()), Pos2::new(x1 + 0.5, r.bottom())), 0.0, screen_c32(g.color_at(t0)));
            }
        }
        other => {
            // A grid of samples: radial, conical, square and shaped gradients, meshes, patterns
            // and textures all show their character at chip size.
            let n = 10;
            let (cw, ch) = (r.width() / n as f32, r.height() / n as f32);
            for iy in 0..n {
                for ix in 0..n {
                    let c = other.sample((ix as f64 + 0.5) / n as f64, (iy as f64 + 0.5) / n as f64);
                    let cell = Rect::from_min_size(Pos2::new(r.left() + ix as f32 * cw, r.top() + iy as f32 * ch), Vec2::new(cw + 0.5, ch + 0.5));
                    p.rect_filled(cell, 0.0, screen_c32(c));
                }
            }
        }
    }
    // No border: the chip is its colour alone (the person asked for chips without an edge).
}

/// A number field: `$add` adds it (a [`crate::units::Num`] of `$v`, which brings its own stepper,
/// its look and its units since 2026-12-26); `$v` and `$range` are what it was written with.
macro_rules! num_field {
    ($ui:expr, $v:expr, $range:expr, $add:expr) => {{
        let __r = $add;
        let _ = $v;
        let _ = $range;
        __r
    }};
    ($ui:expr, $v:expr, $add:expr) => {{
        let __r = $add;
        let _ = $v;
        __r
    }};
}
pub(crate) use num_field;

// Rows that share the tool options' width: a name, a field or a button laid exactly as wide as
// its share, so nothing runs past the card (and the cards below don't widen with it).

/// The width of `text` in `size`-point type.
pub fn text_w(ui: &Ui, text: &str, size: f32) -> f32 {
    ui.painter().layout_no_wrap(text.to_string(), FontId::proportional(size), Color32::WHITE).size().x
}

/// A name in 12-point type, `w` points wide (its text at the left).
pub fn fit_label(ui: &mut Ui, w: f32, text: impl Into<egui::WidgetText>) -> Response {
    let h = ui.spacing().interact_size.y;
    ui.allocate_ui_with_layout(Vec2::new(w.max(1.0), h), egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.set_min_width(w.max(1.0));
        ui.add(egui::Label::new(text).truncate())
    })
    .inner
}

/// A setting as a number field on one line, its name before it (where a slider was; asked for on
/// 2026-12-24): the field with its steppers, its unit after the number.
pub fn num_row<N: egui::emath::Numeric>(ui: &mut Ui, label: &str, v: &mut N, range: std::ops::RangeInclusive<N>, suffix: &str, decimals: usize) -> Response {
    right_num(ui, label, v, range, suffix, decimals, None)
}

/// The width of every box in the options' rows: number fields, lists, a field with its list's
/// chevron, colour wells (asked for on 2026-12-27: all of them the same width and height, lined
/// up at the right of their line).
pub const BOX_W: f32 = 88.0;
/// Their height (the font's family and style lists' too).
pub const BOX_H: f32 = 22.0;

/// How wide a number field at the right of its line is (`num_row`, and the sliders of the tool
/// options, shown as number fields): a box.
pub const RIGHT_FIELD_W: f32 = BOX_W;

thread_local! {
    /// The width of each box of the row being laid out (`field_row_n`); 0: `BOX_W`.
    static ROW_BOX_W: std::cell::Cell<f32> = const { std::cell::Cell::new(0.0) };
}

/// The width of a box now: `BOX_W`, or a little less in a row of several boxes that wouldn't fit
/// otherwise (a palette kept inside the options card has less room).
pub fn box_w() -> f32 {
    let w = ROW_BOX_W.with(|c| c.get());
    if w > 0.0 {
        w
    } else {
        BOX_W
    }
}

/// A list (pop-up button) as wide as a box, for a row of the options: its chosen item cut short
/// («…») when it's longer, the whole of it in the list.
pub fn box_combo(id: impl std::hash::Hash + std::fmt::Debug) -> egui::ComboBox<'static> {
    combo(id).width(box_w())
}

/// A number field as wide as a box (`add` adds it).
pub fn box_num(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> Response) -> Response {
    fit_num(ui, box_w(), add)
}

/// The number field of a box that also holds its list's chevron (`presetfield::field_and_chevron`):
/// the box's width less the chevron's.
pub fn box_num_before_chevron(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> Response) -> Response {
    fit_num(ui, box_w() - crate::presetfield::CHEVRON_W - crate::presetfield::TIGHT, add)
}

/// A name and its number field at the right of the line (asked for on 2026-12-27: every number
/// field of the tool options lined up at the right), the field `RIGHT_FIELD_W` wide, the name in
/// what's left (cut short, whole on hover, when it doesn't fit). `speed`: how fast a drag changes
/// it (None: the field's own).
pub fn right_num<N: egui::emath::Numeric>(ui: &mut Ui, label: &str, v: &mut N, range: std::ops::RangeInclusive<N>, suffix: &str, decimals: usize, speed: Option<f64>) -> Response {
    ui.horizontal(|ui| {
        let gap = ui.spacing().item_spacing.x;
        let fw = RIGHT_FIELD_W.min((ui.available_width() * 0.6).max(40.0));
        let lw = (ui.available_width() - fw - gap).max(16.0);
        fit_label(ui, lw, egui::RichText::new(label).size(12.0));
        fit_num(ui, fw, |ui| {
            let mut n = crate::units::Num::new(v).range(range).suffix(suffix).max_decimals(if N::INTEGRAL { 0 } else { decimals });
            if let Some(s) = speed {
                n = n.speed(s);
            }
            ui.add(n)
        })
    })
    .inner
}

/// A name at the left of the line and what `add` adds (left to right, in its order) at its right
/// (asked for on 2026-12-27: the tool options' fields lined up at the right): where the controls
/// start comes from the width they took the frame before.
pub fn field_row<R>(ui: &mut Ui, label: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    field_row_n(ui, label, 1, add)
}

/// `field_row` whose controls are `boxes` boxes side by side: each `BOX_W` wide, or as wide as the
/// row allows when it's narrower (a palette kept inside the options card).
pub fn field_row_n<R>(ui: &mut Ui, label: &str, boxes: usize, add: impl FnOnce(&mut Ui) -> R) -> R {
    // Each row its own (two rows of one name in two sections, «Color» in Carácter and in Trazado,
    // took each other's width with the parent's id, which isn't unique).
    let key = ui.next_auto_id().with(("field-row", label));
    ui.horizontal(|ui| {
        let gap = ui.spacing().item_spacing.x;
        let room = ui.available_width();
        // The name as wide as it is (cut short when it would take more than half the line).
        let lw = (text_w(ui, label, 12.0) + 4.0).min((room * 0.55).max(40.0));
        fit_label(ui, lw, egui::RichText::new(label).size(12.0));
        // The room left, and how much of it the controls took the frame before (all of it the
        // first time: controls that fill the room keep filling it).
        let free = (room - lw - gap).max(0.0);
        let last: f32 = ui.data(|d| d.get_temp(key)).unwrap_or(free).min(free);
        if free - last > 0.5 {
            ui.add_space(free - last);
        }
        let start = ui.cursor().min.x;
        // Its boxes as wide as every other, or what the row leaves each of them.
        let n = boxes.max(1) as f32;
        let each = ((free - gap * (n - 1.0)) / n).floor().clamp(40.0, BOX_W);
        let before = ROW_BOX_W.with(|c| c.replace(each));
        let r = add(ui);
        ROW_BOX_W.with(|c| c.set(before));
        let used = (ui.min_rect().right() - start).max(0.0);
        if (used - last).abs() > 0.5 {
            ui.data_mut(|d| d.insert_temp(key, used));
            ui.ctx().request_repaint();
        }
        r
    })
    .inner
}

/// Three boxes side by side, each in the place of one part of a three-part segmented control as
/// wide as the line (their edges line up with its knob's): `add(ui, i, w)` adds the i-th, `w`
/// wide (asked for on 2026-12-27: the shadow's X, Y and opacity under «Uniforme», «Lineal» and
/// «Radial»).
pub fn thirds(ui: &mut Ui, mut add: impl FnMut(&mut Ui, usize, f32)) {
    let w = ui.available_width();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        ui.add_space(2.0);
        let each = ((w - 4.0 - 2.0 * 4.0) / 3.0).floor().max(30.0);
        for i in 0..3 {
            add(ui, i, each);
        }
    });
}

/// A number field `RIGHT_FIELD_W` wide (for `field_row`).
pub fn num_fixed<N: egui::emath::Numeric>(ui: &mut Ui, v: &mut N, range: std::ops::RangeInclusive<N>, suffix: &str, decimals: usize) -> Response {
    fit_num(ui, box_w(), |ui| ui.add(crate::units::Num::new(v).range(range).suffix(suffix).max_decimals(if N::INTEGRAL { 0 } else { decimals })))
}

thread_local! {
    /// While the tool options are drawn (asked for on 2026-12-27): their sliders show as number
    /// fields only, at the right of their line.
    static OPTIONS_BAR: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// While a field with its own list (a chevron in its box) is added: no ▲▼ of its own.
    static NO_STEPPER: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The tool options being drawn, from `begin` until it is dropped.
pub struct OptionsBar(bool);

impl OptionsBar {
    pub fn begin() -> OptionsBar {
        OptionsBar(OPTIONS_BAR.with(|c| c.replace(true)))
    }
}

impl Drop for OptionsBar {
    fn drop(&mut self) {
        OPTIONS_BAR.with(|c| c.set(self.0));
    }
}

/// Whether the tool options are being drawn (sliders there are number fields).
pub fn in_options_bar() -> bool {
    OPTIONS_BAR.with(|c| c.get())
}

/// Runs `f` with the number fields it adds without their ▲▼: a field whose box holds the chevron
/// of its own list has that list instead (asked for on 2026-12-27).
pub fn without_stepper<R>(f: impl FnOnce() -> R) -> R {
    let was = NO_STEPPER.with(|c| c.replace(true));
    let r = f();
    NO_STEPPER.with(|c| c.set(was));
    r
}

/// Whether the number fields being added have no ▲▼ (see `without_stepper`).
pub fn stepper_off() -> bool {
    NO_STEPPER.with(|c| c.get())
}

/// A number field (`add` adds it, as `num_field!` does) exactly `w` points wide: a value too long
/// for it gets smaller type (down to 9 points) instead of running past its room.
pub fn fit_num(ui: &mut Ui, w: f32, add: impl FnOnce(&mut Ui) -> Response) -> Response {
    let key = ui.next_auto_id().with("fit-num");
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w.max(1.0), ui.spacing().interact_size.y), Sense::hover());
    let usual = ui.style().text_styles.get(&egui::TextStyle::Button).map_or(13.0, |f| f.size);
    let size = ui.data(|d| d.get_temp::<f32>(key)).unwrap_or(usual).min(usual);
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(egui::Layout::centered_and_justified(egui::Direction::LeftToRight)));
    child.set_clip_rect(rect.expand(2.0).intersect(ui.clip_rect()));
    if size < usual {
        child.style_mut().text_styles.insert(egui::TextStyle::Button, FontId::proportional(size));
    }
    let r = add(&mut child);
    // The type for the next frame: the usual size when the value fits at it, else as large as
    // fits (the field's margins and stepper stay as they are).
    if let Some(need) = r.intrinsic_size().map(|s| s.x).filter(|x| x.is_finite() && *x > 0.0) {
        if !r.has_focus() {
            let bp = ui.spacing().button_padding.x;
            let pad = 2.0 * if stepper_off() { (bp - 2.0).max(4.0) } else { number_pad(bp) };
            let per_pt = (need - pad).max(1.0) / size;
            let fits = (((w - pad) / per_pt).clamp(9.0, usual) * 2.0).floor() / 2.0;
            if (fits - size).abs() > 0.01 {
                ui.data_mut(|d| d.insert_temp(key, fits));
                ui.ctx().request_repaint();
            }
        }
    }
    r
}

/// A button exactly `w` points wide whose name gets smaller type (down to 9 points) when it
/// doesn't fit.
pub fn fit_button(ui: &mut Ui, w: f32, text: &str) -> Response {
    let usual = ui.style().text_styles.get(&egui::TextStyle::Button).map_or(13.0, |f| f.size);
    let pad = 2.0 * ui.spacing().button_padding.x;
    let tw = text_w(ui, text, usual);
    let size = if tw + pad <= w { usual } else { (usual * (w - pad) / tw.max(1.0)).max(9.0) };
    ui.add_sized([w.max(1.0), ui.spacing().interact_size.y], egui::Button::new(egui::RichText::new(text).size(size)))
}

/// The width each of `n` fields (or buttons) gets on a line that also holds `names` (12-point
/// type), with `gap` between everything: the room left, shared equally.
pub fn share_w(ui: &Ui, names: &[&str], n: usize, gap: f32) -> f32 {
    let labels: f32 = names.iter().map(|t| text_w(ui, t, 12.0)).sum();
    let items = names.len() + n;
    ((ui.available_width() - labels - gap * items.saturating_sub(1) as f32) / n.max(1) as f32).floor().max(20.0)
}

/// The height of the option tiles (Graph's diagrams, Chart's charts, Pack's boxes...).
pub const OPTION_TILE_H: f32 = 52.0;

/// An option tile with its icon and name, the same in every mode: `w` wide, OPTION_TILE_H tall,
/// the chosen one in the accent. Returns its response (hover text set).
pub fn option_tile(ui: &mut Ui, pal: &Pal, w: f32, icon: &str, label: &str, on: bool, tip: &str) -> Response {
    let (r, resp) = ui.allocate_exact_size(Vec2::new(w, OPTION_TILE_H), Sense::click());
    let fill = if on {
        pal.sel
    } else if resp.hovered() {
        pal.hover
    } else {
        pal.field
    };
    ui.painter().rect_filled(r, 8.0, fill);
    if on {
        ui.painter().rect_stroke(r, 8.0, Stroke::new(1.5, pal.accent), egui::StrokeKind::Inside);
    }
    crate::icons::paint(ui, icon, Rect::from_center_size(r.center() - Vec2::new(0.0, 9.0), Vec2::splat(20.0)), if on { pal.accent } else { pal.ink });
    ui.painter().text(r.center() + Vec2::new(0.0, 15.0), egui::Align2::CENTER_CENTER, label, egui::FontId::proportional(10.5), pal.ink);
    resp.tip(tip)
}

/// The width of a number field's stepper (its ▲ ▼ inside the field's right edge).
pub(crate) const STEPPER_W: f32 = 13.0;

/// A number field's padding on each side, from the buttons' `pad`: a little less than theirs, plus
/// half the stepper (the value, centred, stays clear of the arrows on its right). Never less than
/// the stepper's column and its edge, so in menus too (their buttons' padding is smaller) the last
/// letters never go under the arrows (2026-12-26: «6 pt» showed «6 p»).
pub fn number_pad(pad: f32) -> f32 {
    ((pad - 2.0).max(4.0) + STEPPER_W / 2.0).max(STEPPER_W + 1.5)
}

/// Adds number field `dv` with room inside its right edge for its stepper (the value never goes
/// under the arrows). Its box is drawn as every list's and button's is, the same fill and edge as
/// the font's family and style (asked for on 2026-12-27: every box of the options alike); inside a
/// box that also holds its list's chevron it has no box of its own.
pub fn number_field(ui: &mut Ui, dv: egui::DragValue<'_>) -> Response {
    let pad = ui.spacing().button_padding;
    // (Without ▲▼, no room kept for them.)
    ui.spacing_mut().button_padding.x = if stepper_off() { (pad.x - 2.0).max(4.0) } else { number_pad(pad.x) };
    let r = ui.add(dv);
    ui.spacing_mut().button_padding = pad;
    r
}

/// How much a stepper's arrow adds: a whole one for counts and wide ranges, less for narrow
/// ones (×10 with ⇧, ÷10 with ⌥).
pub fn step_for(integral: bool, lo: f64, hi: f64, mods: egui::Modifiers) -> f64 {
    let base = if integral {
        1.0
    } else {
        let span = if lo.is_finite() && hi.is_finite() { hi - lo } else { f64::INFINITY };
        if span <= 1.0 {
            0.01
        } else if span <= 5.0 {
            0.05
        } else if span <= 20.0 {
            0.1
        } else {
            1.0
        }
    };
    let k = if mods.shift {
        10.0
    } else if mods.alt && !integral {
        0.1
    } else {
        1.0
    };
    base * k
}

/// The stepper of a number field (always there since 2026-12-26): ▲ and ▼ inside its right edge,
/// in a column of their own; a click on ▲ adds a step, on ▼ takes one (held down, it keeps going),
/// ⇧ makes the step ten times larger and ⌥ ten times smaller. The field itself still drags left
/// and right, takes typing (with units) and steps with the arrow keys. `get` reads the value and
/// `set` puts a new one. Returns the field's response, marked changed when an arrow changed it.
pub fn field_stepper(ui: &mut Ui, r: Response, integral: bool, lo: f64, hi: f64, get: &mut dyn FnMut() -> f64, set: &mut dyn FnMut(f64)) -> Response {
    let rect = r.rect;
    // Being typed in, the field is a text box: no arrows over the text; a field with its own
    // list (its chevron) has none either.
    if rect.width() < 30.0 || rect.height() < 12.0 || r.has_focus() || stepper_off() {
        return r;
    }
    let sr = Rect::from_min_max(egui::pos2(rect.right() - 1.0 - STEPPER_W, rect.top() + 1.0), egui::pos2(rect.right() - 1.0, rect.bottom() - 1.0));
    let id = r.id.with("stepper");
    let enabled = ui.is_enabled();
    let resp = ui.interact(sr, id, if enabled { Sense::click_and_drag() } else { Sense::hover() });
    let mut r = r;
    let vis = ui.visuals().clone();
    let p = ui.painter();
    let hover = resp.hover_pos();
    let up_half = |y: f32| y < sr.center().y;
    // Their column: a shade apart from the field, with a hairline at its left.
    let (col_fill, col_hover) = if vis.dark_mode { (Color32::from_rgb(0x42, 0x42, 0x48), Color32::from_rgb(0x4E, 0x4E, 0x55)) } else { (Color32::from_rgb(0xEE, 0xEE, 0xF2), Color32::from_rgb(0xE3, 0xE3, 0xE9)) };
    let corner = CornerRadius { nw: 0, sw: 0, ne: 5, se: 5 };
    p.rect_filled(sr, corner, col_fill);
    if let Some(q) = hover.filter(|_| enabled) {
        // The half under the pointer, lit.
        let half = if up_half(q.y) { Rect::from_min_max(sr.min, egui::pos2(sr.right(), sr.center().y)) } else { Rect::from_min_max(egui::pos2(sr.left(), sr.center().y), sr.max) };
        let c = if up_half(q.y) { CornerRadius { nw: 0, sw: 0, ne: 5, se: 0 } } else { CornerRadius { nw: 0, sw: 0, ne: 0, se: 5 } };
        p.rect_filled(half, c, col_hover);
    }
    p.line_segment([sr.left_top(), sr.left_bottom()], Stroke::new(1.0, vis.widgets.inactive.bg_stroke.color.gamma_multiply(0.8)));
    let ink = vis.text_color();
    let hot = vis.selection.stroke.color;
    // The host system's own chevrons (macOS's thin round ones, Windows' and Linux's), up and
    // down, in each half.
    let size = (STEPPER_W - 5.0).min(sr.height() * 0.42);
    for up in [true, false] {
        let c = egui::pos2(sr.center().x, if up { sr.top() + sr.height() * 0.29 } else { sr.top() + sr.height() * 0.71 });
        let on = enabled && hover.is_some_and(|q| up_half(q.y) == up);
        let col = if on && resp.is_pointer_button_down_on() {
            hot
        } else if on {
            ink
        } else {
            ink.gamma_multiply(0.7)
        };
        chevron(p, c, size, if up { Dir::Up } else { Dir::Down }, col);
    }
    if !enabled {
        return r;
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    // A press steps once; held down, it keeps stepping.
    let held_key = id.with("held");
    let now = ui.input(|i| i.time);
    let mut fire = resp.clicked();
    if resp.is_pointer_button_down_on() {
        let since: f64 = ui.data(|d| d.get_temp(held_key)).unwrap_or(now);
        if !ui.data(|d| d.get_temp::<f64>(held_key).is_some()) {
            ui.data_mut(|d| d.insert_temp(held_key, now));
        } else if now - since > 0.45 {
            fire = true;
            ui.data_mut(|d| d.insert_temp(held_key, now - 0.37));
        }
        ui.ctx().request_repaint();
    } else {
        ui.data_mut(|d| d.remove::<f64>(held_key));
    }
    if fire {
        if let Some(q) = resp.interact_pointer_pos().or(hover) {
            let mods = ui.input(|i| i.modifiers);
            let step = step_for(integral, lo, hi, mods);
            let cur = get();
            let mut nv = if up_half(q.y) { cur + step } else { cur - step };
            // Onto the step's grid, so the numbers stay round.
            nv = if integral { nv.round() } else { (nv / step).round() * step };
            let nv = nv.clamp(lo, hi);
            if (nv - cur).abs() > 1e-12 {
                set(nv);
                r.mark_changed();
            }
        }
    }
    r
}
