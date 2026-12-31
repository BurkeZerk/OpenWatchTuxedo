# Launchpad for Proton

A Linux desktop wrapper for OpenWatchLauncher.exe and the game it starts. It uses a separate GE-Proton 11-19 environment and supplies a mouse-only GetPointerInfo implementation for the launcher. The default backend is UMU, with the original direct-Proton mode retained as an explicit fallback while UMU compatibility is being validated.

## Using a release

Start with [the setup guide](packaging/START-HERE.txt). The portable archive includes a compiled executable with its mouse helper embedded. Extract it and run Launchpad. The alternative amd64 Debian package adds Launchpad for Proton to the applications menu. Both use the same per-user data location. Install [umu-launcher](https://github.com/Open-Wine-Components/umu-launcher) for your distribution before using the default execution backend. UMU manages the required Steam Linux Runtime itself; its first use may download additional runtime data. If the app needs help finding your files, choose Settings. When no compatible Proton installation is found, choose **Install & launch** to approve a 599 MB download of the pinned official release. Existing installations can still be selected manually. Launchpad verifies both the downloaded archive and the specific DLL used by the compatibility fix before running it.

Share the packaged release only. The working directory can contain a private Windows environment and login data. The release script uses an explicit list of source and documentation files.

## Building from source

Use a Linux x86_64 system with current stable Rust (1.89 or later), Cargo, a native C linker and MinGW-w64 with x86_64-w64-mingw32-gcc. Build with `cargo build --release --locked`. The executable is `target/release/launchpad`. Run `cargo test --locked` for the local checks. Debug builds inside this workspace retain their project-local session. Release builds use XDG_DATA_HOME or the user's local share directory.

Use `--launch` to start with saved options (add `--install-runtime` to explicitly allow a missing Proton release to be downloaded; use `--umu` or `--direct` to choose a backend for this invocation), or `--screenshot <output.png>` to capture the wrapper without starting the Windows application. Desktop rendering uses eframe with OpenGL on X11 or Wayland. Runtime provisioning additionally requires curl, GNU tar, gzip, and sha256sum. No runtime is downloaded during a build or test.

## Creating distributions

Run `bash packaging/release.sh` on a build system with Python 3.10+, GNU binutils, tar, gzip, Rust license files, and MinGW-w64 runtime notices. The script checks the binary's glibc requirement and rejects releases requiring a version above 2.34. For newer build hosts, set LAUNCHPAD_LIBM to an older compatible x86_64 libm shared object for linking. The script also recognizes Steam Linux Runtime Sniper's libm. No glibc binaries are shipped. Release outputs and SHA256SUMS are in dist.

## Scope and testing

See [the compatibility notes](MECHANICS.md) for the original behavior and the exact Proton build. The helper is compiled from pointer/src/mouse.c. The wrapper verifies the installed library before creating a modified copy inside the dedicated prefix. No Steam library or original launcher is modified by this fix. A different GE build requires fresh validation. Managed runtimes are stored under the private XDG data directory, and incomplete installs are staged separately from completed installs. Keep the version check in place.

The UMU backend initializes its own prefix through UMU before reapplying the shim, then uses the same prefix and pinned Proton for the actual application. The direct fallback uses the previous prefix (`compat`), not the new UMU prefix (`compat-umu`), so switching backends will not modify the previous sign-in environment. Direct Proton outside Steam is unsupported upstream. UMU live validation is still pending; the automated backend contract tests use a mock runner. A private `session.log` in the selected compatibility directory records runner output for troubleshooting; inspect and redact it before sharing. The offline launcher test covered server selection, mouse movement, clicks and drag input. Playing on a server requires a personal login. Other Linux distributions and game builds may behave differently.

The wrapper's source is provided under the MIT license. Third-party components retain their respective licenses.

See [the distribution plan](docs/DISTRIBUTION.md) for the target host envelope,
release candidate workflow, and clean-install testing checklist.
