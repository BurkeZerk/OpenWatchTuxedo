# OpenWatch Tuxedo 0.1.0-alpha.3

This public alpha keeps Alpha 2's runtime selection, separate Windows environments and mouse workaround. It updates installation instructions and packaging metadata. No launch behavior changed.

Use the portable archive or amd64 Debian package on x86_64 Linux with glibc 2.34 or newer. Verify the download against `SHA256SUMS`. Supply your own Windows launcher, data folder and game. Install [umu-launcher](https://github.com/Open-Wine-Components/umu-launcher#packaging) and select an installed Proton build in Settings. The optional managed GE-Proton 11-19 download is 599 MB.

Synthetic mouse and child-process tests passed on CachyOS with Xwayland using GE-Proton, Valve Proton, Experimental and Proton-CachyOS. One Proton-CachyOS run timed out on exit before a full rerun passed. See the [tested versions](docs/RUNTIME.md).

Earlier OpenWatch v0.0.15 testing was offline. Sign-in, gameplay, clean online runtime installation and other distributions remain unverified. Proton updates can change compatibility.
