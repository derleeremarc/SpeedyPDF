//! Bearbeitbare Elemente, die über den PDF-Seiten liegen, bis gespeichert wird.
//! Alle Koordinaten sind Anzeige-Koordinaten der Seite in Punkt (1/72 Zoll),
//! Ursprung oben links, y nach unten.

use egui::{Color32, Pos2, Rect, Vec2};
use std::sync::Arc;

pub struct ImageData {
    pub id: u64,
    pub rgba: image::RgbaImage,
}

#[derive(Clone)]
pub enum Kind {
    /// Farbige Markierung (über Text oder als Fläche).
    Highlight { rects: Vec<Rect>, color: Color32 },
    /// Weiße Fläche zum Abdecken.
    Whiteout { rect: Rect },
    /// Freihandlinie.
    Ink { points: Vec<Pos2>, color: Color32, width: f32 },
    /// Textfeld, `pos` = linke obere Ecke.
    Text { pos: Pos2, text: String, size: f32, color: Color32, bold: bool },
    /// Bild.
    Image { rect: Rect, img: Arc<ImageData> },
}

#[derive(Clone)]
pub struct Item {
    pub id: u64,
    pub page: usize,
    pub kind: Kind,
}

impl Item {
    /// Begrenzungsrechteck (für Text wird die gemessene Größe benötigt).
    pub fn bounds(&self, text_size: Option<Vec2>) -> Rect {
        match &self.kind {
            Kind::Highlight { rects, .. } => rects.iter().fold(Rect::NOTHING, |a, r| a.union(*r)),
            Kind::Whiteout { rect } | Kind::Image { rect, .. } => *rect,
            Kind::Ink { points, width, .. } => {
                Rect::from_points(points).expand(*width / 2.0 + 1.0)
            }
            Kind::Text { pos, size, .. } => {
                Rect::from_min_size(*pos, text_size.unwrap_or(Vec2::new(*size * 4.0, *size * 1.2)))
            }
        }
    }

    pub fn translate(&mut self, d: Vec2) {
        match &mut self.kind {
            Kind::Highlight { rects, .. } => rects.iter_mut().for_each(|r| *r = r.translate(d)),
            Kind::Whiteout { rect } | Kind::Image { rect, .. } => *rect = rect.translate(d),
            Kind::Ink { points, .. } => points.iter_mut().for_each(|p| *p += d),
            Kind::Text { pos, .. } => *pos += d,
        }
    }

    /// Alle Punkte mit einer Funktion abbilden (für Seitendrehung).
    pub fn map_points(&mut self, f: impl Fn(Pos2) -> Pos2) {
        let map_rect = |r: Rect| Rect::from_two_pos(f(r.min), f(r.max));
        match &mut self.kind {
            Kind::Highlight { rects, .. } => rects.iter_mut().for_each(|r| *r = map_rect(*r)),
            Kind::Whiteout { rect } => *rect = map_rect(*rect),
            Kind::Image { rect, .. } => {
                // Bild bleibt aufrecht, nur der Mittelpunkt wandert mit.
                let c = f(rect.center());
                *rect = Rect::from_center_size(c, rect.size());
            }
            Kind::Ink { points, .. } => points.iter_mut().for_each(|p| *p = f(*p)),
            Kind::Text { pos, .. } => *pos = f(*pos),
        }
    }

    pub fn is_resizable(&self) -> bool {
        matches!(self.kind, Kind::Whiteout { .. } | Kind::Image { .. } | Kind::Text { .. })
    }
}

pub const HIGHLIGHT_COLORS: [(&str, Color32); 5] = [
    ("Gelb", Color32::from_rgb(255, 235, 59)),
    ("Grün", Color32::from_rgb(118, 255, 122)),
    ("Blau", Color32::from_rgb(100, 200, 255)),
    ("Pink", Color32::from_rgb(255, 128, 200)),
    ("Orange", Color32::from_rgb(255, 170, 60)),
];

pub const INK_COLORS: [(&str, Color32); 5] = [
    ("Schwarz", Color32::from_rgb(20, 20, 20)),
    ("Rot", Color32::from_rgb(220, 30, 30)),
    ("Blau", Color32::from_rgb(25, 80, 210)),
    ("Grün", Color32::from_rgb(20, 150, 50)),
    ("Weiß", Color32::from_rgb(255, 255, 255)),
];
