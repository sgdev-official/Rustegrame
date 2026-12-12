//! Rustegrams — an ultra-lightweight Telegram desktop client written in 100% Rust.
//!
//! No webview, no JavaScript, no Electron. The binary is a native egui window
//! and a small Tokio MTProto worker.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod config;
mod features;
mod telegram;
mod ui;

use eframe::egui;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1180.0, 760.0])
            .with_min_inner_size([880.0, 560.0])
            .with_title("Rustegrams"),
        ..Default::default()
    };

    eframe::run_native(
        "Rustegrams",
        options,
        Box::new(|cc| Ok(Box::new(ui::App::new(cc)) as Box<dyn eframe::App>)),
    )
}
