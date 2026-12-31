"""Verify candidate packages without installing or executing their contents."""
import hashlib
import io
import re
import subprocess
import sys
import tarfile
from pathlib import Path, PurePosixPath

def crate_version(manifest):
    return re.search(rb'^version = "([^"]+)"', manifest, re.MULTILINE)[1].decode()

dist = Path(sys.argv[1]) if len(sys.argv)>1 else Path("dist-" + crate_version(Path("Cargo.toml").read_bytes()))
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
require(all(p.is_file() and not p.is_symlink() for p in dist.iterdir()), "unexpected dist entry")
require(set(manifest) | {"SHA256SUMS"} == {p.name for p in dist.iterdir()}, "unexpected or stale dist artifacts")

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

portable = read_release_tar(artifact(r"Tuxedo-.+-Linux-x86_64\.tar\.gz"))
require(set(portable) == {"Tuxedo", "LICENSE", "START-HERE.txt", "check-host.sh", "notices/Rust-library.html", "notices/Third-party.txt"}, "portable file set")
require(portable["Tuxedo"][0] == 0o755, "portable executable mode")
require(portable["check-host.sh"][0] == 0o755, "diagnostic executable mode")
binary = portable["Tuxedo"][1]
require(binary[:6] == b"\x7fELF\x02\x01" and binary[18:20] == b"\x3e\x00", "not an x86_64 ELF")

source = read_release_tar(artifact(r"Tuxedo-.+-source\.tar\.gz"))
expected = Path(__file__).with_name("source-files.txt").read_text().splitlines()
require(set(source) == set(expected), "source archive differs from allowlist")
for path in expected:
    require(source[path][0] == (0o755 if path.endswith(".sh") else 0o644), f"source mode: {path}")
require(source["LICENSE"] == portable["LICENSE"], "license mismatch")
require(source["packaging/START-HERE.txt"] == portable["START-HERE.txt"], "instructions mismatch")
require(source["packaging/check-host.sh"] == portable["check-host.sh"], "diagnostics mismatch")
version = crate_version(source["Cargo.toml"][1])
deb = dist / f"openwatch-tuxedo_{version}_amd64.deb"
require(set(manifest) == {deb.name, f"Tuxedo-{version}-Linux-x86_64.tar.gz", f"Tuxedo-{version}-source.tar.gz"}, "inconsistent version")
require(version.encode() in portable["START-HERE.txt"][1].splitlines()[0], "stale setup guide")

def ar(*args):
    return subprocess.check_output(["ar", *args])
require(ar("t", str(deb)).splitlines() == [b"debian-binary", b"control.tar.gz", b"data.tar.gz"], "invalid Debian archive layout")
require(ar("p", str(deb), "debian-binary") == b"2.0\n", "invalid Debian package version")
def deb_tar(name):
    with tarfile.open(fileobj=io.BytesIO(ar("p", str(deb), name)), mode="r:gz") as tar:
        return read_tar(tar)
data = deb_tar("data.tar.gz")
require(set(data) == {
    "usr/bin/openwatch-tuxedo",
    "usr/share/applications/openwatch-tuxedo.desktop",
    "usr/share/icons/hicolor/scalable/apps/openwatch-tuxedo.svg",
    "usr/share/doc/openwatch-tuxedo/copyright",
    "usr/share/doc/openwatch-tuxedo/README",
    "usr/share/doc/openwatch-tuxedo/notices/Rust-library.html",
    "usr/share/doc/openwatch-tuxedo/notices/Third-party.txt",
}, "Debian package file set")
require(data["usr/bin/openwatch-tuxedo"] == (0o755, binary), "Debian executable differs from portable build")
for path in ("notices/Rust-library.html", "notices/Third-party.txt"):
    require(portable[path][1] and portable[path] == data["usr/share/doc/openwatch-tuxedo/" + path], f"missing or inconsistent notice: {path}")
require(data["usr/share/doc/openwatch-tuxedo/copyright"] == portable["LICENSE"], "Debian license mismatch")
require(data["usr/share/doc/openwatch-tuxedo/README"] == portable["START-HERE.txt"], "Debian guide mismatch")
control = deb_tar("control.tar.gz")
require(set(control) == {"control"}, "unexpected maintainer scripts or control files")
require(control["control"][1].startswith(f"Package: openwatch-tuxedo\nVersion: {version}\n".encode()), "Debian name/version")
require(b"Architecture: amd64\n" in control["control"][1], "Debian architecture")
print("PASS: checksums, portable payload, source archive, Debian layout and matching x86_64 executables")
