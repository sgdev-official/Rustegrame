//! Procedural doodle wallpaper.
//!
//! Everything is drawn with the egui painter, so the dark + orange identity
//! ships without a single bundled image and costs almost no memory.

use eframe::egui::{self, Pos2, Rect, Stroke};

use crate::config::Theme;

pub fn wallpaper(painter: &egui::Painter, rect: Rect, theme: &Theme, show_doodle: bool) {
    painter.rect_filled(rect, 0.0, theme.wallpaper());
    if !show_doodle {
        return;
    }

    let tint = theme.doodle_rgba();
    if tint.a() == 0 {
        return;
    }

    // Soft orange glow in the upper right, like a distant ember.
    let glow_center = Pos2::new(rect.right() - rect.width() * 0.18, rect.top() + 40.0);
    for i in (1..=6).rev() {
        let radius = 22.0 * i as f32;
        let alpha = (tint.a() as f32 * 0.03 * (7 - i) as f32) as u8;
        let color = egui::Color32::from_rgba_unmultiplied(tint.r(), tint.g(), tint.b(), alpha);
        painter.circle_filled(glow_center, radius, color);
    }

    let step = 104.0;
    let mut row = 0i32;
    let mut y = rect.top() + 52.0;
    while y < rect.bottom() {
        let mut col = 0i32;
        let mut x = rect.left() + 52.0;
        while x < rect.right() {
            let seed = (row * 37 + col * 19 + 11).unsigned_abs();
            match seed % 5 {
                0 => {
                    painter.circle_stroke(
                        Pos2::new(x, y),
                        18.0,
                        Stroke::new(1.2_f32, tint),
                    );
                }
                1 => {
                    let p = Pos2::new(x, y);
                    painter.line_segment(
                        [p - egui::vec2(11.0, 0.0), p + egui::vec2(11.0, 0.0)],
                        Stroke::new(1.2_f32, tint),
                    );
                    painter.line_segment(
                        [p - egui::vec2(0.0, 11.0), p + egui::vec2(0.0, 11.0)],
                        Stroke::new(1.2_f32, tint),
                    );
                }
                2 => {
                    painter.circle_filled(Pos2::new(x, y), 2.6, tint);
                }
                3 => {
                    let a = Pos2::new(x - 10.0, y + 7.0);
                    let b = Pos2::new(x, y - 7.0);
                    let c = Pos2::new(x + 10.0, y + 7.0);
                    painter.line_segment([a, b], Stroke::new(1.2_f32, tint));
                    painter.line_segment([b, c], Stroke::new(1.2_f32, tint));
                }
                _ => {
                    painter.rect_stroke(
                        Rect::from_center_size(Pos2::new(x, y), egui::vec2(16.0, 16.0)),
                        3.0,
                        Stroke::new(1.0_f32, tint),
                    );
                }
            }
            x += step;
            col += 1;
        }
        y += step;
        row += 1;
    }
}

/// A small accent tick used beside section headers.
pub fn accent_tick(painter: &egui::Painter, rect: Rect, color: egui::Color32) {
    let y = rect.center().y;
    painter.line_segment(
        [
            Pos2::new(rect.left(), y - 5.0),
            Pos2::new(rect.left() + 5.0, y),
        ],
        Stroke::new(2.0_f32, color),
    );
    painter.line_segment(
        [
            Pos2::new(rect.left() + 5.0, y),
            Pos2::new(rect.left() + 14.0, y - 8.0),
        ],
        Stroke::new(2.0_f32, color),
    );
}
