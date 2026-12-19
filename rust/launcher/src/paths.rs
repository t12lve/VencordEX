//! Résolution des dossiers Windows utilisés par VencordEX.

use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub struct EnvPaths {
    pub local_app_data: PathBuf,
    pub app_data: PathBuf,
    pub discord_dir: PathBuf,
    pub vencord_dir: PathBuf,
    pub cli_path: PathBuf,
    pub desktop_dir: PathBuf,
    pub start_menu_programs: PathBuf,
    pub taskbar_dir: PathBuf,
}

/// Retire le préfixe verbatim `\\?\` que `std::env::current_exe` ajoute parfois.
pub fn clean_path(path: &Path) -> PathBuf {
    let text = path.to_string_lossy();
    if let Some(rest) = text.strip_prefix(r"\\?\") {
        PathBuf::from(rest)
    } else {
        path.to_path_buf()
    }
}

pub fn current_exe() -> PathBuf {
    clean_path(&std::env::current_exe().unwrap_or_else(|_| PathBuf::from("VencordEX.exe")))
}

fn known_desktop_dir() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::Com::CoTaskMemFree;
        use windows_sys::Win32::UI::Shell::{FOLDERID_Desktop, SHGetKnownFolderPath};
        unsafe {
            let mut ptr: *mut u16 = std::ptr::null_mut();
            let hr = SHGetKnownFolderPath(&FOLDERID_Desktop, 0, std::ptr::null_mut(), &mut ptr);
            if hr >= 0 && !ptr.is_null() {
                let mut len = 0usize;
                while *ptr.add(len) != 0 {
                    len += 1;
                }
                let text = String::from_utf16_lossy(std::slice::from_raw_parts(ptr, len));
                CoTaskMemFree(ptr as *const core::ffi::c_void);
                if !text.is_empty() {
                    return Some(PathBuf::from(text));
                }
            }
        }
        None
    }
    #[cfg(not(windows))]
    {
        None
    }
}

impl EnvPaths {
    pub fn detect() -> Self {
        let local = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_default();
        let roaming = std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_default();
        let discord_dir = local.join("Discord");
        let vencord_dir = roaming.join("Vencord");
        let cli_path = vencord_dir.join("VencordInstallerCli.exe");
        let start_menu_programs = roaming.join(r"Microsoft\Windows\Start Menu\Programs");
        let taskbar_dir =
            roaming.join(r"Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar");
        let desktop_dir = known_desktop_dir().unwrap_or_else(|| {
            std::env::var_os("USERPROFILE")
                .map(PathBuf::from)
                .unwrap_or_default()
                .join("Desktop")
        });

        Self {
            local_app_data: local,
            app_data: roaming,
            discord_dir,
            vencord_dir,
            cli_path,
            desktop_dir,
            start_menu_programs,
            taskbar_dir,
        }
    }

    /// Les quatre emplacements de raccourcis Discord gérés par VencordEX.
    pub fn discord_shortcut_paths(&self) -> Vec<PathBuf> {
        vec![
            self.start_menu_programs.join("Discord.lnk"),
            self.start_menu_programs
                .join("Discord Inc")
                .join("Discord.lnk"),
            self.taskbar_dir.join("Discord.lnk"),
            self.desktop_dir.join("Discord.lnk"),
        ]
    }

    pub fn start_menu_discord_shortcut(&self) -> PathBuf {
        self.start_menu_programs.join("Discord.lnk")
    }

    pub fn vencord_shortcut_path(&self) -> PathBuf {
        self.start_menu_programs.join("VencordEX.lnk")
    }

    pub fn backups_dir(&self) -> PathBuf {
        self.vencord_dir.join("backups")
    }

    pub fn icon_location(&self) -> String {
        format!("{},0", self.discord_dir.join("app.ico").display())
    }
}
