//! Drucken über den Windows-Druckdialog (GDI).

#[allow(unused_imports)]
use crate::pdf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

pub struct Job {
    pub total: usize,
    pub done: Arc<AtomicUsize>,
    pub finished: Arc<AtomicBool>,
    pub result: Arc<Mutex<Option<Result<String, String>>>>,
}

/// Ergebnis des Druckdialogs.
pub struct Request {
    hdc: usize,
    pub pages: Vec<usize>,
}

#[cfg(windows)]
pub fn dialog(page_count: usize, current: usize) -> Option<Request> {
    use windows::Win32::UI::Controls::Dialogs::*;
    use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

    let mut pd = PRINTDLGW {
        lStructSize: std::mem::size_of::<PRINTDLGW>() as u32,
        hwndOwner: unsafe { GetForegroundWindow() },
        Flags: PD_RETURNDC | PD_ALLPAGES | PD_USEDEVMODECOPIESANDCOLLATE | PD_NOSELECTION | PD_NOCURRENTPAGE,
        nFromPage: (current + 1) as u16,
        nToPage: (current + 1) as u16,
        nMinPage: 1,
        nMaxPage: page_count.min(u16::MAX as usize) as u16,
        nCopies: 1,
        ..Default::default()
    };
    let ok = unsafe { PrintDlgW(&mut pd) }.as_bool();
    if !ok || pd.hDC.is_invalid() {
        return None;
    }
    let pages: Vec<usize> = if (pd.Flags & PD_PAGENUMS).0 != 0 {
        let a = (pd.nFromPage.max(1) as usize - 1).min(page_count - 1);
        let b = (pd.nToPage.max(1) as usize - 1).min(page_count - 1);
        (a.min(b)..=a.max(b)).collect()
    } else {
        (0..page_count).collect()
    };
    let copies = pd.nCopies.max(1) as usize;
    let mut all = Vec::new();
    for _ in 0..copies {
        all.extend_from_slice(&pages);
    }
    Some(Request { hdc: pd.hDC.0 as usize, pages: all })
}

#[cfg(not(windows))]
pub fn dialog(_page_count: usize, _current: usize) -> Option<Request> {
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
        let name: Vec<u16> = title.encode_utf16().chain(std::iter::once(0)).collect();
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
        for &p in &req.pages {
            let Some(info) = doc.pages().get(p as i32).ok().map(|pg| pdf::page_info(&pg)) else { continue };
            let (mut w, mut h) = (info.size.x, info.size.y);
            // Querformat-Seiten auf Hochformat-Papier drehen (und umgekehrt)
            let rotate = (w > h) != (dev_w > dev_h);
            if rotate {
                std::mem::swap(&mut w, &mut h);
            }
            let pw = w / 72.0 * dpi_x;
            let ph = h / 72.0 * dpi_y;
            let s = (dev_w / pw).min(dev_h / ph).min(1.0);
            let (tw, th) = (pw * s, ph * s);
            let (ox, oy) = ((dev_w - tw) / 2.0, (dev_h - th) / 2.0);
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
                    ox.round() as i32,
                    oy.round() as i32,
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

#[cfg(not(windows))]
fn run(_: &[u8], _: Option<&str>, _: &Request, _: &str, _: &AtomicUsize) -> Result<String, String> {
    Err(crate::i18n::t("Drucken wird nur unter Windows unterstützt.", "Printing is only supported on Windows.").into())
}
