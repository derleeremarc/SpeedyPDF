//! PDF-Formulare: Felder einer Seite auslesen und ausfüllen.
//!
//! Lesen geht über pdfium-render. Zum Ausfüllen wird PDFiums Formular-Engine direkt
//! angesprochen (Fokus setzen, Text ersetzen, Klick, Listeneintrag wählen): Nur so setzt
//! PDFium den Wert am richtigen Feld (auch bei mehreren Widgets je Feld, z. B. Optionsfeldern)
//! und erzeugt das Erscheinungsbild neu – damit zeigen auch andere Programme den Wert an.

use crate::pdf::{self, Doc, PageInfo};
use egui::{pos2, Rect};
use pdfium_render::prelude::*;

#[derive(Clone, Debug, PartialEq)]
pub enum FieldKind {
    Text { multiline: bool, password: bool },
    Check { checked: bool },
    Radio { checked: bool },
    /// Klappliste bzw. Listenfeld: Einträge und gewählter Eintrag
    Choice { options: Vec<String>, selected: Option<usize> },
}

#[derive(Clone, Debug)]
pub struct Field {
    /// Index der Anmerkung (Widget) auf der Seite
    pub annot: usize,
    /// Lage in Anzeigekoordinaten der Seite (Punkt)
    pub rect: Rect,
    pub kind: FieldKind,
    /// aktueller Text (nur Textfelder)
    pub value: String,
}

impl Field {
    pub fn is_text(&self) -> bool {
        matches!(self.kind, FieldKind::Text { .. })
    }
}

/// Ausfüllbare Felder einer Seite (schreibgeschützte, ausgeblendete, Schaltflächen und
/// Unterschriftsfelder werden ausgelassen).
pub fn page_fields(doc: &Doc, idx: usize, info: &PageInfo) -> Vec<Field> {
    let mut out = Vec::new();
    if doc.form().is_none() {
        return out;
    }
    let Ok(page) = doc.pages().get(idx as PdfPageIndex) else { return out };
    for (annot, a) in page.annotations().iter().enumerate() {
        let Some(f) = a.as_form_field() else { continue };
        if a.is_hidden() || f.is_read_only() {
            continue;
        }
        let Ok(b) = a.bounds() else { continue };
        let kind = if let Some(t) = f.as_text_field() {
            if t.is_file_select() {
                continue;
            }
            FieldKind::Text { multiline: t.is_multiline(), password: t.is_password() }
        } else if let Some(c) = f.as_checkbox_field() {
            FieldKind::Check { checked: c.is_checked().unwrap_or(false) }
        } else if let Some(r) = f.as_radio_button_field() {
            FieldKind::Radio { checked: r.is_checked().unwrap_or(false) }
        } else if let Some(c) = f.as_combo_box_field() {
            choice(c.options())
        } else if let Some(l) = f.as_list_box_field() {
            choice(l.options())
        } else {
            continue;
        };
        let value = f.as_text_field().and_then(|t| t.value()).unwrap_or_default();
        let (l, bt, r, t) = (b.left().value, b.bottom().value, b.right().value, b.top().value);
        let pts = [pos2(l, bt), pos2(r, bt), pos2(l, t), pos2(r, t)].map(|p| info.to_disp.apply(p));
        let rect = Rect::from_points(&pts);
        if rect.width() < 1.0 || rect.height() < 1.0 {
            continue;
        }
        out.push(Field { annot, rect, kind, value });
    }
    out
}

fn choice(opts: &PdfFormFieldOptions) -> FieldKind {
    let mut options = Vec::new();
    let mut selected = None;
    for (i, o) in opts.iter().enumerate() {
        if o.is_set() && selected.is_none() {
            selected = Some(i);
        }
        options.push(o.label().cloned().unwrap_or_default());
    }
    FieldKind::Choice { options, selected }
}

/// Änderung an einem Feld
#[derive(Clone, Debug)]
pub enum Change {
    /// Textfeld: neuer Inhalt
    Text(String),
    /// Kontrollkästchen umschalten bzw. Optionsfeld wählen
    Click,
    /// Klappliste/Listenfeld: Eintrag wählen
    Select(usize),
}

/// Zugriff auf die von pdfium-render geladenen PDFium-Funktionen.
struct Raw;
impl PdfiumLibraryBindingsAccessor<'static> for Raw {}

/// Ändert ein Feld und gibt die neue PDF zurück.
pub fn apply(bytes: &[u8], password: Option<&str>, page: usize, annot: usize, change: &Change) -> Result<Vec<u8>, String> {
    let fail = || crate::i18n::t("Das Formularfeld konnte nicht geändert werden.", "The form field could not be changed.").to_string();
    let b = Raw.bindings();
    unsafe {
        let doc = b.FPDF_LoadMemDocument64(bytes, password);
        if doc.is_null() {
            return Err(crate::i18n::t("Dokument konnte nicht geladen werden", "Could not load document").into());
        }
        // PDFium behält den Zeiger bis zum Verlassen der Formularumgebung
        let mut info: Box<FPDF_FORMFILLINFO> = Box::new(std::mem::zeroed());
        info.version = 2;
        info.xfa_disabled = 1;
        let form = b.FPDFDOC_InitFormFillEnvironment(doc, &mut *info);
        let result = if form.is_null() {
            Err(fail())
        } else {
            let r = edit(b, doc, form, page, annot, change).ok_or_else(fail).and_then(|_| save(b, doc));
            b.FPDFDOC_ExitFormFillEnvironment(form);
            r
        };
        b.FPDF_CloseDocument(doc);
        result
    }
}

unsafe fn edit(b: &dyn PdfiumLibraryBindings, doc: FPDF_DOCUMENT, form: FPDF_FORMHANDLE, page: usize, annot: usize, change: &Change) -> Option<()> {
    let pg = b.FPDF_LoadPage(doc, page as i32);
    if pg.is_null() {
        return None;
    }
    b.FORM_OnAfterLoadPage(pg, form);
    let a = b.FPDFPage_GetAnnot(pg, annot as i32);
    let ok = !a.is_null()
        && match change {
            Change::Text(s) => {
                let ws: Vec<u16> = s.encode_utf16().chain(std::iter::once(0)).collect();
                let f = b.is_true(b.FORM_SetFocusedAnnot(form, a));
                if f {
                    b.FORM_SelectAllText(form, pg);
                    b.FORM_ReplaceSelection(form, pg, ws.as_ptr());
                }
                f
            }
            Change::Click => {
                let mut r = FS_RECTF { left: 0.0, top: 0.0, right: 0.0, bottom: 0.0 };
                if b.is_true(b.FPDFAnnot_GetRect(a, &mut r)) {
                    let (x, y) = (((r.left + r.right) / 2.0) as f64, ((r.top + r.bottom) / 2.0) as f64);
                    b.FORM_OnMouseMove(form, pg, 0, x, y);
                    b.FORM_OnLButtonDown(form, pg, 0, x, y);
                    b.FORM_OnLButtonUp(form, pg, 0, x, y);
                    true
                } else {
                    false
                }
            }
            Change::Select(i) => b.is_true(b.FORM_SetFocusedAnnot(form, a)) && b.is_true(b.FORM_SetIndexSelected(form, pg, *i as i32, 1)),
        };
    // Fokus abgeben: übernimmt den Wert ins Feld und erzeugt das Erscheinungsbild
    b.FORM_ForceToKillFocus(form);
    if !a.is_null() {
        b.FPDFPage_CloseAnnot(a);
    }
    b.FORM_OnBeforeClosePage(pg, form);
    b.FPDF_ClosePage(pg);
    ok.then_some(())
}

#[repr(C)]
struct Writer {
    fw: FPDF_FILEWRITE,
    out: Vec<u8>,
}

unsafe extern "C" fn write_block(this: *mut FPDF_FILEWRITE, data: *const std::ffi::c_void, size: std::ffi::c_ulong) -> std::ffi::c_int {
    let w = &mut *(this as *mut Writer);
    if size > 0 {
        w.out.extend_from_slice(std::slice::from_raw_parts(data as *const u8, size as usize));
    }
    1
}

unsafe fn save(b: &dyn PdfiumLibraryBindings, doc: FPDF_DOCUMENT) -> Result<Vec<u8>, String> {
    let mut w = Writer { fw: FPDF_FILEWRITE { version: 1, WriteBlock: Some(write_block) }, out: Vec::new() };
    if b.is_true(b.FPDF_SaveAsCopy(doc, &mut w.fw, 0)) {
        Ok(w.out)
    } else {
        Err(crate::i18n::t("Speichern fehlgeschlagen", "Saving failed").into())
    }
}

/// Felder einer Seite neu laden (nach dem Ausfüllen).
pub fn fields_of(d: &pdf::Document, idx: usize) -> Vec<Field> {
    match d.pages.get(idx) {
        Some(info) => page_fields(&d.doc, idx, info),
        None => Vec::new(),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use lopdf::{dictionary, Document as LDoc, Object, Stream};
    use std::sync::Arc;

    /// Kleine Formular-PDF: Textfeld, Kontrollkästchen, Optionsgruppe (2), Klappliste.
    pub(crate) fn make_form() -> Vec<u8> {
        let mut d = LDoc::with_version("1.7");
        let pages_id = d.new_object_id();
        let page_id = d.new_object_id();
        let helv = d.add_object(dictionary! { "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica", "Encoding" => "WinAnsiEncoding" });
        let ap = |d: &mut LDoc, on: bool| {
            let content = if on { b"0 0 0 rg 3 3 10 10 re f".to_vec() } else { Vec::new() };
            d.add_object(Stream::new(dictionary! { "Type" => "XObject", "Subtype" => "Form", "BBox" => vec![0.into(), 0.into(), 16.into(), 16.into()] }, content))
        };
        let rect = |a: f32, b: f32, c: f32, e: f32| Object::Array(vec![a.into(), b.into(), c.into(), e.into()]);
        let common = |d: lopdf::Dictionary| {
            let mut x = d;
            x.set("Type", "Annot");
            x.set("Subtype", "Widget");
            x.set("F", 4);
            x.set("P", page_id);
            x
        };
        let text = d.add_object(common(dictionary! { "FT" => "Tx", "T" => Object::string_literal("name"), "Rect" => rect(50.0, 700.0, 300.0, 720.0), "DA" => Object::string_literal("/Helv 12 Tf 0 g") }));
        let (yes, off) = (ap(&mut d, true), ap(&mut d, false));
        let cb = d.add_object(common(dictionary! {
            "FT" => "Btn", "T" => Object::string_literal("cb"), "Rect" => rect(50.0, 660.0, 66.0, 676.0), "V" => "Off", "AS" => "Off",
            "AP" => dictionary! { "N" => dictionary! { "Yes" => yes, "Off" => off } },
            "MK" => dictionary! { "CA" => Object::string_literal("4") }, "DA" => Object::string_literal("/ZaDb 0 Tf 0 g"),
        }));
        let rg = d.new_object_id();
        let mut kids = Vec::new();
        for (k, name) in ["A", "B"].iter().enumerate() {
            let (on, off) = (ap(&mut d, true), ap(&mut d, false));
            let x = 50.0 + 40.0 * k as f32;
            let id = d.add_object(common(dictionary! {
                "Parent" => rg, "Rect" => rect(x, 620.0, x + 16.0, 636.0), "AS" => "Off",
                "AP" => dictionary! { "N" => dictionary! { *name => on, "Off" => off } },
            }));
            kids.push(Object::Reference(id));
        }
        d.objects.insert(rg, Object::Dictionary(dictionary! { "FT" => "Btn", "Ff" => 49152, "T" => Object::string_literal("rg"), "V" => "Off", "Kids" => kids.clone() }));
        let combo = d.add_object(common(dictionary! {
            "FT" => "Ch", "Ff" => 131072, "T" => Object::string_literal("co"), "Rect" => rect(50.0, 570.0, 200.0, 590.0),
            "Opt" => vec![Object::string_literal("Rot"), Object::string_literal("Gelb"), Object::string_literal("Blau")],
            "DA" => Object::string_literal("/Helv 12 Tf 0 g"),
        }));
        let mut annots = vec![Object::Reference(text), Object::Reference(cb)];
        annots.extend(kids);
        annots.push(Object::Reference(combo));
        d.objects.insert(page_id, Object::Dictionary(dictionary! {
            "Type" => "Page", "Parent" => pages_id, "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()], "Annots" => annots,
        }));
        d.objects.insert(pages_id, Object::Dictionary(dictionary! { "Type" => "Pages", "Kids" => vec![page_id.into()], "Count" => 1 }));
        let acro = dictionary! {
            "Fields" => vec![text.into(), cb.into(), rg.into(), combo.into()],
            "DA" => Object::string_literal("/Helv 0 Tf 0 g"),
            "DR" => dictionary! { "Font" => dictionary! { "Helv" => helv } },
        };
        let cat = d.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages_id, "AcroForm" => acro });
        d.trailer.set("Root", cat);
        let mut out = Vec::new();
        d.save_to(&mut out).unwrap();
        out
    }

    #[test]
    fn fill_form() {
        pdf::init().unwrap();
        let mut d = pdf::Document::open(Arc::new(make_form()), None, None).ok().unwrap();
        let f = fields_of(&d, 0);
        assert_eq!(f.len(), 5, "{f:?}");
        assert!(matches!(f[0].kind, FieldKind::Text { multiline: false, .. }));
        assert_eq!(f[1].kind, FieldKind::Check { checked: false });
        assert_eq!(f[4].kind, FieldKind::Choice { options: vec!["Rot".into(), "Gelb".into(), "Blau".into()], selected: None });
        // Anzeigekoordinaten: y nach unten
        assert!((f[0].rect.min.y - (842.0 - 720.0)).abs() < 0.5, "{:?}", f[0].rect);

        d.fill_field(0, f[0].annot, &Change::Text("Grüezi Müller".into())).unwrap();
        d.fill_field(0, f[1].annot, &Change::Click).unwrap();
        d.fill_field(0, f[3].annot, &Change::Click).unwrap();
        d.fill_field(0, f[4].annot, &Change::Select(2)).unwrap();
        let g = fields_of(&d, 0);
        assert_eq!(g[0].value, "Grüezi Müller");
        assert_eq!(g[1].kind, FieldKind::Check { checked: true });
        assert_eq!(g[2].kind, FieldKind::Radio { checked: false });
        assert_eq!(g[3].kind, FieldKind::Radio { checked: true });
        assert!(matches!(&g[4].kind, FieldKind::Choice { selected: Some(2), .. }), "{:?}", g[4].kind);

        // Kontrollkästchen wieder aus, Optionsfeld wechseln, Text leeren
        d.fill_field(0, f[1].annot, &Change::Click).unwrap();
        d.fill_field(0, f[2].annot, &Change::Click).unwrap();
        d.fill_field(0, f[0].annot, &Change::Text(String::new())).unwrap();
        let h = fields_of(&d, 0);
        assert_eq!(h[0].value, "");
        assert_eq!(h[1].kind, FieldKind::Check { checked: false });
        assert_eq!(h[2].kind, FieldKind::Radio { checked: true });
        assert_eq!(h[3].kind, FieldKind::Radio { checked: false });

        // Werte bleiben nach dem Speichern (inkl. Elemente-Ausgabe) erhalten
        d.fill_field(0, f[0].annot, &Change::Text("Zeile".into())).unwrap();
        let out = pdf::build_output(&d.bytes, None, &[]).unwrap();
        let e = pdf::Document::open(Arc::new(out), None, None).ok().unwrap();
        assert_eq!(fields_of(&e, 0)[0].value, "Zeile");
        if let Ok(dir) = std::env::var("SPEEDY_TEST_OUT") {
            pdf::render_page_dpi(&e.doc, 0, 96.0).unwrap().save(std::path::Path::new(&dir).join("form.png")).unwrap();
            std::fs::write(std::path::Path::new(&dir).join("form.pdf"), e.bytes.as_slice()).unwrap();
        }
    }
}
