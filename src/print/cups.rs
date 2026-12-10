//! Drucken unter Linux über CUPS (`lpstat`, `lpoptions`, `lp`).
//!
//! Die PDF geht als Vektordatei an CUPS (keine Rasterung). Seiten, Kopien, Papier und Skalierung
//! werden als Optionen übergeben; CUPS dreht Querformat-Seiten selbst passend aufs Blatt.
//! Druckereinstellungen werden als „Option=Wert“ des Papiers gespeichert, z. B. `PageSize=A4`.

use super::{Paper, Request, Scale};
use crate::i18n::t;
use egui::{pos2, vec2, Rect, Vec2};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Befehl mit englischer Ausgabe ausführen; `None`, wenn er fehlt oder scheitert.
fn output(cmd: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(cmd).args(args).env("LC_ALL", "C").output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Eingerichtete Drucker und der Index des Standarddruckers.
pub fn printers() -> (Vec<String>, Option<usize>) {
    let mut names: Vec<String> =
        output("lpstat", &["-e"]).unwrap_or_default().lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect();
    if names.is_empty() {
        // ältere CUPS-Versionen kennen -e nicht: „printer NAME is idle …“ / „NAME accepting requests …“
        names = output("lpstat", &["-a"])
            .unwrap_or_default()
            .lines()
            .filter_map(|l| l.split_whitespace().next())
            .map(String::from)
            .collect();
    }
    // „system default destination: NAME“ (fehlt ein Standard: „no system default destination“)
    let def = output("lpstat", &["-d"]).and_then(|s| s.split_once(':').map(|(_, n)| n.trim().to_string()));
    let idx = def.and_then(|d| names.iter().position(|n| *n == d));
    (names, idx)
}

/// Papiergrössen des Druckers: (Option, Werte, Standardwert).
fn media(name: &str) -> Option<(String, Vec<String>, Option<String>)> {
    let text = output("lpoptions", &["-p", name, "-l"])?;
    for key in ["PageSize", "media"] {
        let Some(line) = text.lines().find(|l| l.starts_with(&format!("{key}/")) || l.starts_with(&format!("{key}:"))) else { continue };
        let (_, values) = line.split_once(':')?;
        let mut all = Vec::new();
        let mut def = None;
        for v in values.split_whitespace() {
            let v = match v.strip_prefix('*') {
                Some(v) => {
                    def = Some(v.to_string());
                    v
                }
                None => v,
            };
            // eigene Grösse („Custom.WIDTHxHEIGHT“) lässt sich hier nicht sinnvoll wählen
            if !v.starts_with("Custom") {
                all.push(v.to_string());
            }
        }
        return Some((key.to_string(), all, def));
    }
    None
}

/// Wählbare Papiergrössen als gespeicherte Einstellung („PageSize=A4“) mit Blattgrösse.
/// Gängige Formate zuerst (A4, Letter, A3 …), der Rest in der Reihenfolge des Druckers.
pub fn paper_sizes(name: &str) -> Vec<(String, Option<Vec2>)> {
    const COMMON: [&str; 9] = ["a4", "letter", "a3", "a5", "legal", "a6", "b5", "executive", "tabloid"];
    let Some((key, all, _)) = media(name) else { return Vec::new() };
    let rank = |v: &str| {
        let base = v.to_ascii_lowercase();
        COMMON.iter().position(|c| *c == base).unwrap_or(COMMON.len())
    };
    let mut list: Vec<(usize, usize, String)> = all.into_iter().enumerate().map(|(i, v)| (rank(&v), i, v)).collect();
    list.sort();
    list.into_iter().map(|(_, _, v)| (format!("{key}={v}"), size_of(&v))).collect()
}

/// Standardpapier des Druckers.
pub fn default_settings(name: &str) -> Option<Vec<u8>> {
    let (key, all, def) = media(name)?;
    let v = def.or_else(|| all.into_iter().next())?;
    Some(format!("{key}={v}").into_bytes())
}

/// Kein Treiberdialog unter Linux – das Papier wird direkt im Druckdialog gewählt.
pub fn properties(_: &str, _: Option<&[u8]>) -> Option<Vec<u8>> {
    None
}

pub fn paper(_: &str, dm: Option<&[u8]>) -> Option<Paper> {
    let s = std::str::from_utf8(dm?).ok()?;
    let size = size_of(s.split_once('=').map(|(_, v)| v).unwrap_or(s))?;
    Some(Paper { size, area: Rect::from_min_size(pos2(0.0, 0.0), size) })
}

/// Blattgrösse in Punkt aus einem CUPS-/PPD-Papiernamen:
/// „A4“, „Letter“, „A4.Borderless“, „w595h842“ oder IPP-Namen wie „iso_a4_210x297mm“.
pub fn size_of(code: &str) -> Option<Vec2> {
    let c = code.to_ascii_lowercase();
    let base = c.split('.').next().unwrap_or(&c);
    let known = [
        ("a3", 842.0, 1191.0),
        ("a4", 595.0, 842.0),
        ("a5", 420.0, 595.0),
        ("a6", 298.0, 420.0),
        ("b5", 499.0, 709.0),
        ("letter", 612.0, 792.0),
        ("legal", 612.0, 1008.0),
        ("executive", 522.0, 756.0),
        ("tabloid", 792.0, 1224.0),
    ];
    if let Some(&(_, w, h)) = known.iter().find(|(n, _, _)| *n == base) {
        return Some(vec2(w, h));
    }
    // PPD: „w595h842“ (Punkt)
    if let Some(rest) = base.strip_prefix('w') {
        if let Some((w, h)) = rest.split_once('h') {
            if let (Ok(w), Ok(h)) = (w.parse::<f32>(), h.parse::<f32>()) {
                return Some(vec2(w, h));
            }
        }
    }
    // PPD: „11x17“ (Zoll)
    if let Some((w, h)) = base.split_once('x') {
        if let (Ok(w), Ok(h)) = (w.parse::<f32>(), h.parse::<f32>()) {
            return Some(vec2(w * 72.0, h * 72.0));
        }
    }
    // IPP: „…_210x297mm“ bzw. „…_8.5x11in“
    let last = c.rsplit('_').next()?;
    let (num, unit) = if let Some(n) = last.strip_suffix("mm") {
        (n, 72.0 / 25.4)
    } else if let Some(n) = last.strip_suffix("in") {
        (n, 72.0)
    } else {
        return None;
    };
    let (w, h) = num.split_once('x')?;
    Some(vec2(w.parse::<f32>().ok()? * unit, h.parse::<f32>().ok()? * unit))
}

pub fn request(name: &str, dm: Option<&[u8]>, pages: &[usize], copies: usize, scale: Scale) -> Option<Request> {
    Some(Request {
        printer: name.to_string(),
        media: dm.and_then(|d| std::str::from_utf8(d).ok()).map(String::from),
        copies: copies.max(1),
        pages: pages.to_vec(),
        scale,
    })
}

pub fn run(bytes: &[u8], password: Option<&str>, req: &Request, title: &str, done: &AtomicUsize) -> Result<String, String> {
    // nur die gewählten Seiten, ohne Passwort (CUPS kann verschlüsselte PDFs nicht öffnen)
    let pdf = crate::pdf::extract_pages(bytes, password, &req.pages)?;
    let nonce = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let path = std::env::temp_dir().join(format!("speedypdf-print-{}-{nonce}.pdf", std::process::id()));
    std::fs::write(&path, &pdf).map_err(|e| e.to_string())?;

    let mut cmd = Command::new("lp");
    cmd.env("LC_ALL", "C").arg("-d").arg(&req.printer).arg("-n").arg(req.copies.to_string()).arg("-t").arg(title);
    if let Some(m) = &req.media {
        cmd.arg("-o").arg(m);
    }
    // auto = nur zu grosse Seiten verkleinern
    let scaling = match req.scale {
        Scale::Shrink => "auto",
        Scale::Fit => "fit",
        Scale::Actual => "none",
    };
    cmd.arg("-o").arg(format!("print-scaling={scaling}"));
    if req.copies > 1 {
        cmd.arg("-o").arg("collate=true");
    }
    cmd.arg("--").arg(&path);
    let out = cmd.output();
    let _ = std::fs::remove_file(&path);
    let out = out.map_err(|e| format!("{}\n{e}", t("Das Druckprogramm „lp“ (CUPS) wurde nicht gefunden.", "The print command “lp” (CUPS) was not found.")))?;
    if !out.status.success() {
        return Err(format!(
            "{}\n{}",
            t("Der Druckauftrag wurde abgelehnt.", "The print job was rejected."),
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    done.store(req.pages.len(), Ordering::Relaxed);
    Ok(format!("{} {}", req.pages.len(), t("Seite(n) an den Drucker gesendet.", "page(s) sent to the printer.")))
}

#[cfg(test)]
mod tests {
    #[test]
    fn paper_names() {
        let s = |c| super::size_of(c).map(|v| (v.x.round(), v.y.round()));
        assert_eq!(s("A4"), Some((595.0, 842.0)));
        assert_eq!(s("Letter.Borderless"), Some((612.0, 792.0)));
        assert_eq!(s("w288h432"), Some((288.0, 432.0)));
        assert_eq!(s("iso_a4_210x297mm"), Some((595.0, 842.0)));
        assert_eq!(s("na_letter_8.5x11in"), Some((612.0, 792.0)));
        assert_eq!(s("11x17"), Some((792.0, 1224.0)));
        assert_eq!(s("Unbekannt"), None);
    }
}
