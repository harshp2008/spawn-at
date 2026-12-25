//! The X11 marker (`wait.x11_marker`, off by default): finds out when an X11 application has
//! really drawn its window.
//!
//! An XWayland window appears before the application has drawn it, and an empty window looks the
//! same as one that was drawn black or clear. So while the extension keeps the window hidden, this
//! helper paints a faint pattern into 45 small patches of it (`patches.rs`) and waits until the
//! application has painted over them (`window.rs`). It then takes the rest of the pattern out and
//! tells the extension, which shows the window.
//!
//! The helper lives on a thread of the `spawn-at` process that armed the spawn. How it talks to the
//! extension is in `gnome/marker.rs`; the measurements are in `docs/evidence/x11-blank-frame-06`.

mod patches;
mod window;

use std::io::Write;
use std::os::fd::AsRawFd;
use std::os::unix::net::UnixStream;
use std::sync::mpsc::{channel, Sender};

/// What the extension asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Order {
    /// Window `xid` is hidden and will get `size` (its X11 size in pixels): paint and watch it.
    Watch { xid: u32, size: (u16, u16) },
    /// Window `xid` is on screen now: leave it alone.
    Shown { xid: u32 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    /// The window is being watched. Sent at once, and again when its size changed after `Ready`.
    Watching,
    /// The application has drawn the window and nothing of the marker is left in it.
    Ready,
    /// The time limit passed. Nothing of the marker is left in the window.
    GaveUp,
    /// This window cannot be marked.
    Unsupported,
}

impl State {
    /// The word used on D-Bus; `MARKER_STATES` in `assets/gnome/modern/marker.js`.
    pub fn as_str(self) -> &'static str {
        match self {
            State::Watching => "watching",
            State::Ready => "ready",
            State::GaveUp => "gave-up",
            State::Unsupported => "unsupported",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Report {
    pub xid: u32,
    pub state: State,
    pub size: (u16, u16),
    /// When the picture was finished, in milliseconds of CLOCK_MONOTONIC (the Shell's clock).
    pub draw_ms: f64,
    /// How long nothing was drawn before that.
    pub quiet_ms: f64,
}

/// The running helper. Dropping it takes every marker out of its window and ends the thread.
pub struct Helper {
    orders: Option<Sender<Order>>,
    wake: UnixStream,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Helper {
    /// Connects to the X server in `DISPLAY` and starts the thread. `report` is called on it.
    pub fn start(
        report: impl Fn(Report) + Send + 'static,
    ) -> Result<Helper, Box<dyn std::error::Error + Send + Sync>> {
        let watcher = window::Watcher::open(Box::new(report))?;
        let (wake, woken) = UnixStream::pair()?;
        wake.set_nonblocking(true)?;
        let (orders, inbox) = channel();
        let thread = std::thread::Builder::new()
            .name("x11-marker".into())
            .spawn(move || watcher.run(inbox, woken.as_raw_fd()))?;
        Ok(Helper {
            orders: Some(orders),
            wake,
            thread: Some(thread),
        })
    }

    pub fn send(&self, order: Order) {
        // Both fail only when the thread has ended because the X server is gone.
        if let Some(orders) = &self.orders {
            let _ = orders.send(order);
        }
        let _ = (&self.wake).write(&[1]);
    }
}

impl Drop for Helper {
    fn drop(&mut self) {
        self.orders = None;
        let _ = (&self.wake).write(&[1]);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}
