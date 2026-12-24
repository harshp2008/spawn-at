//! Connects the X11 marker helper (`linux/x11_marker`) with the extension.
//!
//! The extension's signals `X11MarkerArm` and `X11MarkerShown` become orders for the helper, and
//! the helper's reports become `X11MarkerReport` calls. Every signal names the bus name of one
//! process, so several `spawn-at` processes at the same time do not touch each other's windows.
//! The Shell's half is `assets/gnome/modern/marker.js`.

use super::dbus;
use crate::platform::linux::x11_marker::{Helper, Order, Report};
use futures_util::StreamExt;

/// The helper and the two tasks that feed it. Dropping it stops them and removes every marker.
pub struct Session {
    name: String,
    orders: tokio::task::JoinHandle<()>,
    reports: tokio::task::JoinHandle<()>,
}

type StartError = Box<dyn std::error::Error + Send + Sync>;

impl Session {
    /// Subscribes to the signals and connects to the X server in `DISPLAY`. When this returns, no
    /// signal can be missed, so the caller may arm and launch.
    pub async fn start(proxy: &dbus::SpawnAtProxy<'static>) -> Result<Session, StartError> {
        let name = proxy
            .inner()
            .connection()
            .unique_name()
            .ok_or("the session bus gave this process no name")?
            .to_string();
        let mut arm = proxy.receive_x11_marker_arm().await?;
        let mut shown = proxy.receive_x11_marker_shown().await?;

        let (report, mut inbox) = tokio::sync::mpsc::unbounded_channel::<Report>();
        // Connecting and creating the pixmaps blocks for a few round trips to the X server.
        let helper = tokio::task::spawn_blocking(move || {
            Helper::start(move |r| {
                let _ = report.send(r);
            })
        })
        .await??;

        let me = name.clone();
        let orders = tokio::spawn(async move {
            loop {
                let order = tokio::select! {
                    Some(signal) = arm.next() => signal.args().ok().and_then(|a| {
                        let size = (u16::try_from(a.w).ok()?, u16::try_from(a.h).ok()?);
                        (a.helper == me).then_some(Order::Watch { xid: a.xid, size })
                    }),
                    Some(signal) = shown.next() => signal.args().ok().and_then(|a| {
                        (a.helper == me).then_some(Order::Shown { xid: a.xid })
                    }),
                    else => break,
                };
                if let Some(order) = order {
                    helper.send(order);
                }
            }
        });
        let proxy = proxy.clone();
        let reports = tokio::spawn(async move {
            while let Some(r) = inbox.recv().await {
                let (w, h) = (u32::from(r.size.0), u32::from(r.size.1));
                // A failed call means that the Shell or the extension is gone; its own time limit
                // then does not matter any more.
                let _ = proxy
                    .x11_marker_report(r.xid, r.state.as_str(), w, h, r.draw_ms, r.quiet_ms)
                    .await;
            }
        });
        Ok(Session {
            name,
            orders,
            reports,
        })
    }

    /// The bus name that the extension puts into its signals.
    pub fn name(&self) -> &str {
        &self.name
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.orders.abort(); // drops the helper, which takes its markers out
        self.reports.abort();
    }
}
