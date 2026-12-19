//! Construction de la commande de lancement de Discord.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Retourne (programme, arguments, dossier de travail).
/// Priorité à `Update.exe --processStart Discord.exe` (initialisation Squirrel complète),
/// puis repli sur `Discord.exe` de la dernière version.
pub fn build_launch_command(
    discord_dir: &Path,
    app_dir: Option<&Path>,
    passed_args: &[String],
) -> Option<(PathBuf, Vec<OsString>, PathBuf)> {
    let update_exe = discord_dir.join("Update.exe");
    if update_exe.is_file() {
        let mut args: Vec<OsString> = vec!["--processStart".into(), "Discord.exe".into()];
        if !passed_args.is_empty() {
            args.push("--process-start-args".into());
            args.push(passed_args.join(" ").into());
        }
        return Some((update_exe, args, discord_dir.to_path_buf()));
    }

    if let Some(app_dir) = app_dir {
        let discord_exe = app_dir.join("Discord.exe");
        if discord_exe.is_file() {
            return Some((
                discord_exe,
                passed_args.iter().map(OsString::from).collect(),
                app_dir.to_path_buf(),
            ));
        }
    }
    None
}

/// Lance Discord sans attendre sa fermeture.
pub fn launch_discord(
    discord_dir: &Path,
    app_dir: Option<&Path>,
    passed_args: &[String],
) -> Result<(), String> {
    let Some((program, args, cwd)) = build_launch_command(discord_dir, app_dir, passed_args) else {
        return Err(
            "Impossible de lancer Discord : Update.exe et Discord.exe sont introuvables."
                .to_owned(),
        );
    };
    Command::new(&program)
        .args(&args)
        .current_dir(&cwd)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Impossible de lancer Discord : {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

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
    fn prefers_update_exe_with_process_start_args() {
        let discord = temp_dir("launch-update");
        let app = discord.join("app-1.0.9275");
        fs::create_dir_all(&app).unwrap();
        fs::write(discord.join("Update.exe"), b"x").unwrap();
        fs::write(app.join("Discord.exe"), b"x").unwrap();

        let (program, args, cwd) =
            build_launch_command(&discord, Some(&app), &["--foo".into(), "bar baz".into()])
                .unwrap();
        assert_eq!(program, discord.join("Update.exe"));
        assert_eq!(
            args,
            vec![
                OsString::from("--processStart"),
                OsString::from("Discord.exe"),
                OsString::from("--process-start-args"),
                OsString::from("--foo bar baz"),
            ]
        );
        assert_eq!(cwd, discord);
        let _ = fs::remove_dir_all(&discord);
    }

    #[test]
    fn falls_back_to_direct_exe() {
        let discord = temp_dir("launch-direct");
        let app = discord.join("app-1.0.9275");
        fs::create_dir_all(&app).unwrap();
        fs::write(app.join("Discord.exe"), b"x").unwrap();

        let (program, args, cwd) =
            build_launch_command(&discord, Some(&app), &["--lang".into(), "fr".into()]).unwrap();
        assert_eq!(program, app.join("Discord.exe"));
        assert_eq!(args, vec![OsString::from("--lang"), OsString::from("fr")]);
        assert_eq!(cwd, app);

        assert!(build_launch_command(&discord, None, &[]).is_none());
        let _ = fs::remove_dir_all(&discord);
    }
}
