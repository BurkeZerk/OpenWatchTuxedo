use std::{env, path::PathBuf, process::Command};
fn main() {
    println!("cargo:rerun-if-changed=src/mouse.c");
    let dll = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("padmouse.dll");
    assert!(Command::new("x86_64-w64-mingw32-gcc")
        .args([
            "-std=c11",
            "-Wall",
            "-Wextra",
            "-O2",
            "-static-libgcc",
            "-Wl,--no-insert-timestamp",
            "-s",
            "-shared",
            "src/mouse.c",
            "-o"
        ])
        .arg(dll)
        .arg("-luser32")
        .status()
        .expect("MinGW-w64 is required for the mouse helper")
        .success());
}
