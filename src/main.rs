mod pe;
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
                    Runtime(folder, patched) => eprintln!(
                        "Prefix {folder} ({})",
                        if patched {
                            "launcher mouse shim"
                        } else {
                            "native pointer support"
                        }
                    ),
                    Preparing => eprintln!("Preparing compatibility environment…"),
                    InitializingUmu => eprintln!(
                        "Preparing UMU and its Steam Linux Runtime (first start may download it)…"
                    ),
                    Opening => eprintln!("Opening OpenWatch…"),
                    Running => eprintln!("Session running."),
                    _ => (),
                }
            }
        });
        let mut setup = runtime::Setup::load();
        let args: Vec<String> = std::env::args().skip(2).collect();
        if args.iter().any(|a| a == "--umu") && args.iter().any(|a| a == "--direct") {
            eprintln!("Choose only one backend: --umu or --direct.");
            std::process::exit(2);
        }
        if args.iter().any(|a| a == "--umu") {
            setup.backend = runtime::Backend::Umu;
        }
        if args.iter().any(|a| a == "--direct") {
            setup.backend = runtime::Backend::Direct;
        }
        if let Err(e) = setup.launch(&tx, args.iter().any(|a| a == "--install-runtime")) {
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
    let penguin =
        eframe::icon_data::from_png_bytes(include_bytes!("../packaging/openwatch-tuxedo.png"))
            .expect("Invalid Tuxedo icon");
    let mut viewport = egui::ViewportBuilder::default()
        .with_icon(penguin.clone())
        .with_app_id("openwatch-tuxedo")
        .with_inner_size([600., 388.])
        .with_min_inner_size([566., 370.]);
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
        "OpenWatch Tuxedo",
        options,
        Box::new(move |cc| Ok(Box::new(ui::App::new(&cc.egui_ctx, shot, penguin)))),
    )
    .expect("Cannot open Tuxedo");
}
