//! SpeedyPDF – gemeinsamer Code für Windows, macOS, Linux, Android und iOS.
#![cfg_attr(any(mobile, target_os = "macos"), allow(dead_code, unreachable_code))]

pub mod app;
pub mod export;
pub mod forms;
pub mod i18n;
pub mod items;
#[cfg(target_os = "macos")]
pub mod macos;
pub mod office;
pub mod pdf;
pub mod platform;
pub mod print;
#[cfg(not(mobile))]
pub mod winsys;

/// Einstiegspunkt der Android-App (NativeActivity lädt libspeedypdf.so).
#[cfg(target_os = "android")]
#[no_mangle]
fn android_main(app: winit::platform::android::activity::AndroidApp) {
    android_logger::init_once(android_logger::Config::default().with_max_level(log::LevelFilter::Info).with_tag("SpeedyPDF"));
    std::panic::set_hook(Box::new(|info| log::error!("PANIC: {info}")));
    i18n::set(i18n::system());
    if let Err(e) = pdf::init() {
        log::error!("PDFium: {e}");
        return;
    }
    platform::android::set_activity(app.activity_as_ptr());
    let data_dir = app.internal_data_path();
    let options = eframe::NativeOptions {
        android_app: Some(app),
        persistence_path: data_dir.map(|d| d.join("speedypdf.ron")),
        ..Default::default()
    };
    if let Err(e) = eframe::run_native("SpeedyPDF", options, Box::new(|cc| Ok(Box::new(app::SpeedyApp::new(cc, None))))) {
        log::error!("eframe: {e}");
    }
}

/// Einstiegspunkt der iOS-App (aus `main` des iOS-Programms aufgerufen).
#[cfg(target_os = "ios")]
pub fn ios_main() {
    platform::ios::init_log();
    std::panic::set_hook(Box::new(|info| log::error!("PANIC: {info}")));
    platform::ios::install();
    i18n::set(i18n::system());
    if let Err(e) = pdf::init() {
        log::error!("PDFium: {e}");
    }
    // Startargumente (nur im Simulator, für automatische Tests): PDFs öffnen
    for a in std::env::args().skip(1).filter(|a| a.to_lowercase().ends_with(".pdf")) {
        platform::open_path(std::path::Path::new(&a), platform::Purpose::Open);
    }
    let options = eframe::NativeOptions {
        persistence_path: platform::ios::support_dir().map(|d| d.join("speedypdf.ron")),
        ..Default::default()
    };
    if let Err(e) = eframe::run_native("SpeedyPDF", options, Box::new(|cc| Ok(Box::new(app::SpeedyApp::new(cc, None))))) {
        log::error!("eframe: {e}");
    }
}
