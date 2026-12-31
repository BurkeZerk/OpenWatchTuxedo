# Distribution plan

Tuxedo is a temporary desktop compatibility wrapper, not a distribution of
the game or Windows launcher. Keep distribution small and independent of Steam.

## Release artifacts

- One x86_64 Linux portable tar.gz (primary; extract and run, no root).
- One amd64 Debian package (convenience, same binary).
- One source tar.gz and SHA256SUMS.

The names are still Launchpad until the public release version/branding is set.
Do not publish pre-validation builds. GitHub Actions builds candidates in an
Ubuntu 22.04 container, not on the latest host OS; the existing glibc 2.34
maximum ABI gate remains mandatory. A build against this target is not proof
of runtime compatibility. The build requires native Rust/C and MinGW-w64.
The release workflow must pass before using its artifacts.

## Host envelope

x86_64, glibc 2.34+, a working X11/Wayland desktop and OpenGL/Vulkan GPU
drivers suitable for Proton. Host tools: Python 3, curl, GNU tar, gzip,
sha256sum. A supported UMU installation is required for the default backend.
A portable archive does not ship glibc, kernel support, GPU drivers, or UMU's
container runtime. Alpine/musl, ARM, and older glibc are not first-release targets.
Run `./check-host.sh` in the extracted directory for basic diagnostics.

## Next: managed UMU fallback

Prefer a compatible installed umu-run. If absent, offer a user-approved
download of the official zipapp (Python 3.10+). Keep it in the app's private
XDG data directory, versioned and separate from the Proton runtime. Never
install a system package or modify user PATH automatically. Verify digest,
stage extraction, and commit atomically, just as with the pinned GE release.
Resolve the private executable explicitly in the app. Do not distribute the
UMU code in our own archive; let upstream provide it.

Candidate upstream artifact, pending integration/live testing:
- https://github.com/Open-Wine-Components/umu-launcher/releases/download/1.4.4/umu-launcher-1.4.4-zipapp.tar
- SHA256: eb590691841f7fad3fc3ad8fd5db4ccb87849fe7948e62b28ece7a4ee48cc851
- Size: 430080 bytes; executable archive member: umu/umu-run

Validate with a private data directory on a machine without system UMU. UMU
must still manage its own runtime; do not claim a completely offline install.
Keep existing user-selected Direct Proton fallback, separate from UMU.

## Before any public release

Record clean-install outcomes for Arch/CachyOS, Ubuntu 22.04 or 24.04,
Debian 12+, Fedora, and Bazzite/SteamOS where feasible. Cover X11/Wayland,
AMD/Intel/Mesa and NVIDIA as testers are available. Test from a path with
spaces and a different game drive, with/without existing Steam or UMU. Verify
first-run approval, interrupted downloads, launcher clicks, game start, restart,
and safe removal; no credentials or private paths in the distributed artifacts.
The matrix is a test target, not a list of certified supported distributions.
Prefer public GitHub release notes and a small troubleshooting issue template;
do not maintain multiple package formats until demand justifies them.
