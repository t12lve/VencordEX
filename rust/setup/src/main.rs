#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod install;

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use eframe::egui::{self, Align2, Pos2, Rect, Ui, Vec2, ViewportCommand};
use vencordex_ui::icon::{load_color_image, load_icon};
use vencordex_ui::icons::Icon;
use vencordex_ui::theme::*;
use vencordex_ui::widgets::{self, ButtonSpec};

use install::{InstallOptions, InstallSummary, SetupPaths};

const WINDOW_SIZE: (f32, f32) = (600.0, 470.0);
const W: f32 = WINDOW_SIZE.0;
const H: f32 = WINDOW_SIZE.1;
const M: f32 = 24.0;
const DEFAULT_TARGET: &str = r"C:\Program Files\VencordEX";

enum Step {
    Config,
    Progress(ProgressState),
    Success {
        exe_path: PathBuf,
        linked: bool,
        registered: bool,
        auto_update: bool,
    },
    Error {
        message: String,
    },
}

struct ProgressState {
    phase: ProgressPhase,
    options: InstallOptions,
    result: Option<Result<InstallSummary, String>>,
}

enum ProgressPhase {
    StartAnim {
        t0: Instant,
    },
    Working,
    FinishAnim {
        t0: Instant,
        summary: InstallSummary,
    },
}

enum Action {
    None,
    Exit,
    Launch(PathBuf),
}

struct SetupApp {
    paths: SetupPaths,
    icon: Option<egui::TextureHandle>,
    target_dir: String,
    patch_shortcuts: bool,
    create_settings_shortcut: bool,
    register_uninstall: bool,
    auto_update: bool,
    step: Step,
    tx: Sender<Result<InstallSummary, String>>,
    rx: Receiver<Result<InstallSummary, String>>,
}

fn centered_position(width: f32, height: f32) -> [f32; 2] {
    use windows_sys::Win32::UI::HiDpi::GetDpiForSystem;
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN};
    unsafe {
        let dpi = GetDpiForSystem();
        let scale = if dpi > 0 { dpi as f32 / 96.0 } else { 1.0 };
        let screen_w = GetSystemMetrics(SM_CXSCREEN) as f32;
        let screen_h = GetSystemMetrics(SM_CYSCREEN) as f32;
        let w = width * scale;
        let h = height * scale;
        [
            ((screen_w - w) / 2.0).max(0.0) / scale,
            ((screen_h - h) / 2.0).max(0.0) / scale,
        ]
    }
}

fn arg_value(flag: &str) -> Option<String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    for (i, arg) in args.iter().enumerate() {
        if arg.eq_ignore_ascii_case(flag) {
            return args.get(i + 1).cloned();
        }
        let prefix = format!("{flag}=");
        if arg.len() > prefix.len() && arg[..prefix.len()].eq_ignore_ascii_case(&prefix) {
            return Some(arg[prefix.len()..].to_owned());
        }
    }
    None
}

impl SetupApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        vencordex_ui::theme::setup(&cc.egui_ctx);
        let icon = load_color_image(include_bytes!("../app.ico")).map(|image| {
            cc.egui_ctx
                .load_texture("app-icon", image, egui::TextureOptions::LINEAR)
        });
        let (tx, rx) = channel();
        let target_dir = arg_value("--dir")
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_else(|| DEFAULT_TARGET.to_owned());
        Self {
            paths: SetupPaths::detect(),
            icon,
            target_dir,
            patch_shortcuts: true,
            create_settings_shortcut: true,
            register_uninstall: true,
            auto_update: true,
            step: Step::Config,
            tx,
            rx,
        }
    }

    fn start_install(&mut self) {
        let trimmed = self.target_dir.trim();
        let target_dir = if trimmed.is_empty() {
            PathBuf::from(DEFAULT_TARGET)
        } else {
            PathBuf::from(trimmed)
        };
        self.target_dir = target_dir.to_string_lossy().into_owned();
        let options = InstallOptions {
            target_dir,
            patch_shortcuts: self.patch_shortcuts,
            create_settings_shortcut: self.create_settings_shortcut,
            register_uninstall: self.register_uninstall,
            auto_update: self.auto_update,
        };
        self.step = Step::Progress(ProgressState {
            phase: ProgressPhase::StartAnim { t0: Instant::now() },
            options,
            result: None,
        });
    }

    fn advance(&mut self, ctx: &egui::Context) {
        if let Ok(result) = self.rx.try_recv()
            && let Step::Progress(progress) = &mut self.step
        {
            progress.result = Some(result);
        }

        let mut next: Option<Step> = None;
        if let Step::Progress(progress) = &mut self.step {
            match &progress.phase {
                ProgressPhase::StartAnim { t0 } => {
                    if t0.elapsed() >= Duration::from_millis(300) {
                        let options = progress.options.clone();
                        let paths = self.paths.clone();
                        let tx = self.tx.clone();
                        std::thread::spawn(move || {
                            let _ = tx.send(install::install(&options, &paths));
                        });
                        progress.phase = ProgressPhase::Working;
                        ctx.request_repaint();
                    } else {
                        ctx.request_repaint_after(Duration::from_millis(15));
                    }
                }
                ProgressPhase::Working => {
                    if let Some(result) = progress.result.take() {
                        match result {
                            Ok(summary) => {
                                progress.phase = ProgressPhase::FinishAnim {
                                    t0: Instant::now(),
                                    summary,
                                };
                                ctx.request_repaint();
                            }
                            Err(message) => next = Some(Step::Error { message }),
                        }
                    }
                }
                ProgressPhase::FinishAnim { t0, summary } => {
                    if t0.elapsed() >= Duration::from_millis(400) {
                        let summary = summary.clone();
                        next = Some(Step::Success {
                            exe_path: summary.exe_path,
                            linked: summary.linked_shortcuts,
                            registered: summary.registered_uninstall,
                            auto_update: summary.auto_update,
                        });
                    } else {
                        ctx.request_repaint_after(Duration::from_millis(15));
                    }
                }
            }
        }
        if let Some(step) = next {
            self.step = step;
        }
    }

    fn header(&self, ui: &mut Ui, painter: &egui::Painter) -> bool {
        let icon_rect = Rect::from_min_size(Pos2::new(M, 16.0), Vec2::splat(18.0));
        if let Some(icon) = &self.icon {
            painter.image(
                icon.id(),
                icon_rect,
                Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0)),
                egui::Color32::WHITE,
            );
        }
        let brand = painter.layout_no_wrap("VencordEX".to_owned(), font_semibold(13.5), TEXT);
        let brand_x = M + 18.0 + 9.0;
        painter.galley(
            Pos2::new(brand_x, 25.0 - brand.size().y / 2.0),
            brand.clone(),
            TEXT,
        );
        let subtitle =
            painter.layout_no_wrap("Installation".to_owned(), font_regular(13.0), TEXT_3);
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
                Pos2::new(close_rect.left() - 4.0, 52.0),
            ),
        );
        let close_resp = widgets::icon_button(ui, close_rect, Icon::X, "Fermer", true, true);
        widgets::is_clicked(ui, &close_resp)
    }

    fn ui_config(&mut self, ui: &mut Ui, painter: &egui::Painter) -> Action {
        painter.text(
            Pos2::new(M, 72.0),
            Align2::LEFT_TOP,
            "Installer VencordEX",
            font_semibold(17.0),
            TEXT,
        );
        painter.text(
            Pos2::new(M, 100.0),
            Align2::LEFT_TOP,
            "Lance Discord avec Vencord et applique les mises à jour automatiquement.",
            font_regular(13.0),
            TEXT_2,
        );

        painter.text(
            Pos2::new(M, 138.0),
            Align2::LEFT_TOP,
            "Dossier de destination",
            font_regular(12.5),
            TEXT_2,
        );

        let browse_w = widgets::button_width(ui, "Parcourir…", None, 14.0);
        let input_rect = Rect::from_min_size(
            Pos2::new(M, 158.0),
            Vec2::new((W - 2.0 * M) - 8.0 - browse_w, 36.0),
        );
        painter.rect_filled(input_rect, egui::CornerRadius::same(R_CONTROL), SURFACE);
        painter.rect_stroke(
            input_rect.shrink(0.5),
            egui::CornerRadius::same(R_CONTROL),
            egui::Stroke::new(1.0, BORDER_STRONG),
            egui::StrokeKind::Inside,
        );
        let edit_resp = ui.put(
            input_rect,
            egui::TextEdit::singleline(&mut self.target_dir)
                .frame(egui::Frame::NONE)
                .margin(egui::Margin::symmetric(12, 9))
                .text_color(TEXT)
                .font(font_regular(13.0))
                .desired_width(f32::INFINITY)
                .align(egui::Align2::LEFT_CENTER),
        );
        if edit_resp.has_focus() {
            painter.rect_stroke(
                input_rect.shrink(0.5),
                egui::CornerRadius::same(R_CONTROL),
                egui::Stroke::new(1.5, ACCENT_INK),
                egui::StrokeKind::Inside,
            );
        }

        let browse_rect = Rect::from_min_size(
            Pos2::new(W - M - browse_w, 158.0),
            Vec2::new(browse_w, 36.0),
        );
        let browse_resp = widgets::button(
            ui,
            browse_rect,
            ButtonSpec::new("Parcourir…").secondary().height(36.0),
        );
        if widgets::is_clicked(ui, &browse_resp) {
            let start_dir = Path::new(&self.target_dir)
                .parent()
                .filter(|p| p.is_dir())
                .map(Path::to_path_buf)
                .unwrap_or_else(|| PathBuf::from(r"C:\Program Files"));
            if let Some(folder) = rfd::FileDialog::new()
                .set_title("Choisir le dossier d'installation")
                .set_directory(start_dir)
                .pick_folder()
            {
                self.target_dir = folder.join("VencordEX").to_string_lossy().into_owned();
            }
        }

        painter.text(
            Pos2::new(M, 214.0),
            Align2::LEFT_TOP,
            "Options",
            font_regular(12.5),
            TEXT_2,
        );
        let options: [(&str, &mut bool); 4] = [
            (
                "Lier les raccourcis Discord à VencordEX",
                &mut self.patch_shortcuts,
            ),
            (
                "Créer le raccourci VencordEX dans le menu Démarrer",
                &mut self.create_settings_shortcut,
            ),
            (
                "Enregistrer VencordEX dans Applications et fonctionnalités",
                &mut self.register_uninstall,
            ),
            (
                "Mettre à jour VencordEX automatiquement",
                &mut self.auto_update,
            ),
        ];
        for (i, (label, value)) in options.into_iter().enumerate() {
            let rect = Rect::from_min_size(
                Pos2::new(M, 234.0 + 30.0 * i as f32),
                Vec2::new(W - 2.0 * M, 24.0),
            );
            let (_, clicked) = widgets::checkbox(ui, rect, *value, label, true);
            if clicked {
                *value = !*value;
            }
        }

        let install_rect =
            Rect::from_min_size(Pos2::new(M, H - M - 40.0), Vec2::new(W - 2.0 * M, 40.0));
        let install_resp = widgets::button(
            ui,
            install_rect,
            ButtonSpec::new("Installer VencordEX")
                .primary()
                .height(40.0),
        );
        if widgets::is_clicked(ui, &install_resp) {
            self.start_install();
        }
        Action::None
    }

    fn ui_progress(painter: &egui::Painter, progress: &ProgressState) -> Action {
        let (fraction, title, subtitle) = match &progress.phase {
            ProgressPhase::StartAnim { t0 } => {
                let t = (t0.elapsed().as_secs_f32() / 0.30).clamp(0.0, 1.0);
                (
                    0.30 * t,
                    "Installation en cours",
                    format!(
                        "Copie des fichiers dans {}…",
                        progress.options.target_dir.display()
                    ),
                )
            }
            ProgressPhase::Working => (
                0.30,
                "Installation en cours",
                "Copie des fichiers et configuration des raccourcis…".to_owned(),
            ),
            ProgressPhase::FinishAnim { t0, .. } => {
                let t = (t0.elapsed().as_secs_f32() / 0.40).clamp(0.0, 1.0);
                (
                    0.30 + 0.70 * t,
                    "Installation en cours",
                    "Finalisation de l'installation…".to_owned(),
                )
            }
        };

        painter.text(
            Pos2::new(M, 84.0),
            Align2::LEFT_TOP,
            title,
            font_semibold(17.0),
            TEXT,
        );
        painter.text(
            Pos2::new(M, 112.0),
            Align2::LEFT_TOP,
            subtitle,
            font_regular(13.0),
            TEXT_2,
        );
        painter.text(
            Pos2::new(W - M, 146.0),
            Align2::RIGHT_TOP,
            format!("{}%", (fraction * 100.0).round() as i32),
            font_semibold(13.0),
            TEXT,
        );
        let bar_rect = Rect::from_min_size(Pos2::new(M, 170.0), Vec2::new(W - 2.0 * M, 6.0));
        widgets::progress_bar(painter, bar_rect, fraction, ACCENT);
        Action::None
    }

    fn ui_success(
        &mut self,
        ui: &mut Ui,
        painter: &egui::Painter,
        exe_path: &Path,
        linked: bool,
        registered: bool,
        auto_update: bool,
    ) -> Action {
        let icon_rect = Rect::from_center_size(Pos2::new(M + 10.0, 90.0), Vec2::splat(20.0));
        vencordex_ui::icons::paint(painter, icon_rect, Icon::CheckCircle, SUCCESS, 1.6);
        painter.text(
            Pos2::new(M + 30.0, 90.0),
            Align2::LEFT_CENTER,
            "VencordEX est installé",
            font_semibold(17.0),
            TEXT,
        );

        let panel = Rect::from_min_max(Pos2::new(M, 120.0), Pos2::new(W - M, 184.0));
        widgets::panel(painter, panel, SURFACE);
        painter.text(
            Pos2::new(M + 16.0, 136.0),
            Align2::LEFT_TOP,
            "Dossier d'installation",
            font_regular(11.5),
            TEXT_3,
        );
        let path_text = exe_path
            .parent()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();
        let shown =
            widgets::truncate_text(painter, &path_text, font_regular(13.0), W - 2.0 * M - 32.0);
        painter.text(
            Pos2::new(M + 16.0, 154.0),
            Align2::LEFT_TOP,
            &shown,
            font_regular(13.0),
            TEXT,
        );

        let mut note_y = 204.0;
        let first_note = if linked {
            "Les raccourcis Discord lancent désormais VencordEX."
        } else {
            "Les raccourcis Discord n'ont pas été modifiés."
        };
        let second_note = if auto_update {
            "Les mises à jour s'installent automatiquement en arrière-plan."
        } else {
            "Les mises à jour automatiques ne sont pas activées."
        };
        painter.text(
            Pos2::new(M, note_y),
            Align2::LEFT_CENTER,
            first_note,
            font_regular(12.5),
            TEXT_2,
        );
        note_y += 22.0;
        painter.text(
            Pos2::new(M, note_y),
            Align2::LEFT_CENTER,
            second_note,
            font_regular(12.5),
            TEXT_2,
        );
        note_y += 22.0;
        if registered {
            painter.text(
                Pos2::new(M, note_y),
                Align2::LEFT_CENTER,
                "Vous pouvez désinstaller VencordEX depuis les paramètres Windows.",
                font_regular(12.5),
                TEXT_2,
            );
        }

        let gap = 10.0;
        let btn_w = (W - 2.0 * M - gap) / 2.0;
        let btn_y = H - M - 40.0;
        let launch_rect = Rect::from_min_size(Pos2::new(M, btn_y), Vec2::new(btn_w, 40.0));
        let finish_rect =
            Rect::from_min_size(Pos2::new(M + btn_w + gap, btn_y), Vec2::new(btn_w, 40.0));
        let launch = widgets::button(
            ui,
            launch_rect,
            ButtonSpec::new("Lancer Discord")
                .primary()
                .enabled(exe_path.is_file())
                .height(40.0),
        );
        let finish = widgets::button(
            ui,
            finish_rect,
            ButtonSpec::new("Terminer").secondary().height(40.0),
        );
        if widgets::is_clicked(ui, &launch) {
            return Action::Launch(exe_path.to_path_buf());
        }
        if widgets::is_clicked(ui, &finish) {
            return Action::Exit;
        }
        Action::None
    }

    fn ui_error(&mut self, ui: &mut Ui, painter: &egui::Painter, message: &str) -> Action {
        let icon_rect = Rect::from_center_size(Pos2::new(M + 10.0, 90.0), Vec2::splat(20.0));
        vencordex_ui::icons::paint(painter, icon_rect, Icon::Alert, DANGER, 1.6);
        painter.text(
            Pos2::new(M + 30.0, 90.0),
            Align2::LEFT_CENTER,
            "L'installation a échoué",
            font_semibold(17.0),
            TEXT,
        );
        let galley = painter.layout(message.to_owned(), font_regular(13.0), TEXT_2, W - 2.0 * M);
        painter.galley(Pos2::new(M, 130.0), galley, TEXT_2);

        let close_rect =
            Rect::from_min_size(Pos2::new(M, H - M - 40.0), Vec2::new(W - 2.0 * M, 40.0));
        let close_resp = widgets::button(
            ui,
            close_rect,
            ButtonSpec::new("Fermer").secondary().height(40.0),
        );
        if widgets::is_clicked(ui, &close_resp) {
            return Action::Exit;
        }
        Action::None
    }

    fn ui(&mut self, ui: &mut Ui) -> Action {
        widgets::window_surface(ui);
        let painter = ui.painter().clone();
        if self.header(ui, &painter) {
            return Action::Exit;
        }
        match &mut self.step {
            Step::Config => self.ui_config(ui, &painter),
            Step::Progress(progress) => Self::ui_progress(&painter, progress),
            Step::Success {
                exe_path,
                linked,
                registered,
                auto_update,
            } => {
                let exe_path = exe_path.clone();
                let linked = *linked;
                let registered = *registered;
                let auto_update = *auto_update;
                self.ui_success(ui, &painter, &exe_path, linked, registered, auto_update)
            }
            Step::Error { message } => {
                let message = message.clone();
                self.ui_error(ui, &painter, &message)
            }
        }
    }
}

impl eframe::App for SetupApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.advance(&ctx);
        if ctx.input(|i| i.key_pressed(egui::Key::Escape))
            && !matches!(self.step, Step::Progress(_))
        {
            ctx.send_viewport_cmd(ViewportCommand::Close);
            return;
        }
        match self.ui(ui) {
            Action::None => {}
            Action::Exit => ctx.send_viewport_cmd(ViewportCommand::Close),
            Action::Launch(exe_path) => {
                let _ = install::launch_installed(&exe_path);
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
        }
    }
}

fn main() {
    let icon = load_icon(include_bytes!("../app.ico"));
    let pos = centered_position(WINDOW_SIZE.0, WINDOW_SIZE.1);
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Installation de VencordEX")
        .with_decorations(false)
        .with_transparent(true)
        .with_has_shadow(false)
        .with_resizable(false)
        .with_active(true)
        .with_drag_and_drop(false)
        .with_inner_size([WINDOW_SIZE.0, WINDOW_SIZE.1])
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
        "Installation de VencordEX",
        options,
        Box::new(|cc| Ok(Box::new(SetupApp::new(cc)))),
    );
}
