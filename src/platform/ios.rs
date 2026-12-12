//! iOS/iPadOS: Dateiauswahl, Speichern, Teilen, Drucken (AirPrint), Zwischenablage,
//! Bildschirmtastatur und Öffnen aus anderen Apps über UIKit.
//!
//! Alles hier läuft auf dem Hauptthread (UIKit verlangt das; die egui-Oberfläche
//! läuft unter iOS ebenfalls dort). Ergebnisse gehen wie unter Android als
//! [`Event`] in die Warteschlange.

use super::{push, Event, ImageOut, Picked, Purpose};
use crate::i18n::t;
use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Bool, NSObject, NSObjectProtocol, ProtocolObject, Sel};
use objc2::{define_class, msg_send, sel, ClassType, DefinedClass, MainThreadMarker, MainThreadOnly, Message};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::{NSArray, NSData, NSLocale, NSNotification, NSNotificationCenter, NSString, NSURL, NSValue};
use objc2_ui_kit::{
    UIActivityViewController, UIApplication, UIDevice, UIDocumentPickerDelegate, UIDocumentPickerViewController, UIKeyInput,
    UIKeyboardFrameEndUserInfoKey, UIKeyboardWillChangeFrameNotification, UIKeyboardWillHideNotification, UIPasteboard,
    UIPrintInfo, UIPrintInfoOutputType, UIPrintInteractionController, UITextAutocapitalizationType,
    UITextAutocorrectionType, UITextInputTraits, UITextSpellCheckingType, UIUserInterfaceIdiom, UIView, UIViewController,
    UIWindow,
};
use objc2_uniform_type_identifiers::{UTType, UTTypeImage, UTTypePDF};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::ptr::NonNull;
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::Mutex;

pub const TOUCH: bool = true;

// ---------------------------------------------------------------------------
// Hilfen

fn mtm() -> Option<MainThreadMarker> {
    let m = MainThreadMarker::new();
    if m.is_none() {
        log::error!("UIKit-Aufruf ausserhalb des Hauptthreads");
    }
    m
}

#[allow(deprecated)]
fn key_window(mtm: MainThreadMarker) -> Option<Retained<UIWindow>> {
    let app = UIApplication::sharedApplication(mtm);
    app.keyWindow().or_else(|| app.windows().firstObject())
}

/// Oberster sichtbarer View-Controller (zum Anzeigen von Systemdialogen).
fn top_controller(mtm: MainThreadMarker) -> Option<Retained<UIViewController>> {
    let mut vc = key_window(mtm)?.rootViewController()?;
    while let Some(p) = vc.presentedViewController() {
        vc = p;
    }
    Some(vc)
}

fn is_pad(mtm: MainThreadMarker) -> bool {
    UIDevice::currentDevice(mtm).userInterfaceIdiom() == UIUserInterfaceIdiom::Pad
}

/// Kleines Rechteck oben in der Mitte – Anker für Popover auf dem iPad.
fn anchor_rect(view: &UIView) -> CGRect {
    let b = view.bounds();
    CGRect::new(CGPoint::new(b.size.width / 2.0, 60.0), CGSize::new(1.0, 1.0))
}

fn present(mtm: MainThreadMarker, vc: &UIViewController) {
    let Some(top) = top_controller(mtm) else { return };
    if let (Some(pop), Some(view)) = (vc.popoverPresentationController(), top.view()) {
        pop.setSourceView(Some(&view));
        pop.setSourceRect(anchor_rect(&view));
    }
    top.presentViewController_animated_completion(vc, true, None);
}

/// Temporäre Datei mit gegebenem Namen (für Teilen und „Speichern unter“).
fn temp_file(name: &str, bytes: &[u8]) -> Result<PathBuf, String> {
    let dir = std::env::temp_dir().join(format!("speedypdf-{}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let safe: String = name.chars().map(|c| if matches!(c, '/' | ':' | '\\') { '_' } else { c }).collect();
    let p = dir.join(if safe.is_empty() { "SpeedyPDF.pdf".to_string() } else { safe });
    std::fs::write(&p, bytes).map_err(|e| e.to_string())?;
    Ok(p)
}

fn file_url(p: &Path) -> Retained<NSURL> {
    NSURL::fileURLWithPath(&NSString::from_str(&p.display().to_string()))
}

/// Ordner für Einstellungen (Library/Application Support/SpeedyPDF im App-Container).
pub fn support_dir() -> Option<PathBuf> {
    let d = PathBuf::from(std::env::var_os("HOME")?).join("Library/Application Support/SpeedyPDF");
    std::fs::create_dir_all(&d).ok()?;
    Some(d)
}

/// Protokoll nach stderr und in Library/Application Support/SpeedyPDF/speedypdf.log
/// (die Datei wird bei jedem Start neu begonnen; hilft bei Fehlern auf Testgeräten).
pub fn init_log() {
    struct FileLog(Mutex<Option<std::fs::File>>);
    impl log::Log for FileLog {
        fn enabled(&self, m: &log::Metadata) -> bool {
            let t = m.target();
            let noisy = t.starts_with("wgpu") || t.starts_with("naga") || t.starts_with("winit") || t.starts_with("egui");
            m.level() <= if noisy { log::Level::Warn } else { log::Level::Info }
        }
        fn log(&self, r: &log::Record) {
            if !self.enabled(r.metadata()) {
                return;
            }
            let line = format!("{} {}: {}\n", r.level(), r.target(), r.args());
            eprint!("{line}");
            if let Some(f) = self.0.lock().unwrap().as_mut() {
                use std::io::Write;
                let _ = f.write_all(line.as_bytes());
                let _ = f.flush();
            }
        }
        fn flush(&self) {}
    }
    let file = support_dir().and_then(|d| std::fs::File::create(d.join("speedypdf.log")).ok());
    if log::set_boxed_logger(Box::new(FileLog(Mutex::new(file)))).is_ok() {
        log::set_max_level(log::LevelFilter::Info);
    }
    log::info!("SpeedyPDF {} startet", env!("CARGO_PKG_VERSION"));
}

/// Datei der Systemschrift (San Francisco) – der Pfad wechselt je nach iOS-Version.
pub fn system_font_path() -> Option<PathBuf> {
    use objc2_core_foundation::CFURL;
    use objc2_core_text::{kCTFontURLAttribute, CTFont, CTFontUIFontType};
    let font = unsafe { CTFont::new_ui_font_for_language(CTFontUIFontType::System, 17.0, None) }?;
    let url = unsafe { font.attribute(kCTFontURLAttribute) }?.downcast::<CFURL>().ok()?;
    let p = url.to_file_path();
    log::info!("Systemschrift: {p:?}");
    p
}

/// Bevorzugte Sprache des Systems ist Deutsch?
pub fn prefers_german() -> bool {
    NSLocale::preferredLanguages().firstObject().is_some_and(|l| l.to_string().starts_with("de"))
}

// ---------------------------------------------------------------------------
// Dateien: ausgewählte Orte bleiben während der Sitzung zugänglich (Security-Scope)

thread_local! {
    /// Speicherort (Pfad) → URL aus Dateiauswahl oder „Öffnen in“; nur damit darf
    /// iOS ausserhalb des App-Containers zurückschreiben.
    static URLS: RefCell<HashMap<String, Retained<NSURL>>> = RefCell::new(HashMap::new());
    static PICKER_DELEGATE: RefCell<Option<Retained<PickerDelegate>>> = const { RefCell::new(None) };
    static PRINT_DATA: RefCell<Option<Retained<NSData>>> = const { RefCell::new(None) };
}

/// Liest eine Datei, für die iOS Zugriff gewährt hat, und merkt sich die URL.
fn read_url(url: &NSURL) -> Result<Picked, String> {
    let path = url.path().map(|p| p.to_string()).ok_or_else(|| "?".to_string())?;
    let scoped = unsafe { url.startAccessingSecurityScopedResource() };
    let bytes = std::fs::read(&path);
    if scoped {
        unsafe { url.stopAccessingSecurityScopedResource() };
    }
    let bytes = bytes.map_err(|e| format!("{}: {e}", super::display_name(&path)))?;
    URLS.with(|m| m.borrow_mut().insert(path.clone(), url.retain()));
    Ok(Picked { name: super::display_name(&path), location: Some(path), bytes })
}

struct PickerState {
    /// `None`: „Speichern unter“, sonst Zweck der Auswahl
    purpose: Cell<Option<Purpose>>,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "SpeedyPDFPickerDelegate"]
    #[ivars = PickerState]
    struct PickerDelegate;

    unsafe impl NSObjectProtocol for PickerDelegate {}

    unsafe impl UIDocumentPickerDelegate for PickerDelegate {
        #[unsafe(method(documentPicker:didPickDocumentsAtURLs:))]
        fn did_pick(&self, _c: &UIDocumentPickerViewController, urls: &NSArray<NSURL>) {
            match self.ivars().purpose.get() {
                Some(purpose) => {
                    let mut files = Vec::new();
                    for url in urls.iter() {
                        match read_url(&url) {
                            Ok(p) => files.push(p),
                            Err(e) => push(Event::Message(e)),
                        }
                    }
                    if !files.is_empty() {
                        push(Event::Picked { purpose, files });
                    }
                }
                None => {
                    // „Speichern unter“: die Datei liegt jetzt am gewählten Ort
                    if let Some(url) = urls.firstObject() {
                        if let Some(path) = url.path().map(|p| p.to_string()) {
                            URLS.with(|m| m.borrow_mut().insert(path.clone(), url.clone()));
                            push(Event::Saved { name: super::display_name(&path), location: path });
                        }
                    }
                }
            }
        }

        #[unsafe(method(documentPickerWasCancelled:))]
        fn cancelled(&self, _c: &UIDocumentPickerViewController) {}
    }
);

impl PickerDelegate {
    fn new(mtm: MainThreadMarker, purpose: Option<Purpose>) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(PickerState { purpose: Cell::new(purpose) });
        unsafe { msg_send![super(this), init] }
    }
}

fn show_picker(mtm: MainThreadMarker, picker: Retained<UIDocumentPickerViewController>, purpose: Option<Purpose>) {
    let delegate = PickerDelegate::new(mtm, purpose);
    picker.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
    // UIKit hält den Delegate nur schwach
    PICKER_DELEGATE.with(|d| *d.borrow_mut() = Some(delegate));
    present(mtm, &picker);
}

pub fn pick(purpose: Purpose, multiple: bool, _start_dir: Option<&Path>) {
    let Some(mtm) = mtm() else { return };
    let types: Vec<&UTType> = match purpose {
        Purpose::InsertImage | Purpose::Convert => vec![unsafe { UTTypeImage }],
        Purpose::Open => vec![unsafe { UTTypePDF }, unsafe { UTTypeImage }],
        _ => vec![unsafe { UTTypePDF }],
    };
    let types = NSArray::from_slice(&types);
    // asCopy = false: Zugriff aufs Original, damit „Speichern“ dorthin zurückschreiben kann
    let picker = UIDocumentPickerViewController::initForOpeningContentTypes_asCopy(UIDocumentPickerViewController::alloc(mtm), &types, false);
    picker.setAllowsMultipleSelection(multiple);
    show_picker(mtm, picker, Some(purpose));
}

pub fn open_path(p: &Path, purpose: Purpose) {
    match std::fs::read(p) {
        Ok(bytes) => push(Event::Picked {
            purpose,
            files: vec![Picked { name: super::display_name(&p.display().to_string()), location: Some(p.display().to_string()), bytes }],
        }),
        Err(e) => push(Event::Message(e.to_string())),
    }
}

pub fn write(location: &str, bytes: &[u8]) -> Result<(), String> {
    let url = URLS.with(|m| m.borrow().get(location).cloned());
    let scoped = url.as_ref().is_some_and(|u| unsafe { u.startAccessingSecurityScopedResource() });
    let r = std::fs::write(location, bytes);
    if scoped {
        if let Some(u) = &url {
            unsafe { u.stopAccessingSecurityScopedResource() };
        }
    }
    r.map_err(|_| {
        t("Die Datei konnte nicht gespeichert werden. Bitte „Speichern unter“ verwenden.", "The file could not be saved. Please use “Save as”.").into()
    })
}

/// Öffnet „Sichern in Dateien“; Ergebnis kommt später als [`Event::Saved`].
pub fn save_as(default_name: &str, _start_dir: Option<&Path>, bytes: Vec<u8>) -> Option<(String, String)> {
    let mtm = mtm()?;
    match temp_file(default_name, &bytes) {
        Ok(p) => {
            let urls = NSArray::from_retained_slice(&[file_url(&p)]);
            // asCopy = false: die temporäre Datei wird verschoben, danach ist der neue Ort beschreibbar
            let picker = UIDocumentPickerViewController::initForExportingURLs_asCopy(UIDocumentPickerViewController::alloc(mtm), &urls, false);
            show_picker(mtm, picker, None);
        }
        Err(e) => push(Event::Message(e)),
    }
    None
}

// ---------------------------------------------------------------------------
// Zwischenablage

pub fn copy_text(_ctx: &egui::Context, s: String) {
    unsafe { UIPasteboard::generalPasteboard().setString(Some(&NSString::from_str(&s))) };
}

pub fn copy_image(_ctx: &egui::Context, img: egui::ColorImage) {
    let [w, h] = img.size;
    let rgba: Vec<u8> = img.pixels.iter().flat_map(|c| c.to_srgba_unmultiplied()).collect();
    let Some(buf) = image::RgbaImage::from_raw(w as u32, h as u32, rgba) else { return };
    let mut png = Vec::new();
    if buf.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).is_ok() {
        UIPasteboard::generalPasteboard().setData_forPasteboardType(&NSData::with_bytes(&png), &NSString::from_str("public.png"));
    }
}

pub fn clipboard_text() -> Option<String> {
    unsafe { UIPasteboard::generalPasteboard().string() }.map(|s| s.to_string()).filter(|s| !s.is_empty())
}

pub fn clipboard_image() -> Option<egui::ColorImage> {
    let pb = UIPasteboard::generalPasteboard();
    let data = ["public.png", "public.jpeg", "public.tiff"].iter().find_map(|t| pb.dataForPasteboardType(&NSString::from_str(t)))?;
    let img = image::load_from_memory(&data.to_vec()).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    Some(egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &img))
}

// ---------------------------------------------------------------------------
// Drucken und Teilen

pub fn print_pdf(name: &str, bytes: &[u8]) {
    let Some(mtm) = mtm() else { return };
    let pc = UIPrintInteractionController::sharedPrintController(mtm);
    let info = UIPrintInfo::printInfo(mtm);
    info.setJobName(&NSString::from_str(name));
    info.setOutputType(UIPrintInfoOutputType::General);
    pc.setPrintInfo(Some(&info));
    let data = NSData::with_bytes(bytes);
    unsafe { pc.setPrintingItem(Some(&data)) };
    PRINT_DATA.with(|d| *d.borrow_mut() = Some(data));
    let shown = if is_pad(mtm) {
        match top_controller(mtm).and_then(|vc| vc.view()) {
            Some(view) => unsafe { pc.presentFromRect_inView_animated_completionHandler(anchor_rect(&view), &view, true, std::ptr::null_mut()) },
            None => false,
        }
    } else {
        unsafe { pc.presentAnimated_completionHandler(true, std::ptr::null_mut()) }
    };
    if !shown {
        push(Event::Message(t("Der Druckdialog konnte nicht geöffnet werden.", "The print dialog could not be opened.").into()));
    }
}

/// Teilen-Menü mit einer oder mehreren Dateien.
fn share_files(paths: &[PathBuf]) {
    let Some(mtm) = mtm() else { return };
    let items: Vec<Retained<AnyObject>> = paths.iter().map(|p| Retained::into_super(Retained::into_super(file_url(p)))).collect();
    let items = NSArray::from_retained_slice(&items);
    let vc = unsafe { UIActivityViewController::initWithActivityItems_applicationActivities(UIActivityViewController::alloc(mtm), &items, None) };
    present(mtm, &vc);
}

pub fn share_pdf(name: &str, bytes: &[u8]) {
    match temp_file(name, bytes) {
        Ok(p) => share_files(&[p]),
        Err(e) => push(Event::Message(e)),
    }
}

// ---------------------------------------------------------------------------
// Bildexport: in den App-Ordner „Bilder“ (in der Dateien-App unter „SpeedyPDF“ sichtbar)

pub fn export_target(_single_name: Option<(&str, &str)>) -> Option<ExportSink> {
    let dir = PathBuf::from(std::env::var_os("HOME")?).join("Documents").join(t("Bilder", "Images"));
    std::fs::create_dir_all(&dir).ok()?;
    Some(ExportSink::Folder(dir))
}

pub enum ExportSink {
    Folder(PathBuf),
}

impl ExportSink {
    pub fn store(&self, img: ImageOut) -> Result<(), String> {
        let ExportSink::Folder(dir) = self;
        std::fs::write(dir.join(&img.name), &img.bytes).map_err(|e| format!("{}: {e}", img.name))
    }
    pub fn describe(&self) -> String {
        t("Dateien › SpeedyPDF › Bilder", "Files › SpeedyPDF › Images").into()
    }
}

pub fn open_default_settings() {}

pub fn is_default() -> bool {
    true
}

pub fn error_box(msg: &str) {
    log::error!("{msg}");
    eprintln!("{msg}");
}

pub fn set_fullscreen(_on: bool) {}

pub fn take_back() -> bool {
    false
}

// ---------------------------------------------------------------------------
// Ränder: sichere Bereiche (Notch, Home-Balken) und Tastatur

static KEYBOARD_PT: AtomicI32 = AtomicI32::new(0);

/// (links, oben, rechts, unten, Tastatur) in physischen Pixeln.
pub fn insets_px() -> [i32; 5] {
    let Some(mtm) = MainThreadMarker::new() else { return [0; 5] };
    let Some(win) = key_window(mtm) else {
        log_once("kein Fenster für die sicheren Ränder");
        return [0; 5];
    };
    // Massstab des Bildschirms (das Fenster selbst meldet 1, die Zeichenfläche von winit 2 bzw. 3)
    let s = unsafe { objc2_ui_kit::UITraitEnvironment::traitCollection(&*win).displayScale() }.max(1.0);
    let i = win.safeAreaInsets();
    let px = |v: f64| (v * s).round() as i32;
    let r = [px(i.left), px(i.top), px(i.right), px(i.bottom), px(KEYBOARD_PT.load(Ordering::Relaxed) as f64)];
    log_once(&format!("Ränder (px): {r:?}, Massstab {s}"));
    r
}

/// Protokolliert eine Meldung nur, wenn sie sich geändert hat.
fn log_once(msg: &str) {
    static LAST: Mutex<String> = Mutex::new(String::new());
    let mut l = LAST.lock().unwrap();
    if *l != msg {
        log::info!("{msg}");
        *l = msg.to_string();
    }
}

fn repaint() {
    if let Some(c) = super::CTX.get() {
        c.request_repaint();
    }
}

fn observe_keyboard() {
    let center = NSNotificationCenter::defaultCenter();
    let change = RcBlock::new(|n: NonNull<NSNotification>| {
        let n = unsafe { n.as_ref() };
        let Some(mtm) = MainThreadMarker::new() else { return };
        let Some(info) = n.userInfo() else { return };
        let Some(v) = info.objectForKey(unsafe { UIKeyboardFrameEndUserInfoKey }) else { return };
        let Ok(v) = v.downcast::<NSValue>() else { return };
        let frame = unsafe { objc2_ui_kit::NSValueUIGeometryExtensions::CGRectValue(&*v) };
        // Überlappung mit dem Fenster von unten (Tastatur-Rahmen in Bildschirmkoordinaten)
        let h = key_window(mtm).map(|w| w.bounds().size.height).unwrap_or(0.0);
        let overlap = (h - frame.origin.y).clamp(0.0, frame.size.height);
        KEYBOARD_PT.store(overlap.round() as i32, Ordering::Relaxed);
        repaint();
    });
    let hide = RcBlock::new(|_n: NonNull<NSNotification>| {
        KEYBOARD_PT.store(0, Ordering::Relaxed);
        repaint();
    });
    unsafe {
        // Beobachter leben bis zum Programmende
        std::mem::forget(center.addObserverForName_object_queue_usingBlock(Some(UIKeyboardWillChangeFrameNotification), None, None, &change));
        std::mem::forget(center.addObserverForName_object_queue_usingBlock(Some(UIKeyboardWillHideNotification), None, None, &hide));
    }
}

// ---------------------------------------------------------------------------
// Texteingabe: unsichtbare Ansicht, die als „First Responder“ die Tastatur zeigt
// (winit unterstützt die Bildschirmtastatur unter iOS nicht)

static TEXT_INPUT: Mutex<Vec<egui::Event>> = Mutex::new(Vec::new());

/// Gesammelte Tastatur-Ereignisse abholen (jedes Frame vor der Oberfläche).
pub fn take_text_input() -> Vec<egui::Event> {
    std::mem::take(&mut *TEXT_INPUT.lock().unwrap())
}

fn key(k: egui::Key) -> [egui::Event; 2] {
    let ev = |pressed| egui::Event::Key { key: k, physical_key: None, pressed, repeat: false, modifiers: egui::Modifiers::NONE };
    [ev(true), ev(false)]
}

struct KeyState {
    secure: Cell<bool>,
}

define_class!(
    #[unsafe(super(UIView))]
    #[thread_kind = MainThreadOnly]
    #[name = "SpeedyPDFKeyInput"]
    #[ivars = KeyState]
    struct KeyInput;

    unsafe impl NSObjectProtocol for KeyInput {}

    impl KeyInput {
        #[unsafe(method(canBecomeFirstResponder))]
        fn can_become_first_responder(&self) -> bool {
            true
        }
    }

    unsafe impl UITextInputTraits for KeyInput {
        #[unsafe(method(isSecureTextEntry))]
        fn is_secure(&self) -> bool {
            self.ivars().secure.get()
        }

        #[unsafe(method(autocorrectionType))]
        fn autocorrection(&self) -> UITextAutocorrectionType {
            // egui kennt keine Ersetzungsvorschläge – Autokorrektur würde Text doppelt einfügen
            UITextAutocorrectionType::No
        }

        #[unsafe(method(spellCheckingType))]
        fn spell_checking(&self) -> UITextSpellCheckingType {
            UITextSpellCheckingType::No
        }

        #[unsafe(method(autocapitalizationType))]
        fn autocapitalization(&self) -> UITextAutocapitalizationType {
            if self.ivars().secure.get() { UITextAutocapitalizationType::None } else { UITextAutocapitalizationType::Sentences }
        }
    }

    unsafe impl UIKeyInput for KeyInput {
        #[unsafe(method(hasText))]
        fn has_text(&self) -> bool {
            true
        }

        #[unsafe(method(insertText:))]
        fn insert_text(&self, text: &NSString) {
            let s = text.to_string();
            let mut q = TEXT_INPUT.lock().unwrap();
            for (i, part) in s.split('\n').enumerate() {
                if i > 0 {
                    q.extend(key(egui::Key::Enter));
                }
                if !part.is_empty() {
                    q.push(egui::Event::Text(part.to_string()));
                }
            }
            drop(q);
            repaint();
        }

        #[unsafe(method(deleteBackward))]
        fn delete_backward(&self) {
            TEXT_INPUT.lock().unwrap().extend(key(egui::Key::Backspace));
            repaint();
        }
    }
);

thread_local! {
    static KEY_INPUT: RefCell<Option<Retained<KeyInput>>> = const { RefCell::new(None) };
}

/// `password`: Passwortfeld – Tastatur ohne Vorschläge und ohne Lernen.
pub fn show_keyboard(show: bool, password: bool) {
    let Some(mtm) = mtm() else { return };
    let view = KEY_INPUT.with(|k| {
        let mut k = k.borrow_mut();
        if k.is_none() {
            let this = KeyInput::alloc(mtm).set_ivars(KeyState { secure: Cell::new(false) });
            let v: Retained<KeyInput> = unsafe { msg_send![super(this), initWithFrame: CGRect::new(CGPoint::new(0.0, 0.0), CGSize::new(1.0, 1.0))] };
            v.setUserInteractionEnabled(false);
            if let Some(root) = top_controller(mtm).and_then(|vc| vc.view()) {
                root.addSubview(&v);
            }
            *k = Some(v);
        }
        k.clone()
    });
    let Some(view) = view else { return };
    if show {
        if view.ivars().secure.get() != password && view.isFirstResponder() {
            // Tastaturart wechselt nur beim erneuten Aktivieren
            view.resignFirstResponder();
        }
        view.ivars().secure.set(password);
        view.becomeFirstResponder();
    } else {
        view.resignFirstResponder();
    }
}

// ---------------------------------------------------------------------------
// PDFs aus anderen Apps öffnen („Öffnen in …“, Dateien-App)

/// `application:openURL:options:` – UIKit ruft das beim App-Delegate von winit auf.
unsafe extern "C-unwind" fn open_url(_this: *mut AnyObject, _cmd: Sel, _app: *mut AnyObject, url: *mut NSURL, _opts: *mut AnyObject) -> Bool {
    if let Some(url) = unsafe { url.as_ref() } {
        match read_url(url) {
            Ok(p) => push(Event::Picked { purpose: Purpose::Open, files: vec![p] }),
            Err(e) => push(Event::Message(e)),
        }
    }
    Bool::YES
}

/// Vor dem Start aufrufen.
pub fn install() {
    // Der App-Delegate gehört winit und entsteht erst beim Start. Die Methode wird deshalb
    // an NSObject angehängt (nur UIKit fragt danach – beim App-Delegate).
    unsafe {
        let imp: unsafe extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject, *mut NSURL, *mut AnyObject) -> Bool = open_url;
        objc2::ffi::class_addMethod(
            NSObject::class() as *const _ as *mut _,
            sel!(application:openURL:options:),
            std::mem::transmute::<_, unsafe extern "C-unwind" fn()>(imp),
            c"B@:@@@".as_ptr(),
        );
    }
    observe_keyboard();
}
