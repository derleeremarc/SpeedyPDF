//! Android: Dateiauswahl, Speichern, Drucken, Zwischenablage und Galerie über die
//! Java-Klasse `ch.sabineundmarc.speedypdf.MainActivity` (siehe android/app/src/main/java).

use super::{push, Event, ImageOut, Picked, Purpose};
use crate::i18n::t;
use jni::objects::{JByteArray, JClass, JObject, JString, JValue};
use jni::sys::{jboolean, jint};
use jni::{JNIEnv, JavaVM};
use std::path::Path;
use std::sync::Mutex;

pub const TOUCH: bool = true;

/// Zeiger auf die Activity (globale JNI-Referenz von android-activity), gesetzt in `android_main`.
static ACTIVITY: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

pub fn set_activity(ptr: *mut std::ffi::c_void) {
    ACTIVITY.store(ptr as usize, std::sync::atomic::Ordering::Release);
}

/// Ruft `f` mit JNI-Umgebung und Activity auf.
fn with_activity<R>(f: impl FnOnce(&mut JNIEnv, &JObject) -> jni::errors::Result<R>) -> Option<R> {
    let ctx = ndk_context::android_context();
    let vm = unsafe { JavaVM::from_raw(ctx.vm().cast()) }.ok()?;
    let mut env = vm.attach_current_thread().ok()?;
    let ptr = ACTIVITY.load(std::sync::atomic::Ordering::Acquire);
    if ptr == 0 {
        return None;
    }
    let activity = unsafe { JObject::from_raw(ptr as jni::sys::jobject) };
    let r = f(&mut env, &activity);
    if env.exception_check().unwrap_or(false) {
        let _ = env.exception_describe();
        let _ = env.exception_clear();
    }
    match r {
        Ok(v) => Some(v),
        Err(e) => {
            log::error!("JNI: {e}");
            None
        }
    }
}

pub fn pick(purpose: Purpose, multiple: bool, _start_dir: Option<&Path>) {
    // mehrere Typen mit „|“ getrennt (MainActivity setzt dann EXTRA_MIME_TYPES)
    let mime = match purpose {
        Purpose::InsertImage | Purpose::Convert => "image/*",
        Purpose::Open => "application/pdf|image/*",
        _ => "application/pdf",
    };
    with_activity(|env, act| {
        let m = env.new_string(mime)?;
        env.call_method(
            act,
            "pickFiles",
            "(ILjava/lang/String;Z)V",
            &[JValue::Int(purpose.to_code()), JValue::Object(&m), JValue::Bool(multiple as jboolean)],
        )?;
        Ok(())
    });
}

pub fn open_path(p: &Path, purpose: Purpose) {
    match std::fs::read(p) {
        Ok(bytes) => push(Event::Picked {
            purpose,
            files: vec![Picked {
                name: super::display_name(&p.display().to_string()),
                location: Some(p.display().to_string()),
                bytes,
            }],
        }),
        Err(e) => push(Event::Message(e.to_string())),
    }
}

pub fn write(location: &str, bytes: &[u8]) -> Result<(), String> {
    if !location.starts_with("content://") {
        return std::fs::write(location, bytes).map_err(|e| e.to_string());
    }
    let ok = with_activity(|env, act| {
        let u = env.new_string(location)?;
        let data = env.byte_array_from_slice(bytes)?;
        env.call_method(act, "writeUri", "(Ljava/lang/String;[B)Z", &[JValue::Object(&u), JValue::Object(&data)])?.z()
    })
    .unwrap_or(false);
    if ok {
        Ok(())
    } else {
        Err(t(
            "Die Datei konnte nicht gespeichert werden. Bitte „Speichern unter“ verwenden.",
            "The file could not be saved. Please use “Save as”.",
        )
        .into())
    }
}

/// Öffnet den Android-Dialog „Speichern unter“; Ergebnis kommt später als [`Event::Saved`].
pub fn save_as(default_name: &str, _start_dir: Option<&Path>, bytes: Vec<u8>) -> Option<(String, String)> {
    with_activity(|env, act| {
        let n = env.new_string(default_name)?;
        let data = env.byte_array_from_slice(&bytes)?;
        env.call_method(act, "createFile", "(Ljava/lang/String;[B)V", &[JValue::Object(&n), JValue::Object(&data)])?;
        Ok(())
    });
    None
}

pub fn copy_text(_ctx: &egui::Context, s: String) {
    with_activity(|env, act| {
        let j = env.new_string(s)?;
        env.call_method(act, "setClipboard", "(Ljava/lang/String;)V", &[JValue::Object(&j)])?;
        Ok(())
    });
}

pub fn copy_image(_ctx: &egui::Context, _img: egui::ColorImage) {
    // Bilder in der Android-Zwischenablage brauchen einen ContentProvider – nicht unterstützt.
}

pub fn clipboard_text() -> Option<String> {
    with_activity(|env, act| {
        let o = env.call_method(act, "getClipboard", "()Ljava/lang/String;", &[])?.l()?;
        if o.is_null() {
            return Ok(None);
        }
        let s: String = env.get_string(&JString::from(o))?.into();
        Ok(Some(s))
    })
    .flatten()
    .filter(|s| !s.is_empty())
}

pub fn clipboard_image() -> Option<egui::ColorImage> {
    None
}

/// `password`: Passwortfeld – Tastatur ohne Vorschläge und ohne Lernen.
pub fn show_keyboard(show: bool, password: bool) {
    with_activity(|env, act| {
        env.call_method(act, "showKeyboard", "(ZZ)V", &[JValue::Bool(show as jboolean), JValue::Bool(password as jboolean)])?;
        Ok(())
    });
}

pub fn print_pdf(name: &str, bytes: &[u8]) {
    with_activity(|env, act| {
        let n = env.new_string(name)?;
        let data = env.byte_array_from_slice(bytes)?;
        env.call_method(act, "printPdf", "(Ljava/lang/String;[B)V", &[JValue::Object(&n), JValue::Object(&data)])?;
        Ok(())
    });
}

pub fn share_pdf(name: &str, bytes: &[u8]) {
    with_activity(|env, act| {
        let n = env.new_string(name)?;
        let data = env.byte_array_from_slice(bytes)?;
        env.call_method(act, "sharePdf", "(Ljava/lang/String;[B)V", &[JValue::Object(&n), JValue::Object(&data)])?;
        Ok(())
    });
}

/// Bildexport landet in der Galerie (Bilder/SpeedyPDF).
pub fn export_target(_single_name: Option<(&str, &str)>) -> Option<ExportSink> {
    Some(ExportSink::Gallery)
}

pub enum ExportSink {
    Gallery,
}

impl ExportSink {
    pub fn store(&self, img: ImageOut) -> Result<(), String> {
        let ok = with_activity(|env, act| {
            let n = env.new_string(&img.name)?;
            let m = env.new_string(img.mime)?;
            let data = env.byte_array_from_slice(&img.bytes)?;
            env.call_method(
                act,
                "saveImage",
                "(Ljava/lang/String;Ljava/lang/String;[B)Z",
                &[JValue::Object(&n), JValue::Object(&m), JValue::Object(&data)],
            )?
            .z()
        })
        .unwrap_or(false);
        if ok {
            Ok(())
        } else {
            Err(format!("{}: {}", img.name, t("konnte nicht gespeichert werden", "could not be saved")))
        }
    }
    pub fn describe(&self) -> String {
        t("Galerie › Bilder › SpeedyPDF", "Gallery › Pictures › SpeedyPDF").into()
    }
}

pub fn open_default_settings() {}

pub fn is_default() -> bool {
    true
}

pub fn error_box(msg: &str) {
    log::error!("{msg}");
}

// ---------------------------------------------------------------------------
// Ränder (Statusleiste, Navigationsleiste, Tastatur) in Pixeln

static INSETS: [std::sync::atomic::AtomicI32; 5] = [const { std::sync::atomic::AtomicI32::new(0) }; 5];

/// (links, oben, rechts, unten, Tastatur) in physischen Pixeln.
pub fn insets_px() -> [i32; 5] {
    std::array::from_fn(|i| INSETS[i].load(std::sync::atomic::Ordering::Relaxed))
}

#[no_mangle]
pub extern "system" fn Java_ch_sabineundmarc_speedypdf_MainActivity_nativeOnInsets(
    _env: JNIEnv,
    _class: JClass,
    left: jint,
    top: jint,
    right: jint,
    bottom: jint,
    ime: jint,
) {
    for (i, v) in [left, top, right, bottom, ime].into_iter().enumerate() {
        INSETS[i].store(v, std::sync::atomic::Ordering::Relaxed);
    }
    if let Some(c) = super::CTX.get() {
        c.request_repaint();
    }
}

// ---------------------------------------------------------------------------
// Texteingabe der Bildschirmtastatur -> egui-Ereignisse

static TEXT_INPUT: Mutex<Vec<egui::Event>> = Mutex::new(Vec::new());

/// Gesammelte Tastatur-Ereignisse abholen (jedes Frame vor der Oberfläche).
pub fn take_text_input() -> Vec<egui::Event> {
    std::mem::take(&mut *TEXT_INPUT.lock().unwrap())
}

fn key(k: egui::Key) -> [egui::Event; 2] {
    let ev = |pressed| egui::Event::Key { key: k, physical_key: None, pressed, repeat: false, modifiers: egui::Modifiers::NONE };
    [ev(true), ev(false)]
}

fn repaint() {
    if let Some(c) = super::CTX.get() {
        c.request_repaint();
    }
}

#[no_mangle]
pub extern "system" fn Java_ch_sabineundmarc_speedypdf_MainActivity_nativeOnText(mut env: JNIEnv, _class: JClass, text: JString) {
    let s = jstr(&mut env, &text);
    if s.is_empty() {
        return;
    }
    let mut q = TEXT_INPUT.lock().unwrap();
    // Zeilenumbruch als Enter, Rest als Text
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

/// Vollbild: Status- und Navigationsleiste ausblenden (Wischen vom Rand holt sie kurz zurück).
pub fn set_fullscreen(on: bool) {
    with_activity(|env, act| {
        env.call_method(act, "setFullscreen", "(Z)V", &[JValue::Bool(on as jboolean)])?;
        Ok(())
    });
}

static BACK: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// „Zurück“ wurde gedrückt (Java meldet das nur im Vollbild).
pub fn take_back() -> bool {
    BACK.swap(false, std::sync::atomic::Ordering::Relaxed)
}

#[no_mangle]
pub extern "system" fn Java_ch_sabineundmarc_speedypdf_MainActivity_nativeOnKey(_env: JNIEnv, _class: JClass, k: jint) {
    if k == 4 {
        BACK.store(true, std::sync::atomic::Ordering::Relaxed);
        repaint();
        return;
    }
    let k = match k {
        1 => egui::Key::Backspace,
        2 => egui::Key::Enter,
        _ => egui::Key::Delete,
    };
    TEXT_INPUT.lock().unwrap().extend(key(k));
    repaint();
}

// ---------------------------------------------------------------------------
// Rückrufe aus Java

static PENDING: Mutex<Vec<Picked>> = Mutex::new(Vec::new());

fn jstr(env: &mut JNIEnv, s: &JString) -> String {
    if s.is_null() {
        return String::new();
    }
    env.get_string(s).map(Into::into).unwrap_or_default()
}

/// Eine ausgewählte Datei (index von count). Nach der letzten wird das Ereignis ausgelöst.
#[no_mangle]
pub extern "system" fn Java_ch_sabineundmarc_speedypdf_MainActivity_nativeOnFile(
    mut env: JNIEnv,
    _class: JClass,
    purpose: jint,
    index: jint,
    count: jint,
    name: JString,
    uri: JString,
    data: JByteArray,
) {
    let name = jstr(&mut env, &name);
    let uri = jstr(&mut env, &uri);
    let bytes = env.convert_byte_array(&data).unwrap_or_default();
    let mut pending = PENDING.lock().unwrap();
    if index == 0 {
        pending.clear();
    }
    pending.push(Picked { name, location: (!uri.is_empty()).then_some(uri), bytes });
    if index + 1 >= count {
        let files = std::mem::take(&mut *pending);
        drop(pending);
        push(Event::Picked { purpose: Purpose::from_code(purpose), files });
    }
}

#[no_mangle]
pub extern "system" fn Java_ch_sabineundmarc_speedypdf_MainActivity_nativeOnSaved(
    mut env: JNIEnv,
    _class: JClass,
    uri: JString,
    name: JString,
    ok: jboolean,
) {
    let uri = jstr(&mut env, &uri);
    let name = jstr(&mut env, &name);
    if ok != 0 {
        push(Event::Saved { location: uri, name });
    } else {
        push(Event::Message(t("Die Datei konnte nicht gespeichert werden.", "The file could not be saved.").into()));
    }
}

#[no_mangle]
pub extern "system" fn Java_ch_sabineundmarc_speedypdf_MainActivity_nativeOnMessage(mut env: JNIEnv, _class: JClass, msg: JString) {
    let m = jstr(&mut env, &msg);
    push(Event::Message(m));
}
