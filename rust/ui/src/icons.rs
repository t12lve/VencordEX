//! Jeu d'icônes filaires maison : grille 24, trait 1,5 px à 16 px, un seul style.

use eframe::egui::{Color32, Painter, Pos2, Rect, Stroke, Vec2};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Icon {
    Check,
    CheckCircle,
    X,
    Minus,
    Play,
    Zap,
    Undo,
    Redo,
    Refresh,
    Download,
    Upload,
    Archive,
    Folder,
    Settings,
    Link,
    Alert,
    Clock,
    External,
    Info,
}

fn arc_points(
    cx: f32,
    cy: f32,
    rx: f32,
    ry: f32,
    start_deg: f32,
    end_deg: f32,
    steps: usize,
) -> Vec<Pos2> {
    let mut pts = Vec::with_capacity(steps + 1);
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let a = (start_deg + (end_deg - start_deg) * t).to_radians();
        pts.push(Pos2::new(cx + rx * a.cos(), cy + ry * a.sin()));
    }
    pts
}

/// Dessine une icône dans `rect` (carré). `stroke` est l'épaisseur en points.
pub fn paint(painter: &Painter, rect: Rect, icon: Icon, color: Color32, stroke: f32) {
    let s = rect.width().min(rect.height()) / 24.0;
    let o = Pos2::new(rect.center().x - 12.0 * s, rect.center().y - 12.0 * s);
    let p = |x: f32, y: f32| -> Pos2 { Pos2::new(o.x + x * s, o.y + y * s) };
    let st = Stroke::new(stroke, color);
    let line = |a: Pos2, b: Pos2| {
        painter.line_segment([a, b], st);
    };
    let path = |pts: Vec<Pos2>| {
        painter.line(pts, st);
    };
    let arrow_head = |tip: Pos2, dir: Vec2| {
        let d = dir.normalized();
        let back = -d * (3.4 * s);
        let perp = Vec2::new(-d.y, d.x) * (2.3 * s);
        line(tip, tip + back + perp);
        line(tip, tip + back - perp);
    };
    let arc = |cx: f32, cy: f32, r: f32, start: f32, end: f32, steps: usize| -> Vec<Pos2> {
        arc_points(cx, cy, r, r, start, end, steps)
            .into_iter()
            .map(|q| p(q.x, q.y))
            .collect()
    };

    match icon {
        Icon::Check => {
            path(vec![p(4.5, 12.5), p(9.5, 17.5), p(19.5, 6.5)]);
        }
        Icon::CheckCircle => {
            painter.circle_stroke(p(12.0, 12.0), 9.0 * s, st);
            path(vec![p(8.0, 12.2), p(11.0, 15.2), p(16.2, 9.0)]);
        }
        Icon::X => {
            line(p(6.0, 6.0), p(18.0, 18.0));
            line(p(18.0, 6.0), p(6.0, 18.0));
        }
        Icon::Minus => {
            line(p(5.0, 12.0), p(19.0, 12.0));
        }
        Icon::Play => {
            path(vec![p(7.5, 4.5), p(19.0, 12.0), p(7.5, 19.5), p(7.5, 4.5)]);
        }
        Icon::Zap => {
            path(vec![
                p(13.0, 2.5),
                p(4.5, 13.5),
                p(11.0, 13.5),
                p(10.5, 21.5),
                p(19.5, 10.5),
                p(13.0, 10.5),
                p(13.0, 2.5),
            ]);
        }
        Icon::Undo => {
            // Arc ouvert en haut à gauche, flèche vers le bas à gauche (rotation antihoraire).
            path(arc(12.0, 12.5, 8.5, -55.0, 225.0, 28));
            let a = 225f32.to_radians();
            let end = p(12.0 + 8.5 * a.cos(), 12.5 + 8.5 * a.sin());
            arrow_head(end, Vec2::new(a.sin(), -a.cos()));
        }
        Icon::Redo => {
            path(arc(12.0, 12.5, 8.5, 235.0, 515.0, 28));
            let a = 515f32.to_radians();
            let end = p(12.0 + 8.5 * a.cos(), 12.5 + 8.5 * a.sin());
            arrow_head(end, Vec2::new(-a.sin(), a.cos()));
        }
        Icon::Refresh => {
            path(arc(12.0, 12.0, 8.5, -40.0, 250.0, 28));
            let a = 250f32.to_radians();
            let end = p(12.0 + 8.5 * a.cos(), 12.0 + 8.5 * a.sin());
            arrow_head(end, Vec2::new(a.sin(), -a.cos()));
        }
        Icon::Download => {
            line(p(12.0, 3.5), p(12.0, 15.0));
            path(vec![p(7.5, 11.0), p(12.0, 15.5), p(16.5, 11.0)]);
            path(vec![
                p(4.5, 16.5),
                p(4.5, 20.0),
                p(19.5, 20.0),
                p(19.5, 16.5),
            ]);
        }
        Icon::Upload => {
            line(p(12.0, 15.5), p(12.0, 4.0));
            path(vec![p(7.5, 8.5), p(12.0, 4.0), p(16.5, 8.5)]);
            path(vec![
                p(4.5, 16.5),
                p(4.5, 20.0),
                p(19.5, 20.0),
                p(19.5, 16.5),
            ]);
        }
        Icon::Archive => {
            painter.rect_stroke(
                Rect::from_min_max(p(3.5, 4.0), p(20.5, 20.0)),
                2.0 * s,
                st,
                eframe::egui::StrokeKind::Middle,
            );
            line(p(3.5, 9.5), p(20.5, 9.5));
            line(p(9.5, 14.0), p(14.5, 14.0));
        }
        Icon::Folder => {
            path(vec![
                p(3.0, 7.0),
                p(3.0, 18.5),
                p(21.0, 18.5),
                p(21.0, 8.0),
                p(12.5, 8.0),
                p(10.5, 5.5),
                p(4.5, 5.5),
                p(3.0, 7.0),
            ]);
        }
        Icon::Settings => {
            for (y, knob) in [(6.0, 9.0), (12.0, 15.5), (18.0, 7.5)] {
                line(p(3.5, y), p(knob - 2.2, y));
                line(p(knob + 2.2, y), p(20.5, y));
                painter.circle_stroke(p(knob, y), 2.2 * s, st);
            }
        }
        Icon::Link => {
            // Deux maillons en capsule inclinés à 45°.
            let capsule = |cx: f32, cy: f32, angle_deg: f32| -> Vec<Pos2> {
                let hw = 5.4 * s;
                let hh = 2.7 * s;
                let r = 2.4 * s;
                let a = angle_deg.to_radians();
                let (sin, cos) = a.sin_cos();
                let mut pts = Vec::new();
                // Coins arrondis dans le repère local, puis rotation autour du centre.
                let corners = [
                    (hw - r, -(hh - r), -90.0f32, 0.0f32),
                    (hw - r, hh - r, 0.0, 90.0),
                    (-(hw - r), hh - r, 90.0, 180.0),
                    (-(hw - r), -(hh - r), 180.0, 270.0),
                ];
                for (ox, oy, a0, a1) in corners {
                    for k in 0..=4 {
                        let ang = (a0 + (a1 - a0) * k as f32 / 4.0).to_radians();
                        let lx = ox + r * ang.cos();
                        let ly = oy + r * ang.sin();
                        let rx = lx * cos - ly * sin;
                        let ry = lx * sin + ly * cos;
                        pts.push(p(cx + rx, cy + ry));
                    }
                }
                pts.push(pts[0]);
                pts
            };
            path(capsule(8.3, 15.7, -45.0));
            path(capsule(15.7, 8.3, -45.0));
            line(p(9.4, 14.6), p(14.6, 9.4));
        }
        Icon::Alert => {
            path(vec![
                p(12.0, 3.5),
                p(21.5, 20.0),
                p(2.5, 20.0),
                p(12.0, 3.5),
            ]);
            line(p(12.0, 9.5), p(12.0, 14.5));
            painter.circle_filled(p(12.0, 17.2), 0.9 * s, color);
        }
        Icon::Clock => {
            painter.circle_stroke(p(12.0, 12.0), 8.8 * s, st);
            path(vec![p(12.0, 7.0), p(12.0, 12.0), p(15.5, 14.0)]);
        }
        Icon::External => {
            path(vec![p(13.0, 4.5), p(19.5, 4.5), p(19.5, 11.0)]);
            line(p(19.5, 4.5), p(11.0, 13.0));
            path(vec![
                p(17.0, 13.5),
                p(17.0, 19.0),
                p(5.0, 19.0),
                p(5.0, 7.0),
                p(10.5, 7.0),
            ]);
        }
        Icon::Info => {
            painter.circle_stroke(p(12.0, 12.0), 8.8 * s, st);
            line(p(12.0, 11.0), p(12.0, 16.5));
            painter.circle_filled(p(12.0, 7.6), 0.95 * s, color);
        }
    }
}
