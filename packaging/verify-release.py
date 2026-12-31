"""Verify candidate packages without installing or executing their contents."""
import hashlib
import io
import re
import subprocess
import sys
import tarfile
from pathlib import Path, PurePosixPath

dist = Path(sys.argv[1] if len(sys.argv) > 1 else "dist")
def require(condition, message):
    if not condition:
        raise SystemExit(f"FAIL: {message}")

def sha(data):
    return hashlib.sha256(data).hexdigest()

manifest = {}
for line in (dist / "SHA256SUMS").read_text().splitlines():
    digest, name = line.split("  ", 1)
    require(bool(re.fullmatch(r"[a-f0-9]{64}", digest)), "invalid digest")
    require(Path(name).name == name and name not in manifest, "invalid/duplicate filename")
    require(sha((dist / name).read_bytes()) == digest, f"digest mismatch: {name}")
    manifest[name] = digest
require(len(manifest) == 3, "expected three artifacts")
require(set(manifest) == {p.name for p in dist.iterdir() if p.is_file() and p.name != "SHA256SUMS"}, "unexpected or stale dist artifacts")

def artifact(pattern):
    names = [name for name in manifest if re.fullmatch(pattern, name)]
    require(len(names) == 1, f"expected one {pattern}")
    return dist / names[0]

def read_tar(tar):
    files = {}
    for member in tar:
        name = PurePosixPath(member.name)
        require(not name.is_absolute() and ".." not in name.parts, f"unsafe path: {name}")
        require(not any(part in {".git", ".session", ".toolchain", "target", "dist", "compat", "compat-umu", "runtimes"} for part in name.parts), f"private/build path: {name}")
        if member.isdir():
            continue
        require(member.isfile(), f"non-regular entry: {name}")
        require(str(name) not in files, f"duplicate entry: {name}")
        require(not member.mode & 0o7000, f"privileged mode: {name}")
        files[str(name)] = (member.mode, tar.extractfile(member).read())
    return files

def read_release_tar(path):
    with tarfile.open(path, "r:gz") as tar:
        files = read_tar(tar)
    root = path.name.removesuffix(".tar.gz") + "/"
    require(all(name.startswith(root) for name in files), f"wrong archive root: {path.name}")
    return {name[len(root):]: value for name, value in files.items()}

portable = read_release_tar(artifact(r"Launchpad-.+-Linux-x86_64\.tar\.gz"))
require(set(portable) == {"Launchpad", "LICENSE", "START-HERE.txt", "check-host.sh", "notices/Rust-library.html", "notices/Third-party.txt"}, "portable file set")
require(portable["Launchpad"][0] == 0o755, "portable executable mode")
require(portable["check-host.sh"][0] == 0o755, "diagnostic executable mode")
binary = portable["Launchpad"][1]
require(binary[:6] == b"\x7fELF\x02\x01" and binary[18:20] == b"\x3e\x00", "not an x86_64 ELF")

source = read_release_tar(artifact(r"Launchpad-.+-source\.tar\.gz"))
for name in ("Cargo.toml", "Cargo.lock", "src/main.rs", "pointer/src/mouse.c", "packaging/release.sh", "packaging/verify-release.py", "docs/DISTRIBUTION.md", ".github/workflows/build.yml"):
    require(name in source, f"missing source file: {name}")

deb = artifact(r"launchpad-proton_.+_amd64\.deb")
def ar(*args):
    return subprocess.check_output(["ar", *args])
require(ar("t", str(deb)).splitlines() == [b"debian-binary", b"control.tar.gz", b"data.tar.gz"], "invalid Debian archive layout")
require(ar("p", str(deb), "debian-binary") == b"2.0\n", "invalid Debian package version")
def deb_tar(name):
    with tarfile.open(fileobj=io.BytesIO(ar("p", str(deb), name)), mode="r:gz") as tar:
        return read_tar(tar)
data = deb_tar("data.tar.gz")
require(set(data) == {
    "usr/bin/launchpad-proton",
    "usr/share/applications/launchpad-proton.desktop",
    "usr/share/icons/hicolor/scalable/apps/launchpad-proton.svg",
    "usr/share/doc/launchpad-proton/copyright",
    "usr/share/doc/launchpad-proton/README",
    "usr/share/doc/launchpad-proton/notices/Rust-library.html",
    "usr/share/doc/launchpad-proton/notices/Third-party.txt",
}, "Debian package file set")
require(data["usr/bin/launchpad-proton"] == (0o755, binary), "Debian executable differs from portable build")
control = deb_tar("control.tar.gz")
require(set(control) == {"control"}, "unexpected maintainer scripts or control files")
require(b"Architecture: amd64\n" in control["control"][1], "Debian architecture")
print("PASS: checksums, portable payload, source archive, Debian layout and matching x86_64 executables")
