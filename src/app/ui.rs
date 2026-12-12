//! Leisten, Menüs, Seitenleiste, Seitenübersicht und Dialoge.
//!
//! Gestaltung: kühle, ruhige Arbeitsflächen; die Seiten liegen auf einem dunklen
//! „Leuchttisch“. Katzenrot kennzeichnet nur den aktiven Zustand (Werkzeug, Seite).

use super::*;
use egui::text::LayoutJob;
use egui::{Button, Frame, Margin, TextFormat, TextStyle, WidgetText};

// ---------------------------------------------------------------------------
// Farben

pub const RED: Color32 = Color32::from_rgb(198, 40, 40);
pub const RED_SOFT: Color32 = Color32::from_rgb(251, 233, 233);
pub const INK: Color32 = Color32::from_rgb(35, 38, 43);
pub const MUTED: Color32 = Color32::from_rgb(107, 112, 121);
pub const LINE: Color32 = Color32::from_rgb(222, 224, 229);
pub const CHROME: Color32 = Color32::from_rgb(247, 248, 250);
pub const RAIL: Color32 = Color32::from_rgb(237, 238, 242);
pub const SEGMENT: Color32 = Color32::from_rgb(232, 234, 238);
pub const HOVER: Color32 = Color32::from_rgb(232, 234, 238);
pub const DESK: Color32 = Color32::from_rgb(59, 63, 70);
pub const DESK_TEXT: Color32 = Color32::from_rgb(196, 200, 207);

// ---------------------------------------------------------------------------
// Symbole: Windows = Segoe Fluent Icons / MDL2, macOS und Android = Material Icons (mitgeliefert)

macro_rules! icon {
    ($name:ident, $win:literal, $android:literal) => {
        #[cfg(windows)]
        #[allow(dead_code)]
        pub const $name: &str = $win;
        #[cfg(not(windows))]
        #[allow(dead_code)]
        pub const $name: &str = $android;
    };
}
icon!(IC_SHARE, "\u{E72D}", "\u{E80D}");
icon!(IC_MORE, "\u{E712}", "\u{E5D4}");

icon!(IC_OPEN, "\u{E8E5}", "\u{E2C8}");
icon!(IC_SAVE, "\u{E74E}", "\u{E161}");
icon!(IC_SAVE_AS, "\u{E792}", "\u{EB60}");
icon!(IC_PRINT, "\u{E749}", "\u{E8AD}");
icon!(IC_EXPORT, "\u{EE71}", "\u{E413}");
icon!(IC_MERGE, "\u{E81E}", "\u{E53B}");
icon!(IC_SELECT, "\u{E8B0}", "\u{E913}");
icon!(IC_HIGHLIGHT, "\u{E7E6}", "\u{E25F}");
icon!(IC_TEXT, "\u{E8D2}", "\u{E262}");
icon!(IC_IMAGE, "\u{EB9F}", "\u{E43E}");
icon!(IC_PEN, "\u{E76D}", "\u{E746}");
icon!(IC_ERASE, "\u{E75C}", "\u{E3C6}");
icon!(IC_UNDO, "\u{E7A7}", "\u{E166}");
icon!(IC_REDO, "\u{E7A6}", "\u{E15A}");
icon!(IC_ZOOM_IN, "\u{E8A3}", "\u{E8FF}");
icon!(IC_ZOOM_OUT, "\u{E71F}", "\u{E900}");
icon!(IC_FIT, "\u{E9A6}", "\u{EA10}");
icon!(IC_SEARCH, "\u{E721}", "\u{E8B6}");
icon!(IC_FULLSCREEN, "\u{E740}", "\u{E5D0}");
icon!(IC_FULLSCREEN_EXIT, "\u{E73F}", "\u{E5D1}");
icon!(IC_CLOSE, "\u{E711}", "\u{E5CD}");
icon!(IC_UP, "\u{E70E}", "\u{E316}");
icon!(IC_DOWN, "\u{E70D}", "\u{E313}");
icon!(IC_DELETE, "\u{E74D}", "\u{E872}");
icon!(IC_ROTATE, "\u{E7AD}", "\u{E41A}");
icon!(IC_ADD, "\u{E710}", "\u{E145}");
icon!(IC_GRID, "\u{E8A9}", "\u{E9B0}");
icon!(IC_COPY, "\u{E8C8}", "\u{E14D}");
icon!(IC_PASTE, "\u{E77F}", "\u{E14F}");
icon!(IC_CUT, "\u{E8C6}", "\u{E14E}");
icon!(IC_EDIT, "\u{E70F}", "\u{E3C9}");
icon!(IC_INFO, "\u{E946}", "\u{E88E}");
icon!(IC_STAR, "\u{E734}", "\u{E838}");
icon!(IC_PAGE, "\u{E7C3}", "\u{E873}");
icon!(IC_SORT, "\u{E8CB}", "\u{E8D5}");
icon!(IC_LANG, "\u{F2B7}", "\u{E8E2}");
icon!(IC_FOLDER_ADD, "\u{E8F4}", "\u{E2CC}");
icon!(IC_CHECK, "\u{E73E}", "\u{E5CA}");
icon!(IC_LOCK, "\u{E72E}", "\u{E897}");
icon!(IC_UNLOCK, "\u{E785}", "\u{E898}");
icon!(IC_SEND, "\u{E8A7}", "\u{E89E}");
icon!(IC_CONVERT, "\u{EA90}", "\u{E415}");
icon!(IC_MOVE, "\u{E7C2}", "\u{E89F}");
icon!(IC_EDIT_TEXT, "\u{E8AC}", "\u{E745}");
icon!(IC_ARROW_UP, "\u{E74A}", "\u{E5D8}");
icon!(IC_ARROW_DOWN, "\u{E74B}", "\u{E5DB}");
icon!(IC_TO_TOP, "\u{E74A}", "\u{E25A}");
icon!(IC_TO_BOTTOM, "\u{E74B}", "\u{E258}");
icon!(IC_SELECT_ALL, "\u{E8B3}", "\u{E162}");
icon!(IC_PREV, "\u{E76B}", "\u{E5CB}");
icon!(IC_NEXT, "\u{E76C}", "\u{E5CC}");

/// Beschriftung „In PDF umwandeln“ (Android: nur Bilder).
fn convert_label(menu: bool) -> &'static str {
    match (platform::TOUCH, menu) {
        (true, false) => t("Bilder in PDF", "Images to PDF"),
        (true, true) => t("Bilder in PDF umwandeln …", "Convert images to PDF …"),
        (false, false) => t("In PDF umwandeln", "Convert to PDF"),
        (false, true) => t("In PDF umwandeln …", "Convert to PDF …"),
    }
}

fn convert_tip() -> &'static str {
    if platform::TOUCH {
        t("Fotos oder Bilder zu einer PDF zusammenfassen", "Combine photos or images into one PDF")
    } else {
        t(
            "Bilder zu einer PDF zusammenfassen oder Word-Dokumente umwandeln (Word-Dokumente benötigen Microsoft Word oder LibreOffice)",
            "Combine images into one PDF or convert Word documents (Word documents need Microsoft Word or LibreOffice)",
        )
    }
}

fn icon_family() -> FontFamily {
    FontFamily::Name("icons".into())
}

/// Symbol + Text in einer Zeile.
pub fn il(icon: &str, text: &str) -> WidgetText {
    il_c(icon, text, INK)
}

pub fn il_c(icon: &str, text: &str, color: Color32) -> WidgetText {
    let mut job = LayoutJob::default();
    job.append(
        icon,
        0.0,
        TextFormat { font_id: FontId::new(15.0, icon_family()), color, valign: Align::Center, ..Default::default() },
    );
    if !text.is_empty() {
        job.append(
            text,
            7.0,
            TextFormat { font_id: FontId::proportional(14.0), color, valign: Align::Center, ..Default::default() },
        );
    }
    job.into()
}

/// Symbol „Abdecken“: Textzeilen, deren rechte Hälfte von einem Block verdeckt ist.
/// Selbst gezeichnet (Maske, wird eingefärbt), weil die Symbolschriften nichts Passendes haben.
fn cover_icon(ctx: &egui::Context) -> egui::TextureHandle {
    mask_icon(ctx, "cover_icon", |x, y| {
        // Block über der rechten Hälfte der mittleren Zeilen (mit kleinem Abstand rundherum)
        let block = x >= 11.5 && x <= 21.5 && y >= 7.0 && y <= 17.0;
        if block {
            return true;
        }
        if x >= 10.0 && x <= 23.0 && y >= 5.5 && y <= 18.5 {
            return false; // Lücke um den Block
        }
        // Textzeilen: oberste und unterste laufen durch, die mittleren verschwinden unter dem Block
        let lines: [(f32, f32); 5] = [(3.5, 21.5), (8.5, 21.5), (12.0, 21.5), (15.5, 21.5), (20.5, 14.0)];
        lines.iter().any(|&(ly, end)| x >= 2.5 && x <= end && (y - ly).abs() <= 0.9)
    })
}

/// Einfarbiges Symbol aus einer Formfunktion auf einem 24×24-Raster (Maske, wird eingefärbt).
fn mask_icon(ctx: &egui::Context, name: &str, inside: impl Fn(f32, f32) -> bool) -> egui::TextureHandle {
    let id = Id::unique(("mask_icon_tex", name));
    if let Some(t) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)) {
        return t;
    }
    const N: usize = 96; // Raster 24×24 mit 4-fachem Supersampling
    const SS: usize = 4;
    let mut px = Vec::with_capacity(N * N);
    for py in 0..N {
        for pxx in 0..N {
            let mut hits = 0;
            for sy in 0..SS {
                for sx in 0..SS {
                    let x = (pxx as f32 + (sx as f32 + 0.5) / SS as f32) * 24.0 / N as f32;
                    let y = (py as f32 + (sy as f32 + 0.5) / SS as f32) * 24.0 / N as f32;
                    if inside(x, y) {
                        hits += 1;
                    }
                }
            }
            let a = (hits * 255 / (SS * SS)) as u8;
            px.push(Color32::from_rgba_premultiplied(a, a, a, a));
        }
    }
    let img = ColorImage::new([N, N], px);
    let t = ctx.load_texture(name, img, TextureOptions::LINEAR);
    ctx.data_mut(|d| d.insert_temp(id, t.clone()));
    t
}

/// Knopfinhalt mit dem Abdecken-Symbol (Größe `s`) und optionalem Text.
fn cover_button<'a>(ctx: &egui::Context, s: f32, text: &str, color: Color32) -> Button<'a> {
    let img = egui::Image::new(&cover_icon(ctx)).fit_to_exact_size(vec2(s, s)).tint(color);
    if text.is_empty() {
        Button::image(img)
    } else {
        Button::image_and_text(img, RichText::new(text).size(14.0).color(color))
    }
}

fn icon_btn(ui: &mut Ui, icon: &str, tip: &str) -> egui::Response {
    ui.add(Button::new(il(icon, "")).min_size(vec2(32.0, 30.0))).on_hover_text(tip)
}

/// Dialog, der bei eingeblendeter Bildschirmtastatur über ihr zentriert wird.
fn modal(ctx: &egui::Context, id: Id) -> egui::Modal {
    let [.., ime] = platform::insets_px();
    let lift = ime as f32 / ctx.pixels_per_point() / 2.0;
    egui::Modal::new(id).area(egui::Modal::default_area(id).anchor(Align2::CENTER_CENTER, vec2(0.0, -lift)))
}

fn heading(text: &str) -> RichText {
    RichText::new(text).family(FontFamily::Name("strong".into())).size(17.0).color(INK)
}

/// Papierformat lesbar: „A4 Hochformat“ oder „210 × 297 mm“.
fn paper_label(size: Vec2) -> String {
    let (w, h) = (size.x * 25.4 / 72.0, size.y * 25.4 / 72.0);
    let orient = if w > h { t("Querformat", "landscape") } else { t("Hochformat", "portrait") };
    let (a, b) = (w.min(h), w.max(h));
    for (name, x, y) in [("A3", 297.0, 420.0), ("A4", 210.0, 297.0), ("A5", 148.0, 210.0), ("Letter", 215.9, 279.4), ("Legal", 215.9, 355.6)] {
        if (a - x).abs() < 2.5 && (b - y).abs() < 2.5 {
            return format!("{name} {orient}");
        }
    }
    format!("{:.0} × {:.0} mm", w, h)
}

/// Dialogbreite, die auch auf schmale Bildschirme passt.
fn fit_width(ui: &Ui, w: f32) -> f32 {
    w.min(ui.ctx().content_rect().width() - 56.0).max(200.0)
}

fn vsep(ui: &mut Ui) {
    ui.add_space(4.0);
    let (r, _) = ui.allocate_exact_size(vec2(1.0, 22.0), Sense::hover());
    ui.painter().rect_filled(r, 0.0, LINE);
    ui.add_space(4.0);
}

/// Text auf eine Zeile kürzen, Mitte durch „…“ ersetzen (Anfang und Dateiendung bleiben sichtbar).
fn elide_middle(p: &egui::Painter, s: &str, font: &FontId, max_w: f32) -> String {
    let width = |t: &str| p.layout_no_wrap(t.to_string(), font.clone(), INK).size().x;
    if width(s) <= max_w {
        return s.to_string();
    }
    let chars: Vec<char> = s.chars().collect();
    let make = |k: usize| {
        let tail = (k * 2 / 5).min(chars.len());
        let head = k - tail;
        let mut out: String = chars[..head].iter().collect();
        out.push('…');
        out.extend(&chars[chars.len() - tail..]);
        out
    };
    // größte Zeichenzahl suchen, die noch passt
    let (mut lo, mut hi) = (0, chars.len());
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        if width(&make(mid)) <= max_w { lo = mid } else { hi = mid - 1 }
    }
    make(lo)
}

pub fn setup_style(ctx: &egui::Context) {
    ctx.set_theme(egui::Theme::Light);
    if platform::TOUCH {
        // Ein Finger wackelt beim Tippen mehr als eine Maus: sonst wird aus einem Tipp
        // (und damit aus einem Doppeltipp) schnell ein Ziehen.
        ctx.options_mut(|o| {
            o.input_options.max_click_dist = 16.0;
            o.input_options.max_double_click_delay = 0.5;
        });
    }
    ctx.style_mut_of(egui::Theme::Light, |s| {
        s.spacing.item_spacing = vec2(6.0, 4.0);
        s.spacing.button_padding = vec2(8.0, 5.0);
        s.spacing.interact_size.y = if platform::TOUCH { 40.0 } else { 28.0 };
        if platform::TOUCH {
            s.spacing.button_padding = vec2(10.0, 8.0);
            s.spacing.item_spacing = vec2(8.0, 6.0);
            s.interaction.tooltip_delay = 10.0; // keine Tooltips auf dem Handy
        }
        s.spacing.menu_margin = Margin::same(6);
        s.text_styles.insert(TextStyle::Body, FontId::proportional(14.0));
        s.text_styles.insert(TextStyle::Button, FontId::proportional(14.0));
        s.text_styles.insert(TextStyle::Small, FontId::proportional(12.0));
        s.text_styles.insert(TextStyle::Heading, FontId::new(20.0, FontFamily::Name("strong".into())));

        let v = &mut s.visuals;
        v.panel_fill = CHROME;
        v.window_fill = Color32::WHITE;
        v.extreme_bg_color = Color32::WHITE;
        v.faint_bg_color = RAIL;
        v.hyperlink_color = RED;
        v.window_corner_radius = CornerRadius::same(10);
        v.menu_corner_radius = CornerRadius::same(8);
        v.window_stroke = Stroke::new(1.0, LINE);
        v.selection.bg_fill = RED_SOFT;
        v.selection.stroke = Stroke::new(1.5, RED);
        v.text_cursor.stroke = Stroke::new(2.0, RED);

        let r6 = CornerRadius::same(6);
        let w = &mut v.widgets;
        w.noninteractive.fg_stroke = Stroke::new(1.0, INK);
        w.noninteractive.bg_stroke = Stroke::new(1.0, LINE);
        w.noninteractive.corner_radius = r6;

        w.inactive.weak_bg_fill = Color32::TRANSPARENT;
        w.inactive.bg_fill = SEGMENT;
        w.inactive.bg_stroke = Stroke::NONE;
        w.inactive.fg_stroke = Stroke::new(1.0, INK);
        w.inactive.corner_radius = r6;

        w.hovered.weak_bg_fill = HOVER;
        w.hovered.bg_fill = HOVER;
        w.hovered.bg_stroke = Stroke::new(1.0, Color32::from_rgb(205, 208, 214));
        w.hovered.fg_stroke = Stroke::new(1.5, INK);
        w.hovered.corner_radius = r6;
        w.hovered.expansion = 0.0;

        w.active.weak_bg_fill = LINE;
        w.active.bg_fill = LINE;
        w.active.bg_stroke = Stroke::new(1.0, Color32::from_rgb(190, 194, 201));
        w.active.fg_stroke = Stroke::new(1.5, INK);
        w.active.corner_radius = r6;
        w.active.expansion = 0.0;

        w.open.weak_bg_fill = HOVER;
        w.open.bg_fill = HOVER;
        w.open.corner_radius = r6;
    });
}

// ===========================================================================

impl eframe::App for SpeedyApp {
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        eframe::set_value(storage, "settings", &self.s);
    }

    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        #[cfg(target_os = "macos")]
        crate::macos::fix_quit_menu();
        #[cfg(mobile)]
        {
            let evs = platform::take_text_input();
            if !evs.is_empty() {
                ctx.input_mut(|i| i.events.extend(evs));
            }
        }
        if self.em_factor == 0.0 {
            // Verhältnis egui-Schriftgröße → PDF-Schriftgröße (Arial: Breite von „M“ = 1706/2048 em)
            let w = self.layout_text("MMMMMMMMMM", 100.0, Color32::BLACK, false).size().x;
            self.em_factor = if self.has_arial && w > 0.0 { w / (100.0 * 10.0 * 1706.0 / 2048.0) } else { 1.0 };
        }
        self.handle_platform_events();
        self.poll_job(&ctx);
        self.handle_close(&ctx);
        self.handle_dropped_files(&ctx);
        self.update_title(&ctx);

        let compact = self.compact(&ctx);
        // Vollbild (Touch): nur beim Lesen eines Dokuments; „Zurück“ beendet es
        if platform::take_back() || self.doc.is_none() || self.view != View::Read {
            self.fullscreen = false;
        }
        if self.fullscreen != self.fullscreen_shown {
            self.fullscreen_shown = self.fullscreen;
            platform::set_fullscreen(self.fullscreen);
        }
        let full = self.fullscreen;
        if platform::TOUCH {
            self.safe_area(ui);
        }
        if full {
            // keine Leisten
        } else if compact {
            self.toolbar_compact(ui);
            self.bottom_bar(ui);
            if self.tabs.len() > 1 {
                self.tab_bar(ui);
            }
        } else {
            self.toolbar(ui);
            if self.doc.is_some() || self.tabs.len() > 1 {
                self.tab_bar(ui);
            }
        }
        if self.search.open && self.doc.is_some() && self.view == View::Read && !full {
            self.search_bar(ui);
        }
        if !compact {
            self.status_bar(ui);
        }
        if self.doc.is_some() && self.view == View::Read && !self.s.hide_sidebar && !compact {
            self.sidebar(ui);
        }
        let fill = if self.doc.is_some() { DESK } else { RAIL };
        egui::CentralPanel::default().frame(Frame::new().fill(fill)).show(ui, |ui| {
            if self.doc.is_none() {
                self.welcome(ui);
            } else if self.view == View::Organize {
                self.organizer(ui);
            } else {
                self.canvas(ui);
            }
        });

        if full {
            self.fullscreen_exit_button(&ctx);
        }
        self.dialogs(&ctx);
        // Wichtige Einstellungen (z. B. Sprache) sofort sichern – Android kann die App jederzeit beenden
        if self.save_settings_now {
            self.save_settings_now = false;
            if let Some(st) = frame.storage_mut() {
                eframe::set_value(st, "settings", &self.s);
                st.flush();
            }
        }
        if self.doc.is_some() && self.view == View::Read {
            self.shortcuts(&ctx);
        } else {
            self.global_shortcuts(&ctx);
        }

        // Android/iOS: Bildschirmtastatur zeigen, solange ein Textfeld den Fokus hat
        #[cfg(mobile)]
        {
            let want = ctx.egui_wants_keyboard_input();
            // Antippen bei aktivem Textfeld holt die Tastatur zurück
            // (falls sie zwischendurch mit „Zurück“ geschlossen wurde).
            let tapped = want && ctx.input(|i| i.pointer.any_released());
            // In Passwortdialogen nur Passwortfelder → Tastatur im Passwortmodus
            let pw = self.password.is_some() || self.pw_dlg.is_some();
            if want != self.keyboard_shown || tapped || (want && pw != self.keyboard_password) {
                self.keyboard_shown = want;
                self.keyboard_password = pw;
                platform::show_keyboard(want, pw);
            }
            // winit würde die Tastatur sonst zusätzlich selbst ein-/ausblenden und
            // sich mit der Java-Brücke ins Gehege kommen.
            ctx.output_mut(|o| o.ime = None);
        }
    }
}

impl SpeedyApp {
    #[cfg(mobile)]
    pub(super) fn handle_close(&mut self, _ctx: &egui::Context) {}

    #[cfg(not(mobile))]
    pub(super) fn handle_close(&mut self, ctx: &egui::Context) {
        if !ctx.input(|i| i.viewport().close_requested()) || self.allow_close {
            return;
        }
        let dirty: Vec<usize> = self.tab_infos().iter().enumerate().filter(|(_, (_, d))| *d).map(|(i, _)| i).collect();
        if dirty.is_empty() {
            return;
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        // Jeden geänderten Tab zeigen und einzeln fragen
        for i in dirty {
            self.switch_tab(i);
            if !self.confirm_discard() {
                return;
            }
            self.dirty = false;
        }
        self.allow_close = true;
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }

    fn handle_dropped_files(&mut self, ctx: &egui::Context) {
        let files: Vec<PathBuf> = ctx.input(|i| {
            i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).filter(|p| !p.as_os_str().is_empty()).collect()
        });
        if files.is_empty() {
            return;
        }
        let is_pdf = |p: &PathBuf| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf"));
        let name = |p: &PathBuf| p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        let is_office = |p: &PathBuf| crate::office::is_office(&name(p));
        let pdfs: Vec<PathBuf> = files.iter().filter(|p| is_pdf(p)).cloned().collect();
        // Word-Dokumente werden umgewandelt; Bilder nur, wenn kein Dokument offen ist –
        // sonst werden sie wie bisher auf die Seite gelegt.
        let convert: Vec<PathBuf> = files
            .iter()
            .filter(|p| !is_pdf(p) && (is_office(p) || (self.doc.is_none() && pdfs.is_empty())))
            .cloned()
            .collect();
        for p in &pdfs {
            // Jede PDF in einem eigenen Tab
            self.open_path(p);
        }
        if !convert.is_empty() {
            let mut picked = Vec::new();
            for p in &convert {
                match std::fs::read(p) {
                    Ok(bytes) => picked.push(platform::Picked { name: name(p), location: None, bytes }),
                    Err(e) => self.error = Some(format!("{}\n{e}", p.display())),
                }
            }
            self.open_files(picked);
        } else if pdfs.is_empty() && self.doc.is_some() {
            for p in files {
                self.insert_image_file(&p, None);
            }
        }
    }

    /// Kürzel, die auch ohne Dokument bzw. in der Seitenübersicht gelten.
    fn global_shortcuts(&mut self, ctx: &egui::Context) {
        if self.password.is_some() || self.pw_dlg.is_some() || self.export_dlg.is_some() || self.print_dlg.is_some() || self.error.is_some() || self.merge.is_some() {
            return;
        }
        let cmd = |k: Key| ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, k));
        if cmd(Key::O) {
            self.dialog_open();
        }
        self.tab_shortcuts(ctx);
        if self.doc.is_none() {
            return;
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::S)) {
            self.save(true);
        } else if cmd(Key::S) {
            self.save(false);
        }
        if cmd(Key::P) {
            self.start_print();
        }
        // Während einer Eingabe gehört Rückgängig dem Eingabefeld
        if self.form_edit.is_some() || self.line_edit.is_some() {
            return;
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z)) || cmd(Key::Y) {
            self.restore(false);
        } else if cmd(Key::Z) {
            self.restore(true);
        }
    }

    // -----------------------------------------------------------------------
    // Handy-Layout

    /// Handy-Darstellung: Touch-Gerät oder sehr schmales Fenster.
    fn compact(&self, ctx: &egui::Context) -> bool {
        platform::TOUCH || ctx.content_rect().width() < 760.0
    }

    /// Abstand für Status-/Navigationsleiste und Bildschirmtastatur (Android, randlos).
    fn safe_area(&mut self, ui: &mut Ui) {
        let ppp = ui.ctx().pixels_per_point();
        let [left, top, right, bottom, ime] = platform::insets_px();
        let top = top as f32 / ppp;
        let bottom = bottom.max(ime) as f32 / ppp;
        let fill = if self.fullscreen { DESK } else { CHROME };
        // Querformat: Notch bzw. Kamera seitlich
        for (id, w, left_side) in [("safe_left", left as f32 / ppp, true), ("safe_right", right as f32 / ppp, false)] {
            if w > 0.0 {
                let panel = if left_side { egui::Panel::left(id) } else { egui::Panel::right(id) };
                panel.exact_size(w).resizable(false).show_separator_line(false).frame(Frame::new().fill(fill)).show(ui, |_| {});
            }
        }
        if top > 0.0 {
            egui::Panel::top("safe_top").exact_size(top).show_separator_line(false).frame(Frame::new().fill(fill)).show(ui, |_| {});
        }
        if bottom > 0.0 {
            egui::Panel::bottom("safe_bottom").exact_size(bottom).show_separator_line(false).frame(Frame::new().fill(fill)).show(ui, |_| {});
        }
    }

    /// Vollbild: halbtransparenter Knopf oben rechts zum Verlassen.
    fn fullscreen_exit_button(&mut self, ctx: &egui::Context) {
        let top = platform::insets_px()[1] as f32 / ctx.pixels_per_point();
        egui::Area::new(Id::unique("fullscreen_exit"))
            .anchor(Align2::RIGHT_TOP, vec2(-10.0, top + 10.0))
            .show(ctx, |ui| {
                // kompakter dunkler Kreis mit großem Symbol, gut lesbar auf hellen und dunklen Seiten
                let (rect, resp) = ui.allocate_exact_size(vec2(40.0, 40.0), Sense::click());
                let p = ui.painter();
                let fill = if resp.is_pointer_button_down_on() { Color32::from_rgba_unmultiplied(20, 22, 26, 230) } else { Color32::from_rgba_unmultiplied(40, 43, 49, 200) };
                p.circle(rect.center(), 20.0, fill, Stroke::new(1.0, Color32::from_white_alpha(60)));
                p.text(rect.center(), Align2::CENTER_CENTER, IC_FULLSCREEN_EXIT, FontId::new(24.0, icon_family()), Color32::WHITE);
                if resp.clicked() {
                    self.fullscreen = false;
                }
            });
    }

    fn toolbar_compact(&mut self, ui: &mut Ui) {
        let has_doc = self.doc.is_some();
        egui::Panel::top("toolbar")
            .frame(Frame::new().fill(CHROME).inner_margin(Margin::symmetric(6, 4)))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    self.cat_menu(ui);
                    // Knöpfe zuerst (rechts), der Dateiname bekommt nur den Platz dazwischen
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        self.compact_buttons(ui, has_doc);
                        if let Some(d) = &self.doc {
                            let name = d.name.clone().unwrap_or_else(|| t("Unbenannt", "Untitled").into());
                            let name = if self.dirty { format!("{name} •") } else { name };
                            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                                ui.add(egui::Label::new(RichText::new(name).color(INK).size(14.0)).truncate());
                            });
                        }
                    });
                });
            });
    }

    fn compact_buttons(&mut self, ui: &mut Ui, has_doc: bool) {
        if !has_doc {
            return;
        }
        if self.view == View::Read {
            let r = ui.add(Button::selectable(self.search.open, il(IC_SEARCH, "")).min_size(vec2(44.0, 40.0)));
            if r.clicked() {
                self.search.open = !self.search.open;
                self.search.focus = self.search.open;
            }
            if platform::TOUCH && ui.add(Button::new(il(IC_FULLSCREEN, "")).min_size(vec2(44.0, 40.0))).clicked() {
                // Vollbild zum Lesen: Werkzeug zurück auf Auswahl, Suche zu
                self.finish_editing();
                self.tool = Tool::Select;
                self.search.open = false;
                self.fullscreen = true;
            }
        }
        let org = self.view == View::Organize;
        let b = Button::new(il_c(if org { IC_CHECK } else { IC_GRID }, "", if org { Color32::WHITE } else { INK }))
            .fill(if org { RED } else { Color32::TRANSPARENT })
            .min_size(vec2(44.0, 40.0));
        if ui.add(b).clicked() {
            self.toggle_organize();
        }
        ui.add_enabled_ui(!self.redo.is_empty(), |ui| {
            if ui.add(Button::new(il(IC_REDO, "")).min_size(vec2(44.0, 40.0))).clicked() {
                self.restore(false);
            }
        });
        ui.add_enabled_ui(!self.undo.is_empty(), |ui| {
            if ui.add(Button::new(il(IC_UNDO, "")).min_size(vec2(44.0, 40.0))).clicked() {
                self.restore(true);
            }
        });
    }

    /// Untere Leiste auf dem Handy: Werkzeuge (Lesen) bzw. Seitenaktionen (Übersicht).
    fn bottom_bar(&mut self, ui: &mut Ui) {
        if self.doc.is_none() {
            return;
        }
        egui::Panel::bottom("tools")
            .frame(Frame::new().fill(CHROME).inner_margin(Margin::symmetric(6, 6)))
            .show(ui, |ui| {
                if self.view == View::Organize {
                    ui.horizontal_wrapped(|ui| self.organize_actions(ui));
                    return;
                }
                if matches!(self.tool, Tool::Highlight | Tool::Pen | Tool::Text)
                    || (self.tool == Tool::Select && self.selected_item.and_then(|id| self.item(id)).is_some_and(|it| matches!(it.kind, Kind::Text { .. })))
                {
                    ui.horizontal(|ui| self.tool_options(ui));
                    ui.add_space(4.0);
                }
                if !self.status.is_empty() && self.job.is_some() {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(RichText::new(&self.status).color(MUTED).size(12.0));
                    });
                }
                let tools: [(Option<Tool>, &str); 7] = [
                    (Some(Tool::Select), IC_SELECT),
                    (Some(Tool::Highlight), IC_HIGHLIGHT),
                    (Some(Tool::Text), IC_TEXT),
                    (Some(Tool::EditText), IC_EDIT_TEXT),
                    (Some(Tool::Pen), IC_PEN),
                    (Some(Tool::Whiteout), IC_ERASE),
                    // „Bild einfügen“ ist eine Aktion, kein Werkzeug – daher ganz hinten
                    (None, IC_IMAGE),
                ];
                let w = (ui.available_width() - 6.0 * 4.0) / 7.0;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    for (tool, ic) in tools {
                        let sel = tool.is_some_and(|t| t == self.tool);
                        let col = if sel { Color32::WHITE } else { INK };
                        let mut job = LayoutJob::default();
                        job.append(ic, 0.0, TextFormat { font_id: FontId::new(22.0, icon_family()), color: col, valign: Align::Center, ..Default::default() });
                        let b = if tool == Some(Tool::Whiteout) { cover_button(ui.ctx(), 24.0, "", col) } else { Button::new(job) };
                        let b = b.fill(if sel { RED } else { Color32::TRANSPARENT }).min_size(vec2(w, 46.0));
                        if ui.add(b).clicked() {
                            match tool {
                                Some(t) => {
                                    self.finish_editing();
                                    self.tool = t;
                                    if t != Tool::Select {
                                        self.selected_item = None;
                                    }
                                }
                                None => self.insert_image_dialog(),
                            }
                        }
                    }
                });
            });
    }

    /// Strg+W schließt, Strg+Tab / Strg+Umschalt+Tab wechselt den Tab.
    pub(super) fn tab_shortcuts(&mut self, ctx: &egui::Context) {
        let n = self.tabs.len();
        if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::W)) && (self.doc.is_some() || n > 1) {
            self.close_tab(self.active);
        }
        if n > 1 {
            if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Tab)) {
                self.switch_tab((self.active + n - 1) % n);
            } else if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Tab)) {
                self.switch_tab((self.active + 1) % n);
            }
        }
    }

    // -----------------------------------------------------------------------
    // Werkzeugleiste

    fn toolbar(&mut self, ui: &mut Ui) {
        let has_doc = self.doc.is_some();
        egui::Panel::top("toolbar")
            .frame(Frame::new().fill(CHROME).inner_margin(Margin::symmetric(10, 7)))
            .show(ui, |ui| {
                let full = ui.available_rect_before_wrap();
                let row = Rect::from_min_size(full.min, vec2(full.width(), 30.0));
                // Rechte Gruppe zuerst: Sie bekommt immer ihren Platz.
                let right_w = if has_doc {
                    let narrow = row.width() < 1180.0;
                    ui.scope_builder(egui::UiBuilder::new().max_rect(row).layout(Layout::right_to_left(Align::Center)), |ui| {
                        self.toolbar_right(ui, narrow);
                    })
                    .response
                    .rect
                    .width()
                } else {
                    0.0
                };
                // Linke Gruppe im Rest; reicht der Platz nicht, nur Symbole statt Beschriftungen.
                let left_rect = Rect::from_min_max(row.min, pos2((row.max.x - right_w - 12.0).max(row.min.x), row.max.y));
                // Stufe 0: mit Beschriftungen; 1: nur Symbole;
                // 2: zusätzlich Drucken/Als Bild/Zusammenfügen ausblenden (bleiben im Katzen-Menü)
                let w = left_rect.width();
                let stage = if w >= self.toolbar_need { 0 } else if w >= self.toolbar_need_icons { 1 } else { 2 };
                let used = ui
                    .scope_builder(egui::UiBuilder::new().max_rect(left_rect).layout(Layout::left_to_right(Align::Center)), |ui| {
                        ui.set_clip_rect(left_rect.intersect(ui.clip_rect()));
                        self.toolbar_left(ui, stage == 0, stage < 2);
                    })
                    .response
                    .rect;
                match stage {
                    0 => self.toolbar_need = used.width() + 1.0,
                    1 => self.toolbar_need_icons = used.width() + 1.0,
                    _ => {}
                }
            });
    }

    fn toolbar_left(&mut self, ui: &mut Ui, labels: bool, file_icons: bool) {
        let has_doc = self.doc.is_some();
        self.cat_menu(ui);
        ui.add_space(2.0);
        if icon_btn(ui, IC_OPEN, t("PDF öffnen (Strg+O) – mehrere möglich, jede in eigenem Tab", "Open PDF (Ctrl+O) – several at once, each in its own tab")).clicked() {
            self.dialog_open();
        }
        ui.add_enabled_ui(has_doc, |ui| {
            let tip = t("Speichern (Strg+S)\nSpeichern unter: Strg+Umschalt+S", "Save (Ctrl+S)\nSave as: Ctrl+Shift+S");
            if icon_btn(ui, IC_SAVE, tip).clicked() {
                self.save(false);
            }
            if file_icons && icon_btn(ui, IC_PRINT, t("Drucken (Strg+P)", "Print (Ctrl+P)")).clicked() {
                self.start_print();
            }
            if file_icons && icon_btn(ui, IC_EXPORT, t("Als Bild exportieren (PNG/JPG)", "Export as image (PNG/JPG)")).clicked() {
                self.open_export_dialog();
            }
        });
        if file_icons && icon_btn(ui, IC_MERGE, t("PDFs zusammenfügen", "Merge PDFs")).clicked() {
            self.open_merge_dialog();
        }
        if has_doc {
            vsep(ui);
            match self.view {
                View::Read => {
                    self.tool_segment(ui, labels);
                    self.tool_options(ui);
                }
                View::Organize => self.organize_actions(ui),
            }
        }
    }

    /// Rechte Gruppe (von rechts nach links aufgebaut).
    fn toolbar_right(&mut self, ui: &mut Ui, narrow: bool) {
        if self.view == View::Read {
            let r = ui.add(Button::selectable(self.search.open, il(IC_SEARCH, "")).min_size(vec2(32.0, 30.0)));
            if r.on_hover_text(t("Suchen (Strg+F)", "Find (Ctrl+F)")).clicked() {
                self.search.open = !self.search.open;
                self.search.focus = self.search.open;
            }
            self.page_box(ui);
        }
        vsep(ui);
        ui.add_enabled_ui(!self.redo.is_empty(), |ui| {
            if icon_btn(ui, IC_REDO, t("Wiederholen (Strg+Y)", "Redo (Ctrl+Y)")).clicked() {
                self.restore(false);
            }
        });
        ui.add_enabled_ui(!self.undo.is_empty(), |ui| {
            if icon_btn(ui, IC_UNDO, t("Rückgängig (Strg+Z)", "Undo (Ctrl+Z)")).clicked() {
                self.restore(true);
            }
        });
        vsep(ui);
        if self.view == View::Read {
            self.rotate_buttons(ui, narrow);
            ui.add_space(4.0);
        }
        let org = self.view == View::Organize;
        let label = if org { t("Fertig", "Done") } else if narrow { "" } else { t("Seiten", "Pages") };
        let icon = if org { IC_CHECK } else { IC_GRID };
        let col = if org { Color32::WHITE } else { INK };
        let b = Button::new(il_c(icon, label, col)).fill(if org { RED } else { Color32::TRANSPARENT }).min_size(vec2(32.0, 30.0));
        let tip = t("Seitenübersicht: sortieren, drehen, löschen", "Page overview: sort, rotate, delete");
        if ui.add(b).on_hover_text(tip).clicked() {
            self.toggle_organize();
        }
    }

    /// „90°“ dreht die aktuelle Seite; das Dreieck daneben bietet „Alle Seiten“.
    fn rotate_buttons(&mut self, ui: &mut Ui, narrow: bool) {
        let n = self.doc.as_ref().map(|d| d.page_count()).unwrap_or(0);
        let cp = self.current_page;
        let mut op = None;
        Frame::new().fill(SEGMENT).corner_radius(8).inner_margin(Margin::same(2)).show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            // rechts→links: zuerst das Dreieck, dann der Hauptknopf
            let mut job = LayoutJob::default();
            job.append(IC_DOWN, 0.0, TextFormat { font_id: FontId::new(10.0, icon_family()), color: INK, valign: Align::Center, ..Default::default() });
            egui::containers::menu::MenuButton::from_button(Button::new(job).min_size(vec2(20.0, 26.0)))
                .ui(ui, |ui| {
                    ui.set_min_width(230.0);
                    if ui.button(il(IC_ROTATE, t("Aktuelle Seite rechts drehen", "Rotate current page right"))).clicked() {
                        op = Some(PageOp::Rotate(vec![cp], true));
                        ui.close();
                    }
                    if ui.button(il(IC_ROTATE, t("Aktuelle Seite links drehen", "Rotate current page left"))).clicked() {
                        op = Some(PageOp::Rotate(vec![cp], false));
                        ui.close();
                    }
                    ui.separator();
                    if ui.button(il(IC_ROTATE, t("Alle Seiten rechts drehen", "Rotate all pages right"))).clicked() {
                        op = Some(PageOp::Rotate((0..n).collect(), true));
                        ui.close();
                    }
                    if ui.button(il(IC_ROTATE, t("Alle Seiten links drehen", "Rotate all pages left"))).clicked() {
                        op = Some(PageOp::Rotate((0..n).collect(), false));
                        ui.close();
                    }
                })
                .0
                .on_hover_text(t("Weitere Drehoptionen – auch alle Seiten", "More rotation options – including all pages"));
            let b = Button::new(il(IC_ROTATE, if narrow { "" } else { "90°" })).min_size(vec2(30.0, 26.0));
            if ui.add(b).on_hover_text(t("Aktuelle Seite um 90° im Uhrzeigersinn drehen", "Rotate current page 90° clockwise")).clicked() {
                op = Some(PageOp::Rotate(vec![cp], true));
            }
        });
        if let Some(op) = op {
            self.page_op(op);
        }
    }

    /// Tab-Leiste: ein Tab pro geöffnetem Dokument.
    fn tab_bar(&mut self, ui: &mut Ui) {
        let infos = self.tab_infos();
        let mut switch = None;
        let mut close = None;
        let mut rects = Vec::with_capacity(infos.len());
        let drop_tab = self.page_drag.as_ref().and_then(|_| {
            let p = ui.ctx().pointer_interact_pos()?;
            self.tab_rects.iter().position(|r| r.contains(p)).filter(|&i| i != self.active)
        });
        egui::Panel::top("tabs")
            .show_separator_line(false)
            .frame(Frame::new().fill(CHROME).inner_margin(Margin { left: 8, right: 8, top: 2, bottom: 0 }))
            .show(ui, |ui| {
                ScrollArea::horizontal().id_salt("tab_scroll").auto_shrink([false, true]).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        for (i, (name, dirty)) in infos.iter().enumerate() {
                            let active = i == self.active;
                            let fg = if active { Color32::WHITE } else { MUTED };
                            let mut x_rect = Rect::NOTHING;
                            let inner = Frame::new()
                                .fill(if active { DESK } else { Color32::TRANSPARENT })
                                .corner_radius(CornerRadius { nw: 8, ne: 8, sw: 0, se: 0 })
                                .inner_margin(Margin { left: 12, right: 4, top: 5, bottom: 5 })
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 6.0;
                                        ui.label(RichText::new(IC_PAGE).family(icon_family()).size(13.0).color(if active { DESK_TEXT } else { MUTED }));
                                        ui.scope(|ui| {
                                            ui.set_max_width(190.0);
                                            ui.add(egui::Label::new(RichText::new(name).color(fg).size(13.0)).truncate().selectable(false));
                                        });
                                        if *dirty {
                                            // als Kreis gezeichnet – nicht jede Schrift enthält „●“
                                            let (r, _) = ui.allocate_exact_size(vec2(8.0, 8.0), Sense::hover());
                                            let col = if active { Color32::from_rgb(255, 150, 150) } else { RED };
                                            ui.painter().circle_filled(r.center(), 3.5, col);
                                        }
                                        let xs = if platform::TOUCH { 30.0 } else { 22.0 };
                                        let x = Button::new(il_c(IC_CLOSE, "", fg)).frame(false).min_size(vec2(xs, xs));
                                        let xr = ui.add(x).on_hover_text(t("Tab schließen (Strg+W)", "Close tab (Ctrl+W)"));
                                        x_rect = xr.rect;
                                        if xr.clicked() {
                                            close = Some(i);
                                        }
                                    });
                                });
                            let r = inner.response.rect;
                            rects.push(r);
                            if drop_tab == Some(i) {
                                ui.painter().rect_stroke(r.shrink(1.0), CornerRadius { nw: 8, ne: 8, sw: 0, se: 0 }, Stroke::new(2.0, RED), StrokeKind::Inside);
                                ui.painter().rect_filled(r, CornerRadius { nw: 8, ne: 8, sw: 0, se: 0 }, Color32::from_rgba_unmultiplied(198, 40, 40, 40));
                            }
                            if active {
                                ui.painter().line_segment([r.left_top() + vec2(6.0, 0.5), r.right_top() + vec2(-6.0, 0.5)], Stroke::new(2.5, RED));
                            }
                            let resp = ui.interact(r, Id::unique(("tab", i)), Sense::click());
                            if resp.clicked() {
                                // Die Tab-Fläche liegt über dem „x“ – ein Klick darauf schließt den Tab.
                                let on_x = resp.interact_pointer_pos().is_some_and(|p| x_rect.expand(4.0).contains(p));
                                if on_x {
                                    close = Some(i);
                                } else {
                                    switch = Some(i);
                                }
                            }
                            if resp.middle_clicked() {
                                close = Some(i);
                            }
                            resp.on_hover_text(name);
                        }
                        if ui.add(Button::new(il(IC_ADD, "")).frame(false).min_size(vec2(28.0, 26.0))).on_hover_text(t("Weitere PDF in neuem Tab öffnen", "Open another PDF in a new tab")).clicked() {
                            self.dialog_open();
                        }
                    });
                });
            });
        self.tab_rects = rects;
        if let Some(i) = close {
            self.close_tab(i);
        } else if let Some(i) = switch {
            self.switch_tab(i);
        }
    }

    fn toggle_organize(&mut self) {
        self.finish_editing();
        self.page_drag = None;
        self.org_move = false;
        if self.view == View::Organize {
            self.view = View::Read;
            if let Some(&first) = self.page_sel.iter().next() {
                self.scroll_to(first, 0.0);
            }
        } else {
            self.view = View::Organize;
            self.page_sel.clear();
            self.page_sel.insert(self.current_page);
        }
    }

    fn cat_menu(&mut self, ui: &mut Ui) {
        let btn = match &self.logo {
            Some(tex) => Button::image(egui::Image::new(tex).fit_to_exact_size(vec2(24.0, 24.0))),
            None => Button::new(il("\u{E700}", "")),
        };
        egui::containers::menu::MenuButton::from_button(btn.min_size(vec2(36.0, 30.0)))
            .ui(ui, |ui| {
                ui.set_min_width(250.0);
                self.main_menu(ui);
            })
            .0
            .on_hover_text(t("Menü", "Menu"));
    }

    fn tool_segment(&mut self, ui: &mut Ui, labels: bool) {
        let tools: [(Tool, &str, &str, &str, &str); 6] = [
            (Tool::Select, IC_SELECT, "Auswählen", "Select", "V"),
            (Tool::Highlight, IC_HIGHLIGHT, "Markieren", "Highlight", "H"),
            (Tool::Text, IC_TEXT, "Text", "Text", "T"),
            (Tool::EditText, IC_EDIT_TEXT, "Text ändern", "Edit text", "E"),
            (Tool::Pen, IC_PEN, "Stift", "Pen", "P"),
            (Tool::Whiteout, IC_ERASE, "Abdecken", "Cover", "W"),
        ];
        Frame::new().fill(SEGMENT).corner_radius(8).inner_margin(Margin::same(3)).show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            for (k, (tool, ic, de, en, key)) in tools.into_iter().enumerate() {
                let sel = self.tool == tool;
                let col = if sel { Color32::WHITE } else { INK };
                let label = if labels { t(de, en) } else { "" };
                let b = if tool == Tool::Whiteout { cover_button(ui.ctx(), 16.0, label, col) } else { Button::new(il_c(ic, label, col)) };
                let b = b.fill(if sel { RED } else { Color32::TRANSPARENT }).min_size(vec2(32.0, 26.0));
                if ui.add(b).on_hover_text(format!("{} ({key})", t(de, en))).clicked() {
                    self.finish_editing();
                    self.tool = tool;
                    if tool != Tool::Select {
                        self.selected_item = None;
                    }
                }
                // „Bild“ ist eine Aktion, steht aber logisch nach den Text-Werkzeugen
                if k == 3 {
                    let b = Button::new(il_c(IC_IMAGE, if labels { t("Bild", "Image") } else { "" }, INK))
                        .fill(Color32::TRANSPARENT)
                        .min_size(vec2(32.0, 26.0));
                    let tip = t("Bild einfügen – auch per Strg+V oder Drag & Drop", "Insert image – also via Ctrl+V or drag & drop");
                    if ui.add(b).on_hover_text(tip).clicked() {
                        self.insert_image_dialog();
                    }
                }
            }
        });
    }

    /// Farbpunkte: runde Swatches, das gewählte mit Ring.
    fn color_dots(ui: &mut Ui, colors: &[(&str, Color32)], current: &mut usize) -> bool {
        let mut changed = false;
        ui.spacing_mut().item_spacing.x = 2.0;
        for (i, (name, c)) in colors.iter().enumerate() {
            let (rect, resp) = ui.allocate_exact_size(vec2(22.0, 26.0), Sense::click());
            let sel = *current == i;
            let center = rect.center();
            if sel {
                ui.painter().circle_stroke(center, 9.5, Stroke::new(2.0, RED));
            } else if resp.hovered() {
                ui.painter().circle_stroke(center, 9.5, Stroke::new(1.0, MUTED));
            }
            ui.painter().circle_filled(center, 6.5, *c);
            ui.painter().circle_stroke(center, 6.5, Stroke::new(1.0, Color32::from_black_alpha(45)));
            let name_en = match *name {
                "Gelb" => "Yellow",
                "Grün" => "Green",
                "Blau" => "Blue",
                "Pink" => "Pink",
                "Orange" => "Orange",
                "Schwarz" => "Black",
                "Rot" => "Red",
                "Weiß" => "White",
                other => other,
            };
            if resp.on_hover_text(if i18n::get() == Lang::En { name_en } else { name }).clicked() {
                *current = i;
                changed = true;
            }
        }
        ui.spacing_mut().item_spacing.x = 6.0;
        changed
    }

    fn tool_options(&mut self, ui: &mut Ui) {
        let sel_text = self.selected_item.and_then(|id| self.item(id)).is_some_and(|it| matches!(it.kind, Kind::Text { .. }));
        match self.tool {
            Tool::Highlight => {
                vsep(ui);
                let mut c = self.s.hl_color;
                if Self::color_dots(ui, &HIGHLIGHT_COLORS, &mut c) {
                    self.s.hl_color = c;
                }
            }
            Tool::Pen => {
                vsep(ui);
                let mut c = self.s.ink_color;
                if Self::color_dots(ui, &INK_COLORS, &mut c) {
                    self.s.ink_color = c;
                }
                ui.add(egui::DragValue::new(&mut self.s.ink_width).range(0.5..=20.0).speed(0.1).suffix(" pt"))
                    .on_hover_text(t("Strichstärke", "Stroke width"));
                // Schieberegler: 0,5–10 pt logarithmisch, dickere Striche über das Zahlenfeld
                ui.scope(|ui| {
                    ui.spacing_mut().slider_width = if platform::TOUCH { 84.0 } else { 96.0 };
                    let s = egui::Slider::new(&mut self.s.ink_width, 0.5..=10.0)
                        .logarithmic(true)
                        .step_by(0.5)
                        .clamping(egui::SliderClamping::Edits)
                        .show_value(false);
                    ui.add(s).on_hover_text(t("Strichstärke", "Stroke width"));
                });
            }
            Tool::Text => {
                vsep(ui);
                self.text_options(ui);
            }
            Tool::Select if sel_text => {
                vsep(ui);
                self.text_options(ui);
            }
            _ => {}
        }
    }

    fn text_options(&mut self, ui: &mut Ui) {
        let target = self.selected_item.filter(|id| self.item(*id).is_some_and(|it| matches!(it.kind, Kind::Text { .. })));
        let (mut size, mut color_idx, mut bold) = (self.s.text_size, self.s.text_color, self.s.text_bold);
        if let Some(Item { kind: Kind::Text { size: s, color: c, bold: b, .. }, .. }) = target.and_then(|id| self.item(id)) {
            size = *s;
            bold = *b;
            color_idx = INK_COLORS.iter().position(|(_, ic)| ic == c).unwrap_or(color_idx);
        }
        let mut changed = Self::color_dots(ui, &INK_COLORS, &mut color_idx);
        changed |= ui
            .add(egui::DragValue::new(&mut size).range(4.0..=144.0).speed(0.2).suffix(" pt"))
            .on_hover_text(t("Schriftgröße", "Font size"))
            .changed();
        // Schieberegler daneben: üblicher Bereich 6–72 pt, logarithmisch (kleine Größen fein);
        // größere/kleinere Werte bleiben über das Zahlenfeld möglich und werden nicht abgeschnitten
        changed |= ui
            .scope(|ui| {
                ui.spacing_mut().slider_width = if platform::TOUCH { 84.0 } else { 96.0 };
                let s = egui::Slider::new(&mut size, 6.0..=72.0)
                    .logarithmic(true)
                    .step_by(1.0)
                    .clamping(egui::SliderClamping::Edits)
                    .show_value(false);
                ui.add(s)
            })
            .inner
            .on_hover_text(t("Schriftgröße", "Font size"))
            .changed();
        let b =Button::selectable(bold, RichText::new(t("F", "B")).family(FontFamily::Name("strong".into())));
        if ui.add(b.min_size(vec2(28.0, 26.0))).on_hover_text(t("Fett", "Bold")).clicked() {
            bold = !bold;
            changed = true;
        }
        if changed {
            self.s.text_size = size;
            self.s.text_color = color_idx;
            self.s.text_bold = bold;
            if let Some(id) = target {
                let col = INK_COLORS[color_idx].1;
                if let Some(Item { kind: Kind::Text { size: s, color: c, bold: b, .. }, .. }) = self.item_mut(id) {
                    *s = size;
                    *c = col;
                    *b = bold;
                }
                self.dirty = true;
            }
        }
    }

    fn page_box(&mut self, ui: &mut Ui) {
        let n = self.doc.as_ref().map(|d| d.page_count()).unwrap_or(0);
        ui.label(RichText::new(format!("/ {n}")).color(MUTED));
        let r = ui.add(
            TextEdit::singleline(&mut self.page_input)
                .desired_width(36.0)
                .align(Align2::CENTER_CENTER)
                .margin(Margin::symmetric(4, 4)),
        );
        let r = r.on_hover_text(t("Seite – Zahl eingeben und Enter", "Page – type a number and press Enter"));
        if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
            if let Ok(p) = self.page_input.trim().parse::<usize>() {
                let p = p.clamp(1, n.max(1)) - 1;
                self.scroll_to(p, 0.0);
            }
        }
        if !r.has_focus() {
            self.page_input = (self.current_page + 1).to_string();
        }
    }

    // -----------------------------------------------------------------------
    // Menü

    fn main_menu(&mut self, ui: &mut Ui) {
        let has_doc = self.doc.is_some();
        if ui.button(il(IC_OPEN, t("Öffnen …", "Open …"))).clicked() {
            ui.close();
            self.dialog_open();
        }
        #[cfg(mobile)]
        if has_doc && ui.button(il(IC_SHARE, t("Teilen …", "Share …"))).clicked() {
            ui.close();
            self.share();
        }
        if !platform::TOUCH { ui.menu_button(il(IC_PAGE, t("Zuletzt geöffnet", "Recent files")), |ui| {
            if self.s.recent.is_empty() {
                ui.label(RichText::new(t("Noch keine Dateien", "No files yet")).color(MUTED));
            }
            let mut open = None;
            for r in &self.s.recent {
                let name = Path::new(r).file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or(r.clone());
                if ui.button(name).on_hover_text(r).clicked() {
                    open = Some(PathBuf::from(r));
                }
            }
            if let Some(p) = open {
                ui.close();
                self.open_path(&p);
            }
        }); }
        ui.add_enabled_ui(has_doc, |ui| {
            if ui.button(il(IC_SAVE, t("Speichern", "Save"))).clicked() {
                ui.close();
                self.save(false);
            }
            if ui.button(il(IC_SAVE_AS, t("Speichern unter …", "Save as …"))).clicked() {
                ui.close();
                self.save(true);
            }
        });
        ui.separator();
        if ui.button(il(IC_MERGE, t("PDFs zusammenfügen …", "Merge PDFs …"))).clicked() {
            ui.close();
            self.open_merge_dialog();
        }
        if ui.button(il(IC_CONVERT, convert_label(true))).on_hover_text(convert_tip()).clicked() {
            ui.close();
            self.dialog_convert();
        }
        ui.add_enabled_ui(has_doc, |ui| {
            if ui.button(il(IC_EXPORT, t("Als Bilder exportieren …", "Export as images …"))).clicked() {
                ui.close();
                self.open_export_dialog();
            }
            if ui.button(il(IC_PRINT, t("Drucken …", "Print …"))).clicked() {
                ui.close();
                self.start_print();
            }
            let locked = self.doc.as_ref().is_some_and(|d| d.encrypted);
            if ui.button(il(if locked { IC_LOCK } else { IC_UNLOCK }, t("Passwortschutz …", "Password protection …"))).clicked() {
                ui.close();
                self.pw_dlg = Some(PwDlg::default());
            }
            ui.separator();
            if ui.button(il(IC_GRID, t("Seiten sortieren …", "Sort pages …"))).clicked() {
                ui.close();
                if self.view != View::Organize {
                    self.toggle_organize();
                }
            }
            let cp = self.current_page;
            ui.menu_button(il(IC_PAGE, t("Aktuelle Seite", "Current page")), |ui| {
                if ui.button(il(IC_ROTATE, t("Rechts drehen", "Rotate right"))).clicked() {
                    ui.close();
                    self.page_op(PageOp::Rotate(vec![cp], true));
                }
                if ui.button(il(IC_ROTATE, t("Links drehen", "Rotate left"))).clicked() {
                    ui.close();
                    self.page_op(PageOp::Rotate(vec![cp], false));
                }
                let n = self.doc.as_ref().map(|d| d.page_count()).unwrap_or(0);
                if ui.button(il(IC_ROTATE, t("Alle Seiten rechts drehen", "Rotate all pages right"))).clicked() {
                    ui.close();
                    self.page_op(PageOp::Rotate((0..n).collect(), true));
                }
                if ui.button(il(IC_ADD, t("Leere Seite danach einfügen", "Insert blank page after"))).clicked() {
                    ui.close();
                    self.page_op(PageOp::InsertBlank(cp + 1));
                }
                if ui.button(il(IC_FOLDER_ADD, t("PDF danach einfügen …", "Insert PDF after …"))).clicked() {
                    ui.close();
                    self.page_op(PageOp::InsertPdf(cp + 1));
                }
                ui.separator();
                if ui.button(il(IC_DELETE, t("Löschen", "Delete"))).clicked() {
                    ui.close();
                    self.page_op(PageOp::Delete(vec![cp]));
                }
            });
        });
        ui.separator();
        if !platform::TOUCH {
            let mut side = !self.s.hide_sidebar;
            if ui.checkbox(&mut side, t("Seitenleiste anzeigen", "Show sidebar")).changed() {
                self.s.hide_sidebar = !side;
            }
        }
        ui.menu_button(il(IC_LANG, t("Sprache", "Language")), |ui| {
            let cur = self.s.lang;
            let mut pick = None;
            if ui.radio(cur.is_none(), if platform::TOUCH { t("Wie Android", "Same as Android") } else if cfg!(target_os = "macos") { t("Wie macOS", "Same as macOS") } else if cfg!(target_os = "linux") { t("Wie System", "Same as system") } else { t("Wie Windows", "Same as Windows") }).clicked() {
                pick = Some(None);
            }
            if ui.radio(cur == Some(Lang::De), "Deutsch").clicked() {
                pick = Some(Some(Lang::De));
            }
            if ui.radio(cur == Some(Lang::En), "English").clicked() {
                pick = Some(Some(Lang::En));
            }
            if let Some(l) = pick {
                self.s.lang = l;
                i18n::set(l.unwrap_or_else(i18n::system));
                self.title.clear();
                self.save_settings_now = true;
                ui.close();
            }
        });
        ui.separator();
        // macOS: Standard-App wird im Finder festgelegt („Informationen“ → „Öffnen mit“)
        if cfg!(any(windows, target_os = "linux")) {
        let label = if self.is_default {
            il(IC_CHECK, t("SpeedyPDF ist Standard-PDF-Programm", "SpeedyPDF is the default PDF app"))
        } else {
            il(IC_STAR, t("Als Standard-PDF-Programm festlegen …", "Set as default PDF app …"))
        };
        let tip = if cfg!(windows) {
            t("Öffnet die Windows-Einstellungen für Standard-Apps", "Opens the Windows default apps settings")
        } else {
            t("PDF-Dateien künftig mit SpeedyPDF öffnen", "Open PDF files with SpeedyPDF from now on")
        };
        if ui.button(label).on_hover_text(tip).clicked() {
            ui.close();
            platform::open_default_settings();
            self.is_default = platform::is_default();
        }
        }
        if ui.button(il(IC_INFO, t("Über SpeedyPDF", "About SpeedyPDF"))).clicked() {
            ui.close();
            self.about = true;
        }
    }

    pub(super) fn open_export_dialog(&mut self) {
        let n = self.doc.as_ref().map(|d| d.page_count()).unwrap_or(1);
        self.export_dlg = Some(ExportDlg { fmt: Format::Png, dpi: 150, mode: if n == 1 { 0 } else { 1 }, from: 1, to: n });
    }

    fn open_merge_dialog(&mut self) {
        // Alle offenen Tabs (inkl. Bearbeitungen) stehen zur Auswahl, standardmäßig angehakt.
        let files: Vec<MergeEntry> = self.tab_pdfs().into_iter().map(|file| MergeEntry { file, include: true, from_tab: true }).collect();
        let few = files.len() < 2;
        self.merge = Some(MergeDlg { files, sel: None });
        if few {
            self.merge_add_files();
        }
    }

    fn merge_add_files(&mut self) {
        let dir = self.doc_dir();
        platform::pick(Purpose::MergeAdd, true, dir.as_deref());
    }

    fn run_merge(&mut self) {
        let Some(m) = self.merge.take() else { return };
        let list: Vec<(String, Vec<u8>)> = m.files.iter().filter(|e| e.include).map(|e| (e.file.name.clone(), e.file.bytes.clone())).collect();
        match pdf::merge(&list) {
            Ok(bytes) => {
                let n = list.len();
                // Ergebnis öffnet sich in einem neuen Tab
                self.open_bytes(Arc::new(bytes), None, None, Some(t("Zusammengefügt.pdf", "Merged.pdf").into()));
                self.dirty = true;
                self.status = format!("{n} {}", t("PDFs zusammengefügt – bitte speichern.", "PDFs merged – remember to save."));
            }
            Err(e) => {
                self.error = Some(format!("{}\n{e}", t("Zusammenfügen fehlgeschlagen:", "Merging failed:")));
                self.merge = Some(m);
            }
        }
    }

    // -----------------------------------------------------------------------
    // Suche & Status

    fn search_bar(&mut self, ui: &mut Ui) {
        egui::Panel::top("search")
            .frame(Frame::new().fill(Color32::WHITE).inner_margin(Margin::symmetric(12, 6)))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(IC_SEARCH).family(icon_family()).color(MUTED));
                    let r = ui.add(
                        TextEdit::singleline(&mut self.search.query)
                            .hint_text(t("Im Dokument suchen", "Find in document"))
                            .desired_width(280.0)
                            .margin(Margin::symmetric(6, 4)),
                    );
                    if self.search.focus {
                        r.request_focus();
                        self.search.focus = false;
                    }
                    let enter = r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                    let shift = ui.input(|i| i.modifiers.shift);
                    let mut nav: i32 = 0;
                    if enter {
                        if self.search.query != self.search.done_query {
                            self.run_search();
                        } else {
                            nav = if shift { -1 } else { 1 };
                        }
                        r.request_focus();
                    }
                    if icon_btn(ui, IC_UP, t("Vorheriger Treffer (Umschalt+Enter)", "Previous match (Shift+Enter)")).clicked() {
                        nav = -1;
                    }
                    if icon_btn(ui, IC_DOWN, t("Nächster Treffer (Enter)", "Next match (Enter)")).clicked() {
                        nav = 1;
                    }
                    if nav != 0 {
                        if self.search.query != self.search.done_query {
                            self.run_search();
                        } else if !self.search.results.is_empty() {
                            let n = self.search.results.len() as i32;
                            self.search.current = (self.search.current as i32 + nav).rem_euclid(n) as usize;
                            self.goto_result();
                        }
                    }
                    if !self.search.done_query.is_empty() && self.search.done_query == self.search.query {
                        if self.search.results.is_empty() {
                            ui.label(RichText::new(t("Keine Treffer", "No matches")).color(RED));
                        } else {
                            ui.label(
                                RichText::new(format!("{} {} {}", self.search.current + 1, t("von", "of"), self.search.results.len())).color(MUTED),
                            );
                        }
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if icon_btn(ui, IC_CLOSE, t("Suche schließen (Esc)", "Close search (Esc)")).clicked() {
                            self.search.open = false;
                        }
                    });
                });
            });
    }

    fn status_bar(&mut self, ui: &mut Ui) {
        egui::Panel::bottom("status")
            .frame(Frame::new().fill(CHROME).inner_margin(Margin::symmetric(10, 3)))
            .show(ui, |ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if self.doc.is_some() && self.view == View::Read {
                        self.zoom_controls(ui);
                        ui.add_space(8.0);
                    }
                    if !self.status.is_empty() {
                        ui.add(egui::Label::new(RichText::new(&self.status).color(MUTED).size(12.0)).truncate());
                    }
                    if self.job.is_some() || self.converting > 0 {
                        ui.spinner();
                    }
                    // Rest der Breite: Dateiname und Hinweis (wird bei Platzmangel gekürzt)
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        if let Some(d) = &self.doc {
                            let name = d.name.clone().unwrap_or_else(|| t("Unbenannt", "Untitled").to_string());
                            ui.label(RichText::new(name).color(INK).size(12.5));
                            if self.dirty {
                                ui.label(RichText::new(t("geändert", "modified")).color(RED).size(12.0));
                            }
                            ui.add_space(10.0);
                            let hint = if self.view == View::Organize {
                                t(
                                    "Seiten ziehen zum Sortieren. Strg/Umschalt+Klick wählt mehrere, Doppelklick öffnet die Seite.",
                                    "Drag pages to sort. Ctrl/Shift+click selects several, double-click opens the page.",
                                )
                            } else {
                                self.tool.hint()
                            };
                            ui.add(egui::Label::new(RichText::new(hint).color(MUTED).size(12.0)).truncate());
                        }
                    });
                });
            });
    }

    fn zoom_controls(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing.x = 2.0;
        let fit = ui.add(Button::selectable(self.fit_width, il(IC_FIT, t("Breite", "Width"))).min_size(vec2(0.0, 24.0)));
        if fit.on_hover_text(t("An Fensterbreite anpassen (Strg+0)", "Fit to width (Ctrl+0)")).clicked() {
            self.fit_width = true;
            self.fit_pending = true;
        }
        ui.add_space(6.0);
        if ui.add(Button::new(il(IC_ZOOM_IN, "")).min_size(vec2(26.0, 24.0))).on_hover_text(t("Vergrößern (Strg++)", "Zoom in (Ctrl++)")).clicked() {
            self.set_zoom(self.zoom * 1.2, None);
        }
        let mut pct = (self.zoom * 100.0).round();
        let r = ui.add(egui::DragValue::new(&mut pct).range(10.0..=600.0).suffix(" %").speed(1.0));
        if r.changed() {
            self.set_zoom(pct / 100.0, None);
        }
        if ui.add(Button::new(il(IC_ZOOM_OUT, "")).min_size(vec2(26.0, 24.0))).on_hover_text(t("Verkleinern (Strg+-)", "Zoom out (Ctrl+-)")).clicked() {
            self.set_zoom(self.zoom / 1.2, None);
        }
    }

    // -----------------------------------------------------------------------
    // Seitenleiste mit Drag & Drop

    fn thumb(&mut self, ctx: &egui::Context, i: usize, px: i32, grid: bool) -> Option<egui::TextureId> {
        let map = if grid { &mut self.grid_thumbs } else { &mut self.thumbs };
        if let Some(t) = map.get(&i) {
            return Some(t.id());
        }
        let doc = self.doc.as_ref()?;
        let ci = pdf::render_page(&doc.doc, i, px, true)?;
        let tex = ctx.load_texture(format!("{}{i}", if grid { "grid" } else { "thumb" }), ci, TextureOptions::LINEAR);
        let id = tex.id();
        map.insert(i, tex);
        Some(id)
    }

    /// Einfügeposition (vor Seite `k`) aus Mausposition und Zellen.
    fn drop_index(cells: &[Rect], p: Pos2, horizontal: bool) -> usize {
        let mut best = (f32::INFINITY, cells.len());
        for (k, r) in cells.iter().enumerate() {
            let d = if horizontal {
                (r.center().y - p.y).abs() * 3.0 + (r.center().x - p.x).abs()
            } else {
                (r.center().y - p.y).abs()
            };
            if d < best.0 {
                let after = if horizontal { p.x > r.center().x } else { p.y > r.center().y };
                best = (d, if after { k + 1 } else { k });
            }
        }
        best.1
    }

    fn finish_page_drag(&mut self, cells: &[Rect], pointer: Option<Pos2>, horizontal: bool) {
        let Some(moving) = self.page_drag.take() else { return };
        let Some(p) = pointer else { return };
        let latest = CTX.with(|c| c.borrow().as_ref().and_then(|c| c.pointer_latest_pos()));
        if let Some(ti) = self.tab_rects.iter().position(|r| latest.is_some_and(|q| r.contains(q)) || r.contains(p)) {
            if ti != self.active {
                self.transfer_pages(Some(ti), moving, true);
            }
            return;
        }
        let n = cells.len();
        let before = Self::drop_index(cells, p, horizontal);
        let order = move_order(n, &moving, before);
        if order.iter().enumerate().all(|(k, &o)| k == o) {
            return;
        }
        let new_pos: Vec<usize> = moving.iter().filter_map(|m| order.iter().position(|o| o == m)).collect();
        self.page_op(PageOp::Reorder(order));
        self.page_sel = new_pos.iter().copied().collect();
        if let Some(&f) = new_pos.first() {
            self.current_page = f;
        }
        self.status = t("Seiten neu sortiert", "Pages reordered").into();
    }

    /// Zeiger über einem anderen Tab (Ablage verschiebt die Seiten dorthin)?
    fn over_other_tab(&self, p: Pos2) -> bool {
        self.tab_rects.iter().enumerate().any(|(i, r)| i != self.active && r.contains(p))
    }

    fn paint_drop_marker(ui: &Ui, cells: &[Rect], p: Pos2, horizontal: bool) {
        if cells.is_empty() {
            return;
        }
        let k = Self::drop_index(cells, p, horizontal);
        let painter = ui.painter();
        if horizontal {
            let (r, x) = if k < cells.len() { (cells[k], cells[k].min.x - 7.0) } else { (cells[k - 1], cells[k - 1].max.x + 7.0) };
            painter.line_segment([pos2(x, r.min.y), pos2(x, r.max.y)], Stroke::new(3.0, RED));
        } else {
            let (r, y) = if k < cells.len() { (cells[k], cells[k].min.y - 6.0) } else { (cells[k - 1], cells[k - 1].max.y + 6.0) };
            painter.line_segment([pos2(r.min.x - 4.0, y), pos2(r.max.x + 4.0, y)], Stroke::new(3.0, RED));
        }
    }

    fn sidebar(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let mut op: Option<PageOp> = None;
        let mut goto: Option<usize> = None;
        let mut transfer: Option<(Option<usize>, Vec<usize>, bool)> = None;
        egui::Panel::left("thumbs")
            .resizable(true)
            .default_size(172.0)
            .size_range(120.0..=340.0)
            .frame(Frame::new().fill(RAIL).inner_margin(Margin::symmetric(10, 10)))
            .show(ui, |ui| {
                let n = self.doc.as_ref().map(|d| d.page_count()).unwrap_or(0);
                let w = (ui.available_width() - 20.0).max(60.0);
                let px = (w * ctx.pixels_per_point()).round() as i32;
                let mut budget = 2;
                let mut cells: Vec<Rect> = Vec::with_capacity(n);
                let pointer = ctx.pointer_interact_pos();
                ScrollArea::vertical().auto_shrink(false).id_salt("thumbs_scroll").show(ui, |ui| {
                    ui.vertical_centered(|ui| {
                        for i in 0..n {
                            let size = self.doc.as_ref().unwrap().pages[i].size;
                            let h = w * size.y / size.x;
                            let (rect, resp) = ui.allocate_exact_size(vec2(w, h + 22.0), Sense::click_and_drag());
                            let img_rect = Rect::from_min_size(rect.min, vec2(w, h));
                            cells.push(img_rect);
                            if ui.is_rect_visible(rect) {
                                let tex = if self.thumbs.contains_key(&i) || budget > 0 {
                                    if !self.thumbs.contains_key(&i) {
                                        budget -= 1;
                                    }
                                    self.thumb(&ctx, i, px, false)
                                } else {
                                    ctx.request_repaint();
                                    None
                                };
                                let dragging_me = self.page_drag.as_ref().is_some_and(|m| m.contains(&i));
                                let p = ui.painter();
                                p.rect_filled(img_rect.translate(vec2(0.0, 1.5)), 2.0, Color32::from_black_alpha(28));
                                let tint = if dragging_me { Color32::from_white_alpha(110) } else { Color32::WHITE };
                                match tex {
                                    Some(id) => {
                                        p.image(id, img_rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), tint);
                                    }
                                    None => {
                                        p.rect_filled(img_rect, 0.0, Color32::WHITE);
                                    }
                                }
                                let cur = i == self.current_page;
                                if cur {
                                    p.rect_stroke(img_rect.expand(3.0), CornerRadius::same(4), Stroke::new(2.5, RED), StrokeKind::Outside);
                                } else if resp.hovered() {
                                    p.rect_stroke(img_rect.expand(2.0), CornerRadius::same(3), Stroke::new(1.0, MUTED), StrokeKind::Outside);
                                }
                                let font = if cur { FontId::new(12.0, FontFamily::Name("strong".into())) } else { FontId::proportional(12.0) };
                                p.text(
                                    pos2(rect.center().x, img_rect.max.y + 12.0),
                                    Align2::CENTER_CENTER,
                                    (i + 1).to_string(),
                                    font,
                                    if cur { RED } else { MUTED },
                                );
                            }
                            if resp.drag_started() {
                                self.page_drag = Some(vec![i]);
                            }
                            if resp.clicked() {
                                goto = Some(i);
                            }
                            resp.context_menu(|ui| {
                                ui.label(heading(&format!("{} {}", t("Seite", "Page"), i + 1)));
                                if ui.button(il(IC_ROTATE, t("Rechts drehen", "Rotate right"))).clicked() {
                                    op = Some(PageOp::Rotate(vec![i], true));
                                    ui.close();
                                }
                                if ui.button(il(IC_ROTATE, t("Links drehen", "Rotate left"))).clicked() {
                                    op = Some(PageOp::Rotate(vec![i], false));
                                    ui.close();
                                }
                                if ui.add_enabled(i > 0, Button::new(il(IC_UP, t("Nach oben", "Move up")))).clicked() {
                                    op = Some(PageOp::Reorder(move_order(n, &[i], i - 1)));
                                    ui.close();
                                }
                                if ui.add_enabled(i + 1 < n, Button::new(il(IC_DOWN, t("Nach unten", "Move down")))).clicked() {
                                    op = Some(PageOp::Reorder(move_order(n, &[i], i + 2)));
                                    ui.close();
                                }
                                ui.separator();
                                if ui.button(il(IC_FOLDER_ADD, t("PDF danach einfügen …", "Insert PDF after …"))).clicked() {
                                    op = Some(PageOp::InsertPdf(i + 1));
                                    ui.close();
                                }
                                if ui.button(il(IC_ADD, t("Leere Seite danach", "Blank page after"))).clicked() {
                                    op = Some(PageOp::InsertBlank(i + 1));
                                    ui.close();
                                }
                                ui.menu_button(il(IC_SEND, t("In Tab", "To tab")), |ui| {
                                    if let Some((target, mv)) = self.tab_target_items(ui, 1) {
                                        transfer = Some((target, vec![i], mv));
                                    }
                                });
                                ui.separator();
                                if ui.add_enabled(n > 1, Button::new(il(IC_DELETE, t("Seite löschen", "Delete page")))).clicked() {
                                    op = Some(PageOp::Delete(vec![i]));
                                    ui.close();
                                }
                            });
                            ui.add_space(8.0);
                        }
                    });
                    // Drag & Drop: Einfügemarke und automatisches Scrollen
                    if self.page_drag.is_some() {
                        if let Some(p) = pointer.filter(|p| !self.over_other_tab(*p)) {
                            Self::paint_drop_marker(ui, &cells, p, false);
                            let clip = ui.clip_rect();
                            if p.y < clip.min.y + 30.0 {
                                ui.scroll_with_delta(vec2(0.0, 10.0));
                            } else if p.y > clip.max.y - 30.0 {
                                ui.scroll_with_delta(vec2(0.0, -10.0));
                            }
                            ctx.set_cursor_icon(CursorIcon::Grabbing);
                        }
                    }
                });
                if self.page_drag.is_some() && ctx.input(|i| i.pointer.any_released()) {
                    self.finish_page_drag(&cells, pointer, false);
                }
            });
        if let Some(i) = goto {
            self.scroll_to(i, 0.0);
        }
        if let Some((target, pages, mv)) = transfer {
            self.transfer_pages(target, pages, mv);
        } else if let Some(op) = op {
            self.page_op(op);
        }
    }

    // -----------------------------------------------------------------------
    // Seitenübersicht (Sortieren)

    /// Menüeinträge „Verschieben nach / Kopieren nach“ für die Seiten `pages`.
    /// Gibt (Ziel, verschieben?) zurück; Ziel `None` = neuer Tab.
    fn tab_target_items(&self, ui: &mut Ui, pages: usize) -> Option<(Option<usize>, bool)> {
        let n = self.doc.as_ref().map(|d| d.page_count()).unwrap_or(0);
        let others = self.other_tabs();
        let mut pick = None;
        for (mv, title) in [(true, t("Verschieben nach", "Move to")), (false, t("Kopieren nach", "Copy to"))] {
            ui.label(RichText::new(title).color(MUTED).size(12.0));
            ui.add_enabled_ui(!mv || pages < n, |ui| {
                for (i, name) in &others {
                    if ui.button(il(if mv { IC_SEND } else { IC_COPY }, name)).clicked() {
                        pick = Some((Some(*i), mv));
                        ui.close();
                    }
                }
                if ui.button(il(IC_ADD, t("Neuer Tab", "New tab"))).clicked() {
                    pick = Some((None, mv));
                    ui.close();
                }
            });
        }
        pick
    }

    /// Seiten umordnen; die Auswahl wandert mit den Seiten mit.
    fn reorder_keep_sel(&mut self, order: Vec<usize>) {
        let new_pos: std::collections::BTreeSet<usize> =
            self.page_sel.iter().filter_map(|m| order.iter().position(|o| o == m)).collect();
        self.page_op(PageOp::Reorder(order));
        self.page_sel = new_pos;
    }

    /// Handy: Seitenübersicht mit Auswahlmodus (Standard) und Verschiebemodus.
    fn organize_actions_touch(&mut self, ui: &mut Ui) {
        let n = self.doc.as_ref().map(|d| d.page_count()).unwrap_or(0);
        let sel: Vec<usize> = self.page_sel.iter().copied().collect();
        let has = !sel.is_empty();
        let mut op = None;
        let mut transfer = None;
        if self.org_move {
            let first = sel.first().copied().unwrap_or(0);
            let last = sel.last().copied().unwrap_or(0);
            ui.add_enabled_ui(has, |ui| {
                if ui.add_enabled(first > 0, Button::new(il(IC_TO_TOP, t("Anfang", "Start")))).clicked() {
                    op = Some(PageOp::Reorder(move_order(n, &sel, 0)));
                }
                if ui.add_enabled(first > 0, Button::new(il(IC_ARROW_UP, t("Hoch", "Up")))).clicked() {
                    op = Some(PageOp::Reorder(move_order(n, &sel, first - 1)));
                }
                if ui.add_enabled(last + 1 < n, Button::new(il(IC_ARROW_DOWN, t("Runter", "Down")))).clicked() {
                    op = Some(PageOp::Reorder(move_order(n, &sel, last + 2)));
                }
                if ui.add_enabled(last + 1 < n, Button::new(il(IC_TO_BOTTOM, t("Ende", "End")))).clicked() {
                    op = Some(PageOp::Reorder(move_order(n, &sel, n)));
                }
                ui.menu_button(il(IC_SEND, t("In Tab", "To tab")), |ui| {
                    transfer = self.tab_target_items(ui, sel.len());
                });
            });
            if ui.button(il(IC_SORT, t("Umkehren", "Reverse"))).clicked() {
                op = Some(PageOp::Reorder((0..n).rev().collect()));
            }
            let done = Button::new(il_c(IC_CHECK, t("Fertig", "Done"), Color32::WHITE)).fill(RED);
            if ui.add(done).clicked() {
                self.org_move = false;
            }
        } else {
            ui.menu_button(il(IC_ROTATE, t("Drehen", "Rotate")), |ui| {
                ui.add_enabled_ui(has, |ui| {
                    if ui.button(il(IC_ROTATE, t("Auswahl rechts drehen", "Rotate selection right"))).clicked() {
                        op = Some(PageOp::Rotate(sel.clone(), true));
                    }
                    if ui.button(il(IC_ROTATE, t("Auswahl links drehen", "Rotate selection left"))).clicked() {
                        op = Some(PageOp::Rotate(sel.clone(), false));
                    }
                });
                ui.separator();
                if ui.button(il(IC_ROTATE, t("Alle Seiten rechts drehen", "Rotate all pages right"))).clicked() {
                    op = Some(PageOp::Rotate((0..n).collect(), true));
                }
                if ui.button(il(IC_ROTATE, t("Alle Seiten links drehen", "Rotate all pages left"))).clicked() {
                    op = Some(PageOp::Rotate((0..n).collect(), false));
                }
            });
            if ui.add_enabled(has && sel.len() < n, Button::new(il(IC_DELETE, t("Löschen", "Delete")))).clicked() {
                op = Some(PageOp::Delete(sel.clone()));
            }
            let at = sel.last().map(|l| l + 1).unwrap_or(n);
            if ui.button(il(IC_ADD, t("Leere Seite", "Blank page"))).clicked() {
                op = Some(PageOp::InsertBlank(at));
            }
            if ui.button(il(IC_FOLDER_ADD, t("PDF einfügen", "Insert PDF"))).clicked() {
                op = Some(PageOp::InsertPdf(at));
            }
            let all = sel.len() == n;
            if ui.button(il(IC_SELECT_ALL, if all { t("Keine", "None") } else { t("Alle", "All") })).clicked() {
                self.page_sel = if all { Default::default() } else { (0..n).collect() };
            }
            let mv = Button::new(il_c(IC_MOVE, t("Verschieben", "Move"), Color32::WHITE)).fill(RED);
            if ui.add(mv).clicked() {
                self.org_move = true;
                if self.page_sel.is_empty() {
                    self.page_sel.insert(self.current_page.min(n.saturating_sub(1)));
                }
            }
        }
        if let Some((target, mv)) = transfer {
            self.transfer_pages(target, sel, mv);
            return;
        }
        match op {
            Some(PageOp::Reorder(order)) => self.reorder_keep_sel(order),
            Some(op) => {
                let deleting = matches!(op, PageOp::Delete(_));
                self.page_op(op);
                if deleting {
                    self.page_sel.clear();
                }
            }
            None => {}
        }
    }

    fn organize_actions(&mut self, ui: &mut Ui) {
        if platform::TOUCH {
            return self.organize_actions_touch(ui);
        }
        let n = self.doc.as_ref().map(|d| d.page_count()).unwrap_or(0);
        let sel: Vec<usize> = self.page_sel.iter().copied().collect();
        let has = !sel.is_empty();
        let mut op = None;
        ui.add_enabled_ui(has, |ui| {
            if ui.button(il(IC_ROTATE, t("Drehen", "Rotate"))).on_hover_text(t("Ausgewählte Seiten rechts drehen", "Rotate selected pages right")).clicked() {
                op = Some(PageOp::Rotate(sel.clone(), true));
            }
            if ui.button(il(IC_DELETE, t("Löschen", "Delete"))).on_hover_text(t("Ausgewählte Seiten löschen (Entf)", "Delete selected pages (Del)")).clicked() {
                op = Some(PageOp::Delete(sel.clone()));
            }
        });
        if ui.button(il(IC_SORT, t("Umkehren", "Reverse"))).on_hover_text(t("Reihenfolge aller Seiten umkehren", "Reverse the order of all pages")).clicked() {
            op = Some(PageOp::Reorder((0..n).rev().collect()));
        }
        let at = sel.last().map(|l| l + 1).unwrap_or(n);
        if ui.button(il(IC_ADD, t("Leere Seite", "Blank page"))).clicked() {
            op = Some(PageOp::InsertBlank(at));
        }
        if ui.button(il(IC_FOLDER_ADD, t("PDF einfügen", "Insert PDF"))).on_hover_text(t("Nach der Auswahl einfügen", "Insert after the selection")).clicked() {
            op = Some(PageOp::InsertPdf(at));
        }
        let mut transfer = None;
        ui.add_enabled_ui(has, |ui| {
            egui::containers::menu::MenuButton::from_button(Button::new(il(IC_SEND, t("In Tab", "To tab"))))
                .ui(ui, |ui| {
                    transfer = self.tab_target_items(ui, sel.len());
                })
                .0
                .on_hover_text(t(
                    "Ausgewählte Seiten in einen anderen Tab verschieben oder kopieren – oder Seiten direkt auf einen Tab ziehen",
                    "Move or copy the selected pages to another tab – or drag pages onto a tab",
                ));
        });
        if let Some((target, mv)) = transfer {
            self.transfer_pages(target, sel.clone(), mv);
            return;
        }
        if has {
            vsep(ui);
            let txt = if sel.len() == 1 {
                format!("{} {}", t("Seite", "Page"), sel[0] + 1)
            } else {
                format!("{} {}", sel.len(), t("Seiten ausgewählt", "pages selected"))
            };
            ui.label(RichText::new(txt).color(MUTED));
        }
        if let Some(op) = op {
            let deleting = matches!(op, PageOp::Delete(_));
            let reversing = matches!(&op, PageOp::Reorder(_));
            self.page_op(op);
            if deleting || reversing {
                self.page_sel.clear();
            }
        }
    }

    fn organizer(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let n = self.doc.as_ref().map(|d| d.page_count()).unwrap_or(0);
        if n == 0 {
            return;
        }
        // Tastatur
        if !ctx.egui_wants_keyboard_input() && self.merge.is_none() && self.error.is_none() {
            // Mac-Tastaturen haben nur ⌫ (Backspace)
            let del = ctx.input(|i| i.key_pressed(Key::Delete) || (cfg!(target_os = "macos") && i.key_pressed(Key::Backspace)));
            if del && !self.page_sel.is_empty() {
                let sel: Vec<usize> = self.page_sel.iter().copied().collect();
                self.page_op(PageOp::Delete(sel));
                self.page_sel.clear();
            }
            if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::A)) {
                self.page_sel = (0..n).collect();
            }
            if ctx.input(|i| i.key_pressed(Key::Escape) || i.key_pressed(Key::Enter)) {
                self.toggle_organize();
                return;
            }
        }
        let n = self.doc.as_ref().map(|d| d.page_count()).unwrap_or(0);
        // Schmale Bildschirme (Handy): Vorschaubilder so verkleinern, dass zwei Spalten passen
        let thumb_w = ((ui.available_width() - 40.0) / 2.0 - 36.0).clamp(90.0, 150.0);
        let max_aspect = self
            .doc
            .as_ref()
            .map(|d| d.pages.iter().map(|p| p.size.y / p.size.x).fold(0.5, f32::max))
            .unwrap_or(1.414)
            .min(1.6);
        let cell = vec2(thumb_w + 36.0, thumb_w * max_aspect + 40.0);
        let px = (thumb_w * ctx.pixels_per_point()).round() as i32;
        let pointer = ctx.pointer_interact_pos();
        let mut cells: Vec<Rect> = Vec::with_capacity(n);
        let mut open_page = None;
        let mut ctx_op = None;
        let mut ctx_transfer: Option<(Option<usize>, Vec<usize>, bool)> = None;
        ScrollArea::vertical().auto_shrink(false).id_salt("organizer").show(ui, |ui| {
            let avail = ui.available_width();
            let cols = (((avail - 40.0) / cell.x).floor() as usize).max(1);
            let rows = n.div_ceil(cols);
            let width = cols as f32 * cell.x;
            let (area, _) = ui.allocate_exact_size(vec2(avail, rows as f32 * cell.y + 48.0), Sense::hover());
            let left = area.min.x + ((avail - width) / 2.0).max(10.0);
            if platform::TOUCH {
                let hint = if self.org_move {
                    t("Seiten ziehen oder mit den Pfeilen verschieben", "Drag pages or use the arrows to move them")
                } else {
                    t("Antippen = auswählen · Doppeltippen = öffnen", "Tap = select · double-tap = open")
                };
                ui.painter().text(pos2(area.center().x, area.min.y + 12.0), Align2::CENTER_CENTER, hint, FontId::proportional(12.0), DESK_TEXT);
            }
            let mut budget = 3;
            for i in 0..n {
                let (r, c) = (i / cols, i % cols);
                let cr = Rect::from_min_size(pos2(left + c as f32 * cell.x, area.min.y + 24.0 + r as f32 * cell.y), cell);
                let size = self.doc.as_ref().unwrap().pages[i].size;
                let (tw, th) = if size.y / size.x > max_aspect {
                    (thumb_w * max_aspect / (size.y / size.x), thumb_w * max_aspect)
                } else {
                    (thumb_w, thumb_w * size.y / size.x)
                };
                let img = Rect::from_center_size(pos2(cr.center().x, cr.min.y + 8.0 + thumb_w * max_aspect / 2.0), vec2(tw, th));
                cells.push(img);
                let resp = ui.interact(img.expand(6.0), Id::unique(("orgpage", i)), Sense::click_and_drag());
                if ui.is_rect_visible(cr) {
                    let tex = if self.grid_thumbs.contains_key(&i) || budget > 0 {
                        if !self.grid_thumbs.contains_key(&i) {
                            budget -= 1;
                        }
                        self.thumb(&ctx, i, px, true)
                    } else {
                        ctx.request_repaint();
                        None
                    };
                    let selected = self.page_sel.contains(&i);
                    let dragging_me = self.page_drag.as_ref().is_some_and(|m| m.contains(&i));
                    let p = ui.painter();
                    if selected {
                        p.rect_filled(img.expand(7.0), CornerRadius::same(6), Color32::from_rgba_unmultiplied(198, 40, 40, 60));
                    }
                    p.rect_filled(img.translate(vec2(0.0, 3.0)), 2.0, Color32::from_black_alpha(70));
                    let tint = if dragging_me { Color32::from_white_alpha(90) } else { Color32::WHITE };
                    match tex {
                        Some(id) => {
                            p.image(id, img, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), tint);
                        }
                        None => {
                            p.rect_filled(img, 0.0, Color32::WHITE);
                        }
                    }
                    if selected {
                        p.rect_stroke(img.expand(3.0), CornerRadius::same(4), Stroke::new(2.5, RED), StrokeKind::Outside);
                    } else if resp.hovered() {
                        p.rect_stroke(img.expand(2.0), CornerRadius::same(3), Stroke::new(1.0, DESK_TEXT), StrokeKind::Outside);
                    }
                    p.text(
                        pos2(cr.center().x, cr.min.y + 8.0 + thumb_w * max_aspect + 16.0),
                        Align2::CENTER_CENTER,
                        (i + 1).to_string(),
                        FontId::proportional(13.0),
                        if selected { Color32::WHITE } else { DESK_TEXT },
                    );
                }
                if resp.clicked() {
                    let m = ctx.input(|i| i.modifiers);
                    if platform::TOUCH {
                        // Handy: Antippen schaltet die Auswahl um (ein Doppeltipp hebt sich so wieder auf)
                        if !self.page_sel.remove(&i) {
                            self.page_sel.insert(i);
                        }
                    } else if m.command {
                        if !self.page_sel.remove(&i) {
                            self.page_sel.insert(i);
                        }
                    } else if m.shift {
                        let a = self.page_sel.iter().next().copied().unwrap_or(i);
                        self.page_sel = (a.min(i)..=a.max(i)).collect();
                    } else {
                        self.page_sel.clear();
                        self.page_sel.insert(i);
                    }
                }
                if resp.double_clicked() {
                    open_page = Some(i);
                }
                if resp.drag_started() {
                    // Touch: wie lange lag der Finger still, bevor er sich bewegt hat?
                    // Touch: Wischen scrollt, nur im Verschiebemodus werden Seiten gezogen
                    if platform::TOUCH && !self.org_move {
                        // kurzes Wischen = scrollen (nur senkrecht)
                        self.org_scroll = true;
                    } else {
                        if !self.page_sel.contains(&i) {
                            self.page_sel.clear();
                            self.page_sel.insert(i);
                        }
                        self.page_drag = Some(self.page_sel.iter().copied().collect());
                    }
                }
                if self.org_scroll && resp.dragged() {
                    let dy = resp.drag_delta().y;
                    ui.scroll_with_delta_animation(vec2(0.0, dy), egui::style::ScrollAnimation::none());
                }
                if resp.drag_stopped() {
                    self.org_scroll = false;
                }
                // Touch braucht kein Kontextmenü (langes Drücken öffnete es ungewollt)
                if !platform::TOUCH { resp.context_menu(|ui| {
                    if !self.page_sel.contains(&i) {
                        self.page_sel.clear();
                        self.page_sel.insert(i);
                    }
                    let sel: Vec<usize> = self.page_sel.iter().copied().collect();
                    if ui.button(il(IC_ROTATE, t("Rechts drehen", "Rotate right"))).clicked() {
                        ctx_op = Some(PageOp::Rotate(sel.clone(), true));
                        ui.close();
                    }
                    if ui.button(il(IC_ROTATE, t("Links drehen", "Rotate left"))).clicked() {
                        ctx_op = Some(PageOp::Rotate(sel.clone(), false));
                        ui.close();
                    }
                    if ui.button(il(IC_UP, t("An den Anfang", "Move to start"))).clicked() {
                        ctx_op = Some(PageOp::Reorder(move_order(n, &sel, 0)));
                        ui.close();
                    }
                    if ui.button(il(IC_DOWN, t("Ans Ende", "Move to end"))).clicked() {
                        ctx_op = Some(PageOp::Reorder(move_order(n, &sel, n)));
                        ui.close();
                    }
                    ui.menu_button(il(IC_SEND, t("In Tab", "To tab")), |ui| {
                        if let Some((target, mv)) = self.tab_target_items(ui, sel.len()) {
                            ctx_transfer = Some((target, sel.clone(), mv));
                        }
                    });
                    ui.separator();
                    if ui.add_enabled(sel.len() < n, Button::new(il(IC_DELETE, t("Löschen", "Delete")))).clicked() {
                        ctx_op = Some(PageOp::Delete(sel.clone()));
                        ui.close();
                    }
                }); }
            }
            if self.page_drag.is_some() {
                if let Some(p) = pointer.filter(|p| !self.over_other_tab(*p)) {
                    Self::paint_drop_marker(ui, &cells, p, true);
                    let clip = ui.clip_rect();
                    if p.y < clip.min.y + 40.0 {
                        ui.scroll_with_delta(vec2(0.0, 14.0));
                    } else if p.y > clip.max.y - 40.0 {
                        ui.scroll_with_delta(vec2(0.0, -14.0));
                    }
                    ctx.set_cursor_icon(CursorIcon::Grabbing);
                    // Anzahl als kleines Etikett am Zeiger
                    let k = self.page_drag.as_ref().map(|m| m.len()).unwrap_or(0);
                    if k > 1 {
                        let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, Id::unique("dragcount")));
                        let r = Rect::from_center_size(p + vec2(18.0, 18.0), vec2(26.0, 20.0));
                        painter.rect_filled(r, 10.0, RED);
                        painter.text(r.center(), Align2::CENTER_CENTER, k.to_string(), FontId::proportional(12.0), Color32::WHITE);
                    }
                }
            }
        });
        if self.page_drag.is_some() && ctx.input(|i| i.pointer.any_released()) {
            self.finish_page_drag(&cells, pointer, true);
        }
        if let Some((target, pages, mv)) = ctx_transfer {
            self.transfer_pages(target, pages, mv);
            return;
        }
        if let Some(op) = ctx_op {
            let resets = matches!(op, PageOp::Delete(_));
            if let PageOp::Reorder(order) = &op {
                let moved: Vec<usize> = self.page_sel.iter().copied().collect();
                let new_pos: std::collections::BTreeSet<usize> =
                    moved.iter().filter_map(|m| order.iter().position(|o| o == m)).collect();
                self.page_op(op);
                self.page_sel = new_pos;
            } else {
                self.page_op(op);
            }
            if resets {
                self.page_sel.clear();
            }
        }
        if let Some(i) = open_page {
            self.view = View::Read;
            self.scroll_to(i, 0.0);
        }
    }

    // -----------------------------------------------------------------------
    // Startbildschirm

    fn welcome(&mut self, ui: &mut Ui) {
        let mut open: Option<PathBuf> = None;
        ui.vertical_centered(|ui| {
            ui.add_space((ui.available_height() * 0.16).max(24.0));
            if let Some(tex) = &self.logo {
                ui.add(egui::Image::new(tex).fit_to_exact_size(vec2(112.0, 112.0)));
            }
            ui.add_space(10.0);
            ui.label(RichText::new("SpeedyPDF").family(FontFamily::Name("strong".into())).size(30.0).color(INK));
            ui.label(RichText::new(t("PDFs ansehen, markieren und beschriften.", "View, highlight and annotate PDFs.")).size(15.0).color(MUTED));
            ui.add_space(22.0);
            let narrow = ui.available_width() < 480.0;
            let primary = Button::new(il_c(IC_OPEN, t("PDF öffnen", "Open PDF"), Color32::WHITE)).fill(RED).min_size(vec2(220.0, 46.0));
            let outline = |b: Button<'static>| b.fill(Color32::WHITE).stroke(Stroke::new(1.0, LINE)).min_size(vec2(220.0, 46.0));
            let secondary = outline(Button::new(il(IC_MERGE, t("PDFs zusammenfügen", "Merge PDFs"))));
            let third = outline(Button::new(il(IC_CONVERT, convert_label(false))));
            if narrow {
                if ui.add(primary).clicked() {
                    self.dialog_open();
                }
                ui.add_space(8.0);
                if ui.add(secondary).clicked() {
                    self.open_merge_dialog();
                }
                ui.add_space(8.0);
                if ui.add(third).clicked() {
                    self.dialog_convert();
                }
            } else {
                ui.horizontal(|ui| {
                    let w = 3.0 * 220.0 + 2.0 * 12.0;
                    ui.add_space(((ui.available_width() - w) / 2.0).max(0.0));
                    if ui.add(primary).clicked() {
                        self.dialog_open();
                    }
                    ui.add_space(6.0);
                    if ui.add(secondary).clicked() {
                        self.open_merge_dialog();
                    }
                    ui.add_space(6.0);
                    if ui.add(third).on_hover_text(convert_tip()).clicked() {
                        self.dialog_convert();
                    }
                });
            }
            if !platform::TOUCH {
                ui.add_space(6.0);
                ui.label(RichText::new(t("oder Dateien in dieses Fenster ziehen", "or drop files into this window")).color(MUTED).size(12.5));
            }

            if !self.s.recent.is_empty() && !platform::TOUCH {
                ui.add_space(30.0);
                let w = 440.0_f32.min(ui.available_width() - 32.0);
                Frame::new()
                    .fill(Color32::WHITE)
                    .stroke(Stroke::new(1.0, LINE))
                    .corner_radius(10)
                    .inner_margin(Margin::symmetric(8, 8))
                    .show(ui, |ui| {
                        ui.set_width(w);
                        ui.with_layout(Layout::top_down(Align::Min), |ui| {
                            ui.add_space(2.0);
                            ui.horizontal(|ui| {
                                ui.add_space(6.0);
                                ui.label(heading(t("Zuletzt geöffnet", "Recent files")).size(14.0));
                            });
                            ui.add_space(2.0);
                            for r in self.s.recent.iter().take(6) {
                                let path = Path::new(r);
                                let name = path.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or(r.clone());
                                let dir = path.parent().map(|p| p.display().to_string()).unwrap_or_default();
                                let (rect, resp) = ui.allocate_exact_size(vec2(w, 40.0), Sense::click());
                                if resp.hovered() {
                                    ui.painter().rect_filled(rect, 6.0, HOVER);
                                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                }
                                let p = ui.painter();
                                p.text(pos2(rect.min.x + 18.0, rect.center().y), Align2::CENTER_CENTER, IC_PAGE, FontId::new(16.0, icon_family()), MUTED);
                                let tw = w - 48.0;
                                let (f_name, f_dir) = (FontId::proportional(14.0), FontId::proportional(11.5));
                                let name = elide_middle(p, &name, &f_name, tw);
                                let dir = elide_middle(p, &dir, &f_dir, tw);
                                p.text(pos2(rect.min.x + 36.0, rect.min.y + 13.0), Align2::LEFT_CENTER, name, f_name, INK);
                                p.text(pos2(rect.min.x + 36.0, rect.min.y + 28.0), Align2::LEFT_CENTER, dir, f_dir, MUTED);
                                if resp.on_hover_text(r).clicked() {
                                    open = Some(PathBuf::from(r));
                                }
                            }
                        });
                    });
            }
            if !self.is_default {
                ui.add_space(26.0);
                let b = Button::new(il_c(IC_STAR, t("SpeedyPDF als Standard-PDF-Programm festlegen", "Make SpeedyPDF the default PDF app"), MUTED))
                    .fill(Color32::TRANSPARENT);
                if ui.add(b).clicked() {
                    platform::open_default_settings();
                    self.is_default = platform::is_default();
                }
            }
        });
        if let Some(p) = open {
            self.open_path(&p);
        }
    }

    // -----------------------------------------------------------------------
    // Dialoge

    fn dialogs(&mut self, ctx: &egui::Context) {
        if let Some(e) = self.error.clone() {
            let mut close = false;
            modal(ctx, Id::unique("error")).show(ctx, |ui| {
                ui.set_max_width(fit_width(ui, 440.0));
                ui.label(heading(t("Das hat nicht geklappt", "That didn't work")));
                ui.add_space(6.0);
                ui.label(e);
                ui.add_space(12.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.add(Button::new(RichText::new("OK").color(Color32::WHITE)).fill(RED).min_size(vec2(80.0, 30.0))).clicked()
                        || ui.input(|i| i.key_pressed(Key::Enter) || i.key_pressed(Key::Escape))
                    {
                        close = true;
                    }
                });
            });
            if close {
                self.error = None;
            }
        }

        if self.password.is_some() {
            let mut submit = false;
            let mut cancel = false;
            modal(ctx, Id::unique("pw")).show(ctx, |ui| {
                ui.set_width(fit_width(ui, 320.0));
                let pw = self.password.as_mut().unwrap();
                ui.label(heading(t("Passwort eingeben", "Enter password")));
                ui.label(RichText::new(t("Dieses Dokument ist passwortgeschützt.", "This document is password protected.")).color(MUTED));
                ui.add_space(8.0);
                let r = ui.add(TextEdit::singleline(&mut pw.input).password(true).desired_width(f32::INFINITY).margin(Margin::symmetric(6, 5)));
                r.request_focus();
                if pw.wrong {
                    ui.label(RichText::new(t("Das Passwort stimmt nicht. Bitte erneut versuchen.", "Wrong password. Please try again.")).color(RED));
                }
                // Das Feld holt sich den Fokus jedes Mal zurück – Enter daher direkt abfragen.
                if ui.input(|i| i.key_pressed(Key::Enter)) && !pw.input.is_empty() {
                    submit = true;
                }
                ui.add_space(10.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.add(Button::new(RichText::new(t("Öffnen", "Open")).color(Color32::WHITE)).fill(RED).min_size(vec2(90.0, 30.0))).clicked() {
                        submit = true;
                    }
                    if ui.button(t("Abbrechen", "Cancel")).clicked() || ui.input(|i| i.key_pressed(Key::Escape)) {
                        cancel = true;
                    }
                });
            });
            if submit {
                let pw = self.password.take().unwrap();
                self.open_bytes(pw.bytes, Some(pw.input), pw.path, pw.name);
            } else if cancel {
                self.password = None;
            }
        }

        if self.pw_dlg.is_some() {
            self.password_dialog(ctx);
        }

        if self.export_dlg.is_some() {
            let n = self.doc.as_ref().map(|d| d.page_count()).unwrap_or(1);
            let mut go = false;
            let mut cancel = false;
            modal(ctx, Id::unique("export")).show(ctx, |ui| {
                ui.set_width(fit_width(ui, 360.0));
                let d = self.export_dlg.as_mut().unwrap();
                ui.label(heading(t("Als Bilder exportieren", "Export as images")));
                ui.label(RichText::new(t("Jede Seite wird eine eigene Bilddatei.", "Each page becomes its own image file.")).color(MUTED));
                ui.add_space(10.0);
                egui::Grid::new("exgrid").num_columns(2).spacing(vec2(16.0, 10.0)).show(ui, |ui| {
                    ui.label(RichText::new(t("Format", "Format")).color(MUTED));
                    ui.horizontal(|ui| {
                        ui.radio_value(&mut d.fmt, Format::Png, "PNG");
                        ui.radio_value(&mut d.fmt, Format::Jpg, "JPG");
                    });
                    ui.end_row();
                    ui.label(RichText::new(t("Auflösung", "Resolution")).color(MUTED));
                    egui::ComboBox::from_id_salt("dpi").width(200.0).selected_text(format!("{} dpi", d.dpi)).show_ui(ui, |ui| {
                        for (v, de, en) in [
                            (72, "72 dpi – Bildschirm", "72 dpi – screen"),
                            (150, "150 dpi – Standard", "150 dpi – standard"),
                            (300, "300 dpi – Druck", "300 dpi – print"),
                            (600, "600 dpi – sehr hoch", "600 dpi – very high"),
                        ] {
                            ui.selectable_value(&mut d.dpi, v, t(de, en));
                        }
                    });
                    ui.end_row();
                    ui.label(RichText::new(t("Seiten", "Pages")).color(MUTED));
                    ui.vertical(|ui| {
                        ui.radio_value(&mut d.mode, 0, format!("{} ({n})", t("Alle", "All")));
                        ui.radio_value(&mut d.mode, 1, t("Aktuelle Seite", "Current page"));
                        ui.horizontal(|ui| {
                            ui.radio_value(&mut d.mode, 2, t("Von", "From"));
                            ui.add(egui::DragValue::new(&mut d.from).range(1..=n));
                            ui.label(t("bis", "to"));
                            ui.add(egui::DragValue::new(&mut d.to).range(1..=n));
                        });
                    });
                    ui.end_row();
                });
                ui.add_space(14.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.add(Button::new(RichText::new(t("Exportieren …", "Export …")).color(Color32::WHITE)).fill(RED).min_size(vec2(110.0, 30.0))).clicked() {
                        go = true;
                    }
                    if ui.button(t("Abbrechen", "Cancel")).clicked() || ui.input(|i| i.key_pressed(Key::Escape)) {
                        cancel = true;
                    }
                });
            });
            if go {
                let d = self.export_dlg.take().unwrap();
                self.start_export(&d);
            } else if cancel {
                self.export_dlg = None;
            }
        }

        if self.print_dlg.is_some() {
            self.print_dialog(ctx);
        }

        if self.merge.is_some() {
            self.merge_dialog(ctx);
        }

        if self.discard_prompt.is_some() {
            let mut choice = None;
            modal(ctx, Id::unique("discard")).show(ctx, |ui| {
                ui.set_width(fit_width(ui, 360.0));
                ui.label(heading(t("Ungespeicherte Änderungen", "Unsaved changes")));
                ui.label(RichText::new(t(
                    "Das aktuelle Dokument wurde geändert. Änderungen verwerfen?",
                    "The current document has changed. Discard changes?",
                )).color(MUTED));
                ui.add_space(12.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.add(Button::new(RichText::new(t("Verwerfen", "Discard")).color(Color32::WHITE)).fill(RED).min_size(vec2(110.0, 36.0))).clicked() {
                        choice = Some(true);
                    }
                    if ui.button(t("Abbrechen", "Cancel")).clicked() {
                        choice = Some(false);
                    }
                });
            });
            match choice {
                Some(true) => {
                    if let Some(f) = self.discard_prompt.take() {
                        self.dirty = false;
                        f(self);
                    }
                }
                Some(false) => self.discard_prompt = None,
                None => {}
            }
        }

        if self.about {
            modal(ctx, Id::unique("about")).show(ctx, |ui| {
                ui.set_width(fit_width(ui, 380.0));
                ui.vertical_centered(|ui| {
                    if let Some(tex) = &self.logo {
                        ui.add(egui::Image::new(tex).fit_to_exact_size(vec2(72.0, 72.0)));
                    }
                    ui.label(heading(&format!("SpeedyPDF {}", env!("CARGO_PKG_VERSION"))).size(19.0));
                    ui.label(RichText::new(t("Schneller, schlanker PDF-Editor", "Fast, lean PDF editor")).color(MUTED));
                });
                ui.add_space(12.0);
                let rows: [(&str, &str, &str); 8] = [
                    ("Strg+O / S / P", "Öffnen / Speichern / Drucken", "Open / Save / Print"),
                    ("Strg+F", "Suchen", "Find"),
                    ("Strg+Z / Y", "Rückgängig / Wiederholen", "Undo / Redo"),
                    ("Strg+C / X / V", "Kopieren / Ausschneiden / Einfügen", "Copy / Cut / Paste"),
                    ("Entf", "Element oder Seiten löschen", "Delete element or pages"),
                    ("Strg+Mausrad", "Zoomen", "Zoom"),
                    ("Strg+0", "Seitenbreite", "Fit width"),
                    ("V H T P W", "Werkzeuge", "Tools"),
                ];
                egui::Grid::new("keys").num_columns(2).spacing(vec2(18.0, 5.0)).show(ui, |ui| {
                    for (k, de, en) in rows {
                        let k = i18n::keys(k);
                        ui.label(RichText::new(k).color(INK).family(FontFamily::Name("strong".into())).size(12.5));
                        ui.label(RichText::new(t(de, en)).color(MUTED).size(12.5));
                        ui.end_row();
                    }
                });
                ui.add_space(10.0);
                ui.label(RichText::new(t("PDF-Darstellung: PDFium (BSD-Lizenz)", "PDF rendering: PDFium (BSD license)")).color(MUTED).size(11.5));
                ui.add_space(8.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button(t("Schließen", "Close")).clicked() || ui.input(|i| i.key_pressed(Key::Escape)) {
                        self.about = false;
                    }
                });
            });
        }
    }

    /// Druckdialog: Drucker, Seiten, Kopien, Größe – rechts die Vorschau des Blatts.
    fn print_dialog(&mut self, ctx: &egui::Context) {
        let mut go = false;
        let mut cancel = false;
        // Esc in einer offenen Auswahlliste schliesst nur die Liste, nicht den Dialog
        let popup_open = egui::Popup::is_any_open(ctx);
        modal(ctx, Id::unique("print")).show(ctx, |ui| {
            let d = self.print_dlg.as_mut().unwrap();
            let n = d.sizes.len().max(1);
            ui.label(heading(t("Drucken", "Print")));
            ui.add_space(10.0);
            ui.horizontal_top(|ui| {
                // --- Einstellungen
                ui.vertical(|ui| {
                    ui.set_width(300.0);
                    egui::Grid::new("prgrid").num_columns(2).spacing(vec2(14.0, 10.0)).show(ui, |ui| {
                        ui.label(RichText::new(t("Drucker", "Printer")).color(MUTED));
                        ui.vertical(|ui| {
                            let before = d.printer;
                            egui::ComboBox::from_id_salt("printer")
                                .width(210.0)
                                .truncate()
                                .selected_text(d.printers[d.printer].clone())
                                .show_ui(ui, |ui| {
                                    for (i, p) in d.printers.iter().enumerate() {
                                        ui.selectable_value(&mut d.printer, i, p);
                                    }
                                });
                            if d.printer != before {
                                d.devmode = print::default_settings(&d.printers[d.printer]);
                                d.refresh_paper();
                                d.tex = None;
                            }
                            if cfg!(windows) && ui.button(t("Druckereinstellungen …", "Printer settings …")).on_hover_text(t("Papier, Ausrichtung, Farbe, Qualität …", "Paper, orientation, colour, quality …")).clicked() {
                                if let Some(dm) = print::properties(&d.printers[d.printer], d.devmode.as_deref()) {
                                    d.devmode = Some(dm);
                                    d.refresh_paper();
                                    d.tex = None;
                                }
                            }
                        });
                        ui.end_row();

                        ui.label(RichText::new(t("Papier", "Paper")).color(MUTED));
                        if d.papers.is_empty() {
                            ui.label(paper_label(d.paper.size));
                        } else {
                            // Linux: Papier direkt wählen (CUPS kennt keinen Treiberdialog)
                            let label = |code: &str, size: Option<Vec2>| match size {
                                Some(s) => paper_label(s),
                                None => code.split_once('=').map(|(_, v)| v).unwrap_or(code).to_string(),
                            };
                            let current = d.devmode.as_deref().and_then(|b| std::str::from_utf8(b).ok()).unwrap_or("").to_string();
                            let shown = d.papers.iter().find(|(c, _)| *c == current).map(|(c, s)| label(c, *s)).unwrap_or_else(|| paper_label(d.paper.size));
                            let mut pick = None;
                            egui::ComboBox::from_id_salt("paper").width(210.0).selected_text(shown).show_ui(ui, |ui| {
                                for (code, size) in &d.papers {
                                    if ui.selectable_label(*code == current, label(code, *size)).clicked() {
                                        pick = Some(code.clone());
                                    }
                                }
                            });
                            if let Some(code) = pick {
                                d.devmode = Some(code.into_bytes());
                                let name = d.printers[d.printer].clone();
                                d.paper = print::paper(&name, d.devmode.as_deref()).unwrap_or(print::Paper::A4);
                                d.tex = None;
                            }
                        }
                        ui.end_row();

                        ui.label(RichText::new(t("Seiten", "Pages")).color(MUTED));
                        ui.vertical(|ui| {
                            ui.radio_value(&mut d.mode, 0, format!("{} ({n})", t("Alle", "All")));
                            ui.radio_value(&mut d.mode, 1, format!("{} ({})", t("Aktuelle Seite", "Current page"), d.current + 1));
                            ui.horizontal(|ui| {
                                ui.radio_value(&mut d.mode, 2, t("Von", "From"));
                                if ui.add(egui::DragValue::new(&mut d.from).range(1..=n)).changed() {
                                    d.mode = 2;
                                }
                                ui.label(t("bis", "to"));
                                if ui.add(egui::DragValue::new(&mut d.to).range(1..=n)).changed() {
                                    d.mode = 2;
                                }
                            });
                        });
                        ui.end_row();

                        ui.label(RichText::new(t("Kopien", "Copies")).color(MUTED));
                        ui.add(egui::DragValue::new(&mut d.copies).range(1..=99));
                        ui.end_row();

                        ui.label(RichText::new(t("Größe", "Size")).color(MUTED));
                        ui.vertical(|ui| {
                            use print::Scale;
                            ui.radio_value(&mut d.scale, Scale::Shrink, t("Große Seiten verkleinern", "Shrink oversized pages"));
                            ui.radio_value(&mut d.scale, Scale::Fit, t("An Blatt anpassen", "Fit to paper"));
                            ui.radio_value(&mut d.scale, Scale::Actual, t("Originalgröße (100 %)", "Actual size (100 %)"));
                        });
                        ui.end_row();
                    });
                });
                ui.add_space(12.0);
                // --- Vorschau
                ui.vertical(|ui| {
                    let pages = d.pages();
                    d.preview = d.preview.min(pages.len().saturating_sub(1));
                    let page = pages.get(d.preview).copied().unwrap_or(0);
                    let (bw, bh) = (300.0, 360.0);
                    let (rect, _) = ui.allocate_exact_size(vec2(bw, bh), Sense::hover());
                    let painter = ui.painter_at(rect);
                    painter.rect_filled(rect, 6.0, RAIL);
                    let paper = d.paper;
                    let s = ((bw - 28.0) / paper.size.x).min((bh - 28.0) / paper.size.y);
                    let sheet = Rect::from_center_size(rect.center(), paper.size * s);
                    painter.rect_filled(sheet.translate(vec2(1.5, 2.5)), 0.0, Color32::from_black_alpha(40));
                    painter.rect_filled(sheet, 0.0, Color32::WHITE);
                    let area = Rect::from_min_size(sheet.min + paper.area.min.to_vec2() * s, paper.area.size() * s);
                    if let Some(&size) = d.sizes.get(page) {
                        let (rot, r) = print::place(size, paper.area.size(), d.scale);
                        let target = Rect::from_min_size(area.min + r.min.to_vec2() * s, r.size() * s);
                        let ppp = ui.ctx().pixels_per_point();
                        // Breite der ungedrehten Seite in Bildschirmpixeln
                        let px = ((if rot { target.height() } else { target.width() }) * ppp).round().max(1.0) as u32;
                        let key = (page, rot, px);
                        if d.tex.as_ref().map(|(k, _)| *k) != Some(key) {
                            d.tex = d.doc.as_ref().and_then(|doc| {
                                let dpi = px as f32 / size.x * 72.0;
                                let mut img = pdf::render_page_dpi(doc, page, dpi)?;
                                if rot {
                                    // gleiche Drehrichtung wie beim Druck: GDI-Druck (Windows) im Uhrzeigersinn,
                                    // CUPS (Linux) gegen den Uhrzeigersinn
                                    img = if cfg!(target_os = "linux") { image::imageops::rotate270(&img) } else { image::imageops::rotate90(&img) };
                                }
                                let ci = ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw());
                                Some((key, ui.ctx().load_texture("print_preview", ci, TextureOptions::LINEAR)))
                            });
                        }
                        // Was über den bedruckbaren Bereich hinausgeht, wird nicht gedruckt
                        let clip = painter.with_clip_rect(area.intersect(rect));
                        match &d.tex {
                            Some((_, tex)) => {
                                clip.image(tex.id(), target, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                            }
                            None => {
                                clip.rect_stroke(target, 0.0, Stroke::new(1.0, LINE), StrokeKind::Inside);
                            }
                        }
                        if area.min != sheet.min || area.max != sheet.max {
                            painter.rect_stroke(area, 0.0, Stroke::new(0.5, Color32::from_rgba_unmultiplied(30, 110, 230, 60)), StrokeKind::Outside);
                        }
                    }
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.set_width(bw);
                        let total = pages.len();
                        if ui.add_enabled(d.preview > 0, Button::new(il(IC_PREV, "")).min_size(vec2(32.0, 28.0))).clicked() {
                            d.preview -= 1;
                        }
                        let label = format!("{} {} · {} {} {}", t("Seite", "Page"), page + 1, d.preview + 1, t("von", "of"), total);
                        let w = ui.available_width() - 40.0;
                        ui.add_sized(vec2(w, 28.0), egui::Label::new(RichText::new(label).color(MUTED)));
                        if ui.add_enabled(d.preview + 1 < total, Button::new(il(IC_NEXT, "")).min_size(vec2(32.0, 28.0))).clicked() {
                            d.preview += 1;
                        }
                    });
                    // Mausrad über der Vorschau blättert
                    if ui.rect_contains_pointer(rect) {
                        let dy: f32 = ui.input(|i| i.events.iter().map(|e| if let Event::MouseWheel { delta, .. } = e { delta.y } else { 0.0 }).sum());
                        if dy < -1.0 && d.preview + 1 < pages.len() {
                            d.preview += 1;
                        } else if dy > 1.0 && d.preview > 0 {
                            d.preview -= 1;
                        }
                    }
                });
            });
            ui.add_space(14.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let sheets = d.pages().len() * d.copies;
                if ui.add(Button::new(il_c(IC_PRINT, t("Drucken", "Print"), Color32::WHITE)).fill(RED).min_size(vec2(110.0, 30.0))).clicked() {
                    go = true;
                }
                if ui.button(t("Abbrechen", "Cancel")).clicked() || (!popup_open && ui.input(|i| i.key_pressed(Key::Escape))) {
                    cancel = true;
                }
                ui.label(RichText::new(format!("{sheets} {}", t("Blatt", if sheets == 1 { "sheet" } else { "sheets" }))).color(MUTED));
            });
        });
        if go {
            let d = self.print_dlg.take().unwrap();
            self.run_print(d);
        } else if cancel {
            self.print_dlg = None;
        }
    }

    fn password_dialog(&mut self, ctx: &egui::Context) {
        let Some(doc) = &self.doc else {
            self.pw_dlg = None;
            return;
        };
        let locked = doc.encrypted;
        let mut action: Option<Option<String>> = None;
        let mut cancel = false;
        modal(ctx, Id::unique("pwdlg")).show(ctx, |ui| {
            ui.set_width(fit_width(ui, 380.0));
            let d = self.pw_dlg.as_mut().unwrap();
            ui.label(heading(t("Passwortschutz", "Password protection")));
            let info = if locked {
                t("Dieses Dokument ist passwortgeschützt. Du kannst den Schutz entfernen oder ein neues Passwort festlegen.",
                  "This document is password protected. You can remove the protection or set a new password.")
            } else {
                t("Wer das Dokument öffnen will, muss dann dieses Passwort eingeben (AES-256-Verschlüsselung).",
                  "Anyone opening the document will need to enter this password (AES-256 encryption).")
            };
            ui.label(RichText::new(info).color(MUTED));
            ui.add_space(10.0);
            egui::Grid::new("pwgrid").num_columns(2).spacing(vec2(12.0, 8.0)).show(ui, |ui| {
                ui.label(RichText::new(if locked { t("Neues Passwort", "New password") } else { t("Passwort", "Password") }).color(MUTED));
                let r = ui.add(TextEdit::singleline(&mut d.new).password(true).background_color(RAIL).desired_width(210.0).margin(Margin::symmetric(6, 5)));
                if !d.focused {
                    r.request_focus();
                    d.focused = true;
                }
                ui.end_row();
                ui.label(RichText::new(t("Wiederholen", "Repeat")).color(MUTED));
                ui.add(TextEdit::singleline(&mut d.repeat).password(true).background_color(RAIL).desired_width(210.0).margin(Margin::symmetric(6, 5)));
                ui.end_row();
            });
            let mismatch = !d.repeat.is_empty() && d.new != d.repeat;
            if mismatch {
                ui.label(RichText::new(t("Die Passwörter stimmen nicht überein.", "The passwords do not match.")).color(RED));
            }
            let can_set = !d.new.is_empty() && d.new == d.repeat;
            ui.add_space(6.0);
            ui.label(RichText::new(t("Die Änderung wird beim Speichern in die Datei übernommen.", "The change is written to the file when you save.")).color(MUTED).size(12.0));
            if locked {
                ui.add_space(8.0);
                if ui.button(il(IC_UNLOCK, t("Schutz entfernen", "Remove protection"))).clicked() {
                    action = Some(None);
                }
            }
            ui.add_space(12.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let label = if locked { t("Passwort ändern", "Change password") } else { t("Passwort setzen", "Set password") };
                let b = Button::new(il_c(IC_LOCK, label, Color32::WHITE)).fill(if can_set { RED } else { MUTED }).min_size(vec2(140.0, 30.0));
                if ui.add_enabled(can_set, b).clicked() || (can_set && ui.input(|i| i.key_pressed(Key::Enter))) {
                    action = Some(Some(d.new.clone()));
                }
                if ui.button(t("Abbrechen", "Cancel")).clicked() || ui.input(|i| i.key_pressed(Key::Escape)) {
                    cancel = true;
                }
            });
        });
        if let Some(pw) = action {
            self.pw_dlg = None;
            self.page_op(PageOp::Password(pw));
        } else if cancel {
            self.pw_dlg = None;
        }
    }

    fn merge_dialog(&mut self, ctx: &egui::Context) {
        let mut action: Option<&str> = None;
        modal(ctx, Id::unique("merge")).show(ctx, |ui| {
            ui.set_width(fit_width(ui, 500.0));
            ui.label(heading(t("PDFs zusammenfügen", "Merge PDFs")));
            ui.label(
                RichText::new(t(
                    "Angehakte Dokumente werden in dieser Reihenfolge zu einem neuen Dokument verbunden.",
                    "Checked documents are combined into a new document in this order.",
                ))
                .color(MUTED),
            );
            ui.add_space(10.0);
            let m = self.merge.as_mut().unwrap();
            let mut swap: Option<(usize, usize)> = None;
            let mut remove: Option<usize> = None;
            Frame::new().fill(RAIL).corner_radius(8).inner_margin(Margin::same(6)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                if m.files.is_empty() {
                    ui.add_space(18.0);
                    ui.vertical_centered(|ui| {
                        ui.label(RichText::new(t("Noch keine Dateien – füge mindestens zwei hinzu.", "No files yet – add at least two.")).color(MUTED));
                    });
                    ui.add_space(18.0);
                }
                ScrollArea::vertical().max_height(320.0).auto_shrink([false, true]).show(ui, |ui| {
                    let len = m.files.len();
                    let mut pos = 0;
                    for k in 0..len {
                        let e = &mut m.files[k];
                        if e.include {
                            pos += 1;
                        }
                        let row = Frame::new()
                            .fill(if m.sel == Some(k) { RED_SOFT } else { Color32::WHITE })
                            .corner_radius(6)
                            .inner_margin(Margin::symmetric(8, 4))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.checkbox(&mut e.include, "").on_hover_text(t("Beim Zusammenfügen verwenden", "Include when merging"));
                                    let n = if e.include { pos.to_string() } else { "–".into() };
                                    ui.label(RichText::new(n).color(MUTED).size(12.0));
                                    let icon = if e.from_tab { IC_PAGE } else { IC_FOLDER_ADD };
                                    ui.label(RichText::new(icon).family(icon_family()).color(MUTED))
                                        .on_hover_text(if e.from_tab { t("Offener Tab", "Open tab") } else { t("Hinzugefügte Datei", "Added file") });
                                    let col = if e.include { INK } else { MUTED };
                                    ui.add(egui::Label::new(RichText::new(&e.file.name).color(col)).truncate())
                                        .on_hover_text(e.file.location.clone().unwrap_or_else(|| e.file.name.clone()));
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        ui.spacing_mut().item_spacing.x = 0.0;
                                        if !e.from_tab
                                            && ui.add(Button::new(il(IC_CLOSE, "")).min_size(vec2(26.0, 24.0))).on_hover_text(t("Entfernen", "Remove")).clicked()
                                        {
                                            remove = Some(k);
                                        }
                                        if ui.add_enabled(k + 1 < len, Button::new(il(IC_DOWN, "")).min_size(vec2(26.0, 24.0))).clicked() {
                                            swap = Some((k, k + 1));
                                        }
                                        if ui.add_enabled(k > 0, Button::new(il(IC_UP, "")).min_size(vec2(26.0, 24.0))).clicked() {
                                            swap = Some((k, k - 1));
                                        }
                                    });
                                });
                            });
                        if row.response.interact(Sense::click()).clicked() {
                            m.sel = Some(k);
                        }
                        ui.add_space(3.0);
                    }
                });
            });
            if let Some((a, b)) = swap {
                m.files.swap(a, b);
                m.sel = Some(b);
            }
            if let Some(k) = remove {
                m.files.remove(k);
                m.sel = None;
            }
            ui.add_space(8.0);
            if ui.button(il(IC_FOLDER_ADD, t("Weitere Dateien hinzufügen …", "Add more files …"))).clicked() {
                action = Some("add");
            }
            ui.add_space(12.0);
            let count = m.files.iter().filter(|e| e.include).count();
            let can = count >= 2;
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let label = format!("{} ({count})", t("Zusammenfügen", "Merge"));
                let b = Button::new(il_c(IC_MERGE, &label, Color32::WHITE)).fill(if can { RED } else { MUTED }).min_size(vec2(140.0, 30.0));
                if ui.add_enabled(can, b).clicked() {
                    action = Some("merge");
                }
                if ui.button(t("Abbrechen", "Cancel")).clicked() || ui.input(|i| i.key_pressed(Key::Escape)) {
                    action = Some("cancel");
                }
            });
        });
        match action {
            Some("add") => self.merge_add_files(),
            Some("merge") => self.run_merge(),
            Some("cancel") => self.merge = None,
            _ => {}
        }
    }
}
