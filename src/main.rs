mod art;
mod picker;
mod ui;
use eframe::egui;
mod provision;
mod runtime;
fn main() {
    if std::env::args().nth(1).as_deref() == Some("--launch") {
        let (tx, rx) = std::sync::mpsc::channel();
        let progress = std::thread::spawn(move || {
            let mut last_mb = None;
            while let Ok(status) = rx.recv() {
                use runtime::Status::*;
                match status {
                    Downloading(bytes) => {
                        let mb = bytes / 1_000_000;
                        if last_mb.is_none_or(|old| mb >= old + 10) {
                            eprintln!("Downloading GE-Proton: {mb} / 599 MB");
                            last_mb = Some(mb);
                        }
                    }
                    Verifying => eprintln!("Verifying GE-Proton archive…"),
                    Extracting => eprintln!("Extracting GE-Proton…"),
                    Preparing => eprintln!("Preparing compatibility environment…"),
                    Opening => eprintln!("Opening OpenWatch…"),
                    Running => eprintln!("Session running."),
                    _ => (),
                }
            }
        });
        if let Err(e) =
            runtime::Setup::load().launch(&tx, std::env::args().any(|a| a == "--install-runtime"))
        {
            eprintln!("{e}");
            std::process::exit(1)
        }
        drop(tx);
        let _ = progress.join();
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
