//! PDFium-Anbindung: Laden, Rendern, Koordinaten, Text und Ausgabe.

use egui::{pos2, Color32, ColorImage, Pos2, Rect, Vec2};
use pdfium_render::prelude::*;
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

static PDFIUM: OnceLock<&'static Pdfium> = OnceLock::new();

/// Lädt PDFium: pdfium.dll neben der EXE (Windows), libpdfium.dylib in
/// SpeedyPDF.app/Contents/Frameworks (macOS), sonst aus vendor/ für die Entwicklung.
pub fn init() -> Result<(), String> {
    #[cfg(target_os = "android")]
    {
        if PDFIUM.get().is_some() {
            return Ok(());
        }
        let b = Pdfium::bind_to_library("libpdfium.so").map_err(|e| format!("{e:?}"))?;
        let p: &'static Pdfium = Box::leak(Box::new(Pdfium::new(b)));
        let _ = PDFIUM.set(p);
        return Ok(());
    }
    // iOS: PDFium liegt als Framework im App-Bundle (SpeedyPDF.app/Frameworks/pdfium.framework/pdfium)
    #[cfg(target_os = "ios")]
    {
        if PDFIUM.get().is_some() {
            return Ok(());
        }
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let lib = exe.parent().unwrap_or(std::path::Path::new(".")).join("Frameworks/pdfium.framework/pdfium");
        let b = Pdfium::bind_to_library(&lib).map_err(|e| format!("{}: {e:?}", lib.display()))?;
        let p: &'static Pdfium = Box::leak(Box::new(Pdfium::new(b)));
        let _ = PDFIUM.set(p);
        return Ok(());
    }
    #[allow(unreachable_code)]
    static INIT: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _guard = INIT.lock().unwrap_or_else(|e| e.into_inner());
    if PDFIUM.get().is_some() {
        return Ok(());
    }
    let mut dirs: Vec<PathBuf> = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(d) = exe.parent() {
            dirs.push(d.to_path_buf());
            #[cfg(target_os = "macos")]
            dirs.push(d.join("../Frameworks"));
        }
    }
    #[cfg(target_os = "macos")]
    dirs.push(PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/vendor/pdfium-mac")));
    #[cfg(target_os = "linux")]
    dirs.push(PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/vendor/pdfium-linux")));
    dirs.push(PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/vendor/pdfium")));
    dirs.push(PathBuf::from("."));
    let mut last = String::from("PDFium nicht gefunden");
    for d in dirs {
        match Pdfium::bind_to_library(Pdfium::pdfium_platform_library_name_at_path(&d)) {
            Ok(b) => {
                let p: &'static Pdfium = Box::leak(Box::new(Pdfium::new(b)));
                let _ = PDFIUM.set(p);
                return Ok(());
            }
            Err(e) => last = format!("{e:?}"),
        }
    }
    Err(last)
}

pub fn pdfium() -> &'static Pdfium {
    PDFIUM.get().expect("PDFium nicht initialisiert")
}

pub type Doc = PdfDocument<'static>;

pub enum LoadError {
    NeedsPassword,
    Other(String),
}

pub fn load(bytes: &[u8], password: Option<&str>) -> Result<Doc, LoadError> {
    pdfium().load_pdf_from_byte_vec(bytes.to_vec(), password).map_err(|e| {
        let s = format!("{e:?}");
        if s.contains("Password") {
            LoadError::NeedsPassword
        } else {
            LoadError::Other(s)
        }
    })
}

// ---------------------------------------------------------------------------
// Koordinaten

/// Affine Abbildung: x' = a·x + c·y + e, y' = b·x + d·y + f
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Affine {
    pub a: f32,
    pub b: f32,
    pub c: f32,
    pub d: f32,
    pub e: f32,
    pub f: f32,
}

impl Affine {
    pub fn apply(&self, p: Pos2) -> Pos2 {
        pos2(self.a * p.x + self.c * p.y + self.e, self.b * p.x + self.d * p.y + self.f)
    }
    pub fn inverse(&self) -> Affine {
        let det = self.a * self.d - self.b * self.c;
        let (a, b, c, d) = (self.d / det, -self.b / det, -self.c / det, self.a / det);
        Affine { a, b, c, d, e: -(a * self.e + c * self.f), f: -(b * self.e + d * self.f) }
    }
    /// Lineare Skalierung (für Strichbreiten).
    pub fn scale(&self) -> f32 {
        (self.a * self.d - self.b * self.c).abs().sqrt()
    }
}

/// Größe und Koordinatenabbildung einer Seite.
#[derive(Clone, Copy, Debug)]
pub struct PageInfo {
    /// Anzeigegröße in Punkt (inkl. Seitendrehung)
    pub size: Vec2,
    /// PDF-Benutzerraum → Anzeige
    pub to_disp: Affine,
    /// Anzeige → PDF-Benutzerraum
    pub to_pdf: Affine,
}

pub fn page_info(page: &PdfPage) -> PageInfo {
    let w = page.width().value;
    let h = page.height().value;
    const S: f32 = 16.0;
    let cfg = PdfRenderConfig::new().set_fixed_size((w * S).round() as i32, (h * S).round() as i32);
    let p = |x: f32, y: f32| {
        page.points_to_pixels(PdfPoints::new(x), PdfPoints::new(y), &cfg)
            .map(|(px, py)| (px as f32 / S, py as f32 / S))
    };
    let to_disp = match (p(0.0, 0.0), p(1000.0, 0.0), p(0.0, 1000.0)) {
        (Ok(o), Ok(x), Ok(y)) => Affine {
            a: (x.0 - o.0) / 1000.0,
            b: (x.1 - o.1) / 1000.0,
            c: (y.0 - o.0) / 1000.0,
            d: (y.1 - o.1) / 1000.0,
            e: o.0,
            f: o.1,
        },
        _ => Affine { a: 1.0, b: 0.0, c: 0.0, d: -1.0, e: 0.0, f: h },
    };
    PageInfo { size: Vec2::new(w, h), to_disp, to_pdf: to_disp.inverse() }
}

fn disp_rect(info: &PageInfo, r: PdfRect) -> Rect {
    let (l, b, rr, t) = (r.left().value, r.bottom().value, r.right().value, r.top().value);
    let pts = [pos2(l, b), pos2(rr, b), pos2(l, t), pos2(rr, t)].map(|p| info.to_disp.apply(p));
    Rect::from_points(&pts)
}

// ---------------------------------------------------------------------------
// Text

#[derive(Clone, Debug)]
pub struct PageChar {
    pub text: String,
    /// Anzeige-Rechteck; `Rect::NOTHING` bei generierten Zeichen ohne Box
    pub rect: Rect,
}

pub fn page_chars(doc: &Doc, idx: usize, info: &PageInfo) -> Vec<PageChar> {
    let mut out = Vec::new();
    let Ok(page) = doc.pages().get(idx as PdfPageIndex) else { return out };
    let Ok(text) = page.text() else { return out };
    for ch in text.chars().iter() {
        let s = ch.unicode_string().unwrap_or_default();
        let rect = match ch.loose_bounds() {
            Ok(r) if r.width().value > 0.0 || r.height().value > 0.0 => disp_rect(info, r),
            _ => Rect::NOTHING,
        };
        out.push(PageChar { text: s, rect });
    }
    out
}

// ---------------------------------------------------------------------------
// Text direkt bearbeiten (einzelne Zeilen ersetzen)

/// Eine Zeile vorhandenen Texts: benachbarte Textobjekte mit gleicher Grundlinie.
#[derive(Clone, Debug)]
pub struct TextLine {
    /// Indizes der Textobjekte auf der Seite, von links nach rechts
    pub objs: Vec<usize>,
    /// Anzeige-Rechteck
    pub rect: Rect,
    pub text: String,
    /// Schriftgröße in Anzeige-Punkt
    pub size: f32,
    pub color: Color32,
    pub bold: bool,
}

/// Schriftstil eines Textobjekts, abgebildet auf die PDF-Standardschriften.
#[derive(Clone, Copy, Debug, PartialEq)]
struct FontStyle {
    serif: bool,
    mono: bool,
    bold: bool,
    italic: bool,
}

impl FontStyle {
    fn of(font: &PdfFont) -> FontStyle {
        let name = font.name().to_lowercase();
        let has = |keys: &[&str]| keys.iter().any(|k| name.contains(k));
        let bold = has(&["bold", "black", "heavy", "semibold", "demi"])
            || font.weight().ok().is_some_and(|w| {
                matches!(w, PdfFontWeight::Weight600 | PdfFontWeight::Weight700Bold | PdfFontWeight::Weight800 | PdfFontWeight::Weight900)
            });
        let italic = has(&["italic", "oblique"]) || font.is_italic();
        let mono = has(&["courier", "mono", "consol"]) || font.is_fixed_pitch();
        let sans = has(&["sans", "arial", "helvetica", "verdana", "calibri", "segoe", "roboto", "liberation s"]);
        let serif = !mono && !sans && (has(&["times", "serif", "georgia", "garamond", "cambria", "book", "minion", "palatino"]) || font.is_serif());
        FontStyle { serif, mono, bold, italic }
    }

    fn token(self, fonts: &mut PdfFonts) -> PdfFontToken {
        match (self.mono, self.serif, self.bold, self.italic) {
            (true, _, false, false) => fonts.courier(),
            (true, _, true, false) => fonts.courier_bold(),
            (true, _, false, true) => fonts.courier_oblique(),
            (true, _, true, true) => fonts.courier_bold_oblique(),
            (false, true, false, false) => fonts.times_roman(),
            (false, true, true, false) => fonts.times_bold(),
            (false, true, false, true) => fonts.times_italic(),
            (false, true, true, true) => fonts.times_bold_italic(),
            (false, false, false, false) => fonts.helvetica(),
            (false, false, true, false) => fonts.helvetica_bold(),
            (false, false, false, true) => fonts.helvetica_oblique(),
            (false, false, true, true) => fonts.helvetica_bold_oblique(),
        }
    }
}

/// Lässt sich der Text mit den Standardschriften (WinAnsi-Kodierung) darstellen?
fn win_ansi(s: &str) -> bool {
    const EXTRA: &str = "€‚ƒ„…†‡ˆ‰Š‹ŒŽ‘’“”•–—˜™š›œžŸ";
    s.chars().all(|c| (c as u32) < 0x80 || (0xA0..=0xFF).contains(&(c as u32)) || EXTRA.contains(c))
}

/// Alle bearbeitbaren Textzeilen einer Seite.
pub fn text_lines(doc: &Doc, idx: usize, info: &PageInfo) -> Vec<TextLine> {
    let Ok(page) = doc.pages().get(idx as PdfPageIndex) else { return Vec::new() };
    let Ok(tp) = page.text() else { return Vec::new() };
    struct Piece {
        i: usize,
        r: Rect,
        text: String,
        size: f32,
        color: Color32,
        bold: bool,
    }
    let mut pieces = Vec::new();
    for (i, obj) in page.objects().iter().enumerate() {
        let Some(t) = obj.as_text_object() else { continue };
        let text = tp.for_object(t).replace('\u{a0}', " ");
        if text.trim().is_empty() {
            continue;
        }
        let Ok(q) = obj.bounds() else { continue };
        let r = disp_rect(info, q.to_rect());
        if r.width() <= 0.0 || r.height() <= 0.0 {
            continue;
        }
        let mut size = t.scaled_font_size().value * info.to_disp.scale();
        if !(size > r.height() * 0.6 && size < r.height() * 3.0) {
            size = r.height();
        }
        let color = obj.fill_color().map(|c| Color32::from_rgb(c.red(), c.green(), c.blue())).unwrap_or(Color32::BLACK);
        let bold = FontStyle::of(&t.font()).bold;
        pieces.push(Piece { i, r, text, size, color, bold });
    }
    pieces.sort_by(|a, b| a.r.min.x.total_cmp(&b.r.min.x));
    let mut lines: Vec<TextLine> = Vec::new();
    for p in pieces {
        let cy = p.r.center().y;
        let found = lines.iter_mut().rev().find(|l| {
            let s = l.size.min(p.size);
            let gap = p.r.min.x - l.rect.max.x;
            (l.rect.center().y - cy).abs() < s * 0.35 && gap < s * 1.1 && gap > -s * 0.6
        });
        match found {
            Some(l) => {
                let gap = p.r.min.x - l.rect.max.x;
                if gap > l.size * 0.15 && !l.text.ends_with(' ') && !p.text.starts_with(' ') {
                    l.text.push(' ');
                }
                l.text.push_str(&p.text);
                l.rect = l.rect.union(p.r);
                l.objs.push(p.i);
            }
            None => lines.push(TextLine { objs: vec![p.i], rect: p.r, text: p.text, size: p.size, color: p.color, bold: p.bold }),
        }
    }
    for l in &mut lines {
        l.text = l.text.trim().to_string();
    }
    lines
}

/// Bild-Objekt der PDF an einer Anzeige-Position (oberstes zuerst).
pub fn image_at(doc: &Doc, idx: usize, info: &PageInfo, p: Pos2) -> Option<image::RgbaImage> {
    let page = doc.pages().get(idx as PdfPageIndex).ok()?;
    let q = info.to_pdf.apply(p);
    let (x, y) = (PdfPoints::new(q.x), PdfPoints::new(q.y));
    let objs: Vec<_> = page.objects().iter().collect();
    for obj in objs.iter().rev() {
        if let Some(img) = obj.as_image_object() {
            if let Ok(b) = obj.bounds() {
                if b.to_rect().contains(x, y) {
                    let di = img.get_processed_image(doc).or_else(|_| img.get_raw_image()).ok()?;
                    return Some(di.to_rgba8());
                }
            }
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Rendern

pub fn render_page(doc: &Doc, idx: usize, width_px: i32, annotations: bool) -> Option<ColorImage> {
    let page = doc.pages().get(idx as PdfPageIndex).ok()?;
    let cfg = PdfRenderConfig::new()
        .set_target_width(width_px.max(1))
        .render_form_data(annotations)
        .render_annotations(annotations)
        .set_text_smoothing(true)
        .set_image_smoothing(true)
        .set_path_smoothing(true);
    let bmp = page.render_with_config(&cfg).ok()?;
    let (w, h) = (bmp.width() as usize, bmp.height() as usize);
    let rgba = bmp.as_rgba_bytes();
    Some(ColorImage::from_rgba_unmultiplied([w, h], &rgba))
}

/// Seite als `image::RgbaImage` in gegebener DPI rendern.
pub fn render_page_dpi(doc: &Doc, idx: usize, dpi: f32) -> Option<image::RgbaImage> {
    let page = doc.pages().get(idx as PdfPageIndex).ok()?;
    let w = (page.width().value / 72.0 * dpi).round().max(1.0) as i32;
    let cfg = PdfRenderConfig::new()
        .set_target_width(w)
        .render_form_data(true)
        .render_annotations(true)
        .use_print_quality(true);
    let bmp = page.render_with_config(&cfg).ok()?;
    image::RgbaImage::from_raw(bmp.width() as u32, bmp.height() as u32, bmp.as_rgba_bytes())
}

// ---------------------------------------------------------------------------
// Ausgabe: Elemente fest in eine PDF schreiben

/// Fertig berechnete Ausgabe-Elemente (Text bereits in Zeilen umgebrochen).
pub enum Out {
    Poly { page: usize, pts: Vec<Pos2>, fill: Color32, multiply: bool },
    Ink { page: usize, pts: Vec<Pos2>, color: Color32, width: f32 },
    TextLine { page: usize, text: String, baseline: Pos2, size: f32, color: Color32, bold: bool },
    Image { page: usize, rect: Rect, img: Arc<crate::items::ImageData> },
}

impl Out {
    fn page(&self) -> usize {
        match self {
            Out::Poly { page, .. } | Out::Ink { page, .. } | Out::TextLine { page, .. } | Out::Image { page, .. } => *page,
        }
    }
}

/// Schrift für eingefügten Text. Windows/macOS: Arial; Android/Linux: Liberation Sans
/// (metrisch identisch zu Arial, SIL OFL, im Programm mitgeliefert).
#[cfg(not(any(windows, target_os = "macos")))]
pub fn font_bytes(bold: bool) -> Option<&'static [u8]> {
    Some(if bold {
        include_bytes!("../assets/fonts/LiberationSans-Bold.ttf")
    } else {
        include_bytes!("../assets/fonts/LiberationSans-Regular.ttf")
    })
}

#[cfg(target_os = "macos")]
pub fn font_bytes(bold: bool) -> Option<&'static [u8]> {
    static REG: OnceLock<Vec<u8>> = OnceLock::new();
    static BOLD: OnceLock<Vec<u8>> = OnceLock::new();
    let (cell, file, fallback): (_, _, &'static [u8]) = if bold {
        (&BOLD, "Arial Bold.ttf", include_bytes!("../assets/fonts/LiberationSans-Bold.ttf"))
    } else {
        (&REG, "Arial.ttf", include_bytes!("../assets/fonts/LiberationSans-Regular.ttf"))
    };
    Some(cell.get_or_init(|| std::fs::read(PathBuf::from("/System/Library/Fonts/Supplemental").join(file)).unwrap_or_else(|_| fallback.to_vec())))
}

#[cfg(windows)]
pub fn font_bytes(bold: bool) -> Option<&'static [u8]> {
    static REG: OnceLock<Option<Vec<u8>>> = OnceLock::new();
    static BOLD: OnceLock<Option<Vec<u8>>> = OnceLock::new();
    let windir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
    let (cell, file) = if bold { (&BOLD, "arialbd.ttf") } else { (&REG, "arial.ttf") };
    cell.get_or_init(|| std::fs::read(PathBuf::from(&windir).join("Fonts").join(file)).ok())
        .as_deref()
}

fn pcolor(c: Color32) -> PdfColor {
    PdfColor::new(c.r(), c.g(), c.b(), c.a())
}

pub fn build_output(bytes: &[u8], password: Option<&str>, outs: &[Out]) -> Result<Vec<u8>, String> {
    let mut doc = load(bytes, password).map_err(|e| match e {
        LoadError::NeedsPassword => crate::i18n::t("Passwort erforderlich", "Password required").to_string(),
        LoadError::Other(s) => s,
    })?;
    if outs.is_empty() {
        return doc.save_to_bytes().map_err(|e| format!("{e:?}"));
    }
    // Nur die tatsächlich verwendeten Schriftvarianten einbetten
    let need_reg = outs.iter().any(|o| matches!(o, Out::TextLine { bold: false, .. }));
    let need_bold = outs.iter().any(|o| matches!(o, Out::TextLine { bold: true, .. }));
    let (mut f_reg, mut f_bold) = (None, None);
    if need_reg {
        f_reg = font_bytes(false).and_then(|b| doc.fonts_mut().load_true_type_from_bytes(b, true).ok());
        if f_reg.is_none() {
            f_reg = Some(doc.fonts_mut().helvetica());
        }
    }
    if need_bold {
        f_bold = font_bytes(true).and_then(|b| doc.fonts_mut().load_true_type_from_bytes(b, true).ok());
        if f_bold.is_none() {
            f_bold = Some(doc.fonts_mut().helvetica_bold());
        }
    }
    let n = doc.pages().len() as usize;
    for pi in 0..n {
        let mine: Vec<&Out> = outs.iter().filter(|o| o.page() == pi).collect();
        if mine.is_empty() {
            continue;
        }
        let mut page = doc.pages().get(pi as PdfPageIndex).map_err(|e| format!("{e:?}"))?;
        let info = page_info(&page);
        let m = info.to_pdf;
        for o in mine {
            let r: Result<(), PdfiumError> = (|| {
                match o {
                    Out::Poly { pts, fill, multiply, .. } => {
                        if pts.len() < 3 {
                            return Ok(());
                        }
                        let p0 = m.apply(pts[0]);
                        let mut path = PdfPagePathObject::new(
                            &doc,
                            PdfPoints::new(p0.x),
                            PdfPoints::new(p0.y),
                            None,
                            None,
                            Some(pcolor(*fill)),
                        )?;
                        for p in &pts[1..] {
                            let q = m.apply(*p);
                            path.line_to(PdfPoints::new(q.x), PdfPoints::new(q.y))?;
                        }
                        path.close_path()?;
                        if *multiply {
                            path.set_blend_mode(PdfPageObjectBlendMode::Multiply)?;
                        }
                        page.objects_mut().add_path_object(path)?;
                    }
                    Out::Ink { pts, color, width, .. } => {
                        if pts.is_empty() {
                            return Ok(());
                        }
                        let p0 = m.apply(pts[0]);
                        let mut path = PdfPagePathObject::new(
                            &doc,
                            PdfPoints::new(p0.x),
                            PdfPoints::new(p0.y),
                            Some(pcolor(*color)),
                            Some(PdfPoints::new(*width * m.scale())),
                            None,
                        )?;
                        if pts.len() == 1 {
                            path.line_to(PdfPoints::new(p0.x + 0.01), PdfPoints::new(p0.y))?;
                        }
                        for p in &pts[1..] {
                            let q = m.apply(*p);
                            path.line_to(PdfPoints::new(q.x), PdfPoints::new(q.y))?;
                        }
                        path.set_line_cap(PdfPageObjectLineCap::Round)?;
                        path.set_line_join(PdfPageObjectLineJoin::Round)?;
                        page.objects_mut().add_path_object(path)?;
                    }
                    Out::TextLine { text, baseline, size, color, bold, .. } => {
                        if text.trim().is_empty() {
                            return Ok(());
                        }
                        let font = if *bold { f_bold.unwrap() } else { f_reg.unwrap() };
                        let mut obj = PdfPageTextObject::new(&doc, text, font, PdfPoints::new(*size))?;
                        obj.set_fill_color(pcolor(*color))?;
                        let mut obj = page.objects_mut().add_text_object(obj)?;
                        let o = m.apply(*baseline);
                        obj.transform(m.a, m.b, -m.c, -m.d, o.x, o.y)?;
                    }
                    Out::Image { rect, img, .. } => {
                        let dynimg = image::DynamicImage::ImageRgba8(img.rgba.clone());
                        let obj = PdfPageImageObject::new(&doc, &dynimg)?;
                        let mut obj = page.objects_mut().add_image_object(obj)?;
                        let (w, h) = (rect.width(), rect.height());
                        let o = m.apply(pos2(rect.min.x, rect.max.y));
                        obj.transform(m.a * w, m.b * w, -m.c * h, -m.d * h, o.x, o.y)?;
                    }
                }
                Ok(())
            })();
            r.map_err(|e| format!("{}: {e:?}", crate::i18n::t("Element konnte nicht geschrieben werden", "Could not write element")))?;
        }
    }
    doc.save_to_bytes().map_err(|e| format!("{e:?}"))
}

/// Mehrere PDF-Dateien zu einer neuen PDF zusammenfügen.
/// `files`: (Anzeigename, Inhalt) in gewünschter Reihenfolge.
pub fn merge(files: &[(String, Vec<u8>)]) -> Result<Vec<u8>, String> {
    let mut out = pdfium().create_new_pdf().map_err(|e| format!("{e:?}"))?;
    for (name, bytes) in files {
        let src = load(bytes, None).map_err(|e| match e {
            LoadError::NeedsPassword => format!(
                "{name}: {}",
                crate::i18n::t("passwortgeschützt – bitte zuerst einzeln öffnen und ohne Passwort speichern.", "password protected – open it on its own first and save it without a password.")
            ),
            LoadError::Other(s) => format!("{name}: {s}"),
        })?;
        out.pages_mut().append(&src).map_err(|e| format!("{name}: {e:?}"))?;
    }
    out.save_to_bytes().map_err(|e| format!("{e:?}"))
}

// ---------------------------------------------------------------------------
// Bilder → PDF

/// Dateiendungen, die als Bild in eine PDF umgewandelt werden können.
pub const IMAGE_EXTS: &[&str] = &["jpg", "jpeg", "png", "bmp", "gif", "webp", "tif", "tiff"];

/// Ist das (nach Name oder Inhalt) ein Bild?
pub fn is_image(name: &str, bytes: &[u8]) -> bool {
    let ext = name.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    IMAGE_EXTS.contains(&ext.as_str()) || (!bytes.starts_with(b"%PDF") && image::guess_format(bytes).is_ok())
}

/// Bilder zu einer PDF zusammenfügen: je Bild eine A4-Seite (hoch oder quer, je nach Bild),
/// das Bild eingepasst und zentriert. JPEGs werden unverändert übernommen (klein, verlustfrei),
/// die EXIF-Drehung von Handyfotos wird berücksichtigt.
pub fn images_to_pdf(images: &[(String, Vec<u8>)]) -> Result<Vec<u8>, String> {
    use image::metadata::Orientation as O;
    use image::ImageDecoder;
    let mut doc = pdfium().create_new_pdf().map_err(|e| format!("{e:?}"))?;
    for (name, bytes) in images {
        let fail = |e: String| format!("{name}: {e}");
        let reader = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().map_err(|e| fail(e.to_string()))?;
        let is_jpeg = reader.format() == Some(image::ImageFormat::Jpeg);
        let mut dec = reader.into_decoder().map_err(|e| fail(e.to_string()))?;
        let orient = dec.orientation().unwrap_or(O::NoTransforms);
        let (sw, sh) = dec.dimensions();
        // (s, t) = Lage im angezeigten Bild aus (u, v) im gespeicherten Bild, je als Einheitsquadrat (v nach oben):
        // s = su·u + sv·v + s0, t = tu·u + tv·v + t0
        let (su, sv, s0, tu, tv, t0, swap) = if is_jpeg {
            match orient {
                O::NoTransforms => (1., 0., 0., 0., 1., 0., false),
                O::FlipHorizontal => (-1., 0., 1., 0., 1., 0., false),
                O::Rotate180 => (-1., 0., 1., 0., -1., 1., false),
                O::FlipVertical => (1., 0., 0., 0., -1., 1., false),
                O::Rotate90 => (0., 1., 0., -1., 0., 1., true),
                O::Rotate270 => (0., -1., 1., 1., 0., 0., true),
                O::Rotate90FlipH => (0., -1., 1., -1., 0., 1., true),
                O::Rotate270FlipH => (0., 1., 0., 1., 0., 0., true),
            }
        } else {
            (1., 0., 0., 0., 1., 0., false)
        };
        let (obj, w, h) = if is_jpeg {
            let obj = PdfPageImageObject::new_from_jpeg_reader(&doc, std::io::Cursor::new(bytes.clone())).map_err(|e| fail(format!("{e:?}")))?;
            let (w, h) = if swap { (sh, sw) } else { (sw, sh) };
            (obj, w as f32, h as f32)
        } else {
            let mut img = image::DynamicImage::from_decoder(dec).map_err(|e| fail(e.to_string()))?;
            img.apply_orientation(orient);
            let (w, h) = (img.width() as f32, img.height() as f32);
            let obj = PdfPageImageObject::new(&doc, &img).map_err(|e| fail(format!("{e:?}")))?;
            (obj, w, h)
        };
        // A4 in der Ausrichtung des Bildes
        let (pw, ph) = if w > h { (841.89, 595.28) } else { (595.28, 841.89) };
        let k = (pw / w).min(ph / h);
        let (dw, dh) = (w * k, h * k);
        let (x0, y0) = ((pw - dw) / 2.0, (ph - dh) / 2.0);
        let idx = doc.pages().len();
        let mut page = doc
            .pages_mut()
            .create_page_at_index(PdfPagePaperSize::Custom(PdfPoints::new(pw), PdfPoints::new(ph)), idx)
            .map_err(|e| fail(format!("{e:?}")))?;
        let mut obj = page.objects_mut().add_image_object(obj).map_err(|e| fail(format!("{e:?}")))?;
        // x = a·u + c·v + e, y = b·u + d·v + f
        obj.transform(dw * su, dh * tu, dw * sv, dh * tv, x0 + dw * s0, y0 + dh * t0).map_err(|e| fail(format!("{e:?}")))?;
    }
    if doc.pages().is_empty() {
        return Err(crate::i18n::t("Keine Bilder ausgewählt.", "No images selected.").into());
    }
    doc.save_to_bytes().map_err(|e| format!("{e:?}"))
}

// ---------------------------------------------------------------------------
// Passwortschutz

/// Ist die PDF verschlüsselt (Öffnungs- oder nur Berechtigungspasswort)?
pub fn is_encrypted(doc: &Doc) -> bool {
    // Revision 5/6 (AES-256) kennt pdfium-render nicht und meldet dafür einen Fehler.
    !matches!(doc.permissions().security_handler_revision(), Ok(PdfSecurityHandlerRevision::Unprotected))
}

/// Entfernt eine vorhandene Verschlüsselung (mit Passwort `old`) und setzt optional
/// ein neues Passwort (`new`, AES-256). Inhalt und Struktur bleiben erhalten.
pub fn change_password(bytes: &[u8], old: Option<&str>, new: Option<&str>) -> Result<Vec<u8>, String> {
    use lopdf::encryption::crypt_filters::{Aes256CryptFilter, CryptFilter};
    use lopdf::{EncryptionState, EncryptionVersion, LoadOptions, Permissions};
    use std::collections::BTreeMap;

    let mut doc = lopdf::Document::load_mem_with_options(bytes, LoadOptions::with_password(old.unwrap_or("")))
        .map_err(|e| format!("{e}"))?;
    if doc.is_encrypted() {
        doc.decrypt(old.unwrap_or("")).map_err(|e| format!("{e}"))?;
    }
    if let Some(pw) = new.filter(|p| !p.is_empty()) {
        let mut key = [0u8; 32];
        getrandom::fill(&mut key).map_err(|e| format!("{e}"))?;
        let filter: Arc<dyn CryptFilter> = Arc::new(Aes256CryptFilter);
        let version = EncryptionVersion::V5 {
            encrypt_metadata: true,
            crypt_filters: BTreeMap::from([(b"StdCF".to_vec(), filter)]),
            file_encryption_key: &key,
            stream_filter: b"StdCF".to_vec(),
            string_filter: b"StdCF".to_vec(),
            owner_password: pw,
            user_password: pw,
            permissions: Permissions::all(),
        };
        let state = EncryptionState::try_from(version).map_err(|e| format!("{e}"))?;
        doc.encrypt(&state).map_err(|e| format!("{e}"))?;
    }
    let mut out = Vec::new();
    doc.save_to(&mut out).map_err(|e| format!("{e}"))?;
    Ok(out)
}

/// PDF ohne Passwort (für Zusammenfügen und Übernehmen in andere Dokumente).
pub fn unlocked(bytes: Vec<u8>, password: Option<&str>) -> Result<Vec<u8>, String> {
    let encrypted = match load(&bytes, password) {
        Ok(d) => is_encrypted(&d),
        Err(_) => true,
    };
    if encrypted {
        change_password(&bytes, password, None)
    } else {
        Ok(bytes)
    }
}

/// Neue PDF aus einzelnen Seiten einer anderen erzeugen.
pub fn extract_pages(bytes: &[u8], password: Option<&str>, pages: &[usize]) -> Result<Vec<u8>, String> {
    let src = load(bytes, password).map_err(|_| crate::i18n::t("Kopie fehlgeschlagen", "Copy failed").to_string())?;
    let mut out = pdfium().create_new_pdf().map_err(|e| format!("{e:?}"))?;
    for (k, &i) in pages.iter().enumerate() {
        out.pages_mut()
            .copy_page_from_document(&src, i as PdfPageIndex, k as PdfPageIndex)
            .map_err(|e| format!("{e:?}"))?;
    }
    out.save_to_bytes().map_err(|e| format!("{e:?}"))
}

// ---------------------------------------------------------------------------
// Dokument

pub struct Document {
    /// Speicherort: Dateipfad (Windows) oder content://-URI (Android)
    pub path: Option<PathBuf>,
    /// Anzeigename der Datei
    pub name: Option<String>,
    pub bytes: Arc<Vec<u8>>,
    pub password: Option<String>,
    /// PDF ist verschlüsselt (Öffnungs- oder Berechtigungspasswort)
    pub encrypted: bool,
    pub doc: Doc,
    pub pages: Vec<PageInfo>,
}

impl Document {
    pub fn open(bytes: Arc<Vec<u8>>, password: Option<String>, path: Option<PathBuf>) -> Result<Self, LoadError> {
        let doc = load(&bytes, password.as_deref())?;
        let name = path.as_ref().and_then(|p| p.file_name()).map(|s| s.to_string_lossy().to_string());
        let encrypted = is_encrypted(&doc);
        let mut d = Document { path, name, bytes, password, encrypted, doc, pages: Vec::new() };
        d.refresh_pages();
        Ok(d)
    }

    pub fn refresh_pages(&mut self) {
        self.pages = self.doc.pages().iter().map(|p| page_info(&p)).collect();
    }

    pub fn page_count(&self) -> usize {
        self.pages.len()
    }

    /// Nach einer Seitenoperation: Bytes neu erzeugen und Dokument neu laden.
    fn commit(&mut self) -> Result<(), String> {
        let bytes = self.doc.save_to_bytes().map_err(|e| format!("{e:?}"))?;
        self.set_bytes(Arc::new(bytes))
    }

    pub fn set_bytes(&mut self, bytes: Arc<Vec<u8>>) -> Result<(), String> {
        let doc = load(&bytes, self.password.as_deref()).map_err(|e| match e {
            LoadError::NeedsPassword => crate::i18n::t("Passwort erforderlich", "Password required").into(),
            LoadError::Other(s) => s,
        })?;
        self.encrypted = is_encrypted(&doc);
        self.doc = doc;
        self.bytes = bytes;
        self.refresh_pages();
        Ok(())
    }

    /// Bytes samt zugehörigem Passwort ersetzen (Rückgängig über eine Passwortänderung hinweg).
    pub fn set_bytes_with_password(&mut self, bytes: Arc<Vec<u8>>, password: Option<String>) -> Result<(), String> {
        let old = std::mem::replace(&mut self.password, password);
        let r = self.set_bytes(bytes);
        if r.is_err() {
            self.password = old;
        }
        r
    }

    /// Passwort setzen, ändern (`Some`) oder entfernen (`None`).
    pub fn set_password(&mut self, new: Option<String>) -> Result<(), String> {
        let bytes = change_password(&self.bytes, self.password.as_deref(), new.as_deref())?;
        self.set_bytes_with_password(Arc::new(bytes), new)
    }

    /// Seiten `pages` einer anderen PDF an Position `at` einfügen.
    pub fn import_pages(&mut self, src: &[u8], src_password: Option<&str>, pages: &[usize], at: usize) -> Result<(), String> {
        let src = load(src, src_password).map_err(|_| crate::i18n::t("Kopie fehlgeschlagen", "Copy failed").to_string())?;
        for (k, &i) in pages.iter().enumerate() {
            self.doc
                .pages_mut()
                .copy_page_from_document(&src, i as PdfPageIndex, (at + k) as PdfPageIndex)
                .map_err(|e| format!("{e:?}"))?;
        }
        drop(src);
        self.commit()
    }

    /// Seite um 90° drehen (`cw` = im Uhrzeigersinn).
    /// Seiten um 90° drehen (`cw` = im Uhrzeigersinn) – alle in einem Schritt.
    pub fn rotate_pages(&mut self, pages: &[usize], cw: bool) -> Result<(), String> {
        use PdfPageRenderRotation as R;
        let order = [R::None, R::Degrees90, R::Degrees180, R::Degrees270];
        for &idx in pages {
            let mut page = self.doc.pages().get(idx as PdfPageIndex).map_err(|e| format!("{e:?}"))?;
            let cur = page.rotation().unwrap_or(R::None);
            let i = order.iter().position(|r| *r == cur).unwrap_or(0);
            page.set_rotation(if cw { order[(i + 1) % 4] } else { order[(i + 3) % 4] });
        }
        self.commit()
    }

    pub fn delete_page(&mut self, idx: usize) -> Result<(), String> {
        if self.page_count() <= 1 {
            return Err(crate::i18n::t("Die letzte Seite kann nicht gelöscht werden.", "The last page cannot be deleted.").into());
        }
        let page = self.doc.pages().get(idx as PdfPageIndex).map_err(|e| format!("{e:?}"))?;
        page.delete().map_err(|e| format!("{e:?}"))?;
        self.commit()
    }

    /// Seiten neu anordnen: `order[k]` = alter Index der Seite, die an Position k stehen soll.
    pub fn reorder(&mut self, order: &[usize]) -> Result<(), String> {
        let n = self.page_count();
        if order.len() != n || order.iter().enumerate().all(|(k, &i)| k == i) {
            return Ok(());
        }
        let src = load(&self.bytes, self.password.as_deref())
            .map_err(|_| crate::i18n::t("Kopie fehlgeschlagen", "Copy failed").to_string())?;
        // Seiten in neuer Reihenfolge hinten anfügen, dann die alten entfernen
        for (k, &i) in order.iter().enumerate() {
            self.doc
                .pages_mut()
                .copy_page_from_document(&src, i as PdfPageIndex, (n + k) as PdfPageIndex)
                .map_err(|e| format!("{e:?}"))?;
        }
        for i in (0..n).rev() {
            self.doc.pages().get(i as PdfPageIndex).map_err(|e| format!("{e:?}"))?.delete().map_err(|e| format!("{e:?}"))?;
        }
        drop(src);
        self.commit()
    }

    /// Andere PDF an Position `at` einfügen. Gibt die Anzahl eingefügter Seiten zurück.
    pub fn insert_pdf(&mut self, other: &[u8], at: usize) -> Result<usize, String> {
        let src = load(other, None).map_err(|e| match e {
            LoadError::NeedsPassword => crate::i18n::t("Die einzufügende PDF ist passwortgeschützt.", "The PDF to insert is password protected.").to_string(),
            LoadError::Other(s) => s,
        })?;
        let n = src.pages().len();
        if n == 0 {
            return Ok(0);
        }
        self.doc
            .pages_mut()
            .copy_page_range_from_document(&src, 0..=(n - 1), at as PdfPageIndex)
            .map_err(|e| format!("{e:?}"))?;
        drop(src);
        self.commit()?;
        Ok(n as usize)
    }

    /// Eine Textzeile ersetzen: die Textobjekte `objs` werden entfernt und der neue Text
    /// mit Lage, Größe und Farbe des ersten Objekts eingesetzt – in der passenden
    /// PDF-Standardschrift (Helvetica/Times/Courier), bei Sonderzeichen in Arial.
    pub fn replace_text(&mut self, page_idx: usize, objs: &[usize], new_text: &str) -> Result<(), String> {
        let err = |e: PdfiumError| format!("{e:?}");
        let mut objs = objs.to_vec();
        let first = *objs.first().ok_or_else(|| "keine Textobjekte".to_string())?;
        let (matrix, size, color, style, render_mode) = {
            let page = self.doc.pages().get(page_idx as PdfPageIndex).map_err(err)?;
            let obj = page.objects().get(first).map_err(err)?;
            let t = obj.as_text_object().ok_or_else(|| "kein Textobjekt".to_string())?;
            for &i in &objs {
                if page.objects().get(i).ok().and_then(|o| o.as_text_object().map(|_| ())).is_none() {
                    return Err(crate::i18n::t("Der Text hat sich verändert.", "The text has changed.").into());
                }
            }
            let style = FontStyle::of(&t.font());
            let res = (obj.matrix().map_err(err)?, t.unscaled_font_size(), obj.fill_color().unwrap_or(PdfColor::BLACK), style, t.render_mode());
            res
        };
        let text = new_text.trim_end();
        let font = if win_ansi(text) {
            Some(style.token(self.doc.fonts_mut()))
        } else {
            font_bytes(style.bold).and_then(|b| self.doc.fonts_mut().load_true_type_from_bytes(b, true).ok())
        };
        let font = font.unwrap_or_else(|| style.token(self.doc.fonts_mut()));
        let mut page = self.doc.pages().get(page_idx as PdfPageIndex).map_err(err)?;
        objs.sort_unstable();
        objs.dedup();
        for &i in objs.iter().rev() {
            page.objects_mut().remove_object_at_index(i).map_err(err)?;
        }
        if !text.trim().is_empty() {
            let mut t = PdfPageTextObject::new(&self.doc, text, font, size).map_err(err)?;
            if render_mode != PdfPageTextRenderMode::Unknown {
                let _ = t.set_render_mode(render_mode);
            }
            let mut obj = PdfPageObject::from(t);
            obj.set_fill_color(color).map_err(err)?;
            obj.apply_matrix(matrix).map_err(err)?; // neues Objekt: Einheitsmatrix
            // an der Stelle des ersten Objekts einsetzen, damit die Stapelreihenfolge bleibt
            page.objects_mut().insert_object_at_index(objs[0], obj).map_err(err)?;
        }
        drop(page);
        self.commit()
    }

    /// Formularfeld ausfüllen (Textfeld, Kontrollkästchen, Optionsfeld, Auswahlliste).
    pub fn fill_field(&mut self, page: usize, annot: usize, change: &crate::forms::Change) -> Result<(), String> {
        let bytes = crate::forms::apply(&self.bytes, self.password.as_deref(), page, annot, change)?;
        self.set_bytes(Arc::new(bytes))
    }

    pub fn insert_blank(&mut self, at: usize) -> Result<(), String> {
        let size = self.pages.get(at.saturating_sub(1)).map(|p| p.size).unwrap_or(Vec2::new(595.0, 842.0));
        let paper = PdfPagePaperSize::Custom(PdfPoints::new(size.x), PdfPoints::new(size.y));
        self.doc
            .pages_mut()
            .create_page_at_index(paper, at as PdfPageIndex)
            .map_err(|e| format!("{e:?}"))?;
        self.commit()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::vec2;

    fn out_dir() -> PathBuf {
        let d = std::env::var("SPEEDY_TEST_OUT").map(PathBuf::from).unwrap_or_else(|_| std::env::temp_dir().join("speedypdf-test"));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// Erzeugt eine Test-PDF (3 Seiten, eine davon gedreht) und schreibt Elemente hinein.
    #[test]
    fn roundtrip() {
        init().unwrap();
        let mut doc = pdfium().create_new_pdf().unwrap();
        let font = doc.fonts_mut().helvetica();
        for i in 0..3 {
            let mut page = doc.pages_mut().create_page_at_end(PdfPagePaperSize::a4()).unwrap();
            for l in 0..20 {
                page.objects_mut()
                    .create_text_object(
                        PdfPoints::new(60.0),
                        PdfPoints::new(780.0 - l as f32 * 24.0),
                        format!("Seite {} Zeile {} – Hallo Welt, Grüße aus SpeedyPDF!", i + 1, l + 1),
                        font,
                        PdfPoints::new(14.0),
                    )
                    .unwrap();
            }
            if i == 2 {
                page.set_rotation(PdfPageRenderRotation::Degrees90);
            }
        }
        let bytes = doc.save_to_bytes().unwrap();
        std::fs::write(out_dir().join("test.pdf"), &bytes).unwrap();

        let d = Document::open(Arc::new(bytes.clone()), None, None).ok().unwrap();
        assert_eq!(d.page_count(), 3);
        // Anzeige-Mapping: Seite 1 Ursprung unten links → (0, 842)
        let p0 = d.pages[0].to_disp.apply(pos2(0.0, 0.0));
        assert!((p0.x).abs() < 0.2 && (p0.y - 842.0).abs() < 0.2, "{p0:?}");
        assert!((d.pages[2].size.x - 842.0).abs() < 0.5, "gedrehte Seite {:?}", d.pages[2].size);
        let chars = page_chars(&d.doc, 0, &d.pages[0]);
        assert!(chars.len() > 100);
        let first = chars.iter().find(|c| c.rect.is_positive()).unwrap();
        // Erste Zeile liegt oben (y ≈ 842-780 = 62 Baseline)
        assert!(first.rect.max.y > 50.0 && first.rect.max.y < 70.0, "{:?}", first.rect);

        let img = Arc::new(crate::items::ImageData {
            id: 1,
            rgba: image::RgbaImage::from_fn(40, 20, |x, _| image::Rgba([(x * 6) as u8, 80, 200, 255])),
        });
        let outs = vec![
            Out::Poly { page: 0, pts: vec![first.rect.left_top(), pos2(300.0, first.rect.min.y), pos2(300.0, first.rect.max.y), first.rect.left_bottom()], fill: Color32::from_rgb(255, 235, 59), multiply: true },
            Out::TextLine { page: 0, text: "Eingefügter Text äöü ß €".into(), baseline: pos2(60.0, 600.0), size: 18.0, color: Color32::RED, bold: true },
            Out::Ink { page: 0, pts: vec![pos2(60.0, 650.0), pos2(200.0, 700.0), pos2(300.0, 640.0)], color: Color32::BLUE, width: 3.0 },
            Out::Image { page: 0, rect: Rect::from_min_size(pos2(350.0, 600.0), vec2(160.0, 80.0)), img: img.clone() },
            Out::TextLine { page: 2, text: "Gedrehte Seite: Text oben links".into(), baseline: pos2(40.0, 40.0), size: 16.0, color: Color32::BLACK, bold: false },
            Out::Image { page: 2, rect: Rect::from_min_size(pos2(600.0, 40.0), vec2(160.0, 80.0)), img },
            Out::Poly { page: 2, pts: vec![pos2(40.0, 100.0), pos2(300.0, 100.0), pos2(300.0, 140.0), pos2(40.0, 140.0)], fill: Color32::WHITE, multiply: false },
        ];
        let out = build_output(&bytes, None, &outs).unwrap();
        std::fs::write(out_dir().join("test-out.pdf"), &out).unwrap();
        let od = load(&out, None).ok().unwrap();
        for i in [0usize, 2] {
            render_page_dpi(&od, i, 96.0).unwrap().save(out_dir().join(format!("test-out-{i}.png"))).unwrap();
        }
        // Text muss wieder auffindbar sein
        let t = od.pages().get(0).unwrap().text().unwrap().all();
        let tail: String = t.chars().rev().take(30).collect::<Vec<_>>().into_iter().rev().collect();
        assert!(t.replace('\u{a0}', " ").contains("Eingefügter Text"), "{tail:?}");
    }
}

#[cfg(test)]
mod render_check {
    /// Rendert die Datei aus SPEEDY_RENDER (Seite 1) als PNG daneben.
    #[test]
    #[ignore]
    fn render_file() {
        let f = std::env::var("SPEEDY_RENDER").unwrap();
        super::init().unwrap();
        let bytes = std::fs::read(&f).unwrap();
        let pw = std::env::var("SPEEDY_PASSWORD").ok();
        let d = match super::load(&bytes, pw.as_deref()) {
            Ok(d) => d,
            Err(super::LoadError::NeedsPassword) => panic!("Passwort falsch oder fehlt"),
            Err(super::LoadError::Other(e)) => panic!("{e}"),
        };
        super::render_page_dpi(&d, 0, 110.0).unwrap().save(format!("{f}.png")).unwrap();
    }
}

#[cfg(test)]
mod reorder_tests {
    use super::*;

    /// Textzeile erkennen und ersetzen: Lage bleibt, Umlaute funktionieren.
    #[test]
    fn replace_text_line() {
        init().unwrap();
        let mut doc = pdfium().create_new_pdf().unwrap();
        let font = doc.fonts_mut().helvetica();
        let bold = doc.fonts_mut().helvetica_bold();
        {
            let mut page = doc.pages_mut().create_page_at_end(PdfPagePaperSize::a4()).unwrap();
            let o = page.objects_mut();
            o.create_text_object(PdfPoints::new(50.0), PdfPoints::new(700.0), "Seite", font, PdfPoints::new(12.0)).unwrap();
            o.create_text_object(PdfPoints::new(84.0), PdfPoints::new(700.0), "3 von 5", font, PdfPoints::new(12.0)).unwrap();
            o.create_text_object(PdfPoints::new(400.0), PdfPoints::new(700.0), "Total", bold, PdfPoints::new(12.0)).unwrap();
            o.create_text_object(PdfPoints::new(50.0), PdfPoints::new(600.0), "Andere Zeile", font, PdfPoints::new(20.0)).unwrap();
        }
        let bytes = doc.save_to_bytes().unwrap();
        drop(doc);
        let mut d = Document::open(Arc::new(bytes), None, None).ok().unwrap();
        let lines = text_lines(&d.doc, 0, &d.pages[0]);
        let texts: Vec<&str> = lines.iter().map(|l| l.text.as_str()).collect();
        assert!(texts.contains(&"Seite 3 von 5"), "{texts:?}");
        assert!(texts.contains(&"Total") && texts.contains(&"Andere Zeile"), "{texts:?}");
        let total = lines.iter().find(|l| l.text == "Total").unwrap();
        assert!(total.bold);
        let l = lines.iter().find(|l| l.text == "Seite 3 von 5").unwrap().clone();
        assert_eq!(l.objs.len(), 2);
        d.replace_text(0, &l.objs, "Seite 2 von 4 – Grüße").unwrap();
        let lines2 = text_lines(&d.doc, 0, &d.pages[0]);
        let n = lines2.iter().find(|x| x.text.starts_with("Seite 2")).expect("neue Zeile");
        assert_eq!(n.text, "Seite 2 von 4 – Grüße");
        assert!((n.rect.min.x - l.rect.min.x).abs() < 1.0 && (n.rect.center().y - l.rect.center().y).abs() < 2.0, "{:?} vs {:?}", n.rect, l.rect);
        assert!(lines2.iter().any(|x| x.text == "Total") && lines2.iter().any(|x| x.text == "Andere Zeile"));
        // Zeichen außerhalb von WinAnsi → eingebettete Schrift
        let t = lines2.iter().find(|x| x.text == "Total").unwrap().clone();
        d.replace_text(0, &t.objs, "Total → 15 Ω").unwrap();
        let lines3 = text_lines(&d.doc, 0, &d.pages[0]);
        assert!(lines3.iter().any(|x| x.text == "Total → 15 Ω"), "{:?}", lines3.iter().map(|l| &l.text).collect::<Vec<_>>());
        // Leeren entfernt die Zeile
        let a = lines3.iter().find(|x| x.text == "Andere Zeile").unwrap().clone();
        d.replace_text(0, &a.objs, "  ").unwrap();
        assert!(!text_lines(&d.doc, 0, &d.pages[0]).iter().any(|x| x.text == "Andere Zeile"));
    }

    fn make(n: usize, tag: &str) -> Vec<u8> {
        init().unwrap();
        let mut doc = pdfium().create_new_pdf().unwrap();
        let font = doc.fonts_mut().helvetica();
        for i in 0..n {
            let mut page = doc.pages_mut().create_page_at_end(PdfPagePaperSize::a4()).unwrap();
            page.objects_mut()
                .create_text_object(PdfPoints::new(50.0), PdfPoints::new(700.0), format!("{tag}{i}"), font, PdfPoints::new(20.0))
                .unwrap();
        }
        doc.save_to_bytes().unwrap()
    }

    fn texts(d: &Doc) -> Vec<String> {
        d.pages().iter().map(|p| p.text().unwrap().all().trim().to_string()).collect()
    }

    #[test]
    fn reorder_and_merge() {
        let mut d = Document::open(Arc::new(make(4, "P")), None, None).ok().unwrap();
        d.reorder(&[2, 0, 3, 1]).unwrap();
        assert_eq!(texts(&d.doc), ["P2", "P0", "P3", "P1"]);
        d.reorder(&[3, 2, 1, 0]).unwrap();
        assert_eq!(texts(&d.doc), ["P1", "P3", "P0", "P2"]);

        let dir = std::env::temp_dir().join("speedypdf-merge-test");
        std::fs::create_dir_all(&dir).unwrap();
        let (a, b) = (dir.join("a.pdf"), dir.join("b.pdf"));
        std::fs::write(&a, make(2, "A")).unwrap();
        std::fs::write(&b, make(3, "B")).unwrap();
        let rd = |p: &PathBuf| (p.display().to_string(), std::fs::read(p).unwrap());
        let merged = merge(&[rd(&b), rd(&a)]).unwrap();
        let m = load(&merged, None).ok().unwrap();
        assert_eq!(texts(&m), ["B0", "B1", "B2", "A0", "A1"]);
    }

    #[test]
    fn transfer_pages() {
        let mut a = Document::open(Arc::new(make(3, "A")), None, None).ok().unwrap();
        let b = Document::open(Arc::new(make(2, "B")), None, None).ok().unwrap();
        a.import_pages(&b.bytes, None, &[1, 0], 1).unwrap();
        assert_eq!(texts(&a.doc), ["A0", "B1", "B0", "A1", "A2"]);
        let x = extract_pages(&a.bytes, None, &[4, 1]).unwrap();
        assert_eq!(texts(&load(&x, None).ok().unwrap()), ["A2", "B1"]);
    }

    #[test]
    fn passwords() {
        let mut d = Document::open(Arc::new(make(3, "P")), None, None).ok().unwrap();
        assert!(!d.encrypted);
        d.set_password(Some("geheim äß".into())).unwrap();
        assert!(d.encrypted);
        assert!(matches!(load(&d.bytes, None), Err(LoadError::NeedsPassword)));
        assert!(matches!(load(&d.bytes, Some("falsch")), Err(LoadError::NeedsPassword)));
        assert_eq!(texts(&load(&d.bytes, Some("geheim äß")).ok().unwrap()), ["P0", "P1", "P2"]);
        // Seitenoperationen behalten den Schutz
        d.reorder(&[2, 1, 0]).unwrap();
        assert!(matches!(load(&d.bytes, None), Err(LoadError::NeedsPassword)));
        assert_eq!(texts(&d.doc), ["P2", "P1", "P0"]);
        d.insert_blank(3).unwrap();
        d.delete_page(3).unwrap();
        assert!(d.encrypted && matches!(load(&d.bytes, None), Err(LoadError::NeedsPassword)));
        // Ausgabe mit Elementen bleibt geschützt
        let out = build_output(&d.bytes, d.password.as_deref(), &[Out::TextLine { page: 0, text: "Hallo".into(), baseline: pos2(50.0, 100.0), size: 12.0, color: Color32::RED, bold: false }]).unwrap();
        assert!(matches!(load(&out, None), Err(LoadError::NeedsPassword)));
        // ohne Passwort entsperrte Kopie (fürs Zusammenfügen)
        let open = unlocked(out, d.password.as_deref()).unwrap();
        assert_eq!(load(&open, None).ok().unwrap().pages().len(), 3);
        // Passwort ändern und entfernen
        d.set_password(Some("neu".into())).unwrap();
        assert!(load(&d.bytes, Some("neu")).is_ok());
        d.set_password(None).unwrap();
        assert!(!d.encrypted);
        let plain = load(&d.bytes, None).ok().unwrap();
        assert_eq!(texts(&plain), ["P2", "P1", "P0"]);
        std::fs::write(std::env::temp_dir().join("speedypdf-pw-test.pdf"), {
            let mut e = Document::open(Arc::new(make(1, "S")), None, None).ok().unwrap();
            e.set_password(Some("test".into())).unwrap();
            e.bytes.to_vec()
        }).unwrap();
    }

    /// JPEG mit EXIF-Ausrichtung `orient` (TIFF-Block von Hand in ein APP1-Segment gesetzt).
    fn jpeg_with_orientation(img: &image::RgbImage, orient: u16) -> Vec<u8> {
        let mut jpg = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpg, 95).encode_image(img).unwrap();
        let mut tiff = b"II*\0\x08\0\0\0".to_vec();
        tiff.extend_from_slice(&1u16.to_le_bytes()); // 1 Eintrag
        tiff.extend_from_slice(&0x0112u16.to_le_bytes()); // Orientation
        tiff.extend_from_slice(&3u16.to_le_bytes()); // SHORT
        tiff.extend_from_slice(&1u32.to_le_bytes());
        tiff.extend_from_slice(&orient.to_le_bytes());
        tiff.extend_from_slice(&[0, 0]);
        tiff.extend_from_slice(&0u32.to_le_bytes()); // kein weiteres IFD
        let mut app1 = b"Exif\0\0".to_vec();
        app1.extend_from_slice(&tiff);
        let mut out = jpg[..2].to_vec(); // SOI
        out.extend_from_slice(&[0xFF, 0xE1]);
        out.extend_from_slice(&((app1.len() + 2) as u16).to_be_bytes());
        out.extend_from_slice(&app1);
        out.extend_from_slice(&jpg[2..]);
        out
    }

    #[test]
    fn images_to_pdf_pages() {
        init().unwrap();
        // Querformat 400×200: links rot, rechts blau; EXIF 6 = 90° im Uhrzeigersinn anzeigen
        let img = image::RgbImage::from_fn(400, 200, |x, _| if x < 200 { image::Rgb([220, 0, 0]) } else { image::Rgb([0, 0, 220]) });
        let rotated = jpeg_with_orientation(&img, 6);
        let mut png = Vec::new();
        image::RgbImage::from_pixel(300, 100, image::Rgb([0, 160, 0]))
            .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();
        let plain = jpeg_with_orientation(&img, 1);
        let bytes = images_to_pdf(&[("foto.jpg".into(), rotated), ("grafik.png".into(), png), ("quer.jpg".into(), plain)]).unwrap();
        std::fs::write(std::env::temp_dir().join("speedypdf-images.pdf"), &bytes).unwrap();
        let doc = load(&bytes, None).ok().unwrap();
        assert_eq!(doc.pages().len(), 3);
        let px = |page: usize, fx: f32, fy: f32| {
            let im = render_page_dpi(&doc, page, 30.0).unwrap();
            let p = im.get_pixel((fx * im.width() as f32) as u32, (fy * im.height() as f32) as u32);
            [p[0], p[1], p[2]]
        };
        let near = |a: [u8; 3], b: [u8; 3]| a.iter().zip(b).all(|(x, y)| (*x as i32 - y as i32).abs() < 40);
        // Seite 1: hochkant (gedreht) – rot oben, blau unten
        let s0 = doc.pages().get(0).unwrap();
        assert!(s0.height().value > s0.width().value);
        assert!(near(px(0, 0.5, 0.3), [220, 0, 0]), "{:?}", px(0, 0.5, 0.3));
        assert!(near(px(0, 0.5, 0.7), [0, 0, 220]), "{:?}", px(0, 0.5, 0.7));
        // Seite 2: PNG quer, grün in der Mitte, oben/unten weiß (eingepasst)
        let s1 = doc.pages().get(1).unwrap();
        assert!(s1.width().value > s1.height().value);
        assert!(near(px(1, 0.5, 0.5), [0, 160, 0]));
        assert!(near(px(1, 0.5, 0.05), [255, 255, 255]));
        // Seite 3: JPEG ohne Drehung – rot links, blau rechts
        assert!(near(px(2, 0.25, 0.5), [220, 0, 0]));
        assert!(near(px(2, 0.75, 0.5), [0, 0, 220]));
    }
}

#[cfg(test)]
mod demo {
    use super::*;

    struct Doc<'a> {
        page: PdfPage<'a>,
    }

    /// Beispieldokumente für die Store-Screenshots: SPEEDY_DEMO=<Ordner> cargo test --lib make_demo -- --ignored
    #[test]
    #[ignore]
    fn make_demo() {
        init().unwrap();
        let out = PathBuf::from(std::env::var("SPEEDY_DEMO").unwrap());
        for lang in ["de", "en"] {
            let de = lang == "de";
            let mut doc = pdfium().create_new_pdf().unwrap();
            let reg = doc.fonts_mut().helvetica();
            let bold = doc.fonts_mut().helvetica_bold();
            let red = PdfColor::new(198, 40, 40, 255);
            let grey = PdfColor::new(110, 116, 125, 255);
            let ink = PdfColor::new(30, 32, 36, 255);
            let pages: Vec<(&str, Vec<(&str, &str)>)> = vec![
                (
                    if de { "Offerte Nr. 2026-117" } else { "Quote No. 2026-117" },
                    if de {
                        vec![
                            ("Gartenbau Muster AG", "Seestrasse 12, 8800 Thalwil"),
                            ("Position", "Betrag CHF"),
                            ("Rasen neu anlegen, 240 m²", "3'960.00"),
                            ("Hecke schneiden und entsorgen", "1'150.00"),
                            ("Sitzplatz mit Natursteinplatten", "6'480.00"),
                            ("Bewässerung (automatisch)", "2'240.00"),
                            ("Pflanzen gemäss Plan", "1'870.00"),
                        ]
                    } else {
                        vec![
                            ("Sample Gardens Ltd.", "12 Lake Road, Thalwil"),
                            ("Item", "Amount CHF"),
                            ("New lawn, 240 m²", "3,960.00"),
                            ("Trim hedge and dispose", "1,150.00"),
                            ("Patio with natural stone", "6,480.00"),
                            ("Automatic irrigation", "2,240.00"),
                            ("Plants as per plan", "1,870.00"),
                        ]
                    },
                ),
                (if de { "Projektplan" } else { "Project plan" }, vec![]),
                (if de { "Allgemeine Bedingungen" } else { "General terms" }, vec![]),
                (if de { "Pflanzenliste" } else { "Plant list" }, vec![]),
            ];
            let body_de = "Die Arbeiten werden fachgerecht und termingerecht ausgeführt. Änderungen am Umfang werden vorgängig besprochen und schriftlich bestätigt.";
            let body_en = "All work is carried out professionally and on schedule. Any changes to the scope are discussed in advance and confirmed in writing.";
            for (pi, (title, rows)) in pages.iter().enumerate() {
                let mut page = doc.pages_mut().create_page_at_end(PdfPagePaperSize::a4()).unwrap();
                let mut d = Doc { page };
                let mut text = |d: &mut Doc, x: f32, y: f32, s: &str, f: PdfFontToken, size: f32, c: PdfColor| {
                    let mut o = d.page.objects_mut().create_text_object(PdfPoints::new(x), PdfPoints::new(y), s, f, PdfPoints::new(size)).unwrap();
                    o.set_fill_color(c).unwrap();
                };
                // Kopf
                d.page.objects_mut().create_path_object_rect(PdfRect::new_from_values(800.0, 56.0, 806.0, 539.0), None, None, Some(red)).unwrap();
                text(&mut d, 56.0, 770.0, title, bold, 24.0, ink);
                text(&mut d, 56.0, 748.0, if de { "Thalwil, 6. November 2026" } else { "Thalwil, 6 November 2026" }, reg, 11.0, grey);
                let mut y = 700.0;
                if pi == 0 {
                    text(&mut d, 56.0, y, rows[0].0, bold, 12.0, ink);
                    text(&mut d, 56.0, y - 16.0, rows[0].1, reg, 11.0, ink);
                    y -= 60.0;
                    text(&mut d, 56.0, y, if de { "Sehr geehrte Damen und Herren" } else { "Dear Sir or Madam" }, reg, 11.0, ink);
                    y -= 22.0;
                    for line in (if de {
                        ["Vielen Dank für Ihre Anfrage. Gerne unterbreiten wir Ihnen folgende", "Offerte für die Neugestaltung Ihres Gartens. Die Preise verstehen sich", "inklusive Material und Arbeit, zuzüglich Mehrwertsteuer."]
                    } else {
                        ["Thank you for your enquiry. We are pleased to submit the following", "quote for the redesign of your garden. Prices include material and", "labour, plus VAT."]
                    }) {
                        text(&mut d, 56.0, y, line, reg, 11.0, ink);
                        y -= 16.0;
                    }
                    y -= 20.0;
                    text(&mut d, 56.0, y, rows[1].0, bold, 11.0, grey);
                    text(&mut d, 440.0, y, rows[1].1, bold, 11.0, grey);
                    y -= 8.0;
                    d.page.objects_mut().create_path_object_line(PdfPoints::new(56.0), PdfPoints::new(y), PdfPoints::new(539.0), PdfPoints::new(y), grey, PdfPoints::new(0.8)).unwrap();
                    y -= 20.0;
                    for (a, b) in &rows[2..] {
                        text(&mut d, 56.0, y, a, reg, 11.0, ink);
                        text(&mut d, 450.0, y, b, reg, 11.0, ink);
                        y -= 22.0;
                    }
                    d.page.objects_mut().create_path_object_line(PdfPoints::new(56.0), PdfPoints::new(y + 10.0), PdfPoints::new(539.0), PdfPoints::new(y + 10.0), grey, PdfPoints::new(0.8)).unwrap();
                    text(&mut d, 56.0, y - 8.0, if de { "Total" } else { "Total" }, bold, 12.0, ink);
                    text(&mut d, 440.0, y - 8.0, if de { "15'700.00" } else { "15,700.00" }, bold, 12.0, ink);
                    y -= 60.0;
                    for line in (if de {
                        ["Die Offerte ist 30 Tage gültig. Bei Auftragserteilung bitten wir um", "eine Anzahlung von 30 %. Wir freuen uns auf Ihren Auftrag.", "", "Freundliche Grüsse", "Gartenbau Muster AG"]
                    } else {
                        ["This quote is valid for 30 days. Upon order we kindly ask for a", "deposit of 30 %. We look forward to working with you.", "", "Kind regards", "Sample Gardens Ltd."]
                    }) {
                        text(&mut d, 56.0, y, line, reg, 11.0, ink);
                        y -= 16.0;
                    }
                } else {
                    for k in 0..22 {
                        let s = if de { body_de } else { body_en };
                        let part = if k % 2 == 0 { &s[..s.len().min(78)] } else { &s[s.len().min(78)..] };
                        let line = part.trim();
                        if k % 6 == 0 {
                            text(&mut d, 56.0, y, &format!("{}.{} {}", pi + 1, k / 6 + 1, if de { "Abschnitt" } else { "Section" }), bold, 12.0, ink);
                            y -= 20.0;
                        }
                        text(&mut d, 56.0, y, line, reg, 11.0, ink);
                        y -= 16.0;
                    }
                }
                page = d.page;
                drop(page);
            }
            let name = if de { "Offerte-Garten.pdf" } else { "Garden-Quote.pdf" };
            std::fs::write(out.join(name), doc.save_to_bytes().unwrap()).unwrap();
        }
    }
}

/// Manuell: `SPEEDY_EDIT_PDF=… SPEEDY_EDIT_FROM=… SPEEDY_EDIT_TO=… cargo test edit_real -- --ignored --nocapture`
#[cfg(test)]
mod edit_real_tests {
    use super::*;

    #[test]
    #[ignore]
    fn edit_real() {
        init().unwrap();
        let path = std::env::var("SPEEDY_EDIT_PDF").unwrap();
        let page: usize = std::env::var("SPEEDY_EDIT_PAGE").ok().and_then(|s| s.parse().ok()).unwrap_or(0);
        let from = std::env::var("SPEEDY_EDIT_FROM").unwrap_or_default();
        let to = std::env::var("SPEEDY_EDIT_TO").unwrap_or_default();
        let out = std::env::var("SPEEDY_TEST_OUT").map(PathBuf::from).unwrap_or_else(|_| std::env::temp_dir());
        let mut d = Document::open(Arc::new(std::fs::read(&path).unwrap()), None, None).ok().unwrap();
        let lines = text_lines(&d.doc, page, &d.pages[page]);
        for l in &lines {
            println!("{:>3} objs {:6.1},{:6.1} {:5.1}pt {:?} {}", l.objs.len(), l.rect.min.x, l.rect.min.y, l.size, l.bold, l.text);
        }
        render_page(&d.doc, page, 1200, false).map(|c| save(&c, &out.join("edit-before.png")));
        if let Some(l) = lines.iter().find(|l| !from.is_empty() && l.text.contains(&from)) {
            let new = l.text.replace(&from, &to);
            d.replace_text(page, &l.objs, &new).unwrap();
            println!("ersetzt: {} -> {}", l.text, new);
            render_page(&d.doc, page, 1200, false).map(|c| save(&c, &out.join("edit-after.png")));
            std::fs::write(out.join("edit-after.pdf"), d.bytes.as_slice()).unwrap();
        }
    }

    fn save(c: &ColorImage, p: &std::path::Path) {
        let mut raw = Vec::with_capacity(c.pixels.len() * 4);
        for px in &c.pixels {
            raw.extend_from_slice(&px.to_array());
        }
        image::RgbaImage::from_raw(c.size[0] as u32, c.size[1] as u32, raw).unwrap().save(p).unwrap();
    }
}
