//! Vérification des mises à jour GitHub, téléchargement vérifié et remplacement des binaires.

use std::fs;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use sha2::{Digest, Sha256};

use crate::paths::clean_path;
use crate::sys;
use crate::version::{Version, parse_remote_tag};

pub const GITHUB_REPO: &str = "t12lve/VencordEX";
pub const USER_AGENT: &str = "VencordEX-AutoUpdater";
pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;
pub const MIN_BINARY_SIZE: usize = 100_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReleaseInfo {
    pub tag_name: String,
    pub html_url: String,
    pub exe_url: String,
    pub exe_digest: Option<String>,
    pub parsed: Option<Version>,
    pub is_newer: bool,
}

/// Analyse la réponse JSON de `releases/latest`.
pub fn parse_release_json(json: &str, current: Version) -> Option<ReleaseInfo> {
    let root: serde_json::Value = serde_json::from_str(json).ok()?;
    let tag_name = root
        .get("tag_name")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_owned();
    let html_url = root
        .get("html_url")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_owned();

    let mut exe_url = String::new();
    let mut exe_digest = None;
    if let Some(assets) = root.get("assets").and_then(|v| v.as_array()) {
        for asset in assets {
            let name = asset.get("name").and_then(|v| v.as_str()).unwrap_or("");
            if name.eq_ignore_ascii_case("VencordEX.exe") {
                exe_url = asset
                    .get("browser_download_url")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_owned();
                exe_digest = asset
                    .get("digest")
                    .and_then(|v| v.as_str())
                    .map(str::to_owned);
                break;
            }
        }
    }

    let parsed = parse_remote_tag(&tag_name);
    let is_newer = parsed.is_some_and(|v| v > current);
    Some(ReleaseInfo {
        tag_name,
        html_url,
        exe_url,
        exe_digest,
        parsed,
        is_newer,
    })
}

/// Interroge l'API GitHub (délai 6 s, échec silencieux).
pub fn check_github_update(current: Version) -> Option<ReleaseInfo> {
    let client = reqwest::blocking::Client::builder()
        .user_agent(USER_AGENT)
        .timeout(Duration::from_secs(6))
        .build()
        .ok()?;
    let url = format!("https://api.github.com/repos/{GITHUB_REPO}/releases/latest");
    let response = client.get(url).send().ok()?.error_for_status().ok()?;
    let body = response.text().ok()?;
    parse_release_json(&body, current)
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// Contrôle un binaire téléchargé : taille minimale, en-tête PE `MZ` et empreinte SHA-256
/// si GitHub fournit un digest d'asset.
pub fn verify_binary(bytes: &[u8], digest: Option<&str>) -> Result<(), String> {
    if bytes.len() < MIN_BINARY_SIZE {
        return Err("Binaire téléchargé corrompu ou incomplet.".to_owned());
    }
    if &bytes[..2] != b"MZ" {
        return Err("Le fichier téléchargé n'est pas un exécutable Windows valide.".to_owned());
    }
    if let Some(digest) = digest {
        let expected = digest
            .trim()
            .strip_prefix("sha256:")
            .unwrap_or(digest.trim())
            .to_ascii_lowercase();
        if expected.len() == 64 {
            let actual = sha256_hex(bytes);
            if actual != expected {
                return Err("Empreinte SHA-256 du binaire téléchargé incorrecte.".to_owned());
            }
        }
    }
    Ok(())
}

/// Télécharge un binaire et le vérifie.
pub fn download_binary(url: &str, digest: Option<&str>) -> Result<Vec<u8>, String> {
    let client = reqwest::blocking::Client::builder()
        .user_agent(USER_AGENT)
        .timeout(Duration::from_secs(180))
        .build()
        .map_err(|e| format!("Initialisation du téléchargement impossible : {e}"))?;
    let response = client
        .get(url)
        .send()
        .map_err(|e| format!("Téléchargement de la mise à jour impossible : {e}"))?;
    if !response.status().is_success() {
        return Err(format!(
            "Téléchargement de la mise à jour impossible (HTTP {}).",
            response.status().as_u16()
        ));
    }
    let data = response
        .bytes()
        .map_err(|e| format!("Téléchargement de la mise à jour interrompu : {e}"))?;
    verify_binary(&data, digest)?;
    Ok(data.to_vec())
}

/// URL immuable d'un asset pour un tag précis (évite tout décalage du cache `latest`).
pub fn release_asset_url(tag: &str) -> String {
    format!("https://github.com/{GITHUB_REPO}/releases/download/{tag}/VencordEX.exe")
}

/// Vrai si la release renvoyée par l'API correspond bien au tag attendu.
pub fn api_release_matches_tag(release: &ReleaseInfo, expected_tag: &str) -> bool {
    release.parsed.is_some() && release.parsed == parse_remote_tag(expected_tag)
}

/// Télécharge le VencordEX.exe du tag demandé. L'URL directe du tag sert de source ;
/// l'API n'apporte que le digest SHA-256, et seulement si elle décrit le même tag.
pub fn download_release_binary(tag: &str, current: Version) -> Result<Vec<u8>, String> {
    let mut url = release_asset_url(tag);
    let mut digest: Option<String> = None;
    if let Some(release) = check_github_update(current)
        && api_release_matches_tag(&release, tag)
    {
        if !release.exe_url.is_empty() {
            url = release.exe_url;
        }
        digest = release.exe_digest;
    }
    download_binary(&url, digest.as_deref())
}

pub enum UpdateOutcome {
    /// Aucun binaire dans la release : ouverture de la page GitHub.
    Redirected,
    /// Le relais de remplacement est lancé ; l'application doit se fermer.
    Started,
}

/// Construit les arguments du processus relais `--apply-update`.
pub fn apply_helper_args(target_dir: &Path, wait_pid: u32, relaunch_manager: bool) -> Vec<String> {
    let mut args = vec![
        "--apply-update".to_owned(),
        "--target-dir".to_owned(),
        target_dir.to_string_lossy().into_owned(),
        "--wait-pid".to_owned(),
        wait_pid.to_string(),
    ];
    if relaunch_manager {
        args.push("--relaunch-manager".to_owned());
    }
    args
}

/// Lance un exécutable relais (le nouveau binaire téléchargé) sans fenêtre.
pub fn spawn_helper(
    helper_exe: &Path,
    target_dir: &Path,
    wait_pid: u32,
    relaunch_manager: bool,
) -> Result<(), String> {
    Command::new(helper_exe)
        .args(apply_helper_args(target_dir, wait_pid, relaunch_manager))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Lancement du relais de mise à jour impossible : {e}"))
}

/// Télécharge la nouvelle version, l'écrit dans un fichier temporaire et lance le relais.
/// `relaunch_manager` relance le Centre de contrôle une fois le remplacement terminé.
pub fn apply_update(
    release: &ReleaseInfo,
    current_exe: &Path,
    relaunch_manager: bool,
) -> Result<UpdateOutcome, String> {
    if release.exe_url.is_empty() {
        sys::open_url(&release.html_url);
        return Ok(UpdateOutcome::Redirected);
    }

    let data = download_binary(&release.exe_url, release.exe_digest.as_deref())?;
    let temp_exe: PathBuf =
        std::env::temp_dir().join(format!("VencordEX_Update_{}.exe", sys::unique_suffix()));
    fs::write(&temp_exe, &data)
        .map_err(|e| format!("Écriture du binaire téléchargé impossible : {e}"))?;

    let current_exe = clean_path(current_exe);
    let app_dir = current_exe
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));

    if let Err(err) = spawn_helper(&temp_exe, &app_dir, std::process::id(), relaunch_manager) {
        let _ = fs::remove_file(&temp_exe);
        return Err(err);
    }
    Ok(UpdateOutcome::Started)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_release_with_asset_and_digest() {
        let json = r#"{
            "tag_name": "v1.2.0",
            "html_url": "https://github.com/t12lve/VencordEX/releases/tag/v1.2.0",
            "assets": [
                {"name": "VencordEX-Setup.exe", "browser_download_url": "https://example/setup.exe"},
                {"name": "vencordex.exe", "browser_download_url": "https://example/VencordEX.exe", "digest": "sha256:abc"}
            ]
        }"#;
        let release = parse_release_json(json, Version::new(1, 1, 2)).unwrap();
        assert_eq!(release.tag_name, "v1.2.0");
        assert_eq!(release.exe_url, "https://example/VencordEX.exe");
        assert_eq!(release.exe_digest.as_deref(), Some("sha256:abc"));
        assert!(release.is_newer);
        assert_eq!(release.parsed, Some(Version([1, 2, 0, 0])));
    }

    #[test]
    fn same_or_older_release_is_not_newer() {
        let json = r#"{"tag_name":"v1.1.2","html_url":"","assets":[]}"#;
        let release = parse_release_json(json, Version::new(1, 1, 2)).unwrap();
        assert!(!release.is_newer);
        assert!(release.exe_url.is_empty());

        let json = r#"{"tag_name":"v1.0.9","html_url":"","assets":[]}"#;
        assert!(
            !parse_release_json(json, Version::new(1, 1, 2))
                .unwrap()
                .is_newer
        );

        assert!(parse_release_json("not json", Version::new(1, 1, 2)).is_none());
    }

    #[test]
    fn asset_url_is_tag_specific_and_api_must_match_tag() {
        assert_eq!(
            release_asset_url("v1.2.0"),
            "https://github.com/t12lve/VencordEX/releases/download/v1.2.0/VencordEX.exe"
        );
        let json = r#"{"tag_name":"v1.1.1","html_url":"","assets":[{"name":"VencordEX.exe","browser_download_url":"https://example/old.exe"}]}"#;
        let old_release = parse_release_json(json, Version::new(1, 2, 0)).unwrap();
        assert!(!api_release_matches_tag(&old_release, "v1.2.0"));
        assert!(api_release_matches_tag(&old_release, "1.1.1"));
        let json = r#"{"tag_name":"v1.2.0","html_url":"","assets":[]}"#;
        let good = parse_release_json(json, Version::new(1, 1, 9)).unwrap();
        assert!(api_release_matches_tag(&good, "v1.2.0"));
    }

    #[test]
    fn verifies_size_pe_header_and_digest() {
        let mut fake = vec![0u8; MIN_BINARY_SIZE];
        fake[0] = b'M';
        fake[1] = b'Z';
        assert!(verify_binary(&fake, None).is_ok());
        let digest = format!("sha256:{}", sha256_hex(&fake));
        assert!(verify_binary(&fake, Some(&digest)).is_ok());
        let wrong = format!("sha256:{}", "0".repeat(64));
        assert!(verify_binary(&fake, Some(&wrong)).is_err());
        assert!(verify_binary(b"tiny", None).is_err());
        let mut no_mz = fake.clone();
        no_mz[0] = b'X';
        assert!(verify_binary(&no_mz, None).is_err());
    }

    #[test]
    fn helper_args_carry_target_and_wait_pid() {
        let args = apply_helper_args(Path::new(r"C:\Program Files\VencordEX"), 4242, true);
        assert_eq!(
            args,
            vec![
                "--apply-update",
                "--target-dir",
                r"C:\Program Files\VencordEX",
                "--wait-pid",
                "4242",
                "--relaunch-manager",
            ]
        );
        let args = apply_helper_args(Path::new(r"C:\App"), 7, false);
        assert!(!args.iter().any(|a| a == "--relaunch-manager"));
    }
}
