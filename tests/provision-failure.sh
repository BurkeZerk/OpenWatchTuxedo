#!/usr/bin/env bash
# Exercise explicit permission and interrupted download with no network/game.
set -eu
binary="${1:-target/debug/launchpad}"
binary="$(realpath "$binary")"
test -x "$binary"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
mkdir -p "$tmp/home/Games/OpenWatch/windows-gui/data" "$tmp/data" "$tmp/bin"
touch "$tmp/home/Games/OpenWatch/windows-gui/OpenWatchLauncher.exe" "$tmp/home/Games/OpenWatch/windows-gui/data/schemas_174.json"
# A relocated build uses XDG_DATA_HOME, not a workspace-local debug session.
cp "$binary" "$tmp/Launchpad"
cat > "$tmp/bin/curl" <<'MOCK'
#!/bin/sh
# Write partial data, then simulate an interrupted request.
while [ "$#" -gt 0 ]; do
    if [ "$1" = "--output" ]; then shift; printf partial > "$1"; break; fi
    shift
done
printf 'simulated interrupted network request\n' >&2
exit 18
MOCK
chmod +x "$tmp/bin/curl"
export HOME="$tmp/home" XDG_DATA_HOME="$tmp/data" PATH="$tmp/bin:$PATH"
if "$tmp/Launchpad" --launch --direct >"$tmp/out" 2>&1; then
    echo "Expected a missing-runtime error before any download" >&2
    exit 1
fi
grep -q 'approve the download' "$tmp/out"
test ! -e "$tmp/data/launchpad-proton/runtimes"
if "$tmp/Launchpad" --launch --direct --install-runtime >"$tmp/out" 2>&1; then
    echo "Expected an interrupted-download error" >&2
    exit 1
fi
grep -q 'simulated interrupted network request' "$tmp/out"
test -d "$tmp/data/launchpad-proton/runtimes"
test -z "$(find "$tmp/data/launchpad-proton/runtimes" -mindepth 1 -print -quit)"
echo 'PASS: explicit approval required; failed download leaves no installed/staging runtime.'
