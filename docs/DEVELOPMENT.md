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
- Validate UMU as the primary supported execution backend, including prefix
  setup, shim survival, launcher subprocesses, and repeat sessions. Direct GE
  use outside Steam is unsupported upstream.
- Reconfirm mouse movement, clicks, drags and normal exit on the changed build.
- Verify authenticated game launch on the user's own server session.
- Review install destination, disk requirements, interruption recovery,
  and error handling on additional distributions.
- Package and test a public alpha; publish only when the above results are
  accurately documented.
