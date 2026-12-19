//! Centre de contrôle : état en direct, actions de maintenance, sauvegardes et mises à jour.

use std::path::PathBuf;

use eframe::egui::{self, Align2, Pos2, Rect, Ui, Vec2};

use vencordex_ui::icons::{Icon, paint as paint_icon};
use vencordex_ui::theme::*;
use vencordex_ui::widgets::{self, ButtonSpec, Variant};

use crate::app::{AppCtx, BgMsg, LogKind, LogLine, ScreenAction};
use crate::core::{self, StatusInfo, VERSION_STR};
use crate::update::{ReleaseInfo, UpdateOutcome};

pub const WINDOW_SIZE: (f32, f32) = (760.0, 500.0);
const W: f32 = WINDOW_SIZE.0;
const M: f32 = 24.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ManagerJob {
    Patch,
    RestoreDiscord,
    InstallOpenAsar,
    UninstallOpenAsar,
    Backup,
    Restore,
    LinkShortcuts,
    RestoreShortcuts,
    Launch,
    ApplyUpdate,
}

enum UpdateUi {
    Checking,
    Idle { up_to_date: bool },
    Available(ReleaseInfo),
}

enum ManagerCmd {
    Job(ManagerJob),
    RestoreZip,
    UpdateAction,
    OpenBackupsFolder,
}

pub struct ManagerState {
    status: StatusInfo,
    log: LogLine,
    busy: Option<ManagerJob>,
    update: UpdateUi,
    update_manual: bool,
    applying_update: Option<ReleaseInfo>,
}

fn spawn_update_check(data: &AppCtx) {
    let tx = data.tx.clone();
    let repaint = data.egui_ctx.clone();
    std::thread::spawn(move || {
        let result = crate::update::check_github_update(core::CURRENT_VERSION);
        let _ = tx.send(BgMsg::UpdateChecked(result));
        repaint.request_repaint();
    });
}

impl ManagerState {
    pub fn new(data: &AppCtx, initial_log: Option<LogLine>) -> Self {
        let (status, _) = core::detect_all(&data.paths);
        let state = Self {
            status,
            log: initial_log.unwrap_or_else(|| LogLine::info("Prêt.")),
            busy: None,
            update: UpdateUi::Checking,
            update_manual: false,
            applying_update: None,
        };
        spawn_update_check(data);
        state
    }

    pub fn on_msg(&mut self, msg: BgMsg, data: &AppCtx) -> ScreenAction {
        match msg {
            BgMsg::UpdateChecked(result) => {
                let manual = self.update_manual;
                match result {
                    Some(release) if release.is_newer => {
                        let tag = release.tag_name.clone();
                        self.log = LogLine::info(format!("Mise à jour {tag} disponible."));
                        self.update = UpdateUi::Available(release);
                    }
                    Some(_) => {
                        self.update = UpdateUi::Idle { up_to_date: true };
                        if manual {
                            self.log =
                                LogLine::success(format!("VencordEX est à jour (v{VERSION_STR})."));
                        }
                    }
                    None => {
                        self.update = UpdateUi::Idle { up_to_date: false };
                        if manual {
                            self.log = LogLine::error(
                                "Vérification des mises à jour impossible. Vérifiez votre connexion.",
                            );
                        }
                    }
                }
            }
            BgMsg::UpdateApplied(result) => {
                self.applying_update = None;
                match result {
                    Ok(UpdateOutcome::Started) => {
                        self.log =
                            LogLine::info("Installation de la mise à jour et relance en cours…");
                        return ScreenAction::Exit;
                    }
                    Ok(UpdateOutcome::Redirected) => {
                        self.log =
                            LogLine::info("Redirection vers GitHub pour le téléchargement manuel.");
                    }
                    Err(err) => {
                        self.log = LogLine::error(format!(
                            "Échec de l'installation de la mise à jour : {err}"
                        ));
                    }
                }
            }
            BgMsg::ManagerDone { job, result, exit } => {
                let _ = job;
                self.busy = None;
                self.status = core::detect_all(&data.paths).0;
                match result {
                    Ok(message) => {
                        if !message.is_empty() {
                            self.log = LogLine::success(message);
                        }
                        if exit {
                            return ScreenAction::Exit;
                        }
                    }
                    Err(err) => {
                        self.log = LogLine::error(err);
                    }
                }
            }
            _ => {}
        }
        ScreenAction::None
    }

    fn disabled(&self) -> bool {
        self.busy.is_some() || self.applying_update.is_some()
    }

    fn start_job(&mut self, job: ManagerJob, zip: Option<PathBuf>, data: &AppCtx) {
        if self.busy.is_some() {
            return;
        }
        self.busy = Some(job);
        self.log = LogLine::info(match job {
            ManagerJob::Patch => "Application du patch Vencord…".to_owned(),
            ManagerJob::RestoreDiscord => "Retrait du patch Vencord…".to_owned(),
            ManagerJob::InstallOpenAsar => "Installation d'OpenAsar…".to_owned(),
            ManagerJob::UninstallOpenAsar => "Désinstallation d'OpenAsar…".to_owned(),
            ManagerJob::Backup => "Sauvegarde des préférences…".to_owned(),
            ManagerJob::Restore => "Restauration de la sauvegarde…".to_owned(),
            ManagerJob::LinkShortcuts => "Configuration des raccourcis…".to_owned(),
            ManagerJob::RestoreShortcuts => "Restauration des raccourcis d'origine…".to_owned(),
            ManagerJob::Launch => {
                if self.status.patched {
                    "Lancement de Discord…".to_owned()
                } else {
                    "Application du patch Vencord avant le lancement…".to_owned()
                }
            }
            ManagerJob::ApplyUpdate => "Mise à jour…".to_owned(),
        });

        let tx = data.tx.clone();
        let repaint = data.egui_ctx.clone();
        let paths = data.paths.clone();
        let exe_path = data.exe_path.clone();

        std::thread::spawn(move || {
            let mut exit = false;
            let result: Result<String, String> = match job {
                ManagerJob::Patch => core::patch_discord(&paths)
                    .map(|_| "Discord a été patché avec Vencord.".to_owned()),
                ManagerJob::RestoreDiscord => core::restore_discord(&paths)
                    .map(|_| "Discord a été restauré à l'état officiel.".to_owned()),
                ManagerJob::InstallOpenAsar => {
                    core::install_openasar(&paths).map(|_| "OpenAsar installé.".to_owned())
                }
                ManagerJob::UninstallOpenAsar => {
                    core::uninstall_openasar(&paths).map(|_| "OpenAsar retiré.".to_owned())
                }
                ManagerJob::Backup => {
                    core::perform_backup(&paths).map(|name| format!("Sauvegarde créée : {name}"))
                }
                ManagerJob::Restore => match zip {
                    Some(zip) => crate::backup::restore_preferences(&zip, &paths.vencord_dir)
                        .map(|_| "Préférences et thèmes restaurés.".to_owned()),
                    None => Err("Aucune sauvegarde sélectionnée.".to_owned()),
                },
                ManagerJob::LinkShortcuts => {
                    crate::shortcuts::configure_all_shortcuts(&paths, &exe_path)
                        .map(|_| "Raccourcis Discord liés à VencordEX.".to_owned())
                }
                ManagerJob::RestoreShortcuts => {
                    crate::shortcuts::restore_original_shortcuts(&paths)
                        .map(|_| "Raccourcis officiels de Discord restaurés.".to_owned())
                }
                ManagerJob::Launch => {
                    let result = (|| -> Result<String, String> {
                        let latest = crate::discord::latest_app_dir(&paths.discord_dir)
                            .ok_or_else(|| "Discord est introuvable.".to_owned())?;
                        crate::discord::ensure_first_run_markers(
                            &paths.local_app_data,
                            &paths.app_data,
                            Some(&latest),
                        );
                        let state = crate::discord::patch_state(&latest.dir);
                        if state.needs_patch {
                            core::patch_discord(&paths)
                                .map_err(|e| format!("Patch automatique impossible : {e}"))?;
                            crate::discord::ensure_first_run_markers(
                                &paths.local_app_data,
                                &paths.app_data,
                                Some(&latest),
                            );
                        }
                        core::launch_with_markers(&paths, Some(&latest), &[])?;
                        Ok("Discord est lancé.".to_owned())
                    })();
                    if result.is_ok() {
                        exit = true;
                    }
                    result
                }
                ManagerJob::ApplyUpdate => unreachable!("la mise à jour passe par UpdateApplied"),
            };
            let _ = tx.send(BgMsg::ManagerDone { job, result, exit });
            repaint.request_repaint();
        });
    }

    fn run_update_action(&mut self, data: &AppCtx) {
        match &self.update {
            UpdateUi::Checking => {}
            UpdateUi::Idle { .. } => {
                self.update_manual = true;
                self.update = UpdateUi::Checking;
                self.log = LogLine::info("Vérification des mises à jour sur GitHub…");
                spawn_update_check(data);
            }
            UpdateUi::Available(release) => {
                let release = release.clone();
                let answer = crate::sys::message_box(
                    "Mise à jour de VencordEX",
                    &format!(
                        "Voulez-vous télécharger et installer la mise à jour {} de VencordEX ?\n\nL'application va se fermer, remplacer le binaire et se relancer.",
                        release.tag_name
                    ),
                    crate::sys::MB_YESNO | crate::sys::MB_ICONQUESTION,
                );
                if answer == crate::sys::IDYES {
                    self.log =
                        LogLine::info(format!("Téléchargement de {} en cours…", release.tag_name));
                    self.applying_update = Some(release.clone());
                    let tx = data.tx.clone();
                    let repaint = data.egui_ctx.clone();
                    let exe_path = data.exe_path.clone();
                    std::thread::spawn(move || {
                        let result = crate::update::apply_update(&release, &exe_path, true);
                        let _ = tx.send(BgMsg::UpdateApplied(result));
                        repaint.request_repaint();
                    });
                }
            }
        }
    }

    fn execute(&mut self, cmd: ManagerCmd, data: &AppCtx) -> ScreenAction {
        match cmd {
            ManagerCmd::Job(job) => self.start_job(job, None, data),
            ManagerCmd::RestoreZip => {
                let backups = data.paths.backups_dir();
                let _ = std::fs::create_dir_all(&backups);
                if let Some(zip) = rfd::FileDialog::new()
                    .set_title("Choisir une sauvegarde VencordEX (.zip)")
                    .add_filter("Sauvegardes VencordEX", &["zip"])
                    .set_directory(&backups)
                    .pick_file()
                {
                    self.start_job(ManagerJob::Restore, Some(zip), data);
                }
            }
            ManagerCmd::UpdateAction => self.run_update_action(data),
            ManagerCmd::OpenBackupsFolder => {
                crate::sys::open_folder(&data.paths.backups_dir());
            }
        }
        ScreenAction::None
    }

    pub fn ui(&mut self, ui: &mut Ui, data: &AppCtx) -> ScreenAction {
        widgets::window_surface(ui);
        let painter = ui.painter().clone();
        let mut cmd: Option<ManagerCmd> = None;
        let disabled = self.disabled();

        // ================= En-tête =================
        let icon_rect = Rect::from_min_size(Pos2::new(M, 16.0), Vec2::splat(18.0));
        if let Some(icon) = &data.icon {
            painter.image(
                icon.id(),
                icon_rect,
                Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0)),
                egui::Color32::WHITE,
            );
        }
        let brand = painter.layout_no_wrap("VencordEX".to_owned(), font_semibold(13.5), TEXT);
        let brand_x = M + 18.0 + 9.0;
        let brand_y = 25.0 - brand.size().y / 2.0;
        painter.galley(Pos2::new(brand_x, brand_y), brand.clone(), TEXT);
        let subtitle =
            painter.layout_no_wrap("Centre de contrôle".to_owned(), font_regular(13.0), TEXT_3);
        painter.galley(
            Pos2::new(
                brand_x + brand.size().x + 10.0,
                25.0 - subtitle.size().y / 2.0,
            ),
            subtitle,
            TEXT_3,
        );

        let close_rect = Rect::from_min_size(Pos2::new(W - M - 30.0, 10.0), Vec2::splat(30.0));
        widgets::drag_area(
            ui,
            Rect::from_min_max(
                Pos2::new(0.0, 0.0),
                Pos2::new(close_rect.left() - 260.0, 52.0),
            ),
        );
        let close_resp = widgets::icon_button(ui, close_rect, Icon::X, "Fermer", true, true);
        if widgets::is_clicked(ui, &close_resp) {
            return ScreenAction::Exit;
        }

        // Bouton de mise à jour (libellé et style selon l'état).
        let (update_label, update_variant, update_enabled) = match &self.update {
            UpdateUi::Checking => ("Vérification…", Variant::Secondary, false),
            UpdateUi::Idle { up_to_date: true } => ("À jour", Variant::Secondary, true),
            UpdateUi::Idle { up_to_date: false } => {
                ("Vérifier les mises à jour", Variant::Secondary, true)
            }
            UpdateUi::Available(_) => (
                // Le libellé est construit plus bas (allocation locale).
                "",
                Variant::Primary,
                true,
            ),
        };
        let available_label = match &self.update {
            UpdateUi::Available(release) => Some(format!("Installer {}", release.tag_name)),
            _ => None,
        };
        let label_ref: &str = available_label.as_deref().unwrap_or(update_label);
        let applying = self.applying_update.is_some();
        let update_enabled = update_enabled && !applying && !disabled;
        let update_w = widgets::button_width(ui, label_ref, None, 14.0).max(96.0);
        let update_rect = Rect::from_min_size(
            Pos2::new(close_rect.left() - 8.0 - update_w, 10.0),
            Vec2::new(update_w, 30.0),
        );
        widgets::drag_area(
            ui,
            Rect::from_min_max(
                Pos2::new(0.0, 0.0),
                Pos2::new(update_rect.left() - 8.0, 52.0),
            ),
        );
        let update_resp = widgets::button(
            ui,
            update_rect,
            ButtonSpec::new(label_ref)
                .height(30.0)
                .enabled(update_enabled)
                .with_variant(update_variant),
        );
        let update_resp = if matches!(self.update, UpdateUi::Idle { up_to_date: true }) {
            update_resp.on_hover_text("Revérifier les mises à jour")
        } else {
            update_resp
        };
        if update_enabled && widgets::is_clicked(ui, &update_resp) {
            cmd = Some(ManagerCmd::UpdateAction);
        }

        // ================= Panneau d'état =================
        let panel = Rect::from_min_max(Pos2::new(M, 62.0), Pos2::new(W - M, 198.0));
        widgets::panel(&painter, panel, SURFACE);
        let left = M + 20.0;
        let right = W - M - 20.0;

        let status = self.status.clone();
        let (dot_color, headline) = if status.discord_version.is_none() {
            (TEXT_3, "Discord est introuvable")
        } else if status.patched {
            (SUCCESS, "Vencord est patché")
        } else {
            (DANGER, "Vencord n'est pas patché")
        };
        widgets::status_dot(&painter, Pos2::new(left + 4.0, 85.0), 4.0, dot_color);
        painter.text(
            Pos2::new(left + 16.0, 85.0),
            Align2::LEFT_CENTER,
            headline,
            font_semibold(16.0),
            TEXT,
        );
        let meta = match &status.discord_version {
            Some(version) => format!("Discord {version}"),
            None => "Aucune installation détectée".to_owned(),
        };
        painter.text(
            Pos2::new(left + 16.0, 107.0),
            Align2::LEFT_CENTER,
            meta,
            font_regular(12.5),
            TEXT_2,
        );

        // Boutons principaux (alignés à droite de la section haute).
        let btn_y = 96.0 - 17.0;
        let mut x_right = right;
        let defs: [(&str, Variant, ManagerJob, &str); 3] = [
            (
                "Dépatcher",
                Variant::Danger,
                ManagerJob::RestoreDiscord,
                "Retirer le patch Vencord et restaurer Discord officiel",
            ),
            (
                "Patcher",
                Variant::Secondary,
                ManagerJob::Patch,
                "Appliquer ou réparer le patch Vencord",
            ),
            (
                "Lancer Discord",
                Variant::Primary,
                ManagerJob::Launch,
                "Appliquer le patch si nécessaire, puis lancer Discord",
            ),
        ];
        for (label, variant, job, tooltip) in defs {
            let w = widgets::button_width(ui, label, None, 14.0);
            let rect = Rect::from_min_size(Pos2::new(x_right - w, btn_y), Vec2::new(w, 34.0));
            x_right -= w + 8.0;
            let resp = widgets::button(
                ui,
                rect,
                ButtonSpec::new(label)
                    .with_variant(variant)
                    .height(34.0)
                    .enabled(!disabled),
            )
            .on_hover_text(tooltip);
            if !disabled && widgets::is_clicked(ui, &resp) {
                cmd = Some(ManagerCmd::Job(job));
            }
        }

        // Séparateur et métriques du bas.
        widgets::hline(&painter, left, right, 130.0, BORDER);
        let cols = 4.0;
        let col_w = (right - left) / cols;
        let metrics: [(&str, String, egui::Color32); 4] = [
            (
                "Vencord",
                if status.discord_version.is_none() {
                    "—".to_owned()
                } else if status.patched {
                    "Patché".to_owned()
                } else {
                    "Non patché".to_owned()
                },
                if status.discord_version.is_none() {
                    TEXT_3
                } else if status.patched {
                    SUCCESS
                } else {
                    DANGER
                },
            ),
            (
                "OpenAsar",
                if status.openasar {
                    "Installé".to_owned()
                } else {
                    "Non installé".to_owned()
                },
                if status.openasar { TEXT } else { TEXT_2 },
            ),
            (
                "Raccourcis",
                if status.shortcut_configured {
                    "VencordEX".to_owned()
                } else {
                    "D'origine".to_owned()
                },
                if status.shortcut_configured {
                    TEXT
                } else {
                    TEXT_2
                },
            ),
            (
                "Version de VencordEX",
                match &self.update {
                    UpdateUi::Available(release) => {
                        format!("{} disponible", release.tag_name)
                    }
                    _ => format!("v{VERSION_STR}"),
                },
                match &self.update {
                    UpdateUi::Available(_) => WARN,
                    _ => TEXT,
                },
            ),
        ];
        for (i, (label, value, color)) in metrics.iter().enumerate() {
            let x = left + col_w * i as f32;
            painter.text(
                Pos2::new(x, 143.0),
                Align2::LEFT_TOP,
                *label,
                font_regular(11.5),
                TEXT_3,
            );
            painter.text(
                Pos2::new(x, 161.0),
                Align2::LEFT_TOP,
                value,
                font_semibold(13.5),
                *color,
            );
        }

        // ================= Panneau d'actions =================
        let actions_panel = Rect::from_min_max(Pos2::new(M, 210.0), Pos2::new(W - M, 444.0));
        widgets::panel(&painter, actions_panel, SURFACE);
        widgets::hline(&painter, left, right, 288.0, BORDER);
        widgets::hline(&painter, left, right, 366.0, BORDER);

        let row_tops = [210.0f32, 288.0, 366.0];
        let row_title_y = [row_tops[0] + 25.0, row_tops[1] + 25.0, row_tops[2] + 25.0];
        let row_desc_y = [row_tops[0] + 48.0, row_tops[1] + 48.0, row_tops[2] + 48.0];
        let row_btn_y = [row_tops[0] + 20.0, row_tops[1] + 20.0, row_tops[2] + 20.0];

        let rows: [(&str, String); 3] = [
            (
                "Raccourcis Windows",
                if status.shortcut_configured {
                    "Les raccourcis Discord lancent VencordEX.".to_owned()
                } else {
                    "Les raccourcis Discord sont d'origine.".to_owned()
                },
            ),
            ("OpenAsar", "Chargeur open source pour Discord.".to_owned()),
            (
                "Préférences et thèmes",
                "Plugins, préférences et thèmes dans une archive ZIP.".to_owned(),
            ),
        ];
        for (i, (title, desc)) in rows.iter().enumerate() {
            painter.text(
                Pos2::new(left, row_title_y[i]),
                Align2::LEFT_CENTER,
                *title,
                font_semibold(13.5),
                TEXT,
            );
            painter.text(
                Pos2::new(left, row_desc_y[i]),
                Align2::LEFT_CENTER,
                desc,
                font_regular(12.5),
                TEXT_2,
            );
        }

        // Ligne 1 : raccourcis.
        {
            let y = row_btn_y[0];
            let mut x = right;
            let defs: [(&str, ManagerJob); 2] = [
                ("Restaurer l'original", ManagerJob::RestoreShortcuts),
                ("Lier les raccourcis", ManagerJob::LinkShortcuts),
            ];
            for (label, job) in defs {
                let w = widgets::button_width(ui, label, None, 14.0);
                let rect = Rect::from_min_size(Pos2::new(x - w, y), Vec2::new(w, 32.0));
                x -= w + 8.0;
                let resp = widgets::button(
                    ui,
                    rect,
                    ButtonSpec::new(label)
                        .secondary()
                        .height(32.0)
                        .enabled(!disabled),
                );
                if !disabled && widgets::is_clicked(ui, &resp) {
                    cmd = Some(ManagerCmd::Job(job));
                }
            }
        }

        // Ligne 2 : OpenAsar.
        {
            let y = row_btn_y[1];
            let mut x = right;
            let defs: [(&str, ManagerJob); 2] = [
                ("Retirer", ManagerJob::UninstallOpenAsar),
                ("Installer OpenAsar", ManagerJob::InstallOpenAsar),
            ];
            for (label, job) in defs {
                let w = widgets::button_width(ui, label, None, 14.0);
                let rect = Rect::from_min_size(Pos2::new(x - w, y), Vec2::new(w, 32.0));
                x -= w + 8.0;
                let resp = widgets::button(
                    ui,
                    rect,
                    ButtonSpec::new(label)
                        .secondary()
                        .height(32.0)
                        .enabled(!disabled),
                );
                if !disabled && widgets::is_clicked(ui, &resp) {
                    cmd = Some(ManagerCmd::Job(job));
                }
            }
        }

        // Ligne 3 : sauvegardes.
        {
            let y = row_btn_y[2];
            let mut x = right;
            // Bouton dossier (icône seule).
            let folder_rect = Rect::from_min_size(Pos2::new(x - 34.0, y), Vec2::new(34.0, 32.0));
            x -= 34.0 + 8.0;
            let folder_resp = widgets::button(
                ui,
                folder_rect,
                ButtonSpec::new("")
                    .secondary()
                    .icon(Icon::Folder)
                    .height(32.0)
                    .enabled(!disabled),
            )
            .on_hover_text("Ouvrir le dossier des sauvegardes");
            if !disabled && widgets::is_clicked(ui, &folder_resp) {
                cmd = Some(ManagerCmd::OpenBackupsFolder);
            }
            let defs: [(&str, ManagerCmd); 2] = [
                ("Importer un ZIP", ManagerCmd::RestoreZip),
                ("Sauvegarder", ManagerCmd::Job(ManagerJob::Backup)),
            ];
            for (label, action) in defs {
                let w = widgets::button_width(ui, label, None, 14.0);
                let rect = Rect::from_min_size(Pos2::new(x - w, y), Vec2::new(w, 32.0));
                x -= w + 8.0;
                let resp = widgets::button(
                    ui,
                    rect,
                    ButtonSpec::new(label)
                        .secondary()
                        .height(32.0)
                        .enabled(!disabled),
                );
                if !disabled && widgets::is_clicked(ui, &resp) {
                    cmd = Some(action);
                }
            }
        }

        // ================= Pied : journal =================
        let footer_y = 466.0;
        let (log_icon, log_color) = match self.log.kind {
            LogKind::Info => (Icon::Info, TEXT_3),
            LogKind::Success => (Icon::CheckCircle, SUCCESS),
            LogKind::Error => (Icon::Alert, DANGER),
        };
        paint_icon(
            &painter,
            Rect::from_center_size(Pos2::new(M + 7.0, footer_y), Vec2::splat(15.0)),
            log_icon,
            log_color,
            1.4,
        );
        let busy_indicator_w = if self.busy.is_some() || applying {
            92.0
        } else {
            0.0
        };
        let log_max_w = W - M - (M + 17.0) - busy_indicator_w - 24.0;
        let shown_log =
            widgets::truncate_text(&painter, &self.log.text, font_regular(12.5), log_max_w);
        painter.text(
            Pos2::new(M + 17.0, footer_y),
            Align2::LEFT_CENTER,
            &shown_log,
            font_regular(12.5),
            TEXT_2,
        );
        if shown_log != self.log.text {
            let rect = Rect::from_min_size(
                Pos2::new(M + 17.0, footer_y - 11.0),
                Vec2::new(log_max_w, 22.0),
            );
            let id = ui.make_persistent_id("manager-log-tooltip");
            let resp = ui.interact(rect, id, egui::Sense::hover());
            let _ = resp.on_hover_text(&self.log.text);
        }
        if self.busy.is_some() || applying {
            let label = "En cours…";
            painter.text(
                Pos2::new(W - M, footer_y),
                Align2::RIGHT_CENTER,
                label,
                font_regular(12.0),
                TEXT_3,
            );
            let label_w = painter
                .layout_no_wrap(label.to_owned(), font_regular(12.0), TEXT_3)
                .size()
                .x;
            widgets::spinner(
                &painter,
                Pos2::new(W - M - label_w - 12.0, footer_y),
                5.0,
                ACCENT_INK,
                ui.input(|i| i.time),
            );
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(33));
        }

        match cmd {
            Some(cmd) => self.execute(cmd, data),
            None => ScreenAction::None,
        }
    }
}
