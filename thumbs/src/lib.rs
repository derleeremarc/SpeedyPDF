//! Vorschaubilder für PDF-Dateien im Windows-Explorer.
//!
//! Explorer lädt diese DLL als „Thumbnail Provider“ (IThumbnailProvider) in einem
//! eigenen Hilfsprozess. Sie liest die Datei aus dem übergebenen Datenstrom,
//! rendert Seite 1 mit PDFium (pdfium.dll aus demselben Ordner) und gibt ein
//! Bitmap zurück. Registrierung: siehe installer/SpeedyPDF.iss.

#![allow(non_snake_case)]

use pdfium_render::prelude::*;
use std::ffi::c_void;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};
use windows::Win32::Foundation::{CLASS_E_CLASSNOTAVAILABLE, CLASS_E_NOAGGREGATION, E_FAIL, E_POINTER, HINSTANCE, HMODULE, S_FALSE};
use windows::Win32::Graphics::Gdi::{CreateDIBSection, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HBITMAP};
use windows::Win32::System::Com::{IClassFactory, IClassFactory_Impl, IStream};
use windows::Win32::System::LibraryLoader::GetModuleFileNameW;
use windows::Win32::UI::Shell::PropertiesSystem::{IInitializeWithStream, IInitializeWithStream_Impl};
use windows::Win32::UI::Shell::{IThumbnailProvider, IThumbnailProvider_Impl, WTSAT_RGB, WTS_ALPHATYPE};
use windows_core::{implement, Interface, Ref, BOOL, GUID, HRESULT, IUnknown};

/// CLSID des Vorschau-Anbieters (muss mit dem Installer übereinstimmen).
pub const CLSID_SPEEDYPDF_THUMBS: GUID = GUID::from_u128(0x5b3f1e2a_8c4d_4f6a_9b21_7d0c6e4a9f13);

/// Größte Datei, die für ein Vorschaubild gelesen wird (größere bekommen das Standardsymbol).
const MAX_BYTES: usize = 256 * 1024 * 1024;

static MODULE: AtomicUsize = AtomicUsize::new(0);

#[no_mangle]
extern "system" fn DllMain(hinst: HINSTANCE, reason: u32, _reserved: *mut c_void) -> BOOL {
    const DLL_PROCESS_ATTACH: u32 = 1;
    if reason == DLL_PROCESS_ATTACH {
        MODULE.store(hinst.0 as usize, Ordering::Relaxed);
    }
    BOOL(1)
}

/// PDFium aus dem Ordner dieser DLL laden (einmal pro Prozess).
fn pdfium() -> Option<&'static Pdfium> {
    static P: OnceLock<Option<&'static Pdfium>> = OnceLock::new();
    *P.get_or_init(|| {
        let mut buf = [0u16; 1024];
        let n = unsafe { GetModuleFileNameW(Some(HMODULE(MODULE.load(Ordering::Relaxed) as *mut c_void)), &mut buf) } as usize;
        let dir = PathBuf::from(String::from_utf16_lossy(&buf[..n])).parent()?.to_path_buf();
        let bindings = Pdfium::bind_to_library(Pdfium::pdfium_platform_library_name_at_path(&dir)).ok()?;
        Some(Box::leak(Box::new(Pdfium::new(bindings))))
    })
}

/// Seite 1 so rendern, dass die längere Seite `cx` Pixel hat. Ergebnis: BGRA, Breite, Höhe.
fn render_first_page(bytes: &[u8], cx: u32) -> Option<(Vec<u8>, i32, i32)> {
    let pdfium = pdfium()?;
    let doc = pdfium.load_pdf_from_byte_slice(bytes, None).ok()?;
    let page = doc.pages().get(0).ok()?;
    let (w, h) = (page.width().value.max(1.0), page.height().value.max(1.0));
    let s = cx as f32 / w.max(h);
    let (tw, th) = (((w * s).round() as i32).max(1), ((h * s).round() as i32).max(1));
    let cfg = PdfRenderConfig::new().set_target_size(tw, th).render_form_data(true).render_annotations(true);
    let bmp = page.render_with_config(&cfg).ok()?;
    let (bw, bh) = (bmp.width(), bmp.height());
    // Pixel als RGBA holen (unabhängig vom internen Format) und für das DIB in BGRA tauschen
    let mut bgra = bmp.as_rgba_bytes();
    for px in bgra.chunks_exact_mut(4) {
        px.swap(0, 2);
        px[3] = 255;
    }
    Some((bgra, bw, bh))
}

fn create_bitmap(bgra: &[u8], w: i32, h: i32) -> Option<HBITMAP> {
    let bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h, // von oben nach unten
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut bits: *mut c_void = std::ptr::null_mut();
    let hbmp = unsafe { CreateDIBSection(None, &bmi, DIB_RGB_COLORS, &mut bits, None, 0) }.ok()?;
    if bits.is_null() {
        return None;
    }
    unsafe { std::ptr::copy_nonoverlapping(bgra.as_ptr(), bits as *mut u8, bgra.len()) };
    Some(hbmp)
}

// ---------------------------------------------------------------------------
// COM-Objekte

#[implement(IInitializeWithStream, IThumbnailProvider)]
struct ThumbnailProvider {
    data: Mutex<Vec<u8>>,
}

impl IInitializeWithStream_Impl for ThumbnailProvider_Impl {
    fn Initialize(&self, pstream: Ref<IStream>, _grfmode: u32) -> windows_core::Result<()> {
        let stream = pstream.ok()?;
        let mut data = self.data.lock().map_err(|_| windows_core::Error::from(E_FAIL))?;
        data.clear();
        let mut buf = vec![0u8; 256 * 1024];
        loop {
            let mut read = 0u32;
            let hr = unsafe { stream.Read(buf.as_mut_ptr() as *mut c_void, buf.len() as u32, Some(&mut read)) };
            if hr.is_err() || read == 0 {
                break;
            }
            data.extend_from_slice(&buf[..read as usize]);
            if data.len() > MAX_BYTES {
                return Err(E_FAIL.into());
            }
        }
        if data.is_empty() {
            return Err(E_FAIL.into());
        }
        Ok(())
    }
}

impl IThumbnailProvider_Impl for ThumbnailProvider_Impl {
    fn GetThumbnail(&self, cx: u32, phbmp: *mut HBITMAP, pdwalpha: *mut WTS_ALPHATYPE) -> windows_core::Result<()> {
        if phbmp.is_null() || pdwalpha.is_null() {
            return Err(E_POINTER.into());
        }
        let data = self.data.lock().map_err(|_| windows_core::Error::from(E_FAIL))?;
        // Ein Fehler in PDFium darf Explorer nicht mitreißen
        let result = std::panic::catch_unwind(|| render_first_page(&data, cx.clamp(16, 2048)));
        let (bgra, w, h) = match result {
            Ok(Some(r)) => r,
            _ => return Err(E_FAIL.into()),
        };
        let hbmp = create_bitmap(&bgra, w, h).ok_or_else(|| windows_core::Error::from(E_FAIL))?;
        unsafe {
            *phbmp = hbmp;
            *pdwalpha = WTSAT_RGB;
        }
        Ok(())
    }
}

#[implement(IClassFactory)]
struct ClassFactory;

impl IClassFactory_Impl for ClassFactory_Impl {
    fn CreateInstance(&self, punkouter: Ref<IUnknown>, riid: *const GUID, ppvobject: *mut *mut c_void) -> windows_core::Result<()> {
        if !punkouter.is_null() {
            return Err(CLASS_E_NOAGGREGATION.into());
        }
        let obj: IUnknown = ThumbnailProvider { data: Mutex::new(Vec::new()) }.into();
        unsafe { obj.query(riid, ppvobject).ok() }
    }

    fn LockServer(&self, _flock: BOOL) -> windows_core::Result<()> {
        Ok(())
    }
}

#[no_mangle]
unsafe extern "system" fn DllGetClassObject(rclsid: *const GUID, riid: *const GUID, ppv: *mut *mut c_void) -> HRESULT {
    if rclsid.is_null() || riid.is_null() || ppv.is_null() {
        return E_POINTER;
    }
    *ppv = std::ptr::null_mut();
    if *rclsid != CLSID_SPEEDYPDF_THUMBS {
        return CLASS_E_CLASSNOTAVAILABLE;
    }
    let factory: IClassFactory = ClassFactory.into();
    factory.query(riid, ppv)
}

#[no_mangle]
extern "system" fn DllCanUnloadNow() -> HRESULT {
    // PDFium bleibt geladen, solange der Hilfsprozess lebt
    S_FALSE
}
