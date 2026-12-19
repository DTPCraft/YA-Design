//! Font mode's new tools, checked: the plain letters the checks and the captures draw, the checks
//! of --selftest and the YADESIGN_TEST=m2-font-… hooks that prepare each card for its screenshot.

use crate::app::{App, DocTab, Persona};
use crate::fontmode::new_font_document;
use crate::fontmore::*;
use crate::model::*;
use kurbo::{BezPath, Shape};

/// A closed polygon.
fn poly(pts: &[(f64, f64)]) -> BezPath {
    let mut b = BezPath::new();
    for (i, (x, y)) in pts.iter().enumerate() {
        if i == 0 {
            b.move_to((*x, *y));
        } else {
            b.line_to((*x, *y));
        }
    }
    b.close_path();
    b
}

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> BezPath {
    poly(&[(x0, y0), (x1, y0), (x1, y1), (x0, y1)])
}

fn ellipse(cx: f64, cy: f64, rx: f64, ry: f64) -> BezPath {
    kurbo::Ellipse::new((cx, cy), (rx, ry), 0.0).to_path(0.1)
}

/// An oval with an oval hole.
fn ring(cx: f64, cy: f64, rx: f64, ry: f64, ix: f64, iy: f64) -> BezPath {
    let mut b = ellipse(cx, cy, rx, ry);
    b.extend(ellipse(cx, cy, ix, iy).elements().iter().cloned());
    b
}

/// The letters of the plain font the checks draw, in font units (y up): their shapes and advance.
fn letter(c: char) -> Option<(Vec<BezPath>, f64)> {
    Some(match c {
        'H' => (vec![poly(&[(90.0, 0.0), (190.0, 0.0), (190.0, 320.0), (410.0, 320.0), (410.0, 0.0), (510.0, 0.0), (510.0, 700.0), (410.0, 700.0), (410.0, 400.0), (190.0, 400.0), (190.0, 700.0), (90.0, 700.0)])], 600.0),
        'I' => (vec![rect(100.0, 0.0, 200.0, 700.0)], 300.0),
        'O' => (vec![ring(300.0, 350.0, 260.0, 360.0, 160.0, 260.0)], 600.0),
        'A' => (vec![poly(&[(10.0, 0.0), (130.0, 0.0), (190.0, 160.0), (410.0, 160.0), (470.0, 0.0), (590.0, 0.0), (360.0, 700.0), (240.0, 700.0)])], 600.0),
        'V' => (vec![poly(&[(10.0, 700.0), (140.0, 700.0), (300.0, 170.0), (460.0, 700.0), (590.0, 700.0), (360.0, 0.0), (240.0, 0.0)])], 600.0),
        'E' => (vec![poly(&[(90.0, 0.0), (480.0, 0.0), (480.0, 90.0), (190.0, 90.0), (190.0, 300.0), (420.0, 300.0), (420.0, 390.0), (190.0, 390.0), (190.0, 610.0), (480.0, 610.0), (480.0, 700.0), (90.0, 700.0)])], 560.0),
        'U' => (vec![poly(&[(90.0, 700.0), (190.0, 700.0), (190.0, 100.0), (410.0, 100.0), (410.0, 700.0), (510.0, 700.0), (510.0, 0.0), (90.0, 0.0)])], 600.0),
        'N' => (vec![poly(&[(90.0, 0.0), (190.0, 0.0), (190.0, 520.0), (430.0, 0.0), (530.0, 0.0), (530.0, 700.0), (430.0, 700.0), (430.0, 180.0), (190.0, 700.0), (90.0, 700.0)])], 620.0),
        'a' => (vec![ring(260.0, 250.0, 220.0, 260.0, 110.0, 160.0)], 520.0),
        'e' => (vec![ring(270.0, 250.0, 230.0, 260.0, 120.0, 150.0)], 540.0),
        'o' => (vec![ring(270.0, 250.0, 230.0, 260.0, 120.0, 160.0)], 540.0),
        'i' => (vec![rect(80.0, 0.0, 170.0, 500.0), ellipse(125.0, 640.0, 55.0, 55.0)], 250.0),
        'u' => (vec![poly(&[(80.0, 0.0), (420.0, 0.0), (420.0, 500.0), (330.0, 500.0), (330.0, 90.0), (170.0, 90.0), (170.0, 500.0), (80.0, 500.0)])], 500.0),
        'n' => (vec![poly(&[(80.0, 0.0), (170.0, 0.0), (170.0, 410.0), (330.0, 410.0), (330.0, 0.0), (420.0, 0.0), (420.0, 500.0), (80.0, 500.0)])], 500.0),
        'f' => (vec![poly(&[(100.0, 0.0), (190.0, 0.0), (190.0, 400.0), (300.0, 400.0), (300.0, 470.0), (190.0, 470.0), (190.0, 560.0), (330.0, 560.0), (330.0, 640.0), (100.0, 640.0), (100.0, 470.0), (40.0, 470.0), (40.0, 400.0), (100.0, 400.0)])], 340.0),
        'l' => (vec![rect(80.0, 0.0, 170.0, 700.0)], 250.0),
        _ => return None,
    })
}

const LETTERS: &str = "HIOAVEUNaeiounfl";

/// A small font drawn with plain shapes: «HIOAVEUNaeiounfl».
pub fn sample_doc() -> Document {
    let mut doc = new_font_document("Prueba", LETTERS);
    for c in LETTERS.chars() {
        let Some((shapes, adv)) = letter(c) else { continue };
        let Some(fp) = doc.font.as_deref().cloned() else { continue };
        let Some(g) = glyph_of_char(&fp, c) else { continue };
        if let Some(pi) = page_of(&doc, &fp, g) {
            doc.pages[pi].w = adv;
        }
        for s in &shapes {
            put_path(&mut doc, g, s);
        }
    }
    doc
}

/// The place of a character's Lienzo in the document.
fn page_index(doc: &Document, c: char) -> Option<usize> {
    let fp = doc.font.as_deref()?;
    page_of(doc, fp, glyph_of_char(fp, c)?)
}

/// Where a character's drawing is: left bearing, right bearing, advance and the drawing's size.
fn bearings_of(doc: &Document, c: char) -> Option<(f64, f64, f64, f64, f64)> {
    let fp = doc.font.as_deref()?;
    let g = glyph_of_char(fp, c)?;
    let o = outline_of(doc, fp, g);
    if o.elements().is_empty() {
        return None;
    }
    let b = o.bounding_box();
    let adv = advance_of(doc, fp, g);
    Some((b.x0, adv - b.x1, adv, b.width(), b.height()))
}

fn bounds_of(doc: &Document, c: char) -> Option<kurbo::Rect> {
    let fp = doc.font.as_deref()?;
    let g = glyph_of_char(fp, c)?;
    let o = outline_of(doc, fp, g);
    (!o.elements().is_empty()).then(|| o.bounding_box())
}

fn near(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

/// The checks of --selftest for Font's new tools.
pub fn selftest_checks() -> Vec<(String, bool)> {
    let mut out = vec![];
    // Spacing: straight sides get the air, round and slanted ones less, drawings don't change.
    let mut doc = sample_doc();
    let before: Vec<Option<(f64, f64, f64, f64, f64)>> = ['H', 'O', 'A'].iter().map(|c| bearings_of(&doc, *c)).collect();
    let n = auto_space(&mut doc, 70.0, None);
    let after: Vec<Option<(f64, f64, f64, f64, f64)>> = ['H', 'O', 'A'].iter().map(|c| bearings_of(&doc, *c)).collect();
    let spaced = match (before[0], before[1], before[2], after[0], after[1], after[2]) {
        (Some(b0), Some(b1), Some(b2), Some(h), Some(o), Some(a)) => {
            near(h.0, 70.0, 2.0) && near(h.1, 70.0, 2.0) && o.0 < h.0 - 10.0 && a.0 < o.0 && near(o.0, o.1, 1.5) && near(h.3, b0.3, 0.01) && near(o.3, b1.3, 0.01) && near(a.3, b2.3, 0.01) && near(h.2, h.0 + h.3 + h.1, 0.01)
        }
        _ => false,
    };
    let (hh, oo, aa) = (after[0].map_or(0.0, |x| x.0), after[1].map_or(0.0, |x| x.0), after[2].map_or(0.0, |x| x.0));
    out.push((format!("Font: el espaciado automático da {n} glifos el mismo aire junto a las rectas (H {hh:.0}) y menos junto a las redondas (O {oo:.0}) y las inclinadas (A {aa:.0}), sin cambiar el dibujo"), n >= 14 && spaced));
    // Side bearings set by hand and centring.
    let hp = doc.pages[page_index(&doc, 'H').unwrap_or(0)].id;
    let set = set_bearings(&mut doc, hp, 40.0, 90.0);
    let b = bearings_of(&doc, 'H');
    let set_ok = set && b.is_some_and(|b| near(b.0, 40.0, 0.01) && near(b.1, 90.0, 0.01));
    let centered = center_glyph(&mut doc, hp) && bearings_of(&doc, 'H').is_some_and(|b| near(b.0, b.1, 0.01) && near(b.2, 40.0 + 90.0 + b.3, 0.01));
    out.push(("Font: los márgenes del glifo se fijan a mano (40 y 90) y «Centrar» los iguala sin tocar el avance".into(), set_ok && centered));
    // Kerning: suggested for a pair, set, written and read back.
    let mut doc = sample_doc();
    auto_space(&mut doc, 70.0, None);
    let fp = doc.font.as_deref().cloned().unwrap_or_default();
    let g = |c: char| glyph_of_char(&fp, c);
    let sug = |a: char, b: char| g(a).zip(g(b)).and_then(|(x, y)| suggest_kern(&doc, &fp, x, y));
    let (av, va, hh2, oo2) = (sug('A', 'V'), sug('V', 'A'), sug('H', 'H'), sug('O', 'O'));
    let sug_ok = av.is_some_and(|v| v <= -40.0 && v >= -400.0) && va.is_some_and(|v| v <= -40.0) && hh2 == Some(0.0) && oo2.is_some_and(|v| v.abs() <= 25.0);
    let mut fp2 = fp.clone();
    set_kern(&mut fp2, "A", "V", -90.0);
    set_kern(&mut fp2, "V", "A", -60.0);
    set_kern(&mut fp2, "V", "A", 0.0);
    let pairs_ok = kern_of(&fp2, "A", "V") == -90.0 && kern_of(&fp2, "V", "A") == 0.0 && fp2.kerning.len() == 1;
    doc.font = Some(Box::new(fp2.clone()));
    let kerned_file = crate::fontmode::font_data(&doc).and_then(|fd| crate::fontfile::write_ttf(&fd).ok()).and_then(|b| crate::fontfile::read_any(&b, "ttf", 0).ok());
    let file_ok = kerned_file.as_ref().is_some_and(|f| f.kerning.iter().any(|(a, b, v)| a == "A" && b == "V" && *v == -90));
    out.push((format!("Font: el interletrado sugiere un valor para cada par (AV {av:?}, VA {va:?}, HH {hh2:?}, OO {oo2:?}) y el par fijado se escribe en la fuente y se lee igual"), sug_ok && pairs_ok && file_ok));
    // Shaping: kerning narrows the pair, a ligature joins two letters, small capitals swap.
    let adv = advances(&doc, &fp2);
    let plain = shape(&fp2, &adv, "AV", ShapeOpts { kerning: false, ligatures: false, small_caps: false });
    let kerned = shape(&fp2, &adv, "AV", ShapeOpts::default());
    let shaped_kern = near(plain.width - kerned.width, 90.0, 0.01) && kerned.glyphs.len() == 2;
    // Ligatures and small capitals made from the letters drawn.
    let (made, missing) = make_ligatures(&mut doc);
    let sc = make_small_caps(&mut doc);
    let variant = {
        let fpv = doc.font.as_deref().cloned().unwrap_or_default();
        let a = glyph_of_char(&fpv, 'a').unwrap_or(0);
        let first = make_variant(&mut doc, a, "ss01");
        let again = make_variant(&mut doc, a, "ss01");
        first.as_deref() == Ok("a.ss01") && again.is_err()
    };
    let fp3 = doc.font.as_deref().cloned().unwrap_or_default();
    let adv3 = advances(&doc, &fp3);
    let fi_on = shape(&fp3, &adv3, "fi", ShapeOpts::default());
    let fi_off = shape(&fp3, &adv3, "fi", ShapeOpts { ligatures: false, ..ShapeOpts::default() });
    let ffi = shape(&fp3, &adv3, "ffi", ShapeOpts::default());
    let sc_on = shape(&fp3, &adv3, "a", ShapeOpts { small_caps: true, ..ShapeOpts::default() });
    let lig_ok = made.len() == 5 && missing.is_empty() && fi_on.glyphs.len() == 1 && fi_off.glyphs.len() == 2 && ffi.glyphs.len() == 1 && near(fi_on.width, fi_off.width, 0.5);
    let sc_ok = sc == 6 && sc_on.glyphs.len() == 1 && fp3.glyphs[sc_on.glyphs[0].0].name == "a.sc" && bounds_of(&doc, 'a').is_some();
    let sc_h = fp3.glyphs.iter().position(|g| g.name == "a.sc").map(|g| outline_of(&doc, &fp3, g).bounding_box().height()).unwrap_or(0.0);
    out.push((format!("Font: el texto se compone como la fuente ({} de interletrado), «fi» pasa a una sola ligadura ({} glifos con y {} sin ella) y las versalitas sustituyen a las minúsculas ({sc} creadas de {sc_h:.0} de alto); la variante ss01 se crea una vez", plain.width - kerned.width, fi_on.glyphs.len(), fi_off.glyphs.len()), shaped_kern && lig_ok && sc_ok && near(sc_h, 560.0, 1.0) && variant));
    // The rules are written to every format and read back from them.
    let mut files_ok = true;
    let mut which = vec![];
    if let Some(fd) = crate::fontmode::font_data(&doc) {
        let outputs: Vec<(&str, Result<Vec<u8>, String>)> = vec![("ttf", crate::fontfile::write_ttf(&fd)), ("otf", crate::fontfile::write_otf(&fd)), ("woff2", crate::fontfile::write_ttf(&fd).and_then(|b| crate::fontfile::write_woff2(&b, &Default::default())))];
        for (ext, bytes) in outputs {
            let read = bytes.and_then(|b| crate::fontfile::read_any(&b, ext, 0));
            let ok = read.as_ref().is_ok_and(|f| {
                f.ligatures.iter().any(|(c, l)| c == &["f", "i"] && l == "f_i")
                    && f.ligatures.iter().any(|(c, l)| c == &["f", "f", "i"] && l == "f_f_i")
                    && f.features.iter().any(|(t, c, l)| t == "smcp" && c == &["a"] && l == "a.sc")
                    && f.features.iter().any(|(t, c, l)| t == "c2sc" && c == &["A"] && l == "a.sc")
                    && f.features.iter().any(|(t, c, l)| t == "ss01" && c == &["a"] && l == "a.ss01")
            });
            if ok {
                which.push(ext);
            }
            files_ok &= ok;
        }
    } else {
        files_ok = false;
    }
    out.push((format!("Font: las ligaduras, las versalitas y las variantes se escriben en la tabla de sustituciones de TTF, OTF y WOFF2 y se leen igual ({})", which.join(", ")), files_ok));
    // A document saved before the features existed opens with none.
    let old: Result<crate::fontmode::FontProject, _> = serde_json::from_str("{\"family\":\"Vieja\",\"style\":\"Regular\"}");
    let again: Result<crate::fontmode::FontProject, _> = serde_json::to_string(&fp3).and_then(|s| serde_json::from_str(&s));
    out.push(("Font: un documento de fuente guardado antes de las características se abre sin reglas, y con ellas guarda y recupera las reglas".into(), old.is_ok_and(|f| f.features.is_empty()) && again.is_ok_and(|f| f.features == fp3.features && !f.features.is_empty())));
    // The accented letters: marks drawn, letters built from a base and a mark.
    let mut doc = sample_doc();
    let marks = draw_marks(&mut doc);
    let rep = build_accents(&mut doc, true, false);
    let built: String = rep.built.iter().collect();
    let (e, e_acute, big_e, big_e_acute, dotless, i_acute) = (bounds_of(&doc, 'e'), bounds_of(&doc, 'é'), bounds_of(&doc, 'E'), bounds_of(&doc, 'É'), bounds_of(&doc, '\u{131}'), bounds_of(&doc, 'í'));
    let geometry = match (e, e_acute, big_e, big_e_acute, dotless, i_acute) {
        (Some(e), Some(ea), Some(be), Some(bea), Some(dl), Some(ia)) => {
            let mark_top = ea.y1;
            near(bea.y1 - mark_top, 200.0, 0.5) && ea.y1 > e.y1 + 100.0 && near(ea.x0.min(e.x0), e.x0, 0.01) && bea.y1 > be.y1 + 100.0 && dl.y1 < 501.0 && ia.y1 > 700.0 && near((ea.x0 + ea.x1) / 2.0, (e.x0 + e.x1) / 2.0, 30.0)
        }
        _ => false,
    };
    let adv_ok = bearings_of(&doc, 'é').zip(bearings_of(&doc, 'e')).is_some_and(|(a, b)| near(a.2, b.2, 0.01));
    let redo = build_accents(&mut doc, true, false);
    let all = accent_table(false).len();
    out.push((format!("Font: «Letras acentuadas» dibuja las {} marcas, construye las letras españolas ({built}) con la marca centrada sobre cada letra (más alta sobre las mayúsculas) y la ı sin punto, y no rehace las que ya existen ({} nuevas; {all} letras latinas en total)", marks.len(), redo.built.len()), marks.len() == 7 && built.chars().count() == 14 && rep.dotless && rep.missing.is_empty() && geometry && adv_ok && redo.built.is_empty()));
    // An SVG drawing in a glyph.
    let svg = b"<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"100\" height=\"100\" viewBox=\"0 0 100 100\"><path d=\"M10 20 L90 20 L50 90 Z\"/><circle cx=\"20\" cy=\"60\" r=\"10\"/></svg>";
    let fp = doc.font.as_deref().cloned().unwrap_or_default();
    let h = glyph_of_char(&fp, 'H').unwrap_or(0);
    let made = import_svg(&mut doc, h, svg, FitTo::Cap, true);
    let hb = bearings_of(&doc, 'H');
    let svg_ok = made == Ok(2) && hb.is_some_and(|b| near(b.4, fp.cap_height, 0.5) && near(b.0, 0.06 * fp.upm, 0.5) && near(b.2, b.0 + b.3 + 0.06 * fp.upm, 0.5)) && bounds_of(&doc, 'H').is_some_and(|r| near(r.y0, 0.0, 0.5));
    let bad = import_svg(&mut doc, h, b"<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"10\" height=\"10\"/>", FitTo::Cap, true);
    out.push(("Font: un SVG se coloca en el glifo ajustado a la altura de las mayúsculas, apoyado en la línea base y con su espacio a cada lado; uno sin formas con relleno se rechaza".into(), svg_ok && bad.is_err()));
    // The preview's lines wrap on words.
    let fp = doc.font.as_deref().cloned().unwrap_or_default();
    let adv = advances(&doc, &fp);
    let lines = wrap(&fp, &adv, "AAA AAA AAA\nEE", ShapeOpts::default(), 1900.0);
    out.push((format!("Font: la vista previa parte el texto en líneas por palabras y respeta los saltos ({} líneas)", lines.len()), lines.len() == 4 || lines.len() == 3 || lines.len() == 2 && lines.iter().all(|l| l.width <= 1900.0 + 1.0)));
    out
}

impl App {
    /// YADESIGN_TEST=m2-font-…: the sample font ready for a card's capture.
    pub(crate) fn m2_font_step(&mut self, h: &str, n: u64) {
        if n != 8 {
            return;
        }
        let mut doc = sample_doc();
        auto_space(&mut doc, 70.0, None);
        let mut show = 'O';
        match h {
            "font-spacing" => {
                // As drawn, before spacing: the round letter in view.
                doc = sample_doc();
            }
            "font-kerning" => {
                if let Some(f) = doc.font.as_deref_mut() {
                    f.preview = "AVA NOVA UNA HELIO".into();
                    set_kern(f, "A", "V", -90.0);
                    set_kern(f, "V", "A", -90.0);
                    set_kern(f, "N", "O", -20.0);
                }
                show = 'A';
            }
            "font-features" => {
                make_ligatures(&mut doc);
                make_small_caps(&mut doc);
                if let Some(a) = doc.font.as_deref().and_then(|f| glyph_of_char(f, 'a')) {
                    let _ = make_variant(&mut doc, a, "ss01");
                }
                if let Some(f) = doc.font.as_deref_mut() {
                    f.preview = "fifa una flor".into();
                }
                show = 'f';
            }
            "font-accents" => {
                draw_marks(&mut doc);
                show = 'e';
            }
            "font-accents-built" => {
                draw_marks(&mut doc);
                build_accents(&mut doc, true, false);
                show = 'é';
            }
            "font-svg" => {
                if let Some(pi) = page_index(&doc, 'H') {
                    for l in &mut doc.pages[pi].layers {
                        l.children.clear();
                    }
                }
                show = 'H';
            }
            "font-svg-done" => {
                let svg = b"<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"100\" height=\"100\" viewBox=\"0 0 100 100\"><path d=\"M15 15 L85 15 L85 35 L60 35 L60 85 L40 85 L40 35 L15 35 Z\"/></svg>";
                if let Some(g) = doc.font.as_deref().and_then(|f| glyph_of_char(f, 'H')) {
                    let _ = import_svg(&mut doc, g, svg, FitTo::Cap, true);
                }
                show = 'H';
            }
            "font-window" => {
                if let Some(f) = doc.font.as_deref_mut() {
                    set_kern(f, "A", "V", -90.0);
                    set_kern(f, "V", "A", -90.0);
                }
                make_ligatures(&mut doc);
            }
            _ => {}
        }
        let mut tab = DocTab::new(doc, None);
        if let Some(pi) = page_index(&tab.doc, show) {
            tab.page = pi;
        }
        tab.need_fit = true;
        self.docs.clear();
        self.docs.push(tab);
        self.active = 0;
        self.set_persona(Persona::Font);
        self.set_tool(crate::tools::Tool::Move);
    }
}
