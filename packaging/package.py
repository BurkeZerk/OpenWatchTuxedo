"""Build from an allowlist. Never recurse over the workspace or a prefix."""
from pathlib import Path
from tempfile import TemporaryDirectory
import hashlib, os, shutil, subprocess as sp, json, re

target = "x86_64-unknown-linux-gnu"
metadata_no_deps = json.loads(sp.check_output(["cargo", "metadata", "--no-deps", "--format-version", "1", "--locked", "--offline"], text=True))["packages"]
version = next(p["version"] for p in metadata_no_deps if p["name"] == "launchpad")
name = f"Launchpad-{version}"
dist = Path("dist").resolve()
dist.mkdir(exist_ok=True)
binary = Path("target") / target / "release/launchpad"
run = lambda *cmd: sp.check_output(cmd, text=True)
# Only non-weak entries in the version requirements are mandatory.
# Rust may probe for optional pidfd functions on glibc 2.39.
os.environ["LC_ALL"]="C"
symbols = run("readelf", "--version-info", binary)
glibc = max(tuple(map(int,v.split("."))) for v in re.findall(r'Name: GLIBC_([0-9.]+)\s+Flags: none', symbols))
if glibc > (2,34):
    raise SystemExit(f"glibc {glibc} exceeds baseline, see README.md")
print("Highest required glibc symbol:", ".".join(map(str,glibc)))
def copy(src, dest):
    dest.parent.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(src, dest)
    dest.chmod(0o644)

def notices(dest):
    root = Path(run("rustc","--print","sysroot").strip()) / "share/doc/rust"
    copy(root / "COPYRIGHT-library.html", dest / "Rust-library.html")
    metadata = json.loads(run("cargo","metadata","--format-version","1","--locked","--offline","--filter-platform",target))
    blocks = {}
    def note(label,text):
        blocks.setdefault(text.strip(),[]).append(label)
    note("Apache-2.0", (root/"licenses/Apache-2.0.txt").read_text())
    note("GCC runtime exception",(root/"licenses/GCC-exception-3.1.txt").read_text())
    note("GNU GPL version 3",(root/"licenses/GPL-3.0-or-later.txt").read_text())
    crt = Path(os.environ.get("MINGW_NOTICES","/usr/share/licenses/mingw-w64-crt"))
    if crt.is_dir() or "MINGW_NOTICES" in os.environ:
        for file in ("COPYING.MinGW-w64.txt", "COPYING.MinGW-w64-runtime.txt"):
            note(file,(crt/file).read_text())
    else:
        # Debian/Ubuntu use consolidated copyright notices instead.
        for package in ("mingw-w64-common", "mingw-w64-x86-64-dev", "gcc-mingw-w64-base"):
            file = Path("/usr/share/doc") / package / "copyright"
            if not file.is_file():
                raise SystemExit(f"Missing MinGW build notice: {file}")
            note(package, file.read_text())
    for package in metadata["packages"]:
        if package['source'] is None: continue
        src = Path(package["manifest_path"]).parent
        label = f"{package['name']} {package['version']} — {package['license']}"
        files = [p for p in sorted(src.iterdir()) if p.is_file() and p.name.lower().startswith(("license","copying","copyright","licence","unlicense","notice"))]
        if files:
            for p in files: note(label,p.read_text(errors="replace"))
        else:
            note(label,"Authors: " + ", ".join(package["authors"])+"\n"+str(package["repository"] or ""))
        if package["name"]=="epaint_default_fonts":
            for p in sorted((src/"fonts").glob("*.txt")):
                note("Embedded fonts: "+p.name,p.read_text())
    (dest/"Third-party.txt").write_text("Dependency and build tool notices\n\n"+"\n\n".join("\n".join(names)+"\n\n"+body for body,names in blocks.items())+"\n")

def tar(base, item, dest):
    with open(dest, "wb") as f:
        t=sp.Popen(["tar","--sort=name","--format=gnu","--mtime=@0","--owner=0","--group=0","--numeric-owner","-C",str(base),"-cf","-",item],stdout=sp.PIPE)
        sp.run(["gzip","-n","-9"],stdin=t.stdout,stdout=f,check=True)
        if t.wait(): raise SystemExit("tar failed")

def archive_check(path):
    for pattern in (str(Path.home()), str(Path.cwd())):
        if pattern=="/": continue
        if pattern.encode() in path.read_bytes(): raise ValueError(f"Local path in {path.name}")

def packages(tmp):
    portable = tmp / (name+"-Linux-x86_64")
    src = tmp / (name+"-source")
    copy(binary,portable/"Launchpad")
    (portable/"Launchpad").chmod(0o755)
    copy("packaging/START-HERE.txt",portable/"START-HERE.txt")
    copy("LICENSE",portable/"LICENSE")
    copy("packaging/check-host.sh",portable/"check-host.sh")
    (portable/"check-host.sh").chmod(0o755)
    notices(portable/"notices")
    for rel in ("Cargo.toml Cargo.lock LICENSE README.md MECHANICS.md mechanics.json .gitignore docs/DEVELOPMENT.md tests/provision-failure.sh tests/umu-contract.sh tests/umu-smoke.sh tests/pointer-probe.c "
                "src/main.rs src/runtime.rs src/provision.rs src/ui.rs src/art.rs src/picker.rs "
                "pointer/Cargo.toml pointer/build.rs pointer/src/lib.rs pointer/src/mouse.c "
                "packaging/START-HERE.txt packaging/launchpad-proton.desktop "
                "packaging/launchpad-proton.svg packaging/package.py packaging/release.sh packaging/check-host.sh packaging/verify-release.py docs/DISTRIBUTION.md .github/workflows/build.yml").split():
        copy(rel,src/rel)
    for rel in ("packaging/release.sh", "packaging/check-host.sh", "tests/provision-failure.sh", "tests/umu-contract.sh", "tests/umu-smoke.sh"):
        (src/rel).chmod(0o755)
    out=[]
    for folder in (portable,src):
        for p in folder.rglob("*"):
            if p.is_file(): archive_check(p)
        path=dist/(folder.name+".tar.gz")
        tar(tmp,folder.name,path)
        out.append(path)
    data=tmp/"data"
    control=tmp/"control"
    docs=data/"usr/share/doc/launchpad-proton"
    control.mkdir()
    shutil.copytree(portable/"notices",docs/"notices")
    copy("LICENSE",docs/"copyright")
    copy("packaging/START-HERE.txt",docs/"README")
    copy("packaging/launchpad-proton.desktop",data/"usr/share/applications/launchpad-proton.desktop")
    copy("packaging/launchpad-proton.svg",data/"usr/share/icons/hicolor/scalable/apps/launchpad-proton.svg")
    exe=data/"usr/bin/launchpad-proton"
    copy(binary,exe)
    exe.chmod(0o755)
    size=sum((p.stat().st_size+1023)//1024 for p in data.rglob("*") if p.is_file())
    (control/"control").write_text(f"""Package: launchpad-proton
Version: {version}
Section: games
Priority: optional
Architecture: amd64
Installed-Size: {size}
Maintainer: Launchpad contributors <launchpad@example.invalid>
Depends: libc6 (>= 2.34), libgcc-s1, libgl1, libegl1, libx11-6, libxcb1, libxkbcommon0, libxrandr2, libxi6, libxcursor1, libwayland-client0, python3, coreutils, curl, tar, gzip
Recommends: umu-launcher
Description: Linux desktop wrapper for the OpenWatch launcher
 Starts an existing Windows launcher in a private GE-Proton 11-19
 session with mouse compatibility. Supply your own launcher and game.
 Launchpad can install the pinned GE-Proton release. No game files are included.
""")
    (tmp/"debian-binary").write_bytes(b"2.0\n")
    for root in (data,control): tar(root,".",tmp/(root.name+".tar.gz"))
    deb=f"launchpad-proton_{version}_amd64.deb"
    sp.run(["ar","rcD",deb,"debian-binary","control.tar.gz","data.tar.gz"],cwd=tmp,check=True)
    copy(tmp/deb,dist/deb)
    out.append(dist/deb)
    (dist/"SHA256SUMS").write_text("".join(hashlib.sha256(p.read_bytes()).hexdigest()+"  "+p.name+"\n" for p in out))
    print("Created",*(p.name for p in out))
with TemporaryDirectory(dir="target") as work: packages(Path(work).resolve())
