# OpenWatch Tuxedo 0.1.0-alpha.3

## Choose a download

- `Tuxedo-0.1.0-alpha.3-Linux-x86_64.tar.gz` contains the portable application, setup guide, host check and notices.
- `openwatch-tuxedo_0.1.0-alpha.3_amd64.deb` installs the same application as `/usr/bin/openwatch-tuxedo`, adds a Games menu entry and places the guide in `/usr/share/doc/openwatch-tuxedo/README`.
- `Tuxedo-0.1.0-alpha.3-source.tar.gz` contains the wrapper source, locked dependency versions, documentation, tests and packaging scripts. Cargo needs a populated dependency cache or network access for the first build.

Download `SHA256SUMS` alongside the package(s) from a trusted source. In a directory containing just these downloads, run

```sh
sha256sum --check --ignore-missing SHA256SUMS
```

Confirm an `OK` line for each package you intend to use. Stop if a file fails verification or does not appear. For a complete set, omit `--ignore-missing`.

## Install

Follow [START-HERE](../packaging/START-HERE.txt). Tuxedo requires your own Windows launcher with its data folder and game. Neither binary package includes those files, UMU, Proton, glibc or GPU drivers.

- **Portable** — extract the archive, then run `./check-host.sh` and `./Tuxedo` in the extracted folder.
- **Debian** — on a compatible amd64 system, run `sudo apt install ./openwatch-tuxedo_0.1.0-alpha.3_amd64.deb` from the download directory. Launch with `openwatch-tuxedo` as your normal user.

Install [umu-launcher](https://github.com/Open-Wine-Components/umu-launcher#packaging) separately if needed. The Debian package lists it as a recommendation and availability varies. Check `command -v umu-run` before using the default backend. Select an installed Proton build in Settings or approve the managed GE-Proton fallback. Either choice can trigger a separate Steam Linux Runtime download by UMU.

## Compatibility limits

The target is x86_64 Linux with glibc 2.34+, X11 or Wayland and suitable OpenGL and Vulkan drivers. The [input tests](RUNTIME.md) cover specific builds on CachyOS with Xwayland. A Debian package and a glibc version check do not establish support for a particular distribution. Other distributions, GPU combinations, native Wayland input, clean online setup and authenticated play remain unverified. ARM, musl and older glibc systems are outside the target.

## Build and verify all packages

Use the [source build prerequisites](../README.md#build-and-test), Python 3.10+, GNU binutils, GNU tar, gzip, the Rust license files (rust-docs) and MinGW-w64 runtime notices. The candidate CI workflow uses Ubuntu 22.04 and Rust 1.101.0. It does not publish releases.

The packaging script rejects executables that require glibc newer than 2.34. On newer hosts it looks for Steam Linux Runtime Sniper's older x86_64 libm. To specify a compatible linking library yourself, set `TUXEDO_LIBM` to its absolute path before building.

```sh
bash packaging/release.sh
(cd dist-0.1.0-alpha.3 && sha256sum -c SHA256SUMS)
python3 packaging/verify-release.py dist-0.1.0-alpha.3
```

The verifier expects exactly the three packages and manifest in the output directory. Extract into a different directory. To check reproducibility, build again from the extracted source using the same toolchain, dependency cache, linking library and notices, then compare both manifests and all three files byte for byte.

The source archive follows `packaging/source-files.txt`. Use the verified artifacts for distribution. A working tree can contain test prefixes, logs or accounts, and Git history includes contributor metadata.
