use serde::{Deserialize, Serialize};
use std::{
    env,
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::mpsc::Sender,
};
pub const GE: &str = "GE-Proton11-19-x86_64";
pub const DLL: &str = "files/lib/wine/x86_64-windows/user32.dll";
const BUILD: &str = "41e45c7603c33c813abd3af18285f816476f35f02f4ce8847943aa58e8b0f5f8";
use pointer_helper::MOUSE;
#[cfg(test)]
const ROOT: &str = env!("CARGO_MANIFEST_DIR");
const EXE: &str = "OpenWatchLauncher.exe";
pub fn state() -> PathBuf {
    // Retain the working Craft Anything session when running the local development build.
    #[cfg(debug_assertions)]
    if let Ok(exe) = env::current_exe() {
        if let Some(root) = exe.ancestors().nth(3) {
            if root.join("Cargo.toml").is_file() && root.join("target/debug/launchpad") == exe {
                return root.join(".session");
            }
        }
    }
    data_home().join("launchpad-proton")
}
fn data_home() -> PathBuf {
    env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| home().join(".local/share"))
}
fn ensure_state() -> io::Result<()> {
    use std::os::unix::fs::DirBuilderExt;
    let dir = state();
    if !dir.is_absolute() {
        return Err(io::Error::other("No home directory available"));
    }
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)
}
fn ge_folder(steam: &Path) -> PathBuf {
    let tools = steam.join("compatibilitytools.d");
    [
        tools.join(GE),
        tools.join("GE-Proton11-19"),
        steam.to_owned(),
    ]
    .into_iter()
    .find(|path| path.join("proton").is_file() && path.join(DLL).is_file())
    .unwrap_or_else(|| tools.join(GE))
}
fn steam_roots(home: &Path, data: &Path) -> Vec<PathBuf> {
    vec![
        data.join("Steam"),
        home.join(".local/share/Steam"),
        home.join(".steam/root"),
        home.join(".steam/steam"),
        home.join(".steam/debian-installation"),
        home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam"),
        home.join("snap/steam/common/.local/share/Steam"),
    ]
}
fn detected_steam(home: &Path, data: &Path) -> PathBuf {
    let roots = steam_roots(home, data);
    roots
        .iter()
        .find(|p| ge_folder(p).join(DLL).is_file())
        .or_else(|| roots.iter().find(|p| p.join("steamapps").is_dir()))
        .cloned()
        .unwrap_or_else(|| data.join("Steam"))
}
fn named_file(dir: &Path, name: &str) -> Option<PathBuf> {
    let p = dir.join(name);
    p.is_file().then_some(p)
}
fn discover(home: &Path, data: &Path, near: &Path) -> Setup {
    let games = home.join("Games/OpenWatch");
    let mut launch = None;
    let mut game = None;
    // Only inspect plausible locations under the selected user's folders.
    // Avoid a recursive search of drives, Wine links and unrelated games.
    let mut roots = vec![
        near.to_owned(),
        games.clone(),
        home.join("Games/Overwatch"),
        home.join("Games"),
        home.join("Downloads/OpenWatch"),
    ];
    for parent in [&games, &home.join("Games"), &home.join("Downloads")] {
        let mut dirs: Vec<_> = fs::read_dir(parent)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
            .filter(|e| {
                parent == &games
                    || e.file_name()
                        .to_string_lossy()
                        .to_lowercase()
                        .contains("openwatch")
            })
            .map(|e| e.path())
            .collect();
        dirs.sort();
        dirs.reverse();
        for dir in dirs {
            if let Some(v) = dir
                .file_name()
                .and_then(|s| s.to_str())
                .filter(|s| s.starts_with('v'))
            {
                roots.push(dir.join(format!("openwatch-launcher-{v}")));
            }
            roots.push(dir);
        }
    }
    for root in roots {
        if launch.is_none() {
            launch = [root.clone(), root.join("windows-gui")]
                .into_iter()
                .filter(|d| d.join("data/schemas_174.json").is_file())
                .find_map(|d| named_file(&d, EXE));
        }
        if game.is_none() {
            game = ["", "_retail_", "Overwatch/_retail_"]
                .into_iter()
                .find_map(|d| named_file(&root.join(d), "Overwatch.exe"));
        }
    }
    Setup {
        launcher: launch.unwrap_or_default(),
        game: game.unwrap_or_default(),
        steam: detected_steam(home, data),
    }
}
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Setup {
    pub launcher: PathBuf,
    pub game: PathBuf,
    pub steam: PathBuf,
}
fn home() -> PathBuf {
    PathBuf::from(env::var_os("HOME").unwrap_or_default())
}
impl Default for Setup {
    fn default() -> Self {
        let dir = env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(Path::to_owned))
            .unwrap_or_else(home);
        discover(&home(), &data_home(), &dir)
    }
}
fn atomic(path: &Path, data: &[u8]) -> io::Result<()> {
    // Never write through a Proton symlink into the installed runtime.
    let tmp = path.with_extension(format!("tmp-{}", std::process::id()));
    let mut f = File::create_new(&tmp)?;
    f.write_all(data)?;
    f.sync_all()?;
    drop(f);
    fs::rename(tmp, path)
}
pub enum Status {
    Preparing,
    Downloading(u64),
    Verifying,
    Extracting,
    Opening,
    Running,
    Done,
    Error(String),
}
impl Setup {
    pub fn load() -> Self {
        fs::read(state().join("settings.json"))
            .ok()
            .and_then(|v| serde_json::from_slice(&v).ok())
            .unwrap_or_default()
    }
    pub fn save(&self) -> io::Result<()> {
        ensure_state()?;
        atomic(
            &state().join("settings.json"),
            &serde_json::to_vec_pretty(self)?,
        )
    }
    pub fn proton(&self) -> PathBuf {
        let selected = ge_folder(&self.steam);
        if self.steam.is_absolute() && crate::provision::installed(&selected) {
            selected
        } else {
            crate::provision::managed(&state())
        }
    }
    pub fn needs_runtime(&self) -> bool {
        !crate::provision::installed(&self.proton())
    }
    pub fn check(&self) -> Result<(), String> {
        if !self.launcher.is_absolute()
            || !self.launcher.is_file()
            || self.launcher.file_name() != Some(EXE.as_ref())
        {
            return Err("Choose the original launcher in Settings.".into());
        }
        if !self
            .launcher
            .with_file_name("data")
            .join("schemas_174.json")
            .is_file()
        {
            return Err("The launcher needs its original data folder beside it.".into());
        }
        if !self.steam.as_os_str().is_empty() && !self.steam.is_absolute() {
            return Err(
                "Choose an absolute Steam or Proton folder, or clear the optional field.".into(),
            );
        }
        Ok(())
    }
    pub fn game_path(&self) -> String {
        format!("Z:{}", self.game.to_string_lossy().replace('/', "\\"))
    }
    fn command(&self) -> Command {
        let proton = self.proton();
        let mut c = Command::new(proton.join("proton"));
        let steam = if self.steam == proton || proton == crate::provision::managed(&state()) {
            if let Some(dir) = proton
                .parent()
                .filter(|p| p.ends_with("compatibilitytools.d"))
                .and_then(Path::parent)
            {
                dir.to_owned()
            } else {
                detected_steam(&home(), &data_home())
            }
        } else {
            self.steam.clone()
        };
        c.current_dir(self.launcher.parent().unwrap())
            .env("STEAM_COMPAT_DATA_PATH", state().join("compat"))
            .env("STEAM_COMPAT_CLIENT_INSTALL_PATH", steam)
            .env("STEAM_COMPAT_INSTALL_PATH", self.launcher.parent().unwrap())
            .env("SteamAppId", "0")
            .env("SteamGameId", "0")
            .env("PROTON_USE_XALIA", "0")
            .env("PROTONFIXES_DISABLE_UPSCALERS", "1")
            .env("PYTHONDONTWRITEBYTECODE", "1")
            .env_remove("WINEPREFIX")
            .env_remove("PROTON_USE_WINED3D")
            .env_remove("PROTON_LOG")
            .env_remove("WINEDLLOVERRIDES")
            .env_remove("STEAM_COMPAT_CONFIG")
            .env_remove("PROTONPATH")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        let wayland = if env::var_os("DISPLAY").is_some() {
            "0"
        } else {
            "1"
        };
        c.env("PROTON_ENABLE_WAYLAND", wayland)
            .env("PROTON_USE_WAYLAND", wayland);
        c
    }
    pub fn launch(&self, tx: &Sender<Status>, permit_download: bool) -> Result<(), String> {
        self.check()?;
        ensure_state().map_err(problem)?;
        let root = state().join("compat");
        fs::create_dir_all(&root).map_err(problem)?;
        let lock = File::options()
            .create(true)
            .write(true)
            .truncate(false)
            .open(state().join("running"))
            .map_err(problem)?;
        lock.try_lock()
            .map_err(|_| "A session is already running. Close that launcher first.".to_owned())?;
        if self.needs_runtime() {
            if !permit_download {
                return Err("GE-Proton 11-19 is missing. Open Launchpad and choose Install & launch, or run --launch --install-runtime to approve the download.".into());
            }
            crate::provision::ensure(&state(), tx)?;
            let _ = tx.send(Status::Preparing);
        }
        let dll = mouse_edition(fs::read(self.proton().join(DLL)).map_err(problem)?)?;
        let system = root.join("pfx/drive_c/windows/system32");
        let user = system.join("user32.dll");
        if !user.is_file() || !root.join("version").exists() {
            let status = self
                .command()
                .arg("getcompatpath")
                .arg(&self.launcher)
                .status()
                .map_err(problem)?;
            if !status.success() || !user.is_file() {
                return Err("Proton could not prepare its private Windows folder. Check free disk space and the Steam folder.".into());
            }
        }
        if !system
            .canonicalize()
            .map_err(problem)?
            .starts_with(root.canonicalize().map_err(problem)?)
        {
            return Err("The Windows system folder is outside this session.".into());
        }
        for (path, bytes) in [(system.join("padmouse.dll"), MOUSE), (user, &dll[..])] {
            if path.is_symlink() || fs::read(&path).ok().as_deref() != Some(bytes) {
                atomic(&path, bytes).map_err(problem)?;
            }
        }
        let _ = tx.send(Status::Opening);
        let mut process = self
            .command()
            .env("WINEDLLOVERRIDES", "user32=n,b")
            .arg("waitforexitandrun")
            .arg(&self.launcher)
            .spawn()
            .map_err(problem)?;
        for _ in 0..20 {
            if process.try_wait().map_err(problem)?.is_some() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        if process.try_wait().map_err(problem)?.is_none() {
            let _ = tx.send(Status::Running);
        }
        let status = process.wait().map_err(problem)?;
        if !status.success() {
            return Err(format!(
                "Proton stopped ({status}). Check the launcher and Steam folders in Settings."
            ));
        }
        Ok(())
    }
}
fn problem(e: io::Error) -> String {
    format!("Session error — {e}")
}

// This layout is specific to GE 11-19. Verify the entire in-memory input
// before using its export and section offsets. Do not guess on other versions.
pub fn verify_build(b: &[u8]) -> Result<(), String> {
    let mut sum = Command::new("sha256sum")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(problem)?;
    sum.stdin.take().unwrap().write_all(b).map_err(problem)?;
    let hash = sum.wait_with_output().map_err(problem)?;
    if !hash.status.success() || !hash.stdout.starts_with(BUILD.as_bytes()) {
        return Err(
            "This build does not match GE-Proton 11-19 for x86_64. Choose that exact release in Settings."
                .into(),
        );
    }
    Ok(())
}
fn mouse_edition(mut b: Vec<u8>) -> Result<Vec<u8>, String> {
    verify_build(&b)?;
    // Mark the private library as a native build so Wine uses this file.
    // Extend .edata with one standard forwarded export, leaving code intact.
    b[64..80].copy_from_slice(b"Wine mouse build");
    let name = b"padmouse.MouseInfo\0";
    let end = 0xd8224;
    b[end..end + name.len()].copy_from_slice(name);
    let size = (0x6224 + name.len()) as u32;
    for (off, val) in [
        (0x10c, size),
        (0x2a8, size),
        (0xd2028 + 364 * 4, end as u32),
    ] {
        b[off..off + 4].copy_from_slice(&val.to_le_bytes());
    }
    Ok(b)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn detects_versioned_folder_and_flatpak() {
        let temp = Path::new(ROOT)
            .join("target")
            .join(format!("demo home {}", std::process::id()));
        let install = temp.join("Games/OpenWatch/v0.0.27/openwatch-launcher-v0.0.27/windows-gui");
        let steam = temp.join(".var/app/com.valvesoftware.Steam/.local/share/Steam");
        let ge = steam.join("compatibilitytools.d/GE-Proton11-19");
        for f in [
            install.join(EXE),
            install.join("data/schemas_174.json"),
            ge.join("proton"),
            ge.join(DLL),
        ] {
            fs::create_dir_all(f.parent().unwrap()).unwrap();
            fs::write(f, b"").unwrap();
        }
        let mut opts = discover(&temp, &temp.join("custom data"), &temp);
        assert_eq!(opts.launcher, install.join(EXE));
        assert_eq!(opts.steam, steam);
        assert_eq!(opts.proton(), ge);
        opts.steam = ge;
        assert!(opts.check().is_ok());
        assert!(opts
            .command()
            .get_envs()
            .any(|(k, v)| k == "STEAM_COMPAT_CLIENT_INSTALL_PATH" && v == Some(steam.as_os_str())));
        fs::remove_dir_all(temp).unwrap();
    }
    #[test]
    fn wrong_build_stops() {
        assert!(mouse_edition(vec![0; 80]).is_err())
    }
    #[test]
    fn paths_with_spaces() {
        let s = Setup {
            game: "/folder one/game.exe".into(),
            ..Default::default()
        };
        assert_eq!(s.game_path(), r"Z:\folder one\game.exe");
    }
    #[test]
    fn never_follows_runtime_link() {
        use std::os::unix::fs::symlink;
        let dir = Path::new(ROOT)
            .join("target")
            .join(format!("test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let src = dir.join("source");
        let dst = dir.join("dest");
        fs::write(&src, b"original").unwrap();
        symlink(&src, &dst).unwrap();
        atomic(&dst, b"private").unwrap();
        assert_eq!(fs::read(&src).unwrap(), b"original");
        assert_eq!(fs::read(&dst).unwrap(), b"private");
        fs::remove_dir_all(dir).unwrap()
    }
}
