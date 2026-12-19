// Hide extra console window on Windows release builds
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod config;
mod swap;

use app::SetSwapApp;
use eframe::egui;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("AddonSetSwap")
            .with_inner_size([1120.0, 720.0])
            .with_min_inner_size([860.0, 560.0]),
        ..Default::default()
    };

    eframe::run_native(
        "AddonSetSwap",
        options,
        Box::new(|cc| Ok(Box::new(SetSwapApp::new(cc)))),
    )
}
