//! Dialogue affiché quand Discord est ouvert et qu'une mise à jour doit être patchée.

use eframe::egui::{self, Align2, Pos2, Rect, Ui, Vec2};

use vencordex_ui::icons::Icon;
use vencordex_ui::theme::*;
use vencordex_ui::widgets::{self, ButtonSpec};

use crate::app::preloader::PreloaderState;
use crate::app::{AppCtx, BgMsg, ScreenAction};

pub const WINDOW_SIZE: (f32, f32) = (470.0, 280.0);
const W: f32 = WINDOW_SIZE.0;
const H: f32 = WINDOW_SIZE.1;
const M: f32 = 24.0;

pub struct ConfirmState {
    test_only: bool,
    passed_args: Vec<String>,
}

impl ConfirmState {
    pub fn new(test_only: bool, passed_args: Vec<String>) -> Self {
        Self {
            test_only,
            passed_args,
        }
    }

    pub fn on_msg(&mut self, _msg: BgMsg, _data: &AppCtx) -> ScreenAction {
        ScreenAction::None
    }

    pub fn ui(&mut self, ui: &mut Ui, data: &AppCtx) -> ScreenAction {
        widgets::window_surface(ui);
        let painter = ui.painter().clone();

        // --- En-tête ---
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
        widgets::drag_area(
            ui,
            Rect::from_min_max(
                Pos2::new(0.0, 0.0),
                Pos2::new(close_rect.left() - 4.0, 52.0),
            ),
        );
        let close_resp = widgets::icon_button(ui, close_rect, Icon::X, "Fermer", true, true);
        if widgets::is_clicked(ui, &close_resp) {
            return ScreenAction::Exit;
        }

        // --- Contenu ---
        painter.text(
            Pos2::new(M, 88.0),
            Align2::LEFT_TOP,
            "Discord est ouvert",
            font_semibold(17.0),
            TEXT,
        );

        let paragraph = "Cette version de Discord n'est pas encore patchée. Redémarrez Discord pour appliquer Vencord, ou reportez le patch au prochain lancement.";
        let galley = painter.layout(
            paragraph.to_owned(),
            font_regular(13.0),
            TEXT_2,
            W - 2.0 * M,
        );
        painter.galley(Pos2::new(M, 122.0), galley, TEXT_2);

        // --- Boutons ---
        let gap = 8.0;
        let btn_w = (W - 2.0 * M - gap) / 2.0;
        let btn_y = H - M - 36.0;
        let restart_rect = Rect::from_min_size(Pos2::new(M, btn_y), Vec2::new(btn_w, 36.0));
        let later_rect =
            Rect::from_min_size(Pos2::new(M + btn_w + gap, btn_y), Vec2::new(btn_w, 36.0));

        let restart = widgets::button(
            ui,
            restart_rect,
            ButtonSpec::new("Redémarrer Discord").primary().height(36.0),
        );
        let later = widgets::button(
            ui,
            later_rect,
            ButtonSpec::new("Au prochain lancement")
                .secondary()
                .height(36.0),
        );

        if widgets::is_clicked(ui, &restart) {
            let state = if self.test_only {
                PreloaderState::standard(data, true, self.passed_args.clone())
            } else {
                PreloaderState::restart(data, false, self.passed_args.clone())
            };
            return ScreenAction::OpenPreloader(Box::new(state));
        }
        if widgets::is_clicked(ui, &later) {
            let state = if self.test_only {
                PreloaderState::standard(data, true, self.passed_args.clone())
            } else {
                PreloaderState::deferred(data, self.passed_args.clone())
            };
            return ScreenAction::OpenPreloader(Box::new(state));
        }

        ScreenAction::None
    }
}
