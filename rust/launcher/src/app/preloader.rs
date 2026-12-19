//! Écran de préchargement : vérification, injection Vencord, redémarrage et patch différé.

use std::time::{Duration, Instant};

use eframe::egui::{self, Align2, Pos2, Rect, Ui, Vec2};

use vencordex_ui::icons::Icon;
use vencordex_ui::theme::*;
use vencordex_ui::widgets::{self, ButtonSpec};

use crate::app::{AppCtx, BgMsg, ScreenAction};
use crate::core::VERSION_STR;

pub const WINDOW_SIZE: (f32, f32) = (470.0, 264.0);
const W: f32 = WINDOW_SIZE.0;
const M: f32 = 24.0;

#[derive(Clone, Copy, PartialEq, Eq)]
enum FlowMode {
    Standard,
    Deferred,
    Restart,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    KillAnim,
    VerifyAnim,
    CliAnim,
    WaitCli,
    PatchAnim,
    WaitPatch,
    SuccessAnim,
    Hold,
    DeferredAnim,
    DeferredHold,
    FadeOut,
    Error,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tone {
    Progress,
    Success,
    Error,
}

pub struct PreloaderState {
    flow: FlowMode,
    test: bool,
    passed_args: Vec<String>,
    phase: Phase,
    progress_from: f32,
    progress_to: f32,
    progress_t0: Instant,
    progress_secs: f32,
    hold_until: Option<Instant>,
    fade_t0: Option<Instant>,
    headline: String,
    detail: String,
    tone: Tone,
    error_message: String,
    launch_after: bool,
    cli_result: Option<Result<(), String>>,
    patch_result: Option<Result<(), String>>,
    kill_done: bool,
}

impl PreloaderState {
    fn base(flow: FlowMode, test: bool, passed_args: Vec<String>, phase: Phase) -> Self {
        Self {
            flow,
            test,
            passed_args,
            phase,
            progress_from: 0.0,
            progress_to: 0.0,
            progress_t0: Instant::now(),
            progress_secs: 0.0,
            hold_until: None,
            fade_t0: None,
            headline: String::new(),
            detail: String::new(),
            tone: Tone::Progress,
            error_message: String::new(),
            launch_after: true,
            cli_result: None,
            patch_result: None,
            kill_done: false,
        }
    }

    fn set_progress(&mut self, from: f32, to: f32, secs: f32) {
        self.progress_from = from;
        self.progress_to = to;
        self.progress_t0 = Instant::now();
        self.progress_secs = secs;
    }

    fn current_progress(&self) -> f32 {
        if self.progress_secs <= 0.0 {
            self.progress_to
        } else {
            let t = (self.progress_t0.elapsed().as_secs_f32() / self.progress_secs).clamp(0.0, 1.0);
            self.progress_from + (self.progress_to - self.progress_from) * t
        }
    }

    fn anim_done(&self) -> bool {
        self.progress_secs <= 0.0 || self.progress_t0.elapsed().as_secs_f32() >= self.progress_secs
    }

    pub fn opacity(&self) -> f32 {
        if self.phase == Phase::FadeOut {
            let t = self
                .fade_t0
                .map(|t0| t0.elapsed().as_secs_f32() / 0.20)
                .unwrap_or(1.0);
            (1.0 - t).clamp(0.0, 1.0)
        } else {
            1.0
        }
    }

    /// Préchargeur standard : vérifie, télécharge le CLI si besoin, patche puis lance Discord.
    pub fn standard(data: &AppCtx, test: bool, passed_args: Vec<String>) -> Self {
        let mut state = Self::base(FlowMode::Standard, test, passed_args, Phase::VerifyAnim);
        state.begin_verify(data);
        state
    }

    /// Redémarrage : ferme Discord puis enchaîne sur le préchargeur standard.
    pub fn restart(data: &AppCtx, test: bool, passed_args: Vec<String>) -> Self {
        let mut state = Self::base(FlowMode::Restart, test, passed_args, Phase::KillAnim);
        state.headline = "Fermeture de la session Discord".to_owned();
        state.detail = "Discord va redémarrer pour appliquer Vencord.".to_owned();
        state.tone = Tone::Progress;
        state.set_progress(0.0, 15.0, 0.20);
        if test {
            state.kill_done = true;
        } else {
            let tx = data.tx.clone();
            let repaint = data.egui_ctx.clone();
            std::thread::spawn(move || {
                crate::discord::close_discord(1200);
                let _ = tx.send(BgMsg::DiscordKilled);
                repaint.request_repaint();
            });
        }
        state
    }

    /// Patch différé : applique le patch sans fermer Discord.
    pub fn deferred(data: &AppCtx, passed_args: Vec<String>) -> Self {
        let mut state = Self::base(FlowMode::Deferred, false, passed_args, Phase::DeferredAnim);
        state.launch_after = false;
        state.headline = "Application du patch Vencord".to_owned();
        state.detail = "Discord reste ouvert pendant le patch.".to_owned();
        state.tone = Tone::Progress;
        state.set_progress(0.0, 100.0, 0.45);

        let tx = data.tx.clone();
        let repaint = data.egui_ctx.clone();
        let vencord_dir = data.paths.vencord_dir.clone();
        let cli_path = data.paths.cli_path.clone();
        std::thread::spawn(move || {
            let result = crate::cli::ensure_cli(&vencord_dir, &cli_path)
                .and_then(|_| crate::cli::run_cli(&cli_path, &crate::core::CLI_INSTALL_ARGS));
            let _ = tx.send(BgMsg::DeferredPatchFinished(result));
            repaint.request_repaint();
        });
        state
    }

    fn retry(&self, data: &AppCtx) -> Self {
        match self.flow {
            FlowMode::Deferred => Self::deferred(data, self.passed_args.clone()),
            FlowMode::Restart => Self::restart(data, self.test, self.passed_args.clone()),
            FlowMode::Standard => Self::standard(data, self.test, self.passed_args.clone()),
        }
    }

    fn begin_verify(&mut self, data: &AppCtx) {
        self.flow = FlowMode::Standard;
        self.phase = Phase::VerifyAnim;
        self.headline = "Vérification des fichiers de Discord".to_owned();
        self.detail = "Préparation du patch Vencord.".to_owned();
        self.tone = Tone::Progress;
        self.error_message.clear();
        self.cli_result = None;
        self.patch_result = None;
        self.kill_done = false;
        self.hold_until = None;
        self.fade_t0 = None;
        self.set_progress(0.0, 25.0, 0.30);

        if self.test {
            self.cli_result = Some(Ok(()));
        } else {
            let tx = data.tx.clone();
            let repaint = data.egui_ctx.clone();
            let vencord_dir = data.paths.vencord_dir.clone();
            let cli_path = data.paths.cli_path.clone();
            std::thread::spawn(move || {
                let result = crate::cli::ensure_cli(&vencord_dir, &cli_path);
                let _ = tx.send(BgMsg::CliDownloaded(result));
                repaint.request_repaint();
            });
        }
    }

    fn begin_patch(&mut self, data: &AppCtx) {
        if let Some(Err(err)) = &self.cli_result {
            let err = err.clone();
            self.enter_error("Téléchargement de VencordInstallerCli impossible", err);
            return;
        }
        self.phase = Phase::PatchAnim;
        self.headline = "Application du patch Vencord".to_owned();
        self.detail = "VencordInstallerCli applique le patch.".to_owned();
        self.tone = Tone::Progress;
        self.patch_result = None;
        self.set_progress(50.0, 85.0, 0.80);

        let tx = data.tx.clone();
        let repaint = data.egui_ctx.clone();
        let cli_path = data.paths.cli_path.clone();
        let test = self.test;
        std::thread::spawn(move || {
            let result = if test {
                std::thread::sleep(Duration::from_millis(1000));
                Ok(())
            } else {
                crate::cli::run_cli(&cli_path, &crate::core::CLI_INSTALL_ARGS)
            };
            let _ = tx.send(BgMsg::PatchFinished(result));
            repaint.request_repaint();
        });
    }

    fn finish_patch(&mut self) {
        match self.patch_result.clone() {
            Some(Ok(())) => {
                self.patch_result = None;
                self.phase = Phase::SuccessAnim;
                self.headline = "Vencord est patché".to_owned();
                self.detail = if self.launch_after && !self.test {
                    "Lancement de Discord…".to_owned()
                } else {
                    "Discord est prêt à démarrer.".to_owned()
                };
                self.tone = Tone::Success;
                let current = self.current_progress();
                self.set_progress(current, 100.0, 0.30);
            }
            Some(Err(err)) => {
                self.enter_error("Le patch Vencord a échoué", err);
            }
            None => {}
        }
    }

    fn enter_error(&mut self, headline: &str, message: String) {
        self.phase = Phase::Error;
        self.headline = headline.to_owned();
        self.detail.clear();
        self.error_message = message;
        self.tone = Tone::Error;
        let current = self.current_progress();
        self.set_progress(current, current, 0.0);
        self.hold_until = None;
    }

    pub fn on_msg(&mut self, msg: BgMsg, _data: &AppCtx) -> ScreenAction {
        match msg {
            BgMsg::CliDownloaded(result) => self.cli_result = Some(result),
            BgMsg::PatchFinished(result) | BgMsg::DeferredPatchFinished(result) => {
                self.patch_result = Some(result)
            }
            BgMsg::DiscordKilled => self.kill_done = true,
            _ => {}
        }
        ScreenAction::None
    }

    /// Fait avancer la machine à états (animations et tâches terminées).
    pub fn advance(&mut self, data: &AppCtx) -> ScreenAction {
        let now = Instant::now();
        match self.phase {
            Phase::KillAnim => {
                if self.kill_done && self.anim_done() {
                    self.begin_verify(data);
                }
            }
            Phase::VerifyAnim => {
                if self.anim_done() {
                    self.phase = Phase::CliAnim;
                    self.set_progress(25.0, 50.0, 0.25);
                }
            }
            Phase::CliAnim => {
                if self.anim_done() {
                    if self.cli_result.is_some() {
                        self.begin_patch(data);
                    } else {
                        self.phase = Phase::WaitCli;
                        self.set_progress(50.0, 50.0, 0.0);
                    }
                }
            }
            Phase::WaitCli => {
                if self.cli_result.is_some() {
                    self.begin_patch(data);
                }
            }
            Phase::PatchAnim => {
                if self.anim_done() {
                    if self.patch_result.is_some() {
                        self.finish_patch();
                    } else {
                        self.phase = Phase::WaitPatch;
                        self.set_progress(85.0, 85.0, 0.0);
                    }
                }
            }
            Phase::WaitPatch => {
                if self.patch_result.is_some() {
                    self.finish_patch();
                }
            }
            Phase::SuccessAnim => {
                if self.anim_done() {
                    self.phase = Phase::Hold;
                    self.hold_until = Some(now + Duration::from_millis(300));
                }
            }
            Phase::Hold => {
                if let Some(until) = self.hold_until
                    && now >= until
                {
                    if self.launch_after && !self.test {
                        let latest = crate::discord::latest_app_dir(&data.paths.discord_dir);
                        if let Err(err) = crate::core::launch_with_markers(
                            &data.paths,
                            latest.as_ref(),
                            &self.passed_args,
                        ) {
                            self.enter_error("Lancement de Discord impossible", err);
                            return ScreenAction::None;
                        }
                    }
                    self.phase = Phase::FadeOut;
                    self.fade_t0 = Some(now);
                    self.set_progress(100.0, 100.0, 0.0);
                }
            }
            Phase::DeferredAnim => {
                if self.anim_done() && self.patch_result.is_some() {
                    match self.patch_result.clone() {
                        Some(Ok(())) => {
                            self.patch_result = None;
                            self.phase = Phase::DeferredHold;
                            self.headline = "Patch prêt pour le prochain lancement".to_owned();
                            self.detail =
                                "Votre session Discord continue sans interruption.".to_owned();
                            self.tone = Tone::Success;
                            self.set_progress(100.0, 100.0, 0.0);
                            self.hold_until = Some(now + Duration::from_millis(800));
                        }
                        Some(Err(err)) => {
                            self.enter_error("Le patch Vencord a échoué", err);
                        }
                        None => {}
                    }
                }
            }
            Phase::DeferredHold => {
                if let Some(until) = self.hold_until
                    && now >= until
                {
                    self.phase = Phase::FadeOut;
                    self.fade_t0 = Some(now);
                }
            }
            Phase::FadeOut => {
                if let Some(t0) = self.fade_t0
                    && t0.elapsed().as_secs_f32() >= 0.20
                {
                    return ScreenAction::Exit;
                }
            }
            Phase::Error => {}
        }

        // Redessine tant qu'une animation tourne ou qu'une attente a une échéance.
        if matches!(
            self.phase,
            Phase::KillAnim
                | Phase::VerifyAnim
                | Phase::CliAnim
                | Phase::PatchAnim
                | Phase::SuccessAnim
                | Phase::DeferredAnim
                | Phase::FadeOut
        ) {
            data.egui_ctx
                .request_repaint_after(Duration::from_millis(15));
        } else if let Some(until) = self.hold_until
            && now < until
        {
            data.egui_ctx.request_repaint_after(until - now);
        }
        ScreenAction::None
    }

    pub fn ui(&mut self, ui: &mut Ui, data: &AppCtx) -> ScreenAction {
        widgets::window_surface(ui);
        let painter = ui.painter().clone();
        let mut action = ScreenAction::None;

        // --- En-tête : logo, nom, paramètres, fermer ---
        let icon_rect = Rect::from_min_size(Pos2::new(M, 16.0), Vec2::splat(18.0));
        if let Some(icon) = &data.icon {
            painter.image(
                icon.id(),
                icon_rect,
                Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0)),
                egui::Color32::WHITE,
            );
        }
        painter.text(
            Pos2::new(M + 18.0 + 9.0, 25.0),
            Align2::LEFT_CENTER,
            "VencordEX",
            font_semibold(13.5),
            TEXT,
        );

        let close_rect = Rect::from_min_size(Pos2::new(W - M - 30.0, 10.0), Vec2::splat(30.0));
        let settings_rect = close_rect.translate(Vec2::new(-36.0, 0.0));
        widgets::drag_area(
            ui,
            Rect::from_min_max(
                Pos2::new(0.0, 0.0),
                Pos2::new(settings_rect.left() - 4.0, 52.0),
            ),
        );

        let settings_resp = widgets::icon_button(
            ui,
            settings_rect,
            Icon::Settings,
            "Ouvrir le centre de contrôle",
            true,
            false,
        );
        if widgets::is_clicked(ui, &settings_resp) {
            action = ScreenAction::OpenManager { log: None };
        }
        let close_resp = widgets::icon_button(ui, close_rect, Icon::X, "Fermer", true, true);
        if widgets::is_clicked(ui, &close_resp) {
            action = ScreenAction::Exit;
        }

        // --- Corps : titre, détail, pourcentage ---
        let bar_color = match self.tone {
            Tone::Progress => ACCENT,
            Tone::Success => SUCCESS,
            Tone::Error => DANGER,
        };

        painter.text(
            Pos2::new(M, 100.0),
            Align2::LEFT_CENTER,
            &self.headline,
            font_semibold(16.0),
            TEXT,
        );

        let progress = self.current_progress().clamp(0.0, 100.0);
        let percent_color = match self.tone {
            Tone::Progress => TEXT,
            Tone::Success => SUCCESS,
            Tone::Error => DANGER,
        };
        painter.text(
            Pos2::new(W - M, 100.0),
            Align2::RIGHT_CENTER,
            format!("{}%", progress.round() as i32),
            font_semibold(42.0),
            percent_color,
        );

        // Ligne de détail (ou message d'erreur tronqué avec infobulle).
        let detail_text: &str = if self.phase == Phase::Error {
            &self.error_message
        } else {
            &self.detail
        };
        let detail_max_w = W - 2.0 * M - 104.0;
        if !detail_text.is_empty() {
            let shown =
                widgets::truncate_text(&painter, detail_text, font_regular(12.5), detail_max_w);
            painter.text(
                Pos2::new(M, 134.0),
                Align2::LEFT_CENTER,
                &shown,
                font_regular(12.5),
                if self.phase == Phase::Error {
                    DANGER
                } else {
                    TEXT_2
                },
            );
            let detail_rect =
                Rect::from_min_size(Pos2::new(M, 123.0), Vec2::new(detail_max_w, 22.0));
            let id = ui.make_persistent_id(("preloader-detail", self.phase as u8));
            let resp = ui.interact(detail_rect, id, egui::Sense::hover());
            if shown != detail_text {
                resp.on_hover_text(detail_text);
            }
        }

        // Barre de progression.
        let bar_rect = Rect::from_min_size(Pos2::new(M, 164.0), Vec2::new(W - 2.0 * M, 6.0));
        widgets::progress_bar(&painter, bar_rect, progress / 100.0, bar_color);

        // --- Pied de carte ---
        if self.phase == Phase::Error {
            let retry_label = "Réessayer";
            let retry_w = widgets::button_width(ui, retry_label, None, 14.0);
            let close_w = widgets::button_width(ui, "Fermer", None, 14.0);
            let row_y = 201.0;
            let close_rect =
                Rect::from_min_size(Pos2::new(W - M - close_w, row_y), Vec2::new(close_w, 32.0));
            let retry_rect = Rect::from_min_size(
                Pos2::new(close_rect.left() - 8.0 - retry_w, row_y),
                Vec2::new(retry_w, 32.0),
            );
            painter.text(
                Pos2::new(M, row_y + 16.0),
                Align2::LEFT_CENTER,
                format!("VencordEX {VERSION_STR}"),
                font_regular(11.5),
                TEXT_3,
            );
            let resp = widgets::button(
                ui,
                close_rect,
                ButtonSpec::new("Fermer").ghost().height(32.0),
            );
            if widgets::is_clicked(ui, &resp) {
                return ScreenAction::Exit;
            }
            let resp = widgets::button(
                ui,
                retry_rect,
                ButtonSpec::new(retry_label).primary().height(32.0),
            );
            if widgets::is_clicked(ui, &resp) {
                return ScreenAction::OpenPreloader(Box::new(self.retry(data)));
            }
        } else {
            painter.text(
                Pos2::new(M, 216.0),
                Align2::LEFT_CENTER,
                format!("VencordEX {VERSION_STR}"),
                font_regular(11.5),
                TEXT_3,
            );
            painter.text(
                Pos2::new(W - M, 216.0),
                Align2::RIGHT_CENTER,
                "t12lve",
                font_regular(11.5),
                TEXT_3,
            );
        }

        action
    }
}
