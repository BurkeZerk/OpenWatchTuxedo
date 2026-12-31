use std::{env, path::PathBuf, process::Command};
fn main() {
    println!("cargo:rerun-if-changed=src/mouse.c");
    // MinGW derives the preferred image base from the output argument.
    // Keep it independent of the checkout path without disabling ASLR.
    let source = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap()).join("src/mouse.c");
    assert!(Command::new("x86_64-w64-mingw32-gcc")
        .current_dir(env::var_os("OUT_DIR").unwrap())
        .args([
            "-std=c11",
            "-Wall",
            "-Wextra",
            "-O2",
            "-static-libgcc",
            "-Wl,--no-insert-timestamp",
            "-s",
            "-shared",
        ])
        .arg(source)
        .args(["-o", "padmouse.dll", "-luser32"])
        .status()
        .expect("MinGW-w64 is required for the mouse helper")
        .success());
}
