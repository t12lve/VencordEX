//! Création, lecture et restauration des raccourcis Windows (.lnk) via COM.

use std::fs;
use std::path::Path;

use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, IPersistFile, STGM};
use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
use windows::core::{HSTRING, Interface};

use crate::paths::EnvPaths;
use crate::registry;
use crate::sys;

fn com_ready() {
    // L'initialisation COM est idempotente par thread ; les appels suivants sont sans effet.
    sys::co_init();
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

/// Cible d'un raccourci `.lnk`, ou `None` s'il est illisible.
pub fn read_shortcut_target(lnk_path: &Path) -> Option<String> {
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

/// Indique si le raccourci Démarrer de Discord pointe vers VencordEX.
pub fn shortcut_is_configured(paths: &EnvPaths) -> bool {
    read_shortcut_target(&paths.start_menu_discord_shortcut())
        .map(|target| target.to_ascii_lowercase().contains("vencordex"))
        .unwrap_or(false)
}

/// Lie les quatre raccourcis Discord à VencordEX, crée le raccourci du Centre de
/// contrôle et met à jour la clé de démarrage Windows si elle existe.
pub fn configure_all_shortcuts(paths: &EnvPaths, exe_path: &Path) -> Result<(), String> {
    let exe = exe_path.to_string_lossy().into_owned();
    let discord = paths.discord_dir.to_string_lossy().into_owned();
    let icon = paths.icon_location();

    // 1. Raccourci VencordEX (Centre de contrôle) dans le menu Démarrer.
    let vencord_lnk = paths.vencord_shortcut_path();
    if let Some(parent) = vencord_lnk.parent() {
        let _ = fs::create_dir_all(parent);
    }
    create_shortcut(
        &vencord_lnk,
        &exe,
        "--manager",
        &discord,
        &icon,
        "VencordEX • Centre de Contrôle & Paramètres",
    )?;

    // 2. Raccourcis Discord (auto-patch).
    for lnk in paths.discord_shortcut_paths() {
        let Some(parent) = lnk.parent() else {
            continue;
        };
        if !parent.is_dir() {
            continue;
        }
        set_readonly(&lnk, false);
        create_shortcut(
            &lnk,
            &exe,
            "",
            &discord,
            &icon,
            "Discord avec VencordEX Auto-Patch",
        )?;
        set_readonly(&lnk, true);
    }

    // 3. Clé de démarrage automatique Windows (HKCU Run) si Discord y figure déjà.
    let _ = registry::update_run_discord_if_present(&format!("\"{exe}\""));
    Ok(())
}

/// Restaure les raccourcis officiels de Discord et retire le raccourci VencordEX.
pub fn restore_original_shortcuts(paths: &EnvPaths) -> Result<(), String> {
    let update_exe = paths.discord_dir.join("Update.exe");
    let update = update_exe.to_string_lossy().into_owned();
    let discord = paths.discord_dir.to_string_lossy().into_owned();
    let icon = paths.icon_location();

    for lnk in paths.discord_shortcut_paths() {
        let Some(parent) = lnk.parent() else {
            continue;
        };
        if !parent.is_dir() {
            continue;
        }
        set_readonly(&lnk, false);
        create_shortcut(
            &lnk,
            &update,
            "--processStart Discord.exe",
            &discord,
            &icon,
            "Discord",
        )?;
    }

    let vencord_lnk = paths.vencord_shortcut_path();
    if vencord_lnk.is_file() {
        set_readonly(&vencord_lnk, false);
        let _ = fs::remove_file(&vencord_lnk);
    }

    let _ = registry::update_run_discord_if_present(&format!(
        "\"{update}\" --processStart Discord.exe"
    ));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn creates_and_reads_a_shortcut() {
        let dir = std::env::temp_dir().join(format!(
            "vencordex-test-shortcut-{}",
            crate::sys::unique_suffix()
        ));
        fs::create_dir_all(&dir).unwrap();
        let lnk = dir.join("Test VencordEX.lnk");
        create_shortcut(
            &lnk,
            r"C:\Windows\notepad.exe",
            "--manager",
            r"C:\Windows",
            r"C:\Windows\notepad.exe,0",
            "Test",
        )
        .unwrap();
        assert!(lnk.is_file());
        let target = read_shortcut_target(&lnk).unwrap();
        assert_eq!(target.to_ascii_lowercase(), r"c:\windows\notepad.exe");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_shortcut_returns_none() {
        let some = PathBuf::from(r"C:\nonexistent\VencordEX\missing.lnk");
        assert!(read_shortcut_target(&some).is_none());
    }
}
