//! SpeedyPDF – gemeinsamer Code für Windows, macOS und Android.
#![cfg_attr(any(target_os = "android", target_os = "macos"), allow(dead_code, unreachable_code))]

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
#[cfg(not(target_os = "android"))]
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
