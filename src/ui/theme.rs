//! Visual tokens, fonts and the small widget kit every screen is built from.
//!
//! The look borrows from a two-way radio's faceplate: light casing, white
//! panels, an inset display window for codes and fingerprints, and indicator
//! lamps for live state. Orange is reserved for the primary action and "live".

use std::sync::Arc;

use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Frame,
    Margin, Rect, Response, Sense, Shadow, Stroke, StrokeKind, Ui, Vec2, WidgetInfo, WidgetType,
    vec2,
};

use super::icons::{self, Icon};

pub const CASING: Color32 = Color32::from_rgb(237, 239, 242);
pub const FACE: Color32 = Color32::WHITE;
pub const INSET: Color32 = Color32::from_rgb(245, 246, 248);
pub const LINE: Color32 = Color32::from_rgb(220, 224, 229);
pub const LINE_STRONG: Color32 = Color32::from_rgb(195, 201, 209);
pub const INK: Color32 = Color32::from_rgb(21, 24, 29);
pub const TEXT_2: Color32 = Color32::from_rgb(79, 88, 101);
pub const TEXT_3: Color32 = Color32::from_rgb(104, 112, 124);

pub const SIGNAL: Color32 = Color32::from_rgb(201, 69, 15);
pub const SIGNAL_HOVER: Color32 = Color32::from_rgb(178, 59, 11);
pub const SIGNAL_SOFT: Color32 = Color32::from_rgb(253, 238, 230);
pub const LAMP: Color32 = Color32::from_rgb(242, 95, 28);

pub const GO: Color32 = Color32::from_rgb(21, 115, 71);
pub const STOP: Color32 = Color32::from_rgb(180, 35, 48);
pub const STOP_SOFT: Color32 = Color32::from_rgb(251, 231, 233);

pub const LCD: Color32 = Color32::from_rgb(228, 234, 224);
pub const LCD_EDGE: Color32 = Color32::from_rgb(196, 206, 190);
pub const LCD_INK: Color32 = Color32::from_rgb(26, 34, 22);
pub const LCD_DIM: Color32 = Color32::from_rgb(124, 138, 118);

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Weight {
    Regular,
    Medium,
    Semibold,
    Bold,
    Mono,
    MonoBold,
}

impl Weight {
    fn family(self) -> FontFamily {
        match self {
            Self::Regular => FontFamily::Proportional,
            Self::Mono => FontFamily::Monospace,
            Self::Medium => FontFamily::Name("medium".into()),
            Self::Semibold => FontFamily::Name("semibold".into()),
            Self::Bold => FontFamily::Name("bold".into()),
            Self::MonoBold => FontFamily::Name("mono-bold".into()),
        }
    }
}

pub fn font(size: f32, weight: Weight) -> FontId {
    FontId::new(size, weight.family())
}

pub fn text(value: impl Into<String>, size: f32, weight: Weight, color: Color32) -> egui::RichText {
    egui::RichText::new(value)
        .font(font(size, weight))
        .color(color)
}

pub fn install(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let faces: [(&str, &'static [u8]); 6] = [
        (
            "barlow-400",
            include_bytes!("../../assets/fonts/barlow-400.ttf"),
        ),
        (
            "barlow-500",
            include_bytes!("../../assets/fonts/barlow-500.ttf"),
        ),
        (
            "barlow-600",
            include_bytes!("../../assets/fonts/barlow-600.ttf"),
        ),
        (
            "barlow-700",
            include_bytes!("../../assets/fonts/barlow-700.ttf"),
        ),
        (
            "plex-500",
            include_bytes!("../../assets/fonts/plexmono-500.ttf"),
        ),
        (
            "plex-600",
            include_bytes!("../../assets/fonts/plexmono-600.ttf"),
        ),
    ];
    for (name, bytes) in faces {
        fonts
            .font_data
            .insert(name.into(), Arc::new(FontData::from_static(bytes)));
    }
    // egui's bundled fonts stay as fallbacks for glyphs outside Latin.
    let fallback_sans = fonts.families[&FontFamily::Proportional].clone();
    let fallback_mono = fonts.families[&FontFamily::Monospace].clone();
    let family = |first: &str, fallback: &[String]| {
        std::iter::once(first.to_owned())
            .chain(fallback.iter().cloned())
            .collect::<Vec<_>>()
    };
    fonts.families.insert(
        FontFamily::Proportional,
        family("barlow-400", &fallback_sans),
    );
    fonts
        .families
        .insert(FontFamily::Monospace, family("plex-500", &fallback_mono));
    for (name, face, fallback) in [
        ("medium", "barlow-500", &fallback_sans),
        ("semibold", "barlow-600", &fallback_sans),
        ("bold", "barlow-700", &fallback_sans),
        ("mono-bold", "plex-600", &fallback_mono),
    ] {
        fonts
            .families
            .insert(FontFamily::Name(name.into()), family(face, fallback));
    }
    ctx.set_fonts(fonts);

    let mut visuals = egui::Visuals::light();
    visuals.override_text_color = Some(INK);
    visuals.panel_fill = CASING;
    visuals.window_fill = FACE;
    visuals.extreme_bg_color = FACE;
    visuals.faint_bg_color = INSET;
    visuals.text_edit_bg_color = Some(FACE);
    visuals.hyperlink_color = SIGNAL;
    visuals.selection.bg_fill = Color32::from_rgb(250, 214, 196);
    visuals.selection.stroke = Stroke::new(2.0_f32, SIGNAL);
    visuals.text_cursor.stroke = Stroke::new(2.0_f32, SIGNAL);
    visuals.window_corner_radius = CornerRadius::same(12);
    visuals.menu_corner_radius = CornerRadius::same(10);
    visuals.window_stroke = Stroke::new(1.0_f32, LINE);
    visuals.window_shadow = Shadow {
        offset: [0, 8],
        blur: 28,
        spread: 0,
        color: Color32::from_black_alpha(30),
    };
    visuals.popup_shadow = Shadow {
        offset: [0, 6],
        blur: 20,
        spread: 0,
        color: Color32::from_black_alpha(26),
    };
    for (state, fill, stroke) in [
        (&mut visuals.widgets.noninteractive, FACE, LINE),
        (&mut visuals.widgets.inactive, FACE, LINE_STRONG),
        (&mut visuals.widgets.hovered, INSET, TEXT_3),
        (&mut visuals.widgets.active, INSET, SIGNAL),
        (&mut visuals.widgets.open, INSET, LINE_STRONG),
    ] {
        state.bg_fill = fill;
        state.weak_bg_fill = fill;
        state.bg_stroke = Stroke::new(1.0_f32, stroke);
        state.corner_radius = CornerRadius::same(8);
        state.expansion = 0.0;
    }
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, INK);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, INK);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.5_f32, INK);
    visuals.widgets.active.fg_stroke = Stroke::new(1.5_f32, INK);
    ctx.set_visuals(visuals);

    ctx.style_mut(|style| {
        use egui::TextStyle;
        style.text_styles = [
            (TextStyle::Small, font(13.0, Weight::Regular)),
            (TextStyle::Body, font(15.0, Weight::Regular)),
            (TextStyle::Button, font(15.0, Weight::Semibold)),
            (TextStyle::Heading, font(24.0, Weight::Semibold)),
            (TextStyle::Monospace, font(14.0, Weight::Mono)),
        ]
        .into();
        style.spacing.item_spacing = vec2(8.0, 8.0);
        style.spacing.button_padding = vec2(12.0, 7.0);
        style.spacing.menu_margin = Margin::same(6);
        style.spacing.interact_size.y = 32.0;
        style.interaction.selectable_labels = false;
        style.animation_time = 0.16;
    });
}

/// A white faceplate panel.
pub fn panel() -> Frame {
    Frame::new()
        .fill(FACE)
        .stroke(Stroke::new(1.0_f32, LINE))
        .corner_radius(14)
        .inner_margin(Margin::same(24))
        .shadow(Shadow {
            offset: [0, 1],
            blur: 3,
            spread: 0,
            color: Color32::from_black_alpha(14),
        })
}

/// The inset display window used for codes, fingerprints and timers.
pub fn display() -> Frame {
    Frame::new()
        .fill(LCD)
        .stroke(Stroke::new(1.0_f32, LCD_EDGE))
        .corner_radius(10)
        .inner_margin(Margin::symmetric(18, 14))
}

pub fn heading(ui: &mut Ui, value: &str) {
    ui.label(text(value, 24.0, Weight::Semibold, INK));
}

pub fn title(ui: &mut Ui, value: &str) {
    ui.label(text(value, 19.0, Weight::Semibold, INK));
}

pub fn body(ui: &mut Ui, value: &str) {
    ui.add(egui::Label::new(text(value, 15.0, Weight::Regular, TEXT_2)).wrap());
}

pub fn caption(ui: &mut Ui, value: &str) {
    ui.add(egui::Label::new(text(value, 13.0, Weight::Regular, TEXT_3)).wrap());
}

/// A small device label inside a display window.
pub fn display_label(ui: &mut Ui, value: &str) {
    ui.label(text(value, 11.0, Weight::MonoBold, LCD_DIM));
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// The one main action on a screen.
    Primary,
    /// Confident secondary action, solid ink.
    Dark,
    Secondary,
    Danger,
    /// Solid red, for "Stop sharing".
    Stop,
    /// Borderless, for toolbars.
    Ghost,
}

pub struct Button<'a> {
    label: &'a str,
    icon: Option<Icon>,
    kind: Kind,
    enabled: bool,
    height: f32,
    trailing: Option<Icon>,
}

impl<'a> Button<'a> {
    pub fn new(label: &'a str, kind: Kind) -> Self {
        Self {
            label,
            icon: None,
            kind,
            enabled: true,
            height: 40.0,
            trailing: None,
        }
    }

    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn trailing(mut self, icon: Icon) -> Self {
        self.trailing = Some(icon);
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub fn large(mut self) -> Self {
        self.height = 46.0;
        self
    }

    pub fn small(mut self) -> Self {
        self.height = 32.0;
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let size = if self.height > 40.0 { 16.0 } else { 15.0 };
        let galley =
            ui.painter()
                .layout_no_wrap(self.label.to_owned(), font(size, Weight::Semibold), INK);
        let icon_size = if self.height < 36.0 { 16.0 } else { 18.0 };
        let pad = if self.height < 36.0 { 11.0 } else { 16.0 };
        let mut width = galley.size().x + pad * 2.0;
        let icons_count = usize::from(self.icon.is_some()) + usize::from(self.trailing.is_some());
        width += icons_count as f32 * (icon_size + 8.0);
        if self.label.is_empty() {
            width = self.height;
        }
        let sense = if self.enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let (rect, response) = ui.allocate_exact_size(vec2(width, self.height), sense);
        response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, self.enabled, self.label));
        if !ui.is_rect_visible(rect) {
            return response;
        }
        let hovered = self.enabled && response.hovered();
        let pressed = self.enabled && response.is_pointer_button_down_on();
        let hover = ui.ctx().animate_bool(response.id.with("hover"), hovered);
        let (fill, fill_hover, stroke, ink) = match self.kind {
            Kind::Primary => (SIGNAL, SIGNAL_HOVER, Color32::TRANSPARENT, Color32::WHITE),
            Kind::Dark => (
                INK,
                Color32::from_rgb(45, 50, 58),
                Color32::TRANSPARENT,
                Color32::WHITE,
            ),
            Kind::Secondary => (FACE, INSET, LINE_STRONG, INK),
            Kind::Danger => (FACE, STOP_SOFT, Color32::from_rgb(226, 170, 176), STOP),
            Kind::Stop => (
                STOP,
                Color32::from_rgb(154, 28, 40),
                Color32::TRANSPARENT,
                Color32::WHITE,
            ),
            Kind::Ghost => (
                Color32::TRANSPARENT,
                Color32::from_black_alpha(10),
                Color32::TRANSPARENT,
                INK,
            ),
        };
        let mut fill = lerp(fill, fill_hover, hover);
        if pressed {
            fill = lerp(fill, Color32::BLACK, 0.06);
        }
        let alpha = if self.enabled { 1.0 } else { 0.4 };
        let radius = CornerRadius::same(if self.height < 36.0 { 7 } else { 9 });
        let painter = ui.painter();
        let body = rect.translate(vec2(0.0, if pressed { 0.5 } else { 0.0 }));
        if matches!(self.kind, Kind::Primary | Kind::Dark | Kind::Stop) && self.enabled {
            painter.rect_filled(
                body.translate(vec2(0.0, 1.0)),
                radius,
                Color32::from_black_alpha(22),
            );
        }
        painter.rect(
            body,
            radius,
            fill.gamma_multiply(alpha),
            Stroke::new(1.0_f32, stroke.gamma_multiply(alpha)),
            StrokeKind::Inside,
        );
        if response.has_focus() {
            painter.rect_stroke(
                rect.expand(3.0),
                CornerRadius::same(radius.nw + 3),
                Stroke::new(2.0_f32, SIGNAL),
                StrokeKind::Inside,
            );
        }
        let ink = ink.gamma_multiply(alpha);
        let content = galley.size().x + icons_count as f32 * (icon_size + 8.0)
            - if self.label.is_empty() { 8.0 } else { 0.0 };
        let mut x = body.center().x - content / 2.0;
        if let Some(icon) = self.icon {
            let r = Rect::from_min_size(
                egui::pos2(x, body.center().y - icon_size / 2.0),
                Vec2::splat(icon_size),
            );
            icons::draw(painter, r, icon, ink);
            x += icon_size + 8.0;
        }
        if !self.label.is_empty() {
            painter.text(
                egui::pos2(x, body.center().y),
                Align2::LEFT_CENTER,
                self.label,
                font(size, Weight::Semibold),
                ink,
            );
            x += galley.size().x + 8.0;
        }
        if let Some(icon) = self.trailing {
            let r = Rect::from_min_size(
                egui::pos2(x, body.center().y - icon_size / 2.0),
                Vec2::splat(icon_size),
            );
            icons::draw(painter, r, icon, ink);
        }
        if self.enabled {
            response.on_hover_cursor(egui::CursorIcon::PointingHand)
        } else {
            response
        }
    }
}

/// A square icon-only toolbar button with a tooltip.
pub fn icon_button(ui: &mut Ui, icon: Icon, tooltip: &str, active: bool) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(34.0), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, tooltip));
    let hover = ui
        .ctx()
        .animate_bool(response.id.with("hover"), response.hovered());
    let base = if active { INSET } else { Color32::TRANSPARENT };
    let fill = lerp(base, Color32::from_black_alpha(14), hover);
    ui.painter().rect_filled(rect, 8, fill);
    if response.has_focus() {
        ui.painter().rect_stroke(
            rect.expand(2.0),
            10,
            Stroke::new(2.0_f32, SIGNAL),
            StrokeKind::Inside,
        );
    }
    icons::draw(
        ui.painter(),
        Rect::from_center_size(rect.center(), Vec2::splat(18.0)),
        icon,
        INK,
    );
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(tooltip)
}

/// An indicator lamp. `pulse` makes it breathe for "waiting" states.
pub fn lamp(ui: &mut Ui, color: Color32, pulse: bool) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(12.0), Sense::hover());
    paint_lamp(ui, rect.center(), color, pulse);
}

pub fn paint_lamp(ui: &Ui, center: egui::Pos2, color: Color32, pulse: bool) {
    let painter = ui.painter();
    if pulse {
        let t = ui.input(|i| i.time) as f32;
        let wave = (t * 2.4).sin() * 0.5 + 0.5;
        painter.circle_filled(
            center,
            4.0 + wave * 3.0,
            color.gamma_multiply(0.18 * (1.0 - wave) + 0.06),
        );
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(33));
    } else {
        painter.circle_filled(center, 6.5, color.gamma_multiply(0.16));
    }
    painter.circle_filled(center, 4.0, color);
    painter.circle_filled(center - vec2(1.2, 1.2), 1.3, Color32::from_white_alpha(130));
}

/// Lamp plus label, the standard status line.
pub fn status(ui: &mut Ui, color: Color32, label: &str, pulse: bool) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        lamp(ui, color, pulse);
        ui.label(text(label, 14.0, Weight::Semibold, color_for_text(color)));
    });
}

/// Lamp colors are tuned for glow; text needs the darker accessible variant.
fn color_for_text(color: Color32) -> Color32 {
    if color == LAMP { SIGNAL } else { color }
}

pub fn spinner(ui: &mut Ui, size: f32, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let t = ui.input(|i| i.time) as f32;
    let center = rect.center();
    let r = size / 2.0 - 2.0;
    ui.painter()
        .circle_stroke(center, r, Stroke::new(2.5_f32, color.gamma_multiply(0.18)));
    let start = t * 5.0;
    let points: Vec<_> = (0..=24)
        .map(|i| {
            let a = start + i as f32 / 24.0 * 1.7;
            center + r * vec2(a.cos(), a.sin())
        })
        .collect();
    ui.painter().line(points, Stroke::new(2.5_f32, color));
    ui.ctx().request_repaint();
}

/// A thin horizontal progress bar that drains as time runs out.
pub fn meter(ui: &mut Ui, fraction: f32, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 4.0), Sense::hover());
    ui.painter()
        .rect_filled(rect, 2, Color32::from_black_alpha(18));
    let mut fill = rect;
    fill.set_width(rect.width() * fraction.clamp(0.0, 1.0));
    ui.painter().rect_filled(fill, 2, color);
}

/// A toggle switch with a label to its right.
pub fn switch(ui: &mut Ui, on: &mut bool, label: &str, detail: &str) -> Response {
    ui.horizontal(|ui| {
        let (rect, mut response) = ui.allocate_exact_size(vec2(40.0, 24.0), Sense::click());
        if response.clicked() {
            *on = !*on;
            response.mark_changed();
        }
        response.widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, true, *on, label));
        let t = ui.ctx().animate_bool(response.id, *on);
        let track = lerp(LINE_STRONG, GO, t);
        ui.painter().rect_filled(rect, 12, track);
        let knob = egui::pos2(
            egui::lerp(rect.left() + 12.0..=rect.right() - 12.0, t),
            rect.center().y,
        );
        ui.painter()
            .circle_filled(knob + vec2(0.0, 1.0), 9.0, Color32::from_black_alpha(30));
        ui.painter().circle_filled(knob, 9.0, Color32::WHITE);
        if response.has_focus() {
            ui.painter().rect_stroke(
                rect.expand(3.0),
                15,
                Stroke::new(2.0_f32, SIGNAL),
                StrokeKind::Inside,
            );
        }
        ui.add_space(4.0);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.label(text(label, 15.0, Weight::Semibold, INK));
            if !detail.is_empty() {
                caption(ui, detail);
            }
        });
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    })
    .inner
}

/// A soft banner for errors, notices and update prompts.
pub fn banner(
    ui: &mut Ui,
    tone: Tone,
    icon: Icon,
    message: &str,
    contents: impl FnOnce(&mut Ui),
) -> bool {
    let (fill, edge, ink) = match tone {
        Tone::Error => (STOP_SOFT, Color32::from_rgb(240, 196, 200), STOP),
        Tone::Info => (FACE, LINE, INK),
    };
    let mut dismissed = false;
    Frame::new()
        .fill(fill)
        .stroke(Stroke::new(1.0_f32, edge))
        .corner_radius(10)
        .inner_margin(Margin::symmetric(14, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
                icons::draw(ui.painter(), r, icon, ink);
                let width = (ui.available_width() - 120.0).max(120.0);
                ui.scope(|ui| {
                    ui.set_max_width(width);
                    ui.add(egui::Label::new(text(message, 14.0, Weight::Medium, ink)).wrap());
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if icon_button(ui, Icon::Close, "Dismiss", false).clicked() {
                        dismissed = true;
                    }
                    contents(ui);
                });
            });
        });
    dismissed
}

#[derive(Clone, Copy)]
pub enum Tone {
    Error,
    Info,
}

pub fn lerp(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let mix = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t).round() as u8;
    Color32::from_rgba_premultiplied(
        mix(a.r(), b.r()),
        mix(a.g(), b.g()),
        mix(a.b(), b.b()),
        mix(a.a(), b.a()),
    )
}

/// Draw a hairline rule across the available width.
pub fn rule(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(rect, 0, LINE);
}
