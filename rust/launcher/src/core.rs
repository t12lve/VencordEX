//! Opérations métier de haut niveau, partagées par l'interface et le mode service.

use std::fs;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::Command;

use crate::backup;
use crate::cli;
use crate::discord::{self, AppInstall};
use crate::launch;
use crate::paths::EnvPaths;
use crate::registry;
use crate::shortcuts;
use crate::sys;
use crate::version::Version;

pub const CURRENT_VERSION: Version = Version::new(1, 2, 0);
pub const VERSION_STR: &str = "1.2.0";
pub const VERSION_TAG: &str = "v1.2.0";

pub const CLI_INSTALL_ARGS: [&str; 3] = ["-install", "-branch", "auto"];
pub const CLI_UNINSTALL_ARGS: [&str; 3] = ["-uninstall", "-branch", "auto"];
pub const CLI_INSTALL_OPENASAR_ARGS: [&str; 3] = ["-install-openasar", "-branch", "auto"];
pub const CLI_UNINSTALL_OPENASAR_ARGS: [&str; 3] = ["-uninstall-openasar", "-branch", "auto"];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StatusInfo {
    pub discord_version: Option<String>,
    pub patched: bool,
    pub openasar: bool,
    pub shortcut_configured: bool,
}

/// Détecte la version Discord, garantit les marqueurs `.first-run` et lit l'état du patch.
pub fn detect_all(paths: &EnvPaths) -> (StatusInfo, Option<AppInstall>) {
    let latest = discord::latest_app_dir(&paths.discord_dir);
    discord::ensure_first_run_markers(&paths.local_app_data, &paths.app_data, latest.as_ref());

    let (patched, openasar) = latest
        .as_ref()
        .map(|app| {
            let state = discord::patch_state(&app.dir);
            (state.patched, state.openasar)
        })
        .unwrap_or((false, false));

    let status = StatusInfo {
        discord_version: latest.as_ref().map(|app| app.version_name.clone()),
        patched,
        openasar,
        shortcut_configured: shortcuts::shortcut_is_configured(paths),
    };
    (status, latest)
}

/// Télécharge le CLI si besoin puis exécute une commande d'installation officielle.
pub fn run_cli_command(paths: &EnvPaths, args: &[&str]) -> Result<(), String> {
    cli::ensure_cli(&paths.vencord_dir, &paths.cli_path)?;
    cli::run_cli(&paths.cli_path, args)
}

/// Applique (ou réapplique) le patch Vencord.
pub fn patch_discord(paths: &EnvPaths) -> Result<(), String> {
    run_cli_command(paths, &CLI_INSTALL_ARGS)
}

/// Retire tous les patchs Vencord (Discord officiel).
pub fn restore_discord(paths: &EnvPaths) -> Result<(), String> {
    run_cli_command(paths, &CLI_UNINSTALL_ARGS)
}

pub fn install_openasar(paths: &EnvPaths) -> Result<(), String> {
    run_cli_command(paths, &CLI_INSTALL_OPENASAR_ARGS)
}

pub fn uninstall_openasar(paths: &EnvPaths) -> Result<(), String> {
    run_cli_command(paths, &CLI_UNINSTALL_OPENASAR_ARGS)
}

/// Prépare les marqueurs puis lance Discord avec les arguments transmis.
pub fn launch_with_markers(
    paths: &EnvPaths,
    latest: Option<&AppInstall>,
    passed_args: &[String],
) -> Result<(), String> {
    discord::ensure_first_run_markers(&paths.local_app_data, &paths.app_data, latest);
    launch::launch_discord(
        &paths.discord_dir,
        latest.map(|app| app.dir.as_path()),
        passed_args,
    )
}

pub fn perform_backup(paths: &EnvPaths) -> Result<String, String> {
    backup::backup_preferences(&paths.vencord_dir)
}

// ---------------------------------------------------------------------------
// Désinstallation
// ---------------------------------------------------------------------------

/// Désinstallation complète : confirmation, raccourcis, registre, dossier Program Files.
pub fn run_uninstall(paths: &EnvPaths, exe_dir: &Path) -> ! {
    let answer = sys::message_box(
        "Désinstallation de VencordEX",
        "Voulez-vous vraiment désinstaller VencordEX et restaurer les raccourcis d'origine de Discord ?",
        sys::MB_YESNO | sys::MB_ICONQUESTION,
    );
    if answer != sys::IDYES {
        std::process::exit(0);
    }

    let mut errors: Vec<String> = Vec::new();
    if let Err(err) = shortcuts::restore_original_shortcuts(paths) {
        errors.push(err);
    }
    crate::autoupdate::remove_update_task();
    crate::autoupdate::cleanup_update_files(&paths.vencord_dir);
    registry::delete_uninstall_keys();

    let dir_text = exe_dir.to_string_lossy();
    if dir_text.to_ascii_lowercase().contains("program files") {
        let command = format!("timeout /t 2 /nobreak > NUL & rmdir /s /q \"{}\"", dir_text);
        // raw_arg : cmd /c garderait sinon les guillemets externes et échouerait.
        let _ = Command::new("cmd.exe")
            .raw_arg(format!("/c {command}"))
            .creation_flags(0x0800_0000)
            .spawn();
    }

    if errors.is_empty() {
        sys::message_box(
            "Désinstallation terminée",
            "VencordEX a été désinstallé avec succès. Les raccourcis officiels de Discord ont été restaurés.",
            sys::MB_ICONINFORMATION,
        );
    } else {
        sys::message_box(
            "Erreur",
            &format!("Erreur lors de la désinstallation : {}", errors.join(" ")),
            sys::MB_ICONERROR,
        );
    }
    std::process::exit(0);
}

// ---------------------------------------------------------------------------
// Mode service (--service / --autopatch) : auto-patch silencieux puis lancement
// ---------------------------------------------------------------------------

fn log_service_error(vencord_dir: &Path, message: &str) {
    let _ = fs::create_dir_all(vencord_dir);
    let log_path = vencord_dir.join("service.log");
    let line = format!("[{}] {message}\r\n", sys::local_timestamp());
    use std::io::Write;
    if let Ok(mut file) = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_path)
    {
        let _ = file.write_all(line.as_bytes());
    }
}

/// Vérifie le patch, l'applique silencieusement si nécessaire, puis lance Discord.
/// Retourne le code de sortie du processus (0 si tout s'est bien passé).
pub fn run_service(paths: &EnvPaths, passed_args: &[String]) -> i32 {
    let latest = discord::latest_app_dir(&paths.discord_dir);
    discord::ensure_first_run_markers(&paths.local_app_data, &paths.app_data, latest.as_ref());

    let Some(latest) = latest else {
        let message = format!(
            "Discord est introuvable dans {}.",
            paths.discord_dir.display()
        );
        log_service_error(&paths.vencord_dir, &message);
        return 1;
    };

    let state = discord::patch_state(&latest.dir);
    let mut exit_code = 0;

    if state.needs_patch
        && let Err(err) = run_cli_command(paths, &CLI_INSTALL_ARGS)
    {
        log_service_error(&paths.vencord_dir, &format!("Patch Vencord : {err}"));
        exit_code = 1;
    }

    if let Err(err) = launch_with_markers(paths, Some(&latest), passed_args) {
        log_service_error(&paths.vencord_dir, &err);
        exit_code = 1;
    }
    exit_code
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detect_all_reads_status_from_custom_env() {
        let root =
            std::env::temp_dir().join(format!("vencordex-test-detect-{}", sys::unique_suffix()));
        let local = root.join("Local");
        let roaming = root.join("Roaming");
        let app = local.join(r"Discord\app-1.0.9275");
        fs::create_dir_all(app.join("resources")).unwrap();
        fs::write(app.join("resources").join("app.asar"), vec![0u8; 2048]).unwrap();
        fs::create_dir_all(&roaming).unwrap();

        let paths = EnvPaths {
            local_app_data: local.clone(),
            app_data: roaming.clone(),
            discord_dir: local.join("Discord"),
            vencord_dir: roaming.join("Vencord"),
            cli_path: roaming.join("Vencord").join("VencordInstallerCli.exe"),
            desktop_dir: root.join("Desktop"),
            start_menu_programs: roaming.join("StartMenu"),
            taskbar_dir: roaming.join("Taskbar"),
        };

        let (status, latest) = detect_all(&paths);
        assert_eq!(status.discord_version.as_deref(), Some("1.0.9275"));
        assert!(!status.patched && !status.openasar);
        assert!(!status.shortcut_configured);
        assert!(latest.is_some());
        assert!(roaming.join(r"discord\1.0.9275\.first-run").is_file());

        // Patché + OpenAsar
        fs::write(app.join("resources").join("_app.asar"), vec![0u8; 500_000]).unwrap();
        let (status, _) = detect_all(&paths);
        assert!(status.patched && status.openasar);

        let _ = fs::remove_dir_all(&root);
    }
}
