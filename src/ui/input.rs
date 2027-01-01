//! Translates viewer-side egui input into remote desktop input.

use eframe::egui::{self, Event, Key, Modifiers, Pos2, Rect};

use crate::protocol::{Input, PointerButton};

#[derive(Default)]
pub struct RemoteInput {
    pub active: bool,
    /// Text the viewer pasted this frame; it is sent to the host before the keys.
    pub pasted: Option<String>,
    buttons: Vec<PointerButton>,
    held_keys: Vec<(Key, enigo::Key)>,
    /// Clipboard shortcut keys already forwarded through egui's Copy/Cut/Paste events.
    clipboard_sent: Vec<Key>,
    last_pos: Option<Pos2>,
    modifiers: Modifiers,
}

/// How far outside the remote image (in points) the pointer still steers the remote cursor.
const EDGE_GRAB: f32 = 48.0;
/// Pointer positions this close to an image edge are pinned to it, so screen-edge
/// triggers such as an auto-hiding taskbar can be reached.
const EDGE_SNAP: f32 = 4.0;

impl RemoteInput {
    pub fn collect(
        &mut self,
        ui: &egui::Ui,
        image: Rect,
        area: Rect,
        hooked: Vec<crate::hotkeys::HookKey>,
    ) -> Vec<Input> {
        let zone = image.expand(EDGE_GRAB).intersect(area);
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
        if self.active {
            for key in hooked {
                // Keys the viewer's OS would otherwise swallow (Windows key, Alt+Tab, ...).
                if key.ctrl && !self.modifiers.ctrl {
                    self.modifiers.ctrl = true;
                    send.push(Input::Key {
                        code: enigo::Key::Control,
                        down: true,
                    });
                }
                if key.alt && !self.modifiers.alt {
                    self.modifiers.alt = true;
                    send.push(Input::Key {
                        code: enigo::Key::Alt,
                        down: true,
                    });
                }
                send.push(Input::Key {
                    code: key.code,
                    down: key.down,
                });
            }
        }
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
                        send.push(pointer_position(image, pos, EDGE_SNAP));
                        send.push(Input::Button {
                            button,
                            down: pressed,
                        });
                        moved = None;
                    }
                }
                Event::Copy | Event::Cut | Event::Paste(_) if self.active => {
                    // egui converts clipboard shortcuts to separate events. Forward the
                    // shortcut itself; pasted text travels separately, ahead of the keys.
                    let (code, key) = match event {
                        Event::Copy => ('c', Key::C),
                        Event::Cut => ('x', Key::X),
                        Event::Paste(text) => {
                            self.pasted = Some(text);
                            ('v', Key::V)
                        }
                        _ => unreachable!(),
                    };
                    self.clipboard_sent.push(key);
                    self.tap(code, modifiers, &mut send);
                }
                Event::PointerMoved(pos)
                    if self.active && (zone.contains(pos) || !self.buttons.is_empty()) =>
                {
                    self.last_pos = Some(pos);
                    moved = Some(pointer_position(image, pos, EDGE_SNAP));
                }
                Event::PointerGone if self.active && self.buttons.is_empty() => {
                    // The pointer left the window. Carry it to the nearest edge so the
                    // remote cursor reaches the screen border.
                    if let Some(pos) = self.last_pos.take()
                        && zone.contains(pos)
                    {
                        moved = Some(pointer_position(image, pos, EDGE_GRAB));
                    }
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
                    } else if !pressed && let Some(code) = clipboard_letter(key) {
                        // egui-winit swallows the press of a clipboard shortcut and, for
                        // Paste, drops it when the local clipboard is empty. Replay it here
                        // when no Copy/Cut/Paste event covered this key.
                        if let Some(index) = self.clipboard_sent.iter().position(|k| *k == key) {
                            self.clipboard_sent.remove(index);
                        } else if modifiers.ctrl || self.modifiers.ctrl {
                            self.tap(code, modifiers, &mut send);
                        }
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

    fn tap(&mut self, code: char, modifiers: Modifiers, send: &mut Vec<Input>) {
        self.sync_modifiers(modifiers, send);
        for down in [true, false] {
            send.push(Input::Key {
                code: enigo::Key::Unicode(code),
                down,
            });
        }
    }

    pub fn release(&mut self, send: &mut Vec<Input>) {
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

fn pointer_position(image: Rect, pos: Pos2, snap: f32) -> Input {
    let axis = |offset: f32, size: f32| {
        let offset = if offset <= snap {
            0.0
        } else if size - offset <= snap {
            size
        } else {
            offset
        };
        ((offset / size).clamp(0.0, 1.0) * f32::from(u16::MAX)).round() as u16
    };
    Input::Move {
        x: axis(pos.x - image.left(), image.width()),
        y: axis(pos.y - image.top(), image.height()),
    }
}

fn clipboard_letter(key: Key) -> Option<char> {
    match key {
        Key::C => Some('c'),
        Key::X => Some('x'),
        Key::V => Some('v'),
        _ => None,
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
        #[cfg(not(target_os = "macos"))]
        Key::Insert => Native::Insert,
        #[cfg(target_os = "macos")]
        Key::Insert => return None,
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
