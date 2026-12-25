//! Visual tokens, fonts and the small widget kit every screen is built from.
//!
//! The look borrows from a two-way radio's faceplate: layered casing, raised
//! panels, an inset display window for codes and fingerprints, and indicator
//! lamps for live state. Orange is reserved for the primary action and "live".

use std::sync::Arc;

use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Frame,
    Margin, Rect, Response, Sense, Shadow, Stroke, StrokeKind, Ui, Vec2, WidgetInfo, WidgetType,
    vec2,
};

use super::icons::{self, Icon};

pub struct Palette {
    pub casing: Color32,
    pub face: Color32,
    pub inset: Color32,
    pub line: Color32,
    pub line_strong: Color32,
    pub ink: Color32,
    pub text_2: Color32,
    pub text_3: Color32,
    pub signal: Color32,
    pub signal_hover: Color32,
    pub signal_soft: Color32,
    pub lamp: Color32,
    pub go: Color32,
    pub stop: Color32,
    pub stop_soft: Color32,
    pub lcd: Color32,
    pub lcd_edge: Color32,
    pub lcd_ink: Color32,
    pub lcd_dim: Color32,
    pub selection: Color32,
    pub ink_hover: Color32,
    pub stop_hover: Color32,
    pub danger_edge: Color32,
    pub viewer: Color32,
    pub hover: Color32,
}

const LIGHT: Palette = Palette {
    casing: Color32::from_rgb(237, 239, 242),
    face: Color32::WHITE,
    inset: Color32::from_rgb(245, 246, 248),
    line: Color32::from_rgb(220, 224, 229),
    line_strong: Color32::from_rgb(195, 201, 209),
    ink: Color32::from_rgb(21, 24, 29),
    text_2: Color32::from_rgb(79, 88, 101),
    text_3: Color32::from_rgb(104, 112, 124),
    signal: Color32::from_rgb(201, 69, 15),
    signal_hover: Color32::from_rgb(178, 59, 11),
    signal_soft: Color32::from_rgb(253, 238, 230),
    lamp: Color32::from_rgb(242, 95, 28),
    go: Color32::from_rgb(21, 115, 71),
    stop: Color32::from_rgb(180, 35, 48),
    stop_soft: Color32::from_rgb(251, 231, 233),
    lcd: Color32::from_rgb(228, 234, 224),
    lcd_edge: Color32::from_rgb(196, 206, 190),
    lcd_ink: Color32::from_rgb(26, 34, 22),
    lcd_dim: Color32::from_rgb(124, 138, 118),
    selection: Color32::from_rgb(250, 214, 196),
    ink_hover: Color32::from_rgb(45, 50, 58),
    stop_hover: Color32::from_rgb(154, 28, 40),
    danger_edge: Color32::from_rgb(226, 170, 176),
    viewer: Color32::from_rgb(222, 225, 230),
    hover: Color32::from_black_alpha(14),
};

const DARK: Palette = Palette {
    casing: Color32::from_rgb(17, 21, 27),
    face: Color32::from_rgb(28, 34, 43),
    inset: Color32::from_rgb(41, 51, 64),
    line: Color32::from_rgb(51, 62, 75),
    line_strong: Color32::from_rgb(87, 103, 120),
    ink: Color32::from_rgb(242, 245, 250),
    text_2: Color32::from_rgb(197, 206, 218),
    text_3: Color32::from_rgb(161, 175, 192),
    signal: Color32::from_rgb(255, 139, 84),
    signal_hover: Color32::from_rgb(255, 165, 119),
    signal_soft: Color32::from_rgb(68, 44, 33),
    lamp: Color32::from_rgb(255, 112, 46),
    go: Color32::from_rgb(96, 219, 162),
    stop: Color32::from_rgb(255, 128, 139),
    stop_soft: Color32::from_rgb(69, 36, 46),
    lcd: Color32::from_rgb(16, 31, 28),
    lcd_edge: Color32::from_rgb(64, 89, 81),
    lcd_ink: Color32::from_rgb(214, 246, 223),
    lcd_dim: Color32::from_rgb(153, 187, 169),
    selection: Color32::from_rgb(112, 65, 37),
    ink_hover: Color32::from_rgb(212, 220, 231),
    stop_hover: Color32::from_rgb(255, 161, 170),
    danger_edge: Color32::from_rgb(145, 69, 82),
    viewer: Color32::from_rgb(9, 12, 17),
    hover: Color32::from_rgba_premultiplied(22, 22, 22, 22),
};

pub fn colors(ui: &Ui) -> &'static Palette {
    palette(ui.visuals().dark_mode)
}

pub fn palette(dark: bool) -> &'static Palette {
    if dark { &DARK } else { &LIGHT }
}

pub fn mode(dark: bool) -> egui::Theme {
    if dark {
        egui::Theme::Dark
    } else {
        egui::Theme::Light
    }
}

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

    for dark in [false, true] {
        install_style(ctx, dark);
    }
}

fn install_style(ctx: &egui::Context, dark: bool) {
    let c = palette(dark);
    let mut visuals = if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    visuals.override_text_color = Some(c.ink);
    visuals.panel_fill = c.casing;
    visuals.window_fill = c.face;
    visuals.extreme_bg_color = c.face;
    visuals.faint_bg_color = c.inset;
    visuals.text_edit_bg_color = Some(c.face);
    visuals.hyperlink_color = c.signal;
    visuals.selection.bg_fill = c.selection;
    visuals.selection.stroke = Stroke::new(2.0_f32, c.signal);
    visuals.text_cursor.stroke = Stroke::new(2.0_f32, c.signal);
    visuals.window_corner_radius = CornerRadius::same(12);
    visuals.menu_corner_radius = CornerRadius::same(10);
    visuals.window_stroke = Stroke::new(1.0_f32, c.line);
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
        (&mut visuals.widgets.noninteractive, c.face, c.line),
        (&mut visuals.widgets.inactive, c.face, c.line_strong),
        (&mut visuals.widgets.hovered, c.inset, c.text_3),
        (&mut visuals.widgets.active, c.inset, c.signal),
        (&mut visuals.widgets.open, c.inset, c.line_strong),
    ] {
        state.bg_fill = fill;
        state.weak_bg_fill = fill;
        state.bg_stroke = Stroke::new(1.0_f32, stroke);
        state.corner_radius = CornerRadius::same(8);
        state.expansion = 0.0;
    }
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, c.ink);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, c.ink);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.5_f32, c.ink);
    visuals.widgets.active.fg_stroke = Stroke::new(1.5_f32, c.ink);
    ctx.set_visuals_of(mode(dark), visuals);

    ctx.style_mut_of(mode(dark), |style| {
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

/// A faceplate panel.
pub fn panel(ui: &Ui) -> Frame {
    let c = colors(ui);
    Frame::new()
        .fill(c.face)
        .stroke(Stroke::new(1.0_f32, c.line))
        .corner_radius(14)
        .inner_margin(Margin::same(24))
        .shadow(Shadow {
            offset: [0, 1],
            blur: 3,
            spread: 0,
            color: c.hover,
        })
}

/// The inset display window used for codes, fingerprints and timers.
pub fn display(ui: &Ui) -> Frame {
    let c = colors(ui);
    Frame::new()
        .fill(c.lcd)
        .stroke(Stroke::new(1.0_f32, c.lcd_edge))
        .corner_radius(10)
        .inner_margin(Margin::symmetric(18, 14))
}

pub fn heading(ui: &mut Ui, value: &str) {
    let c = colors(ui);
    ui.label(text(value, 24.0, Weight::Semibold, c.ink));
}

pub fn title(ui: &mut Ui, value: &str) {
    let c = colors(ui);
    ui.label(text(value, 19.0, Weight::Semibold, c.ink));
}

pub fn body(ui: &mut Ui, value: &str) {
    let c = colors(ui);
    ui.add(egui::Label::new(text(value, 15.0, Weight::Regular, c.text_2)).wrap());
}

pub fn caption(ui: &mut Ui, value: &str) {
    let c = colors(ui);
    ui.add(egui::Label::new(text(value, 13.0, Weight::Regular, c.text_3)).wrap());
}

/// A small device label inside a display window.
pub fn display_label(ui: &mut Ui, value: &str) {
    let c = colors(ui);
    ui.label(text(value, 11.0, Weight::MonoBold, c.lcd_dim));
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
        let c = colors(ui);
        let size = if self.height > 40.0 { 16.0 } else { 15.0 };
        let galley =
            ui.painter()
                .layout_no_wrap(self.label.to_owned(), font(size, Weight::Semibold), c.ink);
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
            Kind::Primary => (c.signal, c.signal_hover, Color32::TRANSPARENT, c.face),
            Kind::Dark => (c.ink, c.ink_hover, Color32::TRANSPARENT, c.face),
            Kind::Secondary => (c.face, c.inset, c.line_strong, c.ink),
            Kind::Danger => (c.face, c.stop_soft, c.danger_edge, c.stop),
            Kind::Stop => (c.stop, c.stop_hover, Color32::TRANSPARENT, c.face),
            Kind::Ghost => (Color32::TRANSPARENT, c.hover, Color32::TRANSPARENT, c.ink),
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
                Stroke::new(2.0_f32, c.signal),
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
    let c = colors(ui);
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(34.0), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, tooltip));
    let hover = ui
        .ctx()
        .animate_bool(response.id.with("hover"), response.hovered());
    let base = if active {
        c.inset
    } else {
        Color32::TRANSPARENT
    };
    let fill = lerp(base, c.hover, hover);
    ui.painter().rect_filled(rect, 8, fill);
    if response.has_focus() {
        ui.painter().rect_stroke(
            rect.expand(2.0),
            10,
            Stroke::new(2.0_f32, c.signal),
            StrokeKind::Inside,
        );
    }
    icons::draw(
        ui.painter(),
        Rect::from_center_size(rect.center(), Vec2::splat(18.0)),
        icon,
        c.ink,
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
        ui.label(text(
            label,
            14.0,
            Weight::Semibold,
            color_for_text(ui, color),
        ));
    });
}

/// Lamp colors are tuned for glow; text needs a contrasting variant.
fn color_for_text(ui: &Ui, color: Color32) -> Color32 {
    let c = colors(ui);
    if color == c.lamp { c.signal } else { color }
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
    let c = colors(ui);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 4.0), Sense::hover());
    ui.painter().rect_filled(rect, 2, c.hover);
    let mut fill = rect;
    fill.set_width(rect.width() * fraction.clamp(0.0, 1.0));
    ui.painter().rect_filled(fill, 2, color);
}

/// A toggle switch with a label to its right.
pub fn switch(ui: &mut Ui, on: &mut bool, label: &str, detail: &str) -> Response {
    let c = colors(ui);
    ui.horizontal(|ui| {
        let (rect, mut response) = ui.allocate_exact_size(vec2(40.0, 24.0), Sense::click());
        if response.clicked() {
            *on = !*on;
            response.mark_changed();
        }
        response.widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, true, *on, label));
        let t = ui.ctx().animate_bool(response.id, *on);
        let track = lerp(c.line_strong, c.go, t);
        ui.painter().rect_filled(rect, 12, track);
        let knob = egui::pos2(
            egui::lerp(rect.left() + 12.0..=rect.right() - 12.0, t),
            rect.center().y,
        );
        ui.painter()
            .circle_filled(knob + vec2(0.0, 1.0), 9.0, Color32::from_black_alpha(30));
        ui.painter().circle_filled(knob, 9.0, c.face);
        if response.has_focus() {
            ui.painter().rect_stroke(
                rect.expand(3.0),
                15,
                Stroke::new(2.0_f32, c.signal),
                StrokeKind::Inside,
            );
        }
        ui.add_space(4.0);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.label(text(label, 15.0, Weight::Semibold, c.ink));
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
    let c = colors(ui);
    let (fill, edge, ink) = match tone {
        Tone::Error => (c.stop_soft, c.danger_edge, c.stop),
        Tone::Info => (c.face, c.line, c.ink),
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
    let c = colors(ui);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(rect, 0, c.line);
}
