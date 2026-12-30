//! Documents and the system (macOS). Two things make YA! Design the app for its own files on the Mac:
//!
//! - The Info.plist of its app bundle (assets/macos-Info.plist: the one text the bundle made beside
//!   the bare program, src/macbundle.rs, and the installer's, packaging/macos/build-dmg.sh, are both
//!   made from). It exports the document type `app.yadesign.document` (.presscraft, «Documento de
//!   YA! Design», with its icon) so the Finder knows what those files are, names YA! Design as their
//!   owner and as another choice of «Abrir con» for PDF, SVG, EPS, AI and pictures.
//! - The files the system then asks it to open (a double click in the Finder, a drop on the Dock icon,
//!   `open -a`): winit's application delegate keeps their paths, also those that come at launch
//!   before the window exists (`winit::platform::macos::take_opened_files`), and
//!   `App::open_requested_files` opens each in a new tab, once a frame.
//!
//! Files named on the command line (`open -a … --args file`, and every other system) open at start
//! (`files_from_args`, lib.rs).

use crate::app::App;
use eframe::egui;
use std::path::PathBuf;

/// The Info.plist of the app bundle, with `@VERSION@` where the version goes.
const INFO_PLIST: &str = include_str!("../assets/macos-Info.plist");

/// The app bundle's Info.plist for `version`.
pub fn info_plist(version: &str) -> String {
    INFO_PLIST.replace("@VERSION@", version).replace("@BUILD_NUMBER@", &crate::brand::build_number())
}

/// The files named in the program's `args` (the first is the program): the ones to open at start.
/// Options (`--screenshot <png>`, `--studio <mode>`) and what the system adds on its own (`-psn_…`,
/// and the `-NS…` and `-Apple…` settings with their value) are left out.
pub fn files_from_args(args: &[String]) -> Vec<PathBuf> {
    let mut files = vec![];
    let mut skip = false;
    for a in args.iter().skip(1) {
        if skip {
            skip = false;
            continue;
        }
        if a == "--screenshot" || a == "--studio" || a.starts_with("-NS") || a.starts_with("-Apple") {
            skip = true;
        } else if !a.starts_with('-') {
            files.push(PathBuf::from(a));
        }
    }
    files
}

impl App {
    /// Opens the documents the system asked for since the last frame, each in a new tab (macOS: a
    /// double click in the Finder, a drop on the Dock icon, `open -a`; the ones that came at launch
    /// wait for the first frame). Where nothing asks, it does nothing.
    pub(crate) fn open_requested_files(&mut self, ctx: &egui::Context) {
        #[cfg(target_os = "macos")]
        {
            // Files asked for while the window is idle draw a frame, which comes here.
            static WAKER: std::sync::Once = std::sync::Once::new();
            WAKER.call_once(|| {
                let ctx = ctx.clone();
                winit::platform::macos::set_opened_files_waker(move || ctx.request_repaint());
            });
            let files = winit::platform::macos::take_opened_files();
            if files.is_empty() {
                return;
            }
            let mut opened = false;
            for p in &files {
                let ok = self.open_path(p);
                opened |= ok;
                // YADESIGN_LOG_OPEN=<file>: what was asked of this run, one line each (checks).
                if let Some(log) = std::env::var_os("YADESIGN_LOG_OPEN") {
                    use std::io::Write as _;
                    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(log) {
                        let _ = writeln!(f, "abierto\tpid={}\tcuadro={}\tpestañas={}\t{}\t{}", std::process::id(), self.frame_no, self.docs.len(), if ok { "ok" } else { "fallo" }, p.display());
                    }
                }
            }
            // The start window closes for a document (a text being imported has its own window).
            if opened && matches!(self.dialog, Some(crate::dialogs::Dialog::NewDocument(_))) {
                self.dialog = None;
            }
            // A window put away in the Dock comes back for the document asked for.
            if ctx.input(|i| i.viewport().minimized) == Some(true) {
                ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            }
        }
        #[cfg(not(target_os = "macos"))]
        let _ = ctx;
    }
}

/// An Info.plist (or any property list in XML) as JSON: dictionaries as objects, arrays, strings,
/// numbers and booleans. None when it isn't a well-formed property list.
pub(crate) fn plist_json(xml: &str) -> Option<serde_json::Value> {
    use serde_json::Value;
    fn value(n: roxmltree::Node) -> Option<Value> {
        let kids = || n.children().filter(|c| c.is_element());
        match n.tag_name().name() {
            "dict" => {
                let mut map = serde_json::Map::new();
                let mut it = kids();
                while let Some(k) = it.next() {
                    if k.tag_name().name() != "key" {
                        return None;
                    }
                    map.insert(k.text().unwrap_or("").to_string(), value(it.next()?)?);
                }
                Some(Value::Object(map))
            }
            "array" => kids().map(value).collect::<Option<Vec<_>>>().map(Value::Array),
            "string" => Some(Value::String(n.text().unwrap_or("").to_string())),
            "true" => Some(Value::Bool(true)),
            "false" => Some(Value::Bool(false)),
            "integer" => n.text()?.trim().parse::<i64>().ok().map(Value::from),
            "real" => n.text()?.trim().parse::<f64>().ok().map(Value::from),
            _ => None,
        }
    }
    let doc = roxmltree::Document::parse_with_options(xml, roxmltree::ParsingOptions { allow_dtd: true, ..Default::default() }).ok()?;
    let root = doc.root_element();
    if root.tag_name().name() != "plist" {
        return None;
    }
    value(root.children().find(|c| c.is_element())?)
}

/// `--selftest`: the Info.plist declares YA! Design's documents and the other files it opens, the
/// document icon is drawn, the arguments are read.
pub fn selftest_checks() -> Vec<(String, bool)> {
    use serde_json::Value;
    let mut out = vec![];
    let version = crate::brand::version();
    let xml = info_plist(version);
    let plist = plist_json(&xml).unwrap_or(Value::Null);
    let strings = |v: &Value| v.as_array().map(|a| a.iter().filter_map(|s| s.as_str().map(str::to_string)).collect::<Vec<_>>()).unwrap_or_default();
    let why = match roxmltree::Document::parse_with_options(&xml, roxmltree::ParsingOptions { allow_dtd: true, ..Default::default() }) {
        Ok(_) => String::new(),
        Err(e) => format!(" ({e})"),
    };
    out.push((
        format!("el Info.plist de la app se lee como lista de propiedades (app.yadesign, YADesign, la versión {version} y la build {}){why}", crate::brand::build_number()),
        plist["CFBundleIdentifier"] == "app.yadesign" && plist["CFBundleExecutable"] == "YADesign" && plist["CFBundleShortVersionString"] == version && plist["CFBundleVersion"] == crate::brand::build_number().as_str() && !xml.contains("@VERSION@") && !xml.contains("@BUILD_NUMBER@"),
    ));
    // Its libraries (.ydl, 2026-12-29): owned, with their icon, the type exported.
    let lib = plist["CFBundleDocumentTypes"].as_array().and_then(|a| a.iter().find(|t| t["CFBundleTypeName"] == "Librería de YA! Design")).cloned().unwrap_or(Value::Null);
    let lib_uti = plist["UTExportedTypeDeclarations"].as_array().and_then(|a| a.iter().find(|t| t["UTTypeIdentifier"] == "app.yadesign.library")).cloned().unwrap_or(Value::Null);
    out.push((
        "el Info.plist declara «Librería de YA! Design» (.ydl) como tipo propio, con su icono, y lo exporta".to_string(),
        lib["LSHandlerRank"] == "Owner" && strings(&lib["CFBundleTypeExtensions"]) == ["ydl"] && lib["CFBundleTypeIconFile"] == "YADesignLibrary" && strings(&lib_uti["UTTypeTagSpecification"]["public.filename-extension"]) == ["ydl"] && lib_uti["UTTypeIconFile"] == "YADesignLibrary",
    ));
    // Its own documents: the first type, owned by the app.
    let own = &plist["CFBundleDocumentTypes"][0];
    out.push((
        "el Info.plist declara «Documento de YA! Design» (.presscraft) como tipo propio: editor, propietario, con su icono".to_string(),
        own["CFBundleTypeName"] == "Documento de YA! Design"
            && own["CFBundleTypeRole"] == "Editor"
            && own["LSHandlerRank"] == "Owner"
            && strings(&own["LSItemContentTypes"]) == ["app.yadesign.document"]
            && strings(&own["CFBundleTypeExtensions"]) == ["presscraft"]
            && own["CFBundleTypeIconFile"] == "YADesignDocument",
    ));
    // The type itself, exported so the Finder knows its kind and icon.
    let uti = &plist["UTExportedTypeDeclarations"][0];
    let conforms = strings(&uti["UTTypeConformsTo"]);
    out.push((
        "el Info.plist exporta app.yadesign.document: conforme a public.data y public.content, extensión presscraft, su nombre y su icono".to_string(),
        uti["UTTypeIdentifier"] == "app.yadesign.document"
            && uti["UTTypeDescription"] == own["CFBundleTypeName"]
            && conforms.contains(&"public.data".to_string())
            && conforms.contains(&"public.content".to_string())
            && strings(&uti["UTTypeTagSpecification"]["public.filename-extension"]) == ["presscraft"]
            && uti["UTTypeIconFile"] == own["CFBundleTypeIconFile"],
    ));
    // The other files it opens: editor, but only an alternative (the Preview and the others keep theirs).
    let others: Vec<&Value> = plist["CFBundleDocumentTypes"].as_array().map(|a| a.iter().filter(|t| t["LSHandlerRank"] != "Owner").collect()).unwrap_or_default();
    let offered: Vec<String> = others.iter().flat_map(|t| strings(&t["LSItemContentTypes"])).collect();
    let wanted = ["com.adobe.pdf", "public.svg-image", "com.adobe.encapsulated-postscript", "com.adobe.illustrator.ai-image", "public.png", "public.jpeg", "com.compuserve.gif", "public.tiff", "com.microsoft.bmp", "org.webmproject.webp"];
    out.push((
        "el Info.plist ofrece PDF, SVG, EPS, AI e imágenes como alternativas de «Abrir con» (editor, rango alternativo)".to_string(),
        !others.is_empty() && others.iter().all(|t| t["CFBundleTypeRole"] == "Editor" && t["LSHandlerRank"] == "Alternate") && wanted.iter().all(|w| offered.iter().any(|o| o == w)),
    ));
    // The document icon: a page with the app's icon on it, in every size of the .icns.
    let svg = crate::icons::document_icon_svg();
    let icon = crate::icons::rasterize(&svg, 256);
    let drawn = icon.as_ref().is_some_and(|pm| {
        let at = |x: u32, y: u32| pm.pixel(x, y).map(|p| p.alpha()).unwrap_or(0);
        // The person's drawing (the new set of 2026-12-28): nothing in the corner, the page's
        // white, its violet outline, letters and nib (#5A5696), and the green flower (#38AF74).
        let (mut white, mut violet, mut green) = (0, 0, 0);
        for p in pm.pixels() {
            let c = p.demultiply();
            let (r, g, b) = (i32::from(c.red()), i32::from(c.green()), i32::from(c.blue()));
            if c.alpha() < 250 {
                continue;
            }
            if r > 240 && g > 240 && b > 240 {
                white += 1;
            } else if b - g > 40 && b - r > 40 {
                violet += 1;
            } else if g - r > 60 && g - b > 40 {
                green += 1;
            }
        }
        at(2, 2) == 0 && white > 4000 && violet > 2000 && green > 300
    });
    out.push(("el icono de los documentos: la página con su esquina doblada, la flor y la plumilla".to_string(), !svg.contains("@APP_ICON@") && drawn));
    out.push((
        "los archivos de los argumentos se abren al arrancar, no las opciones ni lo que añade el sistema".to_string(),
        files_from_args(&["YADesign", "--screenshot", "a.png", "uno.presscraft", "-psn_0_4242", "--studio", "draw", "-NSDocumentRevisionsDebugMode", "YES", "/tmp/dos.pdf", "--version"].map(String::from)) == [PathBuf::from("uno.presscraft"), PathBuf::from("/tmp/dos.pdf")]
            && files_from_args(&["YADesign".to_string()]).is_empty(),
    ));
    // The bundle beside the bare program and the installer's come from the same text.
    #[cfg(target_os = "macos")]
    {
        let script = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("packaging/macos/build-dmg.sh"));
        // (A copy of the program run away from its sources has no installer script to read.)
        let installer = script.map(|s| s.contains("assets/macos-Info.plist") && s.contains("YADesignDocument.icns")).unwrap_or(true);
        out.push(("el paquete junto al programa y el del instalador salen del mismo Info.plist".to_string(), crate::macbundle::info_plist() == xml && installer));
    }
    out
}
