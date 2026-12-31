//! Download only the official, pinned x86_64 release; never update Proton implicitly.
use crate::runtime::{self, Status, DLL, GE};
use std::{
    fs,
    io::{self, Read},
    os::unix::fs::DirBuilderExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::mpsc::Sender,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

// GitHub release asset 881330454. Pin the archive itself, not the digest of the
// Actions artifact or the digest of the separate checksum text file.
const URL: &str = "https://github.com/GloriousEggroll/proton-ge-custom/releases/download/GE-Proton11-19/GE-Proton11-19-x86_64.tar.gz";
const ARCHIVE_SHA256: &str = "84f8a906b3bf0597489050ddc709f205ba13668debeb412e26c921675b877f9f";
pub const ARCHIVE_BYTES: u64 = 599_002_993;

pub fn managed(root: &Path) -> PathBuf {
    root.join("runtimes").join(GE)
}

pub fn installed(path: &Path) -> bool {
    path.join("proton").is_file() && path.join(DLL).is_file()
}

fn io_error(e: io::Error) -> String {
    format!("Proton installation: {e}")
}

fn hash_file(path: &Path) -> Result<String, String> {
    let f = fs::File::open(path).map_err(io_error)?;
    let out = Command::new("sha256sum")
        .stdin(Stdio::from(f))
        .output()
        .map_err(|e| format!("Could not run sha256sum: {e}"))?;
    if !out.status.success() {
        return Err("Could not verify Proton archive.".into());
    }
    let output = String::from_utf8_lossy(&out.stdout);
    Ok(output
        .split_whitespace()
        .next()
        .unwrap_or_default()
        .to_owned())
}

fn verify_file(path: &Path, size: u64, digest: &str) -> Result<(), String> {
    if fs::metadata(path).map_err(io_error)?.len() != size || hash_file(path)? != digest {
        return Err("Proton archive did not match the pinned official release. Nothing was installed; try again.".into());
    }
    Ok(())
}

// Drop only a directory we created ourselves, even when download/extraction fails.
struct Staging(PathBuf);
impl Drop for Staging {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn staging(parent: &Path) -> io::Result<Staging> {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let dir = parent.join(format!(".install-{}-{stamp}", std::process::id()));
    fs::DirBuilder::new().mode(0o700).create(&dir)?;
    Ok(Staging(dir))
}

pub fn ensure(root: &Path, tx: &Sender<Status>) -> Result<PathBuf, String> {
    let dest = managed(root);
    if installed(&dest) {
        runtime::verify_build(&fs::read(dest.join(DLL)).map_err(io_error)?)?;
        return Ok(dest);
    }
    // Never delete or overwrite an existing directory, including an interrupted
    // manually installed runtime or a symlink. Incomplete downloads live in staging.
    if fs::symlink_metadata(&dest).is_ok() {
        return Err(format!("An incomplete managed runtime exists at {}. Move it aside before retrying, or choose an existing GE-Proton installation.", dest.display()));
    }
    let parent = dest.parent().unwrap();
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(parent)
        .map_err(io_error)?;
    if !parent
        .canonicalize()
        .map_err(io_error)?
        .starts_with(root.canonicalize().map_err(io_error)?)
    {
        return Err("Runtime directory points outside Launchpad's private state.".into());
    }
    let stage = staging(parent).map_err(io_error)?;
    let archive = stage.0.join("proton.tar.gz");
    let curl_log = stage.0.join("curl.log");
    let _ = tx.send(Status::Downloading(0));
    let mut curl = Command::new("curl")
        .args([
            "--disable", // Do not inherit a user .curlrc that could change download policy.
            "--fail",
            "--location",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--silent",
            "--show-error",
            "--connect-timeout",
            "30",
            "--speed-time",
            "60",
            "--speed-limit",
            "1024",
            "--max-redirs",
            "10",
            "--max-filesize",
        ])
        .arg(ARCHIVE_BYTES.to_string())
        .arg("--output")
        .arg(&archive)
        .arg(URL)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::from(fs::File::create(&curl_log).map_err(io_error)?))
        .spawn()
        .map_err(|e| {
            format!("Could not start curl: {e}. Install curl or select Proton manually.")
        })?;
    let status = loop {
        if let Some(status) = curl.try_wait().map_err(io_error)? {
            break status;
        }
        let bytes = fs::metadata(&archive).map(|m| m.len()).unwrap_or(0);
        let _ = tx.send(Status::Downloading(bytes.min(ARCHIVE_BYTES)));
        std::thread::sleep(Duration::from_millis(200));
    };
    if !status.success() {
        let mut details = String::new();
        let _ = fs::File::open(curl_log).and_then(|f| f.take(4096).read_to_string(&mut details));
        return Err(format!(
            "Proton download failed ({status}). {} Try again when connected.",
            details.trim()
        ));
    }
    let _ = tx.send(Status::Verifying);
    verify_file(&archive, ARCHIVE_BYTES, ARCHIVE_SHA256)?;

    let _ = tx.send(Status::Extracting);
    let unpack = stage.0.join("unpack");
    fs::create_dir(&unpack).map_err(io_error)?;
    // Only the hash-pinned official archive is ever extracted. Retain release
    // execute bits, but do not restore archive owners or special permissions.
    let output = Command::new("tar")
        .args([
            "--extract",
            "--gzip",
            "--no-same-owner",
            "--no-same-permissions",
            "--file",
        ])
        .arg(&archive)
        .arg("--directory")
        .arg(&unpack)
        .output()
        .map_err(|e| format!("Could not run tar: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "Could not extract the Proton release ({}) — check free disk space.",
            output.status
        ));
    }
    let extracted = unpack.join(GE);
    if !installed(&extracted)
        || extracted.is_symlink()
        || !extracted
            .canonicalize()
            .map_err(io_error)?
            .starts_with(unpack.canonicalize().map_err(io_error)?)
    {
        return Err("Official archive did not have the expected Proton folder layout.".into());
    }
    runtime::verify_build(&fs::read(extracted.join(DLL)).map_err(io_error)?)?;
    // Same filesystem; an incomplete download is never published as installed.
    if fs::symlink_metadata(&dest).is_ok() {
        return Err("A runtime appeared during installation. It was left untouched; retry.".into());
    }
    fs::rename(&extracted, &dest).map_err(io_error)?;
    Ok(dest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn archive_verification_rejects_wrong_size_and_hash() {
        let dir = staging(&std::env::temp_dir()).unwrap();
        let f = dir.0.join("fixture");
        fs::write(&f, b"abc").unwrap();
        let hash = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        assert!(verify_file(&f, 3, hash).is_ok());
        assert!(verify_file(&f, 4, hash).is_err());
        assert!(verify_file(&f, 3, ARCHIVE_SHA256).is_err());
    }

    #[test]
    fn incomplete_runtime_is_preserved() {
        let dir = staging(&std::env::temp_dir()).unwrap();
        let dest = managed(&dir.0);
        fs::create_dir_all(&dest).unwrap();
        fs::write(dest.join("keep"), b"existing").unwrap();
        let (tx, _) = std::sync::mpsc::channel();
        assert!(ensure(&dir.0, &tx).is_err());
        assert_eq!(fs::read(dest.join("keep")).unwrap(), b"existing");
    }

    #[test]
    fn staging_is_removed_on_drop() {
        let dir = staging(&std::env::temp_dir()).unwrap();
        let path = dir.0.clone();
        assert!(path.is_dir());
        drop(dir);
        assert!(!path.exists());
    }
}
