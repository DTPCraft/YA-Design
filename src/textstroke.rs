//! The letters' own stroke (Trazado on text): any character can have one, with every option of
//! the Trazado (its colour or gradient, width, dashes, ends, corners, inside, centred or outside,
//! more lines, patterns, variable width...) and its own opacity, blur and blend mode. It's part of
//! the character's format (`CharFmt::stroke`), so the text stays text: typed, styled and laid out
//! as before. Each letter carries its stroke out of the layout (`LGlyph::stroke`); the Lienzo
//! (render.rs, which PNG and print use too), PDF (pdfwrite.rs) and SVG (export.rs) draw it round the
//! letter's outline over the letters, as an object's stroke is drawn.
//!
//! It's edited with the Trazado panel itself: in the text tools' «Trazado» card (the chosen
//! characters, the chosen texts, or new text) and in the Trazado tool's stack, where a text's
//! «Trazado de las letras» comes before its frame's.

use crate::app::{App, DocTab};
use crate::model::*;
use crate::text::FrameLayout;
use crate::theme::Tip;
use eframe::egui;
use kurbo::{Affine, BezPath, Rect};
use std::cell::Cell;
use std::sync::Arc;

thread_local! {
    /// Set while the Trazado panel being drawn edits the letters' own stroke.
    static ON_LETTERS: Cell<bool> = const { Cell::new(false) };
}

/// Runs `add` with the Trazado panel editing the letters' own stroke (`on`) instead of the chosen
/// objects' stroke.
pub fn letters_scope<R>(on: bool, add: impl FnOnce() -> R) -> R {
    let before = ON_LETTERS.with(|s| s.replace(on));
    let out = add();
    ON_LETTERS.with(|s| s.set(before));
    out
}

/// Whether the Trazado panel being drawn edits the letters' own stroke.
pub fn on_letters() -> bool {
    ON_LETTERS.with(|s| s.get())
}

/// The letters of a frame that have a visible stroke, by stroke (in the order first met), each
/// letter's outline in the frame's own units.
pub fn outlines(fl: &FrameLayout) -> Vec<(Arc<TextStroke>, Vec<BezPath>)> {
    let mut out: Vec<(Arc<TextStroke>, Vec<BezPath>)> = vec![];
    for g in &fl.glyphs {
        let Some(ts) = g.stroke.as_ref().filter(|s| s.style.visible() && s.mix.opacity > 0.001) else { continue };
        let Some(p) = g.font.glyph_path(g.gid) else { continue };
        let mut b = crate::strokes::skia_to_bez(&p);
        b.apply_affine(crate::text::glyph_affine(Affine::IDENTITY, g));
        if b.elements().is_empty() {
            continue;
        }
        match out.iter_mut().find(|(s, _)| Arc::ptr_eq(s, ts) || **s == **ts) {
            Some((_, v)) => v.push(b),
            None => out.push((ts.clone(), vec![b])),
        }
    }
    out
}

/// The box round letters' outlines.
pub fn bounds(letters: &[BezPath]) -> Option<Rect> {
    letters.iter().filter(|l| !l.elements().is_empty()).map(kurbo::Shape::bounding_box).reduce(|a, b| a.union(b))
}

/// How far past its letters a frame's strokes may reach (frame units): their width outside the
/// outline (mitred corners as far as their limit lets them), arrowheads' and markers' room, and
/// their blur.
pub fn reach(fl: &FrameLayout) -> f64 {
    let mut seen: Vec<&Arc<TextStroke>> = vec![];
    let mut r: f64 = 0.0;
    for g in &fl.glyphs {
        let Some(ts) = g.stroke.as_ref().filter(|s| s.style.visible()) else { continue };
        if seen.iter().any(|s| Arc::ptr_eq(s, ts)) {
            continue;
        }
        seen.push(ts);
        let st = &ts.style;
        let peak = st.width_points().map(|p| p.iter().map(|w| w.w).fold(0.0f64, f64::max)).unwrap_or(1.0).max(1.0);
        let swing = if st.pattern != LinePattern::None { st.pattern.reach() * 2.0 * st.pattern_height.max(1.0) } else { 1.0 };
        let band = if st.lines.is_empty() { st.width * peak * swing } else { st.band_width() };
        let out = match st.align {
            StrokeAlign::Inside => 0.0,
            StrokeAlign::Outside => band,
            StrokeAlign::Center => band / 2.0,
        };
        let corner = if st.join == Join::Miter { st.miter.max(1.0) } else { 1.0 };
        let marks = if st.start_marker.is_some() || st.end_marker.is_some() || st.mid_marker.is_some() || st.motif.is_some() { st.width * 6.0 } else { 0.0 };
        r = r.max(out * corner + marks + ts.mix.blur as f64 * 3.0);
    }
    r
}

impl App {
    /// The letters' stroke being edited: the first chosen character's (or the chosen text's, or
    /// new text's); the blank one when they have none.
    pub(crate) fn letters_stroke(&self) -> TextStroke {
        self.current_char_fmt().stroke.map(|b| *b).unwrap_or_else(|| TextStroke { style: TextStroke::blank(), mix: Mix::default() })
    }

    /// Gives the chosen characters (or the chosen texts, or new text) the stroke `style` with its
    /// opacity, blur and blend mode `mix` (one step to undo while a control is being dragged).
    pub(crate) fn set_letters_stroke(&mut self, style: StrokeStyle, mix: Mix) {
        let kept = TextStroke::kept(style, mix);
        self.format_text_with("Trazado de las letras", &move |c| c.stroke = kept.clone(), true);
    }

    /// Whether the Trazado tool has the chosen text's letters chosen (rather than its frame or a
    /// stroke added over it).
    pub(crate) fn letters_chosen(&self) -> bool {
        let Some(n) = self.tab().and_then(|t| t.first_selected()) else { return false };
        matches!(n.kind, Kind::Text(_)) && self.look_sel == Some((n.id, crate::palettes::LookPick::Letters))
    }

    /// The text tools' «Trazado» card: the letters' own stroke (the chosen characters', or the
    /// chosen texts' or new text's) — its opacity, blur and blend mode (dimmed until it shows),
    /// then every option of the Trazado.
    pub(crate) fn letters_stroke_card(&mut self, ui: &mut egui::Ui) {
        let cur = self.letters_stroke();
        let mut m = cur.mix;
        ui.add_enabled_ui(cur.style.visible(), |ui| {
            let mut op = m.opacity * 100.0;
            if crate::theme::pslider(ui, "Opacidad", &mut op, 0.0..=100.0, " %", 0, false).changed() {
                m.opacity = (op / 100.0).clamp(0.0, 1.0);
            }
            crate::theme::pslider(ui, "Desenfoque", &mut m.blur, 0.0..=50.0, " pt", 1, false).tip("Difumina el trazado de las letras");
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Fusión").size(12.0));
                crate::theme::combo("letters-blend").width((ui.available_width() - 4.0).max(120.0)).height(360.0).selected_text(m.blend.name()).show_ui(ui, |ui| {
                    for b in crate::looks::LAYER_BLENDS {
                        ui.selectable_value(&mut m.blend, b, b.name());
                    }
                });
            });
        });
        m.blur = m.blur.max(0.0);
        if m != cur.mix {
            self.set_letters_stroke(cur.style.clone(), m);
        }
        ui.add_space(4.0);
        letters_scope(true, || self.panel_outline(ui));
    }

    /// YADESIGN_TEST=trazotexto: a text whose letters have three strokes (a gradient outside them,
    /// two lines, dashes) and a frame whose last word has a blurred one, the dashed letters chosen
    /// in the text (the text tool's options show no «Trazado» card then: the Trazado tool has the
    /// letters' stroke); the page is written to
    /// /tmp/formas-trazotexto.pdf, .svg and -export.png. =trazotextoherramienta: the Trazado tool
    /// with the first text chosen («Trazado de las letras» in its stack).
    pub(crate) fn text_stroke_test(&mut self) {
        use crate::tools::Tool;
        let test = std::env::var("YADESIGN_TEST").unwrap_or_default();
        if !test.starts_with("trazotexto") {
            return;
        }
        match self.frame_no {
            20 => {
                let tab = sample_tab(&self.fonts);
                let first = tab.doc.pages[0].layers.iter().flat_map(|l| l.children.iter()).find(|n| n.name == "Trazado").map(|n| n.id);
                self.set_persona(crate::app::Persona::Vector);
                self.docs.push(tab);
                self.active = self.docs.len() - 1;
                let Some(id) = first else { return };
                if test == "trazotexto" {
                    self.set_tool(Tool::ArtText);
                    if let Some(t) = self.tab_mut() {
                        let story = match t.doc.get(id).map(|n| &n.kind) {
                            Some(Kind::Text(td)) => td.story,
                            _ => return,
                        };
                        t.sel = vec![id];
                        t.text = Some(crate::app::TextEdit { node: id, story, caret: (0, 7), anchor: (0, 5) });
                    }
                } else {
                    self.set_tool(Tool::Outline);
                    if let Some(t) = self.tab_mut() {
                        t.sel = vec![id];
                    }
                }
            }
            40 if test == "trazotexto" => {
                let Some(tab) = self.tab() else { return };
                let pdf = crate::pdfwrite::vector_pdf(tab, &self.fonts, &[0], None, None);
                let svg = crate::export::svg_page(tab, 0);
                let ctx = crate::render::Ctx { doc: &tab.doc, fonts: &self.fonts, layouts: &tab.layouts, outline: false, draft: false, page_number: Cell::new(None), grid: None, stitches: false };
                let png = crate::render::render_page_image(&ctx, &tab.doc.pages[0], 2.0, false).and_then(|pm| pm.encode_png().ok());
                let ok = std::fs::write("/tmp/formas-trazotexto.pdf", &pdf).is_ok() && std::fs::write("/tmp/formas-trazotexto.svg", &svg).is_ok() && png.is_some_and(|b| std::fs::write("/tmp/formas-trazotexto-export.png", b).is_ok());
                println!("YADESIGN_TRAZOTEXTO: PDF {} bytes, SVG {} bytes, escritos {ok}", pdf.len(), svg.len());
            }
            _ => {}
        }
    }
}

/// The strokes the checks and the screenshots use: a gradient 6 pt outside the letters, two lines
/// (dark and blue), blue dashes with round ends, and an orange one blurred.
fn sample_strokes() -> [TextStroke; 4] {
    let grad = TextStroke { style: StrokeStyle { paint: Paint::Linear(Gradient::linear(Rgba::hex(0xFF375F), Rgba::hex(0x5E5CE6))), width: 6.0, align: StrokeAlign::Outside, ..TextStroke::blank() }, mix: Mix::default() };
    let lines = TextStroke { style: StrokeStyle { paint: Paint::Solid(Rgba::hex(0x1D1D1F)), width: 2.5, lines: vec![StrokeLine { color: Rgba::hex(0x0A84FF), width: 2.0, dash: vec![], gap: 2.0 }], line_gap: 2.0, ..TextStroke::blank() }, mix: Mix::default() };
    let dashes = TextStroke { style: StrokeStyle { paint: Paint::Solid(Rgba::hex(0x0A84FF)), width: 3.0, dash: vec![0.0, 2.0], cap: Cap::Round, ..TextStroke::blank() }, mix: Mix::default() };
    let blur = TextStroke { style: StrokeStyle { paint: Paint::Solid(Rgba::hex(0xFF9F0A)), width: 6.0, align: StrokeAlign::Outside, ..TextStroke::blank() }, mix: Mix { opacity: 0.9, blend: Blend::Normal, blur: 5.0 } };
    [grad, lines, dashes, blur]
}

/// A document with an artistic text «Trazado» (its letters stroked three ways) and a text frame
/// whose last word has a blurred stroke, laid out.
fn sample_tab(fonts: &crate::text::FontDb) -> DocTab {
    let nd = crate::sample::NewDoc { title: "Trazado del texto".into(), kind: DocKind::Vector, w: 595.0, h: 842.0, pages: 1, facing: false, margins: 36.0, columns: 1, gutter: 12.0, bleed: 0.0, dpi: 300.0, unit: Unit::Mm, color: ColorMode::Rgb, profile: None, transparent: false };
    let mut tab = DocTab::new(crate::sample::new_document(&nd), None);
    let [grad, lines, dashes, blur] = sample_strokes();
    let cf = |size: f64, c: u32| CharFmt { family: crate::text::DEFAULT_FAMILY.into(), style: "Bold".into(), size, color: Rgba::hex(c), ..CharFmt::default() };
    let mut p = Para::new("Trazado", "[Párrafo básico]", cf(130.0, 0xFFD60A), ParaFmt::default());
    for (a, b, s) in [(0, 3, &grad), (3, 5, &lines), (5, 7, &dashes)] {
        p.format_range(a, b, &|c| c.stroke = Some(Box::new(s.clone())));
    }
    let (mut n, _) = crate::sample::text_node(&mut tab.doc, "Trazado", 50.0, 80.0, 500.0, 170.0, vec![p], 1);
    if let Kind::Text(t) = &mut n.kind {
        t.kind = TextKind::Artistic;
    }
    tab.insert(0, n);
    let words = "Siguen siendo texto: se escriben y se editan con su desenfoque";
    let mut q = Para::new(words, "[Párrafo básico]", cf(34.0, 0x1D1D1F), ParaFmt::default());
    let from = words.chars().count() - "desenfoque".chars().count();
    q.format_range(from, words.chars().count(), &|c| c.stroke = Some(Box::new(blur.clone())));
    let (m, _) = crate::sample::text_node(&mut tab.doc, "Marco", 50.0, 330.0, 480.0, 240.0, vec![q], 1);
    tab.insert(0, m);
    tab.relayout(fonts);
    tab
}

/// The checks of `--selftest`: the letters keep their own strokes out of the layout (and those
/// without one have none); the Lienzo draws them (a gradient outside the letters, two lines,
/// dashes, a blurred one); PDF writes them (the dashes as a dashed line, the gradient as a shading,
/// the blurred one as a picture) and SVG too (with its blur); a format with a stroke is saved and
/// read back, and an older one (with none) still reads.
pub fn self_checks(fonts: &crate::text::FontDb) -> Vec<(String, bool)> {
    let mut out = vec![];
    let tab = sample_tab(fonts);
    let find = |name: &str| tab.doc.pages[0].layers.iter().flat_map(|l| l.children.iter()).find(|n| n.name == name).map(|n| n.id).unwrap_or(0);
    let (big, frame) = (find("Trazado"), find("Marco"));
    let story = |id: u64| match tab.doc.get(id).map(|n| &n.kind) {
        Some(Kind::Text(t)) => t.story,
        _ => 0,
    };
    let fl_of = |id: u64| tab.layouts.get(&story(id)).and_then(|l| l.frame(id));
    // The layout: every letter of «Trazado» keeps its stroke, three different ones; the frame's
    // letters have none but those of its last word.
    let (stroked, kinds) = fl_of(big).map(|fl| (fl.glyphs.iter().filter(|g| g.stroke.is_some()).count(), outlines(fl).len())).unwrap_or((0, 0));
    let (plain, blurred) = fl_of(frame).map(|fl| (fl.glyphs.iter().filter(|g| g.stroke.is_none()).count(), fl.glyphs.iter().filter(|g| g.stroke.as_ref().is_some_and(|s| s.mix.blur > 0.0)).count())).unwrap_or((0, 0));
    out.push((format!("trazado del texto: {stroked} letras con trazado de tres clases ({kinds}); en el marco {plain} sin trazado y {blurred} con el desenfocado"), stroked == 7 && kinds == 3 && plain > 30 && blurred == 10));
    // The Lienzo: the gradient's ends, the blue of the lines and dashes, and the blurred orange,
    // each where the letters are.
    let ctx = crate::render::Ctx { doc: &tab.doc, fonts, layouts: &tab.layouts, outline: false, draft: false, page_number: Cell::new(None), grid: None, stitches: false };
    let pm = crate::render::render_page_image(&ctx, &tab.doc.pages[0], 1.0, false);
    let count = |pm: &tiny_skia::Pixmap, area: Rect, want: &dyn Fn(u8, u8, u8) -> bool| -> usize {
        let mut n = 0;
        for y in area.y0.max(0.0) as u32..(area.y1 as u32).min(pm.height()) {
            for x in area.x0.max(0.0) as u32..(area.x1 as u32).min(pm.width()) {
                let p = pm.pixel(x, y).map(|p| p.demultiply()).unwrap_or(tiny_skia::ColorU8::from_rgba(0, 0, 0, 0));
                if want(p.red(), p.green(), p.blue()) {
                    n += 1;
                }
            }
        }
        n
    };
    let top = Rect::new(40.0, 60.0, 560.0, 260.0);
    let low = Rect::new(40.0, 320.0, 560.0, 600.0);
    let (pinkish, blue, orange) = match &pm {
        Some(pm) => (count(pm, top, &|r, g, b| r > 180 && g < 120 && b > 60), count(pm, top, &|r, g, b| b > 200 && r < 90 && g > 90 && g < 170), count(pm, low, &|r, g, b| r > 220 && g > 120 && g < 190 && b < 90)),
        None => (0, 0, 0),
    };
    out.push((format!("trazado del texto en el Lienzo: degradado {pinkish} px, líneas y guiones azules {blue} px, desenfocado naranja {orange} px"), pinkish > 300 && blue > 300 && orange > 300));
    // PDF: the dashes as a dashed blue line with round ends, the gradient as a shading, the
    // blurred one as a picture.
    let pdf = crate::pdfwrite::vector_pdf(&tab, fonts, &[0], None, None);
    let mut text = String::from_utf8_lossy(&pdf).to_string();
    let mut from = 0;
    while let Some(at) = pdf[from..].windows(7).position(|w| w == b"stream\n").map(|p| p + from + 7) {
        let end = pdf[at..].windows(9).position(|w| w == b"endstream").map(|p| p + at).unwrap_or(pdf.len());
        if let Ok(body) = miniz_oxide::inflate::decompress_to_vec_zlib(&pdf[at..end]) {
            text.push_str(&String::from_utf8_lossy(&body));
        }
        // Past «endstream» (its «stream» isn't the next one's start).
        from = (end + 9).min(pdf.len());
    }
    let pdf_ok = (text.contains("0.039 0.518 1 RG") || text.contains("0.04 0.518 1 RG")) && text.contains("1 J") && text.contains("/ShadingType 2") && text.contains("/Subtype /Image");
    out.push((format!("trazado del texto en PDF: guiones, degradado y desenfoque escritos ({pdf_ok})"), pdf_ok));
    // SVG: the dashes as a stroke, the gradient, the second line's blue, the blur.
    let svg = crate::export::svg_page(&tab, 0);
    let svg_ok = svg.contains("stroke=\"#0A84FF\"") && svg.contains("stroke-dasharray") && svg.contains("linearGradient") && svg.contains("feGaussianBlur") && svg.contains("clip-path");
    out.push((format!("trazado del texto en SVG: trazo, guiones, degradado, recorte y desenfoque ({svg_ok})"), svg_ok));
    // Saved and read back; an older format, without one, reads as none.
    let [grad, ..] = sample_strokes();
    let cf = CharFmt { stroke: Some(Box::new(grad)), ..CharFmt::default() };
    let back: Option<CharFmt> = serde_json::to_string(&cf).ok().and_then(|j| serde_json::from_str(&j).ok());
    let old = serde_json::to_value(CharFmt::default()).ok().and_then(|mut v| {
        v.as_object_mut()?.remove("stroke");
        serde_json::from_value::<CharFmt>(v).ok()
    });
    let blank = TextStroke::kept(TextStroke::blank(), Mix::default()).is_none();
    out.push((
        format!("trazado del texto: se guarda y se lee ({}), un formato antiguo se lee sin trazado ({}), el vacío no se guarda ({blank})", back.as_ref() == Some(&cf), old.as_ref().is_some_and(|c| c.stroke.is_none())),
        back.as_ref() == Some(&cf) && old.is_some_and(|c| c.stroke.is_none()) && blank,
    ));
    out
}
