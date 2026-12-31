# OpenWatch Tuxedo 0.1.0-alpha.2

**Private alpha for trusted testers.** Authenticated gameplay remains a manual release gate.

OpenWatch Tuxedo runs your copy of OpenWatchLauncher.exe and the game it starts under Proton. UMU is the default backend. The launcher uses native pointer input when Tuxedo recognizes a working implementation. It applies a private mouse workaround to a recognized broken stub and stops on uncertain builds.

## Using a release

Start with [the setup guide](packaging/START-HERE.txt). The portable archive includes a compiled executable with its mouse helper embedded. Extract `Tuxedo-0.1.0-alpha.2-Linux-x86_64.tar.gz` and run `./check-host.sh`, then `./Tuxedo` in the extracted folder. The alternative amd64 Debian package adds OpenWatch Tuxedo to the applications menu. Both use the same per-user data location.

Install [umu-launcher](https://github.com/Open-Wine-Components/umu-launcher) separately. UMU may download Steam Linux Runtime files on first use. In **Settings → Select runtime**, choose an installed Valve, Experimental, GE or CachyOS build. Browse to a different tool folder if necessary. For the fallback, choose **Managed GE-Proton 11-19**, save and approve **Install & launch**. The download is 599 MB. Tuxedo checks both the archive and DLL against the original pins.

New installations use `$XDG_DATA_HOME/openwatch-tuxedo` (normally `~/.local/share/openwatch-tuxedo`). If only the previous `launchpad-proton` directory has settings, a prefix or an installed managed runtime, Tuxedo uses that directory in place. An empty new directory does not mask an existing setup. When both are populated, Tuxedo prefers its own directory. No files are migrated.

Share the packaged release only with trusted testers. The working directory can contain a private Windows environment and login data. The release script uses an explicit list of source and documentation files.

## Building from source

Use a Linux x86_64 system with current stable Rust (1.89 or later), Cargo, a native C linker and MinGW-w64 with x86_64-w64-mingw32-gcc. Build with `cargo build --release --locked`. The executable is `target/release/tuxedo`. Run `cargo test --locked` for the local checks. Debug builds inside this workspace retain their project-local session. Release builds use XDG_DATA_HOME or the user's local share directory.

Use `--launch` to start with saved options (add `--install-runtime` to explicitly allow a missing Proton release to be downloaded; use `--umu` or `--direct` to choose a backend for this invocation), or `--screenshot <output.png>` to capture the wrapper without starting the Windows application. Desktop rendering uses eframe with OpenGL on X11 or Wayland. Runtime provisioning additionally requires curl, GNU tar, gzip, and sha256sum. Builds and offline tests do not download runtimes. Live probes use the host’s UMU runtime cache.

## Creating distributions

Run `bash packaging/release.sh` on a build system with Python 3.10+, GNU binutils, tar, gzip, Rust license files, and MinGW-w64 runtime notices. The script checks the binary's glibc requirement and rejects releases requiring a version above 2.34. For newer build hosts, set TUXEDO_LIBM to an older compatible x86_64 libm shared object for linking. The script also recognizes Steam Linux Runtime Sniper's libm. No glibc binaries are shipped. The release outputs and SHA256SUMS are in `dist-0.1.0-alpha.2/`. The Alpha 1 directory is left intact.

## Scope and testing

The [Alpha 2 report](docs/RUNTIME.md) records observed results, limits and reproduction commands. The [earlier host tests](docs/DEVELOPMENT.md) include offline OpenWatch v0.0.15 validation. Alpha 2 used a synthetic Windows input and child-process probe. No live server or login was used.

UMU prepares the prefix before Tuxedo installs any required shim. Original GE-Proton11-19 environments retain `compat-umu` or `compat`. Other builds use distinct per-backend directories. Switching builds may require signing in again. Direct Proton outside Steam remains unsupported upstream. Each environment records a private `session.log`. Inspect and redact it before sharing.

The wrapper's source is provided under the MIT license. Third-party components retain their respective licenses.

See the [distribution plan](docs/DISTRIBUTION.md) and [compatibility notes](MECHANICS.md).
