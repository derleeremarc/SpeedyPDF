//! Windows/Desktop: native Dialoge über `rfd`, Zwischenablage über egui/arboard.

use super::{push, Event, ImageOut, Picked, Purpose};
use crate::i18n::t;
use std::path::{Path, PathBuf};

pub const TOUCH: bool = false;

fn read_picked(p: &Path) -> Result<Picked, String> {
    let bytes = std::fs::read(p).map_err(|e| format!("{}\n{e}", p.display()))?;
    Ok(Picked {
        name: p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default(),
        location: Some(p.display().to_string()),
        bytes,
    })
}

/// Datei(en) auswählen; das Ergebnis kommt als [`Event::Picked`].
pub fn pick(purpose: Purpose, multiple: bool, start_dir: Option<&Path>) {
    let images = crate::pdf::IMAGE_EXTS;
    let office = crate::office::OFFICE_EXTS;
    let convertible: Vec<&str> = images.iter().chain(office).copied().collect();
    let mut dlg = rfd::FileDialog::new();
    dlg = match purpose {
        Purpose::InsertImage => dlg.add_filter(t("Bilder", "Images"), images),
        Purpose::Convert => dlg
            .add_filter(t("Bilder und Word-Dokumente", "Images and Word documents"), &convertible)
            .add_filter(t("Bilder", "Images"), images)
            .add_filter(t("Word-Dokumente", "Word documents"), office),
        Purpose::Open => {
            let all: Vec<&str> = std::iter::once("pdf").chain(convertible.iter().copied()).collect();
            dlg.add_filter(t("PDF, Bilder und Word-Dokumente", "PDF, images and Word documents"), &all)
                .add_filter(t("PDF-Dokumente", "PDF documents"), &["pdf"])
                .add_filter(t("Alle Dateien", "All files"), &["*"])
        }
        _ => dlg.add_filter(t("PDF-Dokumente", "PDF documents"), &["pdf"]).add_filter(t("Alle Dateien", "All files"), &["*"]),
    };
    if let Some(d) = start_dir {
        dlg = dlg.set_directory(d);
    }
    let paths: Vec<PathBuf> = if multiple { dlg.pick_files().unwrap_or_default() } else { dlg.pick_file().into_iter().collect() };
    if paths.is_empty() {
        return;
    }
    let mut files = Vec::new();
    for p in &paths {
        match read_picked(p) {
            Ok(f) => files.push(f),
            Err(e) => push(Event::Message(e)),
        }
    }
    if !files.is_empty() {
        push(Event::Picked { purpose, files });
    }
}

/// Datei direkt öffnen (Kommandozeile, Drag & Drop, zuletzt geöffnet).
pub fn open_path(p: &Path, purpose: Purpose) {
    match read_picked(p) {
        Ok(f) => push(Event::Picked { purpose, files: vec![f] }),
        Err(e) => push(Event::Message(format!("{e}\n{}", t("konnte nicht geöffnet werden.", "could not be opened.")))),
    }
}

/// An einen bekannten Speicherort schreiben (sicher über temporäre Datei).
pub fn write(location: &str, bytes: &[u8]) -> Result<(), String> {
    let path = PathBuf::from(location);
    let tmp = path.with_extension("speedypdf.tmp");
    std::fs::write(&tmp, bytes).and_then(|_| std::fs::rename(&tmp, &path)).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        format!(
            "{}\n{}\n\n{e}\n\n{}",
            t("Die Datei konnte nicht geschrieben werden:", "The file could not be written:"),
            path.display(),
            t("Ist sie in einem anderen Programm geöffnet?", "Is it open in another program?")
        )
    })
}

/// „Speichern unter“: Dialog und schreiben. Gibt (Speicherort, Name) zurück, wenn gespeichert.
pub fn save_as(default_name: &str, start_dir: Option<&Path>, bytes: Vec<u8>) -> Option<(String, String)> {
    let mut dlg = rfd::FileDialog::new().add_filter(t("PDF-Dokument", "PDF document"), &["pdf"]).set_file_name(default_name);
    if let Some(d) = start_dir {
        dlg = dlg.set_directory(d);
    }
    let mut p = dlg.save_file()?;
    if p.extension().is_none() {
        p = p.with_extension("pdf");
    }
    let loc = p.display().to_string();
    match write(&loc, &bytes) {
        Ok(()) => Some((loc.clone(), super::display_name(&loc))),
        Err(e) => {
            push(Event::Message(e));
            None
        }
    }
}

/// Fragt synchron nach ungespeicherten Änderungen: Some(true)=speichern, Some(false)=verwerfen, None=abbrechen.
#[cfg(not(target_os = "linux"))]
pub fn ask_save_changes() -> Option<bool> {
    let r = rfd::MessageDialog::new()
        .set_title("SpeedyPDF")
        .set_description(t("Das Dokument wurde geändert. Änderungen speichern?", "The document has changed. Save changes?"))
        .set_buttons(rfd::MessageButtons::YesNoCancel)
        .set_level(rfd::MessageLevel::Warning)
        .show();
    match r {
        rfd::MessageDialogResult::Yes => Some(true),
        rfd::MessageDialogResult::No => Some(false),
        _ => None,
    }
}

/// Linux: über zenity (GNOME u. a.) oder kdialog (KDE). Fehlt beides, wird nichts verworfen:
/// Abbrechen mit Hinweis, zuerst zu speichern.
#[cfg(target_os = "linux")]
pub fn ask_save_changes() -> Option<bool> {
    use std::process::Command;
    let text = t("Das Dokument wurde geändert. Änderungen speichern?", "The document has changed. Save changes?");
    let (save, discard, cancel) = (t("Speichern", "Save"), t("Nicht speichern", "Don't save"), t("Abbrechen", "Cancel"));
    // zenity: OK = 0, Abbrechen = 1; Zusatzknopf schreibt seinen Text auf stdout
    if let Ok(o) = Command::new("zenity")
        .args(["--question", "--title=SpeedyPDF", "--no-wrap"])
        .arg(format!("--text={text}"))
        .arg(format!("--ok-label={save}"))
        .arg(format!("--cancel-label={cancel}"))
        .arg(format!("--extra-button={discard}"))
        .output()
    {
        if String::from_utf8_lossy(&o.stdout).trim() == discard {
            return Some(false);
        }
        return match o.status.code() {
            Some(0) => Some(true),
            _ => None,
        };
    }
    // kdialog: Ja = 0, Nein = 1, Abbrechen = 2
    if let Ok(st) = Command::new("kdialog")
        .args(["--title", "SpeedyPDF", "--warningyesnocancel", text, "--yes-label", save, "--no-label", discard, "--cancel-label", cancel])
        .status()
    {
        return match st.code() {
            Some(0) => Some(true),
            Some(1) => Some(false),
            _ => None,
        };
    }
    push(Event::Message(
        t(
            "Das Dokument hat ungespeicherte Änderungen. Bitte zuerst speichern (Strg+S) und dann schliessen.",
            "The document has unsaved changes. Please save first (Ctrl+S), then close.",
        )
        .into(),
    ));
    None
}

pub fn copy_text(ctx: &egui::Context, s: String) {
    ctx.copy_text(s);
}

pub fn copy_image(ctx: &egui::Context, img: egui::ColorImage) {
    ctx.copy_image(img);
}

pub fn clipboard_text() -> Option<String> {
    arboard::Clipboard::new().ok()?.get_text().ok().filter(|t| !t.is_empty())
}

pub fn clipboard_image() -> Option<egui::ColorImage> {
    let img = arboard::Clipboard::new().ok()?.get_image().ok()?;
    Some(egui::ColorImage::from_rgba_unmultiplied([img.width, img.height], &img.bytes))
}

/// Ziel für Bildexport wählen. `single`: eine Datei, sonst Ordner.
pub fn export_target(single_name: Option<(&str, &str)>) -> Option<ExportSink> {
    match single_name {
        Some((name, ext)) => {
            let filter = if ext == "png" { t("PNG-Bild", "PNG image") } else { t("JPG-Bild", "JPG image") };
            rfd::FileDialog::new().add_filter(filter, &[ext]).set_file_name(name).save_file().map(ExportSink::File)
        }
        None => rfd::FileDialog::new()
            .set_title(t("Zielordner für die Bilder wählen", "Choose a folder for the images"))
            .pick_folder()
            .map(ExportSink::Folder),
    }
}

pub enum ExportSink {
    Folder(PathBuf),
    File(PathBuf),
}

impl ExportSink {
    pub fn store(&self, img: ImageOut) -> Result<(), String> {
        let path = match self {
            ExportSink::Folder(d) => d.join(&img.name),
            ExportSink::File(f) => f.clone(),
        };
        std::fs::write(&path, &img.bytes).map_err(|e| format!("{}: {e}", path.display()))
    }
    pub fn describe(&self) -> String {
        match self {
            ExportSink::Folder(d) | ExportSink::File(d) => d.display().to_string(),
        }
    }
}

pub fn open_default_settings() {
    crate::winsys::open_default_settings();
}

pub fn is_default() -> bool {
    crate::winsys::is_default()
}

pub fn error_box(msg: &str) {
    eprintln!("SpeedyPDF: {msg}");
    rfd::MessageDialog::new().set_title("SpeedyPDF").set_description(msg).set_level(rfd::MessageLevel::Error).show();
}

/// Ränder durch System-Leisten (nur Android relevant).
pub fn insets_px() -> [i32; 5] {
    [0; 5]
}

/// Vollbild (System-Leisten ausblenden) – nur auf Android.
pub fn set_fullscreen(_on: bool) {}

/// „Zurück“ gedrückt (Android, nur im Vollbild gemeldet).
pub fn take_back() -> bool {
    false
}

/// Einzelinstanz: Wird SpeedyPDF erneut gestartet (z. B. Doppelklick auf eine PDF),
/// übergibt der neue Prozess die Dateien an das laufende Fenster und beendet sich.
/// Verbindung über 127.0.0.1 mit zufälligem Token (Datei im Benutzerprofil).
pub mod single_instance {
    use super::super::{push, Event, Purpose};
    use std::io::{Read, Write};
    use std::net::{SocketAddr, TcpListener, TcpStream};
    use std::path::PathBuf;
    use std::time::Duration;

    fn info_file() -> Option<PathBuf> {
        // Windows: %LOCALAPPDATA%\SpeedyPDF; Linux: $XDG_RUNTIME_DIR/speedypdf (nur für diesen Benutzer lesbar)
        #[cfg(windows)]
        let dir = std::env::var_os("LOCALAPPDATA").map(PathBuf::from)?.join("SpeedyPDF");
        #[cfg(not(windows))]
        let dir = std::env::var_os("XDG_RUNTIME_DIR")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))?
            .join("speedypdf");
        std::fs::create_dir_all(&dir).ok()?;
        Some(dir.join("instance.txt"))
    }

    /// Dateien an eine laufende Instanz senden. `true` = erledigt, dieser Prozess kann enden.
    pub fn forward(files: &[PathBuf]) -> bool {
        let Some(f) = info_file() else { return false };
        let Ok(content) = std::fs::read_to_string(&f) else { return false };
        let mut parts = content.split_whitespace();
        let (Some(port), Some(token), Some(pid)) = (parts.next(), parts.next(), parts.next()) else { return false };
        let (Ok(port), Ok(pid)) = (port.parse::<u16>(), pid.parse::<u32>()) else { return false };
        let addr = SocketAddr::from(([127, 0, 0, 1], port));
        let Ok(mut s) = TcpStream::connect_timeout(&addr, Duration::from_millis(400)) else { return false };
        // dem laufenden Fenster erlauben, sich in den Vordergrund zu holen
        #[cfg(windows)]
        unsafe {
            let _ = windows::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow(pid);
        }
        let _ = pid;
        let mut msg = format!("{token}\n");
        for p in files {
            let abs = std::fs::canonicalize(p).unwrap_or_else(|_| p.clone());
            let s = abs.display().to_string();
            msg.push_str(s.strip_prefix(r"\?\").unwrap_or(&s));
            msg.push('\n');
        }
        let _ = s.set_write_timeout(Some(Duration::from_secs(2)));
        if s.write_all(msg.as_bytes()).is_err() {
            return false;
        }
        let _ = s.shutdown(std::net::Shutdown::Write);
        let mut ack = [0u8; 2];
        let _ = s.set_read_timeout(Some(Duration::from_secs(2)));
        matches!(s.read(&mut ack), Ok(n) if n >= 2 && &ack == b"OK")
    }

    /// Als erste Instanz auf weitere Starts lauschen.
    pub fn listen() {
        let Some(f) = info_file() else { return };
        let Ok(listener) = TcpListener::bind(("127.0.0.1", 0)) else { return };
        let Ok(port) = listener.local_addr().map(|a| a.port()) else { return };
        let token = format!(
            "{:x}{:x}",
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0),
            std::process::id() as u64 * 0x9E37_79B9
        );
        if std::fs::write(&f, format!("{port} {token} {}", std::process::id())).is_err() {
            return;
        }
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let mut stream = stream;
                let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
                let mut buf = String::new();
                if (&mut stream).take(64 * 1024).read_to_string(&mut buf).is_err() {
                    continue;
                }
                let mut lines = buf.lines();
                if lines.next() != Some(token.as_str()) {
                    continue;
                }
                let _ = stream.write_all(b"OK");
                for line in lines.filter(|l| !l.trim().is_empty()) {
                    super::open_path(std::path::Path::new(line.trim()), Purpose::Open);
                }
                // sofort nach vorne holen – auch wenn das Fenster minimiert ist
                #[cfg(windows)]
                crate::winsys::bring_to_front();
                push(Event::Focus);
            }
        });
    }
}
