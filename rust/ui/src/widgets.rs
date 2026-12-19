//! Contrôles dessinés à la main : boutons, cases, barre de progression, chrome de fenêtre.

use eframe::egui::{
    Color32, CornerRadius, CursorIcon, Key, Painter, Pos2, Rect, Response, Sense, Stroke,
    StrokeKind, Ui, Vec2, ViewportCommand,
};

use crate::icons::{Icon, paint as paint_icon};
use crate::theme::*;

/// Fond de fenêtre arrondi et hairline (même calque que les contrôles pour suivre l'opacité).
pub fn window_surface(ui: &Ui) {
    let rect = ui.max_rect();
    let painter = ui.painter().clone();
    painter.rect_filled(rect, CornerRadius::same(R_WINDOW), BG);
    painter.rect_stroke(
        rect.shrink(0.5),
        CornerRadius::same(R_WINDOW),
        Stroke::new(1.0, BORDER_STRONG),
        StrokeKind::Inside,
    );
}

pub fn panel(painter: &Painter, rect: Rect, fill: Color32) {
    painter.rect_filled(rect, CornerRadius::same(R_PANEL), fill);
    painter.rect_stroke(
        rect.shrink(0.5),
        CornerRadius::same(R_PANEL),
        Stroke::new(1.0, BORDER),
        StrokeKind::Inside,
    );
}

pub fn hline(painter: &Painter, x0: f32, x1: f32, y: f32, color: Color32) {
    painter.line_segment(
        [Pos2::new(x0, y), Pos2::new(x1, y)],
        Stroke::new(1.0, color),
    );
}

pub fn status_dot(painter: &Painter, center: Pos2, radius: f32, color: Color32) {
    painter.circle_filled(center, radius, color);
}

/// Petit indicateur d'activité (arc tournant) pour les actions en cours.
pub fn spinner(painter: &Painter, center: Pos2, radius: f32, color: Color32, time: f64) {
    let sweep = 100.0f32;
    let start = (time * 300.0) as f32 % 360.0;
    let mut pts = Vec::with_capacity(13);
    for i in 0..=12 {
        let a = (start + sweep * i as f32 / 12.0).to_radians();
        pts.push(Pos2::new(
            center.x + radius * a.cos(),
            center.y + radius * a.sin(),
        ));
    }
    painter.line(pts, Stroke::new(1.6, color));
}

/// Zone de glissement de la fenêtre sans décorations natives.
pub fn drag_area(ui: &mut Ui, rect: Rect) {
    let id = ui.make_persistent_id((
        "drag-area",
        rect.min.x as i32,
        rect.min.y as i32,
        rect.max.x as i32,
        rect.max.y as i32,
    ));
    let response = ui.interact(rect, id, Sense::drag());
    if response.dragged() {
        ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Variant {
    Primary,
    Secondary,
    Ghost,
    Danger,
}

pub struct ButtonSpec<'a> {
    pub label: &'a str,
    pub icon: Option<Icon>,
    pub variant: Variant,
    pub enabled: bool,
    pub height: f32,
}

impl<'a> ButtonSpec<'a> {
    pub fn new(label: &'a str) -> Self {
        Self {
            label,
            icon: None,
            variant: Variant::Secondary,
            enabled: true,
            height: 34.0,
        }
    }
    pub fn primary(mut self) -> Self {
        self.variant = Variant::Primary;
        self
    }
    pub fn secondary(mut self) -> Self {
        self.variant = Variant::Secondary;
        self
    }
    pub fn ghost(mut self) -> Self {
        self.variant = Variant::Ghost;
        self
    }
    pub fn danger(mut self) -> Self {
        self.variant = Variant::Danger;
        self
    }
    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }
    pub fn with_variant(mut self, variant: Variant) -> Self {
        self.variant = variant;
        self
    }
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }
    pub fn height(mut self, height: f32) -> Self {
        self.height = height;
        self
    }
}

fn register_focus(ui: &mut Ui, response: &Response, enabled: bool) {
    if enabled {
        ui.memory_mut(|mem| mem.interested_in_focus(response.id, ui.layer_id()));
    }
}

/// Vrai si le contrôle a été activé à la souris ou au clavier (Entrée / Espace).
pub fn is_clicked(ui: &Ui, response: &Response) -> bool {
    response.clicked()
        || (response.has_focus()
            && ui.input(|i| i.key_pressed(Key::Enter) || i.key_pressed(Key::Space)))
}

/// Bouton dessiné dans `rect` (le libellé est centré, icône optionnelle à gauche).
pub fn button(ui: &mut Ui, rect: Rect, spec: ButtonSpec) -> Response {
    let id = ui.make_persistent_id((
        "btn",
        spec.label,
        rect.min.x as i32,
        rect.min.y as i32,
        rect.max.x as i32,
    ));
    let sense = if spec.enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let response = ui.interact(rect, id, sense);
    register_focus(ui, &response, spec.enabled);
    if spec.enabled && response.clicked() {
        response.request_focus();
    }

    let hover = if spec.enabled {
        ui.ctx()
            .animate_bool_with_time(id, response.hovered(), 0.15)
    } else {
        0.0
    };
    let pressed = spec.enabled && response.is_pointer_button_down_on();

    let (fill, border, text_color) = match spec.variant {
        Variant::Primary => (
            if pressed {
                ACCENT_PRESSED
            } else {
                lerp_color(ACCENT, ACCENT_HOVER, hover)
            },
            Color32::TRANSPARENT,
            Color32::WHITE,
        ),
        Variant::Secondary => (
            lerp_color(SURFACE_2, SURFACE_3, if pressed { 1.0 } else { hover }),
            lerp_color(BORDER_STRONG, Color32::from_rgb(0x46, 0x4B, 0x58), hover),
            TEXT,
        ),
        Variant::Ghost => (
            SURFACE_2.gamma_multiply(if pressed { 0.9 } else { hover }),
            Color32::TRANSPARENT,
            lerp_color(TEXT_2, TEXT, hover),
        ),
        Variant::Danger => (
            lerp_color(
                DANGER_BG,
                Color32::from_rgb(0x38, 0x20, 0x25),
                if pressed { 1.0 } else { hover },
            ),
            lerp_color(
                Color32::from_rgb(0x4A, 0x2A, 0x30),
                Color32::from_rgb(0x6A, 0x3A, 0x42),
                hover,
            ),
            Color32::from_rgb(0xF0, 0x92, 0x96),
        ),
    };

    let dim = if spec.enabled { 1.0 } else { 0.45 };
    let painter = ui.painter().clone();

    if fill.a() > 0 {
        painter.rect_filled(
            rect,
            CornerRadius::same(R_CONTROL),
            fill.gamma_multiply(dim),
        );
    }
    if border.a() > 0 {
        painter.rect_stroke(
            rect.shrink(0.5),
            CornerRadius::same(R_CONTROL),
            Stroke::new(1.0, border.gamma_multiply(dim)),
            StrokeKind::Inside,
        );
    }

    let text_color = text_color.gamma_multiply(dim);
    let font = font_semibold(12.5);
    let galley = painter.layout_no_wrap(spec.label.to_owned(), font, text_color);
    let icon_size = 15.0;
    let icon_gap = 8.0;
    let content_w = galley.size().x
        + if spec.icon.is_some() {
            icon_size + icon_gap
        } else {
            0.0
        };
    let start_x = rect.center().x - content_w / 2.0;
    if let Some(icon) = spec.icon {
        let icon_rect = Rect::from_center_size(
            Pos2::new(start_x + icon_size / 2.0, rect.center().y),
            Vec2::splat(icon_size),
        );
        paint_icon(&painter, icon_rect, icon, text_color, 1.4);
    }
    let text_x = start_x
        + if spec.icon.is_some() {
            icon_size + icon_gap
        } else {
            0.0
        };
    painter.galley(
        Pos2::new(text_x, rect.center().y - galley.size().y / 2.0),
        galley,
        text_color,
    );

    if spec.enabled && response.has_focus() {
        painter.rect_stroke(
            rect.expand(2.0),
            CornerRadius::same(R_CONTROL + 2),
            Stroke::new(1.5, ACCENT_INK),
            StrokeKind::Middle,
        );
    }

    if spec.enabled && (response.hovered() || response.has_focus()) {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    response
}

/// Largeur naturelle d'un bouton pour un libellé et une icône optionnelle.
pub fn button_width(ui: &Ui, label: &str, icon: Option<Icon>, pad_x: f32) -> f32 {
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font_semibold(12.5), TEXT);
    galley.size().x + if icon.is_some() { 15.0 + 8.0 } else { 0.0 } + pad_x * 2.0
}

/// Bouton carré icône seule (barre de titre, actions compactes).
pub fn icon_button(
    ui: &mut Ui,
    rect: Rect,
    icon: Icon,
    tooltip: &str,
    enabled: bool,
    close_style: bool,
) -> Response {
    let id = ui.make_persistent_id(("icon-btn", icon as u8, rect.min.x as i32, rect.min.y as i32));
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let response = ui.interact(rect, id, sense).on_hover_text(tooltip);
    register_focus(ui, &response, enabled);
    if enabled && response.clicked() {
        response.request_focus();
    }
    let hover = if enabled {
        ui.ctx()
            .animate_bool_with_time(id, response.hovered(), 0.15)
    } else {
        0.0
    };
    let painter = ui.painter().clone();
    if hover > 0.0 {
        let fill = if close_style {
            Color32::from_rgb(0x4A, 0x1F, 0x24)
        } else {
            SURFACE_3
        };
        painter.rect_filled(
            rect,
            CornerRadius::same(R_SMALL),
            fill.gamma_multiply(hover * if enabled { 1.0 } else { 0.45 }),
        );
    }
    let ink = if close_style {
        lerp_color(TEXT_2, Color32::from_rgb(0xFF, 0xD5, 0xD7), hover)
    } else {
        lerp_color(TEXT_2, TEXT, hover)
    };
    let ink = ink.gamma_multiply(if enabled { 1.0 } else { 0.45 });
    let icon_rect = Rect::from_center_size(rect.center(), Vec2::splat(15.0));
    paint_icon(&painter, icon_rect, icon, ink, 1.5);
    if enabled && response.has_focus() {
        painter.rect_stroke(
            rect.expand(1.5),
            CornerRadius::same(R_SMALL + 1),
            Stroke::new(1.5, ACCENT_INK),
            StrokeKind::Middle,
        );
    }
    if enabled && response.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    response
}

/// Case à cocher personnalisée : `rect` couvre toute la ligne cliquable.
pub fn checkbox(
    ui: &mut Ui,
    rect: Rect,
    checked: bool,
    label: &str,
    enabled: bool,
) -> (Response, bool) {
    let id = ui.make_persistent_id(("checkbox", label, rect.min.y as i32));
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let response = ui.interact(rect, id, sense);
    register_focus(ui, &response, enabled);
    if enabled && response.clicked() {
        response.request_focus();
    }
    let hover = if enabled {
        ui.ctx()
            .animate_bool_with_time(id, response.hovered(), 0.15)
    } else {
        0.0
    };
    let painter = ui.painter().clone();
    let box_rect = Rect::from_min_size(
        Pos2::new(rect.left(), rect.center().y - 9.0),
        Vec2::splat(18.0),
    );
    let (fill, border) = if checked {
        (if hover > 0.0 { ACCENT_HOVER } else { ACCENT }, ACCENT)
    } else {
        (
            lerp_color(SURFACE, SURFACE_2, hover),
            lerp_color(BORDER_STRONG, Color32::from_rgb(0x55, 0x5B, 0x6B), hover),
        )
    };
    let dim = if enabled { 1.0 } else { 0.45 };
    painter.rect_filled(box_rect, CornerRadius::same(4), fill.gamma_multiply(dim));
    painter.rect_stroke(
        box_rect.shrink(0.5),
        CornerRadius::same(4),
        Stroke::new(1.0, border.gamma_multiply(dim)),
        StrokeKind::Inside,
    );
    if checked {
        let check_rect = Rect::from_center_size(box_rect.center(), Vec2::splat(13.0));
        paint_icon(
            &painter,
            check_rect,
            Icon::Check,
            Color32::WHITE.gamma_multiply(dim),
            1.8,
        );
    }
    let text_color =
        lerp_color(TEXT_2, TEXT, hover.max(if checked { 0.6 } else { 0.0 })).gamma_multiply(dim);
    painter.text(
        Pos2::new(box_rect.right() + 10.0, rect.center().y),
        eframe::egui::Align2::LEFT_CENTER,
        label,
        font_regular(13.0),
        text_color,
    );
    if enabled && response.has_focus() {
        painter.rect_stroke(
            box_rect.expand(2.0),
            CornerRadius::same(6),
            Stroke::new(1.5, ACCENT_INK),
            StrokeKind::Middle,
        );
    }
    if enabled && response.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let clicked = enabled
        && (response.clicked()
            || (response.has_focus()
                && ui.input(|i| i.key_pressed(Key::Space) || i.key_pressed(Key::Enter))));
    (response, clicked)
}

/// Barre de progression fine, sans dégradé.
pub fn progress_bar(painter: &Painter, rect: Rect, fraction: f32, color: Color32) {
    let radius = CornerRadius::same((rect.height() / 2.0).round() as u8);
    painter.rect_filled(rect, radius, SURFACE_2);
    let frac = fraction.clamp(0.0, 1.0);
    if frac > 0.0 {
        let w = (rect.width() * frac).max(rect.height());
        let fill_rect =
            Rect::from_min_size(rect.min, Vec2::new(w.min(rect.width()), rect.height()));
        painter.rect_filled(fill_rect, radius, color);
    }
}

/// Texte sur une seule ligne tronqué avec ellipse si besoin.
pub fn truncate_text(
    painter: &Painter,
    text: &str,
    font: eframe::egui::FontId,
    max_width: f32,
) -> String {
    if painter
        .layout_no_wrap(text.to_owned(), font.clone(), TEXT)
        .size()
        .x
        <= max_width
    {
        return text.to_owned();
    }
    let mut chars: Vec<char> = text.chars().collect();
    while !chars.is_empty() {
        chars.pop();
        let candidate = format!("{}…", chars.iter().collect::<String>());
        if painter
            .layout_no_wrap(candidate.clone(), font.clone(), TEXT)
            .size()
            .x
            <= max_width
        {
            return candidate;
        }
    }
    "…".to_owned()
}
