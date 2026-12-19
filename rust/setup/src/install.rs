//! Installation de VencordEX : copie du binaire, raccourcis Windows et registre.

use std::fs;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, IPersistFile,
};
use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
use windows::core::{HSTRING, Interface};
use winreg::RegKey;
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_SET_VALUE};

/// Binaire VencordEX.exe embarqué au moment de la compilation.
pub const PAYLOAD: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/payload.exe"));
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const PUBLISHER: &str = "t12lve le vibecodeur de l'extreme";

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const UNINSTALL_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\VencordEX";
pub const UPDATE_TASK_NAME: &str = "VencordEX Update";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Clone, Debug)]
pub struct InstallOptions {
    pub target_dir: PathBuf,
    pub patch_shortcuts: bool,
    pub create_settings_shortcut: bool,
    pub register_uninstall: bool,
    pub auto_update: bool,
}

#[derive(Clone, Debug)]
pub struct InstallSummary {
    pub exe_path: PathBuf,
    pub linked_shortcuts: bool,
    pub registered_uninstall: bool,
    pub auto_update: bool,
}

#[derive(Clone, Debug)]
pub struct SetupPaths {
    pub desktop_dir: PathBuf,
    pub start_menu_programs: PathBuf,
    pub taskbar_dir: PathBuf,
    pub discord_dir: PathBuf,
}

fn known_desktop_dir() -> Option<PathBuf> {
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

impl SetupPaths {
    pub fn detect() -> Self {
        let local = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_default();
        let roaming = std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_default();
        let desktop_dir = known_desktop_dir().unwrap_or_else(|| {
            std::env::var_os("USERPROFILE")
                .map(PathBuf::from)
                .unwrap_or_default()
                .join("Desktop")
        });
        Self {
            discord_dir: local.join("Discord"),
            desktop_dir,
            start_menu_programs: roaming.join(r"Microsoft\Windows\Start Menu\Programs"),
            taskbar_dir: roaming
                .join(r"Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar"),
        }
    }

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
}

fn com_ready() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
}

fn create_shortcut(
    lnk_path: &Path,
    target: &str,
    arguments: &str,
    working_dir: &str,
    icon_location: &str,
    description: &str,
) -> Result<(), String> {
    com_ready();
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)
            .map_err(|e| format!("COM IShellLink indisponible : {e}"))?;
        link.SetPath(&HSTRING::from(target))
            .map_err(|e| format!("SetPath : {e}"))?;
        link.SetArguments(&HSTRING::from(arguments))
            .map_err(|e| format!("SetArguments : {e}"))?;
        link.SetWorkingDirectory(&HSTRING::from(working_dir))
            .map_err(|e| format!("SetWorkingDirectory : {e}"))?;
        // Le format « chemin,index » (ex. « app.ico,0 ») est découpé pour SetIconLocation.
        let (icon_path, icon_index) = match icon_location.rsplit_once(',') {
            Some((path, index)) => (path, index.trim().parse::<i32>().unwrap_or(0)),
            None => (icon_location, 0),
        };
        link.SetIconLocation(&HSTRING::from(icon_path), icon_index)
            .map_err(|e| format!("SetIconLocation : {e}"))?;
        link.SetDescription(&HSTRING::from(description))
            .map_err(|e| format!("SetDescription : {e}"))?;
        let persist: IPersistFile = link
            .cast()
            .map_err(|e| format!("IPersistFile indisponible : {e}"))?;
        let path = HSTRING::from(lnk_path.to_string_lossy().as_ref());
        persist
            .Save(&path, true)
            .map_err(|e| format!("Écriture du raccourci impossible : {e}"))?;
    }
    Ok(())
}

#[cfg(test)]
fn read_shortcut_target(lnk_path: &Path) -> Option<String> {
    use windows::Win32::System::Com::STGM;
    if !lnk_path.is_file() {
        return None;
    }
    com_ready();
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        let persist: IPersistFile = link.cast().ok()?;
        let path = HSTRING::from(lnk_path.to_string_lossy().as_ref());
        persist.Load(&path, STGM(0)).ok()?;
        let mut buffer = [0u16; 1024];
        link.GetPath(&mut buffer, std::ptr::null_mut(), 0).ok()?;
        let len = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
        Some(String::from_utf16_lossy(&buffer[..len]))
    }
}

fn set_readonly(path: &Path, readonly: bool) {
    if let Ok(meta) = fs::metadata(path) {
        let mut perms = meta.permissions();
        perms.set_readonly(readonly);
        let _ = fs::set_permissions(path, perms);
    }
}

fn update_run_if_present(value: &str) -> Result<(), String> {
    let key = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey_with_flags(RUN_KEY, KEY_READ)
        .map_err(|e| e.to_string())?;
    if key.get_value::<String, _>("Discord").is_err() {
        return Ok(());
    }
    let key = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey_with_flags(RUN_KEY, KEY_SET_VALUE)
        .map_err(|e| e.to_string())?;
    key.set_value("Discord", &value).map_err(|e| e.to_string())
}

fn write_uninstall_key(
    options: &InstallOptions,
    exe_path: &Path,
    settings_path: &Path,
) -> Result<(), String> {
    let (key, _) = RegKey::predef(HKEY_LOCAL_MACHINE)
        .create_subkey(UNINSTALL_KEY)
        .map_err(|e| format!("Clé de désinstallation inaccessible : {e}"))?;
    let target_dir = options.target_dir.to_string_lossy();
    key.set_value("DisplayName", &"VencordEX")
        .map_err(|e| e.to_string())?;
    key.set_value("DisplayVersion", &VERSION)
        .map_err(|e| e.to_string())?;
    key.set_value("Publisher", &PUBLISHER)
        .map_err(|e| e.to_string())?;
    key.set_value("DisplayIcon", &format!("{},0", exe_path.display()))
        .map_err(|e| e.to_string())?;
    key.set_value("InstallLocation", &target_dir.to_string())
        .map_err(|e| e.to_string())?;
    key.set_value(
        "UninstallString",
        &format!("\"{}\" --uninstall", settings_path.display()),
    )
    .map_err(|e| e.to_string())?;
    key.set_value("NoModify", &1u32)
        .map_err(|e| e.to_string())?;
    key.set_value("NoRepair", &1u32)
        .map_err(|e| e.to_string())?;
    key.set_value("EstimatedSize", &16384u32)
        .map_err(|e| e.to_string())?;
    Ok(())
}

fn write_with_retry(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let mut last_error = String::new();
    for attempt in 0..10 {
        match fs::write(path, bytes) {
            Ok(()) => return Ok(()),
            Err(error) => {
                last_error = error.to_string();
                if attempt < 9 {
                    std::thread::sleep(Duration::from_millis(250));
                }
            }
        }
    }
    Err(format!(
        "Écriture de {} impossible : {last_error}",
        path.display()
    ))
}

/// Ferme les instances de VencordEX en cours pour permettre leur remplacement.
fn stop_running_instances() {
    for image in ["VencordEX.exe", "VencordEXSettings.exe"] {
        let _ = Command::new("taskkill.exe")
            .args(["/F", "/IM", image])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .status();
    }
    std::thread::sleep(Duration::from_millis(200));
}

/// Arguments `schtasks` de création de la tâche de mise à jour silencieuse (10 min, élévation).
pub fn task_create_args(exe_path: &Path) -> Vec<String> {
    let task_command = format!("\"{}\" --update", exe_path.display());
    vec![
        "/Create".to_owned(),
        "/F".to_owned(),
        "/SC".to_owned(),
        "MINUTE".to_owned(),
        "/MO".to_owned(),
        "10".to_owned(),
        "/TN".to_owned(),
        UPDATE_TASK_NAME.to_owned(),
        "/TR".to_owned(),
        task_command,
        "/RL".to_owned(),
        "HIGHEST".to_owned(),
    ]
}

fn register_update_task(exe_path: &Path) -> Result<(), String> {
    let status = Command::new("schtasks.exe")
        .args(task_create_args(exe_path))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .map_err(|e| format!("schtasks.exe indisponible : {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!(
            "Création de la tâche planifiée refusée (code {}).",
            status.code().unwrap_or(-1)
        ))
    }
}

/// Installe VencordEX.exe et VencordEXSettings.exe dans le dossier cible.
/// Les raccourcis, le registre et la tâche de mise à jour sont configurés selon les options.
pub fn install(options: &InstallOptions, paths: &SetupPaths) -> Result<InstallSummary, String> {
    install_inner(options, paths, true)
}

fn install_inner(
    options: &InstallOptions,
    paths: &SetupPaths,
    system_integration: bool,
) -> Result<InstallSummary, String> {
    if PAYLOAD.len() < 100_000 {
        return Err("Le binaire VencordEX.exe à installer est introuvable.".to_owned());
    }
    fs::create_dir_all(&options.target_dir).map_err(|e| {
        format!(
            "Création du dossier {} impossible : {e}",
            options.target_dir.display()
        )
    })?;
    if system_integration {
        stop_running_instances();
    }
    let exe_path = options.target_dir.join("VencordEX.exe");
    let settings_path = options.target_dir.join("VencordEXSettings.exe");
    write_with_retry(&exe_path, PAYLOAD)?;
    write_with_retry(&settings_path, PAYLOAD)?;

    let discord = paths.discord_dir.to_string_lossy().into_owned();
    let icon = format!("{},0", paths.discord_dir.join("app.ico").display());

    if options.create_settings_shortcut {
        let lnk = paths.start_menu_programs.join("VencordEX.lnk");
        if let Some(parent) = lnk.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let _ = create_shortcut(
            &lnk,
            &settings_path.to_string_lossy(),
            "",
            &discord,
            &icon,
            "VencordEX • Centre de Contrôle & Paramètres",
        );
    }

    if options.patch_shortcuts {
        for lnk in paths.discord_shortcut_paths() {
            let Some(parent) = lnk.parent() else {
                continue;
            };
            if !parent.is_dir() {
                continue;
            }
            set_readonly(&lnk, false);
            if create_shortcut(
                &lnk,
                &exe_path.to_string_lossy(),
                "",
                &discord,
                &icon,
                "Discord avec VencordEX Auto-Patch",
            )
            .is_ok()
            {
                set_readonly(&lnk, true);
            }
        }
        if system_integration {
            let _ = update_run_if_present(&format!("\"{}\"", exe_path.display()));
        }
    }

    let mut registered = false;
    if options.register_uninstall {
        registered = write_uninstall_key(options, &exe_path, &settings_path).is_ok();
    }

    let mut auto_update = false;
    if options.auto_update && system_integration {
        auto_update = register_update_task(&exe_path).is_ok();
    }

    Ok(InstallSummary {
        exe_path,
        linked_shortcuts: options.patch_shortcuts,
        registered_uninstall: registered,
        auto_update,
    })
}

/// Lance l'application installée (VencordEX.exe) sans attendre sa fermeture.
pub fn launch_installed(exe_path: &Path) -> Result<(), String> {
    if !exe_path.is_file() {
        return Err(format!("{} est introuvable.", exe_path.display()));
    }
    let cwd = exe_path.parent().unwrap_or_else(|| Path::new("."));
    Command::new(exe_path)
        .current_dir(cwd)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Lancement de VencordEX impossible : {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "vencordex-setup-test-{}-{}",
            name,
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn fake_paths(root: &Path) -> SetupPaths {
        SetupPaths {
            desktop_dir: root.join("Desktop"),
            start_menu_programs: root.join("StartMenu"),
            taskbar_dir: root.join("Taskbar"),
            discord_dir: root.join("Local").join("Discord"),
        }
    }

    #[test]
    fn task_create_args_target_installed_exe() {
        let args = task_create_args(Path::new(r"C:\Program Files\VencordEX\VencordEX.exe"));
        assert!(args.contains(&"VencordEX Update".to_owned()));
        assert!(args.contains(&"HIGHEST".to_owned()));
        let tr = args.iter().position(|a| a == "/TR").unwrap();
        assert_eq!(
            args[tr + 1],
            r#""C:\Program Files\VencordEX\VencordEX.exe" --update"#
        );
        let mo = args.iter().position(|a| a == "/MO").unwrap();
        assert_eq!(args[mo + 1], "10");
    }

    #[test]
    fn embeds_the_prod_launcher() {
        let prod = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../prod/VencordEX.exe");
        let bytes = fs::read(&prod).unwrap();
        assert_eq!(
            PAYLOAD,
            bytes.as_slice(),
            "la charge utile doit être prod/VencordEX.exe"
        );
    }

    #[test]
    fn installs_both_binaries_into_target() {
        let root = temp_dir("install");
        let target = root.join("Program Files").join("VencordEX");
        let options = InstallOptions {
            target_dir: target.clone(),
            patch_shortcuts: false,
            create_settings_shortcut: false,
            register_uninstall: false,
            auto_update: false,
        };
        let summary = install(&options, &fake_paths(&root)).unwrap();
        assert_eq!(summary.exe_path, target.join("VencordEX.exe"));
        let settings_path = target.join("VencordEXSettings.exe");
        assert_eq!(fs::read(&summary.exe_path).unwrap(), PAYLOAD);
        assert_eq!(fs::read(&settings_path).unwrap(), PAYLOAD);
        assert!(!summary.linked_shortcuts);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn creates_shortcuts_in_temp_tree() {
        let root = temp_dir("shortcuts");
        let paths = fake_paths(&root);
        fs::create_dir_all(&paths.start_menu_programs).unwrap();
        fs::create_dir_all(&paths.desktop_dir).unwrap();
        let options = InstallOptions {
            target_dir: root.join("App"),
            patch_shortcuts: true,
            create_settings_shortcut: true,
            register_uninstall: false,
            auto_update: false,
        };
        // Les tests n'écrivent jamais dans la clé Run réelle de la session.
        let summary = install_inner(&options, &paths, false).unwrap();

        let settings_lnk = paths.start_menu_programs.join("VencordEX.lnk");
        let expected_settings = options.target_dir.join("VencordEXSettings.exe");
        assert_eq!(
            read_shortcut_target(&settings_lnk)
                .unwrap()
                .to_ascii_lowercase(),
            expected_settings.to_string_lossy().to_ascii_lowercase()
        );

        let desktop_lnk = paths.desktop_dir.join("Discord.lnk");
        assert_eq!(
            read_shortcut_target(&desktop_lnk)
                .unwrap()
                .to_ascii_lowercase(),
            summary.exe_path.to_string_lossy().to_ascii_lowercase()
        );
        assert!(fs::metadata(&desktop_lnk).unwrap().permissions().readonly());

        // Un second passage doit pouvoir écraser un raccourci en lecture seule.
        install_inner(&options, &paths, false).unwrap();
        let _ = fs::remove_dir_all(&root);
    }
}
