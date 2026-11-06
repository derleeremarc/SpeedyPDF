//! Testprogramm: Vorschaubild erzeugen – direkt über die DLL oder über die Windows-Shell.
//!   cargo run --example probe -- direct <pdf> <out.bmp>
//!   cargo run --example probe -- shell  <pdf> <out.bmp>
use std::ffi::c_void;
use windows::core::{Interface, GUID, HSTRING, PCSTR};
use windows::Win32::Foundation::SIZE;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows::Win32::UI::Shell::PropertiesSystem::IInitializeWithStream;
use windows::Win32::UI::Shell::*;

const CLSID: GUID = GUID::from_u128(0x5b3f1e2a_8c4d_4f6a_9b21_7d0c6e4a9f13);

fn save_bmp(hbmp: HBITMAP, out: &str) {
    unsafe {
        let mut bm = BITMAP::default();
        GetObjectW(hbmp.into(), std::mem::size_of::<BITMAP>() as i32, Some(&mut bm as *mut _ as *mut c_void));
        let (w, h) = (bm.bmWidth, bm.bmHeight);
        let mut bi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER { biSize: 40, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() },
            ..Default::default()
        };
        let mut px = vec![0u8; (w * h * 4) as usize];
        let dc = GetDC(None);
        GetDIBits(dc, hbmp, 0, h as u32, Some(px.as_mut_ptr() as *mut c_void), &mut bi, DIB_RGB_COLORS);
        ReleaseDC(None, dc);
        // einfache BMP-Datei schreiben
        let mut f = Vec::new();
        let size = 54 + px.len() as u32;
        f.extend_from_slice(b"BM");
        f.extend_from_slice(&size.to_le_bytes());
        f.extend_from_slice(&[0; 4]);
        f.extend_from_slice(&54u32.to_le_bytes());
        f.extend_from_slice(&40u32.to_le_bytes());
        f.extend_from_slice(&w.to_le_bytes());
        f.extend_from_slice(&(-h).to_le_bytes());
        f.extend_from_slice(&1u16.to_le_bytes());
        f.extend_from_slice(&32u16.to_le_bytes());
        f.extend_from_slice(&[0; 24]);
        f.extend_from_slice(&px);
        std::fs::write(out, f).unwrap();
        println!("{w}x{h} -> {out}");
    }
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (mode, pdf, out) = (&a[1], &a[2], &a[3]);
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().unwrap();
        if mode == "direct" {
            let dll = LoadLibraryW(&HSTRING::from(concat!(env!("CARGO_MANIFEST_DIR"), "/target/release/speedypdf_thumbs.dll"))).unwrap();
            let f = GetProcAddress(dll, PCSTR(b"DllGetClassObject\0".as_ptr())).unwrap();
            let get: unsafe extern "system" fn(*const GUID, *const GUID, *mut *mut c_void) -> windows::core::HRESULT = std::mem::transmute(f);
            let mut p = std::ptr::null_mut();
            get(&CLSID, &IClassFactory::IID, &mut p).ok().unwrap();
            let factory = IClassFactory::from_raw(p);
            let init: IInitializeWithStream = factory.CreateInstance(None).unwrap();
            let stream = SHCreateStreamOnFileEx(&HSTRING::from(pdf.as_str()), STGM_READ.0, 0, false, None).unwrap();
            init.Initialize(&stream, STGM_READ.0).unwrap();
            let tp: IThumbnailProvider = init.cast().unwrap();
            let mut hbmp = HBITMAP::default();
            let mut alpha = WTS_ALPHATYPE::default();
            tp.GetThumbnail(256, &mut hbmp, &mut alpha).unwrap();
            save_bmp(hbmp, out);
        } else {
            let item: IShellItemImageFactory = SHCreateItemFromParsingName(&HSTRING::from(pdf.as_str()), None).unwrap();
            match item.GetImage(SIZE { cx: 256, cy: 256 }, SIIGBF_THUMBNAILONLY) {
                Ok(hbmp) => save_bmp(hbmp, out),
                Err(e) => println!("kein Vorschaubild: {e}"),
            }
        }
    }
}
