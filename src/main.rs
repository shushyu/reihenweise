#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! reihenweise – Steine stapeln, Reihen füllen, Punkte sammeln.

mod app;
mod game;
mod menu;
mod play;
mod scores;
mod sound;
mod store;
mod theme;
mod window;

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--version" || a == "-V") {
        println!("reihenweise {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!(
            "reihenweise {}\n\nAufruf: reihenweise\n\nUmgebung:\n  REIHENWEISE_DIR  Ordner für reihenweise.json (Bestenliste)",
            env!("CARGO_PKG_VERSION")
        );
        return Ok(());
    }

    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../packaging/icons/reihenweise-256.png")).ok();
    let mut viewport = eframe::egui::ViewportBuilder::default()
        .with_title("reihenweise")
        .with_app_id("reihenweise")
        .with_inner_size([720.0, 760.0])
        .with_min_inner_size([620.0, 600.0]);
    if let Some(icon) = icon {
        viewport = viewport.with_icon(icon);
    }
    // Eigene Fensterleiste statt Systemrahmen (sieht überall gleich aus).
    let viewport = window::configure(viewport);
    let options = eframe::NativeOptions { viewport, ..Default::default() };
    eframe::run_native("reihenweise", options, Box::new(|cc| Ok(Box::new(app::App::new(cc)))))
}
