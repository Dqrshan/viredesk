//! A small stroke icon set drawn on a 24-unit grid with round caps,
//! so every icon shares one weight and style.

use std::f32::consts::{PI, TAU};

use eframe::egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, vec2};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Icon {
    Share,
    Copy,
    Check,
    Close,
    Settings,
    Eye,
    Pointer,
    Keyboard,
    Expand,
    Shrink,
    Stop,
    Back,
    Alert,
    Arrow,
    Refresh,
    Lock,
}

struct Pen<'a> {
    painter: &'a Painter,
    origin: Pos2,
    scale: f32,
    stroke: Stroke,
    color: Color32,
}

impl Pen<'_> {
    fn p(&self, x: f32, y: f32) -> Pos2 {
        self.origin + vec2(x, y) * self.scale
    }

    fn line(&self, points: &[(f32, f32)]) {
        let points: Vec<Pos2> = points.iter().map(|&(x, y)| self.p(x, y)).collect();
        // Round joins and caps: dots at each vertex cover the seams.
        for point in &points {
            self.painter
                .circle_filled(*point, self.stroke.width / 2.0, self.color);
        }
        self.painter.add(Shape::line(points, self.stroke));
    }

    fn closed(&self, points: &[(f32, f32)]) {
        let mut all = points.to_vec();
        all.push(points[0]);
        self.line(&all);
    }

    fn rect(&self, x: f32, y: f32, w: f32, h: f32, r: f32) {
        let rect = Rect::from_min_size(self.p(x, y), vec2(w, h) * self.scale);
        self.painter.rect_stroke(
            rect,
            r * self.scale,
            self.stroke,
            eframe::egui::StrokeKind::Middle,
        );
    }

    fn circle(&self, x: f32, y: f32, r: f32) {
        self.painter
            .circle_stroke(self.p(x, y), r * self.scale, self.stroke);
    }

    fn dot(&self, x: f32, y: f32, r: f32) {
        self.painter
            .circle_filled(self.p(x, y), r * self.scale, self.color);
    }

    fn arc(&self, x: f32, y: f32, r: f32, from: f32, to: f32) {
        let steps = 20;
        let points: Vec<(f32, f32)> = (0..=steps)
            .map(|i| {
                let a = from + (to - from) * i as f32 / steps as f32;
                (x + r * a.cos(), y + r * a.sin())
            })
            .collect();
        self.line(&points);
    }
}

pub fn draw(painter: &Painter, rect: Rect, icon: Icon, color: Color32) {
    let scale = rect.width().min(rect.height()) / 24.0;
    let pen = Pen {
        painter,
        origin: rect.center() - vec2(12.0, 12.0) * scale,
        scale,
        stroke: Stroke::new((1.8 * scale).max(1.4), color),
        color,
    };
    match icon {
        Icon::Share => {
            pen.rect(3.0, 4.0, 18.0, 12.5, 2.0);
            pen.line(&[(8.0, 20.0), (16.0, 20.0)]);
            pen.line(&[(12.0, 13.0), (12.0, 7.5)]);
            pen.line(&[(9.5, 10.0), (12.0, 7.5), (14.5, 10.0)]);
        }
        Icon::Copy => {
            pen.rect(8.5, 8.5, 12.0, 12.0, 2.0);
            pen.line(&[
                (15.5, 5.5),
                (15.5, 4.5),
                (14.5, 3.5),
                (4.5, 3.5),
                (3.5, 4.5),
                (3.5, 14.5),
                (4.5, 15.5),
                (5.5, 15.5),
            ]);
        }
        Icon::Check => pen.line(&[(5.0, 12.5), (10.0, 17.5), (19.0, 7.0)]),
        Icon::Close => {
            pen.line(&[(6.5, 6.5), (17.5, 17.5)]);
            pen.line(&[(17.5, 6.5), (6.5, 17.5)]);
        }
        Icon::Settings => {
            // Three sliders read as "settings" more clearly than a tiny gear.
            for (y, knob) in [(6.0, 15.0), (12.0, 8.0), (18.0, 13.0)] {
                pen.line(&[(4.0, y), (knob - 2.5, y)]);
                pen.line(&[(knob + 2.5, y), (20.0, y)]);
                pen.circle(knob, y, 2.5);
            }
        }
        Icon::Eye => {
            pen.arc(12.0, 22.5, 14.0, PI * 1.253, PI * 1.747);
            pen.arc(12.0, 1.5, 14.0, PI * 0.253, PI * 0.747);
            pen.circle(12.0, 12.0, 3.0);
        }
        Icon::Pointer => {
            pen.closed(&[
                (6.0, 3.5),
                (6.0, 18.5),
                (10.0, 14.8),
                (12.8, 20.5),
                (15.2, 19.4),
                (12.6, 13.8),
                (18.0, 13.8),
            ]);
        }
        Icon::Keyboard => {
            pen.rect(2.5, 6.0, 19.0, 12.0, 2.0);
            for x in [6.5, 10.0, 13.5, 17.0] {
                pen.dot(x, 10.0, 0.9);
            }
            pen.line(&[(8.0, 14.0), (16.0, 14.0)]);
        }
        Icon::Expand => {
            pen.line(&[(4.0, 9.0), (4.0, 4.0), (9.0, 4.0)]);
            pen.line(&[(15.0, 4.0), (20.0, 4.0), (20.0, 9.0)]);
            pen.line(&[(20.0, 15.0), (20.0, 20.0), (15.0, 20.0)]);
            pen.line(&[(9.0, 20.0), (4.0, 20.0), (4.0, 15.0)]);
        }
        Icon::Shrink => {
            pen.line(&[(4.0, 9.0), (9.0, 9.0), (9.0, 4.0)]);
            pen.line(&[(15.0, 4.0), (15.0, 9.0), (20.0, 9.0)]);
            pen.line(&[(20.0, 15.0), (15.0, 15.0), (15.0, 20.0)]);
            pen.line(&[(9.0, 20.0), (9.0, 15.0), (4.0, 15.0)]);
        }
        Icon::Stop => {
            pen.arc(12.0, 12.5, 8.0, -PI * 0.28, PI * 1.28);
            pen.line(&[(12.0, 3.0), (12.0, 11.0)]);
        }
        Icon::Back => {
            pen.line(&[(19.0, 12.0), (5.0, 12.0)]);
            pen.line(&[(10.5, 6.5), (5.0, 12.0), (10.5, 17.5)]);
        }
        Icon::Arrow => {
            pen.line(&[(5.0, 12.0), (19.0, 12.0)]);
            pen.line(&[(13.5, 6.5), (19.0, 12.0), (13.5, 17.5)]);
        }
        Icon::Alert => {
            pen.closed(&[(12.0, 3.5), (21.0, 19.5), (3.0, 19.5)]);
            pen.line(&[(12.0, 9.5), (12.0, 13.5)]);
            pen.dot(12.0, 16.6, 1.1);
        }
        Icon::Refresh => {
            pen.arc(12.0, 12.0, 7.5, -PI * 0.35, TAU * 0.78);
            pen.line(&[(17.8, 2.8), (17.6, 7.6), (12.9, 7.4)]);
        }
        Icon::Lock => {
            pen.rect(5.0, 10.5, 14.0, 10.0, 2.0);
            pen.arc(12.0, 10.5, 4.0, PI, TAU);
            pen.line(&[(8.0, 10.5), (8.0, 9.5)]);
            pen.line(&[(16.0, 10.5), (16.0, 9.5)]);
            pen.dot(12.0, 15.5, 1.2);
        }
    }
}

/// The VireDesk mark: a pointer with two signal arcs, drawn to match the app icon.
pub fn mark(painter: &Painter, rect: Rect, edge: Option<Color32>) {
    let s = rect.width() / 256.0;
    let o = rect.min;
    let p = |x: f32, y: f32| o + vec2(x, y) * s;
    let tile = Rect::from_min_max(p(12.0, 12.0), p(244.0, 244.0));
    let radius = 58.0 * s;
    painter.rect_filled(tile, radius, Color32::from_rgb(21, 24, 29));
    if let Some(color) = edge {
        painter.rect_stroke(
            tile,
            radius,
            Stroke::new(1.0_f32, color),
            eframe::egui::StrokeKind::Inside,
        );
    }
    let orange = Color32::from_rgb(255, 106, 43);
    for r in [50.0_f32, 86.0] {
        let points: Vec<Pos2> = (0..=24)
            .map(|i| {
                let a = (-52.0_f32 + 70.0 * i as f32 / 24.0).to_radians();
                p(84.0 + r * a.cos(), 96.0 + r * a.sin())
            })
            .collect();
        for end in [points[0], points[points.len() - 1]] {
            painter.circle_filled(end, 7.5 * s, orange);
        }
        painter.add(Shape::line(points, Stroke::new(15.0 * s, orange)));
    }
    // The pointer is concave: fill it as an explicit triangle mesh, then
    // outline it so the edges are antialiased.
    let outline = [
        p(84.0, 96.0),
        p(84.0, 199.0),
        p(108.0, 175.0),
        p(126.0, 214.0),
        p(142.0, 207.0),
        p(125.0, 168.0),
        p(160.0, 168.0),
    ];
    let mut mesh = eframe::egui::Mesh::default();
    for point in outline {
        mesh.colored_vertex(point, Color32::WHITE);
    }
    for [a, b, c] in [[0, 1, 2], [0, 2, 5], [0, 5, 6], [2, 3, 4], [2, 4, 5]] {
        mesh.add_triangle(a, b, c);
    }
    painter.add(Shape::mesh(mesh));
    painter.add(Shape::closed_line(
        outline.to_vec(),
        Stroke::new(6.0 * s, Color32::WHITE),
    ));
}
