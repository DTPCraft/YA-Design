//! Modo AI, más herramientas: acciones rápidas sobre lo elegido (describir, resumir, traducir,
//! corregir, proponer titulares y escribir el texto alternativo), una biblioteca de indicaciones
//! que la persona guarda y reutiliza, los resultados que se insertan como texto, sustituyen un
//! texto o se copian, y el estado del servicio (sin clave, sin conexión, pensando) con las
//! acciones atenuadas cuando no pueden hacerse. Ninguna prueba envía nada a un servicio: con
//! YADESIGN_TEST el «servicio» es una respuesta de prueba que se fabrica aquí mismo.

use crate::app::{App, DocTab};
use crate::model::*;
use crate::theme::Tip;
use eframe::egui::{self, RichText, Vec2};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Los idiomas de «Traducir».
pub const LANGS: [&str; 9] = ["inglés", "francés", "alemán", "italiano", "portugués", "catalán", "gallego", "euskera", "español"];

/// Lo que el asistente hace con un clic sobre lo que hay elegido en el Lienzo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuickAction {
    Describe,
    Summarize,
    Translate,
    Correct,
    Headlines,
    AltText,
}

impl QuickAction {
    pub const ALL: [QuickAction; 6] = [QuickAction::Describe, QuickAction::Summarize, QuickAction::Translate, QuickAction::Correct, QuickAction::Headlines, QuickAction::AltText];

    pub fn name(self) -> &'static str {
        match self {
            QuickAction::Describe => "Describir",
            QuickAction::Summarize => "Resumir",
            QuickAction::Translate => "Traducir",
            QuickAction::Correct => "Corregir",
            QuickAction::Headlines => "Titulares",
            QuickAction::AltText => "Texto alternativo",
        }
    }

    pub fn tip(self) -> &'static str {
        match self {
            QuickAction::Describe => "Cuenta con palabras lo que hay elegido: qué es, cómo está colocado y de qué colores.",
            QuickAction::Summarize => "Resume en una o dos frases el texto elegido.",
            QuickAction::Translate => "Traduce el texto elegido al idioma de abajo, conservando los párrafos.",
            QuickAction::Correct => "Corrige ortografía, gramática y puntuación sin cambiar el sentido.",
            QuickAction::Headlines => "Propone cinco titulares breves para el texto elegido.",
            QuickAction::AltText => "Escribe una frase que describa lo elegido para quien no lo ve.",
        }
    }

    /// Si trabaja con las palabras de los textos elegidos (si no, basta con cualquier objeto).
    pub fn needs_text(self) -> bool {
        matches!(self, QuickAction::Summarize | QuickAction::Translate | QuickAction::Correct | QuickAction::Headlines)
    }

    /// Lo que se ve en la conversación como lo pedido.
    pub fn shown(self, lang: &str) -> String {
        match self {
            QuickAction::Translate => format!("Traducir al {lang}"),
            QuickAction::Describe => "Describir lo elegido".into(),
            QuickAction::Summarize => "Resumir el texto elegido".into(),
            QuickAction::Correct => "Corregir el texto elegido".into(),
            QuickAction::Headlines => "Proponer titulares para el texto".into(),
            QuickAction::AltText => "Escribir el texto alternativo".into(),
        }
    }

    /// Lo que se envía al modelo: la instrucción y el material elegido.
    pub fn prompt(self, m: &Material, lang: &str) -> String {
        let text = clip(&m.text, 6000);
        let objects = clip(&m.objects, 3000);
        let both = if m.n_text > 0 && m.n_other > 0 { format!("{objects}\nTextos:\n{text}") } else if m.n_text > 0 { format!("Textos:\n{text}") } else { objects.clone() };
        match self {
            QuickAction::Describe => format!("Describe en español, en dos o tres frases claras, lo que hay elegido en el Lienzo: qué es, cómo está colocado, sus colores y lo que dice. Responde solo con la descripción, sin usar herramientas ni cambiar el documento.\n\nElegido:\n{both}"),
            QuickAction::Summarize => format!("Resume en español el texto siguiente en una o dos frases, sin añadir nada que no diga. Responde solo con el resumen, sin usar herramientas.\n\nTexto:\n{text}"),
            QuickAction::Translate => format!("Traduce al {lang} el texto siguiente. Conserva los párrafos, la puntuación y el tono. Responde solo con la traducción, sin explicaciones ni herramientas.\n\nTexto:\n{text}"),
            QuickAction::Correct => format!("Corrige la ortografía, la gramática y la puntuación del texto siguiente sin cambiar su sentido ni su tono, en su mismo idioma. Responde solo con el texto corregido, sin explicaciones ni herramientas.\n\nTexto:\n{text}"),
            QuickAction::Headlines => format!("Propón cinco titulares breves y distintos para el texto siguiente, en su mismo idioma. Escríbelos uno por línea, numerados (1. 2. 3. …), sin explicaciones ni herramientas.\n\nTexto:\n{text}"),
            QuickAction::AltText => format!("Escribe un texto alternativo, para personas que no pueden ver lo elegido: una sola frase de menos de 125 caracteres, en español, sin empezar por «Imagen de». Responde solo con la frase, sin usar herramientas.\n\nElegido:\n{both}"),
        }
    }
}

/// Un trozo de texto del tamaño que se envía como mucho.
fn clip(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let mut t: String = s.chars().take(max).collect();
        t.push('…');
        t
    }
}

/// Lo que hay elegido, para el modelo: las palabras de los textos y cómo son los demás objetos.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Material {
    /// Los textos elegidos, uno tras otro separados por una línea en blanco.
    pub text: String,
    /// Los demás objetos, uno por línea (nombre, tipo, medidas y colores).
    pub objects: String,
    pub n_text: usize,
    pub n_other: usize,
}

const MM: f64 = 72.0 / 25.4;

fn kind_name(n: &Node) -> String {
    match &n.kind {
        Kind::Group => "grupo".into(),
        Kind::Pixel(_) => "imagen".into(),
        Kind::Text(_) => "texto".into(),
        Kind::Adjust(_) => "ajuste".into(),
        Kind::Shape(s) => match &s.geom {
            Geom::Rect { .. } => "rectángulo".into(),
            Geom::Ellipse { .. } => "elipse".into(),
            Geom::Polygon { star: true, .. } => "estrella".into(),
            Geom::Polygon { .. } => "polígono".into(),
            Geom::Path(_) => "trazado".into(),
            Geom::Code(c) => format!("código {}", c.kind.name()),
            Geom::Math(_) => "fórmula".into(),
            Geom::Table(_) => "tabla".into(),
            Geom::Chart(_) => "gráfico".into(),
            Geom::Diagram(_) => "diagrama".into(),
            _ => "forma".into(),
        },
    }
}

fn hex(c: Rgba) -> String {
    let [r, g, b, _] = c.to_u8();
    format!("#{r:02X}{g:02X}{b:02X}")
}

/// Lo que hay elegido en el Lienzo de `tab` (los grupos se miran por dentro).
pub fn material_of(tab: &DocTab) -> Material {
    let mut m = Material::default();
    let mut texts: Vec<String> = vec![];
    fn visit(tab: &DocTab, n: &Node, m: &mut Material, texts: &mut Vec<String>, depth: usize) {
        match &n.kind {
            Kind::Text(t) => {
                if let Some(st) = tab.doc.story(t.story) {
                    let s = st.plain_text();
                    if !s.trim().is_empty() {
                        texts.push(s);
                        m.n_text += 1;
                    }
                }
            }
            Kind::Group if depth < 3 && !n.children.is_empty() => {
                for c in &n.children {
                    visit(tab, c, m, texts, depth + 1);
                }
            }
            _ => {
                let b = n.page_bounds().unwrap_or_default();
                let mut line = format!("- «{}» · {} · {:.0} × {:.0} mm", n.name, kind_name(n), b.width() / MM, b.height() / MM);
                if let Kind::Shape(s) = &n.kind {
                    if let Some(c) = s.fill.main_color() {
                        line.push_str(&format!(" · relleno {}", hex(c)));
                    }
                }
                m.objects.push_str(&line);
                m.objects.push('\n');
                m.n_other += 1;
            }
        }
    }
    for n in tab.selected() {
        visit(tab, n, &mut m, &mut texts, 0);
    }
    m.text = texts.join("\n\n");
    m
}

/// Los elementos de una respuesta en lista («1. …», «- …», «• …»), sin su marca ni sus comillas;
/// vacío si no es una lista de al menos dos.
pub fn list_items(text: &str) -> Vec<String> {
    let mut out = vec![];
    for l in text.lines() {
        let t = l.trim();
        if t.is_empty() {
            continue;
        }
        let digits = t.chars().take_while(|c| c.is_ascii_digit()).count();
        let rest = if digits > 0 && digits <= 2 && t[digits..].starts_with(['.', ')', ':']) {
            Some(&t[digits + 1..])
        } else if t.starts_with(['-', '•', '*', '–']) {
            Some(t.trim_start_matches(['-', '•', '*', '–']))
        } else {
            None
        };
        if let Some(r) = rest {
            let r = r.trim().trim_matches(['«', '»', '"', '“', '”']).trim().to_string();
            if !r.is_empty() && r.chars().count() <= 240 {
                out.push(r);
            }
        }
    }
    if out.len() >= 2 {
        out
    } else {
        vec![]
    }
}

/// Cómo está el servicio.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Ready,
    NoKey,
    Offline,
    BadKey,
    Busy,
}

/// De un error del servicio: el mensaje para la persona, y si es de la conexión o de la clave.
pub fn explain_error(e: &str) -> (String, Status) {
    let l = e.to_lowercase();
    let offline = ["could not resolve", "couldn't resolve", "failed to connect", "couldn't connect", "connection refused", "timed out", "timeout", "network is unreachable", "ssl connect", "sin conexión", "no route to host"].iter().any(|k| l.contains(k));
    if offline {
        return ("Sin conexión con el servicio: revisa Internet (o la dirección del modelo) y pulsa Reintentar.".into(), Status::Offline);
    }
    let key = ["api-key", "api key", "authentication", "invalid x-api-key", "unauthorized", "401", "incorrect api"].iter().any(|k| l.contains(k));
    if key {
        return ("El servicio no acepta la clave: revísala en los ajustes del asistente.".into(), Status::BadKey);
    }
    (e.to_string(), Status::Ready)
}

// ---------------------------------------------------------------------------------------------
// La biblioteca de indicaciones

/// Una indicación guardada.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SavedPrompt {
    pub title: String,
    pub text: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Library {
    pub items: Vec<SavedPrompt>,
}

fn library_path() -> Option<PathBuf> {
    crate::brand::settings_dir().map(|d| d.join("ai-prompts.json"))
}

impl Library {
    pub fn load() -> Library {
        library_path().and_then(|p| Library::load_from(&p)).unwrap_or_default()
    }
    pub fn load_from(p: &Path) -> Option<Library> {
        std::fs::read(p).ok().and_then(|b| serde_json::from_slice(&b).ok())
    }
    pub fn save(&self) {
        if std::env::var_os("YADESIGN_TEST").is_some() {
            return;
        }
        if let Some(p) = library_path() {
            let _ = self.save_to(&p);
        }
    }
    pub fn save_to(&self, p: &Path) -> Result<(), String> {
        if let Some(d) = p.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        let b = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(p, b).map_err(|e| e.to_string())
    }
    /// Guarda una indicación (la del mismo nombre se sustituye). Falso si no hay nombre o texto.
    pub fn add(&mut self, title: &str, text: &str) -> bool {
        let (title, text) = (title.trim(), text.trim());
        if title.is_empty() || text.is_empty() {
            return false;
        }
        match self.items.iter_mut().find(|i| i.title.to_lowercase() == title.to_lowercase()) {
            Some(i) => i.text = text.to_string(),
            None => self.items.push(SavedPrompt { title: title.to_string(), text: text.to_string() }),
        }
        true
    }
    pub fn remove(&mut self, i: usize) {
        if i < self.items.len() {
            self.items.remove(i);
        }
    }
}

/// Un nombre corto para una indicación escrita: sus primeras palabras.
pub fn title_for(text: &str) -> String {
    let t: String = text.split_whitespace().take(5).collect::<Vec<_>>().join(" ");
    let t = t.trim_end_matches(['.', ',', ':', ';']).to_string();
    if t.chars().count() > 34 {
        format!("{}…", t.chars().take(33).collect::<String>())
    } else {
        t
    }
}

// ---------------------------------------------------------------------------------------------
// Lo que hacen los resultados en el documento

/// La letra y la forma del primer texto elegido (para que lo nuevo se parezca a lo que ya hay).
fn first_format(tab: &DocTab) -> (CharFmt, ParaFmt, String) {
    for n in tab.selected() {
        if let Kind::Text(t) = &n.kind {
            if let Some(p) = tab.doc.story(t.story).and_then(|s| s.paras.first()) {
                return (p.runs.first().map(|r| r.fmt.clone()).unwrap_or_default(), p.fmt.clone(), p.style.clone());
            }
        }
    }
    (CharFmt { size: 14.0, ..Default::default() }, ParaFmt::default(), "[Párrafo básico]".into())
}

/// Pone `text` en un texto nuevo del Lienzo en vista: bajo lo elegido (a su ancho) o dentro de los
/// márgenes de la página. Devuelve su id. (Un paso del historial lo da quien llama.)
pub fn insert_text(tab: &mut DocTab, text: &str, name: &str) -> Option<u64> {
    let page = tab.page;
    let pg = tab.pages().get(page)?.clone();
    let (cf, pf, style) = first_format(tab);
    let chosen = tab.sel_bounds();
    let w = chosen.map(|b| b.width().max(160.0)).unwrap_or((pg.w - pg.margins[1] - pg.margins[3]).max(160.0)).min(pg.w.max(160.0));
    let x = chosen.map(|b| b.x0).unwrap_or(pg.margins[3]).clamp(0.0, (pg.w - w).max(0.0));
    let per_line = (w / (cf.size * 0.5).max(1.0)).max(8.0);
    let lines: f64 = text.split('\n').map(|l| (l.chars().count() as f64 / per_line).ceil().max(1.0)).sum();
    let h = (lines * cf.size * 1.35 + 8.0).max(cf.size * 2.0);
    let y = chosen.map(|b| b.y1 + 12.0).unwrap_or(pg.margins[0]);
    let y = if y + h > pg.h { (pg.h - h - 12.0).max(0.0) } else { y };
    let paras: Vec<Para> = text.split('\n').map(|l| Para::new(l, &style, cf.clone(), pf.clone())).collect();
    let (node, _) = crate::sample::text_node(&mut tab.doc, name, x, y, w, h, paras, 1);
    let id = node.id;
    tab.insert(page, node);
    tab.sel = vec![id];
    Some(id)
}

/// Cambia las palabras del texto `id` por `text`, con la letra y el formato del primer párrafo.
pub fn replace_text(tab: &mut DocTab, id: u64, text: &str) -> bool {
    let Some(Kind::Text(td)) = tab.doc.get(id).map(|n| n.kind.clone()) else { return false };
    let Some(st) = tab.doc.stories.iter_mut().find(|s| s.id == td.story) else { return false };
    let (cf, pf, style) = st.paras.first().map(|p| (p.runs.first().map(|r| r.fmt.clone()).unwrap_or_default(), p.fmt.clone(), p.style.clone())).unwrap_or_default();
    st.paras = text.split('\n').map(|l| Para::new(l, &style, cf.clone(), pf.clone())).collect();
    true
}

/// El único texto elegido, si hay uno solo.
pub fn single_text(tab: &DocTab) -> Option<u64> {
    let v: Vec<u64> = tab.selected().into_iter().filter(|n| matches!(n.kind, Kind::Text(_))).map(|n| n.id).collect();
    (v.len() == 1 && tab.sel.len() == 1).then(|| v[0])
}

/// Qué botón de una respuesta se pulsó.
#[derive(Clone, Debug, PartialEq)]
pub enum LineAct {
    Insert(String),
    Replace(String),
    Copy(String),
    Name(String),
}

/// Los botones bajo una respuesta del asistente (o, si es una lista de titulares, bajo cada
/// elemento). `can_replace`: hay un solo texto elegido; `can_insert`: hay documento. Devuelve lo
/// que se pulsó.
pub fn line_buttons(ui: &mut egui::Ui, pal: &crate::theme::Pal, text: &str, action: Option<QuickAction>, can_replace: bool, can_insert: bool) -> Option<LineAct> {
    let mut out = None;
    let items = if matches!(action, Some(QuickAction::Headlines)) { list_items(text) } else { vec![] };
    let small = |ui: &mut egui::Ui, label: &str, enabled: bool, tip: &str, why: &str| -> bool {
        let r = ui.add_enabled(enabled, egui::Button::new(RichText::new(label).size(11.0)).small());
        let r = if enabled { r.tip(tip.to_string()) } else { r.on_disabled_hover_text(why.to_string()) };
        r.clicked()
    };
    if !items.is_empty() {
        for (k, it) in items.iter().enumerate() {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                ui.label(RichText::new(format!("{}.", k + 1)).size(11.0).color(pal.muted));
                ui.add(egui::Label::new(RichText::new(it).size(12.0).color(pal.ink)).wrap());
            });
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                ui.add_space(14.0);
                if small(ui, "Usar", can_replace, "Pone este titular en el texto elegido", "Elige un solo texto en el Lienzo") {
                    out = Some(LineAct::Replace(it.clone()));
                }
                if small(ui, "Insertar", can_insert, "Lo pone en un texto nuevo del Lienzo", "Abre un documento") {
                    out = Some(LineAct::Insert(it.clone()));
                }
            });
        }
        return out;
    }
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(4.0, 3.0);
        if small(ui, "Insertar", can_insert, "Lo pone en un texto nuevo del Lienzo", "Abre un documento") {
            out = Some(LineAct::Insert(text.to_string()));
        }
        if matches!(action, Some(QuickAction::Translate | QuickAction::Correct)) && small(ui, "Reemplazar", can_replace, "Cambia las palabras del texto elegido por este resultado (se deshace con ⌘Z)", "Elige un solo texto en el Lienzo") {
            out = Some(LineAct::Replace(text.to_string()));
        }
        if matches!(action, Some(QuickAction::AltText)) && small(ui, "Poner de nombre", can_insert, "Lo guarda como nombre del objeto elegido (se ve en Capas)", "Elige un objeto en el Lienzo") {
            out = Some(LineAct::Name(text.to_string()));
        }
        if small(ui, "Copiar", true, "Lo copia para pegarlo donde quieras", "") {
            out = Some(LineAct::Copy(text.to_string()));
        }
    });
    out
}

/// La respuesta de prueba (nunca hay red en las pruebas): según lo pedido.
fn test_answer(prompt: &str) -> String {
    if prompt.contains("cinco titulares") {
        "1. Un título que llama la atención\n2. Todo lo que hay que saber en un vistazo\n3. La idea principal, sin rodeos\n4. Lo importante empieza aquí\n5. Cinco palabras para abrir el texto".into()
    } else if prompt.contains("Traduce al") {
        "Welcome to YA! Design: illustration, layout and photo editing in a single app.".into()
    } else if prompt.contains("Corrige la ortografía") {
        "Bienvenida a YA! Design: ilustración, maquetación e imagen en una sola aplicación.".into()
    } else if prompt.contains("texto alternativo") {
        "Cartel azul con un título grande y un código QR bajo el texto.".into()
    } else {
        "Respuesta de prueba: no se ha enviado nada a ningún servicio.".into()
    }
}

impl App {
    /// Cómo está el servicio ahora: sin clave, sin conexión, pensando o listo.
    pub(crate) fn ai_status(&mut self) -> Status {
        if self.ai.busy {
            return Status::Busy;
        }
        let cfg = self.ai.cfg.clone().unwrap_or_default();
        // Un modelo en este ordenador (Ollama, LM Studio...) no pide clave.
        let local = cfg.provider == crate::aimode::Provider::OpenAi && !cfg.base_url.contains("openai.com");
        let has_key = local || self.ai.key_known.is_some_and(|k| k.0 == cfg.provider && k.1);
        if !has_key {
            return Status::NoKey;
        }
        match self.ai.more.problem {
            Some(Status::Offline) => Status::Offline,
            Some(Status::BadKey) => Status::BadKey,
            _ => Status::Ready,
        }
    }

    /// El servicio de prueba: una respuesta hecha aquí (o el error que la prueba pida) en lugar de
    /// una petición a Internet.
    pub(crate) fn ai_fake_request(&mut self) {
        let last = self.ai.messages.iter().rev().find_map(|m| if m.get("role").and_then(|r| r.as_str()) == Some("user") { m.get("content").and_then(|c| c.as_str()).map(str::to_string) } else { None }).unwrap_or_default();
        let res = match self.ai.more.test_reply.clone() {
            Some(Err(e)) => Err(e),
            Some(Ok(t)) => Ok(t),
            None => Ok(test_answer(&last)),
        };
        let (tx, rx) = std::sync::mpsc::channel();
        let provider = self.ai.cfg.clone().unwrap_or_default().provider;
        let _ = tx.send(res.map(|t| match provider {
            crate::aimode::Provider::Anthropic => serde_json::json!({"content": [{"type": "text", "text": t}]}),
            crate::aimode::Provider::OpenAi => serde_json::json!({"choices": [{"message": {"role": "assistant", "content": t}}]}),
        }));
        self.ai.rx = Some(rx);
        self.ai.busy = true;
        self.ai.error = None;
    }

    /// Una acción rápida: lo elegido y la instrucción van al modelo; la conversación muestra solo
    /// lo pedido.
    pub(crate) fn ai_quick(&mut self, a: QuickAction) {
        let Some(tab) = self.tab() else { return };
        let m = material_of(tab);
        let lang = LANGS[self.ai.more.lang.min(LANGS.len() - 1)];
        let prompt = a.prompt(&m, lang);
        self.ai.more.pending = Some(a);
        self.ai_send_as(a.shown(lang), prompt);
    }

    /// Por qué una acción no puede hacerse ahora (None: puede).
    pub(crate) fn ai_why_not(&mut self, a: QuickAction) -> Option<&'static str> {
        let Some(tab) = self.tab() else { return Some("No hay ningún documento abierto.") };
        let m = material_of(tab);
        let any = m.n_text + m.n_other > 0;
        match self.ai_status() {
            Status::Busy => return Some("Esperando la respuesta del asistente…"),
            Status::NoKey => return Some("Falta la clave del servicio: escríbela en los ajustes del asistente."),
            Status::Offline => return Some("Sin conexión con el servicio: pulsa Reintentar cuando vuelva."),
            Status::BadKey => return Some("El servicio no acepta la clave: revísala en los ajustes del asistente."),
            Status::Ready => {}
        }
        if a.needs_text() && m.n_text == 0 {
            return Some("Elige un texto en el Lienzo.");
        }
        if !a.needs_text() && !any {
            return Some("Elige algo en el Lienzo.");
        }
        None
    }

    /// La tarjeta «Acciones rápidas».
    pub(crate) fn ai_actions_card(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        let mut go: Option<QuickAction> = None;
        let reasons: Vec<Option<&'static str>> = QuickAction::ALL.iter().map(|a| self.ai_why_not(*a)).collect();
        let (n_text, n_other) = self.tab().map(|t| {
            let m = material_of(t);
            (m.n_text, m.n_other)
        }).unwrap_or((0, 0));
        let mut lang = self.ai.more.lang.min(LANGS.len() - 1);
        crate::theme::section(ui, &pal, "Acciones rápidas", None, |ui| {            let gap = 6.0;
            let w = ((ui.available_width() - gap) / 2.0).floor();
            for pair in QuickAction::ALL.chunks(2) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for a in pair {
                        let i = QuickAction::ALL.iter().position(|x| x == a).unwrap_or(0);
                        let why = reasons[i];
                        let r = ui.add_enabled_ui(why.is_none(), |ui| crate::theme::fit_button(ui, w, a.name())).inner;
                        let r = match why {
                            Some(msg) => r.on_disabled_hover_text(msg),
                            None => r.tip(a.tip()),
                        };
                        if r.clicked() {
                            go = Some(*a);
                        }
                    }
                });
            }
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                crate::theme::fit_label(ui, 56.0, "Traducir al");
                crate::theme::combo("ai-lang").width((ui.available_width() - 4.0).max(60.0)).selected_text(LANGS[lang]).show_ui(ui, |ui| {
                    for (i, l) in LANGS.iter().enumerate() {
                        ui.selectable_value(&mut lang, i, *l);
                    }
                });
            });
            let what = match (n_text, n_other) {
                (0, 0) => "Nada elegido".to_string(),
                (1, 0) => "1 texto elegido".to_string(),
                (t, 0) => format!("{t} textos elegidos"),
                (0, 1) => "1 objeto elegido".to_string(),
                (0, o) => format!("{o} objetos elegidos"),
                (t, o) => format!("{t} texto{} y {o} objeto{} elegidos", if t == 1 { "" } else { "s" }, if o == 1 { "" } else { "s" }),
            };
            ui.label(RichText::new(what).size(11.0).color(pal.muted));
        });
        self.ai.more.lang = lang;
        if let Some(a) = go {
            self.ai_quick(a);
        }
    }

    /// La línea de estado del asistente: un punto de color, qué pasa y, si hace falta, el botón.
    pub(crate) fn ai_status_row(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        let st = self.ai_status();
        let (color, text, tip) = match st {
            Status::Ready => (egui::Color32::from_rgb(0x30, 0xB0, 0x50), "Listo", "El asistente está listo: escribe lo que quieres o usa las acciones rápidas."),
            Status::NoKey => (egui::Color32::from_rgb(0xE0, 0x90, 0x20), "Sin clave", "Escribe la clave del servicio en los ajustes del asistente (se guarda en el llavero del sistema). Hasta entonces las acciones están atenuadas."),
            Status::Offline => (egui::Color32::from_rgb(0xD0, 0x40, 0x40), "Sin conexión", "No se pudo hablar con el servicio. Revisa Internet (o la dirección del modelo) y pulsa Reintentar."),
            Status::BadKey => (egui::Color32::from_rgb(0xD0, 0x40, 0x40), "Clave no válida", "El servicio no acepta la clave: vuelve a escribirla en los ajustes."),
            Status::Busy => (pal.accent, "Pensando…", "Esperando la respuesta del asistente."),
        };
        let mut retry = false;
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(Vec2::splat(10.0), egui::Sense::hover());
            ui.painter().circle_filled(r.center(), 4.0, color);
            ui.label(RichText::new(text).size(11.5).color(pal.muted)).tip(tip);
            if matches!(st, Status::Offline) {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("Reintentar").tip("Vuelve a enviar lo último que pediste").clicked() {
                        retry = true;
                    }
                });
            }
        });
        if retry {
            self.ai.more.problem = None;
            self.ai.error = None;
            if self.ai.messages.last().and_then(|m| m.get("role")).and_then(|r| r.as_str()) == Some("user") {
                self.ai_request();
            }
        }
    }

    /// Lo que hace el botón de una respuesta.
    pub(crate) fn ai_line_act(&mut self, ctx: &egui::Context, act: LineAct) {
        let now = self.graph.now;
        match act {
            LineAct::Copy(t) => {
                ctx.copy_text(t);
                self.notify("Copiado.", now);
            }
            LineAct::Insert(t) => {
                let name: String = t.chars().take(24).collect();
                self.edit("Insertar texto del asistente", |tab| {
                    insert_text(tab, &t, &name);
                });
                self.notify("Texto insertado en el Lienzo.", now);
            }
            LineAct::Replace(t) => {
                let id = self.tab().and_then(single_text);
                if let Some(id) = id {
                    self.edit("Reemplazar texto con el asistente", |tab| {
                        replace_text(tab, id, &t);
                    });
                    self.notify("Texto reemplazado.", now);
                }
            }
            LineAct::Name(t) => {
                let ids: Vec<u64> = self.tab().map(|tab| tab.sel.clone()).unwrap_or_default();
                if !ids.is_empty() {
                    let name: String = t.chars().take(120).collect();
                    self.edit("Texto alternativo", |tab| {
                        for id in &ids {
                            if let Some(n) = tab.doc.get_mut(*id) {
                                n.name = name.clone();
                            }
                        }
                    });
                    self.notify("Guardado como nombre del objeto.", now);
                }
            }
        }
    }

    /// La biblioteca de indicaciones: las que guardó la persona, para usarlas con un clic.
    pub(crate) fn ai_library_card(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        if self.ai.more.lib.is_none() {
            self.ai.more.lib = Some(Library::load());
        }
        let mut lib = self.ai.more.lib.clone().unwrap_or_default();
        let before = lib.clone();
        let mut use_text: Option<String> = None;
        let mut remove: Option<usize> = None;
        let mut title = std::mem::take(&mut self.ai.more.new_title);
        let typed = self.ai.input.clone();
        let mut save = false;
        crate::theme::fold_section(ui, &pal, "ai-library", "Biblioteca de indicaciones", false, |ui| {            if lib.items.is_empty() {
                crate::theme::empty_state(ui, &pal, "Ninguna indicación guardada", "Escribe una indicación en la caja de abajo, ponle nombre aquí y pulsa Guardar.");
            }
            for (i, it) in lib.items.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    let w = (ui.available_width() - 26.0).max(40.0);
                    let r = ui.add_sized([w, ui.spacing().interact_size.y], egui::Button::new(RichText::new(&it.title).size(12.0)).truncate()).tip(it.text.clone());
                    if r.clicked() {
                        use_text = Some(it.text.clone());
                    }
                    if ui.small_button("×").tip("Quitar de la biblioteca").clicked() {
                        remove = Some(i);
                    }
                });
            }
            ui.add_space(2.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                let w = (ui.available_width() - 62.0).max(50.0);
                ui.add(egui::TextEdit::singleline(&mut title).desired_width(w).hint_text("Nombre"));
                let can = !typed.trim().is_empty();
                let r = ui.add_enabled(can, egui::Button::new("Guardar"));
                let r = if can { r.tip("Guarda la indicación escrita con este nombre (si no pones nombre, usa sus primeras palabras)") } else { r.on_disabled_hover_text("Escribe antes la indicación en la caja de abajo") };
                if r.clicked() {
                    save = true;
                }
            });
        });
        if let Some(i) = remove {
            lib.remove(i);
        }
        if save {
            let name = if title.trim().is_empty() { title_for(&typed) } else { title.trim().to_string() };
            if lib.add(&name, &typed) {
                title.clear();
            }
        }
        if let Some(t) = use_text {
            self.ai.input = t;
        }
        self.ai.more.new_title = title;
        if lib != before {
            lib.save();
            self.ai.more.lib = Some(lib);
        }
    }
}

/// Lo que guarda el estado extra del asistente.
#[derive(Default)]
pub struct AiMore {
    /// El idioma de «Traducir» (su lugar en `LANGS`).
    pub lang: usize,
    pub lib: Option<Library>,
    pub new_title: String,
    /// El último problema del servicio (sin conexión o clave no válida), hasta reintentar.
    pub problem: Option<Status>,
    /// La acción rápida que espera su respuesta.
    pub pending: Option<QuickAction>,
    /// En las pruebas: lo que el «servicio» responde (o el error), en vez de la respuesta hecha.
    pub test_reply: Option<Result<String, String>>,
}

/// Las comprobaciones de --selftest: lo elegido, las instrucciones, las listas, la biblioteca, los
/// resultados en el documento y los estados, sin enviar nada a ningún servicio.
pub fn selftest_checks(fonts: &crate::text::FontDb) -> Vec<(String, bool)> {
    let mut out = vec![];
    // Un documento con un texto, un rectángulo y un grupo con otro texto.
    let mut doc = crate::sample::new_document(&crate::sample::NewDoc {
        title: "Prueba".into(),
        kind: DocKind::Vector,
        w: 595.0,
        h: 842.0,
        pages: 1,
        facing: false,
        margins: 36.0,
        columns: 1,
        gutter: 12.0,
        bleed: 0.0,
        dpi: 300.0,
        unit: Unit::Mm,
        color: ColorMode::Rgb,
        profile: None,
        transparent: false,
    });
    let cf = CharFmt { size: 18.0, ..Default::default() };
    let paras = vec![Para::new("Hola mundo", "[Párrafo básico]", cf.clone(), ParaFmt::default()), Para::new("Segundo párrafo", "[Párrafo básico]", cf.clone(), ParaFmt::default())];
    let (t1, _) = crate::sample::text_node(&mut doc, "Título", 60.0, 100.0, 300.0, 60.0, paras, 1);
    let t1id = t1.id;
    let rid = doc.new_id();
    let rect = Node::new(rid, "Caja", Kind::Shape(ShapeData { geom: Geom::Rect { w: 100.0, h: 50.0, r: 0.0, rc: None, ck: None }, fill: Paint::Solid(Rgba::hex(0x2E5B8A)), stroke: StrokeStyle::default(), xf: Xf::translate(50.0, 300.0), frame: false }));
    let mut tab = DocTab::new(doc, None);
    tab.insert(0, t1);
    tab.insert(0, rect);
    tab.relayout(fonts);
    // Nada elegido, un texto, un texto y una caja.
    tab.sel = vec![];
    let none = material_of(&tab);
    tab.sel = vec![t1id];
    let one = material_of(&tab);
    tab.sel = vec![t1id, rid];
    let both = material_of(&tab);
    let counts = none.n_text + none.n_other == 0 && one.n_text == 1 && one.n_other == 0 && one.text == "Hola mundo\nSegundo párrafo" && both.n_text == 1 && both.n_other == 1 && both.objects.contains("Caja") && both.objects.contains("#2E5B8A");
    out.push((format!("AI: lo elegido se reúne en palabras y objetos (nada {}/{}, un texto {}/{}, texto y caja {}/{})", none.n_text, none.n_other, one.n_text, one.n_other, both.n_text, both.n_other), counts));
    // Las instrucciones llevan el material y el idioma, y piden solo el resultado.
    let tr = QuickAction::Translate.prompt(&one, "francés");
    let hl = QuickAction::Headlines.prompt(&one, "inglés");
    let alt = QuickAction::AltText.prompt(&both, "inglés");
    let ds = QuickAction::Describe.prompt(&both, "inglés");
    let prompts = tr.contains("francés") && tr.contains("Hola mundo") && tr.contains("sin explicaciones") && hl.contains("cinco titulares") && alt.contains("125") && alt.contains("Caja") && ds.contains("Caja") && ds.contains("Hola mundo") && QuickAction::ALL.iter().all(|a| !a.name().is_empty() && !a.tip().is_empty());
    out.push(("AI: cada acción rápida arma su instrucción con el texto elegido, el idioma y la orden de responder solo con el resultado".into(), prompts));
    // Las listas de titulares.
    let l1 = list_items("1. Primero\n2) «Segundo»\n3. Tercero");
    let l2 = list_items("- Uno\n• Dos");
    let l3 = list_items("Una sola frase sin lista.");
    out.push((format!("AI: una respuesta en lista se separa en elementos sin marcas ni comillas ({}, {}, {})", l1.len(), l2.len(), l3.len()), l1 == ["Primero", "Segundo", "Tercero"] && l2 == ["Uno", "Dos"] && l3.is_empty()));
    // Insertar un texto: bajo lo elegido, con su letra; deshacer lo quita.
    let n0 = tab.doc.pages[0].layers.iter().map(|l| l.children.len()).sum::<usize>();
    tab.sel = vec![t1id];
    let new_id = insert_text(&mut tab, "Titular uno\nTitular dos", "Titular");
    let ok_ins = new_id.is_some_and(|id| {
        let n = tab.doc.get(id);
        let below = n.and_then(|n| n.page_bounds()).zip(tab.doc.get(t1id).and_then(|n| n.page_bounds())).is_some_and(|(a, b)| a.y0 >= b.y1);
        let size = match n.map(|n| &n.kind) {
            Some(Kind::Text(t)) => tab.doc.story(t.story).and_then(|s| s.paras.first()).and_then(|p| p.runs.first()).map(|r| r.fmt.size),
            _ => None,
        };
        below && size == Some(18.0) && tab.doc.pages[0].layers.iter().map(|l| l.children.len()).sum::<usize>() == n0 + 1
    });
    out.push(("AI: «Insertar» pone el resultado en un texto nuevo bajo lo elegido, con la letra del texto elegido".into(), ok_ins));
    // Reemplazar: solo con un texto elegido.
    tab.sel = vec![t1id];
    let single = single_text(&tab) == Some(t1id);
    let replaced = replace_text(&mut tab, t1id, "Nuevo\ntexto") && tab.doc.get(t1id).and_then(|n| if let Kind::Text(t) = &n.kind { tab.doc.story(t.story).map(|s| s.plain_text()) } else { None }).as_deref() == Some("Nuevo\ntexto");
    tab.sel = vec![t1id, rid];
    out.push(("AI: «Reemplazar» cambia las palabras del único texto elegido (con dos objetos elegidos no se ofrece)".into(), single && replaced && single_text(&tab).is_none()));
    // La biblioteca: guardar, sustituir por nombre, quitar, ir al disco y volver.
    let mut lib = Library::default();
    let a = lib.add("Cartel", "Haz un cartel con un título grande");
    let b = lib.add("cartel", "Haz un cartel con un subtítulo");
    let c = lib.add("  ", "algo");
    let d = lib.add("Paleta", "Pasa los colores a una paleta cálida");
    let path = std::env::temp_dir().join(format!("yadesign-ia-prueba-{}.json", std::process::id()));
    let saved = lib.save_to(&path).is_ok();
    let back = Library::load_from(&path);
    let _ = std::fs::remove_file(&path);
    lib.remove(0);
    out.push((format!("AI: la biblioteca guarda indicaciones, sustituye la del mismo nombre, rechaza las sin nombre y vuelve del disco igual ({} indicaciones)", back.as_ref().map_or(0, |l| l.items.len())), a && b && !c && d && saved && back.as_ref().is_some_and(|l| l.items.len() == 2 && l.items[0].text.contains("subtítulo")) && lib.items.len() == 1 && title_for("Haz un cartel con un título grande y más.").starts_with("Haz un cartel con un")));
    // Los errores del servicio se explican y marcan el estado.
    let (m1, s1) = explain_error("curl: (6) Could not resolve host: api.anthropic.com");
    let (m2, s2) = explain_error("invalid x-api-key");
    let (_, s3) = explain_error("overloaded_error: Overloaded");
    out.push(("AI: «sin conexión» y «clave no válida» se reconocen y se explican en español; otros errores quedan como llegan".into(), s1 == Status::Offline && m1.contains("Reintentar") && s2 == Status::BadKey && m2.contains("clave") && s3 == Status::Ready));
    out
}
