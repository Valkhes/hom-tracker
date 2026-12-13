#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod runtime;
mod theme;
mod ui;

use tracing_subscriber::EnvFilter;

use crate::runtime::{WorkerHandle, build_application};
use crate::ui::app::HomTrackerApp;

fn main() -> eframe::Result {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let mut app_core = build_application().expect("impossible d'initialiser hom-tracker");
    if std::env::args().any(|arg| arg == "--demo") {
        let _ = app_core.set_demo_mode(true);
    }

    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("HoM Tracker — Guild Wars 2 -> Guild Wars 3")
            .with_inner_size([1180.0, 760.0])
            .with_min_inner_size([900.0, 600.0]),
        ..eframe::NativeOptions::default()
    };

    eframe::run_native(
        "hom-tracker",
        native_options,
        Box::new(move |cc| {
            theme::apply_theme(&cc.egui_ctx);
            let (worker, initial_snapshot) =
                WorkerHandle::spawn(app_core, cc.egui_ctx.clone());
            Ok(Box::new(HomTrackerApp::new(worker, initial_snapshot)))
        }),
    )
}
