#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! Desktop-Programm (Windows, macOS, Linux). Die eigentliche App steckt in der Bibliothek `speedypdf`.

#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn main() -> eframe::Result {
    use speedypdf::{app, i18n, pdf, platform};
    use std::path::PathBuf;

    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--set-default") {
        platform::open_default_settings();
        return Ok(());
    }
    // „-psn_…“: ältere macOS-Versionen hängen beim Start aus dem Finder eine Prozessnummer an
    let files: Vec<PathBuf> = args.iter().filter(|a| !a.starts_with('-')).map(PathBuf::from).collect();

    // Läuft SpeedyPDF schon? Dann Dateien dort als neue Tabs öffnen und hier beenden.
    // (macOS erledigt das selbst – Dateien kommen dort als Apple Event, siehe `macos`.)
    #[cfg(not(target_os = "macos"))]
    {
        if platform::single_instance::forward(&files) {
            return Ok(());
        }
        platform::single_instance::listen();
    }
    #[cfg(target_os = "macos")]
    speedypdf::macos::install();

    i18n::set(i18n::system());
    if let Err(e) = pdf::init() {
        platform::error_box(&format!(
            "{}\n\n{e}",
            i18n::t(
                "Die PDF-Bibliothek (PDFium) konnte nicht geladen werden. Bitte SpeedyPDF neu installieren.",
                "The PDF library (PDFium) could not be loaded. Please reinstall SpeedyPDF."
            )
        ));
        return Ok(());
    }

    #[allow(unused_mut)]
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("SpeedyPDF")
        // Linux: muss zum Namen der .desktop-Datei passen (Symbol und Gruppierung in der Taskleiste)
        .with_app_id(if cfg!(target_os = "linux") { "ch.sabineundmarc.speedypdf" } else { "SpeedyPDF" })
        .with_inner_size([1320.0, 880.0])
        .with_min_inner_size([640.0, 420.0])
        .with_drag_and_drop(true);
    // macOS: das Symbol kommt aus dem App-Bundle (SpeedyPDF.icns)
    #[cfg(not(target_os = "macos"))]
    if let Ok(img) = image::load_from_memory(include_bytes!("../assets/speedypdf-256.png")) {
        let rgba = img.to_rgba8();
        let (width, height) = rgba.dimensions();
        viewport = viewport.with_icon(std::sync::Arc::new(egui::IconData { rgba: rgba.into_raw(), width, height }));
    }
    let options = eframe::NativeOptions { viewport, persist_window: true, ..Default::default() };
    for f in &files {
        platform::open_path(f, platform::Purpose::Open);
    }
    eframe::run_native("SpeedyPDF", options, Box::new(move |cc| Ok(Box::new(app::SpeedyApp::new(cc, None)))))
}

#[cfg(target_os = "android")]
fn main() {}

/// iOS: UIKit übernimmt den Hauptthread (kehrt nie zurück).
#[cfg(target_os = "ios")]
fn main() {
    speedypdf::ios_main();
}
