#![forbid(unsafe_code)]
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui;
use tutor_app::{TutorApp, headless_self_check};

fn main() -> anyhow::Result<()> {
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--self-check")) {
        println!("{}", headless_self_check()?);
        return Ok(());
    }
    let filter = match tracing_subscriber::EnvFilter::try_from_default_env() {
        Ok(filter) => filter,
        Err(_) => tracing_subscriber::EnvFilter::new("warn"),
    };
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(false)
        .try_init()
        .ok();

    let viewport = egui::ViewportBuilder::default()
        .with_title("TeXterity")
        .with_inner_size([1180.0, 780.0])
        .with_min_inner_size([1024.0, 700.0])
        .with_app_id("com.texterity.TeXterity");
    let options = eframe::NativeOptions {
        viewport,
        ..eframe::NativeOptions::default()
    };
    eframe::run_native(
        "TeXterity",
        options,
        Box::new(|context| {
            TutorApp::open(context)
                .map(|app| Box::new(app) as Box<dyn eframe::App>)
                .map_err(|error| Box::new(error) as Box<dyn std::error::Error + Send + Sync>)
        }),
    )
    .map_err(|error| anyhow::anyhow!("TeXterity native window closed with an error: {error}"))
}
