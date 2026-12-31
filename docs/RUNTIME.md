# OpenWatch Tuxedo 0.1.0-alpha.3 runtime compatibility

## Alpha 3 checks on 2026-12-30

Alpha 3 retains the Alpha 2 runtime and mouse helper. On CachyOS x86_64
with Steam Runtime 4 and Xwayland under KWin, the release executable
passed first and repeat synthetic launcher and child-process probes on
GE-Proton11-19 under UMU and Direct Proton. The separate Wine 11.23
control passed both native input runs. The installed umu-launcher package
was 1.4.4-2 and the runner reported 1.4.3.

The first UMU input run passed twice each on GE, Valve and Experimental.
On Proton-CachyOS the mouse and child reports passed, but the runner
exceeded the test's 40-second exit timeout. A full rerun passed all ten
launches with the exact builds in the table below, including both
Proton-CachyOS passes and the return to GE's original prefix. The timeout
remains unexplained. Direct Proton also passed both GE input runs.

All 16 Rust tests, the mock UMU contract and the simulated interrupted
download test passed. These checks used installed tools and disposable
prefixes. They did not exercise a live managed installation, a real
account, a game server or gameplay. The last real launcher check was
[offline with OpenWatch v0.0.15](DEVELOPMENT.md).

## Alpha 2 results on 2026-12-30

CachyOS x86_64, Steam Runtime 4, Xwayland under a private virtual KWin
desktop. The installed umu-launcher package reported 1.4.4-2 via pacman
and the runner identified itself as 1.4.3 in its startup log.

| Selected tool | Pointer path | First and repeat launches |
| --- | --- | --- |
| Valve Proton 11.0-3 | Launcher shim | Passed under UMU |
| Proton Experimental 11.0, 2026-12-21 | Launcher shim | Passed under UMU |
| GE-Proton11-19-x86_64 | Launcher shim | Passed under UMU and Direct Proton |
| Proton-CachyOS 11.0, 2026-12-04 SLR | Launcher shim | Passed under UMU |
| System Wine 11.23, test adapter only | Native, no helper or override | Passed two input runs |

The packaged executable ran synthetic Windows programs in disposable
prefixes. XTest generated movement, a left click and a drag with the left
button held. The test window enabled mouse-in-pointer and checked
`GetPointerInfo` during actual `WM_POINTERUPDATE`, `WM_POINTERDOWN` and
`WM_POINTERUP` messages. Each shimmed run also started a separate Windows
child, which retained the original error 87 behavior. The parent waited
for a successful exit. Each pass required fresh reports.

Switching GE → Valve → Experimental → CachyOS → GE produced four distinct
UMU prefixes. Both return launches retained GE's marker. In a separate
upgrade test the Alpha 1 portable binary initialized an isolated GE prefix.
Alpha 2 reused its settings byte for byte, retained a prefix marker and
updated only the private helper as needed. The mock test also checked
older data-directory selection and isolation from the direct prefix.

The Wine control used a test-only stand-in for umu-run with the host's
unmodified Wine user32. It checked that the prefix DLL matched the original,
that no padmouse helper or DLL override was supplied, and that real events
worked. None of the four installed Proton builds provided native pointer
support. Wine is not offered as a launch backend.

The previous [offline OpenWatch v0.0.15 validation](DEVELOPMENT.md) remains
historical. Alpha 2 has no authenticated gameplay, performance, Wayland-only
Wine input, other distribution or live fallback download certification.
Valve Proton logged an amdxcffx64.dll copy warning even on the original
tool path. It did not prevent the mouse and child checks. Graphics and
in-game behavior still need manual testing.

## How selection works

Settings lists Proton tools in Steam's compatibilitytools.d and
steamapps/common, including libraries referenced in libraryfolders.vdf.
It also accepts an absolute tool directory. The original settings key
`steam` still accepts a client directory. Detection preserves the known
GE install when available. Select **Managed GE-Proton 11-19** to use or
explicitly install the pinned fallback. Only that download requires its
specific archive and DLL fingerprints.

Each backend and build has a separate compatibility root. The original
GE script and DLL retain Alpha 1's `compat-umu` and `compat`. Other names
include a digest of the canonical tool path, script, user32 and version
file. An update or relocation can select a fresh environment. Returning to
the same build and path restores the earlier one. No Windows software or
authentication state is copied between prefixes.

Valve tools with SteamPipe maintenance files must already be initialized
by Steam. Tuxedo checks their setup marker and default prefix. A private
directory links to the selected tool's files without exposing its
maintenance manifest, legacy dist folder or dist.lock to startup.
The full installed tool file contents matched before and after the
packaged tests. An initial comparison detected an empty Valve dist.lock timestamp change
while Steam was active. A repeat Valve → Experimental → Valve matrix
matched all four trees including timestamps and links. No installed
Proton binaries or OpenWatch files
are patched. Only run trusted, fully installed tools.

## Compatibility decision

1. Read the selected x86-64 Wine builtin user32 before launching a runner.
   Check PE32+ headers, section bounds, directory mappings and the named
   export tables. Resolve the unique GetPointerInfo name through its
   ordinal index, then bound the implementation with x64 unwind metadata.
2. Match the full observed function shape, validating its relative
   references. The known stub sets error 87 and returns FALSE on both
   paths. The known native shape calls the win32u NtUserGetPointerInfoList
   import. Neither the version string nor an API call outside an event
   determines whether to patch. A new compiler or implementation can
   require another reviewed signature, even on a newer Wine build.
3. For a stub, require a dedicated read-only export section with sufficient
   file-backed zero padding. Extend the directory and section sizes and
   redirect only the resolved function slot to padmouse.MouseInfo. Code
   bytes and other exports stay intact. Unrecognized, aliased, forwarded,
   malformed or unsafe targets stop before UMU runs. Tests cover nonidentity
   RVA mapping, changed ordinals, truncation, collisions and missing slack.
4. Prepare via the selected backend, recheck build identity and prefix
   contents, then install the private copy atomically. Only a shimmed
   launch uses the native-first user32 override. Native launches use the
   original library. The mouse helper samples current cursor and button
   state because Wine can deliver pointer events ahead of queued state.
   This is a mouse workaround, with no touch or pen emulation. Very fast
   input or a delayed message loop can still affect sampled state.

## Reproduce the Alpha 3 checks

Run the following from the source root with Rust, MinGW-w64, binutils,
Python 3.10+, GNU tar, gzip and the required license notices. The live
tests additionally use KWin Wayland, Xwayland, dbus-run-session, libX11,
libXtst, UMU and initialized Proton tools. The optional Wine control needs
Wine 11.23 with the tested implementation. Set WINE_USER32 for a different
path to its x64 DLL. Live testing can use several GB of temporary space.

```sh
cargo test --locked
cargo build --locked
bash tests/provision-failure.sh
bash packaging/release.sh
(cd dist-0.1.0-alpha.3 && sha256sum -c SHA256SUMS)
work="$(mktemp -d)"
tar -xf dist-0.1.0-alpha.3/Tuxedo-0.1.0-alpha.3-Linux-x86_64.tar.gz -C "$work"
app="$work"/Tuxedo-0.1.0-alpha.3-Linux-x86_64/Tuxedo
steam="$HOME/.local/share/Steam"
ge="$steam/compatibilitytools.d/GE-Proton11-19-x86_64"
bash tests/umu-contract.sh "$app" "$ge"
bash tests/umu-smoke.sh "$app" "$ge"
bash tests/umu-smoke.sh "$app" "$ge" --direct
python3 tests/live-input.py "$app" "$ge" "$steam/steamapps/common/Proton 11.0" \
  "$steam/steamapps/common/Proton - Experimental" \
  "$steam/compatibilitytools.d/Proton-CachyOS Latest"
TEST_BACKEND=--direct python3 tests/live-input.py "$app" "$ge"
python3 tests/live-input.py "$app" --wine-control
```

The harness copies Tuxedo away from the workspace and uses its own XDG
data directory. Running a debug binary directly under target/debug uses
the workspace's private .session instead. Keep test prefixes, logs,
settings and report files private. See the [distribution guide](DISTRIBUTION.md)
for the contents of each package.
