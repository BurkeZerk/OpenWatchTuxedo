# OpenWatch Tuxedo — development status

Tuxedo is an independent interim compatibility bridge, not a native
OpenWatch launcher or a redistribution of the game. Preserve the working
mouse compatibility shim until an upstream fix or native launcher removes
the need for it.

See [LP-04](RUNTIME.md) for current runtime selection, prefix isolation,
Alpha 2 validation and release paths. The following sections are historical.

## LP-00 — baseline

The supplied 1.0.0 source archive is the pristine Craft Anything baseline. Its SHA-256 is
`4ee1b0ed9cc382a7bc0c09ed2762bcb472fdcbe787021bf368883291bcd2357f`.
The archive matches the original Craft Anything release checksum.
The extracted source reproduced the build and all four original unit tests
using Rust 1.101.0 and MinGW-w64.

## LP-01 — first development increment

- Optional automatic GE-Proton installation, only with explicit user approval.
- Official x86_64 asset: [GE-Proton11-19 release](https://github.com/GloriousEggroll/proton-ge-custom/releases/tag/GE-Proton11-19).
- [Official asset metadata](https://api.github.com/repos/GloriousEggroll/proton-ge-custom/releases/assets/881330454):
  599,002,993 bytes, SHA-256
  `84f8a906b3bf0597489050ddc709f205ba13668debeb412e26c921675b877f9f`.
- DLL compatibility fingerprint retained from the 1.0.0 implementation;
  the full archive and DLL are checked before publishing a managed runtime.
- A failed download or verification does not replace an existing installation.
- Existing separately installed Proton retains priority when selected.
- The direct GE execution backend and mouse shim remain unchanged in principle.

### Verify

```sh
cargo test --locked
cargo build --locked
bash tests/provision-failure.sh
```

The new tests check archive verification, clean staging removal, and refusal
to overwrite an incomplete managed runtime. The CLI integration test uses
a simulated interrupted download and an isolated fake OpenWatch folder;
it checks download approval and cleanup without network traffic.

## LP-02 — UMU integration candidate

Branch: `lp-02-umu`. UMU is the default backend; the original direct path is
still selectable in Settings or through `--launch --direct`. Separate
compatibility roots (`compat-umu` and `compat`) preserve the previous
direct-Proton prefix. No login data is migrated or included in tests.

Installed UMU documentation and source for the local 1.4.x release confirmed
that `WINEPREFIX` denotes its compatibility-data root (which may contain
a self-referential `pfx` symlink). The selected absolute `PROTONPATH` points
to the pinned GE tool. The app passes `PROTON_VERB=getcompatpath` during
preparation and `PROTON_VERB=waitforexitandrun` for launch; it reapplies the
patch between these two UMU calls and prevents a second runtime update during
launch. The original GE build specifies required-tool app ID 4183110
(Steam Runtime 4). See the [UMU manual](https://github.com/Open-Wine-Components/umu-launcher/blob/main/docs/umu.1.scd).

### Why the original smoke test failed

At checkpoint `aa26240`, the test looked for Windows console output in
`session.log`. On this host, GE handles the absolute Linux path by running
`umu.exe`. A repeat of the original test with `WINEDEBUG=+process,+loaddll`
showed `CreateProcessInternalW` starting the launcher with `inherit 0` and
flags `0x410` (including `CREATE_NEW_CONSOLE`). The Windows program's
stdout did not reach the runner log. Both probe processes loaded native
`user32.dll` and `padmouse.dll` and exited with code 0. The first `grep`
then failed and the shell stopped before pass two.

GE's `get_validated_steamapps_parent` emits “unable to use parent for game
drive” when it cannot promote the library path to a Steam library parent.
It returns the original path in that case. Here `dosdevices/s:` pointed
to `/tmp`, `getcompatpath` returned the expected path on S:, and Wine
loaded both executables there. Successful runs still emit the warning.

The fix is confined to the test harness. Each Windows process checks that
`padmouse.dll` is loaded and writes an independent report beside its image
using `GetModuleFileNameW`. The parent starts the child with `CreateProcessW`
without inheriting handles and waits up to 30 seconds for a zero exit.
The shell checks both reports and moves them aside before the next pass.
The launch verbs, path handling, DLL override and mouse helper are unchanged.

### Reproduce on a Linux desktop

Use the installed GE build and a host that permits UMU's connectivity check
and Steam Runtime container. A restricted sandbox can fail before Wine starts.

```sh
cargo build --locked
ge="$HOME/.local/share/Steam/compatibilitytools.d/GE-Proton11-19-x86_64"
bash tests/umu-contract.sh target/debug/tuxedo "$ge"
bash tests/umu-smoke.sh target/debug/tuxedo "$ge"
bash tests/umu-smoke.sh target/debug/tuxedo "$ge" --direct
```

The contract test mocks UMU. The smoke test uses the host runtime cache
with updates disabled. A missing runtime may require a download. It creates
a disposable prefix and synthetic executables, without opening the game or
using an account. The printed temporary directory contains
`launcher-{1,2}.result`, `child-{1,2}.result` and `session-{1,2}.log` on
success. On failure, inspect the current `install/*.result` files and
`data/openwatch-tuxedo/compat-umu/session.log`. Keep these files private.
For process and DLL diagnostics, prefix the synthetic test command with
`WINEDEBUG=+process,+loaddll`.

### Astra’s host results on 2026-12-30 (0eec9d9)

CachyOS x86_64, UMU 1.4.3, Steam Runtime 4, GE-Proton11-19-x86_64.

- The first and repeat UMU launches passed in the same disposable prefix,
  including a run with spaces in the path under `/tmp`. The launcher received
  `PT_MOUSE` for ID 1. Its child received FALSE and `ERROR_INVALID_PARAMETER`
  (87) and returned successfully to the waiting parent.
- A negative control returned success and replayed old log lines without
  producing new reports. The smoke test correctly failed on pass two.
- A byte-identical copy of OpenWatch v0.0.15 and its data ran offline twice
  in another fresh UMU prefix. A private KWin virtual display with Xwayland
  and XTest provided mouse input. The first trace confirmed the GUI loaded
  the private DLLs. Pointer entry, server selection, field clicks, title-bar
  drags and normal close worked without the pointer crash. On the second
  launch with tracing disabled, the previous selection persisted, another
  server could be selected and the window moved again. Both runs exited 0.
- The synthetic probe also passed with `--direct` in a disposable prefix.
  Before and after checks matched for the original launcher and data, GE
  script and DLL, and existing direct prefix DLLs. File sizes, modification
  times and symlink targets were unchanged across all three original trees.
- All nine Rust tests, the mock UMU contract and interrupted-download
  integration tests passed. The Windows probe compiled with warnings as errors.

## Tuxedo 0.1.0-alpha.1 — private package validation, 2026-12-30

On CachyOS x86_64 with umu-launcher 1.4.4-2, Steam Runtime 4 and the
same pinned GE build, the extracted portable binary passed both launches
of the Windows probe under UMU and both launches under Direct Proton.
Each pass created new launcher and child reports. The launcher received
mouse data, the child retained error 87 and the parent saw a successful exit.
These checks used disposable prefixes and synthetic programs. The offline
OpenWatch v0.0.15 results above remain the last real launcher test.

To repeat, replace `target/debug/tuxedo` in the commands above with the
path to the extracted `Tuxedo` binary. The direct probe uses `compat`.
The ten Rust tests cover data directory selection and the existing
runtime checks. The mock contract also reopens an older settings tree
and checks both prefixes. The interrupted-download test exercises a fresh
XDG directory. The compact home, settings, picker and simulated download
states were reviewed visually. No live GE download was needed.

### Remaining release gates

- Verify authenticated game launch in the user's own server session.
  No credentials were entered and no game server connection was tested.
- Test live installation of the pinned GE asset on a clean system and
  check the full download and extraction flow.
- Review disk space, interruption recovery and other distributions before
  packaging and testing a public alpha. Direct GE outside Steam remains
  unsupported upstream.
