//! Host-side clipboard bridge.
//!
//! The system clipboard is owned by a dedicated thread: on X11 the owner must
//! stay alive to serve pastes, and reads can block, so neither belongs on the
//! session's async runtime.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::time::Duration;

use tokio::sync::{mpsc as async_mpsc, oneshot};

use crate::protocol::MAX_CLIPBOARD;

const POLL: Duration = Duration::from_millis(700);

pub struct HostClipboard {
    set: mpsc::Sender<(String, oneshot::Sender<()>)>,
    watching: Arc<AtomicBool>,
    pub changes: async_mpsc::Receiver<String>,
}

impl HostClipboard {
    pub fn start() -> Self {
        let (set, requests) = mpsc::channel::<(String, oneshot::Sender<()>)>();
        let (changed, changes) = async_mpsc::channel(4);
        let watching = Arc::new(AtomicBool::new(false));
        let watch = watching.clone();
        let _ = std::thread::Builder::new()
            .name("viredesk-clipboard".into())
            .spawn(move || {
                let Ok(mut clipboard) = arboard::Clipboard::new() else {
                    // Without a clipboard, drain requests so senders never wait.
                    for (_, done) in requests {
                        let _ = done.send(());
                    }
                    return;
                };
                let mut last = String::new();
                let mut was_watching = false;
                loop {
                    match requests.recv_timeout(POLL) {
                        Ok((text, done)) => {
                            if clipboard.set_text(text.clone()).is_ok() {
                                last = text;
                            }
                            let _ = done.send(());
                        }
                        Err(mpsc::RecvTimeoutError::Timeout) => {
                            let watching = watch.load(Ordering::Relaxed);
                            let current = clipboard.get_text().unwrap_or_default();
                            // Only text copied after sharing was switched on is sent.
                            if watching
                                && was_watching
                                && current != last
                                && !current.is_empty()
                                && current.len() <= MAX_CLIPBOARD
                                && changed.blocking_send(current.clone()).is_err()
                            {
                                return;
                            }
                            last = current;
                            was_watching = watching;
                        }
                        Err(mpsc::RecvTimeoutError::Disconnected) => return,
                    }
                }
            });
        Self {
            set,
            watching,
            changes,
        }
    }

    /// Replace the host clipboard and wait until it can be pasted.
    pub async fn set(&self, text: String) {
        let (done, ready) = oneshot::channel();
        if self.set.send((text, done)).is_ok() {
            let _ = tokio::time::timeout(Duration::from_millis(600), ready).await;
        }
    }

    pub fn watch(&self, enabled: bool) {
        self.watching.store(enabled, Ordering::Relaxed);
    }
}
