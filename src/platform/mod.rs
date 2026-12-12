//! Plattform-Schicht: Dateien, Zwischenablage, Drucken, Bildexport.
//!
//! Unter Windows sind die Dialoge synchron, unter Android asynchron (Android-
//! Dateiauswähler). Damit beides gleich funktioniert, landen alle Ergebnisse als
//! [`Event`] in einer Warteschlange, die die App jedes Frame mit [`poll`] abholt.

use std::collections::VecDeque;
use std::sync::{Mutex, OnceLock};

#[cfg(not(mobile))]
mod desktop;
#[cfg(not(mobile))]
pub use desktop::*;

#[cfg(target_os = "android")]
pub mod android;
#[cfg(target_os = "android")]
pub use android::*;

#[cfg(target_os = "ios")]
pub mod ios;
#[cfg(target_os = "ios")]
pub use ios::*;

/// Wofür eine Datei ausgewählt wurde.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Purpose {
    Open,
    InsertPdf(usize),
    MergeAdd,
    InsertImage,
    /// Bilder (und unter Windows Word-Dokumente) in eine PDF umwandeln
    Convert,
}

impl Purpose {
    pub fn to_code(self) -> i32 {
        match self {
            Purpose::Open => 1,
            Purpose::MergeAdd => 2,
            Purpose::InsertImage => 3,
            Purpose::Convert => 4,
            Purpose::InsertPdf(at) => 1000 + at as i32,
        }
    }
    pub fn from_code(c: i32) -> Purpose {
        match c {
            2 => Purpose::MergeAdd,
            3 => Purpose::InsertImage,
            4 => Purpose::Convert,
            c if c >= 1000 => Purpose::InsertPdf((c - 1000) as usize),
            _ => Purpose::Open,
        }
    }
}

/// Eine ausgewählte Datei mit Inhalt.
#[derive(Clone)]
pub struct Picked {
    /// Anzeigename (z. B. „Rechnung.pdf“)
    pub name: String,
    /// Speicherort zum späteren Zurückschreiben: Dateipfad oder `content://`-URI
    pub location: Option<String>,
    pub bytes: Vec<u8>,
}

pub enum Event {
    Picked { purpose: Purpose, files: Vec<Picked> },
    /// „Speichern unter“ abgeschlossen
    Saved { location: String, name: String },
    /// Fehler- oder Hinweistext
    Message(String),
    /// Fenster in den Vordergrund holen (zweiter Programmstart)
    Focus,
    /// Programm beenden wie beim Schliessen des Fensters (macOS: ⌘Q)
    Quit,
    /// Word-Dokument umgewandelt (`name`: Name der neuen PDF, `source`: Originaldatei)
    Converted { name: String, source: String, result: Result<Vec<u8>, String> },
}

fn queue() -> &'static Mutex<VecDeque<Event>> {
    static Q: OnceLock<Mutex<VecDeque<Event>>> = OnceLock::new();
    Q.get_or_init(|| Mutex::new(VecDeque::new()))
}

static CTX: OnceLock<egui::Context> = OnceLock::new();

/// Einmal beim Start aufrufen, damit Hintergrund-Ereignisse neu zeichnen lassen.
pub fn set_context(ctx: &egui::Context) {
    let _ = CTX.set(ctx.clone());
}

pub fn push(ev: Event) {
    queue().lock().unwrap().push_back(ev);
    if let Some(c) = CTX.get() {
        c.request_repaint();
    }
}

pub fn poll() -> Vec<Event> {
    queue().lock().unwrap().drain(..).collect()
}

/// Anzeigename aus einem Speicherort.
pub fn display_name(location: &str) -> String {
    let s = location.rsplit(['/', '\\']).next().unwrap_or(location);
    s.to_string()
}

/// Ein exportiertes Bild (Seite) – wird unter Windows in einen Ordner, unter Android
/// in die Galerie (Bilder/SpeedyPDF) geschrieben.
pub struct ImageOut {
    pub name: String,
    pub mime: &'static str,
    pub bytes: Vec<u8>,
}
