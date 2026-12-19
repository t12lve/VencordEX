//! Mise à jour automatique silencieuse : vérification GitHub légère (redirection
//! `releases/latest`, sans limite d'API), téléchargement vérifié puis remplacement
//! des binaires installés par un processus relais.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use crate::core::{CURRENT_VERSION, VERSION_TAG};
use crate::paths::{EnvPaths, clean_path, current_exe};
use crate::sys;
use crate::update::{self, CREATE_NO_WINDOW, GITHUB_REPO, USER_AGENT};
use crate::version::{Version, parse_remote_tag};

pub const UPDATE_TASK_NAME: &str = "VencordEX Update";

fn log(vencord_dir: &Path, message: &str) {
    let _ = fs::create_dir_all(vencord_dir);
    let path = vencord_dir.join("update.log");
    if let Ok(meta) = fs::metadata(&path)
        && meta.len() > 256 * 1024
    {
        let _ = fs::remove_file(&path);
    }
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&path) {
        let _ = writeln!(file, "[{}] {message}", sys::local_timestamp());
    }
}

fn last_check_path(vencord_dir: &Path) -> PathBuf {
    vencord_dir.join("update-last-check")
}

fn last_check_recent(vencord_dir: &Path, seconds: u64) -> bool {
    let Ok(meta) = fs::metadata(last_check_path(vencord_dir)) else {
        return false;
    };
    let Ok(modified) = meta.modified() else {
        return false;
    };
    modified
        .elapsed()
        .map(|elapsed| elapsed.as_secs() < seconds)
        .unwrap_or(false)
}

fn touch_last_check(vencord_dir: &Path) {
    let _ = fs::create_dir_all(vencord_dir);
    let _ = fs::write(last_check_path(vencord_dir), "checked");
}

/// Verrou court pour éviter deux mises à jour simultanées (tâche planifiée + lancement).
struct UpdateLock {
    path: PathBuf,
}

impl UpdateLock {
    fn acquire(vencord_dir: &Path) -> Option<Self> {
        let _ = fs::create_dir_all(vencord_dir);
        let path = vencord_dir.join("update.lock");
        if let Ok(meta) = fs::metadata(&path)
            && meta
                .modified()
                .ok()
                .and_then(|modified| modified.elapsed().ok())
                .map(|elapsed| elapsed.as_secs() > 600)
                .unwrap_or(false)
        {
            let _ = fs::remove_file(&path);
        }
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(mut file) => {
                let _ = write!(file, "{}", std::process::id());
                Some(Self { path })
            }
            Err(_) => None,
        }
    }
}

impl Drop for UpdateLock {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

/// Extrait le tag de l'URL de redirection `.../releases/tag/v1.2.0`.
pub fn tag_from_location(location: &str) -> Option<String> {
    let (_, after) = location.split_once("/tag/")?;
    let tag = after
        .split(['?', '#', '/'])
        .next()
        .unwrap_or("")
        .trim()
        .to_owned();
    if tag.is_empty() { None } else { Some(tag) }
}

/// Version locale de référence (surchargeable en build de test uniquement).
fn local_version() -> Version {
    #[cfg(debug_assertions)]
    if let Ok(raw) = std::env::var("VENCORDEX_TEST_VERSION")
        && let Some(version) = crate::version::parse_version(&raw)
    {
        return version;
    }
    CURRENT_VERSION
}

fn check_latest_tag(client: &reqwest::blocking::Client) -> Option<String> {
    let url = format!("https://github.com/{GITHUB_REPO}/releases/latest");
    let response = client.get(url).send().ok()?;
    let location = response.headers().get("location")?.to_str().ok()?;
    tag_from_location(location)
}

fn dir_writable(dir: &Path) -> bool {
    let probe = dir.join(format!(".vencordex_write_{}", sys::unique_suffix()));
    match fs::write(&probe, b"1") {
        Ok(()) => {
            let _ = fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}

/// Demande à la tâche planifiée élevée d'appliquer la mise à jour (sans UAC).
fn trigger_scheduled_task() -> bool {
    Command::new("schtasks.exe")
        .args(["/Run", "/TN", UPDATE_TASK_NAME])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}

/// Supprime la tâche planifiée de mise à jour (désinstallation).
pub fn remove_update_task() {
    let _ = Command::new("schtasks.exe")
        .args(["/Delete", "/TN", UPDATE_TASK_NAME, "/F"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .status();
}

/// Supprime les fichiers de travail de la mise à jour (désinstallation).
pub fn cleanup_update_files(vencord_dir: &Path) {
    let _ = fs::remove_dir_all(vencord_dir.join("updates"));
    for name in ["update.lock", "update-last-check", "update.log"] {
        let _ = fs::remove_file(vencord_dir.join(name));
    }
}

fn cleanup_old_updates(updates_dir: &Path) {
    let Ok(entries) = fs::read_dir(updates_dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let old = entry
            .metadata()
            .ok()
            .and_then(|meta| meta.modified().ok())
            .and_then(|modified| modified.elapsed().ok())
            .map(|elapsed| elapsed.as_secs() > 300)
            .unwrap_or(false);
        if old && path.is_file() {
            let _ = fs::remove_file(path);
        }
    }
}

/// Lance la vérification en arrière-plan au démarrage du lanceur (silencieux).
pub fn spawn_background_update(exe_path: &Path) {
    if std::env::var_os("VENCORDEX_NO_AUTO_UPDATE").is_some() {
        return;
    }
    let _ = Command::new(exe_path)
        .args(["--update", "--if-stale", "60"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn();
}

#[allow(clippy::permissions_set_readonly_false)]
fn clear_readonly(path: &Path) {
    if let Ok(meta) = fs::metadata(path)
        && meta.permissions().readonly()
    {
        let mut permissions = meta.permissions();
        permissions.set_readonly(false);
        let _ = fs::set_permissions(path, permissions);
    }
}

/// Remplace VencordEX.exe (et VencordEXSettings.exe s'il existe) dans `target_dir`.
pub fn replace_binaries(target_dir: &Path, new_bytes: &[u8]) -> Result<(), String> {
    fs::create_dir_all(target_dir)
        .map_err(|e| format!("Création de {} impossible : {e}", target_dir.display()))?;
    let mut names = vec!["VencordEX.exe"];
    if target_dir.join("VencordEXSettings.exe").exists() {
        names.push("VencordEXSettings.exe");
    }
    for name in names {
        let target = target_dir.join(name);
        let tmp = target_dir.join(format!("{name}.new"));
        clear_readonly(&target);
        fs::write(&tmp, new_bytes).map_err(|e| format!("Écriture de {name} impossible : {e}"))?;
        if let Err(error) = fs::rename(&tmp, &target) {
            let _ = fs::remove_file(&tmp);
            return Err(format!("Remplacement de {name} impossible : {error}"));
        }
    }
    Ok(())
}

/// Attend la fin du processus `pid` (60 s maximum). Vrai s'il tourne encore.
fn process_alive(pid: u32) -> bool {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{OpenProcess, WaitForSingleObject};
    const PROCESS_SYNCHRONIZE: u32 = 0x0010_0000;
    const WAIT_TIMEOUT: u32 = 0x102;
    unsafe {
        let handle = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
        if handle.is_null() {
            return false;
        }
        let result = WaitForSingleObject(handle, 0);
        CloseHandle(handle);
        result == WAIT_TIMEOUT
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ApplyArgs {
    pub target_dir: PathBuf,
    pub wait_pid: u32,
    pub relaunch_manager: bool,
}

pub fn parse_apply_args(args: &[String]) -> Option<ApplyArgs> {
    let mut target_dir: Option<PathBuf> = None;
    let mut wait_pid = 0u32;
    let mut relaunch_manager = false;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--target-dir" => {
                target_dir = args.get(index + 1).map(PathBuf::from);
                index += 2;
            }
            "--wait-pid" => {
                wait_pid = args
                    .get(index + 1)
                    .and_then(|value| value.parse().ok())
                    .unwrap_or(0);
                index += 2;
            }
            "--relaunch-manager" => {
                relaunch_manager = true;
                index += 1;
            }
            _ => index += 1,
        }
    }
    target_dir
        .filter(|dir| !dir.as_os_str().is_empty())
        .map(|target_dir| ApplyArgs {
            target_dir,
            wait_pid,
            relaunch_manager,
        })
}

/// Mode `--apply-update` : lancé depuis le nouveau binaire (hors du dossier installé).
pub fn run_apply_update(args: &[String]) -> i32 {
    let paths = EnvPaths::detect();
    let Some(parsed) = parse_apply_args(args) else {
        log(&paths.vencord_dir, "Arguments --apply-update invalides.");
        return 2;
    };

    if parsed.wait_pid != 0 {
        let deadline = Instant::now() + Duration::from_secs(60);
        while Instant::now() < deadline && process_alive(parsed.wait_pid) {
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    let self_exe = current_exe();
    let Ok(bytes) = fs::read(&self_exe) else {
        log(
            &paths.vencord_dir,
            "Lecture du binaire relais impossible pour appliquer la mise à jour.",
        );
        return 1;
    };

    let mut last_error = String::new();
    for _ in 0..12 {
        match replace_binaries(&parsed.target_dir, &bytes) {
            Ok(()) => {
                last_error.clear();
                break;
            }
            Err(error) => {
                last_error = error;
                std::thread::sleep(Duration::from_millis(250));
            }
        }
    }
    if !last_error.is_empty() {
        log(
            &paths.vencord_dir,
            &format!("Échec de la mise à jour : {last_error}"),
        );
        return 1;
    }

    let target_exe = clean_path(&parsed.target_dir.join("VencordEX.exe"));
    log(
        &paths.vencord_dir,
        &format!(
            "Mise à jour appliquée : {} ({VERSION_TAG}).",
            target_exe.display()
        ),
    );

    if self_exe != target_exe {
        // raw_arg : cmd /c garderait sinon les guillemets externes et échouerait.
        let _ = Command::new("cmd.exe")
            .raw_arg(format!(
                "/c ping -n 2 127.0.0.1 >nul & del /f /q \"{}\"",
                self_exe.display()
            ))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();
    }

    if parsed.relaunch_manager {
        let _ = Command::new(&target_exe).arg("--manager").spawn();
    }
    0
}

fn parse_if_stale(args: &[String]) -> Option<u64> {
    let index = args
        .iter()
        .position(|arg| arg.eq_ignore_ascii_case("--if-stale"))?;
    let seconds = args.get(index + 1)?.parse::<u64>().ok()?;
    if seconds > 0 { Some(seconds) } else { None }
}

/// Mode `--update` : vérifie GitHub et applique silencieusement une version plus récente.
pub fn run_update_mode(args: &[String]) -> i32 {
    let paths = EnvPaths::detect();
    let if_stale = parse_if_stale(args);
    if let Some(seconds) = if_stale
        && last_check_recent(&paths.vencord_dir, seconds)
    {
        return 0;
    }

    let Some(_lock) = UpdateLock::acquire(&paths.vencord_dir) else {
        return 0;
    };

    let client = match reqwest::blocking::Client::builder()
        .user_agent(USER_AGENT)
        .timeout(Duration::from_secs(10))
        .redirect(reqwest::redirect::Policy::none())
        .build()
    {
        Ok(client) => client,
        Err(_) => return 0,
    };

    let Some(tag) = check_latest_tag(&client) else {
        return 0;
    };
    touch_last_check(&paths.vencord_dir);

    let Some(remote) = parse_remote_tag(&tag) else {
        return 0;
    };
    let current = local_version();
    if remote <= current {
        return 0;
    }

    let exe_path = current_exe();
    let target_dir = exe_path
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));
    log(
        &paths.vencord_dir,
        &format!("Mise à jour {tag} disponible (version locale {}).", current),
    );

    if !dir_writable(&target_dir) {
        if trigger_scheduled_task() {
            log(
                &paths.vencord_dir,
                "Mise à jour déléguée à la tâche planifiée VencordEX Update.",
            );
        } else {
            log(
                &paths.vencord_dir,
                "Dossier non modifiable et tâche planifiée absente : mise à jour reportée.",
            );
        }
        return 0;
    }

    match update::download_release_binary(&tag, current) {
        Ok(bytes) => {
            let updates_dir = paths.vencord_dir.join("updates");
            let _ = fs::create_dir_all(&updates_dir);
            cleanup_old_updates(&updates_dir);
            let version_name = tag.trim_start_matches(['v', 'V']);
            let relay_exe = updates_dir.join(format!("VencordEX-{version_name}.exe"));
            if let Err(error) = fs::write(&relay_exe, &bytes) {
                log(
                    &paths.vencord_dir,
                    &format!("Écriture du relais de mise à jour impossible : {error}"),
                );
                return 0;
            }
            match update::spawn_helper(&relay_exe, &target_dir, std::process::id(), false) {
                Ok(()) => {
                    log(
                        &paths.vencord_dir,
                        &format!("{tag} téléchargé, remplacement en arrière-plan."),
                    );
                }
                Err(error) => {
                    let _ = fs::remove_file(&relay_exe);
                    log(&paths.vencord_dir, &error);
                }
            }
        }
        Err(error) => {
            log(
                &paths.vencord_dir,
                &format!("Téléchargement de {tag} impossible : {error}"),
            );
        }
    }
    0
}

/// Construit la ligne de commande `schtasks` de création de la tâche planifiée.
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

/// Crée (ou remplace) la tâche planifiée de mise à jour silencieuse.
pub fn register_update_task(exe_path: &Path) -> Result<(), String> {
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

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("vencordex-test-{}-{}", name, sys::unique_suffix()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn extracts_tag_from_redirect_location() {
        assert_eq!(
            tag_from_location("https://github.com/t12lve/VencordEX/releases/tag/v1.2.0"),
            Some("v1.2.0".to_owned())
        );
        assert_eq!(
            tag_from_location("https://github.com/t12lve/VencordEX/releases/tag/v1.2.0?x=1"),
            Some("v1.2.0".to_owned())
        );
        assert_eq!(
            tag_from_location("https://github.com/t12lve/VencordEX/releases"),
            None
        );
        assert_eq!(tag_from_location(""), None);
    }

    #[test]
    fn parses_apply_update_arguments() {
        let args: Vec<String> = [
            "--apply-update",
            "--target-dir",
            r"C:\Program Files\VencordEX",
            "--wait-pid",
            "4242",
            "--relaunch-manager",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        let parsed = parse_apply_args(&args).unwrap();
        assert_eq!(
            parsed.target_dir,
            PathBuf::from(r"C:\Program Files\VencordEX")
        );
        assert_eq!(parsed.wait_pid, 4242);
        assert!(parsed.relaunch_manager);

        let minimal: Vec<String> = ["--target-dir", r"C:\App"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let parsed = parse_apply_args(&minimal).unwrap();
        assert_eq!(parsed.wait_pid, 0);
        assert!(!parsed.relaunch_manager);
        assert!(parse_apply_args(&["--apply-update".to_owned()]).is_none());
    }

    #[test]
    fn parses_if_stale_argument() {
        let args: Vec<String> = ["--update", "--if-stale", "60"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        assert_eq!(parse_if_stale(&args), Some(60));
        assert_eq!(parse_if_stale(&["--update".to_owned()]), None);
        assert_eq!(
            parse_if_stale(&["--if-stale".to_owned(), "nope".to_owned()]),
            None
        );
    }

    #[test]
    fn replaces_launcher_and_settings_binaries() {
        let dir = temp_dir("replace");
        fs::write(dir.join("VencordEX.exe"), b"old-main").unwrap();
        fs::write(dir.join("VencordEXSettings.exe"), b"old-settings").unwrap();
        // Un fichier en lecture seule doit pouvoir être remplacé.
        let meta = fs::metadata(dir.join("VencordEX.exe")).unwrap();
        let mut permissions = meta.permissions();
        permissions.set_readonly(true);
        fs::set_permissions(dir.join("VencordEX.exe"), permissions).unwrap();

        replace_binaries(&dir, b"new-binary").unwrap();
        assert_eq!(fs::read(dir.join("VencordEX.exe")).unwrap(), b"new-binary");
        assert_eq!(
            fs::read(dir.join("VencordEXSettings.exe")).unwrap(),
            b"new-binary"
        );
        assert!(!dir.join("VencordEX.exe.new").exists());

        // Portable sans VencordEXSettings.exe : on ne crée pas de copie inutile.
        fs::remove_file(dir.join("VencordEXSettings.exe")).unwrap();
        replace_binaries(&dir, b"newer").unwrap();
        assert_eq!(fs::read(dir.join("VencordEX.exe")).unwrap(), b"newer");
        assert!(!dir.join("VencordEXSettings.exe").exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn task_create_args_target_installed_exe() {
        let args = task_create_args(Path::new(r"C:\Program Files\VencordEX\VencordEX.exe"));
        assert!(args.contains(&"VencordEX Update".to_owned()));
        assert!(args.contains(&"HIGHEST".to_owned()));
        assert!(
            args.contains(&r#""C:\Program Files\VencordEX\VencordEX.exe" --update"#.to_owned())
        );
        let tr = args.iter().position(|a| a == "/TR").unwrap();
        assert!(args[tr + 1].ends_with("--update"));
    }

    #[test]
    fn update_lock_is_exclusive_and_released_on_drop() {
        let dir = temp_dir("lock");
        {
            let _first = UpdateLock::acquire(&dir).unwrap();
            assert!(UpdateLock::acquire(&dir).is_none());
        }
        assert!(UpdateLock::acquire(&dir).is_some());
        let _ = fs::remove_dir_all(&dir);
    }
}
