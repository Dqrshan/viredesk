use std::time::Instant;

use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, Event, FontId, Frame, Key, Layout, Margin,
    Modifiers, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, TextureHandle, Vec2, pos2, vec2,
};

use crate::protocol::{Access, Input, Invite, PointerButton, Role};
use crate::session::{Command, Session, Status};

const INK: Color32 = Color32::from_rgb(28, 37, 57);
const MUTED: Color32 = Color32::from_rgb(91, 102, 126);
const NIGHT: Color32 = Color32::from_rgb(246, 248, 252);
const PANEL: Color32 = Color32::from_rgb(255, 255, 255);
const LINE: Color32 = Color32::from_rgb(218, 224, 235);
const VIOLET: Color32 = Color32::from_rgb(92, 74, 202);
const MINT: Color32 = Color32::from_rgb(0, 121, 105);
const CORAL: Color32 = Color32::from_rgb(176, 55, 75);

pub struct App {
    relay: String,
    show_relay: bool,
    invite_text: String,
    host_invite: String,
    copied: bool,
    role: Option<Role>,
    status: Status,
    session: Option<Session>,
    notice: Option<String>,
    texture: Option<TextureHandle>,
    active_since: Option<Instant>,
    remote_input: RemoteInput,
    update_check: std::sync::mpsc::Receiver<semver::Version>,
    update_available: Option<semver::Version>,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let mut visuals = egui::Visuals::light();
        visuals.override_text_color = Some(INK);
        visuals.panel_fill = NIGHT;
        visuals.extreme_bg_color = NIGHT;
        visuals.selection.bg_fill = Color32::from_rgb(91, 70, 173);
        visuals.widgets.inactive.bg_fill = PANEL;
        visuals.widgets.inactive.weak_bg_fill = PANEL;
        visuals.widgets.hovered.bg_fill = Color32::from_rgb(235, 237, 248);
        visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(235, 237, 248);
        visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, VIOLET);
        cc.egui_ctx.set_visuals(visuals);
        cc.egui_ctx.style_mut(|style| {
            style.spacing.item_spacing = vec2(10.0, 9.0);
            style.spacing.button_padding = vec2(15.0, 9.0);
            style.interaction.selectable_labels = false;
        });
        Self {
            relay: std::env::var("VIREDESK_RELAY")
                .unwrap_or_else(|_| "wss://viredesk.onvoroa.com".into()),
            show_relay: false,
            invite_text: String::new(),
            host_invite: String::new(),
            copied: false,
            role: None,
            status: Status::Connecting,
            session: None,
            notice: None,
            texture: None,
            active_since: None,
            remote_input: RemoteInput::default(),
            update_check: crate::update::check(cc.egui_ctx.clone()),
            update_available: None,
        }
    }

    fn start(&mut self, ctx: &egui::Context, role: Role) {
        let result = (|| {
            let invite = match role {
                Role::Host => Invite::generate()?,
                Role::Viewer => Invite::parse(&self.invite_text)?,
            };
            let url = invite.endpoint(&self.relay, role)?;
            let code = invite.encode();
            Ok::<_, anyhow::Error>((Session::start(ctx.clone(), url, role, invite)?, code))
        })();
        match result {
            Ok((session, code)) => {
                self.role = Some(role);
                self.status = Status::Connecting;
                self.session = Some(session);
                self.notice = None;
                self.copied = false;
                if role == Role::Host {
                    self.host_invite = code;
                } else {
                    self.invite_text.clear();
                }
            }
            Err(error) => self.notice = Some(format!("{error:#}")),
        }
    }

    fn end(&mut self, notice: &str) {
        self.session = None;
        self.role = None;
        self.texture = None;
        self.active_since = None;
        self.remote_input = RemoteInput::default();
        self.host_invite.clear();
        self.notice = Some(notice.to_string());
    }

    fn update_session(&mut self, ctx: &egui::Context) {
        let Some(session) = &self.session else { return };
        for status in session.events.try_iter() {
            match status {
                Status::Ended(reason) => {
                    self.end(&reason);
                    return;
                }
                Status::Active(_) => self.active_since = Some(Instant::now()),
                _ => {}
            }
            self.status = status;
        }
        if let Some(frame) = session.frame.lock().unwrap().take() {
            if let Some(texture) = &mut self.texture {
                texture.set(frame, egui::TextureOptions::LINEAR);
            } else {
                self.texture =
                    Some(ctx.load_texture("remote desktop", frame, egui::TextureOptions::LINEAR));
            }
        }
    }

    fn header(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let (mark, _) = ui.allocate_exact_size(vec2(32.0, 32.0), Sense::hover());
            ui.painter().rect_filled(mark, 9, VIOLET);
            draw_link(ui.painter(), mark.center(), NIGHT, 1.0);
            ui.label(RichText::new("VireDesk").size(21.0).strong());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if self.session.is_some() {
                    let label = if matches!(self.status, Status::Active(_)) {
                        "End session"
                    } else {
                        "Cancel"
                    };
                    if action(ui, label, CORAL, false).clicked() {
                        self.end("Session ended.");
                    }
                } else if action(
                    ui,
                    if self.show_relay {
                        "Done"
                    } else {
                        "Relay settings"
                    },
                    MUTED,
                    false,
                )
                .clicked()
                {
                    self.show_relay = !self.show_relay;
                }
            });
        });
    }

    fn home(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        title(
            ui,
            "Remote desktop",
            "Share your screen or connect to someone who invited you.",
        );
        ui.add_space(26.0);
        if ui.available_width() < 820.0 {
            self.share_card(ui, &ctx);
            ui.add_space(12.0);
            self.connect_card(ui, &ctx);
        } else {
            ui.columns(2, |cols| {
                self.share_card(&mut cols[0], &ctx);
                self.connect_card(&mut cols[1], &ctx);
            });
        }
        ui.add_space(24.0);
        link_map(ui, false);
        let mut settings = egui::collapsing_header::CollapsingState::load_with_default_open(
            ui.ctx(),
            ui.id().with("relay-settings"),
            false,
        );
        settings.set_open(self.show_relay);
        settings.show_body_unindented(ui, |ui| {
            ui.add_space(12.0);
            card(ui, |ui| {
                section(ui, "Relay address", "Both devices must use the same relay.");
                ui.add_sized(
                    [ui.available_width(), 34.0],
                    egui::TextEdit::singleline(&mut self.relay)
                        .font(egui::TextStyle::Monospace)
                        .hint_text("wss://relay.example.org")
                        .char_limit(512),
                );
            });
        });
    }

    fn share_card(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        card(ui, |ui| {
            section(
                ui,
                "Share this screen",
                "Send a one-time invite to someone you trust.",
            );
            ui.add_space(43.0);
            if action(ui, "Create invite", VIOLET, true).clicked() {
                self.start(ctx, Role::Host);
            }
        });
    }

    fn connect_card(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        card(ui, |ui| {
            section(
                ui,
                "Connect to a screen",
                "Enter the eight-digit invite from the person sharing.",
            );
            let mut connect = false;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 3.0;
                let width = ((ui.available_width() - 116.0) / 8.0).clamp(20.0, 36.0);
                let mut digits: Vec<char> = self.invite_text.chars().collect();
                let mut focus_after = None;
                for index in 0..8 {
                    if index == 4 {
                        ui.label("-");
                    }
                    let mut digit = digits.get(index).map(char::to_string).unwrap_or_default();
                    let id = ui.make_persistent_id(("invite-digit", index));
                    let response = ui.add_sized(
                        [width, 36.0],
                        egui::TextEdit::singleline(&mut digit)
                            .id(id)
                            .font(egui::TextStyle::Monospace)
                            .char_limit(32),
                    );
                    if response.changed() {
                        let entered: Vec<char> =
                            digit.chars().filter(char::is_ascii_digit).collect();
                        if digits.len() > index {
                            digits.remove(index);
                        }
                        for (offset, c) in entered.iter().take(8 - index).enumerate() {
                            digits.insert((index + offset).min(digits.len()), *c);
                        }
                        digits.truncate(8);
                        self.invite_text = digits.iter().collect();
                        if !entered.is_empty() && index + entered.len() < 8 {
                            focus_after = Some(index + entered.len());
                        }
                    }
                    connect |=
                        response.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
                }
                if let Some(index) = focus_after {
                    ui.memory_mut(|m| {
                        m.request_focus(ui.make_persistent_id(("invite-digit", index)))
                    });
                }
                connect |= action(ui, "Connect", MINT, false).clicked();
            });
            if connect {
                self.start(ctx, Role::Viewer);
            }
        });
    }

    fn session_view(&mut self, ui: &mut egui::Ui, role: Role) {
        match (&self.status, role) {
            (Status::Active(access), Role::Viewer) => self.viewer(ui, *access),
            (Status::Active(access), Role::Host) => {
                let since = self
                    .active_since
                    .map_or(0, |start| start.elapsed().as_secs());
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_secs(1));
                title(
                    ui,
                    "Your screen is live",
                    match access {
                        Access::View => "Your guest can see your screen.",
                        Access::Control => {
                            "Your guest can see your screen and use your keyboard and mouse."
                        }
                    },
                );
                ui.add_space(18.0);
                link_map(ui, true);
                ui.add_space(12.0);
                card(ui, |ui| {
                    ui.horizontal(|ui| {
                        status_dot(ui, MINT, "Sharing");
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.monospace(format!("{:02}:{:02}", since / 60, since % 60));
                        });
                    });
                });
            }
            (Status::Waiting, Role::Host) => {
                title(
                    ui,
                    "Invite a guest",
                    "The invite expires in five minutes. You’ll approve access when your guest connects.",
                );
                ui.add_space(16.0);
                link_map(ui, false);
                ui.add_space(14.0);
                card(ui, |ui| {
                    status_dot(ui, VIOLET, "Waiting for your guest");
                    ui.add_space(5.0);
                    let mut display = self.host_invite.as_str();
                    ui.add_sized(
                        [ui.available_width(), 40.0],
                        egui::TextEdit::singleline(&mut display).font(egui::TextStyle::Monospace),
                    );
                    if action(
                        ui,
                        if self.copied { "Copied" } else { "Copy invite" },
                        VIOLET,
                        true,
                    )
                    .clicked()
                    {
                        ui.ctx().copy_text(self.host_invite.clone());
                        self.copied = true;
                    }
                });
            }
            (Status::VerifyPeer(fingerprint) | Status::WaitingVerification(fingerprint), _) => {
                let waiting = matches!(self.status, Status::WaitingVerification(_));
                let grouped = fingerprint
                    .as_bytes()
                    .chunks(4)
                    .map(|part| std::str::from_utf8(part).unwrap())
                    .collect::<Vec<_>>()
                    .join(" ");
                title(
                    ui,
                    if waiting {
                        "Waiting for verification"
                    } else {
                        "Verify your connection"
                    },
                    if waiting {
                        "The other person must confirm the matching fingerprint."
                    } else {
                        "Compare every character with the other person over a trusted channel before continuing."
                    },
                );
                ui.add_space(18.0);
                card(ui, |ui| {
                    ui.label(RichText::new("SESSION FINGERPRINT").strong().color(MUTED));
                    ui.add_space(8.0);
                    ui.label(RichText::new(grouped).monospace().size(16.0));
                    ui.add_space(14.0);
                    if !waiting {
                        ui.horizontal_wrapped(|ui| {
                            if action(ui, "They match", VIOLET, true).clicked() {
                                self.command(Command::Verify);
                            }
                            if action(ui, "Cancel", CORAL, false).clicked() {
                                self.command(Command::Decline);
                            }
                        });
                    }
                });
            }
            (Status::Approval, Role::Host) => {
                title(
                    ui,
                    "Allow this guest?",
                    "Someone with your invite connected. Confirm it’s the person you invited before sharing.",
                );
                ui.add_space(16.0);
                link_map(ui, true);
                ui.add_space(14.0);
                card(ui, |ui| {
                    section(
                        ui,
                        "Choose access",
                        "View only shares your screen. Control also shares your keyboard and mouse.",
                    );
                    ui.add_space(6.0);
                    ui.horizontal_wrapped(|ui| {
                        if action(ui, "Allow view only", VIOLET, true).clicked() {
                            self.command(Command::Approve(Access::View));
                        }
                        if action(ui, "Allow control", MINT, false).clicked() {
                            self.command(Command::Approve(Access::Control));
                        }
                        if action(ui, "Decline", CORAL, false).clicked() {
                            self.command(Command::Decline);
                        }
                    });
                });
            }
            (status, _) => {
                let (heading, detail) = match status {
                    Status::Approval => (
                        "Waiting for approval",
                        "The host decides whether to share their screen and allow control.",
                    ),
                    Status::DesktopPermission => (
                        "Approve desktop sharing",
                        "Choose a monitor and grant access in your desktop’s permission dialog.",
                    ),
                    Status::Authenticating => {
                        ("Checking invite", "Authenticating the other device.")
                    }
                    _ => (
                        "Connecting to the relay",
                        "Opening a connection to the relay you configured.",
                    ),
                };
                title(ui, heading, detail);
                ui.add_space(16.0);
                link_map(ui, matches!(status, Status::Approval));
            }
        }
    }

    fn command(&mut self, command: Command) {
        if self
            .session
            .as_ref()
            .is_some_and(|session| !session.send(command))
        {
            self.end("The connection stalled. Start a new session to reconnect.");
        }
    }

    fn viewer(&mut self, ui: &mut egui::Ui, access: Access) {
        ui.horizontal(|ui| {
            status_dot(ui, MINT, "Remote screen");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let text = match (access, self.remote_input.active) {
                    (Access::View, _) => "VIEW ONLY",
                    (Access::Control, true) => "CONTROLLING  ·  F12 TO RELEASE",
                    (Access::Control, false) => "CLICK SCREEN TO CONTROL",
                };
                ui.label(RichText::new(text).monospace().size(12.0).color(MUTED));
            });
        });
        let (area, _) = ui.allocate_exact_size(ui.available_size(), Sense::hover());
        let p = ui.painter();
        p.rect_filled(area, 12, Color32::from_rgb(233, 237, 244));
        let Some(texture) = &self.texture else {
            p.text(
                area.center(),
                Align2::CENTER_CENTER,
                "Waiting for the first frame…",
                FontId::proportional(16.0),
                MUTED,
            );
            return;
        };
        let size = texture.size_vec2();
        let fit = (area.width() / size.x).min(area.height() / size.y);
        let image = Rect::from_center_size(area.center(), size * fit);
        p.image(
            texture.id(),
            image,
            Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)),
            Color32::WHITE,
        );
        p.rect_stroke(area, 12, Stroke::new(1.0_f32, LINE), StrokeKind::Inside);
        if access == Access::Control {
            let input = self.remote_input.collect(ui, image);
            for event in input {
                self.command(Command::Input(event));
            }
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        if let Ok(version) = self.update_check.try_recv() {
            self.update_available = Some(version);
        }
        self.update_session(ctx);
        if let Some(message) = self.notice.clone() {
            if message != "Session ended." {
                let modal = egui::Modal::new(egui::Id::new("session-notice")).show(ctx, |ui| {
                    ui.set_max_width(420.0);
                    ui.set_min_width(320.0);
                    ui.heading("Connection issue");
                    ui.add_space(8.0);
                    ui.label(&message);
                    ui.add_space(8.0);

                    ui.add_space(16.0);
                    ui.button("Close").clicked()
                });
                if modal.inner || modal.should_close() {
                    self.notice = None;
                }
            } else {
                self.notice = None;
            }
        }
        egui::TopBottomPanel::top("header")
            .frame(
                Frame::new()
                    .fill(NIGHT)
                    .inner_margin(Margin::symmetric(30, 14)),
            )
            .show(ctx, |ui| self.header(ui));
        egui::CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(NIGHT)
                    .inner_margin(Margin::symmetric(32, 14)),
            )
            .show(ctx, |ui| {
                if let Some(version) = &self.update_available {
                    Frame::new()
                        .fill(Color32::from_rgb(232, 241, 250))
                        .corner_radius(10)
                        .inner_margin(Margin::symmetric(16, 10))
                        .show(ui, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(
                                    RichText::new("A newer update is available")
                                        .strong()
                                        .color(INK),
                                );
                                ui.label(RichText::new(format!("Version {version}")).color(MUTED));
                                ui.hyperlink_to("View release", crate::update::releases_url());
                            });
                        });
                    ui.add_space(12.0);
                }
                if self.role == Some(Role::Viewer) && matches!(self.status, Status::Active(_)) {
                    self.session_view(ui, Role::Viewer);
                } else {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        ui.set_max_width(ui.available_width().min(1120.0));
                        if let Some(role) = self.role {
                            self.session_view(ui, role);
                        } else {
                            self.home(ui);
                        }
                    });
                }
            });
    }
}

fn title(ui: &mut egui::Ui, heading: &str, detail: &str) {
    ui.label(RichText::new(heading).size(36.0).strong());
    ui.label(RichText::new(detail).color(MUTED).size(16.0));
}

fn section(ui: &mut egui::Ui, heading: &str, detail: &str) {
    ui.label(RichText::new(heading).size(22.0).strong());
    ui.label(RichText::new(detail).color(MUTED).size(14.0));
}

fn card(ui: &mut egui::Ui, contents: impl FnOnce(&mut egui::Ui)) {
    Frame::new()
        .fill(PANEL)
        .stroke(Stroke::new(1.0_f32, LINE))
        .corner_radius(14)
        .inner_margin(Margin::same(18))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            contents(ui);
        });
}

fn action(ui: &mut egui::Ui, label: &str, tint: Color32, solid: bool) -> egui::Response {
    let text = RichText::new(label)
        .strong()
        .size(14.0)
        .color(if solid { NIGHT } else { tint });
    ui.add(
        egui::Button::new(text)
            .fill(if solid { tint } else { PANEL })
            .stroke(Stroke::new(1.0_f32, if solid { tint } else { LINE }))
            .corner_radius(8)
            .min_size(vec2(0.0, 36.0)),
    )
}

fn status_dot(ui: &mut egui::Ui, color: Color32, detail: &str) {
    ui.horizontal(|ui| {
        let (dot, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
        ui.painter().circle_filled(dot.center(), 4.0, color);
        ui.label(RichText::new(detail).strong().size(14.0).color(color));
    });
}

fn link_map(ui: &mut egui::Ui, paired: bool) {
    let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), 198.0), Sense::hover());
    let p = ui.painter().with_clip_rect(area.shrink(7.0));
    ui.painter().rect(
        area,
        CornerRadius::same(15),
        PANEL,
        Stroke::new(1.0_f32, LINE),
        StrokeKind::Inside,
    );
    let center = area.center() - vec2(0.0, 9.0);
    let span = area.width() * 0.30;
    let left = center - vec2(span, 0.0);
    let right = center + vec2(span, 0.0);
    let tint = if paired { MINT } else { VIOLET };
    for (radius, color) in [(39.0, LINE), (51.0, LINE)] {
        p.circle_stroke(center, radius, Stroke::new(1.0_f32, color));
    }
    for sign in [-1.0, 1.0] {
        let edge = center + vec2(span * sign, 0.0);
        p.line_segment([center, edge], Stroke::new(1.0_f32, tint));
        for fraction in [0.32, 0.47, 0.65, 0.80] {
            p.circle_filled(center.lerp(edge, fraction), 2.6, tint);
        }
    }
    p.circle_filled(center, 28.0, NIGHT);
    p.circle_stroke(center, 28.0, Stroke::new(1.3_f32, tint));
    draw_link(&p, center, tint, 1.13);
    monitor(&p, left, tint, "THIS DEVICE");
    monitor(&p, right, tint, "OTHER DEVICE");
    p.text(
        center + vec2(0.0, 46.0),
        Align2::CENTER_TOP,
        "RELAY",
        FontId::monospace(12.0),
        MUTED,
    );
}

fn monitor(p: &egui::Painter, at: Pos2, tint: Color32, label: &str) {
    let body = Rect::from_center_size(at, vec2(74.0, 49.0));
    p.rect(
        body,
        6,
        NIGHT,
        Stroke::new(1.25_f32, tint),
        StrokeKind::Inside,
    );
    let screen = body.shrink(6.0);
    p.rect_filled(screen, 3, Color32::from_rgb(232, 235, 247));
    p.line_segment(
        [body.center_bottom(), body.center_bottom() + vec2(0.0, 9.0)],
        Stroke::new(1.5_f32, tint),
    );
    p.line_segment(
        [at + vec2(-13.0, 34.0), at + vec2(13.0, 34.0)],
        Stroke::new(1.5_f32, tint),
    );
    p.circle_filled(screen.left_top() + vec2(7.0, 7.0), 2.0, tint);
    p.text(
        at + vec2(0.0, 46.0),
        Align2::CENTER_TOP,
        label,
        FontId::monospace(12.0),
        MUTED,
    );
}

fn draw_link(p: &egui::Painter, at: Pos2, tint: Color32, scale: f32) {
    let stroke = Stroke::new(1.8_f32, tint);
    for sign in [-1.0, 1.0] {
        let half = at + vec2(6.0, 0.0) * sign * scale;
        p.circle_stroke(half, 4.2 * scale, stroke);
    }
    p.line_segment(
        [at - vec2(4.0, 0.0) * scale, at + vec2(4.0, 0.0) * scale],
        stroke,
    );
}

#[derive(Default)]
struct RemoteInput {
    active: bool,
    buttons: Vec<PointerButton>,
    held_keys: Vec<(Key, enigo::Key)>,
    modifiers: Modifiers,
}

impl RemoteInput {
    fn collect(&mut self, ui: &egui::Ui, image: Rect) -> Vec<Input> {
        let (events, focused, modifiers, hover) = ui.input(|state| {
            (
                state.raw.events.clone(),
                state.focused,
                state.modifiers,
                state.pointer.hover_pos(),
            )
        });
        let mut send = Vec::new();
        if !focused {
            self.release(&mut send);
            return send;
        }
        let mut moved = None;
        for event in events {
            match event {
                Event::Key {
                    key: Key::F12,
                    pressed: true,
                    ..
                }
                | Event::WindowFocused(false) => {
                    self.release(&mut send);
                    moved = None;
                }
                Event::PointerButton {
                    pos,
                    button,
                    pressed,
                    modifiers,
                } => {
                    let inside = image.contains(pos);
                    if pressed && inside {
                        self.active = true;
                    }
                    if pressed && !inside {
                        self.release(&mut send);
                        moved = None;
                    }
                    if self.active
                        && let Some(button) = pointer_button(button)
                    {
                        if pressed {
                            self.buttons.push(button);
                        } else if !self.buttons.contains(&button) {
                            continue;
                        } else {
                            self.buttons.retain(|held| *held != button);
                        }
                        self.sync_modifiers(modifiers, &mut send);
                        send.push(pointer_position(image, pos));
                        send.push(Input::Button {
                            button,
                            down: pressed,
                        });
                        moved = None;
                    }
                }
                Event::Copy | Event::Cut | Event::Paste(_) if self.active => {
                    // egui converts clipboard shortcuts to separate events. Forward the
                    // shortcut while ignoring the viewer's clipboard payload.
                    let code = match event {
                        Event::Copy => 'c',
                        Event::Cut => 'x',
                        _ => 'v',
                    };
                    self.sync_modifiers(modifiers, &mut send);
                    for down in [true, false] {
                        send.push(Input::Key {
                            code: enigo::Key::Unicode(code),
                            down,
                        });
                    }
                }
                Event::PointerMoved(pos)
                    if self.active && (image.contains(pos) || !self.buttons.is_empty()) =>
                {
                    moved = Some(pointer_position(image, pos));
                }
                Event::MouseWheel {
                    delta,
                    unit,
                    modifiers,
                } if self.active && hover.is_some_and(|p| image.contains(p)) => {
                    self.sync_modifiers(modifiers, &mut send);
                    if let Some(pos) = moved.take() {
                        send.push(pos);
                    }
                    let unit_scale = if unit == egui::MouseWheelUnit::Point {
                        45.0
                    } else {
                        1.0
                    };
                    let steps = |delta: f32| -> i8 {
                        if delta == 0.0 {
                            0
                        } else {
                            (delta.abs() / unit_scale).ceil().clamp(1.0, 5.0) as i8
                                * if delta > 0.0 { -1 } else { 1 }
                        }
                    };
                    send.push(Input::Wheel {
                        x: steps(delta.x),
                        y: steps(delta.y),
                    });
                }
                Event::Key {
                    key,
                    physical_key,
                    pressed,
                    repeat: false,
                    modifiers,
                } if self.active => {
                    let identity = physical_key.unwrap_or(key);
                    self.sync_modifiers(modifiers, &mut send);
                    let position = self
                        .held_keys
                        .iter()
                        .position(|(held, _)| *held == identity);
                    if pressed && position.is_none() {
                        if let Some(code) = keycode(key, physical_key) {
                            self.held_keys.push((identity, code));
                            send.push(Input::Key { code, down: true });
                        }
                    } else if !pressed && let Some(position) = position {
                        let (_, code) = self.held_keys.remove(position);
                        send.push(Input::Key { code, down: false });
                    }
                }
                _ => {}
            }
        }
        if self.active {
            self.sync_modifiers(modifiers, &mut send);
            if let Some(pos) = moved {
                send.push(pos);
            }
        }
        send
    }

    fn release(&mut self, send: &mut Vec<Input>) {
        if self.active {
            send.push(Input::ReleaseAll);
            *self = Self::default();
        }
    }

    fn sync_modifiers(&mut self, current: Modifiers, send: &mut Vec<Input>) {
        for (old, down, code) in [
            (self.modifiers.ctrl, current.ctrl, enigo::Key::Control),
            (self.modifiers.shift, current.shift, enigo::Key::Shift),
            (self.modifiers.alt, current.alt, enigo::Key::Alt),
        ] {
            if old != down {
                send.push(Input::Key { code, down });
            }
        }
        self.modifiers = current;
    }
}

fn pointer_button(button: egui::PointerButton) -> Option<PointerButton> {
    match button {
        egui::PointerButton::Primary => Some(PointerButton::Left),
        egui::PointerButton::Secondary => Some(PointerButton::Right),
        egui::PointerButton::Middle => Some(PointerButton::Middle),
        _ => None,
    }
}

fn pointer_position(image: Rect, pos: Pos2) -> Input {
    let axis =
        |offset: f32, size: f32| ((offset / size).clamp(0.0, 1.0) * f32::from(u16::MAX)) as u16;
    Input::Move {
        x: axis(pos.x - image.left(), image.width()),
        y: axis(pos.y - image.top(), image.height()),
    }
}

fn keycode(key: Key, physical: Option<Key>) -> Option<enigo::Key> {
    use enigo::Key as Native;
    let special = match key {
        Key::ArrowDown => Native::DownArrow,
        Key::ArrowLeft => Native::LeftArrow,
        Key::ArrowRight => Native::RightArrow,
        Key::ArrowUp => Native::UpArrow,
        Key::Escape => Native::Escape,
        Key::Tab => Native::Tab,
        Key::Backspace => Native::Backspace,
        Key::Enter => Native::Return,
        Key::Space => Native::Space,
        Key::Insert => Native::Insert,
        Key::Delete => Native::Delete,
        Key::Home => Native::Home,
        Key::End => Native::End,
        Key::PageUp => Native::PageUp,
        Key::PageDown => Native::PageDown,
        Key::F1 => Native::F1,
        Key::F2 => Native::F2,
        Key::F3 => Native::F3,
        Key::F4 => Native::F4,
        Key::F5 => Native::F5,
        Key::F6 => Native::F6,
        Key::F7 => Native::F7,
        Key::F8 => Native::F8,
        Key::F9 => Native::F9,
        Key::F10 => Native::F10,
        Key::F11 => Native::F11,
        _ => {
            // Use the unshifted symbol for punctuation. The Shift transition is sent separately.
            let name = match key {
                Key::Copy => "C",
                Key::Cut => "X",
                Key::Paste => "V",
                Key::Colon
                | Key::Pipe
                | Key::Questionmark
                | Key::Exclamationmark
                | Key::OpenCurlyBracket
                | Key::CloseCurlyBracket
                | Key::Plus => physical?.symbol_or_name(),
                _ => key.symbol_or_name(),
            };
            let mut chars = name.chars();
            let first = chars.next()?;
            return (chars.next().is_none() && first.is_ascii())
                .then_some(Native::Unicode(first.to_ascii_lowercase()));
        }
    };
    Some(special)
}
