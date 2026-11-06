//! Seiten als Bilder exportieren (läuft im Hintergrund).

use crate::platform::{ExportSink, ImageOut};
use crate::{i18n::t, pdf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Png,
    Jpg,
}

impl Format {
    pub fn ext(self) -> &'static str {
        match self {
            Format::Png => "png",
            Format::Jpg => "jpg",
        }
    }
    pub fn mime(self) -> &'static str {
        match self {
            Format::Png => "image/png",
            Format::Jpg => "image/jpeg",
        }
    }
}

pub struct Job {
    pub total: usize,
    pub done: Arc<AtomicUsize>,
    pub finished: Arc<AtomicBool>,
    pub result: Arc<Mutex<Option<Result<String, String>>>>,
}

pub fn encode(img: image::RgbaImage, fmt: Format) -> Result<Vec<u8>, String> {
    let mut out = std::io::Cursor::new(Vec::new());
    match fmt {
        Format::Png => img.write_to(&mut out, image::ImageFormat::Png).map_err(|e| e.to_string())?,
        Format::Jpg => {
            let rgb = image::DynamicImage::ImageRgba8(img).to_rgb8();
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 92).encode_image(&rgb).map_err(|e| e.to_string())?
        }
    }
    Ok(out.into_inner())
}

pub fn start(bytes: Vec<u8>, password: Option<String>, pages: Vec<usize>, dpi: f32, fmt: Format, sink: ExportSink, base: String) -> Job {
    let job = Job {
        total: pages.len(),
        done: Arc::new(AtomicUsize::new(0)),
        finished: Arc::new(AtomicBool::new(false)),
        result: Arc::new(Mutex::new(None)),
    };
    let (done, finished, result) = (job.done.clone(), job.finished.clone(), job.result.clone());
    std::thread::spawn(move || {
        let r = (|| -> Result<String, String> {
            let doc = pdf::load(&bytes, password.as_deref()).map_err(|_| t("Dokument konnte nicht geladen werden", "Could not load document").to_string())?;
            let width = pages.iter().map(|p| p + 1).max().unwrap_or(1).to_string().len().max(2);
            for &p in &pages {
                let img = pdf::render_page_dpi(&doc, p, dpi).ok_or(t("Seite konnte nicht gerendert werden", "Could not render page"))?;
                let name = format!("{base}_{}_{:0width$}.{}", t("Seite", "Page"), p + 1, fmt.ext(), width = width);
                sink.store(ImageOut { name, mime: fmt.mime(), bytes: encode(img, fmt)? })?;
                done.fetch_add(1, Ordering::Relaxed);
            }
            Ok(sink.describe())
        })();
        *result.lock().unwrap() = Some(r);
        finished.store(true, Ordering::Release);
    });
    job
}
