#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod api;
mod app;
mod cli;
mod download;
mod ffmpeg;
mod models;
mod notify;
mod storage;
mod util;

use eframe::egui;
use std::sync::Arc;

fn load_window_icon() -> Option<egui::IconData> {
    let img = image::load_from_memory(include_bytes!("../assets/icon.png"))
        .ok()?
        .to_rgba8();
    let (width, height) = img.dimensions();
    Some(egui::IconData {
        rgba: img.into_raw(),
        width,
        height,
    })
}

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if matches!(
        args.first().map(String::as_str),
        Some("--cli-info") | Some("--cli-download") | Some("--cli-notify")
    ) {
        std::process::exit(cli::run_cli(&args));
    }

    storage::log_line(&format!(
        "starting BiliExtract v{}",
        env!("CARGO_PKG_VERSION")
    ));
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([1140.0, 700.0])
        .with_min_inner_size([980.0, 620.0])
        .with_title(app::app_title());
    if let Some(icon) = load_window_icon() {
        viewport = viewport.with_icon(Arc::new(icon));
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        "BiliExtract",
        options,
        Box::new(|cc| Ok(Box::new(app::BiliExtractApp::new(cc)))),
    )
}
