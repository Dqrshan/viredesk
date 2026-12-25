mod icons;
mod input;
mod theme;

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use eframe::egui::{
    self, Align, Align2, Color32, Frame, Id, Layout, Margin, Pos2, Rect, Sense, Stroke, StrokeKind,
    TextureHandle, UiBuilder, Vec2, pos2, vec2,
};

use crate::hotkeys::Hotkeys;
use crate::protocol::{Access, Input, Invite, Role};
use crate::session::{Command, Session, Status};
use icons::Icon;
use input::RemoteInput;
use theme::{Button, Kind, Tone, Weight, text};

const DEFAULT_RELAY: &str = "wss://viredesk.onvoroa.com";
const INVITE_LIFETIME: Duration = Duration::from_secs(300);
const APPROVAL_LIFETIME: Duration = Duration::from_secs(45);
const CONTENT_WIDTH: f32 = 880.0;
const SESSION_WIDTH: f32 = 640.0;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Home,
    Settings,
}

pub struct App {
    dark_mode: bool,
    relay: String,
    relay_draft: String,
    page: Page,
    code: String,
    host_code: String,
    copied_at: Option<Instant>,
    role: Option<Role>,
    status: Status,
    status_since: Instant,
    session: Option<Session>,
    notice: Option<String>,
    texture: Option<TextureHandle>,
    frames: VecDeque<Instant>,
    active_since: Option<Instant>,
    granted: Option<Access>,
    share_clipboard: bool,
    remote_input: RemoteInput,
    hotkeys: Hotkeys,
    fullscreen: bool,
    /// The connection dropped and the session is rejoining.
    reconnecting: bool,
    toast: Option<(String, Instant)>,
    title: String,
    update_check: std::sync::mpsc::Receiver<semver::Version>,
    update_available: Option<semver::Version>,
    update_dismissed: bool,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let dark_mode = cc
            .storage
            .and_then(|storage| eframe::get_value::<bool>(storage, "dark_mode"))
            .unwrap_or(false);
        theme::install(&cc.egui_ctx);
        cc.egui_ctx.set_theme(theme::mode(dark_mode));
        let saved_relay = cc
            .storage
            .and_then(|storage| eframe::get_value::<String>(storage, "relay"));
        let relay = std::env::var("VIREDESK_RELAY")
            .ok()
            .or(saved_relay)
            .unwrap_or_else(|| DEFAULT_RELAY.into());
        #[allow(unused_mut)]
        let mut app = Self {
            dark_mode,
            relay_draft: relay.clone(),
            relay,
            page: Page::Home,
            code: String::new(),
            host_code: String::new(),
            copied_at: None,
            role: None,
            status: Status::Connecting,
            status_since: Instant::now(),
            session: None,
            notice: None,
            texture: None,
            frames: VecDeque::new(),
            active_since: None,
            granted: None,
            share_clipboard: false,
            remote_input: RemoteInput::default(),
            hotkeys: Hotkeys::new(cc.egui_ctx.clone()),
            fullscreen: false,
            reconnecting: false,
            toast: None,
            title: String::new(),
            update_check: crate::update::check(cc.egui_ctx.clone()),
            update_available: None,
            update_dismissed: false,
        };
        #[cfg(debug_assertions)]
        app.preview(&cc.egui_ctx);
        app
    }

    /// Debug builds can open straight into a state for design review:
    /// `VIREDESK_PREVIEW=verify cargo run`.
    #[cfg(debug_assertions)]
    fn preview(&mut self, ctx: &egui::Context) {
        let Ok(state) = std::env::var("VIREDESK_PREVIEW") else {
            return;
        };
        let fingerprint: String = (0..64)
            .map(|i: usize| char::from(b"0123456789ABCDEF"[(i * i * 5 + i * 11 + 3) % 16]))
            .collect();
        let (role, status) = match state.as_str() {
            "settings" => {
                self.page = Page::Settings;
                return;
            }
            "error" => {
                self.notice = Some("The invite has expired or the host is offline".into());
                return;
            }
            "code" => {
                self.code = "48210".into();
                return;
            }
            "connecting" => (Role::Viewer, Status::Connecting),
            "waiting" => (Role::Host, Status::Waiting),
            "verify" => (Role::Viewer, Status::VerifyPeer(fingerprint)),
            "wait-verify" => (Role::Host, Status::WaitingVerification(fingerprint)),
            "approval" => (Role::Host, Status::Approval),
            "viewer-approval" => (Role::Viewer, Status::Approval),
            "permission" => (Role::Host, Status::DesktopPermission),
            "live" => (Role::Host, Status::Active(Access::Control)),
            "viewer" => (Role::Viewer, Status::Active(Access::Control)),
            "viewer-view" => (Role::Viewer, Status::Active(Access::View)),
            _ => return,
        };
        self.role = Some(role);
        self.host_code = "4821-0937".into();
        if let Status::Active(access) = status {
            self.active_since = Some(Instant::now() - Duration::from_secs(197));
            self.granted = Some(access);
            if role == Role::Viewer {
                let (w, h) = (1600, 900);
                let pixels = (0..w * h)
                    .map(|i| {
                        let (x, y) = (i % w, i / w);
                        if y > h - 48 {
                            Color32::from_rgb(32, 36, 44)
                        } else {
                            Color32::from_rgb(
                                (60 + x * 80 / w) as u8,
                                (110 + y * 60 / h) as u8,
                                (170 + x * 40 / w) as u8,
                            )
                        }
                    })
                    .collect();
                self.texture = Some(ctx.load_texture(
                    "preview",
                    egui::ColorImage::new([w, h], pixels),
                    egui::TextureOptions::LINEAR,
                ));
            }
        }
        self.status = status;
    }

    fn start(&mut self, ctx: &egui::Context, role: Role) {
        let result = (|| {
            let invite = match role {
                Role::Host => Invite::generate()?,
                Role::Viewer => Invite::parse(&self.code)?,
            };
            let url = invite.endpoint(&self.relay, role)?;
            let code = invite.encode();
            Ok::<_, anyhow::Error>((Session::start(ctx.clone(), url, role, invite)?, code))
        })();
        match result {
            Ok((session, code)) => {
                self.role = Some(role);
                self.set_status(Status::Connecting);
                self.session = Some(session);
                self.notice = None;
                self.copied_at = None;
                self.granted = None;
                self.share_clipboard = false;
                self.frames.clear();
                self.host_code = if role == Role::Host {
                    code
                } else {
                    String::new()
                };
                if role == Role::Viewer {
                    self.code.clear();
                }
            }
            Err(error) => self.notice = Some(format!("{error:#}")),
        }
    }

    fn end(&mut self, ctx: &egui::Context, notice: Option<String>) {
        self.session = None;
        self.role = None;
        self.texture = None;
        self.active_since = None;
        self.granted = None;
        self.remote_input = RemoteInput::default();
        self.hotkeys.set_capture(false);
        self.host_code.clear();
        self.frames.clear();
        self.reconnecting = false;
        if self.fullscreen {
            self.fullscreen = false;
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(false));
        }
        match notice {
            Some(message) if message != "Session ended." => self.notice = Some(message),
            _ => self.toast("Session ended"),
        }
    }

    fn set_status(&mut self, status: Status) {
        self.status = status;
        self.status_since = Instant::now();
    }

    fn toast(&mut self, message: &str) {
        self.toast = Some((message.into(), Instant::now()));
    }

    fn update_session(&mut self, ctx: &egui::Context) {
        let Some(session) = &self.session else { return };
        let events: Vec<Status> = session.events.try_iter().collect();
        let frame = session.frame.lock().unwrap().take();
        let clipboard = session.clipboard.lock().unwrap().take();
        for status in events {
            match status {
                Status::Ended(reason) => {
                    self.end(ctx, Some(reason));
                    return;
                }
                Status::Reconnecting => {
                    self.reconnecting = true;
                    let mut release = Vec::new();
                    self.remote_input.release(&mut release);
                }
                Status::Active(access) => {
                    if self.reconnecting {
                        self.reconnecting = false;
                        self.toast("Reconnected");
                    }
                    if let Status::Active(previous) = self.status {
                        // The host changed access during the session.
                        if previous != access && self.role == Some(Role::Viewer) {
                            if access == Access::View {
                                let mut release = Vec::new();
                                self.remote_input.release(&mut release);
                                self.toast("The host paused control. You can still watch.");
                            } else {
                                self.toast("The host gave you control again");
                            }
                        }
                        self.status = Status::Active(access);
                        continue;
                    }
                    self.active_since = Some(Instant::now());
                    self.granted = Some(access);
                    self.set_status(status);
                }
                status => self.set_status(status),
            }
        }
        if let Some(frame) = frame {
            self.frames.push_back(Instant::now());
            if let Some(texture) = &mut self.texture {
                texture.set(frame, egui::TextureOptions::LINEAR);
            } else {
                self.texture =
                    Some(ctx.load_texture("remote desktop", frame, egui::TextureOptions::LINEAR));
            }
        }
        while self
            .frames
            .front()
            .is_some_and(|time| time.elapsed() > Duration::from_secs(1))
        {
            self.frames.pop_front();
        }
        if let Some(text) = clipboard {
            ctx.copy_text(text);
            self.toast("Copied text from the remote computer");
        }
    }

    fn command(&mut self, ctx: &egui::Context, command: Command) {
        if self
            .session
            .as_ref()
            .is_some_and(|session| !session.send(command))
        {
            self.end(
                ctx,
                Some("The connection stalled. Start a new session to reconnect.".into()),
            );
        }
    }

    fn viewing(&self) -> bool {
        self.role == Some(Role::Viewer) && matches!(self.status, Status::Active(_))
    }

    fn update_title(&mut self, ctx: &egui::Context) {
        let title = match (self.role, &self.status) {
            (None, _) => "VireDesk",
            (Some(Role::Host), Status::Active(_)) => "Sharing your screen · VireDesk",
            (Some(Role::Viewer), Status::Active(_)) => "Connected · VireDesk",
            (Some(Role::Host), Status::Approval) => "Allow access? · VireDesk",
            (Some(_), Status::VerifyPeer(_)) => "Verify the connection · VireDesk",
            _ => "Connecting · VireDesk",
        };
        if self.title != title {
            self.title = title.into();
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.into()));
        }
    }

    // ---------------------------------------------------------------- chrome

    fn top_bar(&mut self, ui: &mut egui::Ui) {
        let c = theme::colors(ui);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            let (mark, _) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::hover());
            icons::mark(
                ui.painter(),
                mark,
                ui.visuals().dark_mode.then_some(c.line_strong),
            );
            ui.label(text("VireDesk", 19.0, Weight::Bold, c.ink));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if matches!(self.status, Status::Active(_)) && self.role.is_some() {
                    // The live screen has its own, larger Stop sharing control.
                } else if self.session.is_some() || self.role.is_some() {
                    if Button::new("Cancel", Kind::Secondary)
                        .small()
                        .show(ui)
                        .clicked()
                    {
                        let ctx = ui.ctx().clone();
                        self.end(&ctx, None);
                    }
                } else if self.page == Page::Home {
                    if theme::icon_button(ui, Icon::Settings, "Connection settings", false)
                        .clicked()
                    {
                        self.relay_draft = self.relay.clone();
                        self.page = Page::Settings;
                    }
                    let relay = relay_name(&self.relay);
                    let chip = ui
                        .add(
                            egui::Label::new(text(relay, 13.0, Weight::Medium, c.text_2))
                                .sense(Sense::click()),
                        )
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .on_hover_text("Relay used to connect both devices");
                    if chip.clicked() {
                        self.relay_draft = self.relay.clone();
                        self.page = Page::Settings;
                    }
                    let (dot, _) = ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
                    ui.painter().circle_filled(dot.center(), 3.5, c.go);
                }
            });
        });
    }

    fn update_banner(&mut self, ui: &mut egui::Ui) {
        let c = theme::colors(ui);
        let Some(version) = &self.update_available else {
            return;
        };
        if self.update_dismissed {
            return;
        }
        let message = format!("VireDesk {version} is available.");
        let dismissed = theme::banner(ui, Tone::Info, Icon::Refresh, &message, |ui| {
            ui.hyperlink_to(
                text("Download", 14.0, Weight::Semibold, c.signal),
                crate::update::releases_url(),
            );
        });
        if dismissed {
            self.update_dismissed = true;
        }
        ui.add_space(14.0);
    }

    // ------------------------------------------------------------------ home

    fn home(&mut self, ui: &mut egui::Ui) {
        let c = theme::colors(ui);
        let ctx = ui.ctx().clone();
        let wide = ui.available_width() >= 700.0;
        ui.add_space(if wide { 18.0 } else { 6.0 });
        ui.label(text(
            "Get help or give help",
            if wide { 30.0 } else { 26.0 },
            Weight::Semibold,
            c.ink,
        ));
        theme::body(
            ui,
            "Share your screen with a one-time code, or connect to someone who shared theirs. \
             Nothing is visible until the person sharing says yes.",
        );
        ui.add_space(18.0);

        if let Some(message) = self.notice.clone() {
            if theme::banner(ui, Tone::Error, Icon::Alert, &friendly(&message), |_| {}) {
                self.notice = None;
            }
            ui.add_space(14.0);
        }

        theme::panel(ui)
            .inner_margin(Margin::same(0))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                if wide {
                    let top = ui.cursor().top();
                    ui.columns(2, |columns| {
                        for (index, column) in columns.iter_mut().enumerate() {
                            column.with_layout(Layout::top_down(Align::Min), |ui| {
                                Frame::new().inner_margin(Margin::same(28)).show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    if index == 0 {
                                        self.share_half(ui, &ctx);
                                    } else {
                                        self.connect_half(ui, &ctx);
                                    }
                                });
                            });
                        }
                    });
                    let bottom = ui.min_rect().bottom();
                    let x = ui.min_rect().center().x;
                    ui.painter().line_segment(
                        [pos2(x, top + 24.0), pos2(x, bottom - 24.0)],
                        Stroke::new(1.0_f32, c.line),
                    );
                } else {
                    Frame::new().inner_margin(Margin::same(22)).show(ui, |ui| {
                        self.share_half(ui, &ctx);
                    });
                    theme::rule(ui);
                    Frame::new().inner_margin(Margin::same(22)).show(ui, |ui| {
                        self.connect_half(ui, &ctx);
                    });
                }
            });

        ui.add_space(26.0);
        self.how_it_works(ui, wide);
        ui.add_space(22.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let (r, _) = ui.allocate_exact_size(Vec2::splat(15.0), Sense::hover());
            icons::draw(ui.painter(), r, Icon::Lock, c.text_3);
            theme::caption(
                ui,
                &format!(
                    "End-to-end encrypted. The relay only passes along scrambled data.  ·  Version {}  ·  Open source, MIT",
                    env!("CARGO_PKG_VERSION")
                ),
            );
        });
        ui.add_space(12.0);
    }

    fn share_half(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        theme::title(ui, "Share your screen");
        ui.add_space(2.0);
        theme::body(
            ui,
            "Get a code to read out to the person helping you. You choose whether they can only watch or also use your mouse and keyboard.",
        );
        ui.add_space(20.0);
        if Button::new("Share my screen", Kind::Primary)
            .icon(Icon::Share)
            .large()
            .show(ui)
            .clicked()
        {
            self.start(ctx, Role::Host);
        }
        ui.add_space(10.0);
        theme::caption(ui, "The code works once and expires after five minutes.");
    }

    fn connect_half(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        theme::title(ui, "Connect to a screen");
        ui.add_space(2.0);
        theme::body(ui, "Enter the 8-digit code from the person you’re helping.");
        ui.add_space(14.0);
        let submitted = self.code_input(ui);
        ui.add_space(12.0);
        let ready = self.code.len() == 8;
        let clicked = Button::new("Connect", Kind::Dark)
            .trailing(Icon::Arrow)
            .large()
            .enabled(ready)
            .show(ui)
            .clicked();
        if ready && (clicked || submitted) {
            self.start(ctx, Role::Viewer);
        }
    }

    /// The code entry: one text field formatted as 1234-5678 inside a display window.
    fn code_input(&mut self, ui: &mut egui::Ui) -> bool {
        let c = theme::colors(ui);
        let id = Id::new("invite-code");
        let mut submitted = false;
        let focused = ui.memory(|m| m.has_focus(id));
        let frame = theme::display(ui).stroke(Stroke::new(
            if focused { 2.0_f32 } else { 1.0 },
            if focused { c.signal } else { c.lcd_edge },
        ));
        let response = frame
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                theme::display_label(ui, "INVITE CODE");
                let mut shown = format_code(&self.code);
                let size = if ui.available_width() < 260.0 {
                    26.0
                } else {
                    32.0
                };
                let edit = egui::TextEdit::singleline(&mut shown)
                    .id(id)
                    .font(theme::font(size, Weight::MonoBold))
                    .text_color(c.lcd_ink)
                    .hint_text(text(
                        "0000-0000",
                        size,
                        Weight::MonoBold,
                        c.lcd_dim.gamma_multiply(0.55),
                    ))
                    .frame(false)
                    .margin(Margin::ZERO)
                    .char_limit(24)
                    .desired_width(f32::INFINITY)
                    .show(ui);
                if edit.response.changed() {
                    self.code = shown.chars().filter(char::is_ascii_digit).take(8).collect();
                    let formatted = format_code(&self.code);
                    if formatted != shown {
                        let mut state = edit.state;
                        let end = egui::text::CCursor::new(formatted.chars().count());
                        state
                            .cursor
                            .set_char_range(Some(egui::text::CCursorRange::one(end)));
                        state.store(ui.ctx(), id);
                    }
                }
                submitted = edit.response.lost_focus()
                    && ui.input(|input| input.key_pressed(egui::Key::Enter));
                edit.response
            })
            .response;
        if response.clicked() {
            ui.memory_mut(|m| m.request_focus(id));
        }
        submitted
    }

    fn how_it_works(&self, ui: &mut egui::Ui, wide: bool) {
        let c = theme::colors(ui);
        ui.label(text("How a session works", 15.0, Weight::Semibold, c.ink));
        ui.add_space(4.0);
        let steps = [
            (
                "Share a code",
                "The person who needs help shares their screen and reads out the code.",
            ),
            (
                "Compare the fingerprint",
                "Both screens show the same groups of letters. Check them together.",
            ),
            (
                "Allow access",
                "The person sharing chooses view only or control, and can stop at any time.",
            ),
        ];
        let draw = |ui: &mut egui::Ui, index: usize, (heading, detail): (&str, &str)| {
            ui.horizontal_top(|ui| {
                let (r, _) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::hover());
                ui.painter()
                    .circle_stroke(r.center(), 11.0, Stroke::new(1.5_f32, c.line_strong));
                ui.painter().text(
                    r.center(),
                    Align2::CENTER_CENTER,
                    (index + 1).to_string(),
                    theme::font(13.0, Weight::Semibold),
                    c.text_2,
                );
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.label(text(heading, 14.0, Weight::Semibold, c.ink));
                    theme::caption(ui, detail);
                });
            });
        };
        if wide {
            ui.columns(3, |columns| {
                for (index, step) in steps.into_iter().enumerate() {
                    draw(&mut columns[index], index, step);
                }
            });
        } else {
            for (index, step) in steps.into_iter().enumerate() {
                draw(ui, index, step);
                ui.add_space(4.0);
            }
        }
    }

    // -------------------------------------------------------------- settings

    fn settings(&mut self, ui: &mut egui::Ui) {
        let c = theme::colors(ui);
        ui.add_space(6.0);
        if Button::new("Back", Kind::Ghost)
            .icon(Icon::Back)
            .small()
            .show(ui)
            .clicked()
        {
            self.page = Page::Home;
        }
        ui.add_space(8.0);
        theme::heading(ui, "Connection settings");
        theme::body(
            ui,
            "Both devices must use the same relay. The relay passes encrypted data between them and cannot see your screen.",
        );
        ui.add_space(16.0);
        theme::panel(ui).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(text("Relay address", 15.0, Weight::Semibold, c.ink));
            ui.add_space(2.0);
            let check = crate::protocol::Invite::parse("00000000")
                .and_then(|invite| invite.endpoint(&self.relay_draft, Role::Host));
            let invalid = check.is_err();
            Frame::new()
                .fill(c.face)
                .stroke(Stroke::new(
                    1.0_f32,
                    if invalid { c.stop } else { c.line_strong },
                ))
                .corner_radius(8)
                .inner_margin(Margin::symmetric(12, 9))
                .show(ui, |ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.relay_draft)
                            .font(theme::font(14.0, Weight::Mono))
                            .hint_text("wss://relay.example.org")
                            .frame(false)
                            .margin(Margin::ZERO)
                            .char_limit(512)
                            .desired_width(f32::INFINITY),
                    );
                });
            ui.add_space(2.0);
            match &check {
                Err(error) => {
                    ui.label(text(format!("{error}"), 13.0, Weight::Medium, c.stop));
                }
                Ok(_) if self.relay_draft.trim() == DEFAULT_RELAY => {
                    theme::caption(ui, "Default: Voroa relay in Mumbai, India.");
                }
                Ok(_) => theme::caption(
                    ui,
                    "Self-hosted relay. See docs/building.md to run your own.",
                ),
            }
            ui.add_space(14.0);
            ui.horizontal_wrapped(|ui| {
                let changed = self.relay_draft.trim() != self.relay;
                if Button::new("Save", Kind::Dark)
                    .enabled(changed && !invalid)
                    .show(ui)
                    .clicked()
                {
                    self.relay = self.relay_draft.trim().to_owned();
                    self.relay_draft = self.relay.clone();
                    self.toast("Relay saved");
                    self.page = Page::Home;
                }
                if Button::new("Use default", Kind::Secondary)
                    .enabled(self.relay_draft.trim() != DEFAULT_RELAY)
                    .show(ui)
                    .clicked()
                {
                    self.relay_draft = DEFAULT_RELAY.into();
                }
            });
        });
        ui.add_space(16.0);
        theme::panel(ui).show(ui, |ui| {
            ui.set_width(ui.available_width());
            if theme::switch(
                ui,
                &mut self.dark_mode,
                "Dark mode",
                "Use dark backgrounds throughout VireDesk.",
            )
            .changed()
            {
                ui.ctx().set_theme(theme::mode(self.dark_mode));
            }
        });
        ui.add_space(16.0);
        theme::panel(ui).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(text("About", 15.0, Weight::Semibold, c.ink));
            theme::caption(
                ui,
                &format!(
                    "VireDesk {} · Free and open source under the MIT License.",
                    env!("CARGO_PKG_VERSION")
                ),
            );
            ui.add_space(4.0);
            ui.hyperlink_to(
                text("Releases and source code", 14.0, Weight::Semibold, c.signal),
                crate::update::releases_url(),
            );
        });
    }

    // --------------------------------------------------------------- session

    fn session_view(&mut self, ui: &mut egui::Ui, role: Role) {
        let c = theme::colors(ui);
        let ctx = ui.ctx().clone();
        ui.add_space(8.0);
        self.stepper(ui, role);
        ui.add_space(20.0);
        let status = self.status.clone();
        theme::panel(ui).inner_margin(Margin::same(if ui.available_width() < 520.0 { 20 } else { 28 })).show(ui, |ui| {
            ui.set_width(ui.available_width());
            match (&status, role) {
                (Status::Connecting, Role::Host) => {
                    self.working(ui, "Creating your code", "Connecting to the relay.")
                }
                (Status::Connecting, Role::Viewer) => self.working(
                    ui,
                    "Connecting",
                    "Looking for the screen that matches your code.",
                ),
                (Status::Authenticating, _) => self.working(
                    ui,
                    "Securing the connection",
                    "Setting up end-to-end encryption between both devices.",
                ),
                (Status::Waiting, Role::Host) => self.host_waiting(ui),
                (Status::VerifyPeer(fingerprint), _) => self.verify(&ctx, ui, fingerprint, false),
                (Status::WaitingVerification(fingerprint), _) => {
                    self.verify(&ctx, ui, fingerprint, true)
                }
                (Status::Approval, Role::Host) => self.approval(&ctx, ui),
                (Status::Approval, Role::Viewer) => {
                    theme::heading(ui, "Waiting for permission");
                    theme::body(
                        ui,
                        "The other person is choosing whether you can watch their screen or also control it.",
                    );
                    ui.add_space(18.0);
                    theme::status(ui, c.lamp, "Waiting for their answer", true);
                    ui.add_space(10.0);
                    self.countdown(ui, APPROVAL_LIFETIME, "Request expires in");
                }
                (Status::DesktopPermission, _) => {
                    theme::heading(ui, "Choose a screen to share");
                    theme::body(
                        ui,
                        "Your system is asking which screen to share. Pick one and select Share. On GNOME, also turn on Allow Remote Interaction so your helper can control it.",
                    );
                    ui.add_space(18.0);
                    theme::status(ui, c.lamp, "Waiting for your system’s dialog", true);
                }
                (Status::Active(access), Role::Host) => self.host_live(&ctx, ui, *access),
                _ => self.working(ui, "Connecting", "One moment."),
            }
        });
        ui.add_space(14.0);
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(Vec2::splat(15.0), Sense::hover());
            icons::draw(ui.painter(), r, Icon::Lock, c.text_3);
            theme::caption(ui, "End-to-end encrypted");
        });
    }

    fn stepper(&self, ui: &mut egui::Ui, role: Role) {
        let c = theme::colors(ui);
        let labels = match role {
            Role::Host => ["Code", "Verify", "Allow", "Live"],
            Role::Viewer => ["Connect", "Verify", "Permission", "Live"],
        };
        let current = match self.status {
            Status::Connecting | Status::Waiting => 0,
            Status::Authenticating | Status::VerifyPeer(_) | Status::WaitingVerification(_) => 1,
            Status::Approval | Status::DesktopPermission => 2,
            Status::Active(_) | Status::Reconnecting | Status::Ended(_) => 3,
        };
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 46.0), Sense::hover());
        let painter = ui.painter();
        let step = rect.width() / labels.len() as f32;
        let center = |i: usize| pos2(rect.left() + step * (i as f32 + 0.5), rect.top() + 12.0);
        for i in 0..labels.len() - 1 {
            let color = if i < current { c.go } else { c.line_strong };
            painter.line_segment(
                [center(i) + vec2(16.0, 0.0), center(i + 1) - vec2(16.0, 0.0)],
                Stroke::new(1.5_f32, color),
            );
        }
        for (i, label) in labels.iter().enumerate() {
            let point = center(i);
            let (label_color, weight) = if i == current {
                (c.ink, Weight::Semibold)
            } else if i < current {
                (c.text_2, Weight::Medium)
            } else {
                (c.text_3, Weight::Medium)
            };
            if i < current {
                painter.circle_filled(point, 11.0, c.go);
                icons::draw(
                    painter,
                    Rect::from_center_size(point, Vec2::splat(14.0)),
                    Icon::Check,
                    c.face,
                );
            } else if i == current {
                let fill = if i == labels.len() - 1 {
                    c.signal
                } else {
                    c.ink
                };
                painter.circle_filled(point, 11.0, fill);
                painter.text(
                    point,
                    Align2::CENTER_CENTER,
                    (i + 1).to_string(),
                    theme::font(12.0, Weight::Bold),
                    c.face,
                );
            } else {
                painter.circle_filled(point, 11.0, c.face);
                painter.circle_stroke(point, 10.5, Stroke::new(1.0_f32, c.line_strong));
                painter.text(
                    point,
                    Align2::CENTER_CENTER,
                    (i + 1).to_string(),
                    theme::font(12.0, Weight::Semibold),
                    c.text_3,
                );
            }
            painter.text(
                point + vec2(0.0, 20.0),
                Align2::CENTER_TOP,
                *label,
                theme::font(13.0, weight),
                label_color,
            );
        }
    }

    fn working(&self, ui: &mut egui::Ui, heading: &str, detail: &str) {
        let c = theme::colors(ui);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 14.0;
            theme::spinner(ui, 28.0, c.signal);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                theme::title(ui, heading);
                theme::body(ui, detail);
            });
        });
    }

    fn countdown(&self, ui: &mut egui::Ui, lifetime: Duration, label: &str) {
        let c = theme::colors(ui);
        let left = lifetime.saturating_sub(self.status_since.elapsed());
        theme::meter(ui, left.as_secs_f32() / lifetime.as_secs_f32(), c.text_3);
        let secs = left.as_secs();
        let time = if secs >= 60 {
            format!("{}:{:02}", secs / 60, secs % 60)
        } else {
            format!("{secs} s")
        };
        theme::caption(ui, &format!("{label} {time}"));
        ui.ctx().request_repaint_after(Duration::from_millis(250));
    }

    fn host_waiting(&mut self, ui: &mut egui::Ui) {
        let c = theme::colors(ui);
        theme::heading(ui, "Read this code to your helper");
        theme::body(
            ui,
            "They type it into VireDesk on their computer. Nothing is shared until you allow it.",
        );
        ui.add_space(18.0);
        let narrow = ui.available_width() < 420.0;
        theme::display(ui)
            .inner_margin(Margin::symmetric(20, 16))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                theme::display_label(ui, "INVITE CODE");
                ui.horizontal(|ui| {
                    ui.label(text(
                        &self.host_code,
                        if narrow { 34.0 } else { 46.0 },
                        Weight::MonoBold,
                        c.lcd_ink,
                    ));
                });
            });
        ui.add_space(12.0);
        self.countdown(ui, INVITE_LIFETIME, "Code expires in");
        ui.add_space(16.0);
        ui.horizontal_wrapped(|ui| {
            let copied = self
                .copied_at
                .is_some_and(|at| at.elapsed() < Duration::from_secs(2));
            let button = if copied {
                Button::new("Copied", Kind::Secondary).icon(Icon::Check)
            } else {
                Button::new("Copy code", Kind::Secondary).icon(Icon::Copy)
            };
            if button.show(ui).clicked() {
                ui.ctx().copy_text(self.host_code.clone());
                self.copied_at = Some(Instant::now());
            }
            ui.add_space(8.0);
            theme::status(ui, c.lamp, "Waiting for your helper", true);
        });
    }

    fn verify(&mut self, ctx: &egui::Context, ui: &mut egui::Ui, fingerprint: &str, waiting: bool) {
        let c = theme::colors(ui);
        theme::heading(
            ui,
            if waiting {
                "Waiting for the other person"
            } else {
                "Check you’re connected to the right person"
            },
        );
        theme::body(
            ui,
            if waiting {
                "You confirmed the fingerprint. They need to confirm it on their screen too."
            } else {
                "Read these groups aloud to each other, or compare them over chat. Every group must match on both screens."
            },
        );
        ui.add_space(18.0);
        theme::display(ui)
            .inner_margin(Margin::symmetric(20, 16))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                theme::display_label(ui, "SESSION FINGERPRINT");
                ui.add_space(4.0);
                let groups: Vec<&str> = fingerprint
                    .as_bytes()
                    .chunks(4)
                    .map(|part| std::str::from_utf8(part).unwrap_or(""))
                    .collect();
                let size = if ui.available_width() < 360.0 {
                    15.0
                } else {
                    19.0
                };
                egui::Grid::new("fingerprint")
                    .num_columns(4)
                    .spacing(vec2(if size < 16.0 { 14.0 } else { 26.0 }, 8.0))
                    .show(ui, |ui| {
                        for (i, group) in groups.iter().enumerate() {
                            ui.label(text(*group, size, Weight::MonoBold, c.lcd_ink));
                            if i % 4 == 3 {
                                ui.end_row();
                            }
                        }
                    });
            });
        ui.add_space(18.0);
        if waiting {
            theme::status(ui, c.lamp, "Waiting for them to confirm", true);
            ui.add_space(8.0);
            self.countdown(ui, APPROVAL_LIFETIME, "Time left");
        } else {
            ui.horizontal_wrapped(|ui| {
                if Button::new("They match", Kind::Primary)
                    .icon(Icon::Check)
                    .large()
                    .show(ui)
                    .clicked()
                {
                    self.command(ctx, Command::Verify);
                }
                if Button::new("They don’t match", Kind::Danger)
                    .large()
                    .show(ui)
                    .clicked()
                {
                    self.command(ctx, Command::Decline);
                }
            });
            ui.add_space(8.0);
            theme::caption(
                ui,
                "If anything is different, choose They don’t match. Someone else may be using the code.",
            );
        }
    }

    fn approval(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        theme::heading(ui, "Allow access?");
        theme::body(
            ui,
            "Your helper is connected and verified. Choose what they can do. You can pause control or stop sharing at any time.",
        );
        ui.add_space(18.0);
        let mut choice = None;
        let tiles = [
            (
                Access::View,
                Icon::Eye,
                "View only",
                "They can see your screen. Your mouse and keyboard stay yours.",
            ),
            (
                Access::Control,
                Icon::Pointer,
                "Full control",
                "They can also use your mouse and keyboard and paste text.",
            ),
        ];
        let wide = ui.available_width() >= 480.0;
        let width = if wide {
            (ui.available_width() - 12.0) / 2.0
        } else {
            ui.available_width()
        };
        let layout = if wide {
            Layout::left_to_right(Align::Min)
        } else {
            Layout::top_down(Align::Min)
        };
        ui.with_layout(layout, |ui| {
            ui.spacing_mut().item_spacing = vec2(12.0, 12.0);
            for (access, icon, heading, detail) in tiles {
                if choice_tile(ui, width, icon, heading, detail).clicked() {
                    choice = Some(access);
                }
            }
        });
        if let Some(access) = choice {
            self.command(ctx, Command::Approve(access));
        }
        ui.add_space(14.0);
        ui.horizontal(|ui| {
            if Button::new("Decline", Kind::Danger).show(ui).clicked() {
                self.command(ctx, Command::Decline);
            }
        });
        ui.add_space(12.0);
        self.countdown(ui, APPROVAL_LIFETIME, "This request expires in");
    }

    fn host_live(&mut self, ctx: &egui::Context, ui: &mut egui::Ui, access: Access) {
        let c = theme::colors(ui);
        let since = self
            .active_since
            .map_or(0, |start| start.elapsed().as_secs());
        ctx.request_repaint_after(Duration::from_secs(1));
        Frame::new()
            .fill(c.lcd)
            .stroke(Stroke::new(1.0_f32, c.lcd_edge))
            .corner_radius(6)
            .inner_margin(Margin::symmetric(10, 5))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    theme::lamp(ui, c.lamp, true);
                    ui.label(text(
                        format!("LIVE  {:02}:{:02}", since / 60, since % 60),
                        13.0,
                        Weight::MonoBold,
                        c.lcd_ink,
                    ));
                });
            });
        ui.add_space(10.0);
        if self.reconnecting {
            theme::status(ui, c.lamp, "Connection dropped. Reconnecting…", true);
            ui.add_space(6.0);
        }
        theme::heading(ui, "You’re sharing your screen");
        theme::body(
            ui,
            match access {
                Access::View => {
                    "Your helper can see your screen. They cannot use your mouse or keyboard."
                }
                Access::Control => {
                    "Your helper can see your screen and use your mouse and keyboard."
                }
            },
        );
        if self.granted == Some(Access::Control) {
            ui.add_space(18.0);
            theme::rule(ui);
            ui.add_space(14.0);
            let mut control = access == Access::Control;
            if theme::switch(
                ui,
                &mut control,
                "Allow mouse and keyboard",
                "Turn off to pause control without ending the session.",
            )
            .changed()
            {
                let next = if control {
                    Access::Control
                } else {
                    Access::View
                };
                self.command(ctx, Command::SetAccess(next));
                self.status = Status::Active(next);
            }
            ui.add_space(10.0);
            let mut share = self.share_clipboard;
            if theme::switch(
                ui,
                &mut share,
                "Send what I copy",
                "Text you copy on this computer goes to your helper’s clipboard.",
            )
            .changed()
            {
                self.share_clipboard = share;
                self.command(ctx, Command::ShareClipboard(share));
            }
            ui.add_space(14.0);
            theme::rule(ui);
        }
        ui.add_space(18.0);
        if Button::new("Stop sharing", Kind::Stop)
            .icon(Icon::Stop)
            .large()
            .show(ui)
            .clicked()
        {
            self.end(ctx, None);
        }
        ui.add_space(6.0);
        theme::caption(
            ui,
            "Your helper is disconnected immediately. Closing VireDesk also stops sharing.",
        );
    }

    // ---------------------------------------------------------------- viewer

    fn viewer_toolbar(&mut self, ui: &mut egui::Ui, access: Access) {
        let c = theme::colors(ui);
        let ctx = ui.ctx().clone();
        let narrow = ui.available_width() < 720.0;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            let (mark, _) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::hover());
            icons::mark(
                ui.painter(),
                mark,
                ui.visuals().dark_mode.then_some(c.line_strong),
            );
            if self.reconnecting {
                theme::lamp(ui, c.lamp, true);
                ui.label(text("Reconnecting…", 14.0, Weight::Semibold, c.signal));
            } else {
                theme::lamp(ui, c.go, false);
                ui.label(text("Connected", 14.0, Weight::Semibold, c.go));
            }
            let since = self
                .active_since
                .map_or(0, |start| start.elapsed().as_secs());
            ui.label(text(
                format!("{:02}:{:02}", since / 60, since % 60),
                13.0,
                Weight::Mono,
                c.text_2,
            ));
            if !narrow && let Some(texture) = &self.texture {
                let [w, h] = texture.size();
                ui.label(text(
                    format!("{w}×{h}  ·  {} fps", self.frames.len()),
                    13.0,
                    Weight::Mono,
                    c.text_3,
                ));
            }
            ctx.request_repaint_after(Duration::from_secs(1));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                if Button::new(if narrow { "" } else { "Disconnect" }, Kind::Danger)
                    .icon(Icon::Stop)
                    .small()
                    .show(ui)
                    .on_hover_text("Disconnect")
                    .clicked()
                {
                    self.end(&ctx, None);
                    return;
                }
                ui.add_space(6.0);
                let (icon, tip) = if self.fullscreen {
                    (Icon::Shrink, "Exit full screen")
                } else {
                    (Icon::Expand, "Full screen")
                };
                if theme::icon_button(ui, icon, tip, false).clicked() {
                    self.fullscreen = !self.fullscreen;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.fullscreen));
                }
                if access == Access::Control {
                    let response =
                        theme::icon_button(ui, Icon::Keyboard, "Send a key combination", false);
                    egui::Popup::menu(&response)
                        .align(egui::RectAlign::BOTTOM_END)
                        .gap(6.0)
                        .show(|ui| {
                            ui.set_min_width(210.0);
                            use enigo::Key as K;
                            let chords: [(&str, &[K]); 6] = [
                                ("Windows / Super key", &[K::Meta]),
                                ("Alt + Tab", &[K::Alt, K::Tab]),
                                ("Alt + F4", &[K::Alt, K::F4]),
                                ("Ctrl + Esc", &[K::Control, K::Escape]),
                                ("Ctrl + Shift + Esc", &[K::Control, K::Shift, K::Escape]),
                                ("Windows + L (lock)", &[K::Meta, K::Unicode('l')]),
                            ];
                            for (label, keys) in chords {
                                let item = ui.add(
                                    egui::Button::new(text(label, 14.0, Weight::Medium, c.ink))
                                        .frame(false)
                                        .min_size(vec2(0.0, 30.0)),
                                );
                                if item.clicked() {
                                    for event in chord(keys) {
                                        self.command(&ctx, Command::Input(event));
                                    }
                                    ui.close();
                                }
                            }
                        });
                }
                ui.add_space(8.0);
                let (fill, ink, icon, label) = match (access, self.remote_input.active) {
                    (Access::View, _) => (c.inset, c.text_2, Icon::Eye, "View only"),
                    (Access::Control, true) => (
                        c.signal_soft,
                        c.signal,
                        Icon::Pointer,
                        if narrow {
                            "F12 releases"
                        } else {
                            "Controlling  ·  F12 releases"
                        },
                    ),
                    (Access::Control, false) => (
                        c.inset,
                        c.text_2,
                        Icon::Pointer,
                        if narrow {
                            "Click to control"
                        } else {
                            "Click the screen to take control"
                        },
                    ),
                };
                Frame::new()
                    .fill(fill)
                    .corner_radius(16)
                    .inner_margin(Margin::symmetric(10, 5))
                    .show(ui, |ui| {
                        // The toolbar lays out right to left, so the label goes in first.
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            ui.label(text(label, 13.0, Weight::Semibold, ink));
                            let (r, _) = ui.allocate_exact_size(Vec2::splat(15.0), Sense::hover());
                            icons::draw(ui.painter(), r, icon, ink);
                        });
                    });
            });
        });
    }

    fn viewer(&mut self, ui: &mut egui::Ui, access: Access) {
        let c = theme::colors(ui);
        let ctx = ui.ctx().clone();
        let focused = ui.input(|input| input.focused);
        self.hotkeys
            .set_capture(access == Access::Control && focused && self.remote_input.active);
        let area = ui.available_rect_before_wrap();
        ui.allocate_rect(area, Sense::hover());
        let painter = ui.painter();
        let Some(texture) = &self.texture else {
            let mut child = ui.new_child(
                UiBuilder::new().max_rect(Rect::from_center_size(area.center(), vec2(320.0, 60.0))),
            );
            child.vertical_centered(|ui| {
                theme::spinner(ui, 28.0, c.signal);
                ui.label(text(
                    "Waiting for the first picture…",
                    15.0,
                    Weight::Medium,
                    c.text_2,
                ));
            });
            return;
        };
        let size = texture.size_vec2();
        let fit = (area.width() / size.x).min(area.height() / size.y);
        let image = Rect::from_center_size(area.center(), size * fit);
        // Snap to whole pixels so the remote screen stays crisp.
        let ppp = ctx.pixels_per_point();
        let image = Rect::from_min_size(
            pos2(
                (image.min.x * ppp).round() / ppp,
                (image.min.y * ppp).round() / ppp,
            ),
            image.size(),
        );
        painter.rect_filled(
            image.translate(vec2(0.0, 2.0)).expand(1.0),
            4,
            Color32::from_black_alpha(26),
        );
        painter.image(
            texture.id(),
            image,
            Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)),
            Color32::WHITE,
        );
        let edge = if access == Access::Control && self.remote_input.active {
            Stroke::new(2.0_f32, c.signal)
        } else {
            Stroke::new(1.0_f32, c.line_strong)
        };
        painter.rect_stroke(image.expand(1.0), 2, edge, StrokeKind::Outside);
        if self.reconnecting {
            painter.rect_filled(image, 0, c.face.gamma_multiply(0.85));
            let mut child = ui.new_child(
                UiBuilder::new()
                    .max_rect(Rect::from_center_size(image.center(), vec2(340.0, 90.0))),
            );
            child.vertical_centered(|ui| {
                theme::spinner(ui, 28.0, c.signal);
                ui.label(text(
                    "Connection dropped. Reconnecting…",
                    15.0,
                    Weight::Semibold,
                    c.ink,
                ));
                theme::caption(ui, "The picture resumes on its own.");
            });
            return;
        }
        if access == Access::Control {
            let hooked = self.hotkeys.drain();
            let events = self.remote_input.collect(ui, image, area, hooked);
            if let Some(text) = self.remote_input.pasted.take() {
                self.command(&ctx, Command::Clipboard(text));
            }
            for event in events {
                self.command(&ctx, Command::Input(event));
            }
        }
    }

    // ----------------------------------------------------------------- toast

    fn show_toast(&mut self, ctx: &egui::Context) {
        let c = theme::palette(self.dark_mode);
        let Some((message, at)) = &self.toast else {
            return;
        };
        let age = at.elapsed().as_secs_f32();
        if age > 3.0 {
            self.toast = None;
            return;
        }
        let fade = ((3.0 - age) / 0.25).clamp(0.0, 1.0) * (age / 0.15).clamp(0.0, 1.0);
        let rise = (1.0 - (age / 0.18).clamp(0.0, 1.0)) * 8.0;
        egui::Area::new(Id::new("toast"))
            .anchor(Align2::CENTER_BOTTOM, vec2(0.0, -28.0 + rise))
            .order(egui::Order::Tooltip)
            .interactable(false)
            .show(ctx, |ui| {
                Frame::new()
                    .fill(c.ink.gamma_multiply(fade))
                    .corner_radius(10)
                    .inner_margin(Margin::symmetric(16, 10))
                    .shadow(egui::Shadow {
                        offset: [0, 6],
                        blur: 18,
                        spread: 0,
                        color: Color32::from_black_alpha((40.0 * fade) as u8),
                    })
                    .show(ui, |ui| {
                        ui.label(text(
                            message.as_str(),
                            14.0,
                            Weight::Medium,
                            c.face.gamma_multiply(fade),
                        ));
                    });
            });
        ctx.request_repaint();
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        let c = theme::palette(self.dark_mode);
        #[cfg(debug_assertions)]
        capture_for_review(ctx);
        if let Ok(version) = self.update_check.try_recv() {
            self.update_available = Some(version);
        }
        self.update_session(ctx);
        self.update_title(ctx);
        if !self.viewing() {
            self.hotkeys.set_capture(false);
        }

        if self.viewing() {
            let Status::Active(access) = self.status else {
                unreachable!()
            };
            egui::TopBottomPanel::top("viewer-toolbar")
                .frame(
                    Frame::new()
                        .fill(c.face)
                        .stroke(Stroke::new(1.0_f32, c.line))
                        .inner_margin(Margin::symmetric(14, 8)),
                )
                .show(ctx, |ui| self.viewer_toolbar(ui, access));
            if self.viewing() {
                egui::CentralPanel::default()
                    .frame(
                        Frame::new()
                            .fill(c.viewer)
                            .inner_margin(Margin::same(if self.fullscreen { 0 } else { 12 })),
                    )
                    .show(ctx, |ui| self.viewer(ui, access));
            }
            self.show_toast(ctx);
            return;
        }

        egui::TopBottomPanel::top("top-bar")
            .frame(
                Frame::new()
                    .fill(c.casing)
                    .inner_margin(Margin::symmetric(24, 14)),
            )
            .show_separator_line(false)
            .show(ctx, |ui| self.top_bar(ui));
        egui::CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(c.casing)
                    .inner_margin(Margin::symmetric(0, 0)),
            )
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let outer = ui.available_width();
                        let max = if self.role.is_some() {
                            SESSION_WIDTH
                        } else {
                            CONTENT_WIDTH
                        };
                        let gutter = if outer < 560.0 { 16.0 } else { 24.0 };
                        let width = (outer - gutter * 2.0).min(max);
                        let left = (outer - width) / 2.0;
                        ui.horizontal(|ui| {
                            ui.add_space(left);
                            ui.vertical(|ui| {
                                ui.set_width(width);
                                self.update_banner(ui);
                                match (self.role, self.page) {
                                    (Some(role), _) => self.session_view(ui, role),
                                    (None, Page::Settings) => self.settings(ui),
                                    (None, Page::Home) => self.home(ui),
                                }
                                ui.add_space(24.0);
                            });
                        });
                    });
            });
        self.show_toast(ctx);
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        eframe::set_value(storage, "dark_mode", &self.dark_mode);
        eframe::set_value(storage, "relay", &self.relay);
    }
}

/// Debug builds: `VIREDESK_SHOT=out.png` saves a screenshot after the UI settles, then exits.
#[cfg(debug_assertions)]
fn capture_for_review(ctx: &egui::Context) {
    let Ok(path) = std::env::var("VIREDESK_SHOT") else {
        return;
    };
    let images: Vec<_> = ctx.input(|input| {
        input
            .raw
            .events
            .iter()
            .filter_map(|event| match event {
                egui::Event::Screenshot { image, .. } => Some(image.clone()),
                _ => None,
            })
            .collect()
    });
    if let Some(image) = images.first() {
        let [w, h] = image.size;
        let rgba: Vec<u8> = image.pixels.iter().flat_map(|c| c.to_array()).collect();
        if let Some(buffer) = image::RgbaImage::from_raw(w as u32, h as u32, rgba) {
            let _ = buffer.save(&path);
        }
        std::process::exit(0);
    }
    if ctx.cumulative_pass_nr() == 12 {
        ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
    }
    ctx.request_repaint();
}

fn choice_tile(
    ui: &mut egui::Ui,
    width: f32,
    icon: Icon,
    heading: &str,
    detail: &str,
) -> egui::Response {
    let c = theme::colors(ui);
    let response = Frame::new()
        .fill(c.face)
        .corner_radius(12)
        .inner_margin(Margin::same(18))
        .show(ui, |ui| {
            ui.set_width(width - 36.0);
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                let (r, _) = ui.allocate_exact_size(Vec2::splat(36.0), Sense::hover());
                ui.painter().rect_filled(r, 9, c.inset);
                icons::draw(
                    ui.painter(),
                    Rect::from_center_size(r.center(), Vec2::splat(20.0)),
                    icon,
                    c.ink,
                );
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 3.0;
                    ui.label(text(heading, 16.0, Weight::Semibold, c.ink));
                    theme::caption(ui, detail);
                });
            });
        })
        .response;
    let response = ui.interact(response.rect, response.id.with("tile"), Sense::click());
    let hover = ui.ctx().animate_bool(response.id, response.hovered());
    let stroke = if response.has_focus() {
        Stroke::new(2.0_f32, c.signal)
    } else {
        Stroke::new(1.0 + hover, theme::lerp(c.line_strong, c.signal, hover))
    };
    ui.painter()
        .rect_stroke(response.rect, 12, stroke, StrokeKind::Inside);
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(format!("Allow {}", heading.to_lowercase()))
}

/// Press the keys in order, then release them in reverse.
fn chord(keys: &[enigo::Key]) -> Vec<Input> {
    let press = keys.iter().map(|&code| Input::Key { code, down: true });
    let release = keys
        .iter()
        .rev()
        .map(|&code| Input::Key { code, down: false });
    press.chain(release).collect()
}

fn format_code(digits: &str) -> String {
    if digits.len() > 4 {
        format!("{}-{}", &digits[..4], &digits[4..])
    } else {
        digits.to_owned()
    }
}

fn relay_name(relay: &str) -> String {
    if relay.trim() == DEFAULT_RELAY {
        return "Mumbai relay".into();
    }
    url::Url::parse(relay.trim())
        .ok()
        .and_then(|url| url.host_str().map(str::to_owned))
        .unwrap_or_else(|| "Custom relay".into())
}

/// Turn session errors into guidance a non-technical person can act on.
fn friendly(message: &str) -> String {
    let lower = message.to_lowercase();
    if lower.contains("expired or the host is offline") {
        "That code didn’t work. It may have expired or been typed wrong. Ask for a new code and try again.".into()
    } else if lower.contains("already has a peer") {
        "Someone is already connected with that code. Ask for a new code.".into()
    } else if lower.contains("declined the session") {
        "The other person declined the request.".into()
    } else if lower.contains("verification declined") {
        "The fingerprint check was cancelled, so the session was not started.".into()
    } else if lower.contains("could not connect to the relay")
        || lower.contains("relay connection timed out")
    {
        "Couldn’t reach the relay. Check your internet connection or the relay address in settings."
            .into()
    } else if lower.contains("peer disconnected") {
        "The other person disconnected.".into()
    } else if lower.contains("lost the connection") {
        "The connection dropped and couldn’t be restored. Start a new session to continue.".into()
    } else {
        message.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_partial_codes() {
        assert_eq!(format_code(""), "");
        assert_eq!(format_code("1234"), "1234");
        assert_eq!(format_code("12345"), "1234-5");
        assert_eq!(format_code("12345678"), "1234-5678");
    }

    #[test]
    fn chords_release_in_reverse() {
        use enigo::Key as K;
        let events = chord(&[K::Control, K::Escape]);
        assert_eq!(
            events,
            vec![
                Input::Key {
                    code: K::Control,
                    down: true
                },
                Input::Key {
                    code: K::Escape,
                    down: true
                },
                Input::Key {
                    code: K::Escape,
                    down: false
                },
                Input::Key {
                    code: K::Control,
                    down: false
                },
            ]
        );
    }
}
