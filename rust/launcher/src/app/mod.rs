//! Application egui : préchargeur, dialogue de confirmation et centre de contrôle.

pub mod confirm;
pub mod manager;
pub mod preloader;

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender};

use eframe::egui::{self, Pos2, TextureHandle, TextureOptions, Vec2, ViewportCommand};

use crate::paths::EnvPaths;
use crate::update::ReleaseInfo;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LogKind {
    Info,
    Success,
    Error,
}

#[derive(Clone, Debug)]
pub struct LogLine {
    pub text: String,
    pub kind: LogKind,
}

impl LogLine {
    pub fn info(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            kind: LogKind::Info,
        }
    }
    pub fn success(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            kind: LogKind::Success,
        }
    }
    pub fn error(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            kind: LogKind::Error,
        }
    }
}

/// Message envoyé par un travail en arrière-plan vers l'interface.
pub enum BgMsg {
    CliDownloaded(Result<(), String>),
    PatchFinished(Result<(), String>),
    DeferredPatchFinished(Result<(), String>),
    DiscordKilled,
    UpdateChecked(Option<ReleaseInfo>),
    UpdateApplied(Result<crate::update::UpdateOutcome, String>),
    ManagerDone {
        job: manager::ManagerJob,
        result: Result<String, String>,
        exit: bool,
    },
}

/// État initial choisi au démarrage du processus.
pub enum StartMode {
    Manager {
        initial_log: Option<LogLine>,
    },
    Preloader {
        test: bool,
        passed_args: Vec<String>,
    },
    Confirm {
        test_only: bool,
        passed_args: Vec<String>,
    },
}

/// Ressources partagées par tous les écrans.
pub struct AppCtx {
    pub paths: EnvPaths,
    pub exe_path: PathBuf,
    pub tx: Sender<BgMsg>,
    pub egui_ctx: egui::Context,
    pub icon: Option<TextureHandle>,
}

impl AppCtx {
    /// Envoie un message puis réveille l'interface.
    pub fn send(&self, msg: BgMsg) {
        let _ = self.tx.send(msg);
        self.egui_ctx.request_repaint();
    }
}

/// Ce que l'écran courant demande à l'application de faire après un clic.
pub enum ScreenAction {
    None,
    Exit,
    OpenManager { log: Option<LogLine> },
    OpenPreloader(Box<preloader::PreloaderState>),
}

pub enum Screen {
    Preloader(preloader::PreloaderState),
    Confirm(confirm::ConfirmState),
    Manager(manager::ManagerState),
}

pub struct App {
    data: AppCtx,
    rx: Receiver<BgMsg>,
    screen: Screen,
}

fn resize_window(ctx: &egui::Context, width: f32, height: f32) {
    ctx.send_viewport_cmd(ViewportCommand::InnerSize(Vec2::new(width, height)));
    let pos = crate::sys::centered_position(width, height);
    ctx.send_viewport_cmd(ViewportCommand::OuterPosition(Pos2::new(pos[0], pos[1])));
    ctx.request_repaint();
}

impl App {
    fn new(
        cc: &eframe::CreationContext<'_>,
        mode: StartMode,
        paths: EnvPaths,
        exe_path: PathBuf,
    ) -> Self {
        vencordex_ui::theme::setup(&cc.egui_ctx);
        let icon =
            vencordex_ui::icon::load_color_image(include_bytes!("../../app.ico")).map(|image| {
                cc.egui_ctx
                    .load_texture("app-icon", image, TextureOptions::LINEAR)
            });
        let (tx, rx) = std::sync::mpsc::channel();
        let data = AppCtx {
            paths,
            exe_path,
            tx,
            egui_ctx: cc.egui_ctx.clone(),
            icon,
        };
        let screen = match mode {
            StartMode::Manager { initial_log } => {
                Screen::Manager(manager::ManagerState::new(&data, initial_log))
            }
            StartMode::Preloader { test, passed_args } => Screen::Preloader(
                preloader::PreloaderState::standard(&data, test, passed_args),
            ),
            StartMode::Confirm {
                test_only,
                passed_args,
            } => Screen::Confirm(confirm::ConfirmState::new(test_only, passed_args)),
        };
        Self { data, rx, screen }
    }

    fn apply_action(&mut self, action: ScreenAction, ctx: &egui::Context) {
        match action {
            ScreenAction::None => {}
            ScreenAction::Exit => {
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
            ScreenAction::OpenManager { log } => {
                resize_window(ctx, manager::WINDOW_SIZE.0, manager::WINDOW_SIZE.1);
                self.screen = Screen::Manager(manager::ManagerState::new(&self.data, log));
            }
            ScreenAction::OpenPreloader(state) => {
                resize_window(ctx, preloader::WINDOW_SIZE.0, preloader::WINDOW_SIZE.1);
                self.screen = Screen::Preloader(*state);
            }
        }
    }
}

impl eframe::App for App {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();

        // Messages des tâches de fond.
        let mut pending = Vec::new();
        while let Ok(msg) = self.rx.try_recv() {
            pending.push(msg);
        }
        for msg in pending {
            let action = match &mut self.screen {
                Screen::Preloader(s) => s.on_msg(msg, &self.data),
                Screen::Confirm(s) => s.on_msg(msg, &self.data),
                Screen::Manager(s) => s.on_msg(msg, &self.data),
            };
            self.apply_action(action, &ctx);
        }

        // Transitions temporelles du préchargeur.
        if let Screen::Preloader(s) = &mut self.screen {
            let action = s.advance(&self.data);
            self.apply_action(action, &ctx);
        }

        // Échap ferme la fenêtre.
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            ctx.send_viewport_cmd(ViewportCommand::Close);
            return;
        }

        let opacity = match &self.screen {
            Screen::Preloader(s) => s.opacity(),
            _ => 1.0,
        };
        if opacity < 1.0 {
            ui.set_opacity(opacity.clamp(0.0, 1.0));
        }

        let action = match &mut self.screen {
            Screen::Preloader(s) => s.ui(ui, &self.data),
            Screen::Confirm(s) => s.ui(ui, &self.data),
            Screen::Manager(s) => s.ui(ui, &self.data),
        };
        self.apply_action(action, &ctx);
    }
}

pub fn run(initial: StartMode, paths: EnvPaths, exe_path: PathBuf) {
    crate::sys::co_init();
    let (width, height) = match &initial {
        StartMode::Manager { .. } => manager::WINDOW_SIZE,
        StartMode::Preloader { .. } => preloader::WINDOW_SIZE,
        StartMode::Confirm { .. } => confirm::WINDOW_SIZE,
    };
    let icon = vencordex_ui::icon::load_icon(include_bytes!("../../app.ico"));
    let pos = crate::sys::centered_position(width, height);
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("VencordEX")
        .with_decorations(false)
        .with_transparent(true)
        .with_has_shadow(false)
        .with_resizable(false)
        .with_active(true)
        .with_drag_and_drop(false)
        .with_inner_size([width, height])
        .with_position(Pos2::new(pos[0], pos[1]));
    if let Some(icon) = icon {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        renderer: eframe::Renderer::Glow,
        viewport,
        ..Default::default()
    };
    let _ = eframe::run_native(
        "VencordEX",
        options,
        Box::new(move |cc| Ok(Box::new(App::new(cc, initial, paths, exe_path)))),
    );
}
