# Launchpad for Proton

A Linux desktop wrapper for OpenWatchLauncher.exe and the game it starts. It uses a separate GE-Proton 11-19 environment and supplies a mouse-only GetPointerInfo implementation for the launcher.

## Using a release

Start with [the setup guide](packaging/START-HERE.txt). The portable archive includes a compiled executable with its mouse helper embedded. Extract it and run Launchpad. The alternative amd64 Debian package adds Launchpad for Proton to the applications menu. Both use the same per-user data location. If the app needs help finding your files, choose Settings.

Share the packaged release only. The working directory can contain a private Windows environment and login data. The release script uses an explicit list of source and documentation files.

## Building from source

Use a Linux x86_64 system with current stable Rust (1.89 or later), Cargo, a native C linker and MinGW-w64 with x86_64-w64-mingw32-gcc. Build with `cargo build --release --locked`. The executable is `target/release/launchpad`. Run `cargo test --locked` for the local checks. Debug builds inside this workspace retain their project-local session. Release builds use XDG_DATA_HOME or the user's local share directory.

Use `--launch` to start with saved options or `--screenshot <output.png>` to capture the wrapper without starting the Windows application. Desktop rendering uses eframe with OpenGL on X11 or Wayland.

## Creating distributions

Run `bash packaging/release.sh` on a build system with Python 3.11+, GNU binutils, tar, gzip, Rust license files, and MinGW-w64 runtime notices. The script checks the binary's glibc requirement and rejects releases requiring a version above 2.34. For newer build hosts, set LAUNCHPAD_LIBM to an older compatible x86_64 libm shared object for linking. The script also recognizes Steam Linux Runtime Sniper's libm. No glibc binaries are shipped. Release outputs and SHA256SUMS are in dist.

## Scope and testing

See [the compatibility notes](MECHANICS.md) for the original behavior and the exact Proton build. The helper is compiled from pointer/src/mouse.c. The wrapper verifies the installed library before creating a modified copy inside the dedicated prefix. No Steam library or original launcher is modified by this fix. A different GE build requires fresh validation. Keep the version check in place.

The offline launcher test covered server selection, mouse movement, clicks and drag input. Playing on a server requires a personal login. Other Linux distributions and game builds may behave differently.

The wrapper's source is provided under the MIT license. Third-party components retain their respective licenses.
