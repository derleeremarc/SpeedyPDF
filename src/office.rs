//! Word-Dokumente → PDF über ein installiertes Programm (nur Windows):
//! zuerst Microsoft Word (per COM-Automation), sonst LibreOffice (headless).
//! SpeedyPDF selbst bleibt dadurch schlank – es bringt keinen eigenen Word-Renderer mit.

use crate::i18n::t;
use crate::platform::{push, Event};

/// Dateiendungen, die über Word/LibreOffice umgewandelt werden.
pub const OFFICE_EXTS: &[&str] = &["docx", "doc", "docm", "dotx", "dot", "rtf", "odt"];

/// Kann diese Datei als Word-Dokument umgewandelt werden?
pub fn is_office(name: &str) -> bool {
    let ext = name.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    cfg!(windows) && OFFICE_EXTS.contains(&ext.as_str())
}

/// Umwandlung im Hintergrund starten; das Ergebnis kommt als [`Event::Converted`].
pub fn start(name: String, bytes: Vec<u8>) {
    std::thread::spawn(move || {
        let stem = name.rsplit_once('.').map(|(s, _)| s.to_string()).unwrap_or_else(|| name.clone());
        let result = run(&name, &bytes);
        push(Event::Converted { name: format!("{stem}.pdf"), source: name, result });
    });
}

#[cfg(windows)]
fn run(name: &str, bytes: &[u8]) -> Result<Vec<u8>, String> {
    use std::path::PathBuf;
    let nonce = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let dir = std::env::temp_dir().join(format!("SpeedyPDF-convert-{}-{nonce}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let cleanup = Cleanup(dir.clone());
    // Dateiname ohne Pfadanteile, damit nichts außerhalb des Ordners landet
    let safe: String = name.chars().map(|c| if r#"\/:*?"<>|"#.contains(c) { '_' } else { c }).collect();
    let input = dir.join(&safe);
    std::fs::write(&input, bytes).map_err(|e| e.to_string())?;
    let stem = input.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "doc".into());
    let output: PathBuf = dir.join(format!("{stem}.pdf"));

    let word = convert_with_word(&dir, &input, &output);
    if word.is_ok() && output.exists() {
        let r = std::fs::read(&output).map_err(|e| e.to_string());
        drop(cleanup);
        return r;
    }
    let lo = convert_with_libreoffice(&dir, &input);
    if lo.is_ok() && output.exists() {
        let r = std::fs::read(&output).map_err(|e| e.to_string());
        drop(cleanup);
        return r;
    }
    drop(cleanup);
    match (word, lo) {
        (Err(Missing), Err(Missing)) => Err(t(
            "Zum Umwandeln von Word-Dokumenten wird Microsoft Word oder LibreOffice benötigt.",
            "Converting Word documents requires Microsoft Word or LibreOffice.",
        )
        .into()),
        (Err(Failed(e)), _) | (_, Err(Failed(e))) => Err(format!(
            "{}\n{e}",
            t("Das Dokument konnte nicht umgewandelt werden (eventuell passwortgeschützt oder beschädigt).",
              "The document could not be converted (it may be password protected or damaged).")
        )),
        _ => Err(t("Das Dokument konnte nicht umgewandelt werden.", "The document could not be converted.").into()),
    }
}

#[cfg(not(windows))]
fn run(_: &str, _: &[u8]) -> Result<Vec<u8>, String> {
    Err(t("Word-Dokumente können hier nicht umgewandelt werden.", "Word documents cannot be converted here.").into())
}

#[cfg(windows)]
use ConvErr::*;

#[cfg(windows)]
enum ConvErr {
    /// Programm nicht installiert
    Missing,
    /// Programm vorhanden, Umwandlung fehlgeschlagen
    Failed(String),
}

#[cfg(windows)]
struct Cleanup(std::path::PathBuf);

#[cfg(windows)]
impl Drop for Cleanup {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Exitcode des Word-Skripts, wenn Word nicht installiert ist.
#[cfg(windows)]
const NO_WORD: i32 = 3;

#[cfg(windows)]
const WORD_SCRIPT: &str = r#"
$ErrorActionPreference = 'Stop'
$in = $args[0]; $out = $args[1]
try { $w = New-Object -ComObject Word.Application } catch { exit 3 }
try {
    $w.DisplayAlerts = 0
    # Schreibgeschützt öffnen; ein Platzhalter-Passwort verhindert, dass Word nach einem fragt
    $d = $w.Documents.Open($in, $false, $true, $false, 'speedypdf-no-password')
    $d.ExportAsFixedFormat($out, 17)
    $d.Close([ref]0)
} catch {
    [Console]::Error.WriteLine($_.Exception.Message)
    exit 1
} finally {
    # Nur beenden, wenn Word sonst nichts offen hat (falls eine laufende Instanz benutzt wurde)
    try { if ($w.Documents.Count -eq 0) { $w.Quit() } } catch {}
}
exit 0
"#;

#[cfg(windows)]
fn convert_with_word(dir: &std::path::Path, input: &std::path::Path, output: &std::path::Path) -> Result<(), ConvErr> {
    let script = dir.join("word2pdf.ps1");
    std::fs::write(&script, WORD_SCRIPT).map_err(|e| Failed(e.to_string()))?;
    let mut cmd = std::process::Command::new("powershell.exe");
    cmd.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File"]).arg(&script).arg(input).arg(output);
    match run_hidden(cmd, 180)? {
        (0, _) => Ok(()),
        (NO_WORD, _) => Err(Missing),
        (_, err) => Err(Failed(err)),
    }
}

#[cfg(windows)]
fn convert_with_libreoffice(dir: &std::path::Path, input: &std::path::Path) -> Result<(), ConvErr> {
    let candidates = ["ProgramFiles", "ProgramFiles(x86)", "ProgramW6432"]
        .iter()
        .filter_map(|v| std::env::var_os(v))
        .map(|p| std::path::PathBuf::from(p).join("LibreOffice").join("program").join("soffice.exe"));
    let Some(soffice) = candidates.into_iter().find(|p| p.exists()) else { return Err(Missing) };
    // eigenes Profil, damit eine bereits offene LibreOffice-Sitzung nicht stört
    let profile = dir.join("lo-profile");
    let profile_url = format!("file:///{}", profile.display().to_string().replace('\\', "/"));
    let mut cmd = std::process::Command::new(soffice);
    cmd.arg(format!("-env:UserInstallation={profile_url}"))
        .args(["--headless", "--norestore", "--nolockcheck", "--convert-to", "pdf", "--outdir"])
        .arg(dir)
        .arg(input);
    match run_hidden(cmd, 180)? {
        (0, _) => Ok(()),
        (_, err) => Err(Failed(err)),
    }
}

/// Startet ein Programm ohne Konsolenfenster und wartet höchstens `secs` Sekunden.
/// Ergebnis: (Exitcode, Fehlerausgabe)
#[cfg(windows)]
fn run_hidden(mut cmd: std::process::Command, secs: u64) -> Result<(i32, String), ConvErr> {
    use std::io::Read;
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    cmd.creation_flags(CREATE_NO_WINDOW)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped());
    let mut child = cmd.spawn().map_err(|_| Missing)?;
    let start = std::time::Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let mut err = String::new();
                if let Some(mut e) = child.stderr.take() {
                    let _ = e.read_to_string(&mut err);
                }
                return Ok((status.code().unwrap_or(-1), err.trim().to_string()));
            }
            Ok(None) if start.elapsed().as_secs() < secs => std::thread::sleep(std::time::Duration::from_millis(200)),
            _ => {
                let _ = child.kill();
                return Err(Failed(t("Zeitüberschreitung beim Umwandeln.", "Conversion timed out.").into()));
            }
        }
    }
}

#[cfg(all(test, windows))]
mod tests {
    /// Braucht Word oder LibreOffice: `SPEEDY_DOCX=pfad\zu\datei.docx cargo test -- --ignored office`
    #[test]
    #[ignore]
    fn office_convert() {
        let path = std::env::var("SPEEDY_DOCX").expect("SPEEDY_DOCX setzen");
        let bytes = std::fs::read(&path).unwrap();
        let name = std::path::Path::new(&path).file_name().unwrap().to_string_lossy().to_string();
        let t0 = std::time::Instant::now();
        let pdf = super::run(&name, &bytes).unwrap();
        assert!(pdf.starts_with(b"%PDF"));
        std::fs::write(std::env::temp_dir().join("speedypdf-office.pdf"), &pdf).unwrap();
        eprintln!("umgewandelt in {:?}, {} Bytes", t0.elapsed(), pdf.len());
    }
}
