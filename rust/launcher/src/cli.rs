//! Téléchargement et exécution de l'outil officiel `VencordInstallerCli.exe`.

use std::fs;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

pub const CLI_URL: &str =
    "https://github.com/Vencord/Installer/releases/latest/download/VencordInstallerCli.exe";

/// Garantit la présence du binaire officiel dans `%APPDATA%\Vencord`.
pub fn ensure_cli(vencord_dir: &Path, cli_path: &Path) -> Result<(), String> {
    fs::create_dir_all(vencord_dir)
        .map_err(|e| format!("Impossible de créer {} : {e}", vencord_dir.display()))?;

    if let Ok(meta) = fs::metadata(cli_path)
        && meta.len() > 0
    {
        return Ok(());
    }

    let client = reqwest::blocking::Client::builder()
        .user_agent("VencordEX")
        .timeout(Duration::from_secs(90))
        .build()
        .map_err(|e| format!("Initialisation du téléchargement impossible : {e}"))?;

    let response = client
        .get(CLI_URL)
        .send()
        .map_err(|e| format!("Téléchargement de VencordInstallerCli impossible : {e}"))?;
    if !response.status().is_success() {
        return Err(format!(
            "Téléchargement de VencordInstallerCli impossible (HTTP {}).",
            response.status().as_u16()
        ));
    }
    let bytes = response
        .bytes()
        .map_err(|e| format!("Téléchargement de VencordInstallerCli interrompu : {e}"))?;
    if bytes.len() < 100_000 {
        return Err("Le binaire VencordInstallerCli téléchargé est incomplet.".to_owned());
    }

    // Écriture atomique : un fichier partiel ne doit jamais bloquer les essais suivants.
    let temp_path = cli_path.with_extension("exe.part");
    fs::write(&temp_path, &bytes)
        .map_err(|e| format!("Écriture de VencordInstallerCli impossible : {e}"))?;
    if fs::rename(&temp_path, cli_path).is_err() {
        let _ = fs::remove_file(cli_path);
        fs::rename(&temp_path, cli_path).map_err(|e| {
            let _ = fs::remove_file(&temp_path);
            format!("Installation de VencordInstallerCli impossible : {e}")
        })?;
    }
    Ok(())
}

/// Exécute le CLI officiel sans fenêtre et attend sa fin (15 s maximum).
pub fn run_cli(cli_path: &Path, args: &[&str]) -> Result<(), String> {
    if !cli_path.is_file() {
        return Err("VencordInstallerCli.exe est introuvable.".to_owned());
    }
    let mut child = Command::new(cli_path)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
        .spawn()
        .map_err(|e| format!("Lancement de VencordInstallerCli impossible : {e}"))?;

    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                if status.success() {
                    return Ok(());
                }
                return Err(format!(
                    "VencordInstallerCli a échoué (code {}).",
                    status.code().unwrap_or(-1)
                ));
            }
            Ok(None) => {
                if start.elapsed() > Duration::from_secs(15) {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(
                        "VencordInstallerCli n'a pas répondu dans les 15 secondes.".to_owned()
                    );
                }
                std::thread::sleep(Duration::from_millis(30));
            }
            Err(e) => {
                return Err(format!("Suivi de VencordInstallerCli impossible : {e}"));
            }
        }
    }
}
