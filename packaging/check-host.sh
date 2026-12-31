#!/bin/sh
# Diagnostic only. Never installs software or changes the host.
set -u
ok=1
missing() { printf 'MISSING: %s\n' "$*"; ok=0; }
[ "$(uname -m)" = x86_64 ] || missing '64-bit Intel/AMD (x86_64) host'
glibc=$(getconf GNU_LIBC_VERSION 2>/dev/null || true)
case "$glibc" in
    'glibc '*) 
        version=${glibc#glibc }
        major=${version%%.*}; minor=${version#*.}; minor=${minor%%.*}
        if [ "$major" -lt 2 ] || { [ "$major" -eq 2 ] && [ "$minor" -lt 34 ]; }; then
            missing "glibc 2.34 or newer (found $version)"
        else
            printf 'OK: %s\n' "$glibc"
        fi ;;
    *) missing 'glibc-based distribution (musl is not supported)' ;;
esac
for utility in python3 curl tar gzip sha256sum; do
    command -v "$utility" >/dev/null 2>&1 || missing "$utility"
done
if command -v python3 >/dev/null 2>&1; then
    python3 -c 'import sys; sys.exit(sys.version_info < (3, 10))' || missing 'Python 3.10 or newer for the portable UMU runner'
fi
if command -v umu-run >/dev/null 2>&1; then
    printf 'OK: UMU at %s\n' "$(command -v umu-run)"
else
    missing 'umu-run (see https://github.com/Open-Wine-Components/umu-launcher)'
fi
if [ -z "${DISPLAY:-}${WAYLAND_DISPLAY:-}" ]; then
    printf 'NOTE: no X11 or Wayland display detected in this session.\n'
fi
if [ "$ok" = 1 ]; then
    printf 'Basic host checks passed. GPU drivers, graphics libraries, and actual UMU/game launch still need testing.\n'
    exit 0
fi
printf 'Resolve missing prerequisites and retry. No system changes were made.\n'
exit 1
