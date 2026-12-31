# OpenWatch Tuxedo 0.1.0-alpha.3

OpenWatch Tuxedo is an independent Linux wrapper for the Windows OpenWatch launcher. Supply your own `OpenWatchLauncher.exe`, its adjacent `data` folder and the matching game files. Tuxedo leaves sign-in and game startup to the Windows launcher. **Authenticated gameplay has not been verified.**

Alpha 3 preserves Alpha 2's runtime behavior. See the [release notes](RELEASE-NOTES.md) and [test results](docs/RUNTIME.md).

## Install and launch

Use x86_64 Linux with glibc 2.34 or newer, X11 or Wayland and suitable OpenGL and Vulkan drivers. See the [setup guide](packaging/START-HERE.txt) for prerequisites and troubleshooting.

1. Install [umu-launcher](https://github.com/Open-Wine-Components/umu-launcher#packaging) for the recommended UMU backend. Check that `command -v umu-run` prints a path. UMU may download the Steam Linux Runtime on first use.
2. [Verify your download](docs/DISTRIBUTION.md). For the portable build, extract `Tuxedo-0.1.0-alpha.3-Linux-x86_64.tar.gz`, open the extracted folder in a terminal and run `./check-host.sh`, then `./Tuxedo`. Alternatively, install the amd64 Debian package and open OpenWatch Tuxedo from the Games menu.
3. In **Settings**, choose the original launcher. Under **Select runtime**, choose a fully installed Proton build or browse to its directory. Choose **Save settings**, then **Launch with UMU**.
4. If you need Proton, select **Managed GE-Proton 11-19** instead, save and choose **Install & launch**. This approves a separate 599 MB download. Tuxedo verifies the archive and extracted DLL. The managed build still uses UMU by default.

## Compatibility and data

Tuxedo recognizes specific Wine pointer implementations. It uses native input when recognized, applies a mouse workaround to a local DLL copy for a known broken implementation and stops on unknown layouts. A Proton update can change compatibility. Direct Proton outside Steam is an unsupported troubleshooting option.

Each backend and build has a Windows environment. A different selection can require a new sign-in. Settings and prefixes live in `$XDG_DATA_HOME/openwatch-tuxedo` (normally `~/.local/share/openwatch-tuxedo`). If only the older `launchpad-proton` directory has state, Tuxedo reuses it in place. Keep these directories private and redact `session.log` before sharing excerpts.

## Build and test

Use Linux x86_64, Rust 1.89 or later, Cargo, a native C linker and MinGW-w64 with `x86_64-w64-mingw32-gcc`. Run `cargo test --locked` and `cargo build --release --locked`. The local executable is `target/release/tuxedo`. In-tree debug builds use the workspace's `.session` directory.

Use `--launch` to start with saved settings. Add `--umu` or `--direct` to select a backend for one launch, or `--install-runtime` to authorize a missing managed runtime download. Use `--screenshot <output.png>` on its own to capture the wrapper without starting the Windows application.

For distribution, follow the [packaging instructions](docs/DISTRIBUTION.md) to build with the glibc 2.34 ceiling. See the [integration tests](docs/RUNTIME.md), [earlier offline launcher results](docs/DEVELOPMENT.md) and [compatibility notes](MECHANICS.md).

The wrapper is [MIT licensed](LICENSE). Third-party components retain their respective licenses.
