//! Sauvegarde et restauration ZIP des préférences Vencord (settings + thèmes).

use std::fs::{self, File};
use std::io::{self, Read};
use std::path::Path;

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::sys;

const MAX_ZIP_ENTRIES: usize = 10_000;
const MAX_ENTRY_BYTES: u64 = 64 * 1024 * 1024;
const MAX_TOTAL_BYTES: u64 = 256 * 1024 * 1024;

fn copy_dir_all(src: &Path, dst: &Path) -> io::Result<()> {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        let target = dst.join(entry.file_name());
        if file_type.is_dir() {
            copy_dir_all(&entry.path(), &target)?;
        } else if file_type.is_file() {
            fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

fn zip_dir(
    zip: &mut ZipWriter<File>,
    base: &Path,
    rel: &Path,
    options: SimpleFileOptions,
) -> Result<(), String> {
    let dir_path = base.join(rel);
    let name = rel.to_string_lossy().replace('\\', "/");
    if !name.is_empty() {
        zip.add_directory(format!("{name}/"), options)
            .map_err(|e| format!("Écriture ZIP impossible : {e}"))?;
    }
    let entries = fs::read_dir(&dir_path)
        .map_err(|e| format!("Lecture de {} impossible : {e}", dir_path.display()))?;
    for entry in entries {
        let entry =
            entry.map_err(|e| format!("Lecture de {} impossible : {e}", dir_path.display()))?;
        let file_type = entry.file_type().map_err(|e| e.to_string())?;
        let child_rel = rel.join(entry.file_name());
        if file_type.is_dir() {
            zip_dir(zip, base, &child_rel, options)?;
        } else if file_type.is_file() {
            let entry_name = child_rel.to_string_lossy().replace('\\', "/");
            zip.start_file(&entry_name, options)
                .map_err(|e| format!("Écriture ZIP impossible : {e}"))?;
            let mut file = File::open(entry.path())
                .map_err(|e| format!("Lecture de {} impossible : {e}", entry.path().display()))?;
            io::copy(&mut file, zip).map_err(|e| format!("Écriture ZIP impossible : {e}"))?;
        }
    }
    Ok(())
}

/// Crée `%APPDATA%\Vencord\backups\VencordEX-Backup-<horodatage>.zip`.
/// Retourne le nom du fichier créé.
pub fn backup_preferences(vencord_dir: &Path) -> Result<String, String> {
    let backups_dir = vencord_dir.join("backups");
    fs::create_dir_all(&backups_dir)
        .map_err(|e| format!("Création du dossier de sauvegardes impossible : {e}"))?;

    let file_name = format!("VencordEX-Backup-{}.zip", sys::local_timestamp());
    let zip_path = backups_dir.join(&file_name);

    let staging = std::env::temp_dir().join(format!("VencordEX_Backup_{}", sys::unique_suffix()));
    fs::create_dir_all(&staging).map_err(|e| format!("Dossier temporaire impossible : {e}"))?;

    let result = (|| -> Result<(), String> {
        for sub in ["settings", "themes"] {
            let src = vencord_dir.join(sub);
            if src.is_dir() {
                copy_dir_all(&src, &staging.join(sub))
                    .map_err(|e| format!("Copie de {sub} impossible : {e}"))?;
            }
        }

        let file = File::create(&zip_path)
            .map_err(|e| format!("Création de l'archive impossible : {e}"))?;
        let mut zip = ZipWriter::new(file);
        let options = SimpleFileOptions::default()
            .compression_method(CompressionMethod::Deflated)
            .unix_permissions(0o644);
        zip_dir(&mut zip, &staging, Path::new(""), options)?;
        zip.finish()
            .map_err(|e| format!("Finalisation de l'archive impossible : {e}"))?;
        Ok(())
    })();

    let _ = fs::remove_dir_all(&staging);
    match result {
        Ok(()) => Ok(file_name),
        Err(err) => {
            let _ = fs::remove_file(&zip_path);
            Err(err)
        }
    }
}

/// Extrait une archive de sauvegarde et recopie `settings` et `themes` dans `Vencord`.
/// Refuse tout chemin qui sortirait du dossier temporaire (zip slip) et borne la taille.
pub fn restore_preferences(zip_path: &Path, vencord_dir: &Path) -> Result<(), String> {
    let file =
        File::open(zip_path).map_err(|e| format!("Ouverture de l'archive impossible : {e}"))?;
    let mut archive = ZipArchive::new(file).map_err(|e| format!("Archive ZIP invalide : {e}"))?;
    if archive.len() > MAX_ZIP_ENTRIES {
        return Err("Archive ZIP refusée : trop de fichiers.".to_owned());
    }

    let staging = std::env::temp_dir().join(format!("VencordEX_Restore_{}", sys::unique_suffix()));
    fs::create_dir_all(&staging).map_err(|e| format!("Dossier temporaire impossible : {e}"))?;

    let result = (|| -> Result<(), String> {
        let mut total: u64 = 0;
        for i in 0..archive.len() {
            let mut entry = archive
                .by_index(i)
                .map_err(|e| format!("Lecture de l'archive impossible : {e}"))?;
            let Some(relative) = entry.enclosed_name() else {
                return Err("Archive ZIP refusée : chemin de fichier invalide.".to_owned());
            };
            let out_path = staging.join(&relative);
            if entry.is_dir() {
                fs::create_dir_all(&out_path).map_err(|e| e.to_string())?;
                continue;
            }
            let size = entry.size();
            total = total.saturating_add(size);
            if size > MAX_ENTRY_BYTES || total > MAX_TOTAL_BYTES {
                return Err("Archive ZIP refusée : taille de contenu excessive.".to_owned());
            }
            if let Some(parent) = out_path.parent() {
                fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            let mut out = File::create(&out_path).map_err(|e| e.to_string())?;
            let mut limited = (&mut entry).take(MAX_ENTRY_BYTES + 1);
            let copied = io::copy(&mut limited, &mut out).map_err(|e| e.to_string())?;
            if copied > MAX_ENTRY_BYTES {
                return Err("Archive ZIP refusée : taille de contenu excessive.".to_owned());
            }
        }

        for sub in ["settings", "themes"] {
            let src = staging.join(sub);
            if src.is_dir() {
                let dst = vencord_dir.join(sub);
                copy_dir_all(&src, &dst)
                    .map_err(|e| format!("Restauration de {sub} impossible : {e}"))?;
            }
        }
        Ok(())
    })();

    let _ = fs::remove_dir_all(&staging);
    result
}

/// Copie récursive exposée pour les tests.
pub fn copy_tree(src: &Path, dst: &Path) -> io::Result<()> {
    copy_dir_all(src, dst)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::path::PathBuf;

    fn temp_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("vencordex-test-{}-{}", name, sys::unique_suffix()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn backup_then_restore_roundtrip() {
        let root = temp_dir("backup");
        let vencord = root.join("Vencord");
        fs::create_dir_all(vencord.join("settings")).unwrap();
        fs::create_dir_all(vencord.join("themes").join("nested")).unwrap();
        fs::write(vencord.join("settings").join("settings.json"), r#"{"a":1}"#).unwrap();
        fs::write(
            vencord.join("themes").join("nested").join("t.theme.css"),
            "body{}",
        )
        .unwrap();

        let name = backup_preferences(&vencord).unwrap();
        assert!(name.starts_with("VencordEX-Backup-") && name.ends_with(".zip"));
        let zip_path = vencord.join("backups").join(&name);
        assert!(zip_path.is_file());

        // Nouveau profil vierge puis restauration.
        let vencord2 = root.join("Vencord2");
        restore_preferences(&zip_path, &vencord2).unwrap();
        assert_eq!(
            fs::read_to_string(vencord2.join("settings").join("settings.json")).unwrap(),
            r#"{"a":1}"#
        );
        assert_eq!(
            fs::read_to_string(vencord2.join("themes").join("nested").join("t.theme.css")).unwrap(),
            "body{}"
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn rejects_path_traversal_entries() {
        let root = temp_dir("zipslip");
        let evil_zip = root.join("evil.zip");
        {
            // On écrit une entrée valide de même longueur puis on remplace son nom
            // par "../evil.txt" dans les en-têtes (même nombre d'octets).
            let file = File::create(&evil_zip).unwrap();
            let mut zip = ZipWriter::new(file);
            zip.start_file("xx/evil.txt", SimpleFileOptions::default())
                .unwrap();
            zip.write_all(b"pwned").unwrap();
            zip.finish().unwrap();
            let mut bytes = fs::read(&evil_zip).unwrap();
            for chunk in bytes.windows(11) {
                let _ = chunk;
            }
            let needle = b"xx/evil.txt";
            let replacement = b"../evil.txt";
            let mut i = 0;
            while i + needle.len() <= bytes.len() {
                if &bytes[i..i + needle.len()] == needle {
                    bytes[i..i + needle.len()].copy_from_slice(replacement);
                    i += needle.len();
                } else {
                    i += 1;
                }
            }
            fs::write(&evil_zip, bytes).unwrap();
        }
        let dest = root.join("Vencord");
        let result = restore_preferences(&evil_zip, &dest);
        assert!(result.is_err(), "une archive avec .. doit être refusée");
        assert!(!root.join("evil.txt").exists());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn rejects_non_zip_files() {
        let root = temp_dir("notzip");
        let bad = root.join("bad.zip");
        fs::write(&bad, b"not a zip").unwrap();
        let result = restore_preferences(&bad, &root.join("Vencord"));
        assert!(result.is_err());
        let _ = fs::remove_dir_all(&root);
    }
}
