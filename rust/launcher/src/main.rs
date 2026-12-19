#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::Path;

use vencordex::app::{self, LogLine, StartMode};
use vencordex::autoupdate;
use vencordex::core;
use vencordex::paths::{self, EnvPaths};
use vencordex::sys;

/// Préfixes d'options internes retirées des arguments transmis à Discord.
const INTERNAL_PREFIXES: [&str; 12] = [
    "--test",
    "--preview",
    "--force",
    "--repair",
    "--gui",
    "--manager",
    "--settings",
    "--service",
    "--autopatch",
    "--uninstall",
    "--update",
    "--apply-update",
];

fn filter_passed_args(args: &[String]) -> Vec<String> {
    args.iter()
        .filter(|arg| {
            let lower = arg.to_ascii_lowercase();
            !INTERNAL_PREFIXES
                .iter()
                .any(|prefix| lower.starts_with(prefix))
        })
        .cloned()
        .collect()
}

fn main() {
    let raw_args: Vec<String> = std::env::args().skip(1).collect();
    let paths = EnvPaths::detect();
    let exe_path = paths::current_exe();

    // Désinstallation : dialogue natif, puis sortie.
    if raw_args
        .iter()
        .any(|a| a.eq_ignore_ascii_case("--uninstall"))
    {
        let dir = exe_path
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| Path::new(".").to_path_buf());
        core::run_uninstall(&paths, &dir);
    }

    // Modes silencieux de mise à jour automatique (tâche planifiée ou relais).
    if raw_args.iter().any(|a| a.eq_ignore_ascii_case("--update")) {
        std::process::exit(autoupdate::run_update_mode(&raw_args));
    }
    if raw_args
        .iter()
        .any(|a| a.eq_ignore_ascii_case("--apply-update"))
    {
        std::process::exit(autoupdate::run_apply_update(&raw_args));
    }

    // Vérification silencieuse en arrière-plan à chaque lancement réel.
    let test_invocation = raw_args.iter().any(|a| {
        a.eq_ignore_ascii_case("--test")
            || a.eq_ignore_ascii_case("--preview")
            || a.eq_ignore_ascii_case("--test-confirm")
    });
    if !test_invocation {
        autoupdate::spawn_background_update(&exe_path);
    }

    // Mode service : auto-patch silencieux puis lancement de Discord, sans interface.
    if raw_args
        .iter()
        .any(|a| a.eq_ignore_ascii_case("--service") || a.eq_ignore_ascii_case("--autopatch"))
    {
        let passed = filter_passed_args(&raw_args);
        std::process::exit(core::run_service(&paths, &passed));
    }

    let exe_stem = exe_path
        .file_stem()
        .map(|s| s.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    let has = |flag: &str| raw_args.iter().any(|a| a.eq_ignore_ascii_case(flag));

    let manager_mode = exe_stem.contains("settings")
        || has("--gui")
        || has("--manager")
        || has("--settings")
        || sys::is_key_down(sys::VK_CONTROL);
    let test_mode = has("--test") || has("--preview") || sys::is_key_down(sys::VK_SHIFT);
    let test_confirm = has("--test-confirm");
    let force_patch = has("--force") || has("--repair");
    let passed_args = filter_passed_args(&raw_args);

    if manager_mode {
        app::run(StartMode::Manager { initial_log: None }, paths, exe_path);
        return;
    }

    if test_mode {
        if test_confirm {
            app::run(
                StartMode::Confirm {
                    test_only: true,
                    passed_args,
                },
                paths,
                exe_path,
            );
        } else {
            app::run(
                StartMode::Preloader {
                    test: true,
                    passed_args,
                },
                paths,
                exe_path,
            );
        }
        return;
    }

    // Détection : version Discord la plus récente, marqueurs .first-run, état du patch.
    let (_, latest) = core::detect_all(&paths);
    let Some(latest_app) = latest else {
        app::run(
            StartMode::Manager {
                initial_log: Some(LogLine::error(format!(
                    "Discord est introuvable dans {}. Installez Discord puis réessayez.",
                    paths.discord_dir.display()
                ))),
            },
            paths,
            exe_path,
        );
        return;
    };

    let needs_patch = force_patch || vencordex::discord::patch_state(&latest_app.dir).needs_patch;

    // Cas 1 : Discord est déjà patché -> lancement instantané, aucune fenêtre.
    if !needs_patch {
        match core::launch_with_markers(&paths, Some(&latest_app), &passed_args) {
            Ok(()) => std::process::exit(0),
            Err(err) => app::run(
                StartMode::Manager {
                    initial_log: Some(LogLine::error(err)),
                },
                paths,
                exe_path,
            ),
        }
        return;
    }

    // Cas 2 : patch nécessaire et Discord ouvert -> dialogue de confirmation.
    if vencordex::discord::is_discord_running() {
        app::run(
            StartMode::Confirm {
                test_only: false,
                passed_args,
            },
            paths,
            exe_path,
        );
    } else {
        // Cas 3 : patch nécessaire et Discord fermé -> préchargeur puis lancement.
        app::run(
            StartMode::Preloader {
                test: false,
                passed_args,
            },
            paths,
            exe_path,
        );
    }
}
