mod art;
mod picker;
mod ui;
use eframe::egui;
mod runtime;
fn main() {
    if std::env::args().nth(1).as_deref() == Some("--launch") {
        let (tx, _) = std::sync::mpsc::channel();
        if let Err(e) = runtime::Setup::load().launch(&tx) {
            eprintln!("{e}");
            std::process::exit(1)
        }
        return;
    }
    let mut args = std::env::args_os().skip(1);
    let shot = if args.next().as_deref() == Some(std::ffi::OsStr::new("--screenshot")) {
        Some(std::path::PathBuf::from(
            args.next().expect("Missing PNG path"),
        ))
    } else {
        None
    };
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([920., 640.])
        .with_min_inner_size([640., 580.]);
    if shot.is_some() {
        viewport = viewport.with_active(false);
        #[cfg(target_os = "windows")]
        {
            viewport = viewport.with_window_level(egui::WindowLevel::AlwaysOnBottom);
        }
    }
    let options = eframe::NativeOptions {
        viewport,
        run_and_return: true,
        ..Default::default()
    };
    eframe::run_native(
        "Launchpad",
        options,
        Box::new(move |cc| Ok(Box::new(ui::App::new(&cc.egui_ctx, shot)))),
    )
    .expect("Cannot open Launchpad");
}
