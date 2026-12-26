//! Watches hidden XWayland windows for the extension: paints the marker of `patches.rs` into a
//! window nobody has drawn to yet, waits until the application has painted over it, takes out what
//! is left, and reports the window ready.
//!
//! Runs on its own thread with its own X11 connection (see `mod.rs`). Every number and rule here
//! was measured in `docs/evidence/x11-blank-frame-06`; change none of them without a new run.

use super::patches::{
    empty_inner, has_content, origin, Marker, Patch, MIN_SIDE, PATCHES, PIXELS, SIDE,
};
use super::{Order, Report, State};
use std::collections::VecDeque;
use std::os::fd::{AsRawFd, RawFd};
use std::sync::mpsc::{Receiver, TryRecvError};
use x11rb::connection::Connection;
use x11rb::errors::ReplyOrIdError;
use x11rb::protocol::damage::{self, ConnectionExt as _};
use x11rb::protocol::xfixes::ConnectionExt as _;
use x11rb::protocol::xproto::*;
use x11rb::protocol::Event;
use x11rb::rust_connection::RustConnection;

/// The helper gives up on a window after this long without the application having painted over the
/// marker. The extension's own limit is 100 ms later, so together they stay at 2000 ms.
const CAP_MS: f64 = 1900.0;
/// A half-empty first picture counts as finished after this long without drawing ...
const SETTLE_MS: f64 = 100.0;
/// ... or after this many more drawings.
const SETTLE_DRAWS: u32 = 3;
/// Drawings closer together than this count as one.
const SAME_DRAW_MS: f64 = 8.0;
/// With some patches drawn and the others left alone this long, the application is asked to
/// repaint the others.
const STUCK_MS: f64 = 30.0;
const MAX_ASKS: u32 = 3;
/// Patches that have to be drawn when the test cannot be exact (no marker, or after an ask).
const ENOUGH: usize = PATCHES - 2;
/// Time between two requests that make XWayland send the window again.
const KICK_MS: f64 = 5.0;
/// X requests at most this far apart from the first one belong to one drawing.
const ONE_DRAW_MS: f64 = 1.0;
/// Stop such requests if the extension never said that the window is on screen.
const GIVE_UP_MS: f64 = 2000.0;
/// How often the time limits above are looked at while a window is hidden.
const POLL_BUSY_MS: i32 = 4;
/// After the program covered the marker with exactly the picture the window held before the marker
/// (Chromium sends its old frame once more after a resize), wait this long for a new drawing; then
/// that picture counts, as the program has nothing else to show.
const STALE_MS: f64 = 150.0;
/// A window that held a drawing when the marker went in counts as drawn only after the program
/// has drawn nothing for this long ...
const RESIZED_QUIET_MS: f64 = 30.0;
/// ... or this long after the marker was covered, for programs that never stop drawing.
const RESIZED_MAX_MS: f64 = 100.0;

type Res<T> = Result<T, ReplyOrIdError>;
type Patches = [Patch; PATCHES];

/// CLOCK_MONOTONIC in milliseconds: the clock of the X server's timestamps and of the Shell.
fn now() -> f64 {
    let mut t = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: `t` is a valid, writable timespec, and CLOCK_MONOTONIC always exists on Linux.
    unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut t) };
    t.tv_sec as f64 * 1e3 + t.tv_nsec as f64 / 1e6
}

/// An X server timestamp (milliseconds, 32 bits, wraps every 49 days) as a time of [`now`].
fn server_time(stamp: u32, now: f64) -> f64 {
    let whole = now as u64;
    let ago = (whole as u32).wrapping_sub(stamp);
    if ago > u32::MAX / 2 {
        return now; // up to a millisecond "in the future": rounding
    }
    (whole - u64::from(ago).min(whole)) as f64
}

/// The connection and the small pixmaps the patches are collected in, so that all 45 travel in one
/// image request.
struct Server {
    conn: RustConnection,
    root: Window,
    strips: Vec<Strip>,
    frame_extents: Atom,
}

struct Strip {
    depth: u8,
    pixmap: Pixmap,
    /// Copies from a window including its child windows.
    gc_in: Gcontext,
    /// Copies and writes without `GraphicsExpose` events.
    gc_out: Gcontext,
}

const STRIP_W: u16 = PATCHES as u16 * SIDE;

impl Server {
    fn open() -> Result<Self, Box<dyn std::error::Error + Send + Sync>> {
        let (conn, screen) = x11rb::connect(None)?;
        let root = conn.setup().roots[screen].root;
        // The server refuses requests of these extensions before their version was asked for.
        conn.xfixes_query_version(5, 0)?.reply()?;
        conn.damage_query_version(1, 1)?.reply()?;
        if conn.setup().image_byte_order != ImageOrder::LSB_FIRST {
            return Err("the X server stores pixels in the other byte order".into());
        }
        let frame_extents = conn
            .intern_atom(false, b"_GTK_FRAME_EXTENTS")?
            .reply()?
            .atom;
        let mut strips = Vec::new();
        for depth in [24, 32] {
            let ids = (
                conn.generate_id()?,
                conn.generate_id()?,
                conn.generate_id()?,
            );
            conn.create_pixmap(depth, ids.0, root, STRIP_W, SIDE)?
                .check()?;
            let quiet = CreateGCAux::new().graphics_exposures(0);
            conn.create_gc(ids.2, ids.0, &quiet)?.check()?;
            let inferiors = quiet.subwindow_mode(SubwindowMode::INCLUDE_INFERIORS);
            conn.create_gc(ids.1, ids.0, &inferiors)?.check()?;
            strips.push(Strip {
                depth,
                pixmap: ids.0,
                gc_in: ids.1,
                gc_out: ids.2,
            });
        }
        Ok(Server {
            conn,
            root,
            strips,
            frame_extents,
        })
    }

    fn strip(&self, depth: u8) -> Option<&Strip> {
        self.strips.iter().find(|s| s.depth == depth)
    }

    /// Reads the patches laid out for a window of `size` whose corner is at `at` in `from`. A patch
    /// that does not fit in `bounds` is left out (`false` in the second result, zero pixels).
    fn read(
        &self,
        from: Drawable,
        depth: u8,
        at: (i16, i16),
        size: (u16, u16),
        bounds: (u16, u16),
    ) -> Res<(Patches, [bool; PATCHES])> {
        let strip = self.strip(depth).ok_or(ReplyOrIdError::IdsExhausted)?;
        let mut inside = [false; PATCHES];
        for (k, inside) in inside.iter_mut().enumerate() {
            let (x, y) = origin(k, size.0, size.1);
            *inside = i32::from(x) + i32::from(SIDE) <= i32::from(bounds.0)
                && i32::from(y) + i32::from(SIDE) <= i32::from(bounds.1);
            if *inside {
                let (sx, sy) = (at.0 + x, at.1 + y);
                let dx = k as i16 * SIDE as i16;
                self.conn
                    .copy_area(from, strip.pixmap, strip.gc_in, sx, sy, dx, 0, SIDE, SIDE)?;
            }
        }
        let image = self
            .conn
            .get_image(
                ImageFormat::Z_PIXMAP,
                strip.pixmap,
                0,
                0,
                STRIP_W,
                SIDE,
                u32::MAX,
            )?
            .reply()?;
        let mut patches = from_strip(&image.data);
        for k in 0..PATCHES {
            if !inside[k] {
                patches[k] = [0; PIXELS];
            }
        }
        Ok((patches, inside))
    }

    /// Writes the patches chosen by `which` into window `to`, laid out for a window of `size`.
    fn write(
        &self,
        to: Window,
        depth: u8,
        size: (u16, u16),
        patches: &Patches,
        which: &[bool; PATCHES],
    ) -> Res<()> {
        let strip = self.strip(depth).ok_or(ReplyOrIdError::IdsExhausted)?;
        let (gc, data) = (strip.gc_out, to_strip(patches));
        let format = ImageFormat::Z_PIXMAP;
        self.conn.put_image(
            format,
            strip.pixmap,
            gc,
            STRIP_W,
            SIDE,
            0,
            0,
            0,
            depth,
            &data,
        )?;
        for k in (0..PATCHES).filter(|&k| which[k]) {
            let (x, y) = origin(k, size.0, size.1);
            self.conn.copy_area(
                strip.pixmap,
                to,
                gc,
                k as i16 * SIDE as i16,
                0,
                x,
                y,
                SIDE,
                SIDE,
            )?;
        }
        Ok(())
    }

    /// The whole picture of a window of `size`, as the server sends it (4 bytes per pixel, row by
    /// row). Copied into a pixmap first: `GetImage` on a window fails when it is not viewable.
    fn picture(&self, from: Drawable, depth: u8, size: (u16, u16)) -> Res<Vec<u8>> {
        let strip = self.strip(depth).ok_or(ReplyOrIdError::IdsExhausted)?;
        let pixmap = self.conn.generate_id()?;
        self.conn
            .create_pixmap(depth, pixmap, self.root, size.0, size.1)?;
        self.conn
            .copy_area(from, pixmap, strip.gc_in, 0, 0, 0, 0, size.0, size.1)?;
        let image = self
            .conn
            .get_image(
                ImageFormat::Z_PIXMAP,
                pixmap,
                0,
                0,
                size.0,
                size.1,
                u32::MAX,
            )?
            .reply();
        self.conn.free_pixmap(pixmap)?;
        Ok(image?.data)
    }

    /// Runs `f` while no other client can draw. The grab is released when `f` fails, too.
    fn grabbed<T>(&self, f: impl FnOnce() -> Res<T>) -> Res<T> {
        self.conn.grab_server()?;
        let result = f();
        self.conn.ungrab_server()?;
        self.conn.flush()?;
        result
    }
}

/// The strip as the server sends it (rows of all patches side by side) to patches.
fn from_strip(data: &[u8]) -> Patches {
    let mut patches = [[0; PIXELS]; PATCHES];
    let (pixels, _) = data.as_chunks::<4>();
    for (n, px) in pixels.iter().take(PATCHES * PIXELS).enumerate() {
        let (row, col) = (n / usize::from(STRIP_W), n % usize::from(STRIP_W));
        patches[col / 4][row * 4 + col % 4] = u32::from_le_bytes(*px);
    }
    patches
}

/// Are two whole pictures of the same window the same? At depth 24 the fourth byte of a pixel
/// means nothing and is not compared.
fn same_picture(a: &[u8], b: &[u8], depth: u8) -> bool {
    if a.len() != b.len() {
        return false;
    }
    if depth == 32 {
        return a == b;
    }
    let (a, _) = a.as_chunks::<4>();
    let (b, _) = b.as_chunks::<4>();
    a.iter().zip(b).all(|(p, q)| p[..3] == q[..3])
}

fn to_strip(patches: &Patches) -> Vec<u8> {
    let mut data = Vec::with_capacity(PATCHES * PIXELS * 4);
    for row in 0..usize::from(SIDE) {
        for patch in patches {
            for px in &patch[row * 4..row * 4 + 4] {
                data.extend_from_slice(&px.to_le_bytes());
            }
        }
    }
    data
}

/// A window that is drawn to: the top-level itself or its single child.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Target {
    id: Window,
    at: (i16, i16),
    size: (u16, u16),
    depth: u8,
}

/// The marker in a window: with this, every pixel of it can be found and taken out again.
struct Painted {
    marker: Marker,
    target: Target,
}

/// When the window was drawn to. Several X requests can make up one drawing, so what comes within
/// [`ONE_DRAW_MS`] of its first request belongs to it.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Drawn {
    first: f64,
    last: f64,
    /// The end of the drawing before this one.
    before: f64,
}

impl Drawn {
    /// Something changed at `t`, and what happened before it is not known.
    fn at(t: f64) -> Self {
        Drawn {
            first: t,
            last: t,
            before: t,
        }
    }

    /// Notes a drawing request at server time `t`. The same event may be noted twice.
    fn note(&mut self, t: f64) {
        if t <= self.last {
            return;
        }
        if t - self.first > ONE_DRAW_MS {
            (self.before, self.first) = (self.last, t);
        }
        self.last = t;
    }

    /// How long nothing was drawn before the last drawing.
    fn quiet(&self) -> f64 {
        self.last - self.before
    }
}

/// The first picture has empty places; waiting whether the application fills them.
struct Settle {
    last_draw: f64,
    draws: u32,
}

/// One window the extension keeps hidden.
struct Hidden {
    /// The id the extension uses.
    name: Window,
    /// The child of the root window that holds it; the same as `name` without a frame window.
    top: Window,
    size: (u16, u16),
    depth: u8,
    /// The size the extension waits for.
    want: (u16, u16),
    damage: damage::Damage,
    target: Target,
    painted: Option<Painted>,
    /// When the wait began: at the order, and again at each new size.
    since: f64,
    ready: Option<f64>,
    /// Server times of the last drawing, and of the one before it.
    drawn: Drawn,
    /// Local time of the last drawing.
    noticed: f64,
    good: usize,
    asks: u32,
    asked: f64,
    settle: Option<Settle>,
    kicked: f64,
    /// The whole picture when the marker went in, if the window held a drawing then (it was drawn
    /// at another size before the resize).
    before: Option<Vec<u8>>,
    /// When the marker was covered by exactly that picture and put in again: the next drawing is
    /// awaited for [`STALE_MS`] from here, once per size.
    stale: Option<f64>,
    /// When the marker of a window that held a drawing was first found covered; from then on the
    /// program must be quiet for [`RESIZED_QUIET_MS`], at most [`RESIZED_MAX_MS`].
    covered: Option<f64>,
}

impl Hidden {
    /// The program covered the marker with its old picture, and drew nothing new for [`STALE_MS`].
    fn stale_waited(&self, now: f64) -> bool {
        self.stale.is_some_and(|t| now - t >= STALE_MS)
    }

    /// A window that held a drawing at another size had its marker covered, but the program drew
    /// again less than [`RESIZED_QUIET_MS`] ago, and [`RESIZED_MAX_MS`] have not passed yet: Qt's
    /// first picture after a resize can still have its panels where the old size had them.
    fn still_drawing(&self, now: f64) -> bool {
        self.before.is_some()
            && self.covered.is_some_and(|t| now - t < RESIZED_MAX_MS)
            && now - self.noticed < RESIZED_QUIET_MS
    }

    /// Some patches drawn, the others left alone for [`STUCK_MS`], and asks left.
    fn stuck(&self, now: f64) -> bool {
        self.painted.is_some()
            && self.good > 0
            && self.good < PATCHES
            && self.asks < MAX_ASKS
            && now - self.noticed >= STUCK_MS
            && now - self.asked >= STUCK_MS
    }

    fn settled(&self, now: f64) -> bool {
        self.settle
            .as_ref()
            .is_some_and(|s| now - s.last_draw >= SETTLE_MS || s.draws >= SETTLE_DRAWS)
    }

    fn overdue(&self, now: f64) -> bool {
        now - self.since >= CAP_MS
    }
}

pub struct Watcher {
    server: Server,
    windows: Vec<Hidden>,
    queue: VecDeque<Event>,
    report: Box<dyn Fn(Report) + Send>,
    seed: u64,
}

impl Watcher {
    pub fn open(
        report: Box<dyn Fn(Report) + Send>,
    ) -> Result<Self, Box<dyn std::error::Error + Send + Sync>> {
        let seed = u64::from(std::process::id()) << 32 ^ now().to_bits();
        Ok(Watcher {
            server: Server::open()?,
            windows: Vec::new(),
            queue: VecDeque::new(),
            report,
            seed,
        })
    }

    /// Serves orders until the sender is gone. `wake` becomes readable whenever an order was sent.
    pub fn run(mut self, orders: Receiver<Order>, wake: RawFd) {
        loop {
            loop {
                match orders.try_recv() {
                    Ok(Order::Watch { xid, size }) => self.watch(xid, size),
                    Ok(Order::Shown { xid }) => self.shown(xid),
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => return self.close(),
                }
            }
            if self.step().is_err() {
                return; // the X server is gone, and the windows with it
            }
            self.sleep(wake);
        }
    }

    fn sleep(&mut self, wake: RawFd) {
        if !self.queue.is_empty() {
            return;
        }
        let x = self.server.conn.stream().as_raw_fd();
        let mut fds = [x, wake].map(|fd| libc::pollfd {
            fd,
            events: libc::POLLIN,
            revents: 0,
        });
        let timeout = if self.windows.is_empty() {
            -1
        } else {
            POLL_BUSY_MS
        };
        // SAFETY: `fds` is a valid array of two pollfd, both descriptors stay open during the call.
        unsafe { libc::poll(fds.as_mut_ptr(), 2, timeout) };
        if fds[1].revents != 0 {
            let mut sink = [0u8; 64];
            // SAFETY: `sink` is writable for its whole length; the result does not matter, the
            // bytes only wake the poll and a closed pipe shows up as a disconnected channel.
            unsafe { libc::read(wake, sink.as_mut_ptr().cast(), sink.len()) };
        }
    }

    fn tell(&self, w: &Hidden, state: State) {
        // Test builds: the helper's view in the clock of the probe, to line it up with captured frames.
        #[cfg(feature = "visible-marker")]
        eprintln!(
            "x11-marker trace xid={:#x} at={:.1} {} held_drawing={} old_picture={} covered={:?}",
            w.target.id,
            now(),
            state.as_str(),
            w.before.is_some(),
            w.stale.is_some(),
            w.covered.map(|t| (now() - t).round()),
        );
        (self.report)(Report {
            xid: w.name,
            state,
            size: w.size,
            draw_ms: w.drawn.last,
            quiet_ms: w.drawn.quiet(),
        });
    }

    fn watch(&mut self, xid: Window, want: (u16, u16)) {
        self.shown(xid);
        let hidden = self.adopt(xid, want);
        let _ = self.server.conn.flush();
        match hidden {
            Ok(Some(mut w)) => {
                self.tell(&w, State::Watching);
                if w.size == w.want {
                    let _ = self.paint(&mut w).and_then(|()| self.check(&mut w));
                }
                self.windows.push(w);
            }
            // Gone already, or a kind of window the marker cannot handle.
            _ => (self.report)(Report {
                xid,
                state: State::Unsupported,
                size: want,
                draw_ms: 0.0,
                quiet_ms: 0.0,
            }),
        }
    }

    fn adopt(&self, xid: Window, want: (u16, u16)) -> Res<Option<Hidden>> {
        let conn = &self.server.conn;
        let mut top = xid;
        loop {
            let parent = conn.query_tree(top)?.reply()?.parent;
            if parent == self.server.root || parent == x11rb::NONE {
                break;
            }
            top = parent;
        }
        let events = EventMask::STRUCTURE_NOTIFY | EventMask::SUBSTRUCTURE_NOTIFY;
        conn.change_window_attributes(top, &ChangeWindowAttributesAux::new().event_mask(events))?
            .check()?;
        let geometry = conn.get_geometry(top)?.reply()?;
        if self.server.strip(geometry.depth).is_none() {
            return Ok(None);
        }
        let damage = conn.generate_id()?;
        // Raw: one event for every drawing, each with its own time. With `NON_EMPTY` the server stays
        // silent between the first drawing and our answer to it, and a picture finished in that gap
        // was reported with the time of the first drawing: the window was shown too early, black.
        conn.damage_create(damage, top, damage::ReportLevel::RAW_RECTANGLES)?
            .check()?;
        let (size, t) = ((geometry.width, geometry.height), now());
        let whole = Target {
            id: top,
            at: (0, 0),
            size,
            depth: geometry.depth,
        };
        Ok(Some(Hidden {
            name: xid,
            top,
            size,
            depth: geometry.depth,
            want,
            damage,
            target: self.find_target(whole)?,
            painted: None,
            since: t,
            ready: None,
            drawn: Drawn::at(t),
            noticed: t,
            good: 0,
            asks: 0,
            asked: 0.0,
            settle: None,
            kicked: 0.0,
            before: None,
            stale: None,
            covered: None,
        }))
    }

    /// The single visible child of the top-level if it has exactly one, else the top-level.
    fn find_target(&self, whole: Target) -> Res<Target> {
        let conn = &self.server.conn;
        let mut found = None;
        for child in conn.query_tree(whole.id)?.reply()?.children {
            let (Ok(a), Ok(g)) = (
                conn.get_window_attributes(child)?.reply(),
                conn.get_geometry(child)?.reply(),
            ) else {
                continue; // destroyed in between
            };
            let usable = a.map_state != MapState::UNMAPPED
                && a.class == WindowClass::INPUT_OUTPUT
                && g.width >= MIN_SIDE
                && g.height >= MIN_SIDE
                && self.server.strip(g.depth).is_some();
            if usable {
                if found.is_some() {
                    return Ok(whole);
                }
                found = Some(Target {
                    id: child,
                    at: (g.x, g.y),
                    size: (g.width, g.height),
                    depth: g.depth,
                });
            }
        }
        Ok(found.unwrap_or(whole))
    }

    /// Paints the marker into the empty pixels of the window, after taking out an older one.
    fn paint(&mut self, w: &mut Hidden) -> Res<()> {
        let old = w.painted.take();
        w.target = self.find_target(Target {
            id: w.top,
            at: (0, 0),
            size: w.size,
            depth: w.depth,
        })?;
        w.since = now();
        (w.noticed, w.good, w.asks, w.settle) = (w.since, 0, 0, None);
        w.covered = None;
        self.seed = self
            .seed
            .wrapping_mul(0x5851_f42d_4c95_7f2d)
            .wrapping_add(1);
        let (server, target, seed) = (&self.server, w.target, self.seed);
        let mut before = None;
        w.painted = server.grabbed(|| {
            if let Some(old) = &old {
                take_out(server, old)?;
            }
            if target.size.0 < MIN_SIDE || target.size.1 < MIN_SIDE {
                return Ok(None);
            }
            let (read, _) =
                server.read(target.id, target.depth, (0, 0), target.size, target.size)?;
            let (marker, write, changed) = Marker::plan(seed, target.size, target.depth, &read);
            if !changed.contains(&true) {
                return Ok(None);
            }
            if has_content(&read, target.depth).contains(&true) {
                before = Some(server.picture(target.id, target.depth, target.size)?);
            }
            server.write(target.id, target.depth, target.size, &write, &changed)?;
            // Test builds: with the seed a captured frame can be searched for exactly this marker.
            #[cfg(feature = "visible-marker")]
            eprintln!(
                "x11-marker painted seed={seed} xid={:#x} size={}x{}",
                target.id, target.size.0, target.size.1
            );
            Ok(Some(Painted { marker, target }))
        })?;
        w.before = before;
        Ok(())
    }

    /// Takes the marker out. Asks the application to repaint where a whole patch was still there
    /// although it has drawn elsewhere: what we put back is only the empty window.
    fn clean(&mut self, w: &mut Hidden) -> Res<()> {
        let Some(painted) = w.painted.take() else {
            return Ok(());
        };
        let server = &self.server;
        let left = server.grabbed(|| {
            let left = take_out(server, &painted)?;
            for _ in 0..3 {
                if !take_out(server, &painted)?.contains(&true) {
                    break;
                }
            }
            Ok(left)
        })?;
        if left.contains(&true) {
            w.drawn = Drawn::at(now());
            if w.good > 0 {
                self.ask(w, painted.target, &left)?;
            }
        }
        Ok(())
    }

    /// Sends the application an `Expose` event for each of these patches. Touches no pixel.
    fn ask(&self, w: &mut Hidden, target: Target, patches: &[bool; PATCHES]) -> Res<()> {
        w.asked = now();
        w.asks += 1;
        let mut left = patches.iter().filter(|&&p| p).count() as u16;
        for k in (0..PATCHES).filter(|&k| patches[k]) {
            left -= 1;
            let (x, y) = origin(k, target.size.0, target.size.1);
            let event = ExposeEvent {
                response_type: EXPOSE_EVENT,
                sequence: 0,
                window: target.id,
                x: x as u16,
                y: y as u16,
                width: SIDE,
                height: SIDE,
                count: left,
            };
            self.server
                .conn
                .send_event(false, target.id, EventMask::EXPOSURE, event)?;
        }
        self.server.conn.flush()?;
        Ok(())
    }

    /// Makes XWayland send the whole window again. XWayland 23.2 can keep an older copy of the
    /// window that still holds the marker, and drops the first damage after some drawings; so one
    /// pixel is copied onto itself first, and then the whole window is declared damaged.
    fn kick(&self, w: &mut Hidden) -> Res<()> {
        let conn = &self.server.conn;
        let Some(strip) = self.server.strip(w.depth) else {
            return Ok(());
        };
        let all = Rectangle {
            x: 0,
            y: 0,
            width: w.size.0,
            height: w.size.1,
        };
        let region = conn.generate_id()?;
        conn.xfixes_create_region(region, &[all])?;
        self.server.grabbed(|| {
            conn.copy_area(w.top, w.top, strip.gc_out, 0, 0, 0, 0, 1, 1)?;
            conn.damage_add(w.top, region)?;
            Ok(())
        })?;
        conn.xfixes_destroy_region(region)?;
        conn.flush()?;
        w.kicked = now();
        Ok(())
    }

    /// Looks at the picture in the window and reports it ready when the application has drawn it.
    fn check(&mut self, w: &mut Hidden) -> Res<()> {
        if w.ready.is_some() || w.size.0 < MIN_SIDE || w.size.1 < MIN_SIDE {
            return Ok(());
        }
        let t = now();
        if w.size != w.want && !w.overdue(t) {
            return Ok(()); // the new size has not reached the X server yet
        }
        let (now_px, drawn) = self.look(w)?;
        w.good = drawn.iter().filter(|&&d| d).count();
        let marked = w.painted.is_some();
        if marked && w.good >= ENOUGH && !w.overdue(t) && empty_inner(&now_px, w.depth) >= 2 {
            self.clean(w)?;
            w.settle = Some(Settle {
                last_draw: now(),
                draws: 0,
            });
            return Ok(());
        }
        if w.stuck(now()) {
            let rest = drawn.map(|d| !d);
            let target = w.target;
            self.ask(w, target, &rest)?;
        }
        let asked_enough = w.asks > 0 && now() - w.asked >= STUCK_MS;
        let need = if marked && !asked_enough {
            PATCHES
        } else {
            ENOUGH
        };
        let covered = w.good >= need || w.settled(now());
        if covered && marked && w.stale.is_none() && self.same_as_before(w)? {
            // The program covered the marker with the picture from before the resize, not a new one
            // (VS Code shrunk from 1200x800 showed its old frame cut down for two frames).
            #[cfg(feature = "visible-marker")]
            eprintln!(
                "x11-marker old picture again xid={:#x}, marking again",
                w.target.id
            );
            self.paint(w)?;
            w.stale = Some(now());
            return Ok(());
        }
        if covered && marked && w.before.is_some() {
            w.covered.get_or_insert(now());
            if w.still_drawing(now()) && !w.overdue(now()) {
                return Ok(());
            }
        }
        let ready = covered || w.stale_waited(now());
        if !ready && !w.overdue(now()) {
            return Ok(());
        }
        if ready && w.good == PATCHES {
            w.painted = None; // read just now: none of our pixels is left
        }
        self.clean(w)?;
        w.ready = Some(now());
        self.tell(w, if ready { State::Ready } else { State::GaveUp });
        self.kick(w)
    }

    /// Is the program's picture now exactly the one the window held when the marker went in? Only
    /// asked for a window that held a drawing then; the marker's pixels must be gone, or covered.
    fn same_as_before(&self, w: &Hidden) -> Res<bool> {
        let (Some(before), Some(painted)) = (&w.before, &w.painted) else {
            return Ok(false);
        };
        let t = painted.target;
        let now = self.server.picture(t.id, t.depth, t.size)?;
        Ok(same_picture(before, &now, t.depth))
    }

    /// Reads the patches from the picture XWayland would send, and tells which are drawn. Notes the
    /// drawings that happened before the picture was read.
    fn look(&mut self, w: &mut Hidden) -> Res<(Patches, [bool; PATCHES])> {
        let conn = &self.server.conn;
        let target = w.painted.as_ref().map_or(w.target, |p| p.target);
        let (mut at, mut size) = (target.at, target.size);
        if w.painted.is_none() {
            // Without a marker the clear shadow around a GTK window must not count as empty.
            let extents = conn
                .get_property(
                    false,
                    target.id,
                    self.server.frame_extents,
                    AtomEnum::CARDINAL,
                    0,
                    4,
                )?
                .reply()?;
            let e: Vec<u32> = extents.value32().map(|v| v.collect()).unwrap_or_default();
            if let [l, r, t, b] = e[..] {
                let inner = (
                    u32::from(size.0).saturating_sub(l.saturating_add(r)),
                    u32::from(size.1).saturating_sub(t.saturating_add(b)),
                );
                if inner.0 >= u32::from(MIN_SIDE) && inner.1 >= u32::from(MIN_SIDE) {
                    at = (at.0 + l as i16, at.1 + t as i16);
                    size = (inner.0 as u16, inner.1 as u16);
                }
            }
        }
        // From the window, not from its named pixmap. A 24-bit program window in a 32-bit frame has a
        // picture of its own, which the server copies into the frame when it next has nothing to do.
        // Only that copy damages the frame. Reading the frame window makes the server copy first, so
        // the event with the time of the drawing is here before the pixels are.
        let (px, _) = self.server.read(w.top, w.depth, at, size, size)?;
        while let Some(event) = conn.poll_for_event()? {
            self.queue.push_back(event);
        }
        for event in &self.queue {
            if let Event::DamageNotify(e) = event {
                if e.damage == w.damage {
                    w.drawn.note(server_time(e.timestamp, now()));
                }
            }
        }
        let drawn = match &w.painted {
            Some(p) => p.marker.drawn(&px),
            None => has_content(&px, w.depth),
        };
        Ok((px, drawn))
    }

    /// The window is on screen, or gone: nothing more is done to it.
    fn shown(&mut self, xid: Window) {
        if let Some(i) = self.windows.iter().position(|w| w.name == xid) {
            let mut w = self.windows.swap_remove(i);
            let _ = self.release(&mut w);
        }
    }

    fn release(&mut self, w: &mut Hidden) -> Res<()> {
        self.clean(w)?;
        self.server.conn.damage_destroy(w.damage)?;
        self.server.conn.flush()?;
        Ok(())
    }

    fn close(mut self) {
        for mut w in std::mem::take(&mut self.windows) {
            let _ = self.release(&mut w);
        }
        // One round trip, so the requests above are done before the connection closes.
        let _ = self.server.conn.get_input_focus().map(|c| c.reply());
    }

    /// Handles the waiting X events, then everything that is due by time.
    fn step(&mut self) -> Res<()> {
        while let Some(event) = self.server.conn.poll_for_event()? {
            self.queue.push_back(event);
        }
        let mut windows = std::mem::take(&mut self.windows);
        let events: Vec<Event> = self.queue.drain(..).collect();
        for w in &mut windows {
            // An error means that this window went away; the extension notices that by itself.
            let _ = self.serve(w, &events);
        }
        windows.retain(|w| w.ready.is_none_or(|t| now() - t < GIVE_UP_MS));
        self.windows = windows;
        self.server.conn.flush()?;
        Ok(())
    }

    fn serve(&mut self, w: &mut Hidden, events: &[Event]) -> Res<()> {
        let (mut repaint, mut look) = (false, false);
        for event in events {
            match event {
                Event::DamageNotify(e) if e.damage == w.damage => {
                    w.noticed = now();
                    w.drawn.note(server_time(e.timestamp, w.noticed));
                    #[cfg(feature = "visible-marker")]
                    eprintln!(
                        "x11-marker trace xid={:#x} at={:.1} damage {}x{}+{}+{}",
                        w.target.id, w.noticed, e.area.width, e.area.height, e.area.x, e.area.y
                    );
                    if let Some(s) = &mut w.settle {
                        if w.noticed - s.last_draw >= SAME_DRAW_MS {
                            s.draws += 1;
                        }
                        s.last_draw = w.noticed;
                    }
                    look = true;
                }
                Event::ConfigureNotify(e) if e.event == w.top => {
                    let size = (e.width, e.height);
                    if e.window == w.top && size != w.size {
                        w.size = size;
                        repaint = true;
                    } else if e.window == w.target.id && size != w.target.size {
                        repaint = true;
                    }
                }
                Event::MapNotify(e) if e.event == w.top && w.ready.is_none() => repaint = true,
                _ => {}
            }
        }
        if repaint {
            if w.ready.take().is_some() {
                self.tell(w, State::Watching); // the size changed after "ready": wait again
            }
            w.stale = None;
            self.paint(w)?;
        }
        let t = now();
        let waiting = w.stale_waited(t) || (w.covered.is_some() && w.ready.is_none());
        if repaint || look || w.stuck(t) || w.settled(t) || w.overdue(t) || waiting {
            self.check(w)?;
        }
        if w.ready.is_some() && now() - w.kicked >= KICK_MS {
            self.kick(w)?;
        }
        Ok(())
    }
}

/// Puts the old pixels back wherever the marker is still in the window. Returns the patches that
/// were changed. Call it with the server grabbed.
fn take_out(server: &Server, painted: &Painted) -> Res<[bool; PATCHES]> {
    let t = painted.target;
    let g = server.conn.get_geometry(t.id)?.reply()?;
    let (mut px, inside) = server.read(t.id, t.depth, (0, 0), t.size, (g.width, g.height))?;
    let mut changed = painted.marker.take_out(&mut px);
    for k in 0..PATCHES {
        changed[k] &= inside[k];
    }
    if changed.contains(&true) {
        server.write(t.id, t.depth, t.size, &px, &changed)?;
    }
    Ok(changed)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Swapped rows and columns here would paint and read the marker at different places.
    #[test]
    fn strip_and_patches_round_trip() {
        let patches: Patches =
            std::array::from_fn(|k| std::array::from_fn(|i| (k * 100 + i) as u32 | 0xff00_0000));
        let strip = to_strip(&patches);
        assert_eq!(strip.len(), PATCHES * PIXELS * 4);
        // Pixel 4 of the first row belongs to patch 1; the second row starts with patch 0 again.
        assert_eq!(strip[16], 100);
        assert_eq!(strip[usize::from(STRIP_W) * 4], 4);
        assert_eq!(from_strip(&strip), patches);
    }

    /// A drawing that ends later than it began must be reported with its end, and a second drawing
    /// must not count as quiet: both let the Shell show a picture from before the drawing.
    #[test]
    fn drawing_times_are_never_too_early() {
        let mut d = Drawn::at(100.0);
        d.note(130.0);
        d.note(131.0);
        d.note(131.0);
        assert_eq!(
            (d.last, d.quiet()),
            (131.0, 31.0),
            "two requests, one drawing"
        );
        d.note(132.0);
        assert_eq!((d.last, d.quiet()), (132.0, 1.0), "drawn again right after");
        d.note(110.0);
        assert_eq!(d.last, 132.0, "an old event changes nothing");
        assert_eq!(Drawn::at(5.0).quiet(), 0.0);
    }

    /// Server time has 32 bits and wraps; the Shell compares it with its own 64-bit clock.
    #[test]
    fn server_time_survives_the_wrap() {
        let wrap = 4_294_967_296.0;
        assert_eq!(server_time(1_000, 1_050.4), 1_000.0);
        assert_eq!(server_time(u32::MAX - 9, wrap + 20.0), wrap - 10.0);
        assert_eq!(server_time(5, 4.6), 4.6, "a stamp just ahead of us is now");
    }

    fn hidden_at(t: f64) -> Hidden {
        let target = Target {
            id: 7,
            at: (0, 0),
            size: (800, 560),
            depth: 24,
        };
        Hidden {
            name: 7,
            top: 7,
            size: (800, 560),
            depth: 24,
            want: (800, 560),
            damage: 9,
            target,
            painted: None,
            since: t,
            ready: None,
            drawn: Drawn::at(t),
            noticed: t,
            good: 0,
            asks: 0,
            asked: 0.0,
            settle: None,
            kicked: 0.0,
            before: None,
            stale: None,
            covered: None,
        }
    }

    /// A window that held a drawing when marked waits until the program drew nothing for 30 ms,
    /// and never longer than 100 ms after the marker was covered. A window that was empty when
    /// marked does not wait at all.
    #[test]
    fn a_resized_drawn_window_waits_for_quiet_but_not_for_ever() {
        let mut w = hidden_at(1000.0);
        w.covered = Some(1000.0);
        w.noticed = 1010.0;
        assert!(!w.still_drawing(1020.0), "empty when marked: no wait");
        w.before = Some(vec![0; 4]);
        assert!(w.still_drawing(1020.0), "drew 10 ms ago");
        assert!(!w.still_drawing(1040.0), "quiet for 30 ms");
        w.noticed = 1095.0;
        assert!(w.still_drawing(1099.0));
        assert!(!w.still_drawing(1100.0), "100 ms after it was covered");
    }

    #[test]
    fn the_wait_for_a_new_picture_ends_after_150_ms() {
        let mut w = hidden_at(1000.0);
        assert!(!w.stale_waited(5000.0), "no old picture seen");
        w.stale = Some(1000.0);
        assert!(!w.stale_waited(1149.0));
        assert!(w.stale_waited(1150.0));
    }

    /// The old-picture guard: the same picture again is caught, a change of one colour step in one
    /// pixel is a new picture (so the guard never holds a program that really drew), and at depth
    /// 24 the unused fourth byte the server may fill differently is not compared.
    #[test]
    fn same_picture_compares_colours_only_where_they_mean_something() {
        let a: Vec<u8> = (0..800 * 4).map(|i| (i % 251) as u8).collect();
        assert!(same_picture(&a, &a.clone(), 32));
        let mut one_step = a.clone();
        one_step[4 * 377 + 1] ^= 1;
        assert!(!same_picture(&a, &one_step, 32));
        assert!(!same_picture(&a, &one_step, 24));
        let mut fourth = a.clone();
        fourth[4 * 12 + 3] ^= 0xff;
        assert!(same_picture(&a, &fourth, 24));
        assert!(!same_picture(&a, &fourth, 32));
        assert!(
            !same_picture(&a, &a[4..], 24),
            "another size is another picture"
        );
    }
}
