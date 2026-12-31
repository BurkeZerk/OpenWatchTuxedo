"""Run the mouse and child probes with an isolated KWin/Xwayland desktop."""
import ctypes as ct
import json
import os
from pathlib import Path
import subprocess as sp
import sys
import shutil
import tempfile
import time

HERE = Path(__file__).resolve().parent
PASS = "PASS: pointer motion, click and drag"


def exercise(root, env, binary, tools, server):
    install = root / "install"
    (install / "data").mkdir(parents=True)
    (install / "data/schemas_174.json").touch()
    state = root / "data/openwatch-tuxedo"
    state.mkdir(parents=True)
    launcher = install / "OpenWatchLauncher.exe"
    child = install / "ProbeChild.exe"
    report = launcher.with_suffix(".exe.result")
    child_report = child.with_suffix(".exe.result")
    env.update(XDG_DATA_HOME=str(state.parent), UMU_FOLDERS_PATH=os.environ.get(
        "UMU_FOLDERS_PATH", os.environ.get("XDG_DATA_HOME", str(Path.home()/".local/share"))),
        UMU_RUNTIME_UPDATE="0")
    x = ct.CDLL("libX11.so.6")
    xt = ct.CDLL("libXtst.so.6")
    x.XOpenDisplay.restype = ct.c_void_p
    display = ct.c_void_p(x.XOpenDisplay(env["DISPLAY"].encode()))
    if not display:
        raise RuntimeError("Missing private X display")

    def input_step(button, a, b=0):
        if server.poll() is not None:
            raise RuntimeError("Lost test desktop")
        if button:
            xt.XTestFakeButtonEvent(display, 1, a, ct.c_ulong(0))
        else:
            xt.XTestFakeMotionEvent(display, -1, a, b, ct.c_ulong(0))
        x.XSync(display, 0)
        time.sleep(0.15)

    # Only the private, newly created Xwayland display receives events.
    native = tools == ["--wine-control"]
    if native:
        # Test-only adapter. Exercise the real Tuxedo native launch decision
        # and run the events with system Wine. No Wine option in Tuxedo.
        tool = root / "native-control"
        user = tool / "files/lib/wine/x86_64-windows/user32.dll"
        user.parent.mkdir(parents=True)
        user.symlink_to(Path(os.environ.get("WINE_USER32", "/usr/lib/wine/x86_64-windows/user32.dll")))
        (tool/"proton").touch()
        mock = root / "umu-run"
        mock.write_text("""#!/bin/sh
set -eu
test -z "${WINEDLLOVERRIDES+x}"
base="$WINEPREFIX"
export WINEPREFIX="$base/pfx"
case "$PROTON_VERB" in
    getcompatpath)
        test -d "$WINEPREFIX" || wineboot -i
        touch "$base/version"
        ;;
    waitforexitandrun)
        test ! -e "$WINEPREFIX/drive_c/windows/system32/padmouse.dll"
        cmp "$WINEPREFIX/drive_c/windows/system32/user32.dll" "$PROTONPATH/files/lib/wine/x86_64-windows/user32.dll"
        exec wine "$1"
        ;;
    *) exit 4 ;;
esac
""")
        mock.chmod(0o700)
        env["PATH"]=str(root)+os.pathsep+env["PATH"]
        tools=[str(tool)]
    flags = ["-DNATIVE_CONTROL"] if native else []
    sp.run(["x86_64-w64-mingw32-gcc", "-O2", "-Wall", "-Wextra", "-Werror", "-municode",
            "-DEVENT_TEST", *flags, str(HERE / "pointer-probe.c"), "-o", str(launcher), "-luser32"], check=True)
    child.write_bytes(launcher.read_bytes())
    prefixes = {}
    for tool in tools + (tools[:1] if len(tools)>1 else []):
        (state/"settings.json").write_text(json.dumps(dict(launcher=str(launcher),game="",steam=tool)))
        command = [binary, "--launch", "--umu" if native else os.environ.get("TEST_BACKEND","--umu")]
        for iteration in (1,2):
            print(Path(tool).name, "pass", iteration, flush=True)
            report.unlink(missing_ok=True)
            child_report.unlink(missing_ok=True)
            start = time.monotonic()
            with (root/"runner.log").open("ab") as log:
                proc = sp.Popen(command, env=env, stdout=log, stderr=log)
                while proc.poll() is None and time.monotonic()-start < 100:
                    if report.exists() and "READY " in report.read_text():
                        _, left, top = next(line.split() for line in report.read_text().splitlines() if line.startswith("READY "))
                        a, b = int(left)+140, int(top)+140
                        time.sleep(0.8)
                        input_step(False, a, b)
                        input_step(False, a+15, b)
                        input_step(True, 1)
                        input_step(True, 0)
                        input_step(False, a+40, b)
                        input_step(True, 1)
                        input_step(False, a+110, b+20)
                        input_step(False, a+160, b+50)
                        input_step(True, 0)
                        if PASS in report.read_text() or "FAIL:" in report.read_text():
                            break
                    time.sleep(0.1)
                if proc.wait(timeout=40) or PASS not in report.read_text().splitlines():
                    raise RuntimeError(f"Pointer test failed. Inspect {root} privately")
            if not native:
                if ("PASS: child preserved original pointer failure" not in child_report.read_text().splitlines()
                        or "PASS: child returned successfully in the same session" not in report.read_text().splitlines()):
                    raise RuntimeError("Missing child evidence")
                prefix = max(state.glob("compat*/session.log"),key=lambda p:p.stat().st_mtime_ns).parent
                marker = prefix/"test-marker"
                if tool in prefixes:
                    if prefix != prefixes[tool] or marker.read_text()!=tool:
                        raise RuntimeError("Prefix failed to persist")
                elif marker.exists():
                    raise RuntimeError("Different runtimes shared a prefix")
                else:
                    marker.write_text(tool)
                    prefixes[tool]=prefix
                print("PASS: independent prefix and child", prefix.name, flush=True)
            print(PASS, flush=True)


def main():
    if len(sys.argv)<3:
        raise SystemExit("Usage: live-input.py Tuxedo TOOL_DIR... | Tuxedo --wine-control")
    root = Path(tempfile.mkdtemp(prefix="tuxedo input "))
    print("Private test directory", root, flush=True)
    # A workspace debug binary would otherwise use the developer .session.
    binary=shutil.copy2(Path(sys.argv[1]).resolve(),root/"Tuxedo")
    env = os.environ.copy()
    env.pop("DISPLAY", None)
    env.pop("WAYLAND_DISPLAY", None)
    env["XDG_RUNTIME_DIR"]=str(root)
    env["XDG_CONFIG_HOME"]=str(root/"config")
    # No existing desktop or login session is used for input.
    with (root/"display.log").open("wb") as log:
        kwin = sp.Popen(["dbus-run-session","--","kwin_wayland","--virtual","--no-lockscreen",
                         "--no-global-shortcuts","--socket","test-wl"], env=env,
                        start_new_session=True, stdout=log,stderr=log)
        try:
            for _ in range(100):
                if (root/"test-wl").is_socket():
                    break
                time.sleep(0.1)
            env["WAYLAND_DISPLAY"]="test-wl"
            server=sp.Popen(["Xwayland","-displayfd","1","-geometry","1024x768","-nolisten","tcp"],
                            env=env,stdout=sp.PIPE,stderr=log,text=True)
            try:
                env["DISPLAY"]=":"+str(int(server.stdout.readline()))
                del env["WAYLAND_DISPLAY"]
                env["XDG_RUNTIME_DIR"]=os.environ["XDG_RUNTIME_DIR"]
                exercise(root, env, str(binary),
                         [str(Path(t).resolve()) if t!="--wine-control" else t for t in sys.argv[2:]],server)
            finally:
                server.terminate()
                server.wait(timeout=10)
        finally:
            if kwin.poll() is None:
                os.killpg(kwin.pid,15)
                kwin.wait(timeout=10)


if __name__=="__main__":
    main()
