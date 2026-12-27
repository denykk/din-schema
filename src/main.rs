#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod device_render;
mod export;
mod models;
mod schematic;
mod print_export;
mod wiring;

use std::env;
use std::path::Path;
use std::sync::Arc;

use app::DinSchemaApp;
use eframe::egui;

/// Автоматически находит папку проекта с каталогом `data/`,
/// чтобы `din-schema.exe` запускался двойным кликом или через ярлык с Рабочего стола.
fn ensure_project_working_dir() {
    if Path::new("data").is_dir() {
        return;
    }
    if let Ok(exe_path) = env::current_exe() {
        let mut dir = exe_path.parent();
        while let Some(d) = dir {
            if d.join("data").is_dir() {
                let _ = env::set_current_dir(d);
                return;
            }
            dir = d.parent();
        }
    }
}

/// Загружает встроенную иконку приложения (64×64 RGBA) для окна и панели задач.
fn load_app_icon() -> Arc<egui::IconData> {
    Arc::new(egui::IconData {
        rgba: include_bytes!("../assets/icon_64.rgba").to_vec(),
        width: 64,
        height: 64,
    })
}

fn main() -> eframe::Result {
    ensure_project_working_dir();

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1360.0, 840.0])
            .with_min_inner_size([960.0, 620.0])
            .with_title("DIN-Schema — Конструктор електрощитів")
            .with_icon(load_app_icon()),
        ..Default::default()
    };

    eframe::run_native(
        "DIN-Schema",
        options,
        Box::new(|_cc| Ok(Box::new(DinSchemaApp::new()))),
    )
}
