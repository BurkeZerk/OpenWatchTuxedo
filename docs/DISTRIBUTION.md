# OpenWatch Tuxedo 0.1.0-alpha.2

This private alpha is for trusted community testers only. Supply your own
Windows launcher, data folder and game. Keep account data and logs private.

## Release artifacts

- `Tuxedo-0.1.0-alpha.2-Linux-x86_64.tar.gz` contains the portable app.
- `openwatch-tuxedo_0.1.0-alpha.2_amd64.deb` installs the same executable as
  `/usr/bin/openwatch-tuxedo` with a Games menu entry.
- `Tuxedo-0.1.0-alpha.2-source.tar.gz` contains the build inputs and tests.
- `SHA256SUMS` covers all three packages.

Build from the repository root with `bash packaging/release.sh`. The script
checks the glibc 2.34 ceiling, builds from an explicit allowlist and runs
`python3 packaging/verify-release.py`. Run `(cd dist-0.1.0-alpha.2 && sha256sum -c SHA256SUMS)`
to verify all downloads together. Extract the portable tarball outside
`dist-0.1.0-alpha.2` and follow `START-HERE.txt`. Distribute only the original packages.

The CI workflow builds candidates inside Ubuntu 22.04 with Rust 1.101.0
and MinGW-w64. Passing the glibc check alone cannot establish compatibility
with every distribution. The workflow does not publish a release.

## Host envelope

x86_64, glibc 2.34+, a working X11/Wayland desktop and OpenGL/Vulkan GPU
drivers suitable for Proton. Host tools: Python 3, curl, GNU tar, gzip,
sha256sum. A supported UMU installation is required for the default backend.
A portable archive does not ship glibc, kernel support, GPU drivers, or UMU's
container runtime. Alpine/musl, ARM, and older glibc are not first-release targets.
Run `./check-host.sh` in the extracted directory for basic diagnostics.

Install umu-launcher separately and make sure `umu-run` is on PATH.
Tuxedo does not provision UMU. UMU may download Steam Linux Runtime 4.
Select an installed Proton build from Settings. The [testing report](RUNTIME.md)
lists validated builds. GE-Proton11-19-x86_64 is an optional fallback
that Tuxedo can install with explicit approval. Direct Proton remains an unsupported fallback with
a separate prefix.

## Before any public release

Record clean-install outcomes for Arch/CachyOS, Ubuntu 22.04 or 24.04,
Debian 12+, Fedora, and Bazzite/SteamOS where feasible. Cover X11/Wayland,
AMD/Intel/Mesa and NVIDIA as testers are available. Test from a path with
spaces and a different game drive, with/without existing Steam or UMU. Verify
first-run approval, interrupted downloads, launcher clicks, game start, restart,
and safe removal; no credentials or private paths in the distributed artifacts.
The matrix is a test target, not a list of certified supported distributions.
Prefer public GitHub release notes and a small troubleshooting issue template;
do not maintain multiple package formats until demand justifies them.
