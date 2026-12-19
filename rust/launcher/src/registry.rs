//! Accès au Registre Windows : clé de démarrage `Run` et entrées de désinstallation.

use winreg::RegKey;
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_SET_VALUE};

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const UNINSTALL_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\VencordEX";

/// Valeur `Discord` de `HKCU\...\Run`, si elle existe.
pub fn run_discord_value() -> Option<String> {
    let key = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey_with_flags(RUN_KEY, winreg::enums::KEY_READ)
        .ok()?;
    key.get_value::<String, _>("Discord").ok()
}

/// Remplace la valeur `Discord` de `HKCU\...\Run` uniquement si elle existe déjà.
pub fn update_run_discord_if_present(value: &str) -> Result<(), String> {
    if run_discord_value().is_none() {
        return Ok(());
    }
    let key = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey_with_flags(RUN_KEY, KEY_SET_VALUE)
        .map_err(|e| format!("Clé Run inaccessible : {e}"))?;
    key.set_value("Discord", &value)
        .map_err(|e| format!("Écriture de la clé Run impossible : {e}"))
}

/// Supprime les entrées de désinstallation HKLM et HKCU (silencieux si absentes).
pub fn delete_uninstall_keys() {
    let _ = RegKey::predef(HKEY_LOCAL_MACHINE).delete_subkey_all(UNINSTALL_KEY);
    let _ = RegKey::predef(HKEY_CURRENT_USER).delete_subkey_all(UNINSTALL_KEY);
}
