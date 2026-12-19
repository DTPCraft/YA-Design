//! Checks of Form's review: the self checks (--selftest) of numbering and sections, spreads,
//! master items overridden and hidden, Lienzos moved and inserted, finding and changing, balanced
//! columns, frames fitted to their text, the live check and the pictures' links; and the windows
//! for captures (YADESIGN_TEST=formrev:…, on the Form sample):
//! - formrev:lienzos — facing Lienzos in spreads, with sections (roman, a prefix) and two
//!   masters, the Lienzos panel open; =formrev:arrastre drags the «B-Apertura» master onto the
//!   fifth Lienzo and lets it go there (=formrev:arrastrando still holds it for the picture);
//!   =formrev:mover drags the sixth Lienzo before the second one;
//! - formrev:seccion — «Numeración y sección» of the Lienzo the appendix starts on;
//! - formrev:insertar — «Insertar Lienzos»;
//! - formrev:buscar — «Buscar y cambiar» with the second match found and shown;
//! - formrev:comprobacion — Comprobación with its problems and Vínculos (a picture whose file is
//!   gone, one linked to a file), the badge in the info bar;
//! - formrev:columnas — the second Lienzo's text in three balanced columns, «Opciones de marco de
//!   texto» open;
//! - formrev:maestro — the running head overridden on the second Lienzo by a ⇧⌘ click on it (the
//!   click's place found as the canvas finds it), then chosen.
//!
//! What each capture did is printed as «YADESIGN_FORM: …» lines.

use crate::app::App;
use crate::formdialogs::{all_matches, change_one, find_regex, FindState, FormDialog};
use crate::formpages::*;
use crate::model::*;
use crate::text::FontDb;
use eframe::egui;
use std::collections::HashMap;

/// A Form document of `n` Lienzos (A4 in points, facing or not), with its master.
fn doc_of(n: usize, facing: bool) -> Document {
    crate::sample::new_document(&crate::sample::NewDoc {
        title: "Prueba".into(),
        kind: DocKind::Layout,
        w: 595.0,
        h: 842.0,
        pages: n,
        facing,
        margins: 36.0,
        columns: 1,
        gutter: 12.0,
        bleed: 9.0,
        dpi: 300.0,
        unit: Unit::Pt,
        color: ColorMode::Rgb,
        profile: None,
        transparent: false,
    })
}

/// Front matter in roman (i, ii), a chapter from 1 on the third Lienzo, an appendix «A-» from 1
/// on the seventh.
fn book_sections(doc: &mut Document) {
    doc.pages[0].section = Some(Section { start: Some(1), style: PageNumStyle::LowerRoman, marker: "Preliminares".into(), ..Default::default() });
    doc.pages[2].section = Some(Section { start: Some(1), marker: "Capítulo 1".into(), ..Default::default() });
    doc.pages[6].section = Some(Section { start: Some(1), prefix: "A-".into(), marker: "Anexo".into(), ..Default::default() });
}

/// Every story laid out.
fn layouts_of(doc: &Document, fonts: &FontDb) -> HashMap<u64, crate::text::StoryLayout> {
    doc.stories.iter().map(|s| (s.id, crate::text::layout_story(doc, fonts, s))).collect()
}

/// A text frame of `cols` columns on Lienzo `page` with `paras` paragraphs of `text` (12 pt on
/// 15 pt lines): its id.
fn frame_with(doc: &mut Document, page: usize, w: f64, h: f64, cols: u32, paras: usize, text: &str) -> u64 {
    let cf = CharFmt { family: crate::text::DEFAULT_FAMILY.into(), style: "Regular".into(), size: 12.0, ..Default::default() };
    let pf = ParaFmt { leading: Leading::Fixed(15.0), ..Default::default() };
    let list: Vec<Para> = (0..paras).map(|k| Para::new(&format!("{text} {}", k + 1), "[Párrafo básico]", cf.clone(), pf.clone())).collect();
    let (mut n, _) = crate::sample::text_node(doc, "Marco", 40.0, 40.0, w, h, list, cols);
    if let Kind::Text(t) = &mut n.kind {
        t.gutter = 12.0;
    }
    let id = n.id;
    doc.pages[page].layers[0].children.push(n);
    id
}

/// How many lines of frame `fid` sit in each of its columns.
fn lines_per_column(doc: &Document, fonts: &FontDb, fid: u64) -> Vec<usize> {
    let Some(Node { kind: Kind::Text(t), .. }) = doc.get(fid) else { return vec![] };
    let cols = crate::compose::frame_columns(t);
    let Some(l) = doc.story(t.story).map(|s| crate::text::layout_story(doc, fonts, s)) else { return vec![] };
    let mut out = vec![0usize; cols.len()];
    if let Some(f) = l.frame(fid) {
        for ln in &f.lines {
            let x = ln.carets.first().copied().unwrap_or(0.0);
            if let Some(k) = cols.iter().position(|c| x >= c.0 - 1.0 && x <= c.1 + 1.0) {
                out[k] += 1;
            }
        }
    }
    out
}

/// Lienzo `i` drawn small.
fn picture_of(doc: &Document, fonts: &FontDb, i: usize) -> Vec<u8> {
    let layouts = layouts_of(doc, fonts);
    let ctx = crate::render::Ctx { doc, fonts, layouts: &layouts, outline: false, draft: true, page_number: std::cell::Cell::new(Some(doc.page_number(i))), grid: None, stitches: false };
    crate::render::render_page_image(&ctx, &doc.pages[i], 0.25, false).map(|p| p.data().to_vec()).unwrap_or_default()
}

/// A picture of `w`×`h` pixels at 72 ppi at (x, y), linked to `source`.
fn picture_node(doc: &mut Document, name: &str, w: u32, h: u32, x: f64, y: f64, source: Option<&str>) -> Node {
    let id = doc.new_id();
    let mut r = Raster::new(w, h);
    r.make_mut().fill(tiny_skia::Color::from_rgba8(90, 120, 200, 255));
    Node::new(id, name, Kind::Pixel(PixelData { raster: r, xf: Xf::translate(x, y), source: source.map(str::to_string) }))
}

pub fn selftest_checks(fonts: &FontDb) -> Vec<(String, bool)> {
    let mut out: Vec<(String, bool)> = vec![];
    let mut check = |name: &str, ok: bool| out.push((name.to_string(), ok));

    // 1. Sections: styles, prefixes, starting again or going on; markers; key numbers found again.
    {
        let mut doc = doc_of(8, true);
        book_sections(&mut doc);
        let labels = all_labels(&doc);
        let want = ["i", "ii", "1", "2", "3", "4", "A-1", "A-2"];
        let labels_ok = labels.iter().map(String::as_str).eq(want) && (0..8).all(|i| label(&doc, i) == want[i]);
        let mut with_prefix = doc.clone();
        if let Some(s) = with_prefix.pages[6].section.as_mut() {
            s.prefix_in_numbers = true;
        }
        let text_ok = number_text(&doc, 7) == "2" && number_text(&with_prefix, 7) == "A-2" && number_text(&doc, 1) == "ii";
        let marks_ok = marker(&doc, 0) == "Preliminares" && marker(&doc, 5) == "Capítulo 1" && marker(&doc, 7) == "Anexo";
        // Going on from the Lienzo before: an appendix that doesn't start again.
        let mut going_on = doc.clone();
        if let Some(s) = going_on.pages[6].section.as_mut() {
            s.start = None;
        }
        let on_ok = label(&going_on, 6) == "A-5" && label(&going_on, 7) == "A-6";
        let key_ok = (0..8).all(|i| index_of_number(&doc, doc.page_number(i)) == Some(i)) && number_text_for(&doc, doc.page_number(3)) == "2";
        // A master's text: "#" and the fields as the Lienzo shows them.
        let st = Story::new(1, vec![Para::new(&format!("# · {FIELD_PAGE} · {FIELD_SECTION}"), "", CharFmt::default(), ParaFmt::default())], vec![]);
        let shown = numbered_story(&doc, &st, doc.page_number(7)).plain_text();
        let story_ok = shown.trim() == "2 · 2 · Anexo";
        check(&format!("Form: secciones con estilo (i, ii), prefijo (A-1), empezar o seguir, marcador y números de Lienzo en los campos ({labels:?}, «{}»)", shown.trim()), labels_ok && text_ok && marks_ok && on_ok && key_ok && story_ok);
    }

    // 2. Facing Lienzos follow their numbers: even ones on the left, odd ones on the right.
    {
        let mut doc = doc_of(8, true);
        book_sections(&mut doc);
        let spreads_ok = spreads(&doc) == vec![vec![0], vec![1, 2], vec![3, 4], vec![5, 6], vec![7]];
        let sides_ok = !doc.is_left_page(0) && doc.is_left_page(1) && !doc.is_left_page(2) && doc.is_left_page(3) && !doc.is_left_page(6) && doc.is_left_page(7);
        let o = doc.page_origins();
        let w = doc.pages[0].w;
        let places_ok = (o[1].x - 0.0).abs() < 0.1 && (o[2].x - w).abs() < 0.1 && (o[1].y - o[2].y).abs() < 0.1 && (o[0].x - w).abs() < 0.1 && (o[7].x - 0.0).abs() < 0.1 && o[7].y > o[6].y;
        // An older document that starts at 2: its first Lienzo is a left-hand one.
        let mut two = doc_of(4, true);
        two.start_number = 2;
        let old_ok = two.is_left_page(0) && spreads(&two) == vec![vec![0, 1], vec![2, 3]];
        let plain = doc_of(3, false);
        let single_ok = spreads(&plain) == vec![vec![0], vec![1], vec![2]] && !plain.is_left_page(1);
        check("Form: pliegos según los números (pares a la izquierda), también tras una sección y empezando en 2", spreads_ok && sides_ok && places_ok && old_ok && single_ok);
    }

    // 3. PDF page labels and the sections kept in the file.
    {
        let mut doc = doc_of(8, true);
        book_sections(&mut doc);
        let all: Vec<usize> = (0..8).collect();
        let labels = pdf_page_labels(&doc, &all);
        let pdf_ok = labels.contains("/PageLabels") && labels.contains("0 << /S /r /St 1 >>") && labels.contains("2 << /S /D /St 1 >>") && labels.contains("6 << /S /D /P (A-) /St 1 >>");
        let some = pdf_page_labels(&doc, &[3, 4, 7]);
        let part_ok = some.contains("0 << /S /D /St 2 >>") && some.contains("2 << /S /D /P (A-) /St 2 >>");
        let plain_ok = pdf_page_labels(&doc_of(3, false), &[0, 1, 2]).is_empty();
        let json = serde_json::to_string(&doc).unwrap_or_default();
        let back: Option<Document> = serde_json::from_str(&json).ok();
        let kept = back.is_some_and(|b| b.pages.iter().zip(doc.pages.iter()).all(|(a, b)| a.section == b.section));
        let older = serde_json::to_string(&doc_of(2, false)).unwrap_or_default();
        let older_ok = !older.contains("\"section\"") && !older.contains("hide_master") && serde_json::from_str::<Document>(&older).is_ok();
        check(&format!("Form: números de Lienzo en el PDF (/PageLabels) y secciones guardadas; los documentos sin secciones no cambian ({})", labels.trim()), pdf_ok && part_ok && plain_ok && kept && older_ok);
    }

    // 4. Master items overridden on a Lienzo (all, or one), taken back, hidden; drawn so.
    {
        let mut doc = crate::sample::sample_document();
        let n_master = doc.masters[0].layers.iter().map(|l| l.children.len()).sum::<usize>();
        let before = picture_of(&doc, fonts, 0);
        let copies = override_items(&mut doc, 0, None);
        let all_ok = copies.len() == n_master && doc.pages[0].overrides.len() == n_master;
        let hidden_ok = master_layers(&doc, &doc.pages[0]).is_some_and(|ls| ls.iter().all(|l| l.children.iter().all(|c| !c.visible)));
        // The page number copied as the Lienzo's field; its own story.
        let num = doc.pages[0].layers.iter().flat_map(|l| l.children.iter()).find(|n| n.name == "Número de Lienzo").and_then(|n| if let Kind::Text(t) = &n.kind { Some(t.story) } else { None });
        let master_story = doc.masters[0].layers.iter().flat_map(|l| l.children.iter()).find(|n| n.name == "Número de Lienzo").and_then(|n| if let Kind::Text(t) = &n.kind { Some(t.story) } else { None });
        let field_ok = num.is_some() && num != master_story && num.and_then(|s| doc.story(s)).is_some_and(|s| s.plain_text().contains(FIELD_PAGE) && !s.plain_text().contains('#'));
        let same = picture_of(&doc, fonts, 0);
        let drawn_same = before.len() == same.len() && before.iter().zip(same.iter()).filter(|(a, b)| (**a as i32 - **b as i32).abs() > 40).count() < before.len() / 200;
        let again = override_items(&mut doc, 0, None).is_empty();
        let taken = remove_overrides(&mut doc, 0) == n_master && doc.pages[0].overrides.is_empty() && copies.iter().all(|c| doc.get(*c).is_none());
        // Only the running head.
        let head = doc.masters[0].layers[0].children.iter().find(|n| n.name == "Cabecera").map(|n| n.id).unwrap_or(0);
        let one = override_items(&mut doc, 1, Some(head));
        let one_ok = one.len() == 1 && doc.pages[1].overrides == vec![(head, one[0])];
        // A copied Lienzo keeps its own copies overridden.
        let old = doc.pages[1].clone();
        let mut dup = old.clone();
        let mut next = doc.next_id + 1;
        for l in &mut dup.layers {
            l.reassign_ids(&mut next);
        }
        after_duplicate(&old, &mut dup);
        let dup_ok = dup.overrides.len() == 1 && dup.overrides[0].0 == head && dup.overrides[0].1 != one[0] && dup.section.is_none();
        // Hidden: nothing of the master on the Lienzo, but its setup stays.
        let shown = picture_of(&doc, fonts, 0);
        doc.pages[0].hide_master = true;
        let gone = master_layers(&doc, &doc.pages[0]).is_none();
        let without = picture_of(&doc, fonts, 0);
        let differs = shown != without;
        check(&format!("Form: elementos del maestro anulados en un Lienzo (todos o uno), quitados y ocultos, dibujados así ({} de {n_master})", copies.len()), all_ok && hidden_ok && field_ok && drawn_same && again && taken && one_ok && dup_ok && gone && differs);
    }

    // 5. Lienzos moved (a section goes with its Lienzo) and inserted where asked, with a master.
    {
        let mut doc = doc_of(5, false);
        doc.pages[2].section = Some(Section { start: Some(10), ..Default::default() });
        let id2 = doc.pages[2].id;
        let at = move_page(&mut doc, 2, 0);
        let moved_ok = at == 0 && doc.pages[0].id == id2 && doc.pages[0].section.is_some() && doc.pages.iter().enumerate().all(|(k, p)| p.name == (k + 1).to_string());
        let back = move_page(&mut doc, 0, 5);
        let back_ok = back == 4 && doc.pages[4].id == id2;
        let nothing = move_page(&mut doc, 1, 2) == 1;
        let first = insert_pages(&mut doc, 1, 3, Some(0), 0);
        let insert_ok = first == 1 && doc.pages.len() == 8 && (1..4).all(|k| doc.pages[k].master == Some(0) && !doc.pages[k].layers.is_empty()) && doc.pages.iter().enumerate().all(|(k, p)| p.name == (k + 1).to_string());
        let end = insert_pages(&mut doc, 99, 1, None, 0);
        let end_ok = end == 8 && doc.pages[8].master.is_none();
        check("Form: Lienzos arrastrados a otro sitio (su sección con ellos) e insertados antes, después, al principio o al final con su maestro", moved_ok && back_ok && nothing && insert_ok && end_ok);
    }

    // 6. Buscar y cambiar: whole words, capitals, GREP groups, styles for what's changed.
    {
        let mut doc = doc_of(2, false);
        let f1 = frame_with(&mut doc, 1, 300.0, 200.0, 1, 1, "La mar y el Mar, marea");
        let f0 = frame_with(&mut doc, 0, 300.0, 200.0, 1, 1, "Páginas 1-2 y 3-4");
        let order = crate::formdialogs::story_order(&doc);
        let sid = |f: u64| doc.get(f).and_then(|n| if let Kind::Text(t) = &n.kind { Some(t.story) } else { None }).unwrap_or(0);
        let (s0, s1) = (sid(f0), sid(f1));
        let order_ok = order.iter().position(|s| *s == s0) < order.iter().position(|s| *s == s1);
        let st = FindState { find: "mar".into(), word: true, ..Default::default() };
        let words = find_regex(&st).map(|re| all_matches(&doc, &re, &[s1]).len()).unwrap_or(0);
        let st_case = FindState { find: "mar".into(), word: true, case: true, ..Default::default() };
        let cased = find_regex(&st_case).map(|re| all_matches(&doc, &re, &[s1]).len()).unwrap_or(0);
        let st_any = FindState { find: "mar".into(), ..Default::default() };
        let any = find_regex(&st_any).map(|re| all_matches(&doc, &re, &[s1]).len()).unwrap_or(0);
        let grep = FindState { find: r"(\d)-(\d)".into(), change: "$1–$2".into(), grep: true, ..Default::default() };
        let mut changed = 0;
        if let Some(re) = find_regex(&grep) {
            let found = all_matches(&doc, &re, &[s0]);
            for m in found.iter().rev() {
                if change_one(&mut doc, &grep, &re, *m).is_some() {
                    changed += 1;
                }
            }
        }
        let grep_ok = changed == 2 && doc.story(s0).is_some_and(|s| s.plain_text().contains("1–2 y 3–4"));
        // Only a style: the text stays, the character style goes on what's found.
        let styled = FindState { find: "Mar".into(), case: true, char_style: Some("Énfasis".into()), ..Default::default() };
        let mut style_ok = false;
        if let Some(re) = find_regex(&styled) {
            if let Some(m) = all_matches(&doc, &re, &[s1]).first().copied() {
                let len = change_one(&mut doc, &styled, &re, m);
                style_ok = len == Some(3) && doc.story(s1).is_some_and(|s| s.paras[0].fmt_at(m.2).style == "Italic" && s.paras[0].fmt_at(0).style == "Regular" && s.plain_text().contains("el Mar,"));
            }
        }
        // A match whose text changed since isn't changed.
        let stale = find_regex(&st_any).is_some_and(|re| change_one(&mut doc, &st_any, &re, (s1, 0, 0, 3)).is_none());
        let bad = find_regex(&FindState { find: "(".into(), grep: true, ..Default::default() }).is_none();
        check(&format!("Form: buscar y cambiar con palabra completa ({words}), mayúsculas ({cased}), todo ({any}), GREP con grupos, estilos para lo cambiado y en orden de lectura"), words == 2 && cased == 1 && any == 3 && order_ok && grep_ok && style_ok && stale && bad);
    }

    // 7. Balanced columns, and a text frame fitted to its text.
    {
        let mut doc = doc_of(1, false);
        let fid = frame_with(&mut doc, 0, 450.0, 500.0, 3, 9, "Línea");
        let plain = lines_per_column(&doc, fonts, fid);
        if let Some(Node { kind: Kind::Text(t), .. }) = doc.get_mut(fid) {
            t.opts.balance = true;
        }
        let even = lines_per_column(&doc, fonts, fid);
        let balance_ok = plain == vec![9, 0, 0] && even == vec![3, 3, 3];
        // Shorter: three lines in a tall frame.
        let short = frame_with(&mut doc, 0, 200.0, 500.0, 1, 3, "Texto");
        let layouts = layouts_of(&doc, fonts);
        let h = crate::formtext::fit_heights(&doc, fonts, &layouts, &[short]);
        let short_ok = h.len() == 1 && h[0].1 > 40.0 && h[0].1 < 60.0;
        // Taller: nine lines in a frame for one, until they fit.
        let tall = frame_with(&mut doc, 0, 200.0, 20.0, 1, 9, "Texto");
        let layouts = layouts_of(&doc, fonts);
        let was_over = doc.get(tall).and_then(|n| if let Kind::Text(t) = &n.kind { layouts.get(&t.story) } else { None }).is_some_and(|l| l.overset);
        let h = crate::formtext::fit_heights(&doc, fonts, &layouts, &[tall]);
        crate::formtext::set_heights(&mut doc, &h);
        let now_fits = doc.get(tall).and_then(|n| if let Kind::Text(t) = &n.kind { doc.story(t.story) } else { None }).is_some_and(|s| !crate::text::layout_story(&doc, fonts, s).overset);
        let tall_ok = was_over && h.len() == 1 && h[0].1 >= 9.0 * 15.0 - 1.0 && h[0].1 < 9.0 * 15.0 + 20.0 && now_fits;
        check(&format!("Form: columnas equilibradas ({plain:?} → {even:?}) y «Encajar marco a contenido» en marcos de texto (más bajo y más alto hasta que cabe)"), balance_ok && short_ok && tall_ok);
    }

    // 8. The live check and the pictures' links.
    {
        let mut doc = doc_of(2, false);
        let gone = "/tmp/ya-design-prueba-no-existe/foto.png";
        let pic = picture_node(&mut doc, "Foto", 100, 100, 100.0, 100.0, Some(gone));
        let pic_id = pic.id;
        doc.pages[0].layers[0].children.push(pic);
        let mpic = picture_node(&mut doc, "Logo del maestro", 10, 10, 40.0, 40.0, None);
        let mpic_id = mpic.id;
        doc.masters[0].layers[0].children.push(mpic);
        // Out of the Lienzo by 3 points (the bleed is 9).
        let short = crate::sample::shape_node(&mut doc, "Fondo", Geom::Rect { w: 100.0, h: 100.0, r: 0.0, rc: None, ck: None }, -3.0, 300.0, Paint::Solid(Rgba::BLACK), StrokeStyle::default());
        let short_id = short.id;
        doc.pages[0].layers[0].children.push(short);
        let fid = frame_with(&mut doc, 1, 200.0, 100.0, 1, 1, "Texto");
        if let Some(s) = doc.get(fid).and_then(|n| if let Kind::Text(t) = &n.kind { Some(t.story) } else { None }).and_then(|s| doc.story_mut(s)) {
            s.paras[0].runs[0].fmt.family = "Fuente Que No Existe".into();
        }
        let layouts = layouts_of(&doc, fonts);
        let found = crate::formcheck::issues(&doc, &layouts, fonts);
        use crate::formcheck::IssueKind as K;
        let has = |k: K, id: u64| found.iter().any(|i| i.kind == k && i.node == Some(id));
        let pics_ok = has(K::Missing, pic_id) && has(K::LowRes, pic_id) && has(K::LowRes, mpic_id) && has(K::Bleed, short_id);
        let font_ok = !fonts.ready || found.iter().any(|i| i.kind == K::Font && i.node.and_then(|n| doc.find(n)).is_some_and(|p| p.page == 1 && !p.master));
        let links = crate::formcheck::links(&doc);
        let links_ok = links.len() == 1 && links[0].node == pic_id && !links[0].exists && (links[0].ppi - 72.0).abs() < 0.5;
        // Linked to another file: as wide on the Lienzo as it was.
        let mut wide = tiny_skia::Pixmap::new(200, 100).expect("pixmap");
        wide.fill(tiny_skia::Color::WHITE);
        let relinked = crate::formcheck::replace_picture(&mut doc, pic_id, wide, "/tmp/otra.png", true);
        let same_w = doc.get(pic_id).and_then(|n| n.page_bounds()).is_some_and(|b| (b.width() - 100.0).abs() < 0.01 && (b.height() - 50.0).abs() < 0.01);
        let named = doc.get(pic_id).is_some_and(|n| n.name == "otra.png" && matches!(&n.kind, Kind::Pixel(px) if px.source.as_deref() == Some("/tmp/otra.png")));
        check(&format!("Form: comprobación en vivo (archivo que falta, resolución baja también en maestros, sangrado corto, fuente que falta en su Lienzo: {} problemas) y vínculos (volver a vincular con el mismo ancho)", found.len()), pics_ok && font_ok && links_ok && relinked && same_w && named);
    }
    out
}

impl App {
    /// Form's step each frame: what the live check asks for (src/formcheck.rs) and the captures
    /// of YADESIGN_TEST=formrev:….
    pub(crate) fn form_step(&mut self, ctx: &egui::Context) {
        self.form_check_step(ctx);
        let Some(test) = std::env::var("YADESIGN_TEST").ok().and_then(|t| t.strip_prefix("formrev:").map(str::to_string)) else { return };
        if self.tab().is_none() {
            return;
        }
        match (self.frame_no, test.as_str()) {
            (20, "lienzos" | "seccion" | "insertar" | "arrastre" | "arrastrando" | "mover") => {
                self.form_test_book();
                self.left_tab = 1;
            }
            (60..=80, "arrastre" | "arrastrando" | "mover") => self.form_test_drag(ctx, &test),
            (40, "seccion") => self.open_section_dialog(6),
            (40, "insertar") => self.open_insert_dialog(),
            (20, "buscar") => {
                let mut st = FindState { find: "Lienzos".into(), ..Default::default() };
                if let Some(re) = find_regex(&st) {
                    self.find_step(&mut st, &re);
                    self.find_step(&mut st, &re);
                }
                println!("YADESIGN_FORM: buscar «{}»: {}", st.find, st.status);
                self.dialog = Some(crate::dialogs::Dialog::Form(Box::new(FormDialog::Find(Box::new(st)))));
            }
            (20, "comprobacion") => self.form_test_problems(),
            (40, "comprobacion") => self.open_palette(crate::studio::P_PREFLIGHT),
            (20, "columnas") => self.form_test_columns(),
            (20, "maestro") => {
                self.left_tab = 1;
                if let Some(t) = self.tab_mut() {
                    t.page = 1;
                    t.need_fit = true;
                }
            }
            // The running head's middle on the second Lienzo, clicked with ⇧⌘ (as the canvas
            // would pass it on).
            (60, "maestro") => {
                let rect = self.canvas_rect;
                let at = self.tab().and_then(|t| {
                    let head = t.doc.masters.first()?.layers.iter().flat_map(|l| l.children.iter()).find(|n| n.name == "Cabecera")?;
                    let c = head.page_bounds()?.center();
                    Some(crate::canvas::page_to_screen(t, rect, 1, c))
                });
                let done = at.is_some_and(|p| self.override_at(p));
                let t = self.tab();
                let sel = t.and_then(|t| t.sel.first().and_then(|id| t.doc.get(*id))).map(|n| n.name.clone()).unwrap_or_default();
                let n = t.and_then(|t| t.doc.pages.get(1)).map(|p| p.overrides.len()).unwrap_or(0);
                println!("YADESIGN_FORM: ⇧⌘ clic en la cabecera: anulado {done}, elegido «{sel}», {n} anulación(es) en el Lienzo 2");
            }
            (100, t) => {
                if let Some(tab) = self.tab() {
                    let labels = all_labels(&tab.doc);
                    let masters: Vec<String> = tab.doc.pages.iter().map(|p| p.master.and_then(|m| tab.doc.masters.get(m)).map(|m| m.name.clone()).unwrap_or_else(|| "-".into())).collect();
                    let ids: Vec<u64> = tab.doc.pages.iter().map(|p| p.id).collect();
                    println!("YADESIGN_FORM: {t}: Lienzos {labels:?}, maestros {masters:?}, ids {ids:?}, pliegos {:?}, {} problema(s), deshacer «{}»", spreads(&tab.doc), crate::formcheck::issues(&tab.doc, &tab.layouts, &self.fonts).len(), tab.undo.last().map(|u| u.0.as_str()).unwrap_or(""));
                }
            }
            _ => {}
        }
    }

    /// The sample as a book: facing Lienzos, eight of them; front matter without a master in
    /// roman numbers, a chapter and an appendix each opening on a «B-Apertura» master; the
    /// running head shows the section's marker.
    fn form_test_book(&mut self) {
        let Some(t) = self.tab_mut() else { return };
        let doc = &mut t.doc;
        doc.facing = true;
        let n = doc.pages.len();
        if n < 8 {
            insert_pages(doc, n, 8 - n, Some(0), n - 1);
        }
        book_sections(doc);
        // The opening master: a big section marker.
        let (w, h) = (doc.masters[0].w, doc.masters[0].h);
        let mid = doc.new_id();
        let mut m = Page::new(mid, "B-Apertura", w, h);
        m.margins = doc.masters[0].margins;
        m.columns = doc.masters[0].columns;
        m.gutter = doc.masters[0].gutter;
        let lid = doc.new_id();
        let mut layer = Node::new(lid, "Capa 1", Kind::Group);
        let st = doc.para_style("Titular").cloned();
        let para = match st {
            Some(s) => Para::new(&FIELD_SECTION.to_string(), &s.name, CharFmt { color: Rgba::hex(0x5A22B8), ..s.char.clone() }, s.para.clone()),
            None => Para::new(&FIELD_SECTION.to_string(), "", CharFmt::default(), ParaFmt::default()),
        };
        let (title, _) = crate::sample::text_node(doc, "Título de sección", 43.0, 120.0, w - 86.0, 60.0, vec![para], 1);
        layer.children.push(title);
        m.layers.push(layer);
        doc.masters.push(m);
        let b = doc.masters.len() - 1;
        for (i, p) in doc.pages.iter_mut().enumerate() {
            p.master = match i {
                0 | 1 => None,
                2 | 6 => Some(b),
                _ => Some(0),
            };
        }
        // The running head: the section's marker after the magazine's name.
        let head = doc.masters[0].layers.iter().flat_map(|l| l.children.iter()).find(|n| n.name == "Cabecera").and_then(|n| if let Kind::Text(x) = &n.kind { Some(x.story) } else { None });
        if let Some(p) = head.and_then(|s| doc.story_mut(s)).and_then(|s| s.paras.first_mut()) {
            let at = p.len();
            let f = p.fmt_at(at.saturating_sub(1)).clone();
            p.insert(at, &format!(" · {FIELD_SECTION}"), f);
        }
        crate::ops::renumber(doc);
        doc.sync_masters();
        t.page = 2;
        t.sel.clear();
        t.need_fit = true;
        t.touch();
    }

    /// Problems for Comprobación: a picture whose file is gone, one linked to a file that is
    /// there (coarse for print), a font that isn't installed.
    fn form_test_problems(&mut self) {
        let dir = std::env::temp_dir().join("ya-design-form-prueba");
        let _ = std::fs::create_dir_all(&dir);
        let there = dir.join("paisaje.png");
        let pm = crate::raster::landscape(320, 200, true);
        let saved = pm.save_png(&there).is_ok();
        let Some(t) = self.tab_mut() else { return };
        let doc = &mut t.doc;
        let gone = picture_node(doc, "retrato.jpg", 120, 160, 300.0, 420.0, Some("/tmp/ya-design-form-prueba/fotos/retrato.jpg"));
        doc.pages[1].layers[0].children.push(gone);
        if saved {
            let id = doc.new_id();
            let n = Node::new(id, "paisaje.png", Kind::Pixel(PixelData { raster: Raster(std::sync::Arc::new(pm)), xf: Xf::from(kurbo::Affine::translate((60.0, 600.0)) * kurbo::Affine::scale(0.6)), source: Some(there.display().to_string()) }));
            doc.pages[1].layers[0].children.push(n);
        }
        let caption = doc.pages[0].layers.iter().flat_map(|l| l.children.iter()).find(|n| n.name == "Pie de foto").and_then(|n| if let Kind::Text(x) = &n.kind { Some(x.story) } else { None });
        if let Some(s) = caption.and_then(|s| doc.story_mut(s)) {
            for r in &mut s.paras[0].runs {
                r.fmt.family = "Garamond Antigua Pro".into();
            }
        }
        t.page = 1;
        t.need_fit = true;
        t.touch();
    }

    /// A drag in the Lienzos panel, as the pointer does it: the «B-Apertura» chip onto the fifth
    /// Lienzo («arrastre», let go; «arrastrando», still held), or the sixth Lienzo to the left
    /// half of the second one («mover»: it goes before it).
    fn form_test_drag(&mut self, ctx: &egui::Context, test: &str) {
        let pages: Vec<(usize, egui::Rect)> = ctx.data(|d| d.get_temp(egui::Id::unique("form-pages-rects"))).unwrap_or_default();
        let chips: Vec<(Option<usize>, egui::Rect)> = ctx.data(|d| d.get_temp(egui::Id::unique("form-master-chips"))).unwrap_or_default();
        let thumb = |i: usize| pages.iter().find(|(k, _)| *k == i).map(|(_, r)| *r);
        let (from, to) = if test == "mover" {
            (thumb(5).map(|r| r.center()), thumb(1).map(|r| egui::pos2(r.left() + r.width() * 0.25, r.center().y)))
        } else {
            (chips.iter().find(|(m, _)| *m == Some(1)).map(|(_, r)| r.center()), thumb(4).map(|r| r.center()))
        };
        let (Some(a), Some(b)) = (from, to) else { return };
        let button = |pos: egui::Pos2, pressed: bool| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
        let f = self.frame_no;
        match f {
            60 => self.pending_events.push(egui::Event::PointerMoved(a)),
            61 => self.pending_events.push(button(a, true)),
            62..=71 => self.pending_events.push(egui::Event::PointerMoved(a + (b - a) * ((f - 61) as f32 / 10.0))),
            74 if test != "arrastrando" => self.pending_events.push(button(b, false)),
            _ => {}
        }
    }

    /// The second Lienzo's text in three columns, balanced, chosen, with its options open.
    fn form_test_columns(&mut self) {
        let Some(t) = self.tab_mut() else { return };
        let Some(id) = t.doc.pages.get(1).and_then(|p| p.layers.iter().flat_map(|l| l.children.iter()).find(|n| n.name == "Texto principal (cont.)")).map(|n| n.id) else { return };
        let mut dlg = None;
        if let Some(Node { kind: Kind::Text(x), .. }) = t.doc.get_mut(id) {
            x.columns = 3;
            x.gutter = 12.0;
            x.opts.balance = true;
            dlg = Some(crate::dialogs::Dialog::TextFrame { columns: x.columns, gutter: x.gutter, inset: x.inset, valign: x.valign, opts: x.opts.clone() });
        }
        t.page = 1;
        t.sel = vec![id];
        t.need_fit = true;
        t.touch();
        self.dialog = dlg;
    }
}
