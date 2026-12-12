//! Anwendungslogik von SpeedyPDF (Oberfläche der Leisten/Dialoge in `app/ui.rs`).

mod ui;

use crate::export::{self, Format};
use crate::forms::{self, Change, Field, FieldKind};
use crate::i18n::{self, t, Lang};
use crate::items::{ImageData, Item, Kind, HIGHLIGHT_COLORS, INK_COLORS};
use crate::pdf::{self, Document, LoadError, Out, PageChar};
use crate::platform::{self, Event as PlatformEvent, Picked, Purpose};
use crate::print;
use egui::{
    pos2, vec2, Align, Align2, Color32, ColorImage, CornerRadius, CursorIcon, Event, FontFamily, FontId, Id, Key,
    Layout, Modifiers, PointerButton, Pos2, Rect, RichText, ScrollArea, Sense, Stroke, StrokeKind, TextEdit,
    TextureHandle, TextureOptions, Ui, Vec2,
};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Instant;

const GAP: f32 = 16.0;
const MAX_UNDO: usize = 40;
const MIN_ZOOM: f32 = 0.1;
const MAX_ZOOM: f32 = 6.0;
/// Pinch rastet an der Seitenbreite ein, bis um diesen Faktor (ln) weitergezogen wird (≈ 25 %)
const SNAP_HOLD: f32 = 0.22;
/// Doppeltipp: Vergrößerung gegenüber der Seitenbreite
const TAP_ZOOM: f32 = 2.5;

#[derive(Clone, Copy)]
struct ZoomAnim {
    from: f32,
    to: f32,
    at: Pos2,
    to_fit: bool,
    start: Instant,
}
const ITEM_MARKER: &str = "[SpeedyPDF-Element]";
const SEL_COLOR: Color32 = Color32::from_rgba_premultiplied(30, 90, 200, 80);

static NEXT_ID: AtomicU64 = AtomicU64::new(1);
fn new_id() -> u64 {
    NEXT_ID.fetch_add(1, Ordering::Relaxed)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Tool {
    Select,
    Highlight,
    Text,
    Pen,
    Whiteout,
    /// vorhandenen Text der PDF ändern (zeilenweise)
    EditText,
}

impl Tool {
    fn hint(self) -> &'static str {
        match self {
            Tool::Select => t(
                "Text auswählen und kopieren. Elemente anklicken und ziehen, an der Ecke vergrößern, Doppelklick bearbeitet Text. Formularfelder anklicken zum Ausfüllen.",
                "Select and copy text. Click and drag elements, resize at the corner, double-click to edit text. Click form fields to fill them in.",
            ),
            Tool::Highlight => t(
                "Über Text ziehen, um ihn zu markieren – oder auf freier Fläche einen Bereich aufziehen.",
                "Drag across text to highlight it – or drag on an empty area to highlight a region.",
            ),
            Tool::Text => t("Auf die Seite klicken und lostippen.", "Click on the page and start typing."),
            Tool::Pen => t("Mit gedrückter Maustaste zeichnen.", "Hold the mouse button to draw."),
            Tool::Whiteout => t("Rechteck aufziehen, um Inhalte weiß abzudecken.", "Drag a rectangle to cover content with white."),
            Tool::EditText => t(
                "Auf eine Textzeile der PDF klicken, ändern und mit Enter übernehmen (Esc bricht ab).",
                "Click a line of text in the PDF, change it and press Enter (Esc cancels).",
            ),
        }
    }
}

struct PageTex {
    tex: TextureHandle,
    width_px: i32,
}

struct Snapshot {
    bytes: Arc<Vec<u8>>,
    /// Passwort, mit dem `bytes` geöffnet werden
    password: Option<String>,
    items: Vec<Item>,
}

/// Dialog „Passwortschutz“
#[derive(Default)]
struct PwDlg {
    new: String,
    repeat: String,
    focused: bool,
}

/// Laufende Eingabe in ein Formular-Textfeld
struct FormEdit {
    page: usize,
    field: Field,
    text: String,
    focus: bool,
}

/// Geöffnete Auswahl einer Klappliste bzw. eines Listenfelds
struct FormMenu {
    page: usize,
    field: Field,
}

/// Laufende Bearbeitung einer Textzeile der PDF
struct LineEdit {
    page: usize,
    line: pdf::TextLine,
    text: String,
    focus: bool,
}

#[derive(Clone, Copy)]
struct TextSel {
    page: usize,
    a: usize,
    b: usize,
}

impl TextSel {
    fn range(&self) -> (usize, usize) {
        (self.a.min(self.b), self.a.max(self.b))
    }
}

enum Drag {
    None,
    /// Touch: Ein-Finger-Wischen scrollt die Seiten
    Scroll,
    TextSel { page: usize, anchor: usize },
    Move { id: u64, last: Pos2 },
    Resize { id: u64, start: Item, start_bounds: Rect, start_pos: Pos2 },
    Ink { page: usize, points: Vec<Pos2> },
    Rect { page: usize, start: Pos2, cur: Pos2, highlight: bool },
}

#[derive(Default)]
struct Search {
    open: bool,
    focus: bool,
    query: String,
    done_query: String,
    results: Vec<(usize, usize, usize)>,
    current: usize,
}

/// Druckdialog mit Vorschau
struct PrintDlg {
    printers: Vec<String>,
    printer: usize,
    /// Treibereinstellungen (DEVMODE) des gewählten Druckers
    devmode: Option<Vec<u8>>,
    paper: print::Paper,
    /// Linux: wählbare Papiergrössen (CUPS-Option, Blattgrösse)
    papers: Vec<(String, Option<Vec2>)>,
    mode: u8, // 0 = alle, 1 = aktuelle, 2 = Bereich
    from: usize,
    to: usize,
    current: usize,
    copies: usize,
    scale: print::Scale,
    /// angezeigte Seite: Index in `pages()`
    preview: usize,
    /// zu druckende PDF (inkl. eingefügter Elemente) und ihr Passwort
    bytes: Vec<u8>,
    password: Option<String>,
    doc: Option<pdf::Doc>,
    /// Seitengrößen (Anzeige, Punkt)
    sizes: Vec<Vec2>,
    /// Vorschaubild: (Seite, gedreht, Breite in Pixel) → Textur
    tex: Option<((usize, bool, u32), TextureHandle)>,
}

impl PrintDlg {
    fn pages(&self) -> Vec<usize> {
        let n = self.sizes.len();
        match self.mode {
            1 => vec![self.current.min(n.saturating_sub(1))],
            2 => {
                let a = self.from.clamp(1, n) - 1;
                let b = self.to.clamp(1, n) - 1;
                (a.min(b)..=a.max(b)).collect()
            }
            _ => (0..n).collect(),
        }
    }

    /// Anderen Drucker wählen bzw. Einstellungen übernehmen: Papier neu abfragen.
    fn refresh_paper(&mut self) {
        let name = &self.printers[self.printer];
        self.papers = print::paper_sizes(name);
        self.paper = print::paper(name, self.devmode.as_deref()).unwrap_or(print::Paper::A4);
    }
}

struct ExportDlg {
    fmt: Format,
    dpi: u32,
    mode: u8, // 0 = alle, 1 = aktuelle, 2 = Bereich
    from: usize,
    to: usize,
}

enum Job {
    Export(export::Job),
    Print(print::Job),
}

struct PasswordPrompt {
    path: Option<PathBuf>,
    name: Option<String>,
    bytes: Arc<Vec<u8>>,
    input: String,
    wrong: bool,
}

enum Clip {
    Item(Item),
}

#[derive(serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct Settings {
    recent: Vec<String>,
    hide_sidebar: bool,
    hl_color: usize,
    ink_color: usize,
    ink_width: f32,
    text_color: usize,
    text_size: f32,
    text_bold: bool,
    /// None = Systemsprache
    lang: Option<Lang>,
    /// zuletzt gewählter Drucker
    printer: Option<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            recent: Vec::new(),
            hide_sidebar: false,
            hl_color: 0,
            ink_color: 1,
            ink_width: 2.0,
            text_color: 0,
            text_size: 14.0,
            text_bold: false,
            lang: None,
            printer: None,
        }
    }
}

enum PageOp {
    Rotate(Vec<usize>, bool),
    Delete(Vec<usize>),
    /// neue Reihenfolge: order[k] = alter Index
    Reorder(Vec<usize>),
    /// PDF-Auswahl öffnen, danach `InsertPdfBytes`
    InsertPdf(usize),
    InsertPdfBytes(usize, Vec<u8>),
    InsertBlank(usize),
    /// Passwort setzen/ändern (`Some`) oder entfernen (`None`)
    Password(Option<String>),
    /// Textzeile ersetzen: Seite, Textobjekte, neuer Text
    EditText(usize, Vec<usize>, String),
    /// Formularfeld ausfüllen: Seite, Widget-Index, Änderung
    FillField(usize, usize, Change),
}

/// Reihenfolge, wenn die Seiten `moving` vor die (alte) Position `before` verschoben werden.
fn move_order(n: usize, moving: &[usize], before: usize) -> Vec<usize> {
    let mut mv: Vec<usize> = moving.iter().copied().filter(|&i| i < n).collect();
    mv.sort_unstable();
    mv.dedup();
    let rest: Vec<usize> = (0..n).filter(|i| !mv.contains(i)).collect();
    let pos = rest.iter().filter(|&&i| i < before).count();
    let mut order = rest[..pos].to_vec();
    order.extend_from_slice(&mv);
    order.extend_from_slice(&rest[pos..]);
    order
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum View {
    #[default]
    Read,
    Organize,
}

struct MergeDlg {
    files: Vec<MergeEntry>,
    sel: Option<usize>,
}

struct MergeEntry {
    file: Picked,
    include: bool,
    /// stammt aus einem offenen Tab
    from_tab: bool,
}

/// Zustand eines nicht aktiven Tabs. Der aktive Tab lebt direkt in `SpeedyApp`.
#[derive(Default)]
struct TabState {
    doc: Option<Document>,
    items: Vec<Item>,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    dirty: bool,
    zoom: f32,
    fit_width: bool,
    scroll_offset: Vec2,
    current_page: usize,
    view: View,
    page_sel: std::collections::BTreeSet<usize>,
    selection: Option<TextSel>,
    selected_item: Option<u64>,
}

pub struct SpeedyApp {
    doc: Option<Document>,
    items: Vec<Item>,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    dirty: bool,
    allow_close: bool,

    tool: Tool,
    s: Settings,

    zoom: f32,
    fit_width: bool,
    fit_pending: bool,
    last_zoom_change: Instant,
    /// Touch: Nachlaufgeschwindigkeit nach dem Wischen (Punkte/s)
    fling: Vec2,
    /// Touch: geglättete Wischgeschwindigkeit und Zeit der letzten Bewegung
    scroll_vel: Vec2,
    scroll_vel_t: f64,
    /// Touch: Beginn einer Berührung, die egui (noch) nicht als Ziehen erkannt hat
    flick_start: Option<(Pos2, f64)>,
    scroll_offset: Vec2,
    viewport: Rect,
    pending_offset: Option<Vec2>,
    current_page: usize,
    page_input: String,

    textures: HashMap<usize, PageTex>,
    thumbs: HashMap<usize, TextureHandle>,
    chars: HashMap<usize, Arc<Vec<PageChar>>>,
    /// bearbeitbare Textzeilen je Seite
    lines: HashMap<usize, Arc<Vec<pdf::TextLine>>>,
    line_edit: Option<LineEdit>,
    /// ausfüllbare Formularfelder je Seite
    fields: HashMap<usize, Arc<Vec<Field>>>,
    form_edit: Option<FormEdit>,
    form_menu: Option<FormMenu>,
    image_tex: HashMap<u64, TextureHandle>,

    selection: Option<TextSel>,
    selected_item: Option<u64>,
    editing: Option<u64>,
    edit_focus_pending: bool,
    drag: Drag,
    ctx_page_point: Option<(usize, Pos2)>,

    search: Search,
    export_dlg: Option<ExportDlg>,
    print_dlg: Option<PrintDlg>,
    job: Option<Job>,
    password: Option<PasswordPrompt>,
    pw_dlg: Option<PwDlg>,
    /// laufende Word-Umwandlungen
    converting: usize,
    /// Seitenübersicht (Touch): aktuelles Wischen scrollt statt Seiten zu verschieben
    org_scroll: bool,
    /// Seitenübersicht (Touch): Verschiebemodus statt Auswahlmodus
    org_move: bool,
    /// Touch: Vollbild (keine Leisten) – gewünscht bzw. an Android gemeldet
    pub(super) fullscreen: bool,
    pub(super) fullscreen_shown: bool,
    /// Pinch: an der Seitenbreite eingerastet, bisher weitergezogener Faktor
    pinch_hold: Option<f32>,
    /// Pinch läuft; `true` = Einrasten scharf (Zoom war schon deutlich neben der Seitenbreite)
    pinch_armed: Option<bool>,
    /// Doppeltipp-Zoom als kurze Animation
    zoom_anim: Option<ZoomAnim>,
    clip: Option<Clip>,
    about: bool,

    em_factor: f32,
    has_arial: bool,
    status: String,
    error: Option<String>,
    title: String,
    is_default: bool,
    pending_open: Option<PathBuf>,
    logo: Option<TextureHandle>,

    view: View,
    /// ausgewählte Seiten in der Seitenübersicht
    page_sel: std::collections::BTreeSet<usize>,
    /// Seite(n), die gerade per Drag & Drop verschoben werden
    page_drag: Option<Vec<usize>>,
    grid_thumbs: HashMap<usize, TextureHandle>,
    merge: Option<MergeDlg>,
    /// Android: Aktion, die nach „Änderungen verwerfen?“ ausgeführt wird
    #[allow(dead_code)]
    discard_prompt: Option<Box<dyn FnOnce(&mut SpeedyApp)>>,
    /// Android: Bildschirmtastatur ist eingeblendet
    #[allow(dead_code)]
    keyboard_shown: bool,
    /// Android: Tastatur ist im Passwortmodus
    #[allow(dead_code)]
    keyboard_password: bool,

    /// Tabs: `None` = der aktive Tab (sein Zustand liegt direkt in `self`)
    tabs: Vec<Option<TabState>>,
    active: usize,
    /// Breite, die die linke Werkzeugleiste mit Beschriftungen braucht (gemessen)
    toolbar_need: f32,
    /// … und nur mit Symbolen
    toolbar_need_icons: f32,
    /// Einstellungen beim nächsten Frame sofort speichern
    save_settings_now: bool,
    /// Lage der Tabs in der Tableiste (für Drag & Drop von Seiten auf einen Tab)
    tab_rects: Vec<Rect>,
}

impl SpeedyApp {
    pub fn new(cc: &eframe::CreationContext<'_>, file: Option<PathBuf>) -> Self {
        let ctx = &cc.egui_ctx;
        platform::set_context(ctx);
        ctx.options_mut(|o| o.zoom_with_keyboard = false);
        let has_arial = setup_fonts(ctx);
        ui::setup_style(ctx);
        let s: Settings = cc.storage.and_then(|st| eframe::get_value(st, "settings")).unwrap_or_default();
        i18n::set(s.lang.unwrap_or_else(i18n::system));

        // wird im ersten Frame berechnet (Schriften sind erst dann verfügbar)
        let em_factor = 0.0;

        let mut app = SpeedyApp {
            doc: None,
            items: Vec::new(),
            undo: Vec::new(),
            redo: Vec::new(),
            dirty: false,
            allow_close: false,
            tool: Tool::Select,
            s,
            zoom: 1.0,
            fit_width: true,
            fit_pending: false,
            last_zoom_change: Instant::now(),
            fling: Vec2::ZERO,
            scroll_vel: Vec2::ZERO,
            scroll_vel_t: 0.0,
            flick_start: None,
            scroll_offset: Vec2::ZERO,
            viewport: Rect::NOTHING,
            pending_offset: None,
            current_page: 0,
            page_input: "1".into(),
            textures: HashMap::new(),
            thumbs: HashMap::new(),
            chars: HashMap::new(),
            lines: HashMap::new(),
            line_edit: None,
            fields: HashMap::new(),
            form_edit: None,
            form_menu: None,
            image_tex: HashMap::new(),
            selection: None,
            selected_item: None,
            editing: None,
            edit_focus_pending: false,
            drag: Drag::None,
            ctx_page_point: None,
            search: Search::default(),
            export_dlg: None,
            print_dlg: None,
            job: None,
            password: None,
            pw_dlg: None,
            converting: 0,
            org_scroll: false,
            org_move: false,
            fullscreen: false,
            fullscreen_shown: false,
            pinch_hold: None,
            pinch_armed: None,
            zoom_anim: None,
            clip: None,
            about: false,
            em_factor,
            has_arial,
            status: String::new(),
            error: None,
            title: String::new(),
            is_default: platform::is_default(),
            pending_open: file,
            logo: image::load_from_memory(include_bytes!("../assets/speedypdf-256.png")).ok().map(|i| {
                let i = i.to_rgba8();
                let ci = ColorImage::from_rgba_unmultiplied([i.width() as usize, i.height() as usize], i.as_raw());
                ctx.load_texture("logo", ci, TextureOptions::LINEAR)
            }),
            view: View::Read,
            page_sel: Default::default(),
            page_drag: None,
            grid_thumbs: HashMap::new(),
            merge: None,
            discard_prompt: None,
            keyboard_shown: false,
            keyboard_password: false,
            tabs: vec![None],
            active: 0,
            toolbar_need: 0.0,
            toolbar_need_icons: 0.0,
            save_settings_now: false,
            tab_rects: Vec::new(),
        };
        if let Some(p) = app.pending_open.take() {
            app.open_path(&p);
        }
        app
    }

    // -----------------------------------------------------------------------
    // Dateien

    /// Datei über ihren Pfad öffnen (Kommandozeile, zuletzt geöffnet, Drag & Drop).
    fn open_path(&mut self, path: &Path) {
        platform::open_path(path, Purpose::Open);
    }

    /// Ausgewählte Datei öffnen – bei ungespeicherten Änderungen wird vorher gefragt.
    fn open_picked(&mut self, f: Picked) {
        // Bereits offen? Dann zu diesem Tab wechseln.
        if let Some(loc) = &f.location {
            if let Some(i) = self.tab_with_location(loc) {
                self.switch_tab(i);
                return;
            }
        }
        self.open_bytes(Arc::new(f.bytes), None, f.location.map(PathBuf::from), Some(f.name));
    }

    /// Ausgewählte Dateien öffnen: PDFs je in einem Tab, Bilder zusammen als eine neue PDF,
    /// Word-Dokumente (Windows) werden im Hintergrund umgewandelt.
    fn open_files(&mut self, files: Vec<Picked>) {
        let mut images = Vec::new();
        for f in files {
            if f.bytes.starts_with(b"%PDF") {
                self.open_picked(f);
            } else if pdf::is_image(&f.name, &f.bytes) {
                images.push(f);
            } else if crate::office::is_office(&f.name) {
                self.converting += 1;
                self.status = format!("{} {} …", f.name, t("wird in PDF umgewandelt", "is being converted to PDF"));
                crate::office::start(f.name, f.bytes);
            } else {
                self.open_picked(f);
            }
        }
        if images.is_empty() {
            return;
        }
        let first = images[0].name.clone();
        let stem = first.rsplit_once('.').map(|(s, _)| s.to_string()).unwrap_or(first);
        let n = images.len();
        let list: Vec<(String, Vec<u8>)> = images.into_iter().map(|f| (f.name, f.bytes)).collect();
        match pdf::images_to_pdf(&list) {
            Ok(bytes) => {
                let what = if n == 1 { t("1 Bild", "1 image").to_string() } else { format!("{n} {}", t("Bilder", "images")) };
                self.open_converted(bytes, format!("{stem}.pdf"), format!("{what} {}", t("in PDF umgewandelt – noch nicht gespeichert", "converted to PDF – not saved yet")));
            }
            Err(e) => self.error = Some(format!("{}\n{e}", t("Die Bilder konnten nicht umgewandelt werden:", "The images could not be converted:"))),
        }
    }

    /// Umgewandelte PDF als neuen, noch ungespeicherten Tab öffnen.
    fn open_converted(&mut self, bytes: Vec<u8>, name: String, status: String) {
        self.open_bytes(Arc::new(bytes), None, None, Some(name));
        if self.doc.is_some() && self.password.is_none() {
            self.dirty = true;
            self.status = status;
        }
    }

    /// Dateiauswahl „In PDF umwandeln“ (Bilder, unter Windows auch Word).
    pub(super) fn dialog_convert(&mut self) {
        let dir = self.doc_dir();
        platform::pick(Purpose::Convert, true, dir.as_deref());
    }

    // -----------------------------------------------------------------------
    // Tabs

    fn stash(&mut self) -> TabState {
        self.finish_editing();
        self.drag = Drag::None;
        self.page_drag = None;
        let t = TabState {
            doc: self.doc.take(),
            items: std::mem::take(&mut self.items),
            undo: std::mem::take(&mut self.undo),
            redo: std::mem::take(&mut self.redo),
            dirty: self.dirty,
            zoom: self.zoom,
            fit_width: self.fit_width,
            scroll_offset: self.scroll_offset,
            current_page: self.current_page,
            view: self.view,
            page_sel: std::mem::take(&mut self.page_sel),
            selection: self.selection.take(),
            selected_item: self.selected_item.take(),
        };
        self.dirty = false;
        self.textures.clear();
        self.thumbs.clear();
        self.grid_thumbs.clear();
        self.chars.clear();
        self.lines.clear();
        self.line_edit = None;
        self.fields.clear();
        self.form_menu = None;
        self.search.results.clear();
        self.search.done_query.clear();
        t
    }

    fn unstash(&mut self, t: TabState) {
        self.doc = t.doc;
        self.items = t.items;
        self.undo = t.undo;
        self.redo = t.redo;
        self.dirty = t.dirty;
        self.zoom = if t.zoom > 0.0 { t.zoom } else { 1.0 };
        self.fit_width = t.fit_width;
        // „Seitenbreite“-Tabs an die aktuelle Fenstergröße anpassen
        self.fit_pending = t.fit_width;
        self.scroll_offset = t.scroll_offset;
        self.pending_offset = Some(t.scroll_offset);
        self.current_page = t.current_page;
        self.page_input = (t.current_page + 1).to_string();
        self.view = t.view;
        self.page_sel = t.page_sel;
        self.selection = t.selection;
        self.selected_item = t.selected_item;
        self.editing = None;
        self.last_zoom_change = Instant::now();
    }

    fn switch_tab(&mut self, i: usize) {
        if i == self.active || i >= self.tabs.len() {
            return;
        }
        let cur = self.stash();
        self.tabs[self.active] = Some(cur);
        let t = self.tabs[i].take().unwrap_or_default();
        self.unstash(t);
        self.active = i;
    }

    /// Neuen, leeren Tab anlegen und aktivieren (außer der aktuelle ist noch leer).
    fn new_tab(&mut self) {
        if self.doc.is_none() {
            return;
        }
        let cur = self.stash();
        self.tabs[self.active] = Some(cur);
        self.tabs.push(None);
        self.active = self.tabs.len() - 1;
        self.unstash(TabState { zoom: 1.0, fit_width: true, ..Default::default() });
    }

    /// Tab schließen (bei ungespeicherten Änderungen mit Rückfrage).
    fn close_tab(&mut self, i: usize) {
        self.switch_tab(i);
        self.guarded(|app| {
            app.dirty = false;
            if app.tabs.len() <= 1 {
                app.doc = None;
                app.reset_doc_state();
                return;
            }
            app.stash();
            app.tabs.remove(app.active);
            let next = app.active.min(app.tabs.len() - 1);
            let t = app.tabs[next].take().unwrap_or_default();
            app.active = next;
            app.unstash(t);
        });
    }

    /// (Name, geändert) für jeden Tab.
    fn tab_infos(&self) -> Vec<(String, bool)> {
        let untitled = || t("Unbenannt", "Untitled").to_string();
        (0..self.tabs.len())
            .map(|i| {
                if i == self.active {
                    (self.doc.as_ref().and_then(|d| d.name.clone()).unwrap_or_else(untitled), self.dirty)
                } else {
                    let tb = self.tabs[i].as_ref();
                    (tb.and_then(|t| t.doc.as_ref()).and_then(|d| d.name.clone()).unwrap_or_else(untitled), tb.is_some_and(|t| t.dirty))
                }
            })
            .collect()
    }

    fn tab_with_location(&self, loc: &str) -> Option<usize> {
        (0..self.tabs.len()).find(|&i| {
            let d = if i == self.active { self.doc.as_ref() } else { self.tabs[i].as_ref().and_then(|t| t.doc.as_ref()) };
            d.and_then(|d| d.path.as_ref()).is_some_and(|p| p.to_string_lossy().eq_ignore_ascii_case(loc))
        })
    }

    /// Alle offenen Tabs als PDF (inkl. Bearbeitungen) – für das Zusammenfügen.
    fn tab_pdfs(&self) -> Vec<Picked> {
        let mut out = Vec::new();
        for i in 0..self.tabs.len() {
            let (doc, items) = if i == self.active {
                (self.doc.as_ref(), self.items.as_slice())
            } else {
                match self.tabs[i].as_ref() {
                    Some(t) => (t.doc.as_ref(), t.items.as_slice()),
                    None => (None, &[][..]),
                }
            };
            let Some(doc) = doc else { continue };
            let bytes = self.output_bytes_for(doc, items).and_then(|b| {
                if doc.encrypted { pdf::unlocked(b, doc.password.as_deref()) } else { Ok(b) }
            });
            if let Ok(bytes) = bytes {
                out.push(Picked {
                    name: doc.name.clone().unwrap_or_else(|| t("Unbenannt", "Untitled").into()),
                    location: doc.path.as_ref().map(|p| p.display().to_string()),
                    bytes,
                });
            }
        }
        out
    }

    /// Seiten des aktiven Tabs in einen anderen Tab verschieben/kopieren.
    /// `target`: Index des Ziel-Tabs, `None` = neuer Tab. Elemente auf den Seiten wandern mit.
    pub(super) fn transfer_pages(&mut self, target: Option<usize>, pages: Vec<usize>, mv: bool) {
        let Some(doc) = &self.doc else { return };
        let mut pages = pages;
        pages.sort_unstable();
        pages.dedup();
        pages.retain(|&p| p < doc.page_count());
        if pages.is_empty() || target == Some(self.active) {
            return;
        }
        if mv && pages.len() >= doc.page_count() {
            self.error = Some(t(
                "Es können nicht alle Seiten verschoben werden – mindestens eine muss bleiben. Kopiere sie stattdessen.",
                "Not all pages can be moved – at least one has to stay. Copy them instead.",
            ).into());
            return;
        }
        self.finish_editing();
        let doc = self.doc.as_ref().unwrap();
        let (src, src_pw) = (doc.bytes.clone(), doc.password.clone());
        let src_name = doc.name.clone().unwrap_or_else(|| t("Unbenannt", "Untitled").into());
        // mitwandernde Elemente: k-te ausgewählte Seite → Ziel at + k
        let carried: Vec<(usize, Item)> = self
            .items
            .iter()
            .filter_map(|it| pages.iter().position(|&p| p == it.page).map(|k| (k, it.clone())))
            .collect();
        let count = pages.len();
        let target_name;
        match target {
            Some(ti) => {
                let Some(Some(tab)) = self.tabs.get_mut(ti) else { return };
                let Some(tdoc) = tab.doc.as_mut() else { return };
                let snap = Snapshot { bytes: tdoc.bytes.clone(), password: tdoc.password.clone(), items: tab.items.clone() };
                let at = tdoc.page_count();
                if let Err(e) = tdoc.import_pages(&src, src_pw.as_deref(), &pages, at) {
                    self.error = Some(e);
                    return;
                }
                tab.undo.push(snap);
                if tab.undo.len() > MAX_UNDO {
                    tab.undo.remove(0);
                }
                tab.redo.clear();
                tab.dirty = true;
                tab.items.extend(carried.into_iter().map(|(k, mut it)| {
                    it.page = at + k;
                    it
                }));
                target_name = tdoc.name.clone().unwrap_or_else(|| t("Unbenannt", "Untitled").into());
            }
            None => {
                let bytes = match pdf::extract_pages(&src, src_pw.as_deref(), &pages) {
                    Ok(b) => b,
                    Err(e) => {
                        self.error = Some(e);
                        return;
                    }
                };
                let stem = src_name.strip_suffix(".pdf").or_else(|| src_name.strip_suffix(".PDF")).unwrap_or(&src_name).to_string();
                target_name = format!("{stem} – {}.pdf", t("Auszug", "extract"));
                let mut new_doc = match Document::open(Arc::new(bytes), None, None) {
                    Ok(d) => d,
                    Err(_) => return,
                };
                new_doc.name = Some(target_name.clone());
                let items = carried
                    .into_iter()
                    .map(|(k, mut it)| {
                        it.page = k;
                        it
                    })
                    .collect();
                self.tabs.push(Some(TabState { doc: Some(new_doc), items, dirty: true, zoom: 1.0, fit_width: true, ..Default::default() }));
            }
        }
        if mv {
            self.page_op(PageOp::Delete(pages));
            self.page_sel.clear();
        }
        let what = if count == 1 { t("1 Seite", "1 page").to_string() } else { format!("{count} {}", t("Seiten", "pages")) };
        let verb = if mv { t("verschoben nach", "moved to") } else { t("kopiert nach", "copied to") };
        let (q1, q2) = (t("\u{201E}", "\u{201C}"), t("\u{201C}", "\u{201D}"));
        self.status = format!("{what} {verb} {q1}{target_name}{q2}");
    }

    /// Andere Tabs mit Dokument: (Index, Name)
    pub(super) fn other_tabs(&self) -> Vec<(usize, String)> {
        self.tab_infos()
            .into_iter()
            .enumerate()
            .filter(|(i, _)| *i != self.active && self.tabs[*i].as_ref().is_some_and(|t| t.doc.is_some()))
            .map(|(i, (name, _))| (i, name))
            .collect()
    }

    fn open_bytes(&mut self, bytes: Arc<Vec<u8>>, password: Option<String>, path: Option<PathBuf>, name: Option<String>) {
        match Document::open(bytes.clone(), password.clone(), path.clone()) {
            Ok(mut d) => {
                self.new_tab();
                if name.is_some() {
                    d.name = name;
                }
                if let Some(p) = &path {
                    self.add_recent(p);
                }
                self.doc = Some(d);
                self.reset_doc_state();
                self.password = None;
                self.status = t("Dokument geöffnet", "Document opened").into();
            }
            Err(LoadError::NeedsPassword) => {
                self.password = Some(PasswordPrompt { path, name, bytes, input: String::new(), wrong: password.is_some() });
            }
            Err(LoadError::Other(e)) => {
                let n = name.or_else(|| path.map(|p| p.display().to_string())).unwrap_or_default();
                self.error = Some(format!("{n}\n{}\n({e})", t("ist keine gültige PDF-Datei oder beschädigt.", "is not a valid PDF file or is damaged.")));
            }
        }
    }

    fn reset_doc_state(&mut self) {
        self.items.clear();
        self.undo.clear();
        self.redo.clear();
        self.dirty = false;
        self.clear_caches();
        self.selected_item = None;
        self.editing = None;
        self.form_edit = None;
        self.form_menu = None;
        self.drag = Drag::None;
        self.current_page = 0;
        self.page_input = "1".into();
        self.fit_width = true;
        self.fit_pending = true;
        self.pending_offset = Some(Vec2::ZERO);
        self.search.results.clear();
        self.search.done_query.clear();
        self.view = View::Read;
    }

    fn clear_caches(&mut self) {
        self.textures.clear();
        self.thumbs.clear();
        self.grid_thumbs.clear();
        self.page_sel.clear();
        self.chars.clear();
        self.lines.clear();
        self.fields.clear();
        self.selection = None;
        self.search.done_query.clear();
        self.search.results.clear();
    }

    fn add_recent(&mut self, p: &Path) {
        let s = p.display().to_string();
        if s.starts_with("content:") {
            return;
        }
        self.s.recent.retain(|r| !r.eq_ignore_ascii_case(&s));
        self.s.recent.insert(0, s);
        self.s.recent.truncate(10);
    }

    /// Ordner des aktuellen Dokuments (für Dialoge).
    fn doc_dir(&self) -> Option<PathBuf> {
        let p = self.doc.as_ref()?.path.as_ref()?;
        if p.to_string_lossy().starts_with("content:") {
            return None;
        }
        p.parent().map(|d| d.to_path_buf())
    }

    fn dialog_open(&mut self) {
        let dir = self.doc_dir();
        platform::pick(Purpose::Open, true, dir.as_deref());
    }

    /// Führt `f` aus – bei ungespeicherten Änderungen erst nach Rückfrage.
    fn guarded(&mut self, f: impl FnOnce(&mut SpeedyApp) + 'static) {
        if !self.dirty || self.doc.is_none() {
            f(self);
            return;
        }
        #[cfg(not(mobile))]
        if self.confirm_discard() {
            f(self);
        }
        #[cfg(mobile)]
        {
            self.discard_prompt = Some(Box::new(f));
        }
    }

    /// Fragt bei ungespeicherten Änderungen nach (Windows, synchron). `true` = fortfahren.
    #[cfg(not(mobile))]
    fn confirm_discard(&mut self) -> bool {
        if !self.dirty || self.doc.is_none() {
            return true;
        }
        match platform::ask_save_changes() {
            Some(true) => self.save(false),
            Some(false) => true,
            None => false,
        }
    }

    fn file_stem(&self) -> String {
        self.doc
            .as_ref()
            .and_then(|d| d.name.as_ref())
            .map(|n| n.strip_suffix(".pdf").or_else(|| n.strip_suffix(".PDF")).unwrap_or(n).to_string())
            .unwrap_or_else(|| t("Dokument", "Document").into())
    }

    /// Speichert; `as_new` erzwingt „Speichern unter“. `true`, wenn sofort gespeichert wurde.
    fn save(&mut self, as_new: bool) -> bool {
        // laufende Eingaben (Textzeile, Formularfeld) zuerst übernehmen
        self.finish_line_edit(true);
        self.finish_form_edit(true);
        let Some(doc) = &self.doc else { return false };
        let location = doc.path.as_ref().map(|p| p.display().to_string());
        let name = doc.name.clone().unwrap_or_default();
        let bytes = match self.output_bytes() {
            Ok(b) => b,
            Err(e) => {
                self.error = Some(format!("{}\n{e}", t("Speichern fehlgeschlagen:", "Saving failed:")));
                return false;
            }
        };
        match (location, as_new) {
            (Some(loc), false) => match platform::write(&loc, &bytes) {
                Ok(()) => {
                    self.mark_saved(loc, name);
                    true
                }
                Err(e) => {
                    self.error = Some(e);
                    false
                }
            },
            _ => {
                let dir = self.doc_dir();
                match platform::save_as(&format!("{}.pdf", self.file_stem()), dir.as_deref(), bytes) {
                    Some((loc, name)) => {
                        self.mark_saved(loc, name);
                        true
                    }
                    None => false,
                }
            }
        }
    }

    fn mark_saved(&mut self, location: String, name: String) {
        let path = PathBuf::from(&location);
        if let Some(d) = &mut self.doc {
            d.path = Some(path.clone());
            if !name.is_empty() {
                d.name = Some(name.clone());
            }
        }
        self.add_recent(&path);
        self.dirty = false;
        self.status = format!("{} {}", t("Gespeichert:", "Saved:"), if name.is_empty() { location } else { name });
    }

    /// Ereignisse der Plattform (Dateiauswahl, Speichern, Meldungen) verarbeiten.
    fn handle_platform_events(&mut self) {
        for ev in platform::poll() {
            match ev {
                PlatformEvent::Picked { purpose, files } => match purpose {
                    Purpose::Open | Purpose::Convert => self.open_files(files),
                    Purpose::MergeAdd => {
                        let entries = files.into_iter().map(|file| MergeEntry { file, include: true, from_tab: false });
                        if let Some(m) = &mut self.merge {
                            m.files.extend(entries);
                        } else {
                            self.merge = Some(MergeDlg { files: entries.collect(), sel: None });
                        }
                    }
                    Purpose::InsertPdf(at) => {
                        if let Some(f) = files.into_iter().next() {
                            self.page_op(PageOp::InsertPdfBytes(at, f.bytes));
                        }
                    }
                    Purpose::InsertImage => {
                        for f in files {
                            match image::load_from_memory(&f.bytes) {
                                Ok(img) => {
                                    let target = self.paste_target(None);
                                    self.add_image(img.to_rgba8(), target);
                                }
                                Err(e) => self.error = Some(format!("{}\n{e}", t("Das Bild konnte nicht geladen werden:", "The image could not be loaded:"))),
                            }
                        }
                    }
                },
                PlatformEvent::Saved { location, name } => self.mark_saved(location, name),
                PlatformEvent::Message(m) => self.error = Some(m),
                PlatformEvent::Converted { name, source, result } => {
                    self.converting = self.converting.saturating_sub(1);
                    match result {
                        Ok(bytes) => self.open_converted(bytes, name, format!("{source} {}", t("in PDF umgewandelt – noch nicht gespeichert", "converted to PDF – not saved yet"))),
                        Err(e) => self.error = Some(format!("{source}\n{e}")),
                    }
                }
                PlatformEvent::Focus => CTX.with(|c| {
                    if let Some(ctx) = c.borrow().as_ref() {
                        // Wiederherstellen erledigt `winsys::bring_to_front` (behält „maximiert“ bei)
                        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                    }
                }),
                // Läuft über die normale Schliessen-Abfrage (ungespeicherte Änderungen)
                PlatformEvent::Quit => CTX.with(|c| {
                    if let Some(ctx) = c.borrow().as_ref() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                }),
            }
        }
    }

    /// Erzeugt die PDF mit allen Elementen.
    fn output_bytes(&self) -> Result<Vec<u8>, String> {
        let doc = self.doc.as_ref().ok_or(t("Kein Dokument", "No document"))?;
        self.output_bytes_for(doc, &self.items)
    }

    /// PDF eines beliebigen Tabs (Dokument + Elemente) erzeugen.
    fn output_bytes_for(&self, doc: &Document, items: &[Item]) -> Result<Vec<u8>, String> {
        let outs = self.build_outs(items);
        pdf::build_output(&doc.bytes, doc.password.as_deref(), &outs)
    }

    fn text_family(&self, bold: bool) -> FontFamily {
        if self.has_arial {
            FontFamily::Name(if bold { "arialbd".into() } else { "arial".into() })
        } else {
            FontFamily::Proportional
        }
    }

    fn build_outs(&self, items: &[Item]) -> Vec<Out> {
        let mut outs = Vec::new();
        for it in items {
            let page = it.page;
            match &it.kind {
                Kind::Highlight { rects, color } => {
                    for r in rects {
                        outs.push(Out::Poly {
                            page,
                            pts: vec![r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()],
                            fill: *color,
                            multiply: true,
                        });
                    }
                }
                Kind::Whiteout { rect } => outs.push(Out::Poly {
                    page,
                    pts: vec![rect.left_top(), rect.right_top(), rect.right_bottom(), rect.left_bottom()],
                    fill: Color32::WHITE,
                    multiply: false,
                }),
                Kind::Ink { points, color, width } => {
                    outs.push(Out::Ink { page, pts: points.clone(), color: *color, width: *width })
                }
                Kind::Image { rect, img } => outs.push(Out::Image { page, rect: *rect, img: img.clone() }),
                Kind::Text { pos, text, size, color, bold } => {
                    let galley = self.layout_text(text, *size, *color, *bold);
                    // Wortweise schreiben: so entstehen keine Leerzeichen-Glyphen, und
                    // die Positionen entsprechen exakt der Anzeige.
                    for row in &galley.rows {
                        let glyphs = &row.row.glyphs;
                        let mut i = 0;
                        while i < glyphs.len() {
                            if glyphs[i].chr.is_whitespace() {
                                i += 1;
                                continue;
                            }
                            let start = i;
                            while i < glyphs.len() && !glyphs[i].chr.is_whitespace() {
                                i += 1;
                            }
                            let word: String = glyphs[start..i].iter().map(|g| g.chr).collect();
                            let baseline = *pos + row.pos.to_vec2() + glyphs[start].pos.to_vec2();
                            outs.push(Out::TextLine {
                                page,
                                text: word,
                                baseline,
                                size: *size * self.em_factor,
                                color: *color,
                                bold: *bold,
                            });
                        }
                    }
                }
            }
        }
        outs
    }

    fn layout_text(&self, text: &str, size: f32, color: Color32, bold: bool) -> Arc<egui::Galley> {
        let fam = self.text_family(bold);
        let t = if text.is_empty() { " ".to_string() } else { text.to_string() };
        self.ctx_fonts(|f| f.layout_no_wrap(t, FontId::new(size, fam), color))
    }

    fn ctx_fonts<R>(&self, f: impl FnOnce(&mut egui::epaint::text::FontsView<'_>) -> R) -> R {
        CTX.with(|c| c.borrow().as_ref().expect("ctx").fonts_mut(f))
    }

    // -----------------------------------------------------------------------
    // Undo

    fn push_undo(&mut self) {
        if let Some(d) = &self.doc {
            self.undo.push(Snapshot { bytes: d.bytes.clone(), password: d.password.clone(), items: self.items.clone() });
            if self.undo.len() > MAX_UNDO {
                self.undo.remove(0);
            }
            self.redo.clear();
            self.dirty = true;
        }
    }

    fn restore(&mut self, from_undo: bool) {
        let Some(d) = &mut self.doc else { return };
        let snap = if from_undo { self.undo.pop() } else { self.redo.pop() };
        let Some(snap) = snap else { return };
        let cur = Snapshot { bytes: d.bytes.clone(), password: d.password.clone(), items: std::mem::take(&mut self.items) };
        if from_undo {
            self.redo.push(cur);
        } else {
            self.undo.push(cur);
        }
        if !Arc::ptr_eq(&snap.bytes, &d.bytes) || snap.password != d.password {
            if let Err(e) = d.set_bytes_with_password(snap.bytes, snap.password) {
                self.error = Some(e);
            }
            self.clear_caches();
        }
        self.items = snap.items;
        self.selected_item = None;
        self.editing = None;
        self.line_edit = None;
        self.form_edit = None;
        self.form_menu = None;
        self.dirty = true;
    }

    // -----------------------------------------------------------------------
    // Seiten

    fn page_op(&mut self, op: PageOp) {
        let Some(doc) = &mut self.doc else { return };
        let snap = Snapshot { bytes: doc.bytes.clone(), password: doc.password.clone(), items: self.items.clone() };
        // Seitenzahl und -reihenfolge bleiben gleich: Auswahl behalten (z. B. zweimal drehen = 180°)
        let keep_sel = matches!(op, PageOp::Rotate(..) | PageOp::EditText(..) | PageOp::FillField(..) | PageOp::Password(_));
        let res: Result<(), String> = match op {
            PageOp::Rotate(pages, cw) => {
                let old = doc.pages.clone();
                doc.rotate_pages(&pages, cw).map(|_| {
                    for &i in &pages {
                        let (o, n) = (old[i], doc.pages[i]);
                        for it in self.items.iter_mut().filter(|it| it.page == i) {
                            it.map_points(|p| n.to_disp.apply(o.to_pdf.apply(p)));
                        }
                    }
                })
            }
            PageOp::Delete(mut pages) => {
                pages.sort_unstable();
                pages.dedup();
                if pages.len() >= doc.page_count() {
                    Err(t("Die letzte Seite kann nicht gelöscht werden.", "The last page cannot be deleted.").to_string())
                } else {
                    let mut r = Ok(());
                    for &i in pages.iter().rev() {
                        r = doc.delete_page(i);
                        if r.is_err() {
                            break;
                        }
                        self.items.retain(|it| it.page != i);
                        for it in &mut self.items {
                            if it.page > i {
                                it.page -= 1;
                            }
                        }
                    }
                    r
                }
            }
            PageOp::Reorder(order) => doc.reorder(&order).map(|_| {
                for it in &mut self.items {
                    if let Some(k) = order.iter().position(|&o| o == it.page) {
                        it.page = k;
                    }
                }
            }),
            PageOp::InsertPdf(at) => {
                platform::pick(Purpose::InsertPdf(at), false, None);
                return;
            }
            PageOp::InsertPdfBytes(at, other) => doc.insert_pdf(&other, at).map(|n| {
                for it in &mut self.items {
                    if it.page >= at {
                        it.page += n;
                    }
                }
            }),
            PageOp::InsertBlank(at) => doc.insert_blank(at).map(|_| {
                for it in &mut self.items {
                    if it.page >= at {
                        it.page += 1;
                    }
                }
            }),
            PageOp::EditText(page, objs, text) => doc.replace_text(page, &objs, &text),
            PageOp::FillField(page, annot, change) => doc.fill_field(page, annot, &change),
            PageOp::Password(pw) => {
                let removing = pw.is_none();
                doc.set_password(pw).map(|_| {
                    self.status = if removing {
                        t("Passwortschutz entfernt – wird beim Speichern übernommen", "Password removed – applied when you save")
                    } else {
                        t("Passwort gesetzt – wird beim Speichern übernommen", "Password set – applied when you save")
                    }
                    .into();
                })
            }
        };
        match res {
            Ok(()) => {
                self.undo.push(snap);
                self.redo.clear();
                self.dirty = true;
                let sel = std::mem::take(&mut self.page_sel);
                self.clear_caches();
                if keep_sel {
                    self.page_sel = sel;
                }
                self.selected_item = None;
                self.editing = None;
                let n = self.doc.as_ref().map(|d| d.page_count()).unwrap_or(1);
                self.current_page = self.current_page.min(n.saturating_sub(1));
            }
            Err(e) => self.error = Some(e),
        }
    }

    // -----------------------------------------------------------------------
    // Hilfen

    fn page_lines(&mut self, i: usize) -> Arc<Vec<pdf::TextLine>> {
        if let Some(c) = self.lines.get(&i) {
            return c.clone();
        }
        let c = match &self.doc {
            Some(d) if i < d.page_count() => Arc::new(pdf::text_lines(&d.doc, i, &d.pages[i])),
            _ => Arc::new(Vec::new()),
        };
        self.lines.insert(i, c.clone());
        c
    }

    /// Textzeile unter einem Punkt (kleinste zuerst, falls sich Zeilen überlappen).
    fn line_at(&mut self, page: usize, p: Pos2) -> Option<pdf::TextLine> {
        let tol = if platform::TOUCH { 6.0 / self.zoom } else { 1.5 };
        self.page_lines(page)
            .iter()
            .filter(|l| l.rect.expand(tol).contains(p))
            .min_by(|a, b| a.rect.area().total_cmp(&b.rect.area()))
            .cloned()
    }

    fn start_line_edit(&mut self, page: usize, p: Pos2) {
        match self.line_at(page, p) {
            Some(line) => {
                self.status.clear();
                self.line_edit = Some(LineEdit { page, text: line.text.clone(), line, focus: true });
            }
            None => {
                self.status = if self.page_lines(page).is_empty() {
                    t(
                        "Auf dieser Seite gibt es keinen änderbaren Text (z. B. gescannte Seite).",
                        "There is no editable text on this page (e.g. a scanned page).",
                    )
                } else {
                    t("Hier ist kein Text – auf eine umrahmte Zeile tippen.", "No text here – tap one of the outlined lines.")
                }
                .into();
            }
        }
    }

    /// Zeilenbearbeitung beenden; `apply` = Änderung in die PDF schreiben.
    fn finish_line_edit(&mut self, apply: bool) {
        let Some(le) = self.line_edit.take() else { return };
        let text = le.text.trim_end().to_string();
        if apply && text != le.line.text {
            self.page_op(PageOp::EditText(le.page, le.line.objs, text));
        }
    }

    fn page_fields(&mut self, i: usize) -> Arc<Vec<Field>> {
        if let Some(c) = self.fields.get(&i) {
            return c.clone();
        }
        let c = Arc::new(self.doc.as_ref().map(|d| forms::fields_of(d, i)).unwrap_or_default());
        self.fields.insert(i, c.clone());
        c
    }

    /// Formularfeld unter einem Punkt (kleinstes zuerst).
    fn field_at(&mut self, page: usize, p: Pos2) -> Option<Field> {
        let tol = if platform::TOUCH { 4.0 / self.zoom } else { 0.0 };
        self.page_fields(page)
            .iter()
            .filter(|f| f.rect.expand(tol).contains(p))
            .min_by(|a, b| a.rect.area().total_cmp(&b.rect.area()))
            .cloned()
    }

    /// Klick auf ein Formularfeld: Text eingeben, umschalten oder Auswahl öffnen.
    fn activate_field(&mut self, page: usize, field: Field) {
        self.selected_item = None;
        self.selection = None;
        match &field.kind {
            FieldKind::Text { .. } => {
                self.form_edit = Some(FormEdit { page, text: field.value.clone(), field, focus: true });
            }
            FieldKind::Check { .. } => self.page_op(PageOp::FillField(page, field.annot, Change::Click)),
            FieldKind::Radio { checked } => {
                if !checked {
                    self.page_op(PageOp::FillField(page, field.annot, Change::Click));
                }
            }
            FieldKind::Choice { options, .. } => {
                if !options.is_empty() {
                    self.form_menu = Some(FormMenu { page, field });
                }
            }
        }
    }

    /// Eingabe in ein Formular-Textfeld beenden; `apply` = Wert in die PDF schreiben.
    /// Gibt Seite und Widget-Index des Felds zurück.
    fn finish_form_edit(&mut self, apply: bool) -> Option<(usize, usize)> {
        let fe = self.form_edit.take()?;
        if apply && fe.text != fe.field.value {
            self.page_op(PageOp::FillField(fe.page, fe.field.annot, Change::Text(fe.text)));
        }
        Some((fe.page, fe.field.annot))
    }

    /// Nächstes (bzw. vorheriges) Textfeld nach dem Feld `annot` auf Seite `page` – auch auf
    /// den folgenden (bzw. vorherigen) Seiten.
    fn next_text_field(&mut self, page: usize, annot: usize, back: bool) -> Option<(usize, Field)> {
        let n = self.doc.as_ref().map(|d| d.page_count()).unwrap_or(0);
        let order: Vec<usize> = if back { (0..=page).rev().collect() } else { (page..n).collect() };
        for pi in order {
            let fs = self.page_fields(pi);
            let mut it: Vec<&Field> = fs.iter().filter(|f| f.is_text()).collect();
            if back {
                it.reverse();
            }
            let hit = it.into_iter().find(|f| pi != page || if back { f.annot < annot } else { f.annot > annot });
            if let Some(f) = hit {
                return Some((pi, f.clone()));
            }
        }
        None
    }

    fn page_chars(&mut self, i: usize) -> Arc<Vec<PageChar>> {
        if let Some(c) = self.chars.get(&i) {
            return c.clone();
        }
        let c = match &self.doc {
            Some(d) if i < d.page_count() => Arc::new(pdf::page_chars(&d.doc, i, &d.pages[i])),
            _ => Arc::new(Vec::new()),
        };
        self.chars.insert(i, c.clone());
        c
    }

    fn selected_text(&mut self) -> Option<String> {
        let sel = self.selection?;
        let chars = self.page_chars(sel.page);
        let (a, b) = sel.range();
        if chars.is_empty() || a >= chars.len() {
            return None;
        }
        let s: String = chars[a..=b.min(chars.len() - 1)].iter().map(|c| c.text.as_str()).collect();
        let s = s.replace("\r\n", "\n").replace('\r', "\n").replace(['\u{2}', '\u{fffe}'], "").replace('\u{a0}', " ");
        Some(s)
    }

    /// Rechtecke der Auswahl, zu Zeilen zusammengefasst.
    fn runs(chars: &[PageChar], a: usize, b: usize) -> Vec<Rect> {
        let mut runs: Vec<Rect> = Vec::new();
        for c in chars.iter().take(b + 1).skip(a) {
            if !c.rect.is_positive() {
                continue;
            }
            if let Some(last) = runs.last_mut() {
                let overlap = (last.max.y.min(c.rect.max.y) - last.min.y.max(c.rect.min.y)).max(0.0);
                let same_line = overlap > 0.5 * c.rect.height().min(last.height());
                if same_line && c.rect.min.x >= last.min.x - 2.0 && c.rect.min.x - last.max.x < c.rect.height() * 1.5 {
                    *last = last.union(c.rect);
                    continue;
                }
            }
            runs.push(c.rect);
        }
        runs
    }

    fn char_at(chars: &[PageChar], p: Pos2, max_dist: f32) -> Option<usize> {
        let mut best = None;
        let mut best_d = f32::INFINITY;
        for (i, c) in chars.iter().enumerate() {
            if !c.rect.is_positive() {
                continue;
            }
            if c.rect.expand(0.5).contains(p) {
                return Some(i);
            }
            let dx = (c.rect.min.x - p.x).max(p.x - c.rect.max.x).max(0.0);
            let dy = (c.rect.min.y - p.y).max(p.y - c.rect.max.y).max(0.0);
            let d = dx + dy * 4.0;
            if d < best_d {
                best_d = d;
                best = Some(i);
            }
        }
        if best_d <= max_dist {
            best
        } else {
            None
        }
    }

    fn text_size_of(&self, it: &Item) -> Option<Vec2> {
        if let Kind::Text { text, size, color, bold, .. } = &it.kind {
            Some(self.layout_text(text, *size, *color, *bold).size())
        } else {
            None
        }
    }

    fn item_bounds(&self, it: &Item) -> Rect {
        it.bounds(self.text_size_of(it))
    }

    fn item_at(&self, page: usize, p: Pos2) -> Option<u64> {
        let tol = 4.0 / self.zoom;
        for it in self.items.iter().rev().filter(|it| it.page == page) {
            let hit = match &it.kind {
                Kind::Highlight { rects, .. } => rects.iter().any(|r| r.expand(tol).contains(p)),
                Kind::Ink { points, width, .. } => {
                    let lim = width / 2.0 + tol;
                    points.windows(2).any(|w| dist_to_segment(p, w[0], w[1]) <= lim)
                        || points.first().is_some_and(|q| q.distance(p) <= lim)
                }
                _ => self.item_bounds(it).expand(tol).contains(p),
            };
            if hit {
                return Some(it.id);
            }
        }
        None
    }

    fn item_mut(&mut self, id: u64) -> Option<&mut Item> {
        self.items.iter_mut().find(|it| it.id == id)
    }

    fn item(&self, id: u64) -> Option<&Item> {
        self.items.iter().find(|it| it.id == id)
    }

    fn delete_item(&mut self, id: u64) {
        self.push_undo();
        self.items.retain(|it| it.id != id);
        if self.selected_item == Some(id) {
            self.selected_item = None;
        }
        if self.editing == Some(id) {
            self.editing = None;
        }
    }

    fn finish_editing(&mut self) {
        self.finish_line_edit(true);
        self.finish_form_edit(true);
        if let Some(id) = self.editing.take() {
            if let Some(Item { kind: Kind::Text { text, .. }, .. }) = self.item(id) {
                if text.trim().is_empty() {
                    self.items.retain(|it| it.id != id);
                    self.selected_item = None;
                }
            }
        }
    }

    fn color_hl(&self) -> Color32 {
        HIGHLIGHT_COLORS[self.s.hl_color.min(HIGHLIGHT_COLORS.len() - 1)].1
    }
    fn color_ink(&self) -> Color32 {
        INK_COLORS[self.s.ink_color.min(INK_COLORS.len() - 1)].1
    }
    fn color_text(&self) -> Color32 {
        INK_COLORS[self.s.text_color.min(INK_COLORS.len() - 1)].1
    }

    /// Ziel für eingefügte Elemente: Mausposition auf einer Seite oder Mitte der aktuellen Seite.
    fn paste_target(&self, hover: Option<(usize, Pos2)>) -> (usize, Pos2) {
        if let Some(h) = hover {
            return h;
        }
        let p = self.current_page;
        let size = self.doc.as_ref().and_then(|d| d.pages.get(p)).map(|i| i.size).unwrap_or(vec2(595.0, 842.0));
        (p, pos2(size.x / 2.0, size.y / 3.0))
    }

    fn add_image(&mut self, rgba: image::RgbaImage, target: (usize, Pos2)) {
        let Some(doc) = &self.doc else { return };
        let (page, p) = target;
        let psize = doc.pages.get(page).map(|i| i.size).unwrap_or(vec2(595.0, 842.0));
        let (w, h) = (rgba.width() as f32 * 0.75, rgba.height() as f32 * 0.75);
        let s = (psize.x * 0.6 / w).min(psize.y * 0.6 / h).min(1.0);
        let size = vec2(w * s, h * s);
        let mut rect = Rect::from_center_size(p, size);
        rect = rect.translate(vec2((-rect.min.x).max(0.0), (-rect.min.y).max(0.0)));
        let img = Arc::new(ImageData { id: new_id(), rgba });
        self.push_undo();
        let id = new_id();
        self.items.push(Item { id, page, kind: Kind::Image { rect, img } });
        self.selected_item = Some(id);
        self.tool = Tool::Select;
    }

    fn insert_image_dialog(&mut self) {
        if self.doc.is_none() {
            return;
        }
        platform::pick(Purpose::InsertImage, false, None);
    }

    fn insert_image_file(&mut self, p: &Path, target: Option<(usize, Pos2)>) {
        match image::open(p) {
            Ok(img) => {
                let t = target.unwrap_or_else(|| self.paste_target(None));
                self.add_image(img.to_rgba8(), t)
            }
            Err(e) => self.error = Some(format!("{}\n{e}", t("Das Bild konnte nicht geladen werden:", "The image could not be loaded:"))),
        }
    }

    fn add_text_item(&mut self, page: usize, pos: Pos2, text: String, edit: bool) -> u64 {
        self.push_undo();
        let id = new_id();
        self.items.push(Item {
            id,
            page,
            kind: Kind::Text { pos, text, size: self.s.text_size, color: self.color_text(), bold: self.s.text_bold },
        });
        self.selected_item = Some(id);
        if edit {
            self.editing = Some(id);
            self.edit_focus_pending = true;
        }
        id
    }

    fn copy_item(&mut self, ctx: &egui::Context, id: u64) {
        let Some(it) = self.item(id).cloned() else { return };
        match &it.kind {
            Kind::Text { text, .. } => platform::copy_text(ctx, text.clone()),
            Kind::Image { img, .. } => {
                let ci = ColorImage::from_rgba_unmultiplied(
                    [img.rgba.width() as usize, img.rgba.height() as usize],
                    img.rgba.as_raw(),
                );
                platform::copy_image(ctx, ci);
            }
            _ => platform::copy_text(ctx, ITEM_MARKER.to_string()),
        }
        self.clip = Some(Clip::Item(it));
        self.status = t("Element kopiert", "Element copied").into();
    }

    fn paste_item(&mut self, mut it: Item, target: Option<(usize, Pos2)>) {
        let b = self.item_bounds(&it);
        it.id = new_id();
        match target {
            Some((page, p)) => {
                it.page = page;
                it.translate(p - b.center());
            }
            None => {
                it.page = self.current_page;
                it.translate(vec2(14.0, 14.0));
            }
        }
        self.push_undo();
        self.selected_item = Some(it.id);
        // Nächstes Einfügen leicht versetzt
        if let Some(Clip::Item(c)) = &mut self.clip {
            if target.is_none() {
                c.translate(vec2(14.0, 14.0));
            }
        }
        self.items.push(it);
        self.tool = Tool::Select;
    }

    fn handle_paste_text(&mut self, text: String, hover: Option<(usize, Pos2)>) {
        if self.doc.is_none() {
            return;
        }
        if let Some(Clip::Item(it)) = &self.clip {
            let matches = match &it.kind {
                Kind::Text { text: t, .. } => t.replace("\r\n", "\n") == text,
                Kind::Image { .. } => false,
                _ => text == ITEM_MARKER,
            };
            if matches {
                let it = it.clone();
                self.paste_item(it, hover);
                return;
            }
        }
        if text == ITEM_MARKER {
            return;
        }
        let (page, p) = self.paste_target(hover);
        self.add_text_item(page, p, text, false);
        self.tool = Tool::Select;
    }

    fn handle_paste_image(&mut self, img: &ColorImage, hover: Option<(usize, Pos2)>) {
        if self.doc.is_none() {
            return;
        }
        if let Some(Clip::Item(it)) = &self.clip {
            if let Kind::Image { img: d, .. } = &it.kind {
                if d.rgba.width() as usize == img.size[0] && d.rgba.height() as usize == img.size[1] {
                    let it = it.clone();
                    self.paste_item(it, hover);
                    return;
                }
            }
        }
        let mut raw = Vec::with_capacity(img.pixels.len() * 4);
        for c in &img.pixels {
            raw.extend_from_slice(&c.to_srgba_unmultiplied());
        }
        if let Some(rgba) = image::RgbaImage::from_raw(img.size[0] as u32, img.size[1] as u32, raw) {
            let t = self.paste_target(hover);
            self.add_image(rgba, t);
        }
    }

    // -----------------------------------------------------------------------
    // Suche

    fn run_search(&mut self) {
        let q: Vec<char> = self.search.query.trim().to_lowercase().chars().collect();
        self.search.results.clear();
        self.search.current = 0;
        self.search.done_query = self.search.query.clone();
        if q.is_empty() {
            return;
        }
        let n = self.doc.as_ref().map(|d| d.page_count()).unwrap_or(0);
        for p in 0..n {
            let chars = self.page_chars(p);
            let lc: Vec<char> = chars
                .iter()
                .map(|c| {
                    let ch = c.text.chars().next().unwrap_or(' ');
                    if ch.is_whitespace() || ch == '\u{2}' || ch == '\u{a0}' {
                        ' '
                    } else {
                        ch.to_lowercase().next().unwrap_or(ch)
                    }
                })
                .collect();
            if lc.len() < q.len() {
                continue;
            }
            let mut i = 0;
            while i + q.len() <= lc.len() {
                if lc[i..i + q.len()] == q[..] {
                    self.search.results.push((p, i, q.len()));
                    i += q.len();
                } else {
                    i += 1;
                }
            }
        }
        // ersten Treffer ab aktueller Seite wählen
        if let Some(k) = self.search.results.iter().position(|r| r.0 >= self.current_page) {
            self.search.current = k;
        }
        self.goto_result();
    }

    fn goto_result(&mut self) {
        if let Some(&(p, a, _)) = self.search.results.get(self.search.current) {
            let chars = self.page_chars(p);
            let y = chars.get(a).map(|c| c.rect.min.y).filter(|y| y.is_finite()).unwrap_or(0.0);
            self.scroll_to(p, y - 80.0 / self.zoom);
        }
    }

    // -----------------------------------------------------------------------
    // Layout / Navigation

    fn layout(&self, avail_w: f32) -> (Vec<Rect>, Vec2) {
        let Some(doc) = &self.doc else { return (Vec::new(), Vec2::ZERO) };
        // Jede Seite wird im sichtbaren Bereich zentriert; nur breitere Seiten ragen
        // hinaus (dann seitlich scrollen).
        let margin = if platform::TOUCH { 6.0 } else { GAP };
        let mut y = GAP;
        let mut total_w = avail_w;
        let mut rects = Vec::with_capacity(doc.pages.len());
        for p in &doc.pages {
            let s = p.size * self.zoom;
            let x = ((avail_w - s.x) / 2.0).max(margin).round();
            total_w = total_w.max(x + s.x + margin);
            rects.push(Rect::from_min_size(pos2(x, y), s));
            y += s.y + GAP;
        }
        (rects, vec2(total_w, y))
    }

    fn scroll_to(&mut self, page: usize, y_in_page: f32) {
        let (rects, _) = self.layout(self.viewport.width());
        if let Some(r) = rects.get(page) {
            let y = (r.min.y + y_in_page.max(0.0) * self.zoom - if y_in_page <= 0.0 { GAP / 2.0 } else { 0.0 }).max(0.0);
            self.pending_offset = Some(vec2(self.scroll_offset.x, y));
            self.current_page = page;
            self.page_input = (page + 1).to_string();
        }
    }

    fn set_zoom(&mut self, z: f32, anchor: Option<Pos2>) {
        let a = anchor.unwrap_or(self.viewport.center());
        self.zoom_pan(z, a, a);
    }

    /// Zoomen und verschieben: Der Inhaltspunkt, der bisher unter `from` lag, landet unter `to`
    /// (Pinch: `from` = alte Fingermitte, `to` = neue). Rechnet über die echte Seitenanordnung,
    /// damit Abstände und Zentrierung nicht zum Wackeln führen.
    fn zoom_pan(&mut self, z: f32, from: Pos2, to: Pos2) {
        let z = z.clamp(MIN_ZOOM, MAX_ZOOM);
        let zoom_changes = (z - self.zoom).abs() >= 1e-4;
        if !zoom_changes && from == to {
            return;
        }
        if !self.viewport.is_finite() || self.viewport.width() <= 0.0 {
            self.zoom = z;
            return;
        }
        let w = self.viewport.width();
        let base = self.pending_offset.unwrap_or(self.scroll_offset);
        let (old_rects, _) = self.layout(w);
        let c = (from - self.viewport.min + base).to_pos2();
        let Some(i) = Self::page_at(&old_rects, c, true) else {
            self.zoom = z;
            return;
        };
        let in_page = (c - old_rects[i].min) / self.zoom;
        if zoom_changes {
            self.zoom = z;
            self.last_zoom_change = Instant::now();
            self.fit_width = false;
        }
        let (new_rects, _) = self.layout(w);
        let c2 = new_rects[i].min + in_page * self.zoom;
        let off = c2.to_vec2() - (to - self.viewport.min);
        self.pending_offset = Some(off.max(Vec2::ZERO));
    }

    /// Doppeltipp (Touch): auf Seitenbreite → hineinzoomen um `at`, sonst zurück zur Seitenbreite.
    fn tap_zoom(&mut self, at: Pos2) {
        let fit = self.fit_zoom(self.viewport.width());
        let at_fit = (self.zoom / fit - 1.0).abs() < 0.05;
        let to = if at_fit { (fit * TAP_ZOOM).min(MAX_ZOOM) } else { fit };
        self.fling = Vec2::ZERO;
        self.zoom_anim = Some(ZoomAnim { from: self.zoom, to, at, to_fit: !at_fit, start: Instant::now() });
    }

    fn fit_zoom(&self, avail_w: f32) -> f32 {
        let Some(d) = &self.doc else { return 1.0 };
        let mut widths: Vec<f32> = d.pages.iter().map(|p| p.size.x).collect();
        widths.sort_by(f32::total_cmp);
        // Desktop: breiteste Seite passt ganz hinein; Handy: typische Seite (Median) füllt die Breite
        let w = if platform::TOUCH { widths.get(widths.len() / 2) } else { widths.last() }.copied().unwrap_or(595.0).max(1.0);
        let margin = if platform::TOUCH { 2.0 * 6.0 } else { 2.0 * GAP + 14.0 };
        ((avail_w - margin) / w).clamp(MIN_ZOOM, MAX_ZOOM)
    }

    fn update_title(&mut self, ctx: &egui::Context) {
        let t = match &self.doc {
            Some(d) => {
                let name = d.name.clone();
                format!("{}{} – SpeedyPDF", name.unwrap_or_else(|| t("Unbenannt", "Untitled").into()), if self.dirty { " •" } else { "" })
            }
            None => "SpeedyPDF".into(),
        };
        if t != self.title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(t.clone()));
            self.title = t;
        }
    }

    // -----------------------------------------------------------------------
    // Export / Druck

    fn start_export(&mut self, dlg: &ExportDlg) {
        let Some(doc) = &self.doc else { return };
        let n = doc.page_count();
        let pages: Vec<usize> = match dlg.mode {
            1 => vec![self.current_page],
            2 => {
                let a = dlg.from.clamp(1, n) - 1;
                let b = dlg.to.clamp(1, n) - 1;
                (a.min(b)..=a.max(b)).collect()
            }
            _ => (0..n).collect(),
        };
        let stem = self.file_stem();
        let single_name = format!("{stem}_{}_{}.{}", t("Seite", "Page"), pages[0] + 1, dlg.fmt.ext());
        let single = (pages.len() == 1).then_some((single_name.as_str(), dlg.fmt.ext()));
        let Some(sink) = platform::export_target(single) else { return };
        let bytes = match self.output_bytes() {
            Ok(b) => b,
            Err(e) => {
                self.error = Some(e);
                return;
            }
        };
        let pw = self.doc.as_ref().and_then(|d| d.password.clone());
        self.job = Some(Job::Export(export::start(bytes, pw, pages, dlg.dpi as f32, dlg.fmt, sink, stem)));
    }

    fn start_print(&mut self) {
        self.finish_line_edit(true);
        self.finish_form_edit(true);
        let Some(doc) = &self.doc else { return };
        if self.job.is_some() {
            return;
        }
        #[cfg(mobile)]
        {
            let _ = doc;
            match self.output_bytes() {
                Ok(b) => platform::print_pdf(&self.file_stem(), &b),
                Err(e) => self.error = Some(e),
            }
        }
        // macOS: Systemdialog mit Vorschau (PDFKit)
        #[cfg(target_os = "macos")]
        {
            let password = doc.password.clone();
            match self.output_bytes() {
                Ok(b) => {
                    if let Err(e) = crate::macos::print_pdf(&b, password.as_deref(), &self.file_stem()) {
                        self.error = Some(e);
                    }
                }
                Err(e) => self.error = Some(e),
            }
        }
        #[cfg(not(any(mobile, target_os = "macos")))]
        {
            let (printers, def) = print::printers();
            if printers.is_empty() {
                self.error = Some(t("Es ist kein Drucker eingerichtet.", "No printer is set up.").into());
                return;
            }
            let password = doc.password.clone();
            let bytes = match self.output_bytes() {
                Ok(b) => b,
                Err(e) => {
                    self.error = Some(e);
                    return;
                }
            };
            let pdoc = pdf::load(&bytes, password.as_deref()).ok();
            let sizes: Vec<Vec2> = match &pdoc {
                Some(d) => d.pages().iter().map(|p| pdf::page_info(&p).size).collect(),
                None => doc.pages.iter().map(|p| p.size).collect(),
            };
            let last = self.s.printer.as_ref().and_then(|n| printers.iter().position(|p| p == n));
            let printer = last.or(def).unwrap_or(0);
            let devmode = print::default_settings(&printers[printer]);
            let n = sizes.len();
            let mut dlg = PrintDlg {
                printers,
                printer,
                devmode,
                paper: print::Paper::A4,
                papers: Vec::new(),
                mode: 0,
                from: 1,
                to: n,
                current: self.current_page,
                copies: 1,
                scale: print::Scale::Shrink,
                preview: 0,
                bytes,
                password,
                doc: pdoc,
                sizes,
                tex: None,
            };
            dlg.refresh_paper();
            self.print_dlg = Some(dlg);
        }
    }

    /// Druckdialog bestätigt: Auftrag starten.
    fn run_print(&mut self, dlg: PrintDlg) {
        let name = dlg.printers[dlg.printer].clone();
        let pages = dlg.pages();
        let Some(req) = print::request(&name, dlg.devmode.as_deref(), &pages, dlg.copies, dlg.scale) else {
            self.error = Some(t("Der Drucker konnte nicht angesprochen werden.", "Could not connect to the printer.").into());
            return;
        };
        self.s.printer = Some(name);
        self.save_settings_now = true;
        let PrintDlg { bytes, password, doc, .. } = dlg;
        drop(doc);
        self.job = Some(Job::Print(print::start(bytes, password, req, self.file_stem())));
    }

    /// Android/iOS: PDF über „Teilen“ an andere Apps geben.
    #[cfg(mobile)]
    fn share(&mut self) {
        match self.output_bytes() {
            Ok(b) => platform::share_pdf(&format!("{}.pdf", self.file_stem()), &b),
            Err(e) => self.error = Some(e),
        }
    }

    fn poll_job(&mut self, ctx: &egui::Context) {
        let (done, total, finished, result) = match &self.job {
            Some(Job::Export(j)) => (j.done.load(Ordering::Relaxed), j.total, j.finished.load(Ordering::Acquire), &j.result),
            Some(Job::Print(j)) => (j.done.load(Ordering::Relaxed), j.total, j.finished.load(Ordering::Acquire), &j.result),
            None => return,
        };
        if finished {
            let r = result.lock().unwrap().take();
            let is_export = matches!(self.job, Some(Job::Export(_)));
            self.job = None;
            match r {
                Some(Ok(msg)) => {
                    self.status = if is_export { format!("{} {msg}", t("Bilder gespeichert:", "Images saved:")) } else { msg };
                }
                Some(Err(e)) => self.error = Some(e),
                None => {}
            }
        } else {
            let what = if matches!(self.job, Some(Job::Export(_))) { t("Exportiere", "Exporting") } else { t("Drucke", "Printing") };
            self.status = format!("{what} … {done}/{total}");
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
    }
}

thread_local! {
    static CTX: std::cell::RefCell<Option<egui::Context>> = const { std::cell::RefCell::new(None) };
}

fn dist_to_segment(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let ab = b - a;
    let l2 = ab.length_sq();
    if l2 <= f32::EPSILON {
        return p.distance(a);
    }
    let t = ((p - a).dot(ab) / l2).clamp(0.0, 1.0);
    p.distance(a + ab * t)
}

fn setup_fonts(ctx: &egui::Context) -> bool {
    let mut fonts = egui::FontDefinitions::default();
    let insert_first = |fonts: &mut egui::FontDefinitions, key: &str, data: egui::FontData| {
        fonts.font_data.insert(key.into(), Arc::new(data));
        fonts.families.entry(FontFamily::Proportional).or_default().insert(0, key.into());
    };

    #[cfg(windows)]
    let (strong_font, icon_font, symbol_font) = {
        let windir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
        let fdir = PathBuf::from(windir).join("Fonts");
        // Oberfläche: Segoe UI Variable (Windows 11), sonst Segoe UI
        if let Ok(b) = std::fs::read(fdir.join("SegUIVar.ttf")).or_else(|_| std::fs::read(fdir.join("segoeui.ttf"))) {
            insert_first(&mut fonts, "ui", egui::FontData::from_owned(b));
        }
        (
            std::fs::read(fdir.join("segoeuib.ttf")).ok().map(egui::FontData::from_owned),
            // Symbole: Segoe Fluent Icons (Windows 11), sonst Segoe MDL2 Assets (Windows 10)
            std::fs::read(fdir.join("SegoeIcons.ttf")).or_else(|_| std::fs::read(fdir.join("segmdl2.ttf"))).ok().map(egui::FontData::from_owned),
            std::fs::read(fdir.join("seguisym.ttf")).ok().map(egui::FontData::from_owned),
        )
    };

    #[cfg(target_os = "macos")]
    let (strong_font, icon_font, symbol_font) = {
        // Oberfläche: San Francisco (Systemschrift), sonst Helvetica; Symbole: mitgelieferte Material Icons
        if let Ok(b) = std::fs::read("/System/Library/Fonts/SFNS.ttf").or_else(|_| std::fs::read("/System/Library/Fonts/Helvetica.ttc")) {
            insert_first(&mut fonts, "ui", egui::FontData::from_owned(b));
        }
        (
            Some(egui::FontData::from_static(include_bytes!("../assets/fonts/LiberationSans-Bold.ttf"))),
            Some(egui::FontData::from_static(include_bytes!("../assets/fonts/MaterialIcons-Regular.ttf"))),
            // ⌘ ⇧ ⌫ und weitere Zeichen
            std::fs::read("/System/Library/Fonts/Apple Symbols.ttf").ok().map(egui::FontData::from_owned),
        )
    };

    #[cfg(target_os = "linux")]
    let (strong_font, icon_font, symbol_font) = {
        // Oberfläche: Standardschrift des Systems (fontconfig), sonst Noto/DejaVu, sonst Liberation Sans
        let ui_font = std::process::Command::new("fc-match")
            .args(["-f", "%{file}", "sans-serif:style=Regular"])
            .output()
            .ok()
            .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
            .into_iter()
            .chain(
                [
                    "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
                    "/usr/share/fonts/noto/NotoSans-Regular.ttf",
                    "/usr/share/fonts/google-noto/NotoSans-Regular.ttf",
                    "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
                    "/usr/share/fonts/dejavu/DejaVuSans.ttf",
                    "/usr/share/fonts/dejavu-sans-fonts/DejaVuSans.ttf",
                ]
                .map(String::from),
            )
            .filter(|p| p.ends_with(".ttf") || p.ends_with(".otf"))
            .find_map(|p| std::fs::read(p).ok());
        let ui_font = ui_font.unwrap_or_else(|| include_bytes!("../assets/fonts/LiberationSans-Regular.ttf").to_vec());
        insert_first(&mut fonts, "ui", egui::FontData::from_owned(ui_font));
        let symbols = [
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "/usr/share/fonts/dejavu/DejaVuSans.ttf",
            "/usr/share/fonts/dejavu-sans-fonts/DejaVuSans.ttf",
        ]
        .iter()
        .find_map(|p| std::fs::read(p).ok());
        (
            Some(egui::FontData::from_static(include_bytes!("../assets/fonts/LiberationSans-Bold.ttf"))),
            Some(egui::FontData::from_static(include_bytes!("../assets/fonts/MaterialIcons-Regular.ttf"))),
            symbols.map(egui::FontData::from_owned),
        )
    };

    #[cfg(target_os = "ios")]
    let (strong_font, icon_font, symbol_font) = {
        // Oberfläche: San Francisco des Systems (Pfad je nach iOS-Version), sonst Helvetica
        let ui_font = platform::ios::system_font_path().and_then(|p| std::fs::read(p).ok()).or_else(|| [
            "/System/Library/Fonts/CoreUI/SFUI.ttf",
            "/System/Library/Fonts/Core/SFUI.ttf",
            "/System/Library/Fonts/CoreUI/SFUIText.ttf",
            "/System/Library/Fonts/Core/Helvetica.ttc",
            "/System/Library/Fonts/CoreAddition/Helvetica.ttc",
        ]
        .iter()
        .find_map(|p| std::fs::read(p).ok()));
        if let Some(b) = ui_font {
            insert_first(&mut fonts, "ui", egui::FontData::from_owned(b));
        }
        (
            Some(egui::FontData::from_static(include_bytes!("../assets/fonts/LiberationSans-Bold.ttf"))),
            Some(egui::FontData::from_static(include_bytes!("../assets/fonts/MaterialIcons-Regular.ttf"))),
            None::<egui::FontData>,
        )
    };

    #[cfg(target_os = "android")]
    let (strong_font, icon_font, symbol_font) = {
        // Oberfläche: Roboto des Systems; Symbole: mitgelieferte Material Icons
        if let Ok(b) = std::fs::read("/system/fonts/Roboto-Regular.ttf") {
            insert_first(&mut fonts, "ui", egui::FontData::from_owned(b));
        }
        (
            Some(egui::FontData::from_static(include_bytes!("../assets/fonts/LiberationSans-Bold.ttf"))),
            Some(egui::FontData::from_static(include_bytes!("../assets/fonts/MaterialIcons-Regular.ttf"))),
            None::<egui::FontData>,
        )
    };

    // Überschriften
    let prop: Vec<String> = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let mut strong = prop.clone();
    if let Some(f) = strong_font {
        fonts.font_data.insert("strong".into(), Arc::new(f));
        strong.insert(0, "strong".into());
    }
    fonts.families.insert(FontFamily::Name("strong".into()), strong);
    let mut icons = prop.clone();
    if let Some(f) = icon_font {
        fonts.font_data.insert("icons".into(), Arc::new(f));
        icons.insert(0, "icons".into());
    }
    fonts.families.insert(FontFamily::Name("icons".into()), icons);
    if let Some(f) = symbol_font {
        fonts.font_data.insert("symbols".into(), Arc::new(f));
        fonts.families.entry(FontFamily::Proportional).or_default().push("symbols".into());
    }
    let mut has_arial = false;
    if let (Some(r), Some(b)) = (pdf::font_bytes(false), pdf::font_bytes(true)) {
        fonts.font_data.insert("arial".into(), Arc::new(egui::FontData::from_static(r)));
        fonts.font_data.insert("arialbd".into(), Arc::new(egui::FontData::from_static(b)));
        let fallback: Vec<String> = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
        let mut reg = vec!["arial".to_string()];
        reg.extend(fallback.iter().cloned());
        let mut bold = vec!["arialbd".to_string()];
        bold.extend(fallback);
        fonts.families.insert(FontFamily::Name("arial".into()), reg);
        fonts.families.insert(FontFamily::Name("arialbd".into()), bold);
        has_arial = true;
    }
    ctx.set_fonts(fonts);
    CTX.with(|c| *c.borrow_mut() = Some(ctx.clone()));
    has_arial
}

impl SpeedyApp {
    // -----------------------------------------------------------------------
    // Tastatur & Zwischenablage

    fn shortcuts(&mut self, ctx: &egui::Context) {
        if self.password.is_some() || self.pw_dlg.is_some() || self.export_dlg.is_some() || self.print_dlg.is_some() || self.error.is_some() || self.merge.is_some() || self.about {
            return;
        }
        let typing = ctx.egui_wants_keyboard_input() || self.editing.is_some();
        let hover = self.hover_page_point(ctx);
        let events = ctx.input(|i| i.events.clone());
        for ev in events {
            match ev {
                Event::Copy if !typing => {
                    if let Some(id) = self.selected_item {
                        self.copy_item(ctx, id);
                    } else if let Some(txt) = self.selected_text() {
                        platform::copy_text(ctx, txt);
                        self.status = t("Text kopiert", "Text copied").into();
                    }
                }
                Event::Cut if !typing => {
                    if let Some(id) = self.selected_item {
                        self.copy_item(ctx, id);
                        self.delete_item(id);
                    }
                }
                Event::Paste(t) if !typing => self.handle_paste_text(t, hover),
                Event::PasteImage(img) if !typing => self.handle_paste_image(&img, hover),
                _ => {}
            }
        }

        let cmd = |k: Key| ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, k));
        let cmd_shift = |k: Key| ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, k));
        self.tab_shortcuts(ctx);

        if cmd_shift(Key::S) {
            self.save(true);
        } else if cmd(Key::S) {
            self.save(false);
        }
        if cmd(Key::O) {
            self.dialog_open();
        }
        if cmd(Key::P) {
            self.start_print();
        }
        if cmd(Key::F) {
            self.search.open = true;
            self.search.focus = true;
        }
        if cmd(Key::Plus) || cmd(Key::Equals) {
            self.set_zoom(self.zoom * 1.2, None);
        }
        if cmd(Key::Minus) {
            self.set_zoom(self.zoom / 1.2, None);
        }
        if cmd(Key::Num0) {
            self.fit_width = true;
            self.fit_pending = true;
        }
        if typing {
            if ctx.input(|i| i.key_pressed(Key::Escape)) && self.editing.is_some() {
                self.finish_editing();
                ctx.memory_mut(|m| m.stop_text_input());
            }
            return;
        }
        if cmd_shift(Key::Z) || cmd(Key::Y) {
            self.restore(false);
        } else if cmd(Key::Z) {
            self.restore(true);
        }
        if cmd(Key::A) {
            let p = self.current_page;
            let n = self.page_chars(p).len();
            if n > 0 {
                self.selection = Some(TextSel { page: p, a: 0, b: n - 1 });
                self.selected_item = None;
            }
        }
        let (del, esc, pgdn, pgup, home, end) = ctx.input(|i| {
            (
                i.key_pressed(Key::Delete) || i.key_pressed(Key::Backspace),
                i.key_pressed(Key::Escape),
                i.key_pressed(Key::PageDown),
                i.key_pressed(Key::PageUp),
                i.key_pressed(Key::Home),
                i.key_pressed(Key::End),
            )
        });
        if del {
            if let Some(id) = self.selected_item {
                self.delete_item(id);
            }
        }
        if esc {
            self.selected_item = None;
            self.selection = None;
            self.drag = Drag::None;
            self.tool = Tool::Select;
            self.search.open = false;
        }
        let n = self.doc.as_ref().map(|d| d.page_count()).unwrap_or(1);
        if pgdn && self.current_page + 1 < n {
            self.scroll_to(self.current_page + 1, 0.0);
        }
        if pgup {
            self.scroll_to(self.current_page.saturating_sub(1), 0.0);
        }
        if home && !ctx.input(|i| i.modifiers.any()) {
            self.scroll_to(0, 0.0);
        }
        if end && !ctx.input(|i| i.modifiers.any()) {
            self.scroll_to(n - 1, 0.0);
        }
        // Werkzeug-Tasten
        let keys = ctx.input(|i| {
            if i.modifiers.any() {
                None
            } else if i.key_pressed(Key::V) {
                Some(Tool::Select)
            } else if i.key_pressed(Key::H) {
                Some(Tool::Highlight)
            } else if i.key_pressed(Key::T) {
                Some(Tool::Text)
            } else if i.key_pressed(Key::P) {
                Some(Tool::Pen)
            } else if i.key_pressed(Key::W) {
                Some(Tool::Whiteout)
            } else if i.key_pressed(Key::E) {
                Some(Tool::EditText)
            } else {
                None
            }
        });
        if let Some(t) = keys {
            self.tool = t;
            if t != Tool::Select {
                self.selected_item = None;
            }
        }
    }

    /// Seite und Position unter dem Mauszeiger (aus dem letzten Frame).
    fn hover_page_point(&self, ctx: &egui::Context) -> Option<(usize, Pos2)> {
        let p = ctx.pointer_hover_pos()?;
        if !self.viewport.contains(p) {
            return None;
        }
        let (rects, _) = self.layout(self.viewport.width());
        let content = p - self.viewport.min + self.scroll_offset;
        let c = pos2(content.x, content.y);
        rects.iter().position(|r| r.contains(c)).map(|i| (i, ((c - rects[i].min) / self.zoom).to_pos2()))
    }

    // -----------------------------------------------------------------------
    // Seitenansicht

    fn canvas(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let avail = ui.available_size();
        if self.fit_width && (self.fit_pending || (self.viewport.width() - avail.x).abs() > 0.5) {
            let z = self.fit_zoom(avail.x);
            if (z - self.zoom).abs() > 1e-4 {
                let old = self.zoom;
                self.zoom = z;
                self.pending_offset = Some(vec2(0.0, self.scroll_offset.y * z / old));
                self.last_zoom_change = Instant::now();
            }
            self.fit_pending = false;
        }

        // Doppeltipp-Zoom: weich zum Ziel
        if let Some(a) = self.zoom_anim {
            let t = (a.start.elapsed().as_secs_f32() / 0.22).min(1.0);
            let e = 1.0 - (1.0 - t).powi(3);
            self.zoom_pan(a.from * (a.to / a.from).powf(e), a.at, a.at);
            if t >= 1.0 {
                self.zoom_anim = None;
                if a.to_fit {
                    self.fit_width = true;
                }
            } else {
                ctx.request_repaint();
            }
        }

        if let Some(mt) = ctx.input(|i| i.multi_touch()).filter(|mt| self.viewport.contains(mt.center_pos)) {
            // Zwei Finger: Zoomen um die Fingermitte und gleichzeitig mitverschieben – in einem Schritt
            self.fling = Vec2::ZERO;
            self.zoom_anim = None;
            let to = mt.center_pos;
            let mut z = self.zoom * mt.zoom_delta;
            // Seitenbreite rastet kurz ein: Beim Durchqueren bleibt der Zoom dort stehen,
            // bis deutlich weitergezogen wird – so trifft man die Standardgröße mühelos.
            // Ein Pinch, der an der Seitenbreite beginnt (oder dort losgelassen wurde), rastet erst
            // wieder ein, wenn der Zoom sich einmal merklich davon entfernt hat.
            let fit = self.fit_zoom(self.viewport.width());
            let near = |zz: f32| (zz / fit - 1.0).abs() < 0.02;
            let armed = self.pinch_armed.get_or_insert(!near(self.zoom));
            if !*armed && !near(z) && self.pinch_hold.is_none() {
                *armed = true;
            }
            let mut snapped = false;
            if let Some(acc) = self.pinch_hold.as_mut() {
                *acc *= mt.zoom_delta;
                if acc.ln().abs() < SNAP_HOLD {
                    z = fit;
                    snapped = true;
                } else {
                    z = fit * mt.zoom_delta;
                    self.pinch_hold = None;
                    self.pinch_armed = Some(false);
                }
            } else if platform::TOUCH && *armed && (self.zoom - fit) * (z - fit) <= 0.0 {
                // Seitenbreite erreicht oder überquert
                self.pinch_hold = Some(z / fit);
                z = fit;
                snapped = true;
            }
            self.zoom_pan(z, to - mt.translation_delta, to);
            if snapped {
                self.fit_width = true;
            }
        } else {
            self.pinch_hold = None;
            self.pinch_armed = None;
            // Strg+Mausrad
            let zd = ctx.input(|i| i.zoom_delta());
            if zd != 1.0 {
                if let Some(p) = ctx.pointer_hover_pos().filter(|p| self.viewport.contains(*p)) {
                    self.set_zoom(self.zoom * zd, Some(p));
                }
            }
        }

        // Touch: sehr schnelles Wischen, bei dem Drücken und Loslassen im selben Bild ankommen –
        // egui erkennt das weder als Klick noch als Ziehen.
        if platform::TOUCH {
            let (events, now, multi) = ctx.input(|i| (i.events.clone(), i.time, i.multi_touch().is_some()));
            if multi || !matches!(self.drag, Drag::None) {
                self.flick_start = None;
            }
            for e in &events {
                if let egui::Event::PointerButton { pos, button: PointerButton::Primary, pressed, .. } = e {
                    if *pressed {
                        self.flick_start = (self.viewport.contains(*pos) && matches!(self.tool, Tool::Select | Tool::EditText)).then_some((*pos, now));
                    } else if let Some((p0, t0)) = self.flick_start.take() {
                        let d = *pos - p0;
                        let dt = (now - t0).max(1.0 / 60.0) as f32;
                        if d.length() > 24.0 && dt < 0.35 {
                            let base = self.pending_offset.unwrap_or(self.scroll_offset);
                            self.pending_offset = Some((base - d).max(Vec2::ZERO));
                            let v = d / dt;
                            self.fling = v * (8000.0 / v.length()).min(1.0);
                        }
                    }
                }
            }
        }

        // Touch: Nachlaufen nach dem Wischen
        if self.fling != Vec2::ZERO {
            if ctx.input(|i| i.pointer.any_down()) {
                self.fling = Vec2::ZERO;
            } else {
                let dt = ctx.input(|i| i.stable_dt).clamp(0.001, 0.05);
                let base = self.pending_offset.unwrap_or(self.scroll_offset);
                self.pending_offset = Some((base - self.fling * dt).max(Vec2::ZERO));
                self.fling *= (-3.0 * dt).exp();
                if self.fling.length() < 20.0 {
                    self.fling = Vec2::ZERO;
                }
                ctx.request_repaint();
            }
        }

        let (rects, total) = self.layout(avail.x);
        // kein grauer Randverlauf (egui-Standard) über den Seiten
        ui.spacing_mut().scroll.fade.strength = 0.0;
        let mut sa = ScrollArea::both().auto_shrink(false).id_salt("pages");
        let fling_req = self.pending_offset.filter(|_| self.fling != Vec2::ZERO);
        if let Some(off) = self.pending_offset.take() {
            sa = sa.scroll_offset(off);
        }
        let ppp = ctx.pixels_per_point();
        let out = sa.show_viewport(ui, |ui, vp| {
            let (rect, resp) = ui.allocate_exact_size(total, Sense::click_and_drag());
            let origin = rect.min;
            self.update_current_page(&rects, vp);
            self.ensure_textures(&ctx, &rects, vp, ppp);
            let painter = ui.painter().clone();
            for (i, r) in rects.iter().enumerate() {
                if !r.intersects(vp.expand(50.0)) {
                    continue;
                }
                let sr = r.translate(origin.to_vec2());
                painter.rect_filled(sr.translate(vec2(1.5, 2.5)), 0.0, Color32::from_black_alpha(45));
                match self.textures.get(&i) {
                    Some(t) => {
                        painter.image(t.tex.id(), sr, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                    }
                    None => {
                        painter.rect_filled(sr, 0.0, Color32::WHITE);
                    }
                }
                self.paint_page_overlays(ui, &painter, i, sr);
            }
            self.interact(ui, &resp, &rects, origin);
            self.paint_drag_preview(&painter, &rects, origin);
            self.text_editor(ui, &rects, origin);
            self.line_editor(ui, &rects, origin);
            self.form_editor(ui, &rects, origin);
            self.form_menu(ui, &rects, origin);
        });
        let clamped = out.state.clamped_offset();
        // am Rand angekommen → Nachlaufen in dieser Richtung beenden
        if let Some(req) = fling_req {
            if (clamped.x - req.x).abs() > 0.5 {
                self.fling.x = 0.0;
            }
            if (clamped.y - req.y).abs() > 0.5 {
                self.fling.y = 0.0;
            }
        }
        self.scroll_offset = clamped;
        self.viewport = out.inner_rect;
    }

    fn update_current_page(&mut self, rects: &[Rect], vp: Rect) {
        let y = vp.min.y + vp.height() * 0.35;
        let mut cur = 0;
        for (i, r) in rects.iter().enumerate() {
            if r.min.y - GAP <= y {
                cur = i;
            }
        }
        self.current_page = cur;
    }

    fn ensure_textures(&mut self, ctx: &egui::Context, rects: &[Rect], vp: Rect, ppp: f32) {
        let Some(doc) = &self.doc else { return };
        let visible: Vec<usize> = (0..rects.len()).filter(|&i| rects[i].intersects(vp.expand(vp.height() * 0.5))).collect();
        // ältere Texturen außerhalb des Sichtbereichs freigeben
        if let (Some(&a), Some(&b)) = (visible.first(), visible.last()) {
            self.textures.retain(|k, _| *k + 2 >= a && *k <= b + 2);
        }
        let settling = self.last_zoom_change.elapsed().as_secs_f32() < 0.18;
        // während gewischt wird höchstens eine Seite pro Bild rendern, damit es flüssig bleibt
        let moving = self.fling != Vec2::ZERO || matches!(self.drag, Drag::Scroll);
        let mut budget = if moving { 1 } else { 2 };
        let mut pending = false;
        for &i in &visible {
            let r = rects[i];
            let mut want = (r.width() * ppp).round() as i64;
            let max_px = 24_000_000.0_f32;
            let aspect = r.height() / r.width().max(1.0);
            let cap = (max_px / aspect.max(0.01)).sqrt() as i64;
            want = want.clamp(1, cap.max(1));
            let have = self.textures.get(&i).map(|t| t.width_px as i64);
            let needs = match have {
                None => true,
                Some(w) => w != want && !settling,
            };
            if !needs {
                if have.is_some_and(|w| w != want) {
                    pending = true;
                }
                continue;
            }
            if budget == 0 {
                pending = true;
                continue;
            }
            budget -= 1;
            if let Some(ci) = pdf::render_page(&doc.doc, i, want as i32, true) {
                let tex = ctx.load_texture(format!("page{i}"), ci, TextureOptions::LINEAR);
                self.textures.insert(i, PageTex { tex, width_px: want as i32 });
            }
        }
        if pending {
            ctx.request_repaint_after(std::time::Duration::from_millis(if settling { 180 } else { 0 }));
        }
    }

    fn to_screen(&self, sr: Rect, p: Pos2) -> Pos2 {
        sr.min + p.to_vec2() * self.zoom
    }

    fn paint_page_overlays(&mut self, ui: &Ui, painter: &egui::Painter, page: usize, sr: Rect) {
        let z = self.zoom;
        let ts = |r: Rect| Rect::from_min_max(sr.min + r.min.to_vec2() * z, sr.min + r.max.to_vec2() * z);

        // Suchtreffer
        if self.search.open && !self.search.results.is_empty() {
            let hits: Vec<(usize, usize, usize, bool)> = self
                .search
                .results
                .iter()
                .enumerate()
                .filter(|(_, r)| r.0 == page)
                .map(|(k, r)| (r.0, r.1, r.2, k == self.search.current))
                .collect();
            if !hits.is_empty() {
                let chars = self.page_chars(page);
                for (_, a, len, cur) in hits {
                    for r in Self::runs(&chars, a, a + len - 1) {
                        let c = if cur { Color32::from_rgba_unmultiplied(255, 120, 0, 120) } else { Color32::from_rgba_unmultiplied(255, 200, 0, 90) };
                        painter.rect_filled(ts(r), 1.0, c);
                    }
                }
            }
        }

        // Elemente
        let items: Vec<Item> = self.items.iter().filter(|it| it.page == page).cloned().collect();
        for it in &items {
            let editing = self.editing == Some(it.id);
            match &it.kind {
                Kind::Highlight { rects, color } => {
                    for r in rects {
                        painter.rect_filled(ts(*r), 0.0, Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 105));
                    }
                }
                Kind::Whiteout { rect } => {
                    painter.rect_filled(ts(*rect), 0.0, Color32::WHITE);
                }
                Kind::Ink { points, color, width } => {
                    let pts: Vec<Pos2> = points.iter().map(|p| self.to_screen(sr, *p)).collect();
                    let stroke = Stroke::new((width * z).max(0.6), *color);
                    if pts.len() == 1 {
                        painter.circle_filled(pts[0], stroke.width / 2.0, *color);
                    } else {
                        painter.add(egui::Shape::line(pts, stroke));
                    }
                }
                Kind::Text { pos, text, size, color, bold } => {
                    if !editing {
                        let g = self.layout_text(text, size * z, *color, *bold);
                        painter.galley(self.to_screen(sr, *pos), g, *color);
                    }
                }
                Kind::Image { rect, img } => {
                    let tex = self.image_tex.entry(img.id).or_insert_with(|| {
                        let ci = ColorImage::from_rgba_unmultiplied(
                            [img.rgba.width() as usize, img.rgba.height() as usize],
                            img.rgba.as_raw(),
                        );
                        ui.ctx().load_texture(format!("img{}", img.id), ci, TextureOptions::LINEAR)
                    });
                    painter.image(tex.id(), ts(*rect), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                }
            }
            if self.selected_item == Some(it.id) {
                let b = ts(self.item_bounds(it)).expand(3.0);
                painter.rect_stroke(b, CornerRadius::same(2), Stroke::new(1.5, Color32::from_rgb(30, 110, 230)), StrokeKind::Outside);
                if it.is_resizable() && !editing {
                    let h = Rect::from_center_size(b.max, vec2(9.0, 9.0));
                    painter.rect_filled(h, 1.0, Color32::WHITE);
                    painter.rect_stroke(h, 1.0, Stroke::new(1.5, Color32::from_rgb(30, 110, 230)), StrokeKind::Inside);
                }
            }
        }

        // Formularfelder dezent hervorheben (wie in anderen PDF-Programmen)
        if self.tool == Tool::Select {
            let fields = self.page_fields(page);
            let hover = ui.ctx().pointer_hover_pos();
            for f in fields.iter() {
                let r = ts(f.rect);
                let hot = !platform::TOUCH && hover.is_some_and(|h| r.contains(h));
                painter.rect_filled(r, 1.0, Color32::from_rgba_unmultiplied(40, 110, 230, if hot { 45 } else { 22 }));
                if hot {
                    painter.rect_stroke(r, 1.0, Stroke::new(1.0, Color32::from_rgb(30, 110, 230)), StrokeKind::Outside);
                }
            }
        }

        // Text ändern: änderbare Zeilen dezent umrahmen, die bearbeitete Zeile abdecken
        if self.tool == Tool::EditText {
            let lines = self.page_lines(page);
            let editing = self.line_edit.as_ref().filter(|le| le.page == page).map(|le| le.line.rect);
            let hover = ui.ctx().pointer_hover_pos();
            for l in lines.iter() {
                let r = ts(l.rect).expand(2.0);
                if Some(l.rect) == editing {
                    continue;
                }
                let hot = !platform::TOUCH && hover.is_some_and(|h| r.contains(h));
                let c = if hot { Color32::from_rgb(30, 110, 230) } else { Color32::from_rgba_unmultiplied(30, 110, 230, 70) };
                painter.rect_stroke(r, 2.0, Stroke::new(1.0, c), StrokeKind::Outside);
            }
        }

        // Textauswahl
        if let Some(sel) = self.selection.filter(|s| s.page == page) {
            let chars = self.page_chars(page);
            let (a, b) = sel.range();
            let color = if self.tool == Tool::Highlight {
                let c = self.color_hl();
                Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), 120)
            } else {
                SEL_COLOR
            };
            for r in Self::runs(&chars, a, b.min(chars.len().saturating_sub(1))) {
                painter.rect_filled(ts(r), 1.0, color);
            }
        }
    }

    fn page_at(rects: &[Rect], c: Pos2, clamp: bool) -> Option<usize> {
        if let Some(i) = rects.iter().position(|r| r.contains(c)) {
            return Some(i);
        }
        if !clamp {
            return None;
        }
        rects
            .iter()
            .enumerate()
            .min_by(|a, b| {
                let da = (a.1.center().y - c.y).abs() - a.1.height() / 2.0;
                let db = (b.1.center().y - c.y).abs() - b.1.height() / 2.0;
                da.total_cmp(&db)
            })
            .map(|x| x.0)
    }

    fn interact(&mut self, ui: &mut Ui, resp: &egui::Response, rects: &[Rect], origin: Pos2) {
        let ctx = ui.ctx().clone();
        let z = self.zoom;
        let to_page = |page: usize, screen: Pos2| -> Pos2 { ((screen - origin - rects[page].min.to_vec2()) / z).to_pos2() };
        let hover = resp.hover_pos().or_else(|| resp.interact_pointer_pos()).and_then(|p| {
            let c = (p - origin).to_pos2();
            Self::page_at(rects, c, false).map(|i| (i, to_page(i, p)))
        });

        // Zwei Finger: Zoomen und Verschieben erledigt `canvas` (zoom_pan)
        if ctx.input(|i| i.multi_touch()).is_some() {
            self.scroll_vel = Vec2::ZERO;
            if !matches!(self.drag, Drag::Move { .. } | Drag::Resize { .. }) {
                self.drag = Drag::None;
                if self.tool == Tool::Highlight {
                    self.selection = None;
                }
            }
            return;
        }

        // Mauszeiger
        if let Some((pi, p)) = hover {
            if matches!(self.drag, Drag::None) {
                let icon = match self.tool {
                    Tool::Select => {
                        if self.selected_item.is_some_and(|id| self.on_handle(id, pi, p)) {
                            CursorIcon::ResizeNwSe
                        } else if self.item_at(pi, p).is_some() {
                            CursorIcon::Move
                        } else if let Some(f) = self.field_at(pi, p) {
                            if f.is_text() {
                                CursorIcon::Text
                            } else {
                                CursorIcon::PointingHand
                            }
                        } else if Self::char_at(&self.page_chars(pi), p, 0.5).is_some() {
                            CursorIcon::Text
                        } else {
                            CursorIcon::Default
                        }
                    }
                    Tool::Highlight => {
                        if Self::char_at(&self.page_chars(pi), p, 0.5).is_some() {
                            CursorIcon::Text
                        } else {
                            CursorIcon::Crosshair
                        }
                    }
                    Tool::Text => CursorIcon::Text,
                    Tool::EditText => {
                        if self.line_at(pi, p).is_some() {
                            CursorIcon::Text
                        } else {
                            CursorIcon::Default
                        }
                    }
                    Tool::Pen | Tool::Whiteout => CursorIcon::Crosshair,
                };
                ctx.set_cursor_icon(icon);
            }
        }

        // Rechtsklick: Kontextmenü vorbereiten
        if resp.secondary_clicked() || resp.long_touched() {
            self.ctx_page_point = hover;
            if let Some((pi, p)) = hover {
                if let Some(id) = self.item_at(pi, p) {
                    self.selected_item = Some(id);
                    self.selection = None;
                } else if resp.long_touched() {
                    // Touch: langes Drücken wählt das Wort unter dem Finger
                    self.select_word(pi, p);
                }
            }
        }
        resp.context_menu(|ui| self.context_menu(ui));

        // Doppelklick: Text bearbeiten
        if resp.double_clicked() {
            if let Some((pi, p)) = hover {
                if let Some(id) = self.item_at(pi, p) {
                    if matches!(self.item(id).map(|i| &i.kind), Some(Kind::Text { .. })) {
                        self.push_undo();
                        self.selected_item = Some(id);
                        self.editing = Some(id);
                        self.edit_focus_pending = true;
                        return;
                    }
                }
                if platform::TOUCH && self.tool == Tool::Select {
                    // Handy: Doppeltipp zoomt hinein bzw. zurück auf die Seitenbreite
                    if let Some(at) = resp.interact_pointer_pos() {
                        self.tap_zoom(at);
                    }
                } else if self.tool == Tool::Select {
                    // Wort auswählen
                    let chars = self.page_chars(pi);
                    if let Some(i) = Self::char_at(&chars, p, 0.5) {
                        let is_word = |k: usize| chars[k].text.chars().next().is_some_and(|c| c.is_alphanumeric());
                        if is_word(i) {
                            let mut a = i;
                            while a > 0 && is_word(a - 1) {
                                a -= 1;
                            }
                            let mut b = i;
                            while b + 1 < chars.len() && is_word(b + 1) {
                                b += 1;
                            }
                            self.selection = Some(TextSel { page: pi, a, b });
                        }
                    }
                }
            }
        }

        // Einfacher Klick
        if resp.clicked() {
            let had_edit = self.editing.is_some();
            self.finish_editing();
            if let Some((pi, p)) = hover {
                match self.tool {
                    Tool::Select | Tool::Highlight | Tool::Pen | Tool::Whiteout => {
                        let hit = if self.tool == Tool::Select { self.item_at(pi, p) } else { None };
                        self.selected_item = hit;
                        self.selection = None;
                        if hit.is_none() && self.tool == Tool::Select {
                            if let Some(f) = self.field_at(pi, p) {
                                self.activate_field(pi, f);
                            }
                        }
                    }
                    Tool::EditText => {
                        self.selected_item = None;
                        self.selection = None;
                        self.start_line_edit(pi, p);
                    }
                    Tool::Text => {
                        if let Some(id) = self.item_at(pi, p).filter(|id| matches!(self.item(*id).map(|i| &i.kind), Some(Kind::Text { .. }))) {
                            self.push_undo();
                            self.selected_item = Some(id);
                            self.editing = Some(id);
                            self.edit_focus_pending = true;
                        } else if !had_edit {
                            let fam = self.text_family(self.s.text_bold);
                            let row_h = self.ctx_fonts(|f| f.row_height(&FontId::new(self.s.text_size, fam)));
                            self.add_text_item(pi, p - vec2(2.0, row_h / 2.0), String::new(), true);
                        }
                    }
                }
            } else {
                self.selected_item = None;
                self.selection = None;
            }
        }

        // Ziehen
        if resp.drag_started_by(PointerButton::Primary) {
            self.finish_editing();
            let start = ctx.input(|i| i.pointer.press_origin()).unwrap_or_default();
            let c = (start - origin).to_pos2();
            if let Some(pi) = Self::page_at(rects, c, false) {
                let p = to_page(pi, start);
                self.drag = match self.tool {
                    Tool::Select => {
                        // Touch: wie lange lag der Finger still, bevor er sich bewegt hat?
                        let held = ctx.input(|i| i.pointer.press_start_time().map(|t| i.time - t)).unwrap_or(0.0);
                        let long_press = !platform::TOUCH || held >= 0.35;
                        if let Some(id) = self.selected_item.filter(|id| self.on_handle(*id, pi, p)) {
                            let it = self.item(id).cloned().unwrap();
                            let b = self.item_bounds(&it);
                            self.push_undo();
                            Drag::Resize { id, start: it, start_bounds: b, start_pos: p }
                        } else if let Some(id) = self
                            .item_at(pi, p)
                            .filter(|id| !platform::TOUCH || self.selected_item == Some(*id) || long_press)
                        {
                            self.selected_item = Some(id);
                            self.selection = None;
                            self.push_undo();
                            Drag::Move { id, last: p }
                        } else if !long_press {
                            Drag::Scroll
                        } else {
                            self.selected_item = None;
                            let chars = self.page_chars(pi);
                            match Self::char_at(&chars, p, 3.0) {
                                Some(a) => {
                                    self.selection = Some(TextSel { page: pi, a, b: a });
                                    Drag::TextSel { page: pi, anchor: a }
                                }
                                None => {
                                    self.selection = None;
                                    if platform::TOUCH {
                                        Drag::Scroll
                                    } else {
                                        Drag::None
                                    }
                                }
                            }
                        }
                    }
                    Tool::Highlight => {
                        let chars = self.page_chars(pi);
                        match Self::char_at(&chars, p, 3.0) {
                            Some(a) => {
                                self.selection = Some(TextSel { page: pi, a, b: a });
                                Drag::TextSel { page: pi, anchor: a }
                            }
                            None => Drag::Rect { page: pi, start: p, cur: p, highlight: true },
                        }
                    }
                    Tool::Pen => Drag::Ink { page: pi, points: vec![p] },
                    Tool::Whiteout => Drag::Rect { page: pi, start: p, cur: p, highlight: false },
                    Tool::Text => Drag::None,
                    Tool::EditText => {
                        if platform::TOUCH {
                            Drag::Scroll
                        } else {
                            Drag::None
                        }
                    }
                };
            }
        }

        if resp.dragged_by(PointerButton::Primary) && matches!(self.drag, Drag::Scroll) {
            // direkt dem Finger folgen – ohne die Glättungsanimation von egui
            let d = resp.drag_delta();
            ui.scroll_with_delta_animation(d, egui::style::ScrollAnimation::none());
            let (now, dt) = ctx.input(|i| (i.time, i.stable_dt.clamp(0.001, 0.05)));
            if d != Vec2::ZERO {
                let v = d / dt;
                self.scroll_vel = if now - self.scroll_vel_t > 0.1 { v } else { self.scroll_vel * 0.5 + v * 0.5 };
                self.scroll_vel_t = now;
            }
        } else if resp.dragged_by(PointerButton::Primary) {
            if let Some(pos) = resp.interact_pointer_pos() {
                // automatisch scrollen am Rand
                if pos.y > self.viewport.max.y - 20.0 || pos.y < self.viewport.min.y + 20.0 {
                    ui.scroll_with_delta(vec2(0.0, if pos.y < self.viewport.min.y + 20.0 { 12.0 } else { -12.0 }));
                }
                let size_of = |pg: usize| rects[pg].size() / z;
                match &mut self.drag {
                    Drag::TextSel { page, anchor } => {
                        let (page, anchor) = (*page, *anchor);
                        let p = to_page(page, pos);
                        let chars = self.page_chars(page);
                        if let Some(b) = Self::char_at(&chars, p, f32::INFINITY) {
                            self.selection = Some(TextSel { page, a: anchor, b });
                        }
                    }
                    Drag::Move { id, last } => {
                        let (id, l) = (*id, *last);
                        let page = self.items.iter().find(|i| i.id == id).map(|i| i.page).unwrap_or(0);
                        let p = to_page(page, pos);
                        if let Drag::Move { last, .. } = &mut self.drag {
                            *last = p;
                        }
                        if let Some(it) = self.item_mut(id) {
                            it.translate(p - l);
                        }
                    }
                    Drag::Resize { id, start, start_bounds, start_pos } => {
                        let p = to_page(start.page, pos);
                        let d = p - *start_pos;
                        let mut it = start.clone();
                        let sb = *start_bounds;
                        let id = *id;
                        match &mut it.kind {
                            Kind::Image { rect, .. } => {
                                let aspect = sb.height() / sb.width().max(0.01);
                                let w = (sb.width() + d.x).max(8.0);
                                *rect = Rect::from_min_size(rect.min, vec2(w, w * aspect));
                            }
                            Kind::Whiteout { rect } => {
                                *rect = Rect::from_two_pos(rect.min, rect.max + d);
                            }
                            Kind::Text { size, .. } => {
                                let f = ((sb.width() + d.x) / sb.width().max(1.0)).max(0.05);
                                *size = (*size * f).clamp(4.0, 300.0);
                            }
                            _ => {}
                        }
                        if let Some(target) = self.item_mut(id) {
                            *target = it;
                        }
                    }
                    Drag::Ink { page, points } => {
                        let pg = *page;
                        let s = size_of(pg);
                        let p = to_page(pg, pos).clamp(Pos2::ZERO, s.to_pos2());
                        if points.last().is_none_or(|l| l.distance(p) > 0.6 / z) {
                            points.push(p);
                        }
                    }
                    Drag::Rect { page, cur, .. } => {
                        let pg = *page;
                        let s = size_of(pg);
                        *cur = to_page(pg, pos).clamp(Pos2::ZERO, s.to_pos2());
                    }
                    Drag::None | Drag::Scroll => {}
                }
            }
        }

        if resp.drag_stopped() {
            let drag = std::mem::replace(&mut self.drag, Drag::None);
            match drag {
                Drag::TextSel { .. } => {
                    if self.tool == Tool::Highlight {
                        self.highlight_selection();
                    }
                }
                Drag::Ink { page, points } => {
                    if !points.is_empty() {
                        self.push_undo();
                        self.items.push(Item {
                            id: new_id(),
                            page,
                            kind: Kind::Ink { points: simplify(&points, 0.25), color: self.color_ink(), width: self.s.ink_width },
                        });
                    }
                }
                Drag::Rect { page, start, cur, highlight } => {
                    let r = Rect::from_two_pos(start, cur);
                    if r.width() > 2.0 && r.height() > 2.0 {
                        self.push_undo();
                        let kind = if highlight { Kind::Highlight { rects: vec![r], color: self.color_hl() } } else { Kind::Whiteout { rect: r } };
                        self.items.push(Item { id: new_id(), page, kind });
                    }
                }
                Drag::Scroll => {
                    // Schwung mitnehmen, wenn der Finger beim Loslassen noch in Bewegung war
                    let now = ctx.input(|i| i.time);
                    if platform::TOUCH && now - self.scroll_vel_t < 0.08 && self.scroll_vel.length() > 150.0 {
                        let v = self.scroll_vel;
                        self.fling = v * (8000.0 / v.length()).min(1.0);
                        ctx.request_repaint();
                    }
                    self.scroll_vel = Vec2::ZERO;
                }
                Drag::Move { .. } | Drag::Resize { .. } | Drag::None => {}
            }
        }
    }

    fn select_word(&mut self, page: usize, p: Pos2) {
        let chars = self.page_chars(page);
        if let Some(i) = Self::char_at(&chars, p, 0.5) {
            let is_word = |k: usize| chars[k].text.chars().next().is_some_and(|c| c.is_alphanumeric());
            if is_word(i) {
                let mut a = i;
                while a > 0 && is_word(a - 1) {
                    a -= 1;
                }
                let mut b = i;
                while b + 1 < chars.len() && is_word(b + 1) {
                    b += 1;
                }
                self.selection = Some(TextSel { page, a, b });
                self.selected_item = None;
            }
        }
    }

    fn on_handle(&self, id: u64, page: usize, p: Pos2) -> bool {
        let Some(it) = self.item(id) else { return false };
        if it.page != page || !it.is_resizable() {
            return false;
        }
        let b = self.item_bounds(it).expand(3.0 / self.zoom);
        let radius = if platform::TOUCH { 22.0 } else { 7.0 };
        b.max.distance(p) <= radius / self.zoom
    }

    fn highlight_selection(&mut self) {
        let Some(sel) = self.selection.take() else { return };
        let chars = self.page_chars(sel.page);
        let (a, b) = sel.range();
        let rects = Self::runs(&chars, a, b.min(chars.len().saturating_sub(1)));
        if rects.is_empty() {
            return;
        }
        self.push_undo();
        self.items.push(Item { id: new_id(), page: sel.page, kind: Kind::Highlight { rects, color: self.color_hl() } });
    }

    fn paint_drag_preview(&self, painter: &egui::Painter, rects: &[Rect], origin: Pos2) {
        let z = self.zoom;
        let sp = |page: usize, p: Pos2| origin + rects[page].min.to_vec2() + p.to_vec2() * z;
        match &self.drag {
            Drag::Ink { page, points } => {
                let pts: Vec<Pos2> = points.iter().map(|p| sp(*page, *p)).collect();
                painter.add(egui::Shape::line(pts, Stroke::new((self.s.ink_width * z).max(0.6), self.color_ink())));
            }
            Drag::Rect { page, start, cur, highlight } => {
                let r = Rect::from_two_pos(sp(*page, *start), sp(*page, *cur));
                if *highlight {
                    let c = self.color_hl();
                    painter.rect_filled(r, 0.0, Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), 105));
                } else {
                    painter.rect_filled(r, 0.0, Color32::WHITE);
                    painter.rect_stroke(r, 0.0, Stroke::new(1.0, Color32::GRAY), StrokeKind::Outside);
                }
            }
            _ => {}
        }
    }

    /// Eingabefeld über der Textzeile, die gerade geändert wird.
    fn line_editor(&mut self, ui: &mut Ui, rects: &[Rect], origin: Pos2) {
        if self.line_edit.is_some() && self.tool != Tool::EditText {
            self.finish_line_edit(true);
        }
        let Some(le) = &mut self.line_edit else { return };
        let Some(pr) = rects.get(le.page) else { return };
        let z = self.zoom;
        let size = (le.line.size * z).max(8.0);
        let (color, bold) = (le.line.color, le.line.bold);
        let page_min = origin + pr.min.to_vec2();
        let orig = Rect::from_min_max(page_min + le.line.rect.min.to_vec2() * z, page_min + le.line.rect.max.to_vec2() * z);
        let mut text = std::mem::take(&mut le.text);
        let focus = std::mem::replace(&mut le.focus, false);
        let g = self.layout_text(&text, size, color, bold);
        let h = g.size().y.max(size * 1.25);
        let w = orig.width().max(g.size().x) + size;
        let rect = Rect::from_min_size(pos2(orig.min.x, orig.center().y - h / 2.0), vec2(w, h));
        // Original abdecken, damit nur der neue Text zu sehen ist
        ui.painter().rect_filled(orig.expand(1.5).union(rect), 2.0, Color32::WHITE);
        ui.painter().rect_stroke(rect.expand(3.0), 2.0, Stroke::new(1.5, Color32::from_rgb(30, 110, 230)), StrokeKind::Outside);
        let font = FontId::new(size, self.text_family(bold));
        let r = ui.put(
            rect,
            TextEdit::singleline(&mut text)
                .id(Id::unique("line_edit"))
                .font(font)
                .text_color(color)
                .frame(egui::Frame::NONE)
                .margin(egui::Margin::ZERO)
                .desired_width(f32::INFINITY)
                .background_color(Color32::TRANSPARENT),
        );
        if !ui.clip_rect().contains_rect(rect.expand(8.0)) {
            ui.scroll_to_rect(rect.expand(24.0), Some(Align::Center));
        }
        if let Some(le) = &mut self.line_edit {
            le.text = text;
        }
        if focus {
            r.request_focus();
            return;
        }
        // Esc verbrauchen, sonst setzt die Tastaturbehandlung danach auch das Werkzeug zurück
        let esc = ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
        let enter = ui.input(|i| i.key_pressed(Key::Enter));
        if esc {
            self.finish_line_edit(false);
            ui.ctx().memory_mut(|m| m.stop_text_input());
        } else if enter || !r.has_focus() {
            self.finish_line_edit(true);
            ui.ctx().memory_mut(|m| m.stop_text_input());
        }
    }

    /// Eingabefeld über dem Formular-Textfeld, das gerade ausgefüllt wird.
    fn form_editor(&mut self, ui: &mut Ui, rects: &[Rect], origin: Pos2) {
        if self.form_edit.is_some() && self.tool != Tool::Select {
            self.finish_form_edit(true);
        }
        let Some(fe) = &mut self.form_edit else { return };
        let Some(pr) = rects.get(fe.page) else { return };
        let z = self.zoom;
        let FieldKind::Text { multiline, password } = fe.field.kind else { return };
        let page_min = origin + pr.min.to_vec2();
        let rect = Rect::from_min_max(page_min + fe.field.rect.min.to_vec2() * z, page_min + fe.field.rect.max.to_vec2() * z);
        // Schriftgröße passend zur Feldhöhe (einzeilig) bzw. normal (mehrzeilig)
        let pt = if multiline { 11.0 } else { (fe.field.rect.height() * 0.62).clamp(6.0, 14.0) };
        let size = (pt * z).max(8.0);
        let mut text = std::mem::take(&mut fe.text);
        let focus = std::mem::replace(&mut fe.focus, false);
        ui.painter().rect_filled(rect, 1.0, Color32::WHITE);
        ui.painter().rect_stroke(rect.expand(1.0), 2.0, Stroke::new(1.5, Color32::from_rgb(30, 110, 230)), StrokeKind::Outside);
        let pad = (2.0 * z).clamp(1.0, 6.0);
        let inner = if multiline {
            rect.shrink(pad)
        } else {
            Rect::from_center_size(rect.center(), vec2(rect.width() - 2.0 * pad, size * 1.3))
        };
        // Tab und Strg+Enter vor dem Eingabefeld abfangen (mehrzeilig würde es sie einfügen)
        let back = ui.input_mut(|i| i.consume_key(Modifiers::SHIFT, Key::Tab));
        let tab = ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Tab));
        let cmd_enter = multiline && ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Enter));
        let te = if multiline { TextEdit::multiline(&mut text) } else { TextEdit::singleline(&mut text) };
        let r = ui.put(
            inner,
            te.id(Id::unique("form_edit"))
                .font(FontId::new(size, self.text_family(false)))
                .text_color(Color32::BLACK)
                .password(password)
                .frame(egui::Frame::NONE)
                .margin(egui::Margin::ZERO)
                .desired_width(f32::INFINITY)
                .lock_focus(true)
                .background_color(Color32::TRANSPARENT),
        );
        if !ui.clip_rect().contains_rect(rect.expand(8.0)) {
            ui.scroll_to_rect(rect.expand(24.0), Some(Align::Center));
        }
        if let Some(fe) = &mut self.form_edit {
            fe.text = text;
        }
        if focus {
            r.request_focus();
            return;
        }
        // Esc verbrauchen, sonst setzt die Tastaturbehandlung danach auch das Werkzeug zurück
        let esc = ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
        let enter = cmd_enter || (!multiline && ui.input(|i| i.key_pressed(Key::Enter)));
        if esc {
            self.form_edit = None;
            ui.ctx().memory_mut(|m| m.stop_text_input());
        } else if tab || back {
            // Tab: übernehmen und ins nächste (Umschalt+Tab: vorherige) Textfeld springen
            if let Some((page, annot)) = self.finish_form_edit(true) {
                match self.next_text_field(page, annot, back) {
                    Some((pi, f)) => self.form_edit = Some(FormEdit { page: pi, text: f.value.clone(), field: f, focus: true }),
                    None => ui.ctx().memory_mut(|m| m.stop_text_input()),
                }
            }
        } else if enter || !r.has_focus() {
            self.finish_form_edit(true);
            ui.ctx().memory_mut(|m| m.stop_text_input());
        }
    }

    /// Auswahl für Klapplisten und Listenfelder.
    fn form_menu(&mut self, ui: &mut Ui, rects: &[Rect], origin: Pos2) {
        if self.form_menu.is_some() && self.tool != Tool::Select {
            self.form_menu = None;
        }
        let Some(fm) = &self.form_menu else { return };
        let Some(pr) = rects.get(fm.page) else { return };
        let FieldKind::Choice { options, selected } = &fm.field.kind else { return };
        let z = self.zoom;
        let page_min = origin + pr.min.to_vec2();
        let rect = Rect::from_min_max(page_min + fm.field.rect.min.to_vec2() * z, page_min + fm.field.rect.max.to_vec2() * z);
        ui.painter().rect_stroke(rect.expand(1.0), 2.0, Stroke::new(1.5, Color32::from_rgb(30, 110, 230)), StrokeKind::Outside);
        let (page, annot, selected) = (fm.page, fm.field.annot, *selected);
        let mut pick = None;
        let area = egui::Area::new(Id::unique("form_menu"))
            .order(egui::Order::Foreground)
            .fixed_pos(rect.left_bottom() + vec2(0.0, 3.0))
            .show(ui.ctx(), |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.set_min_width(rect.width().max(120.0));
                    ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                        for (i, o) in options.iter().enumerate() {
                            let label = if o.is_empty() { " " } else { o.as_str() };
                            if ui.selectable_label(selected == Some(i), label).clicked() {
                                pick = Some(i);
                            }
                        }
                    });
                });
            });
        let pressed = ui.input(|i| i.pointer.any_pressed());
        let on_menu = area.response.contains_pointer();
        let on_field = ui.ctx().pointer_hover_pos().is_some_and(|p| rect.contains(p));
        let esc = ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
        if let Some(i) = pick {
            self.form_menu = None;
            if Some(i) != selected {
                self.page_op(PageOp::FillField(page, annot, Change::Select(i)));
            }
        } else if esc || (pressed && !on_menu && !on_field) {
            self.form_menu = None;
        }
    }

    fn text_editor(&mut self, ui: &mut Ui, rects: &[Rect], origin: Pos2) {
        let Some(id) = self.editing else { return };
        let Some(it) = self.item(id).cloned() else {
            self.editing = None;
            return;
        };
        let Kind::Text { pos, mut text, size, color, bold } = it.kind.clone() else { return };
        let Some(pr) = rects.get(it.page) else { return };
        let z = self.zoom;
        let screen = origin + pr.min.to_vec2() + pos.to_vec2() * z;
        let font = FontId::new(size * z, self.text_family(bold));
        let g = self.layout_text(&text, size * z, color, bold);
        let w = (g.size().x + size * z * 2.0).max(60.0);
        let h = g.size().y.max(size * z * 1.2);
        let rect = Rect::from_min_size(screen, vec2(w, h));
        ui.painter().rect_stroke(rect.expand(3.0), 2.0, Stroke::new(1.0, Color32::from_rgb(30, 110, 230)), StrokeKind::Outside);
        let te_id = Id::unique(("textitem", id));
        let r = ui.put(
            rect,
            TextEdit::multiline(&mut text)
                .id(te_id)
                .font(font)
                .text_color(color)
                .frame(egui::Frame::NONE)
                .margin(egui::Margin::ZERO)
                .desired_width(f32::INFINITY)
                .desired_rows(1)
                .background_color(Color32::TRANSPARENT),
        );
        // Textfeld sichtbar halten (z. B. wenn die Bildschirmtastatur den unteren Bereich verdeckt)
        if !ui.clip_rect().contains_rect(rect.expand(8.0)) {
            ui.scroll_to_rect(rect.expand(24.0), Some(Align::Center));
        }
        if self.edit_focus_pending {
            r.request_focus();
            self.edit_focus_pending = false;

        } else if !r.has_focus() {
            self.finish_editing();
            return;
        }
        if r.changed() {
            if let Some(Item { kind: Kind::Text { text: t, .. }, .. }) = self.item_mut(id) {
                *t = text;
            }
            self.dirty = true;
        }
    }

    fn context_menu(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let target = self.ctx_page_point;
        if let Some(id) = self.selected_item {
            if ui.button(ui::il(ui::IC_COPY, t("Kopieren", "Copy"))).clicked() {
                self.copy_item(&ctx, id);
                ui.close();
            }
            if ui.button(ui::il(ui::IC_CUT, t("Ausschneiden", "Cut"))).clicked() {
                self.copy_item(&ctx, id);
                self.delete_item(id);
                ui.close();
            }
            if matches!(self.item(id).map(|i| &i.kind), Some(Kind::Text { .. })) && ui.button(ui::il(ui::IC_EDIT, t("Text bearbeiten", "Edit text"))).clicked() {
                self.push_undo();
                self.editing = Some(id);
                self.edit_focus_pending = true;
                ui.close();
            }
            if ui.button(ui::il(ui::IC_DELETE, t("Löschen", "Delete"))).clicked() {
                self.delete_item(id);
                ui.close();
            }
            ui.separator();
        } else if self.selection.is_some() {
            if ui.button(ui::il(ui::IC_COPY, t("Text kopieren", "Copy text"))).clicked() {
                if let Some(t) = self.selected_text() {
                    platform::copy_text(&ctx, t);
                }
                ui.close();
            }
            if ui.button(ui::il(ui::IC_HIGHLIGHT, t("Markieren", "Highlight"))).clicked() {
                self.highlight_selection();
                ui.close();
            }
            ui.separator();
        }
        if let Some((pi, p)) = target {
            let img = self.doc.as_ref().and_then(|d| pdf::image_at(&d.doc, pi, &d.pages[pi], p));
            if let Some(img) = img {
                if ui.button(ui::il(ui::IC_IMAGE, t("Bild kopieren", "Copy image"))).clicked() {
                    let ci = ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw());
                    platform::copy_image(&ctx, ci);
                    self.status = t("Bild kopiert", "Image copied").into();
                    ui.close();
                }
            }
        }
        if ui.button(ui::il(ui::IC_PASTE, t("Einfügen", "Paste"))).on_hover_text(t("Text oder Bild aus der Zwischenablage (Strg+V)", "Text or image from the clipboard (Ctrl+V)")).clicked() {
            // Zwischenablage über egui-Ereignis: Strg+V simulieren ist nicht möglich, daher direkt lesen
            self.paste_from_system(target);
            ui.close();
        }
        if let Some((pi, p)) = target {
            if ui.button(ui::il(ui::IC_TEXT, t("Text hier einfügen", "Add text here"))).clicked() {
                self.add_text_item(pi, p, String::new(), true);
                ui.close();
            }
        }
        ui.separator();
        let page = target.map(|t| t.0).unwrap_or(self.current_page);
        if ui.button(ui::il(ui::IC_ROTATE, t("Seite drehen", "Rotate page"))).clicked() {
            self.page_op(PageOp::Rotate(vec![page], true));
            ui.close();
        }
        if ui.button(ui::il(ui::IC_DELETE, t("Seite löschen", "Delete page"))).clicked() {
            self.page_op(PageOp::Delete(vec![page]));
            ui.close();
        }
    }

    fn paste_from_system(&mut self, target: Option<(usize, Pos2)>) {
        if let Some(txt) = platform::clipboard_text() {
            self.handle_paste_text(txt.replace("\r\n", "\n"), target);
        } else if let Some(img) = platform::clipboard_image() {
            self.handle_paste_image(&img, target);
        } else {
            self.status = t("Zwischenablage ist leer", "Clipboard is empty").into();
        }
    }
}

/// Punktliste ausdünnen (Ramer-Douglas-Peucker).
fn simplify(points: &[Pos2], eps: f32) -> Vec<Pos2> {
    if points.len() < 3 {
        return points.to_vec();
    }
    let (a, b) = (points[0], *points.last().unwrap());
    let (mut idx, mut dmax) = (0, 0.0);
    for (i, p) in points.iter().enumerate().take(points.len() - 1).skip(1) {
        let d = dist_to_segment(*p, a, b);
        if d > dmax {
            idx = i;
            dmax = d;
        }
    }
    if dmax > eps {
        let mut l = simplify(&points[..=idx], eps);
        let r = simplify(&points[idx..], eps);
        l.pop();
        l.extend(r);
        l
    } else {
        vec![a, b]
    }
}
