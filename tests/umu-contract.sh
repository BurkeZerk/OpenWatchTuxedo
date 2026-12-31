#!/usr/bin/env bash
# Test the real wrapper against a fake UMU runner with the genuine pinned DLL.
# No network, no Steam runtime, no game, no changes to installed Proton.
set -eu
binary="$(realpath "${1:-target/debug/tuxedo}")"
ge="$(realpath "${2:?Pass an installed GE-Proton11-19-x86_64 directory as the second argument}")"
dll="$ge/files/lib/wine/x86_64-windows/user32.dll"
test -x "$binary"
test -f "$dll"
original="$(sha256sum < "$dll")"
tmp="$(mktemp -d -t 'tuxedo-contract space.XXXXXX')"
trap 'rm -rf "$tmp"' EXIT
mkdir -p "$tmp/home" "$tmp/data/openwatch-tuxedo/compat" "$tmp/install/data" "$tmp/bin"
touch "$tmp/install/OpenWatchLauncher.exe" "$tmp/install/data/schemas_174.json"
printf 'old direct session' > "$tmp/data/openwatch-tuxedo/compat/keep"
cp "$binary" "$tmp/Tuxedo"
python3 - "$tmp" "$ge" <<'PY'
import json,sys,pathlib
root = pathlib.Path(sys.argv[1])
(root / "data/openwatch-tuxedo/settings.json").write_text(json.dumps({
    "launcher": str(root / "install/OpenWatchLauncher.exe"),
    "game": "", "steam": sys.argv[2], "backend": "umu"
}))
PY
cat > "$tmp/bin/umu-run" <<'MOCK'
#!/bin/sh
set -eu
[ "$#" = 1 ]
[ "$PWD" = "$EXPECTED_INSTALL" ]
[ "$1" = "$EXPECTED_INSTALL/OpenWatchLauncher.exe" ]
[ "$PROTONPATH" = "$EXPECTED_GE" ]
[ "$WINEPREFIX" = "$EXPECTED_PREFIX" ]
[ "$GAMEID" = 0 ]
[ "${UMU_NO_RUNTIME-unset}" = unset ]
[ "${UMU_NO_PROTON-unset}" = unset ]
[ "${STEAM_COMPAT_DATA_PATH-unset}" = unset ]
[ "${STEAM_COMPAT_CLIENT_INSTALL_PATH-unset}" = unset ]
printf '%s\n' "$PROTON_VERB" >> "$EXPECTED_TRACE"
system="$WINEPREFIX/pfx/drive_c/windows/system32"
case "$PROTON_VERB" in
    getcompatpath)
        [ "${WINEDLLOVERRIDES-unset}" = unset ]
        # Simulate UMU's fresh prefix layout and refresh a Wine builtin link
        # before both the first and second launch.
        [ -e "$WINEPREFIX/pfx" ] || ln -s . "$WINEPREFIX/pfx"
        mkdir -p "$system"
        rm -f "$system/user32.dll"
        ln -s "$PROTONPATH/files/lib/wine/x86_64-windows/user32.dll" "$system/user32.dll"
        printf 'fixture version' > "$WINEPREFIX/version"
        ;;
    waitforexitandrun)
        [ "$WINEDLLOVERRIDES" = "user32=n,b" ]
        [ "$UMU_RUNTIME_UPDATE" = "0" ]
        [ ! -L "$system/user32.dll" ]
        [ -s "$system/padmouse.dll" ]
        [ "$(dd if="$system/user32.dll" bs=1 skip=64 count=16 status=none)" = "Wine mouse build" ]
        printf 'MOCK: launch used the private pointer shim\n'
        ;;
    *) exit 99 ;;
esac
MOCK
chmod +x "$tmp/bin/umu-run"
export HOME="$tmp/home" XDG_DATA_HOME="$tmp/data" PATH="$tmp/bin:$PATH"
export EXPECTED_INSTALL="$tmp/install" EXPECTED_GE="$ge" EXPECTED_PREFIX="$tmp/data/openwatch-tuxedo/compat-umu" EXPECTED_TRACE="$tmp/trace"
# Stale host variables must not bypass UMU's container or select another prefix.
export UMU_NO_RUNTIME=1 UMU_NO_PROTON=1 STEAM_COMPAT_DATA_PATH=/wrong STEAM_COMPAT_CLIENT_INSTALL_PATH=/wrong WINEDLLOVERRIDES=wrong
"$tmp/Tuxedo" --launch --umu
"$tmp/Tuxedo" --launch --umu
printf 'getcompatpath\nwaitforexitandrun\ngetcompatpath\nwaitforexitandrun\n' > "$tmp/expected"
cmp "$tmp/trace" "$tmp/expected"
test "$(sha256sum < "$dll")" = "$original"
test "$(cat "$tmp/data/openwatch-tuxedo/compat/keep")" = 'old direct session'
test "$(stat -c %a "$EXPECTED_PREFIX/session.log")" = 600
grep -q 'MOCK: launch used the private pointer shim' "$EXPECTED_PREFIX/session.log"
# Re-run from an existing pre-rename installation. Neither settings nor
# prefixes should be copied, reset or redirected by an empty new folder.
mv "$tmp/data/openwatch-tuxedo" "$tmp/data/launchpad-proton"
mkdir "$tmp/data/openwatch-tuxedo"
legacy="$tmp/data/launchpad-proton"
export EXPECTED_PREFIX="$legacy/compat-umu"
cp "$legacy/settings.json" "$tmp/original.json"
printf 'old UMU session' > "$EXPECTED_PREFIX/keep"
"$tmp/Tuxedo" --launch
cmp "$legacy/settings.json" "$tmp/original.json"
test "$(cat "$EXPECTED_PREFIX/keep")" = 'old UMU session'
test "$(cat "$legacy/compat/keep")" = 'old direct session'
test -z "$(find "$tmp/data/openwatch-tuxedo" -mindepth 1 -print -quit)"
test "$(sha256sum < "$dll")" = "$original"
echo 'PASS: existing settings and both prefixes reused in place.'
echo 'PASS: two UMU preparation/launch cycles, patch reapplied, pinned DLL and direct prefix unchanged.'
