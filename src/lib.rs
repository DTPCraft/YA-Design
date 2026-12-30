//! YA! Design: illustration, page layout and photo editing in one app — the modes Draw, Form and
//! Pixel share one document (Trace, Graph and Chart are being prepared); PDF is its own file
//! format; the window has the tools bar and the tool's options on the left and the layers on
//! the right, in the YA! Font family's look. The whole app is this library: the
//! desktop program (main.rs), the Android package (mobile/) and the iOS and iPadOS app call it.
//!
//! `--screenshot <file.png>` opens the window without taking focus, draws about 120 frames,
//! saves the window's picture and quits (the automatic checks use it). `--studio draw|form|pixel`
//! opens a sample in that mode instead of the start window. `--selftest` checks the engines
//! without a window. `--version` prints the version; `--write-icons <folder>` writes the app's
//! icon at every size the installers need (packaging/).

mod actions;
mod arrowedit;
mod corneredit;
mod curvefit;
mod autoframe;
mod app;
mod booleans;
mod bezbool;
mod motifbend;
mod motifedit;
mod motifkinds;
mod onpath;
mod brand;
mod colormgmt;
mod colorui;
mod inks;
mod compose;
mod canvas;
mod dialogs;
mod dropstyle;
mod dialogs_ui;
mod dialogs_ui2;
mod export;
mod exportui;
mod fileio;
mod imgformats;
mod vecexport;
mod fontfile;
mod fontmode;
mod keys;
mod keyclip;
mod libraries;
mod copyprops;
mod placepages;
mod darkroom;
mod darkroomui;
mod pasteext;
#[cfg(target_os = "macos")]
mod macbundle;
mod macopen;
mod fillgizmo;
mod gradedit;
mod guides;
mod channels;
mod chart;
mod chartui;
mod chartlook;
mod chartplus;
mod duplicate;
mod formulas;
mod formulas2;
mod boardfilter;
mod boardfmt;
mod boardui2;
mod modulos1;
mod modulos1test;
mod tablemode;
mod tablepointer;
mod harmony;
mod pdfwrite;
mod plot;
mod pdfread;
mod foreign;
mod pack;
mod packmore;
mod packui;
mod stitch;
mod stitchmore;
mod stitchpro;
mod stitchlib;
mod stitchcheck;
mod stitchknock;
mod stitchsheet;
mod stitchcards;
mod stitchtest;
mod tablesplit;
mod stitchui;
mod graph;
mod graphui;
mod graphplus;
mod forms;
mod formpages;
mod formdialogs;
mod formcheck;
mod formtext;
mod formtest;
mod figures;
mod selopts;
mod looks;
mod menustate;
mod memoria;
mod cutting;
mod cuttools;
mod contour;
mod blends;
mod pagemove;
mod pennodes;
mod charnodes;
mod pressure;
mod dims;
mod deck;
mod deckmore;
mod deckview;
mod deckweb;
mod fontreq;
mod aimode;
mod aimore;
mod fontmore;
mod fontmoreui;
mod fontmoretest;
mod modulos2test;
mod datamerge;
mod codes;
mod codeplus;
mod codeui;
mod mathplus;
mod mathedit;
mod mathlayout;
mod mathobj;
mod mathocr;
mod mathui;
mod plotread;
mod svgtext;
mod filters;
mod filters_fx;
mod filters_more;
mod layerstyles;
mod icc;
mod icons;
mod interact;
mod interact2;
mod menus;
mod movewin;
mod colortest;
mod model;
mod model_ext;
mod ops;
mod ops2;
mod paints;
mod palettes;
mod panels;
mod picture;
mod pixfx;
mod print;
mod printsys;
mod print_preview;
mod print_ui;
mod raster;
mod render;
mod repeat;
mod review;
mod richtext;
mod sample;
mod selftest;
mod sidebar;
mod start;
mod storyeditor;
mod strokes;
mod strokeui;
mod brushpreview;
mod fillpreview;
#[cfg(target_os = "macos")]
mod maccolor;
mod studio;
mod studio2;
mod styles;
mod symboledit;
mod outlinemodes;
mod exportcompat;
mod symboltest;
mod tables;
mod tabruler;
mod text;
mod textedit;
mod textstyles;
mod textdialogs;
mod textimport;
pub mod docimport;
mod textpanels;
mod textpath;
mod textstroke;
mod textfx;
mod nestedtest;
mod shapes2;
mod shapebuilder;
mod shapelib;
mod selbox;
mod seltest;
mod snapping;
mod spell;
mod spot;
mod theme;
mod themes;
mod toolstrip;
mod tools;
mod units;
mod unify;
mod unifytest;
mod tooltest;
mod overflowtest;
mod opcionestest;
mod pulidotest;
mod trace;
mod traceui;
mod widths;
mod optkern;
mod pedidos1224;
pub mod anchors;
pub mod framescale;
mod pedidos1226;
mod pedidos1226b;
mod pedidos1227;
mod pedidos1227b;
mod pedidos1228;
mod pedidos1229;
mod presetfield;
mod richedit;
mod richruns;
mod richtest;
mod topbar;
mod vectorimport;
mod vfx;

use eframe::egui;
use std::path::PathBuf;

/// When the program started, and whether to tell how long each stage of starting takes
/// (YADESIGN_TIMING=1 prints it, to keep the start quick).
static STARTED: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();

/// With YADESIGN_TIMING=1: how long after the start `stage` was reached.
pub(crate) fn startup_mark(stage: &str) {
    if std::env::var_os("YADESIGN_TIMING").is_some() {
        let t = STARTED.get_or_init(std::time::Instant::now).elapsed();
        eprintln!("arranque: {stage} a los {} ms", t.as_millis());
    }
}

/// Runs YA! Design with the program's arguments (desktop, iOS and iPadOS).
pub fn run() -> eframe::Result<()> {
    STARTED.get_or_init(std::time::Instant::now);
    let args: Vec<String> = std::env::args().collect();
    // macOS: started from the bare program file, YA! Design runs again from an app bundle beside
    // it, so the system (and YA! Font) knows it as YA! Design.
    #[cfg(target_os = "macos")]
    {
        if let Some(code) = macbundle::relaunch_in_bundle(&args) {
            std::process::exit(code);
        }
        macbundle::follow_parent();
    }
    if args.iter().any(|a| a == "--selftest") {
        std::process::exit(if selftest::run() { 0 } else { 1 });
    }
    // Every installed family, as the font list and the text use them (its checks of fonts).
    if args.iter().any(|a| a == "--fonttest") {
        std::process::exit(if selftest::font_test() { 0 } else { 1 });
    }
    if args.iter().any(|a| a == "--version") {
        println!("{} {}", brand::NAME, brand::version_label());
        std::process::exit(0);
    }
    // The installers' icons, drawn from the app's own icon (packaging/ calls it).
    if let Some(i) = args.iter().position(|a| a == "--write-icons") {
        let dir = args.get(i + 1).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
        match icons::write_app_icons(&dir) {
            Ok(()) => std::process::exit(0),
            Err(e) => {
                eprintln!("no se pudieron escribir los iconos: {e}");
                std::process::exit(1);
            }
        }
    }
    warm_up();
    let screenshot = args.iter().position(|a| a == "--screenshot").and_then(|i| args.get(i + 1)).map(PathBuf::from);
    // Documents given on the command line open at start (on the Mac, those the Finder, the Dock
    // icon or `open` ask for come as requests of the system, which each frame reads: src/macopen.rs).
    let open: Vec<PathBuf> = macopen::files_from_args(&args);
    // --studio: its sample is made on another thread while the window opens.
    if open.is_empty() {
        if let Some(name) = args.iter().position(|a| a == "--studio").and_then(|i| args.get(i + 1)) {
            sample::make_ahead(app::studio_persona(name));
        }
    }
    // YADESIGN_WINDOW=WxH opens the window at another size (checks of small screens).
    let size = std::env::var("YADESIGN_WINDOW").ok().and_then(|v| v.split_once('x').and_then(|(w, h)| Some([w.parse::<f32>().ok()?, h.parse::<f32>().ok()?]))).unwrap_or([1440.0, 900.0]);
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size(size)
        .with_min_inner_size([900.0, 600.0])
        .with_title(brand::NAME)
        // On Linux, the name of the menu entry (yadesign.desktop) that the dock shows for it.
        .with_app_id("yadesign")
        .with_drag_and_drop(true);
    // The window's (and the Dock's) icon; once running it follows the system's light or dark look
    // (app.rs).
    viewport = viewport.with_icon(std::sync::Arc::new(icons::window_icon(false)));
    // macOS: the top bar lives in the title bar (a unified title bar and toolbar).
    #[cfg(target_os = "macos")]
    {
        viewport = viewport.with_fullsize_content_view(true).with_titlebar_shown(false).with_title_shown(false);
    }
    // The test of every tool (YADESIGN_TEST=alltools) also opens quietly and always ends.
    let tool_test = std::env::var("YADESIGN_TEST").as_deref() == Ok("alltools");
    if tool_test && screenshot.is_none() {
        std::thread::spawn(|| {
            std::thread::sleep(std::time::Duration::from_secs(900));
            eprintln!("alltools: no terminó en 15 minutos (¿pantalla apagada o bloqueada?)");
            std::process::exit(2);
        });
        viewport = viewport.with_active(false);
    }
    // --screenshot: the window opens without taking focus, so a check never gets in the way of
    // what the person is doing; on Windows also behind other windows (a covered window still
    // draws there; on macOS and Linux it may stop drawing, so it isn't lowered).
    if screenshot.is_some() {
        // A window nobody can see (the display asleep, the screen locked) may never draw, and the
        // picture's own time limit only runs while it draws: this one always ends the run.
        std::thread::spawn(|| {
            std::thread::sleep(std::time::Duration::from_secs(150));
            eprintln!("screenshot: la ventana no se dibujó en 150 s (¿pantalla apagada o bloqueada?)");
            std::process::exit(2);
        });
        viewport = viewport.with_active(false);
        #[cfg(target_os = "windows")]
        {
            viewport = viewport.with_window_level(egui::WindowLevel::AlwaysOnBottom);
        }
    }
    #[allow(unused_mut)]
    let mut options = eframe::NativeOptions { viewport, ..Default::default() };
    keyclip::window_keys(&mut options);
    #[cfg(target_os = "macos")]
    {
        let quiet = screenshot.is_some();
        // The menu bar is made by the program itself, right after the window first shows, so the
        // plain one winit makes (and this one replaces) is left out; only the test of the window's
        // own menu bar (no system bar made) keeps it.
        let own_menu = !std::env::var("YADESIGN_TEST").is_ok_and(|t| t.starts_with("objmenu"));
        if quiet || own_menu {
            options.event_loop_builder = Some(Box::new(move |b| {
                use winit::platform::macos::EventLoopBuilderExtMacOS;
                if quiet {
                    b.with_activate_ignoring_other_apps(false);
                }
                if own_menu {
                    b.with_default_menu(false);
                }
            }));
        }
    }
    startup_mark("antes de abrir la ventana");
    if std::env::var_os("YADESIGN_TIMING").is_some() {
        options.window_builder = Some(Box::new(|b| {
            startup_mark("creando la ventana");
            b
        }));
    }
    #[cfg(target_os = "ios")]
    mobile_graphics(&mut options.wgpu_options);
    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    {
        let native = native_graphics();
        desktop_graphics(&mut options.wgpu_options, native);
        // Vulkan alone starts sooner; if it can't show the window (no Vulkan chip), the window
        // opens again (it was never shown) with every kind of graphics, as before.
        if native.is_some() {
            let again = (options.viewport.clone(), screenshot.clone(), open.clone());
            let created = std::cell::Cell::new(false);
            let created_ref = &created;
            let first = eframe::run_native(
                brand::NAME,
                options,
                Box::new(move |cc| {
                    created_ref.set(true);
                    Ok(Box::new(app::App::new(cc, screenshot, open)))
                }),
            );
            if created.get() || !matches!(first, Err(eframe::Error::Wgpu(_))) {
                return first;
            }
            let (viewport, screenshot, open) = again;
            let mut options = eframe::NativeOptions { viewport, ..Default::default() };
            keyclip::window_keys(&mut options);
            desktop_graphics(&mut options.wgpu_options, None);
            return eframe::run_native(brand::NAME, options, Box::new(move |cc| Ok(Box::new(app::App::new(cc, screenshot, open)))));
        }
    }
    eframe::run_native(brand::NAME, options, Box::new(move |cc| Ok(Box::new(app::App::new(cc, screenshot, open)))))
}

/// What the first picture needs from the disk, read on another thread while the window and the
/// graphics get ready: the colour profiles installed (the start window lists them).
fn warm_up() {
    std::thread::spawn(|| {
        icc::installed();
    });
}

/// wgpu's checks of indirect drawing make two extra GPU programs whenever it starts; nothing in
/// YA! Design draws that way, so they are left out (WGPU_VALIDATION_INDIRECT_CALL=1 still asks for them).
fn graphics_flags() -> eframe::wgpu::InstanceFlags {
    let mut flags = eframe::wgpu::InstanceFlags::from_build_config();
    flags.remove(eframe::wgpu::InstanceFlags::VALIDATION_INDIRECT_CALL);
    flags.with_env()
}

/// The graphics tried alone first on Windows, Linux and the BSDs: Vulkan. wgpu lists it before
/// Direct3D 12 and OpenGL and takes the first real chip it finds, so wherever a chip offers Vulkan
/// the choice is the same one as before, without setting up (and listing the chips of) the others.
/// macOS has only Metal. None when WGPU_BACKEND chooses them by hand.
#[cfg(not(any(target_os = "ios", target_os = "android")))]
fn native_graphics() -> Option<eframe::wgpu::Backends> {
    use eframe::wgpu::Backends;
    if cfg!(target_os = "macos") || Backends::from_env().is_some() {
        None
    } else {
        Some(Backends::VULKAN)
    }
}

/// Computers ask the graphics chip only for what its driver says it can give. egui's own request
/// asks for the desktop defaults (3D textures of 2048 px, among others), and some Linux drivers
/// (virtual machines, older or small chips) allow less — 512 — so the app couldn't start
/// («LimitsExceeded … max_texture_dimension_3d»). YA! Design only draws 2D pictures, so it asks for
/// the basic limits at the screen's own resolution, or, if even those are too much for the driver,
/// for exactly what the driver offers.
/// `native`: only those graphics, on a real graphics chip that can show the window (else
/// `run_native` fails and the window opens again with every kind, as egui chooses).
#[cfg(not(any(target_os = "ios", target_os = "android")))]
fn desktop_graphics(cfg: &mut eframe::WgpuConfiguration, native: Option<eframe::wgpu::Backends>) {
    use eframe::egui_wgpu::WgpuSetup;
    use eframe::wgpu;
    // One picture queued ahead, not two: the window's own pictures (a screen's worth each, one
    // more for every frame queued) are the biggest part of what a window takes of the graphics
    // memory, and YA! Design draws its canvas by itself, so the graphics chip has no work to
    // overlap.
    cfg.surface = eframe::egui_wgpu::SurfaceConfig::LOW_LATENCY;
    if let WgpuSetup::CreateNew(new) = &mut cfg.wgpu_setup {
        new.instance_descriptor.flags = graphics_flags();
        if let Some(backends) = native {
            new.instance_descriptor.backends = backends;
            // The same order as egui's own choice: the dedicated chip first (or the built-in
            // one, when asked to save power); never a software one.
            let low_power = new.power_preference == wgpu::PowerPreference::LowPower;
            let rank = move |t: wgpu::DeviceType| match t {
                wgpu::DeviceType::DiscreteGpu => Some(if low_power { 1 } else { 0 }),
                wgpu::DeviceType::IntegratedGpu => Some(if low_power { 0 } else { 1 }),
                _ => None,
            };
            new.native_adapter_selector = Some(std::sync::Arc::new(move |adapters: &[wgpu::Adapter], surface: Option<&wgpu::Surface<'_>>| {
                adapters
                    .iter()
                    .filter(|a| surface.is_none_or(|s| a.is_surface_supported(s)))
                    .filter_map(|a| rank(a.get_info().device_type).map(|r| (r, a)))
                    .min_by_key(|(r, _)| *r)
                    .map(|(_, a)| a.clone())
                    .ok_or_else(|| "sin tarjeta gráfica propia del sistema".to_string())
            }));
        }
        new.device_descriptor = std::sync::Arc::new(|adapter: &wgpu::Adapter| {
            startup_mark("tarjeta gráfica elegida");
            let offered = adapter.limits();
            // OpenGL drivers get the WebGL 2 level, which every one of them gives.
            let base = if adapter.get_info().backend == wgpu::Backend::Gl { wgpu::Limits::downlevel_webgl2_defaults() } else { wgpu::Limits::downlevel_defaults() };
            let wanted = base.using_resolution(offered.clone());
            let required_limits = if wanted.check_limits(&offered) { wanted } else { offered };
            wgpu::DeviceDescriptor { label: Some("YA! Design"), required_limits, ..Default::default() }
        });
    }
}

/// Android: the activity's entry point (the `mobile` package builds it into the APK).
#[cfg(target_os = "android")]
pub fn run_android(app: winit::platform::android::activity::AndroidApp) -> eframe::Result<()> {
    warm_up();
    let mut options = eframe::NativeOptions { android_app: Some(app), ..Default::default() };
    mobile_graphics(&mut options.wgpu_options);
    eframe::run_native(brand::NAME, options, Box::new(move |cc| Ok(Box::new(app::App::new(cc, None, vec![])))))
}

/// Phones and tablets ask the graphics chip only for what YA! Design needs, at the screen's own
/// resolution: some iPhones and iPads (and the iOS simulator) can't give egui's desktop defaults,
/// and without this the app closed itself as soon as it started.
#[cfg(any(target_os = "ios", target_os = "android"))]
fn mobile_graphics(cfg: &mut eframe::WgpuConfiguration) {
    use eframe::egui_wgpu::{WgpuSetup, WgpuSetupCreateNew};
    use eframe::wgpu;
    let mut new = WgpuSetupCreateNew {
        device_descriptor: std::sync::Arc::new(|adapter: &wgpu::Adapter| wgpu::DeviceDescriptor {
            label: Some("YA! Design"),
            required_limits: wgpu::Limits::downlevel_defaults().using_resolution(adapter.limits()),
            ..Default::default()
        }),
        ..WgpuSetupCreateNew::without_display_handle()
    };
    new.instance_descriptor.flags = graphics_flags();
    cfg.wgpu_setup = WgpuSetup::CreateNew(new);
}
