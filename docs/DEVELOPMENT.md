# OpenWatch Launchpad for Linux — development status

Launchpad is an independent interim compatibility bridge, not a native
OpenWatch launcher or a redistribution of the game. Preserve the working
mouse compatibility shim until an upstream fix or native launcher removes
the need for it.

## LP-00 — baseline

The supplied `Launchpad-1.0.0-source.tar.gz` is the pristine Craft Anything
baseline. Its SHA-256 is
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

### Remaining release gates

- Successful live download/extraction of the pinned asset on a clean system.
- Visual check of first-run and download states. The current execution sandbox
  cannot connect to a Wayland compositor.
- Validate the live UMU backend with the supplied Windows probe, then with
  OpenWatch. Direct GE use outside Steam is unsupported upstream.
- Reconfirm mouse movement, clicks, drags and normal exit on the changed build.
- Verify authenticated game launch on the user's own server session.
- Review install destination, disk requirements, interruption recovery,
  and error handling on additional distributions.
- Package and test a public alpha; publish only when the above results are
  accurately documented.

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

Test results:
- Nine Rust unit tests pass.
- Simulated interrupted-download test passes.
- `tests/umu-contract.sh` passes using the real pinned GE DLL and a mocked
  UMU runner: first and repeat sessions, spaces in paths, prefix refresh
  simulation, environment isolation and private logging. Original DLL and
  prior direct prefix are unchanged.
- `tests/pointer-probe.c` cross-compiles successfully.
- A real UMU preparation attempt with copied runtime files failed before
  entering the container: this sandbox denies the Python IPv4 UDP socket
  that UMU opens to probe connectivity. This is **not** an OpenWatch result.

### Required host test

From the source directory, using a built executable and the installed GE:

```sh
bash tests/umu-smoke.sh target/debug/launchpad     "$HOME/.local/share/Steam/compatibilitytools.d/GE-Proton11-19-x86_64"
```

This creates a disposable Windows prefix, uses the host's UMU runtime cache
(no update if the runtime is installed), and starts a synthetic
OpenWatchLauncher.exe that exercises the mouse helper. It then opens a
synthetic child executable to check the helper does not change other
programs' original pointer behaviour. It repeats the test in the same
temporary prefix. The temporary directory and private log are retained for
inspection. It never uses the installed game or a server account.
A missing UMU runtime may still require initial installation/network access.

Passing the probe is necessary but not sufficient. Afterward, launch the
actual OpenWatch launcher offline and check pointer entry, selection, drag,
normal close, repeat launch, then authenticated gameplay when ready.
