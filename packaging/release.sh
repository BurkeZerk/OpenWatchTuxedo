#!/bin/bash
set -eu
cd "$(dirname "$0")/.."
# Use the earlier libm ABI on hosts newer than the release baseline.
libs="$PWD/target/release-link"
mkdir -p "$libs"
if [[ -n "${LAUNCHPAD_LIBM:-}" ]]; then
  ln -sfn "$(realpath "$LAUNCHPAD_LIBM")" "$libs/libm.so"
else
  for lib in "$HOME"/.local/share/Steam/steamapps/common/SteamLinuxRuntime_sniper/sniper_platform*/files/lib/x86_64-linux-gnu/libm-2.31.so; do
    if [[ -f "$lib" ]]; then ln -sfn "$lib" "$libs/libm.so"; break; fi
  done
fi
export CARGO_ENCODED_RUSTFLAGS="--remap-path-prefix=$HOME=/build"$'\x1f'"--remap-path-prefix=$PWD=/source"$'\x1f'"-Lnative=$libs"
cargo build --release --locked --target x86_64-unknown-linux-gnu
python3 packaging/package.py
python3 packaging/verify-release.py
