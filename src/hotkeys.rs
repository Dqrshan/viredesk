//! Captures keys the viewer's operating system would otherwise handle itself
//! (the Windows key, Alt+Tab, Ctrl+Esc) so they reach the remote desktop.
//!
//! Only Windows needs a hook. On other platforms the viewer toolbar sends these
//! shortcuts instead, and this module is inert.

/// A key press or release captured before the viewer's OS could act on it.
#[derive(Clone, Copy, Debug)]
pub struct HookKey {
    pub code: enigo::Key,
    pub down: bool,
    pub ctrl: bool,
    pub alt: bool,
}

#[cfg(target_os = "windows")]
mod imp {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Mutex, OnceLock, mpsc};

    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, VK_CONTROL, VK_ESCAPE, VK_LWIN, VK_RWIN, VK_TAB,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, DispatchMessageW, GetMessageW, HC_ACTION, KBDLLHOOKSTRUCT, LLKHF_ALTDOWN,
        LLKHF_INJECTED, MSG, SetWindowsHookExW, TranslateMessage, WH_KEYBOARD_LL, WM_KEYDOWN,
        WM_KEYUP, WM_SYSKEYDOWN, WM_SYSKEYUP,
    };

    use super::HookKey;

    static CAPTURE: AtomicBool = AtomicBool::new(false);
    static SINK: OnceLock<Mutex<(mpsc::Sender<HookKey>, eframe::egui::Context)>> = OnceLock::new();

    pub struct Hotkeys {
        keys: mpsc::Receiver<HookKey>,
    }

    impl Hotkeys {
        pub fn new(ctx: eframe::egui::Context) -> Self {
            let (sender, keys) = mpsc::channel();
            if SINK.set(Mutex::new((sender, ctx))).is_ok() {
                std::thread::spawn(|| unsafe {
                    let hook =
                        SetWindowsHookExW(WH_KEYBOARD_LL, Some(procedure), std::ptr::null_mut(), 0);
                    if hook.is_null() {
                        return;
                    }
                    let mut message: MSG = std::mem::zeroed();
                    while GetMessageW(&mut message, std::ptr::null_mut(), 0, 0) > 0 {
                        TranslateMessage(&message);
                        DispatchMessageW(&message);
                    }
                });
            }
            Self { keys }
        }

        /// Enable capturing only while the viewer is focused and controlling.
        pub fn set_capture(&self, enabled: bool) {
            CAPTURE.store(enabled, Ordering::Relaxed);
        }

        pub fn drain(&self) -> Vec<HookKey> {
            self.keys.try_iter().collect()
        }
    }

    unsafe extern "system" fn procedure(code: i32, wparam: usize, lparam: isize) -> isize {
        if code == HC_ACTION as i32 && CAPTURE.load(Ordering::Relaxed) {
            let info = unsafe { &*(lparam as *const KBDLLHOOKSTRUCT) };
            if info.flags & LLKHF_INJECTED == 0 {
                let down = matches!(wparam as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
                let up = matches!(wparam as u32, WM_KEYUP | WM_SYSKEYUP);
                let alt = info.flags & LLKHF_ALTDOWN != 0;
                let ctrl = unsafe { GetAsyncKeyState(i32::from(VK_CONTROL)) } < 0;
                let vk = info.vkCode as u16;
                let key = if vk == VK_LWIN || vk == VK_RWIN {
                    Some(enigo::Key::Meta)
                } else if vk == VK_TAB && alt {
                    Some(enigo::Key::Tab)
                } else if vk == VK_ESCAPE && (alt || ctrl) {
                    Some(enigo::Key::Escape)
                } else {
                    None
                };
                if let Some(code) = key
                    && (down || up)
                    && let Some(sink) = SINK.get()
                    && let Ok(sink) = sink.lock()
                    && sink
                        .0
                        .send(HookKey {
                            code,
                            down,
                            ctrl,
                            alt,
                        })
                        .is_ok()
                {
                    sink.1.request_repaint();
                    return 1;
                }
            }
        }
        unsafe { CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam) }
    }
}

#[cfg(not(target_os = "windows"))]
mod imp {
    use super::HookKey;

    pub struct Hotkeys;

    impl Hotkeys {
        pub fn new(_: eframe::egui::Context) -> Self {
            Self
        }

        pub fn set_capture(&self, _: bool) {}

        pub fn drain(&self) -> Vec<HookKey> {
            Vec::new()
        }
    }
}

pub use imp::Hotkeys;
