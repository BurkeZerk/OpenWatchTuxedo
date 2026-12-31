#!/usr/bin/env bash
# Run this on the Linux host, not a network/namespace restricted sandbox.
# Uses a disposable prefix and tiny Windows probe, never OpenWatch or its data.
set -eu
binary="$(realpath "${1:-target/debug/tuxedo}")"
ge="$(realpath "${2:?Pass the installed Proton directory as argument two}")"
script="$(cd "$(dirname "$0")" && pwd)"
backend="${3:---umu}"
case "$backend" in
    --umu) command -v umu-run >/dev/null; prefix=compat-umu; runner=UMU ;;
    --direct) prefix=compat; runner="Direct Proton" ;;
    *) echo "Expected --umu or --direct" >&2; exit 2 ;;
esac
command -v x86_64-w64-mingw32-gcc >/dev/null
test -x "$binary"
test -f "$ge/files/lib/wine/x86_64-windows/user32.dll"
host_data="${XDG_DATA_HOME:-$HOME/.local/share}"
tmp="$(mktemp -d -t 'tuxedo-smoke.XXXXXX')"
echo "Temporary probe directory: $tmp"
mkdir -p "$tmp/data/openwatch-tuxedo" "$tmp/install/data"
# Keep host UMU's cache/runtime location when it already exists. The app's
# private state and test Wine prefix remain isolated in the temporary directory.
export UMU_FOLDERS_PATH="${UMU_FOLDERS_PATH:-$host_data}"
export UMU_RUNTIME_UPDATE=0
x86_64-w64-mingw32-gcc -Wall -Wextra -Werror -O2 -municode -o "$tmp/install/OpenWatchLauncher.exe" "$script/pointer-probe.c" -luser32
cp "$tmp/install/OpenWatchLauncher.exe" "$tmp/install/ProbeChild.exe"
touch "$tmp/install/data/schemas_174.json"
cp "$binary" "$tmp/Tuxedo"
python3 - "$tmp" "$ge" <<'PY'
import json,sys,pathlib
root = pathlib.Path(sys.argv[1])
(root / "data/openwatch-tuxedo/settings.json").write_text(json.dumps({
    "launcher": str(root / "install/OpenWatchLauncher.exe"),
    "game": "", "steam": sys.argv[2], "backend": "umu"
}))
PY
export XDG_DATA_HOME="$tmp/data"
log_dir="$XDG_DATA_HOME/openwatch-tuxedo"
launcher="$tmp/install/OpenWatchLauncher.exe.result"
child="$tmp/install/ProbeChild.exe.result"
for pass in 1 2; do
    echo "=== Real $runner probe, pass $pass ==="
    if ! "$tmp/Tuxedo" --launch "$backend" ||
       ! grep -Fx 'PASS: launcher GetPointerInfo returned mouse data' "$launcher" ||
       ! grep -Fx 'PASS: child preserved original pointer failure' "$child" ||
       ! grep -Fx 'PASS: child returned successfully in the same session' "$launcher"; then
        for report in "$launcher" "$child"; do
            [ ! -f "$report" ] || cat "$report"
        done
        for log in "$log_dir"/"$prefix"*/session.log; do [ ! -f "$log" ] || tail -20 "$log"; done
        echo "Probe pass $pass failed; retained $tmp for private inspection." >&2
        exit 1
    fi
    # Archive both reports out of the install directory so the next pass
    # must produce its own evidence even if the runner returns success.
    mv "$launcher" "$tmp/launcher-$pass.result"
    mv "$child" "$tmp/child-$pass.result"
    cp "$log_dir"/"$prefix"*/session.log "$tmp/session-$pass.log"
done
echo "PASS: real $runner startup and repeat launch, mouse shim and child process."
echo "Temporary files retained for inspection: $tmp"
