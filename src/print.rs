//! Drucken mit eigenem Druckdialog samt Vorschau: Windows über GDI, Linux über CUPS (`print/cups.rs`).
//! (macOS nutzt den Systemdialog, siehe `macos.rs`.)

#[allow(unused_imports)]
use crate::pdf;
use egui::{pos2, vec2, Rect, Vec2};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

pub struct Job {
    pub total: usize,
    pub done: Arc<AtomicUsize>,
    pub finished: Arc<AtomicBool>,
    pub result: Arc<Mutex<Option<Result<String, String>>>>,
}

/// Größe einer Seite auf dem Blatt
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Scale {
    /// zu große Seiten verkleinern, sonst Originalgröße
    Shrink,
    /// an den bedruckbaren Bereich anpassen (auch vergrößern)
    Fit,
    /// Originalgröße (kann abgeschnitten werden)
    Actual,
}

/// Papier des gewählten Druckers (in Punkt, 1/72 Zoll).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Paper {
    pub size: Vec2,
    /// bedruckbarer Bereich, relativ zur linken oberen Blattecke
    pub area: Rect,
}

impl Paper {
    /// A4 ohne Ränder – wenn kein Drucker Auskunft gibt.
    pub const A4: Paper = Paper {
        size: Vec2 { x: 595.0, y: 842.0 },
        area: Rect { min: egui::Pos2 { x: 0.0, y: 0.0 }, max: egui::Pos2 { x: 595.0, y: 842.0 } },
    };
}

/// Lage einer Seite (`page`: Anzeigegröße in Punkt) im bedruckbaren Bereich (`area`: Größe in
/// Punkt). Querformat-Seiten auf Hochformat-Papier werden gedreht (und umgekehrt).
/// Ergebnis: (drehen, Rechteck relativ zur linken oberen Ecke des bedruckbaren Bereichs).
pub fn place(page: Vec2, area: Vec2, scale: Scale) -> (bool, Rect) {
    let rotate = (page.x > page.y) != (area.x > area.y) && (page.x - page.y).abs() > 0.5 && (area.x - area.y).abs() > 0.5;
    let p = if rotate { vec2(page.y, page.x) } else { page };
    let fit = (area.x / p.x).min(area.y / p.y);
    let s = match scale {
        Scale::Shrink => fit.min(1.0),
        Scale::Fit => fit,
        Scale::Actual => 1.0,
    };
    let sz = p * s;
    (rotate, Rect::from_min_size(pos2((area.x - sz.x) / 2.0, (area.y - sz.y) / 2.0), sz))
}

/// Gewählte Einstellungen, bereit zum Drucken.
pub struct Request {
    #[cfg(windows)]
    hdc: usize,
    #[cfg(target_os = "linux")]
    printer: String,
    /// Papier als CUPS-Option, z. B. „PageSize=A4“
    #[cfg(target_os = "linux")]
    media: Option<String>,
    #[cfg(target_os = "linux")]
    copies: usize,
    pub pages: Vec<usize>,
    pub scale: Scale,
}

// ---------------------------------------------------------------------------
// Drucker (Windows)

#[cfg(windows)]
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Installierte Drucker und der Index des Standarddruckers.
#[cfg(windows)]
pub fn printers() -> (Vec<String>, Option<usize>) {
    use windows::core::{PCWSTR, PWSTR};
    use windows::Win32::Graphics::Printing::*;
    let mut names = Vec::new();
    unsafe {
        let flags = PRINTER_ENUM_LOCAL | PRINTER_ENUM_CONNECTIONS;
        let (mut need, mut count) = (0u32, 0u32);
        let _ = EnumPrintersW(flags, PCWSTR::null(), 4, None, &mut need, &mut count);
        if need > 0 {
            // als u64 anlegen, damit die Strukturen ausgerichtet sind
            let mut buf = vec![0u64; (need as usize).div_ceil(8)];
            let bytes = std::slice::from_raw_parts_mut(buf.as_mut_ptr() as *mut u8, need as usize);
            if EnumPrintersW(flags, PCWSTR::null(), 4, Some(bytes), &mut need, &mut count).is_ok() {
                let infos = std::slice::from_raw_parts(buf.as_ptr() as *const PRINTER_INFO_4W, count as usize);
                for i in infos {
                    if let Ok(n) = i.pPrinterName.to_string() {
                        names.push(n);
                    }
                }
            }
        }
        let mut len = 0u32;
        let _ = GetDefaultPrinterW(None, &mut len);
        let mut def = None;
        if len > 0 {
            let mut b = vec![0u16; len as usize];
            if GetDefaultPrinterW(Some(PWSTR(b.as_mut_ptr())), &mut len).as_bool() {
                let d = String::from_utf16_lossy(&b[..b.iter().position(|&c| c == 0).unwrap_or(b.len())]);
                def = names.iter().position(|n| *n == d);
                if def.is_none() && !d.is_empty() {
                    names.insert(0, d);
                    def = Some(0);
                }
            }
        }
        (names, def)
    }
}

#[cfg(target_os = "linux")]
mod cups;
#[cfg(target_os = "linux")]
pub use cups::{default_settings, paper, paper_sizes, printers, properties, request};

#[cfg(not(any(windows, target_os = "linux")))]
pub fn printers() -> (Vec<String>, Option<usize>) {
    (Vec::new(), None)
}

/// Wählbare Papiergrössen (nur Linux; Windows wählt das Papier im Treiberdialog).
#[cfg(not(target_os = "linux"))]
pub fn paper_sizes(_: &str) -> Vec<(String, Option<Vec2>)> {
    Vec::new()
}

/// DEVMODE-Puffer (Druckereinstellungen) eines Druckers holen bzw. – mit `prompt` – den
/// Einstellungsdialog des Druckertreibers zeigen. `None`: abgebrochen oder Fehler.
#[cfg(windows)]
fn devmode(name: &str, input: Option<&[u8]>, prompt: bool) -> Option<Vec<u8>> {
    use windows::core::PCWSTR;
    use windows::Win32::Graphics::Gdi::*;
    use windows::Win32::Graphics::Printing::*;
    use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
    let n = wide(name);
    unsafe {
        let mut h = PRINTER_HANDLE::default();
        OpenPrinterW(PCWSTR(n.as_ptr()), &mut h, None).ok()?;
        let size = DocumentPropertiesW(None, h, PCWSTR(n.as_ptr()), None, None, 0);
        let mut out = None;
        if size > 0 {
            let mut buf = vec![0u64; (size as usize).div_ceil(8)];
            let dm = buf.as_mut_ptr() as *mut DEVMODEW;
            let mut mode = DM_OUT_BUFFER.0;
            let inp = input.map(|b| b.as_ptr() as *const DEVMODEW);
            if inp.is_some() {
                mode |= DM_IN_BUFFER.0;
            }
            let hwnd = if prompt {
                mode |= DM_IN_PROMPT.0;
                Some(GetForegroundWindow())
            } else {
                None
            };
            // IDOK = 1
            if DocumentPropertiesW(hwnd, h, PCWSTR(n.as_ptr()), Some(dm), inp, mode) == 1 {
                let bytes = std::slice::from_raw_parts(buf.as_ptr() as *const u8, size as usize);
                out = Some(bytes.to_vec());
            }
        }
        let _ = ClosePrinter(h);
        out
    }
}

/// Standardeinstellungen eines Druckers.
#[cfg(windows)]
pub fn default_settings(name: &str) -> Option<Vec<u8>> {
    devmode(name, None, false)
}

/// Einstellungsdialog des Druckertreibers (Papier, Ausrichtung, Qualität …).
#[cfg(windows)]
pub fn properties(name: &str, current: Option<&[u8]>) -> Option<Vec<u8>> {
    devmode(name, current, true)
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn default_settings(_: &str) -> Option<Vec<u8>> {
    None
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn properties(_: &str, _: Option<&[u8]>) -> Option<Vec<u8>> {
    None
}

/// Gerätekontext für Drucker `name` mit Einstellungen `dm` (Kopien macht SpeedyPDF selbst).
#[cfg(windows)]
fn create_dc(name: &str, dm: Option<&[u8]>, info_only: bool) -> Option<windows::Win32::Graphics::Gdi::HDC> {
    use windows::core::PCWSTR;
    use windows::Win32::Graphics::Gdi::*;
    let n = wide(name);
    let mut dm = dm.map(|b| {
        let mut v = vec![0u64; b.len().div_ceil(8)];
        unsafe { std::ptr::copy_nonoverlapping(b.as_ptr(), v.as_mut_ptr() as *mut u8, b.len()) };
        v
    });
    // Puffer kommt von DocumentPropertiesW und ist mindestens so groß wie DEVMODEW
    let ptr = dm.as_mut().filter(|v| v.len() * 8 >= std::mem::size_of::<DEVMODEW>()).map(|v| {
        let p = v.as_mut_ptr() as *mut DEVMODEW;
        unsafe {
            if ((*p).dmFields & DM_COPIES).0 != 0 {
                (*p).Anonymous1.Anonymous1.dmCopies = 1;
            }
        }
        p as *const DEVMODEW
    });
    let hdc = unsafe {
        if info_only {
            CreateICW(PCWSTR::null(), PCWSTR(n.as_ptr()), PCWSTR::null(), ptr)
        } else {
            CreateDCW(PCWSTR::null(), PCWSTR(n.as_ptr()), PCWSTR::null(), ptr)
        }
    };
    (!hdc.is_invalid()).then_some(hdc)
}

/// Papiergröße und bedruckbarer Bereich.
#[cfg(windows)]
pub fn paper(name: &str, dm: Option<&[u8]>) -> Option<Paper> {
    use windows::Win32::Graphics::Gdi::*;
    let hdc = create_dc(name, dm, true)?;
    let cap = |i| unsafe { GetDeviceCaps(Some(hdc), i) as f32 };
    let (dx, dy) = (cap(LOGPIXELSX), cap(LOGPIXELSY));
    let (pw, ph, ox, oy, w, h) = (cap(PHYSICALWIDTH), cap(PHYSICALHEIGHT), cap(PHYSICALOFFSETX), cap(PHYSICALOFFSETY), cap(HORZRES), cap(VERTRES));
    unsafe {
        let _ = DeleteDC(hdc);
    }
    if dx <= 0.0 || dy <= 0.0 || w <= 0.0 || h <= 0.0 {
        return None;
    }
    let (sx, sy) = (72.0 / dx, 72.0 / dy);
    let (pw, ph) = if pw > 0.0 && ph > 0.0 { (pw, ph) } else { (w, h) };
    Some(Paper {
        size: vec2(pw * sx, ph * sy),
        area: Rect::from_min_size(pos2(ox * sx, oy * sy), vec2(w * sx, h * sy)),
    })
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn paper(_: &str, _: Option<&[u8]>) -> Option<Paper> {
    None
}

/// Druckauftrag vorbereiten.
#[cfg(windows)]
pub fn request(name: &str, dm: Option<&[u8]>, pages: &[usize], copies: usize, scale: Scale) -> Option<Request> {
    let hdc = create_dc(name, dm, false)?;
    let mut all = Vec::new();
    for _ in 0..copies.max(1) {
        all.extend_from_slice(pages);
    }
    Some(Request { hdc: hdc.0 as usize, pages: all, scale })
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn request(_: &str, _: Option<&[u8]>, _: &[usize], _: usize, _: Scale) -> Option<Request> {
    None
}

pub fn start(bytes: Vec<u8>, password: Option<String>, req: Request, title: String) -> Job {
    let job = Job {
        total: req.pages.len(),
        done: Arc::new(AtomicUsize::new(0)),
        finished: Arc::new(AtomicBool::new(false)),
        result: Arc::new(Mutex::new(None)),
    };
    let (done, finished, result) = (job.done.clone(), job.finished.clone(), job.result.clone());
    std::thread::spawn(move || {
        let r = run(&bytes, password.as_deref(), &req, &title, &done);
        *result.lock().unwrap() = Some(r);
        finished.store(true, Ordering::Release);
    });
    job
}

#[cfg(windows)]
fn run(bytes: &[u8], password: Option<&str>, req: &Request, title: &str, done: &AtomicUsize) -> Result<String, String> {
    use windows::core::PCWSTR;
    use windows::Win32::Graphics::Gdi::*;
    use windows::Win32::Storage::Xps::*;

    let hdc = HDC(req.hdc as *mut _);
    let result = (|| -> Result<String, String> {
        let doc = pdf::load(bytes, password).map_err(|_| crate::i18n::t("Dokument konnte nicht geladen werden", "Could not load document").to_string())?;
        let name: Vec<u16> = wide(title);
        let di = DOCINFOW {
            cbSize: std::mem::size_of::<DOCINFOW>() as i32,
            lpszDocName: PCWSTR(name.as_ptr()),
            ..Default::default()
        };
        if unsafe { StartDocW(hdc, &di) } <= 0 {
            return Err(crate::i18n::t("Druckauftrag konnte nicht gestartet werden.", "Could not start the print job.").into());
        }
        let (dev_w, dev_h, dpi_x, dpi_y) = unsafe {
            (
                GetDeviceCaps(Some(hdc), HORZRES) as f32,
                GetDeviceCaps(Some(hdc), VERTRES) as f32,
                GetDeviceCaps(Some(hdc), LOGPIXELSX) as f32,
                GetDeviceCaps(Some(hdc), LOGPIXELSY) as f32,
            )
        };
        let area = vec2(dev_w / dpi_x * 72.0, dev_h / dpi_y * 72.0);
        for &p in &req.pages {
            let Some(info) = doc.pages().get(p as i32).ok().map(|pg| pdf::page_info(&pg)) else { continue };
            let (rotate, r) = place(info.size, area, req.scale);
            // Punkt → Gerätepixel
            let (x0, y0) = (r.min.x / 72.0 * dpi_x, r.min.y / 72.0 * dpi_y);
            let (tw, th) = (r.width() / 72.0 * dpi_x, r.height() / 72.0 * dpi_y);
            // Auflösung der gedruckten Seite: Druckerauflösung, höchstens 300 dpi
            let s = r.width().max(r.height()) / info.size.x.max(info.size.y);
            let render_dpi = (dpi_x * s).min(300.0);
            let mut img = pdf::render_page_dpi(&doc, p, render_dpi).ok_or(crate::i18n::t("Seite konnte nicht gerendert werden", "Could not render page"))?;
            if rotate {
                img = image::imageops::rotate90(&img);
            }
            let (iw, ih) = (img.width() as i32, img.height() as i32);
            let mut bgra = img.into_raw();
            for px in bgra.chunks_exact_mut(4) {
                px.swap(0, 2);
            }
            let bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: iw,
                    biHeight: -ih,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            unsafe {
                StartPage(hdc);
                SetStretchBltMode(hdc, HALFTONE);
                StretchDIBits(
                    hdc,
                    x0.round() as i32,
                    y0.round() as i32,
                    tw.round() as i32,
                    th.round() as i32,
                    0,
                    0,
                    iw,
                    ih,
                    Some(bgra.as_ptr() as *const _),
                    &bmi,
                    DIB_RGB_COLORS,
                    SRCCOPY,
                );
                EndPage(hdc);
            }
            done.fetch_add(1, Ordering::Relaxed);
        }
        unsafe { EndDoc(hdc) };
        Ok(format!("{} {}", req.pages.len(), crate::i18n::t("Seite(n) an den Drucker gesendet.", "page(s) sent to the printer.")))
    })();
    unsafe {
        let _ = DeleteDC(hdc);
    }
    result
}

#[cfg(target_os = "linux")]
use cups::run;

#[cfg(not(any(windows, target_os = "linux")))]
fn run(_: &[u8], _: Option<&str>, _: &Request, _: &str, _: &AtomicUsize) -> Result<String, String> {
    Err(crate::i18n::t("Drucken wird nur unter Windows unterstützt.", "Printing is only supported on Windows.").into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placement() {
        let a4 = vec2(595.0, 842.0);
        // A4 hoch auf A4 hoch: unverändert, mittig
        let (rot, r) = place(a4, vec2(595.0, 842.0), Scale::Shrink);
        assert!(!rot && (r.width() - 595.0).abs() < 0.01 && r.min.x.abs() < 0.01);
        // A4 quer auf A4 hoch: gedreht
        let (rot, r) = place(vec2(842.0, 595.0), vec2(580.0, 820.0), Scale::Shrink);
        assert!(rot && r.width() <= 580.01 && r.height() <= 820.01);
        // kleine Seite: Shrink lässt sie, Fit vergrößert
        let (_, r) = place(vec2(200.0, 300.0), a4, Scale::Shrink);
        assert!((r.width() - 200.0).abs() < 0.01);
        assert!((r.center().x - 297.5).abs() < 0.01 && (r.center().y - 421.0).abs() < 0.01);
        let (_, r) = place(vec2(200.0, 300.0), a4, Scale::Fit);
        assert!((r.width() - 561.33).abs() < 0.1 || (r.width() - 595.0).abs() < 0.1);
        // Originalgröße: größer als das Blatt bleibt größer
        let (_, r) = place(vec2(1190.0, 1684.0), a4, Scale::Actual);
        assert!((r.width() - 1190.0).abs() < 0.01 && r.min.x < 0.0);
    }
}

#[cfg(test)]
mod probe {
    /// Drucker dieses Rechners auflisten: cargo test --lib list_printers -- --ignored --nocapture
    #[test]
    #[ignore]
    fn list_printers() {
        let (ps, def) = super::printers();
        println!("Standard: {def:?}");
        for p in &ps {
            let dm = super::default_settings(p);
            println!("{p}: devmode={:?} paper={:?}", dm.as_ref().map(|d| d.len()), super::paper(p, dm.as_deref()));
        }
    }
}
