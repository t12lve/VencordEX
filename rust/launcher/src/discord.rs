//! Détection des installations Discord, état du patch Vencord et processus Discord.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::version::{Version, parse_version};

pub const CHANNELS: [&str; 4] = [
    "Discord",
    "DiscordCanary",
    "DiscordPTB",
    "DiscordDevelopment",
];

#[derive(Clone, Debug)]
pub struct AppInstall {
    pub dir: PathBuf,
    pub version: Version,
    /// Nom du dossier sans le préfixe `app-` (par ex. `1.0.9275`).
    pub version_name: String,
}

impl AppInstall {
    pub fn resources_dir(&self) -> PathBuf {
        self.dir.join("resources")
    }
}

/// Dernière version Discord installée dans `discord_dir` (`app-*` la plus récente).
pub fn latest_app_dir(discord_dir: &Path) -> Option<AppInstall> {
    let entries = fs::read_dir(discord_dir).ok()?;
    let mut best: Option<AppInstall> = None;
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let Some(rest) = name.strip_prefix("app-") else {
            continue;
        };
        let Some(version) = parse_version(rest) else {
            continue;
        };
        if best.as_ref().is_none_or(|b| version > b.version) {
            best = Some(AppInstall {
                dir: entry.path(),
                version,
                version_name: rest.to_owned(),
            });
        }
    }
    best
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PatchState {
    pub app_asar_exists: bool,
    pub patched_file_exists: bool,
    pub patched_size: u64,
    pub needs_patch: bool,
    pub patched: bool,
    pub openasar: bool,
}

/// État des fichiers de `resources` pour une version Discord donnée.
pub fn patch_state(app_dir: &Path) -> PatchState {
    let resources = app_dir.join("resources");
    let app_asar = resources.join("app.asar");
    let patched_file = resources.join("_app.asar");

    let app_asar_meta = fs::metadata(&app_asar).ok();
    let patched_meta = fs::metadata(&patched_file).ok();

    let app_asar_exists = app_asar_meta.is_some();
    let app_asar_len = app_asar_meta.as_ref().map(|m| m.len()).unwrap_or(0);
    let patched_file_exists = patched_meta.is_some();
    let patched_size = patched_meta.as_ref().map(|m| m.len()).unwrap_or(0);

    // Même logique que la version C# : app.asar présent sans _app.asar, vide, ou tronqué.
    let needs_patch = app_asar_exists
        && ((app_asar_exists && !patched_file_exists)
            || app_asar_len == 0
            || (app_asar_len < 1024 && !patched_file_exists));

    PatchState {
        app_asar_exists,
        patched_file_exists,
        patched_size,
        needs_patch,
        patched: patched_file_exists,
        openasar: patched_file_exists && patched_size < 1_000_000,
    }
}

fn write_marker(dir: &Path) {
    if fs::create_dir_all(dir).is_err() {
        return;
    }
    let marker = dir.join(".first-run");
    if !marker.exists() {
        let _ = fs::write(marker, "true");
    }
}

/// Crée le marqueur `.first-run` pour toutes les versions Discord connues.
/// Il évite le panic Rust de l'updater Discord (`EnvironmentNotInitialized`).
pub fn ensure_first_run_markers(
    local_app_data: &Path,
    app_data: &Path,
    latest_app: Option<&AppInstall>,
) {
    for channel in CHANNELS {
        let chan_local = local_app_data.join(channel);
        let chan_data = app_data.join(channel.to_ascii_lowercase());

        if chan_local.is_dir()
            && let Ok(entries) = fs::read_dir(&chan_local)
        {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().into_owned();
                let Some(ver) = name.strip_prefix("app-") else {
                    continue;
                };
                if ver.is_empty() {
                    continue;
                }
                if entry.path().is_dir() {
                    write_marker(&chan_data.join(ver));
                }
            }
        }

        if chan_data.is_dir()
            && let Ok(entries) = fs::read_dir(&chan_data)
        {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().into_owned();
                if parse_version(&name).is_some() && entry.path().is_dir() {
                    write_marker(&entry.path());
                }
            }
        }
    }

    if let Some(app) = latest_app {
        write_marker(&app_data.join("discord").join(&app.version_name));
    }
}

fn is_discord_exe(name: &str) -> bool {
    name.eq_ignore_ascii_case("Discord.exe")
}

/// PIDs des processus `Discord.exe` en cours.
pub fn discord_pids() -> Vec<u32> {
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
        use windows_sys::Win32::System::Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
            TH32CS_SNAPPROCESS,
        };
        let mut pids = Vec::new();
        unsafe {
            let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if snapshot == INVALID_HANDLE_VALUE || snapshot.is_null() {
                return pids;
            }
            let mut entry: PROCESSENTRY32W = std::mem::zeroed();
            entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
            let mut ok = Process32FirstW(snapshot, &mut entry);
            while ok != 0 {
                let name = crate::sys::wide_ptr_to_string(entry.szExeFile.as_ptr());
                if is_discord_exe(&name) {
                    pids.push(entry.th32ProcessID);
                }
                ok = Process32NextW(snapshot, &mut entry);
            }
            CloseHandle(snapshot);
        }
        pids
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

pub fn is_discord_running() -> bool {
    !discord_pids().is_empty()
}

/// Ferme proprement les fenêtres Discord (WM_CLOSE), attend jusqu'à `grace_ms`,
/// puis force les processus restants.
pub fn close_discord(grace_ms: u64) {
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::{CloseHandle, HWND, LPARAM};
        use windows_sys::Win32::System::Threading::{
            OpenProcess, PROCESS_TERMINATE, TerminateProcess,
        };
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            EnumWindows, GW_OWNER, GetWindow, GetWindowThreadProcessId, IsWindowVisible,
            PostMessageW, WM_CLOSE,
        };

        struct EnumCtx {
            pids: Vec<u32>,
        }

        unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> i32 {
            unsafe {
                let ctx = &*(lparam as *const EnumCtx);
                let mut pid = 0u32;
                GetWindowThreadProcessId(hwnd, &mut pid);
                if ctx.pids.contains(&pid)
                    && IsWindowVisible(hwnd) != 0
                    && GetWindow(hwnd, GW_OWNER).is_null()
                {
                    PostMessageW(hwnd, WM_CLOSE, 0, 0);
                }
            }
            1
        }

        let pids = discord_pids();
        if pids.is_empty() {
            return;
        }
        let mut ctx = EnumCtx { pids };
        unsafe {
            EnumWindows(Some(enum_proc), &mut ctx as *mut EnumCtx as LPARAM);
        }

        let start = Instant::now();
        while start.elapsed() < Duration::from_millis(grace_ms) {
            if !is_discord_running() {
                break;
            }
            std::thread::sleep(Duration::from_millis(80));
        }

        for pid in discord_pids() {
            unsafe {
                let handle = OpenProcess(PROCESS_TERMINATE, 0, pid);
                if !handle.is_null() {
                    TerminateProcess(handle, 1);
                    CloseHandle(handle);
                }
            }
        }
        std::thread::sleep(Duration::from_millis(150));
    }
    #[cfg(not(windows))]
    {
        let _ = grace_ms;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "vencordex-test-{}-{}",
            name,
            crate::sys::unique_suffix()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn finds_latest_versioned_app_dir() {
        let root = temp_dir("latest");
        for name in [
            "app-1.0.9000",
            "app-1.0.9275",
            "app-1.0.10000",
            "app-notaversion",
            "packages",
        ] {
            fs::create_dir_all(root.join(name)).unwrap();
        }
        let latest = latest_app_dir(&root).unwrap();
        assert_eq!(latest.version, Version([1, 0, 10000, 0]));
        assert_eq!(latest.version_name, "1.0.10000");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn missing_discord_dir_returns_none() {
        assert!(latest_app_dir(Path::new(r"Z:\nope\Discord")).is_none());
    }

    #[test]
    fn detects_patch_states() {
        let root = temp_dir("patch");
        let resources = root.join("resources");
        fs::create_dir_all(&resources).unwrap();
        // 1. Non patché
        fs::write(resources.join("app.asar"), vec![0u8; 2048]).unwrap();
        let state = patch_state(&root);
        assert!(state.needs_patch && !state.patched && !state.openasar);

        // 2. Patché classique (shim app.asar + _app.asar > 1 Mo)
        fs::write(resources.join("app.asar"), vec![0u8; 220]).unwrap();
        fs::write(resources.join("_app.asar"), vec![0u8; 1_500_000]).unwrap();
        let state = patch_state(&root);
        assert!(!state.needs_patch && state.patched && !state.openasar);

        // 3. Patché avec OpenAsar (_app.asar < 1 Mo)
        fs::write(resources.join("_app.asar"), vec![0u8; 100_000]).unwrap();
        let state = patch_state(&root);
        assert!(!state.needs_patch && state.patched && state.openasar);

        // 4. app.asar vide malgré _app.asar -> réparation
        fs::write(resources.join("app.asar"), Vec::<u8>::new()).unwrap();
        let state = patch_state(&root);
        assert!(state.needs_patch && state.patched);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn creates_first_run_markers_for_all_channels() {
        let local = temp_dir("markers-local");
        let roaming = temp_dir("markers-roaming");
        fs::create_dir_all(local.join(r"Discord\app-1.0.9275")).unwrap();
        fs::create_dir_all(local.join(r"DiscordPTB\app-1.0.50")).unwrap();
        fs::create_dir_all(roaming.join(r"discord\1.0.9000")).unwrap();

        let latest = latest_app_dir(&local.join("Discord")).unwrap();
        ensure_first_run_markers(&local, &roaming, Some(&latest));

        assert_eq!(
            fs::read_to_string(roaming.join(r"discord\1.0.9275\.first-run")).unwrap(),
            "true"
        );
        assert!(roaming.join(r"discordptb\1.0.50\.first-run").is_file());
        assert!(roaming.join(r"discord\1.0.9000\.first-run").is_file());
        assert!(roaming.join(r"discord\1.0.9275\.first-run").is_file());

        let _ = fs::remove_dir_all(&local);
        let _ = fs::remove_dir_all(&roaming);
    }
}
