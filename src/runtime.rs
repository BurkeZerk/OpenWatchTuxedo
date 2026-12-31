use serde::{Deserialize, Serialize};
use std::{
    env,
    fs::{self, File},
    io::{self, Write},
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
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
            if root.join("Cargo.toml").is_file() && root.join("target/debug/tuxedo") == exe {
                return root.join(".session");
            }
        }
    }
    // Keep the lock, settings, managed runtime and both prefixes together
    // throughout the process, even while the first prefix is being created.
    static ROOT_DIR: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    ROOT_DIR.get_or_init(|| user_state(&data_home())).clone()
}
fn user_state(data: &Path) -> PathBuf {
    let current = data.join("openwatch-tuxedo");
    let legacy = data.join("launchpad-proton");
    let populated = |root: &Path| {
        root.join("settings.json").is_file()
            || [Backend::Umu, Backend::Direct]
                .iter()
                .any(|b| root.join(b.folder()).is_dir())
            || crate::provision::installed(&crate::provision::managed(root))
            || fs::read_dir(root)
                .into_iter()
                .flatten()
                .flatten()
                .any(|dir| {
                    dir.file_name().as_encoded_bytes().starts_with(b"compat-")
                        && dir.path().is_dir()
                })
    };
    if !populated(&current) && populated(&legacy) {
        legacy
    } else {
        current
    }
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
// Steam stores Valve tools in libraries and custom builds beside the client.
// Enumerate only immediate tool directories, never Wine prefixes or game trees.
fn candidates(roots: &[PathBuf]) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    let mut libraries = roots.to_vec();
    for root in roots {
        if let Ok(vdf) = fs::read_to_string(root.join("steamapps/libraryfolders.vdf")) {
            for line in vdf.lines() {
                if let Some(value) = line.trim().strip_prefix("\"path\"") {
                    if let Some(path) = value
                        .trim()
                        .strip_prefix('"')
                        .and_then(|v| v.strip_suffix('"'))
                    {
                        let path = PathBuf::from(path.replace("\\\\", "\\"));
                        if path.is_absolute() {
                            libraries.push(path);
                        }
                    }
                }
            }
        }
    }
    let mut seen = std::collections::HashSet::new();
    for base in libraries {
        for dir in ["compatibilitytools.d", "steamapps/common"] {
            for entry in fs::read_dir(base.join(dir)).into_iter().flatten().flatten() {
                let path = entry.path();
                let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
                if (name.starts_with("proton") || name.starts_with("ge-proton"))
                    && crate::provision::installed(&path)
                    && path.canonicalize().is_ok_and(|p| seen.insert(p))
                {
                    paths.push(path);
                }
            }
        }
    }
    paths.sort_by_key(|path| {
        let name = path.file_name().unwrap().to_string_lossy();
        let rank = if name == GE || name == "GE-Proton11-19" {
            0
        } else if name.starts_with("Proton ") && !name.contains("Experimental") {
            1
        } else {
            2
        };
        (rank, path.to_owned())
    });
    paths
}
pub fn runtimes() -> Vec<PathBuf> {
    candidates(&steam_roots(&home(), &data_home()))
}

fn default_selection(home: &Path, data: &Path) -> PathBuf {
    let steam = detected_steam(home, data);
    if crate::provision::installed(&ge_folder(&steam)) {
        return steam;
    }
    if crate::provision::installed(&crate::provision::managed(&user_state(data))) {
        return PathBuf::new();
    }
    candidates(&steam_roots(home, data))
        .into_iter()
        .next()
        .unwrap_or_default()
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
        steam: default_selection(home, data),
        backend: Backend::default(),
    }
}
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Backend {
    #[default]
    Umu,
    Direct,
}
impl Backend {
    pub fn name(self) -> &'static str {
        match self {
            Self::Umu => "UMU",
            Self::Direct => "Direct Proton",
        }
    }
    fn folder(self) -> &'static str {
        match self {
            // Keep the previously working prefix intact. A backend switch
            // must not silently migrate account data or Wine configuration.
            Self::Umu => "compat-umu",
            Self::Direct => "compat",
        }
    }
    fn check(self) -> Result<(), String> {
        if self == Self::Umu && !umu_available() {
            return Err("UMU is not installed. Install umu-launcher for your Linux distribution, or explicitly select Direct Proton in Settings.".into());
        }
        Ok(())
    }
}
pub fn umu_available() -> bool {
    env::var_os("PATH").is_some_and(|paths| {
        env::split_paths(&paths).any(|p| {
            fs::metadata(p.join("umu-run"))
                .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        })
    })
}
#[derive(Clone, Copy)]
enum Phase {
    Prepare,
    Launch,
    NativeLaunch,
}
impl Phase {
    fn verb(self) -> &'static str {
        match self {
            Self::Prepare => "getcompatpath",
            Self::Launch | Self::NativeLaunch => "waitforexitandrun",
        }
    }
}

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Setup {
    pub launcher: PathBuf,
    pub game: PathBuf,
    pub steam: PathBuf,
    #[serde(default)]
    pub backend: Backend,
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
    Runtime(String, bool),
    Preparing,
    Downloading(u64),
    Verifying,
    Extracting,
    InitializingUmu,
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
        let managed = crate::provision::managed(&state());
        if self.steam.as_os_str().is_empty() {
            return managed;
        }
        if crate::provision::installed(&self.steam) {
            return self.steam.clone();
        }
        // Alpha 1 stored a Steam client directory or an exact tool path.
        let ge = ge_folder(&self.steam);
        if crate::provision::installed(&ge) {
            return ge;
        }
        if self.steam == data_home().join("Steam")
            || self.steam.join("steamapps").is_dir()
            || self.steam.join("compatibilitytools.d").is_dir()
        {
            if !crate::provision::installed(&managed) {
                if let Some(path) = candidates(std::slice::from_ref(&self.steam))
                    .into_iter()
                    .next()
                {
                    return path;
                }
            }
            return managed;
        }
        self.steam.clone()
    }
    pub fn needs_runtime(&self) -> bool {
        !crate::provision::installed(&self.proton())
    }
    pub fn support(&self) -> Result<crate::pe::Support, String> {
        let path = self.proton();
        let dll = read_dll(&path)?;
        crate::pe::inspect(&dll).map_err(unsupported)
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
        let tool = self.proton();
        if !crate::provision::installed(&tool) && tool != crate::provision::managed(&state()) {
            return Err("Selected Proton folder is missing or incomplete. Choose another runtime or the managed fallback in Settings.".into());
        }
        self.backend.check()
    }
    pub fn game_path(&self) -> String {
        format!("Z:{}", self.game.to_string_lossy().replace('/', "\\"))
    }
    fn command(&self, root: &Path, proton: &Path, phase: Phase) -> Command {
        let mut c = match self.backend {
            Backend::Umu => {
                let mut c = Command::new("umu-run");
                // UMU expects the compatibility data root as WINEPREFIX.
                // In a new UMU prefix, pfx may be a symlink back to this root.
                c.env("WINEPREFIX", root)
                    .env("PROTONPATH", proton)
                    .env("GAMEID", "0")
                    .env("PROTON_VERB", phase.verb())
                    .env("PROTONFIXES_DISABLE", "1")
                    .env_remove("STORE")
                    .env_remove("UMU_NO_RUNTIME")
                    .env_remove("UMU_NO_PROTON")
                    .env_remove("UMU_CONTAINER_NSENTER")
                    .env_remove("RUNTIMEPATH")
                    .env_remove("STEAM_COMPAT_DATA_PATH")
                    .env_remove("STEAM_COMPAT_CLIENT_INSTALL_PATH")
                    .env_remove("STEAM_COMPAT_TOOL_PATHS")
                    .env_remove("STEAM_COMPAT_MOUNTS")
                    .env_remove("STEAM_COMPAT_SHADER_PATH")
                    .env_remove("STEAM_COMPAT_APP_ID")
                    .env_remove("STEAM_COMPAT_LAUNCHER_SERVICE")
                    .env_remove("SteamAppId")
                    .env_remove("SteamGameId");
                // Preparation already let UMU check/install its runtime.
                // Do not check for another runtime update between patch and launch.
                if !matches!(phase, Phase::Prepare) {
                    c.env("UMU_RUNTIME_UPDATE", "0");
                }
                c
            }
            Backend::Direct => {
                let mut c = Command::new(proton.join("proton"));
                let steam = self
                    .proton()
                    .parent()
                    .and_then(|dir| {
                        if dir.ends_with("compatibilitytools.d") {
                            dir.parent()
                        } else if dir.ends_with("steamapps/common") {
                            dir.parent()?.parent()
                        } else {
                            None
                        }
                    })
                    .map(Path::to_owned)
                    .unwrap_or_else(|| detected_steam(&home(), &data_home()));
                c.env("STEAM_COMPAT_DATA_PATH", root)
                    .env("STEAM_COMPAT_CLIENT_INSTALL_PATH", steam)
                    .env("SteamAppId", "0")
                    .env("SteamGameId", "0")
                    .env_remove("WINEPREFIX")
                    .env_remove("PROTONPATH")
                    .env_remove("PROTON_VERB")
                    .arg(phase.verb());
                c
            }
        };
        c.current_dir(self.launcher.parent().unwrap())
            .env("STEAM_COMPAT_INSTALL_PATH", self.launcher.parent().unwrap())
            .env("PROTON_USE_XALIA", "0")
            .env("PROTONFIXES_DISABLE_UPSCALERS", "1")
            .env("PYTHONDONTWRITEBYTECODE", "1")
            .env_remove("PROTON_USE_WINED3D")
            .env_remove("PROTON_LOG")
            .env_remove("UMU_LOG")
            .env_remove("WINEDLLOVERRIDES")
            .env_remove("STEAM_COMPAT_CONFIG")
            .env_remove("PROTON_DLL_COPY")
            .stdin(Stdio::null())
            .arg(&self.launcher);
        let wayland = if env::var_os("DISPLAY").is_some() {
            "0"
        } else {
            "1"
        };
        c.env("PROTON_ENABLE_WAYLAND", wayland)
            .env("PROTON_USE_WAYLAND", wayland);
        if matches!(phase, Phase::Launch) {
            c.env("WINEDLLOVERRIDES", "user32=n,b");
        }
        c
    }
    pub fn launch(&self, tx: &Sender<Status>, permit_download: bool) -> Result<(), String> {
        self.check()?;
        ensure_state().map_err(problem)?;
        let data = state();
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
                return Err("No Proton selected. The managed GE-Proton 11-19 fallback is missing. Open Tuxedo and choose Install & launch, or run --launch --install-runtime to approve the download.".into());
            }
            crate::provision::ensure(&state(), tx)?;
            let _ = tx.send(Status::Preparing);
        }
        let proton = self.proton().canonicalize().map_err(problem)?;
        let dll = read_dll(&proton)?;
        let original = digest(&dll)?;
        if proton
            == crate::provision::managed(&data)
                .canonicalize()
                .unwrap_or_default()
        {
            verify_build(&dll)?;
        }
        let patch = crate::pe::prepare(dll).map_err(unsupported)?;
        let folder = prefix_name(self.backend, &proton, &original)?;
        let root = data.join(&folder);
        if root.is_symlink() {
            return Err("Refusing a linked compatibility root.".into());
        }
        fs::create_dir_all(&root).map_err(problem)?;
        within(&root, &data)?;
        let _ = tx.send(Status::Runtime(folder.clone(), patch.is_some()));
        let system = root.join("pfx/drive_c/windows/system32");
        // Validate existing path components before handing the prefix to Proton.
        for dir in system.ancestors().take_while(|path| *path != root) {
            if dir.exists() || dir.is_symlink() {
                within(dir, &root)?;
            }
        }
        let runner = launch_tool(&proton, &root)?;
        let user = system.join("user32.dll");
        let (log, log_path) = session_log(&root)?;
        // Always prepare using UMU itself before applying the shim. This
        // ensures any runtime/prefix update happens before patching user32.
        if self.backend == Backend::Umu || !user.is_file() || !root.join("version").exists() {
            if self.backend == Backend::Umu {
                let _ = tx.send(Status::InitializingUmu);
            }
            let status = capture(self.command(&root, &runner, Phase::Prepare), &log)?
                .status()
                .map_err(|e| format!("Could not start {}: {e}", self.backend.name()))?;
            if !status.success() || !user.is_file() || !root.join("version").is_file() {
                return Err(format!("{} could not prepare the private Windows folder ({status}). See {}. Check UMU, connectivity and free disk space.", self.backend.name(), log_path.display()));
            }
        }
        within(&system, &root)?;
        // Refuse an in-place update during container startup, or a prefix
        // belonging to another build. Never overwrite an unrelated DLL.
        let source = read_dll(&proton)?;
        if digest(&source)? != original || prefix_name(self.backend, &proton, &original)? != folder
        {
            return Err(
                "Proton changed during preparation. Retry after the update finishes.".into(),
            );
        }
        if !user.is_file() || user.metadata().map_err(problem)?.len() != source.len() as u64 {
            return Err("The runtime prepared an unexpected user32.dll. No shim applied.".into());
        }
        let installed = fs::read(&user).map_err(problem)?;
        let helper = system.join("padmouse.dll");
        if let Some(ref dll) = patch {
            if installed != source && installed != *dll {
                return Err(
                    "The prefix contains an unexpected user32.dll. It was left unchanged.".into(),
                );
            }
            if helper.is_symlink() {
                return Err("Refusing a linked padmouse.dll.".into());
            }
            if helper.exists() {
                let previous = fs::read(&helper).map_err(problem)?;
                if previous != MOUSE {
                    // Only upgrade our own alpha 1 or verified pre-alpha
                    // helpers in place. Older linkers varied the image base.
                    if !matches!(
                        digest(&previous)?.as_str(),
                        "b9f278096da648b3502b6890da4504a75109ada22e21ea9f7c2900501d52862f"
                            | "e3509cad185d8a5f88ded3bf432b5c9ccf36759db3880d84bf09e955e2a8dba0"
                            | "b8eaff9ba89fdc06f43b8f7555086f4324779ceaac9ae98e902fb2a02ffc7973"
                    ) {
                        return Err(
                            "The prefix contains an unknown padmouse.dll. It was left unchanged."
                                .into(),
                        );
                    }
                    atomic(&helper, MOUSE).map_err(problem)?;
                }
            } else {
                atomic(&helper, MOUSE).map_err(problem)?;
            }
            if user.is_symlink() || installed != *dll {
                atomic(&user, dll).map_err(problem)?;
            }
        } else if installed != source || helper.exists() {
            return Err("The native prefix contains unexpected pointer libraries.".into());
        }
        let _ = tx.send(Status::Opening);
        let mut process = capture(
            self.command(
                &root,
                &runner,
                if patch.is_some() {
                    Phase::Launch
                } else {
                    Phase::NativeLaunch
                },
            ),
            &log,
        )?
        .spawn()
        .map_err(|e| format!("Could not start {}: {e}", self.backend.name()))?;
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
                "{} stopped ({status}). See {} for diagnostics.",
                self.backend.name(),
                log_path.display()
            ));
        }
        Ok(())
    }
}
// Valve's steampipe startup normally opens <tool>/dist.lock for writing
// even on a fully prepared install. Expose the same files from a private
// directory without the maintenance inputs. Never run Steam repair here.
fn launch_tool(tool: &Path, root: &Path) -> Result<PathBuf, String> {
    if tool.join("files/share").is_dir() && !tool.join("files/share/default_pfx").is_dir() {
        return Err("Proton has no default prefix. Finish its installation in Steam first.".into());
    }
    let fixups = tool.join("steampipe_fixups.json");
    if !fixups.exists() && !tool.join("dist").exists() {
        return Ok(tool.to_owned());
    }
    if fixups.exists() {
        let stamp = fs::read_to_string(tool.join("files/steampipe_fixups_mtime"))
            .ok()
            .and_then(|s| s.trim().parse::<f64>().ok());
        let mtime = fixups
            .metadata()
            .and_then(|m| m.modified())
            .map_err(problem)?
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|_| "Invalid Steam timestamp")?
            .as_secs_f64();
        if !stamp.is_some_and(|t| (t - mtime).abs() < 0.000001) {
            return Err("Proton needs Steam setup. Run this build in Steam first.".into());
        }
    }
    let view = root.join("tuxedo-tool");
    if view.is_symlink() {
        return Err("Refusing a linked runtime directory.".into());
    }
    if !view.exists() {
        fs::create_dir(&view).map_err(problem)?;
    }
    within(&view, root)?;
    for entry in fs::read_dir(tool).map_err(problem)? {
        let entry = entry.map_err(problem)?;
        let name = entry.file_name();
        if matches!(
            name.to_str(),
            Some("dist" | "dist.lock" | "steampipe_fixups.json" | "__pycache__")
        ) {
            continue;
        }
        let link = view.join(name);
        if link.is_symlink() {
            if fs::read_link(&link).map_err(problem)? != entry.path() {
                return Err("Unexpected runtime link in prefix.".into());
            }
        } else {
            std::os::unix::fs::symlink(entry.path(), link).map_err(problem)?;
        }
    }
    for path in ["dist", "dist.lock", "steampipe_fixups.json"] {
        if fs::symlink_metadata(view.join(path)).is_ok() {
            return Err("Unexpected Steam maintenance file in private tool directory.".into());
        }
    }
    Ok(view)
}

fn within(path: &Path, root: &Path) -> Result<(), String> {
    if !path
        .canonicalize()
        .map_err(problem)?
        .starts_with(root.canonicalize().map_err(problem)?)
    {
        return Err("A private session path points outside Tuxedo's data directory.".into());
    }
    Ok(())
}
fn session_log(root: &Path) -> Result<(File, PathBuf), String> {
    // A fresh private log per backend: no writing through an existing symlink,
    // no accumulating per-run logs, and no verbose environment dump.
    let path = root.join("session.log");
    let tmp = root.join(format!(".session-log-{}", std::process::id()));
    let log = File::options()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&tmp)
        .map_err(problem)?;
    if let Err(e) = fs::rename(&tmp, &path) {
        let _ = fs::remove_file(&tmp);
        return Err(problem(e));
    }
    Ok((log, path))
}
fn capture(mut command: Command, log: &File) -> Result<Command, String> {
    command
        .stdout(Stdio::from(log.try_clone().map_err(problem)?))
        .stderr(Stdio::from(log.try_clone().map_err(problem)?));
    Ok(command)
}
fn problem(e: io::Error) -> String {
    format!("Session error — {e}")
}

fn unsupported(reason: &str) -> String {
    format!("{reason}. Select another Proton build or the managed GE fallback in Settings.")
}
fn read_dll(tool: &Path) -> Result<Vec<u8>, String> {
    let path = tool.join(DLL);
    let meta = fs::metadata(&path).map_err(problem)?;
    if !meta.is_file() || meta.len() > 64 * 1024 * 1024 {
        return Err(unsupported("Invalid user32.dll file"));
    }
    fs::read(path).map_err(problem)
}
fn digest(b: &[u8]) -> Result<String, String> {
    let mut sum = Command::new("sha256sum")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(problem)?;
    sum.stdin.take().unwrap().write_all(b).map_err(problem)?;
    let hash = sum.wait_with_output().map_err(problem)?;
    if !hash.status.success()
        || hash.stdout.len() < 64
        || !hash.stdout[..64].iter().all(u8::is_ascii_hexdigit)
    {
        return Err("Could not calculate runtime identity.".into());
    }
    Ok(String::from_utf8(hash.stdout[..64].to_vec()).unwrap())
}
// This pin applies to the managed download only.
pub fn verify_build(b: &[u8]) -> Result<(), String> {
    if digest(b)? != BUILD {
        return Err("Managed GE-Proton 11-19 failed DLL verification.".into());
    }
    Ok(())
}
fn prefix_name(backend: Backend, tool: &Path, dll_hash: &str) -> Result<String, String> {
    let script = digest(&fs::read(tool.join("proton")).map_err(problem)?)?;
    // Preserve the original GE session for both Steam and managed installs.
    if dll_hash == BUILD
        && script == "6bc4ef96a6e3ea6354af6f81ea86483a488e4dcfef0069010497216d33f10184"
    {
        return Ok(backend.folder().into());
    }
    let version = match fs::read(tool.join("version")) {
        Ok(v) => v,
        Err(e) if e.kind() == io::ErrorKind::NotFound => Vec::new(),
        Err(e) => return Err(problem(e)),
    };
    let key = digest(
        &[
            tool.as_os_str().as_encoded_bytes(),
            b"\0",
            script.as_bytes(),
            dll_hash.as_bytes(),
            &version,
        ]
        .concat(),
    )?;
    Ok(format!("{}-{}", backend.folder(), &key[..24]))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn existing_user_state_is_reused_in_place() {
        let data = Path::new(ROOT)
            .join("target")
            .join(format!("state-{}", std::process::id()));
        let current = data.join("openwatch-tuxedo");
        let legacy = data.join("launchpad-proton");
        fs::create_dir_all(&legacy).unwrap();
        assert_eq!(user_state(&data), current);
        fs::create_dir(&current).unwrap();
        for prefix in ["compat", "compat-umu"] {
            fs::create_dir(legacy.join(prefix)).unwrap();
            assert_eq!(user_state(&data), legacy);
            fs::remove_dir(legacy.join(prefix)).unwrap();
        }
        fs::write(legacy.join("settings.json"), b"{}").unwrap();
        assert_eq!(user_state(&data), legacy);
        fs::write(current.join("settings.json"), b"{}").unwrap();
        assert_eq!(user_state(&data), current);
        fs::remove_dir_all(data).unwrap();
    }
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
        opts.steam = ge.clone();
        opts.backend = Backend::Direct;
        assert!(opts.check().is_ok());
        assert!(opts
            .command(&temp.join("compat"), &ge, Phase::Launch)
            .get_envs()
            .any(|(k, v)| k == "STEAM_COMPAT_CLIENT_INSTALL_PATH" && v == Some(steam.as_os_str())));
        fs::remove_dir_all(temp).unwrap();
    }
    #[test]
    fn umu_contract_passes_absolute_paths_and_correct_verbs() {
        use std::ffi::OsStr;
        let setup = Setup {
            launcher: "/path with spaces/OpenWatchLauncher.exe".into(),
            game: PathBuf::new(),
            steam: PathBuf::new(),
            backend: Backend::Umu,
        };
        let root = Path::new("/private data/compat-umu");
        let proton = Path::new("/GE-Proton11-19-x86_64");
        for phase in [Phase::Prepare, Phase::Launch, Phase::NativeLaunch] {
            let c = setup.command(root, proton, phase);
            assert_eq!(c.get_program(), OsStr::new("umu-run"));
            assert_eq!(
                c.get_args().collect::<Vec<_>>(),
                [setup.launcher.as_os_str()]
            );
            assert_eq!(c.get_current_dir(), setup.launcher.parent());
            let env: std::collections::HashMap<_, _> = c.get_envs().collect();
            assert_eq!(env[OsStr::new("PROTONPATH")], Some(proton.as_os_str()));
            assert_eq!(env[OsStr::new("WINEPREFIX")], Some(root.as_os_str()));
            assert_eq!(
                env[OsStr::new("PROTON_VERB")],
                Some(OsStr::new(phase.verb()))
            );
            for removed in [
                "UMU_NO_RUNTIME",
                "UMU_NO_PROTON",
                "STEAM_COMPAT_DATA_PATH",
                "STEAM_COMPAT_CLIENT_INSTALL_PATH",
            ] {
                assert_eq!(env[OsStr::new(removed)], None);
            }
            assert_eq!(
                env[OsStr::new("WINEDLLOVERRIDES")],
                if matches!(phase, Phase::Launch) {
                    Some(OsStr::new("user32=n,b"))
                } else {
                    None
                }
            );
        }
    }
    #[test]
    fn old_settings_default_to_umu_without_migrating_direct_prefix() {
        let settings: Setup = serde_json::from_str(
            r#"{"launcher":"/game/OpenWatchLauncher.exe","game":"","steam":"/Steam"}"#,
        )
        .unwrap();
        assert_eq!(settings.backend, Backend::Umu);
        assert_eq!(Backend::Umu.folder(), "compat-umu");
        assert_eq!(Backend::Direct.folder(), "compat");
    }
    #[test]
    fn discovers_multiple_steam_libraries_and_deduplicates_aliases() {
        let base = Path::new(ROOT)
            .join("target")
            .join(format!("libraries-{}", std::process::id()));
        let root = base.join("Steam");
        let secondary = base.join("Other drive");
        let custom = root.join("compatibilitytools.d");
        let stable = root.join("steamapps/common/Proton 11.0");
        let tools = [
            stable.clone(),
            secondary.join("steamapps/common/Proton - Experimental"),
            custom.join("GE-Proton11-19"),
            custom.join("Proton-CachyOS Latest"),
        ];
        for tool in &tools {
            fs::create_dir_all(tool.join(DLL).parent().unwrap()).unwrap();
            fs::write(tool.join("proton"), b"script").unwrap();
            fs::write(tool.join(DLL), b"dll").unwrap();
        }
        fs::write(
            root.join("steamapps/libraryfolders.vdf"),
            format!("   \"path\"  \"{}\"\n", secondary.display()),
        )
        .unwrap();
        std::os::unix::fs::symlink(&stable, custom.join("Proton Alias")).unwrap();
        fs::create_dir(custom.join("Proton Incomplete")).unwrap();
        let found = candidates(&[root.clone(), root]);
        assert_eq!(found.len(), 4);
        for tool in tools {
            assert!(found
                .iter()
                .any(|path| path.canonicalize().unwrap() == tool.canonicalize().unwrap()));
        }
        fs::remove_dir_all(base).unwrap();
    }
    #[test]
    fn runtime_updates_and_backend_changes_use_distinct_prefixes() {
        let base = Path::new(ROOT)
            .join("target")
            .join(format!("prefixes-{}", std::process::id()));
        fs::create_dir_all(&base).unwrap();
        fs::write(base.join("proton"), b"runner").unwrap();
        let name = |backend, hash| prefix_name(backend, &base, hash).unwrap();
        let initial = name(Backend::Umu, "old");
        assert_ne!(name(Backend::Direct, "old"), initial);
        assert_ne!(name(Backend::Umu, "updated"), initial);
        fs::write(base.join("version"), b"new").unwrap();
        assert_ne!(name(Backend::Umu, "old"), initial);
        fs::write(base.join("version"), b"").unwrap();
        assert_eq!(name(Backend::Umu, "old"), initial);
        fs::remove_dir_all(base).unwrap();
    }
    #[test]
    fn wrong_build_stops() {
        assert!(crate::pe::prepare(vec![0; 80]).is_err());
        assert!(verify_build(&[0; 80]).is_err())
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
