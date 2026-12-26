<h1 align="center">spawn-at</h1>

<p align="center">
  <a href="https://github.com/harshp2008/spawn-at/releases"><img src="https://img.shields.io/github/v/release/harshp2008/spawn-at?style=flat-square&color=blue" alt="Latest Release"></a>
  <a href="https://github.com/harshp2008/spawn-at/blob/main/Cargo.toml"><img src="https://img.shields.io/badge/rust-2021%20edition-orange?style=flat-square" alt="Rust Edition"></a>
  <a href="https://github.com/harshp2008/spawn-at/blob/main/LICENSE"><img src="https://img.shields.io/badge/license-MIT-green?style=flat-square" alt="License: MIT"></a>
</p>

**Every desktop places windows differently. That's why no window tool works everywhere.**

Want to open an app at an exact spot and size? On X11 you can move anything, but you'll watch it jump. On Wayland, apps can't place themselves and there's no standard way for anyone else to do it. Each compositor has its own answer, and macOS and Windows are their own worlds.

`spawn-at` is one command and one placement model, with a driver per desktop underneath. The only driver with cloaking today is GNOME Shell, and only GNOME 46 on Wayland has been tested in earnest (GNOME 50.1 on Wayland was run once, with failures; see [Support](#support)). X11 and XWayland windows go through the same driver but keep the older, shorter wait, can still flash, and have been tried with the test window only. On GNOME Shell the window is kept invisible until it has been placed and (on Wayland) the app has had time to draw at the new size. That removes most flashes but not all of them: see [How well it works](#how-well-it-works).

<!-- TODO: demo gif: split screen. Left: sleep + xdotool script, window flashes at the default spot, then jumps. Right: spawn-at, window just appears in place. Same app, same target. -->

## Install

```bash
curl -fsSL https://raw.githubusercontent.com/harshp2008/spawn-at/main/install.sh | bash
```

This installs the latest stable release. `--version <tag>` installs a specific release and `--prerelease` takes the newest release including pre-releases (see [more install options](#more-install-options)).

Only GNOME Shell 46 on Wayland counts as tested (50.1 on Wayland was run once, with failures); see [Support](#support). On Wayland, log out and back in once so GNOME loads the extension (the installer asks last, and skips the question when the extension is unchanged and already running). On X11 the installer reloads the Shell in place and your apps stay open. On any other GNOME version the installer prints a notice first and asks before it installs (`--yes` skips the question). If spawn-at is already installed, an interactive install says where and which version and asks whether to upgrade in place (the default) or do a clean install; `--clean-install` does the clean install without asking and keeps your configuration. See [more install options](#more-install-options).

**Supported desktops:** a GNOME session. On any other Wayland desktop (KDE, Hyprland, Sway, an unknown one) the installer says so first and asks `Install anyway? [y/N]` before it downloads anything; without a terminal it stops and tells you to re-run with `--allow-unsupported`. If you go on, spawn-at only has the X11 fallback there, which may or may not work, and it needs `SPAWN_AT_BACKEND=x11` to run. Without that variable spawn-at exits with an error on such a desktop instead of silently using X11. A real X11 session on any desktop needs nothing, and Sway is available as an experimental opt-in (`SPAWN_AT_BACKEND=sway`, see [below](#sway-experimental)).

## Documentation

The user guide and the API documentation are published at <https://harshp2008.github.io/spawn-at/>. The guide covers install, concepts, every command, configuration, each environment with what was and was not tested, the known shortcomings, and the measurements. The CLI reference is generated from the binary's `--help`, and the Rust API docs from the source comments.

To build the site locally you need Node.js and npm (the major version CI uses is in `docs-site/.nvmrc`); the site is built with [Starlight](https://starlight.astro.build/), whose pinned versions are in `docs-site/package.json`:

```bash
cargo xtask docs-site        # binary, CLI reference, Starlight site, rustdoc, then the checks
# the finished site: target/docs-site/site/index.html (the API docs are under api/)
```

## The problem

| Environment | How you move a window | Catch |
| :--- | :--- | :--- |
| X11 | `xdotool`, `wmctrl` | Works, but only after the window is visible, so it flashes. |
| GNOME / Wayland | A Shell extension (JavaScript) | Apps can't position themselves. Only the compositor can. |
| Hyprland | `hyprctl` | Its own IPC and rule syntax. |
| Sway | `swaymsg` | A different IPC again. |
| KDE Plasma | KWin rules or scripts | Static rules, or KWin's own script API. |
| macOS | Accessibility API | Needs a permission grant, and Spaces get in the way. |
| Windows | Win32 calls | Works per window, but nothing places it before first paint. |

So every window tool ends up X11-only, tied to one compositor, or a pile of per-desktop scripts. Your launcher can't be portable, and your dotfiles break the day you switch desktops.

## What it looks like

The usual way to place a window:

```bash
gnome-terminal &
sleep 0.4                        # guess how long the window takes to appear
xdotool ... windowmove 1200 400 windowsize 700 450
```

The window opens in the wrong place, sits there, then jumps. On native Wayland, `xdotool` can't see it at all.

With spawn-at:

```bash
spawn-at spawn --anchor top-right --size 700 450 -m 24 gnome-terminal
```

It opens at the top-right of your workarea, 24px in from the edges, already sized. Nothing visible in between.

## Things I use it for

```bash
# Calculator popup under the mouse
spawn-at spawn --anchor cursor --pivot center --size 400 500 gnome-calculator

# Scratchpad terminal pinned to the top-right
spawn-at spawn --anchor top-right --pivot top-right --size 800 500 -m 20 alacritty

# Dashboard in the corner
spawn-at spawn --anchor bottom-right --size 600 350 -m 16 btop
```

Bind any of these to a GNOME custom shortcut and you have instant floating tools.

It also works on windows that are already open:

```bash
spawn-at transform --class org.gnome.Calculator --anchor center --size 400 500
```

<!-- TODO: demo gif: two hotkeys back to back, calculator at the cursor then a scratchpad terminal at the edge. Both appear in place, no flash. -->

## How it works

Only the compositor can place windows on Wayland, so spawn-at ships a small GNOME Shell extension and talks to it over D-Bus.

```mermaid
sequenceDiagram
    participant CLI as spawn-at
    participant Ext as GNOME extension
    participant App as your app
    CLI->>Ext: 1. Here's where the next window goes
    CLI->>App: 2. Launch it
    App->>Ext: 3. Window created
    Ext->>Ext: 4. Hide it (opacity 0)
    Ext->>Ext: 5. Resize, wait for the app to finish drawing, position
    Ext->>App: 6. Reveal
```

Three details do most of the work:

- **Registered before launch.** The extension already knows what to do when the window appears, so there's no race between the window existing and us finding out about it.
- **It waits for the app, not just the compositor.** Resizing a frame doesn't mean the app has drawn into it. On GNOME 46 Wayland the extension waits until the app has answered the size request (default cap 250 ms, hard limit 1500 ms) before revealing. XWayland and X11 windows, and the legacy GNOME 42-44 extension, still use the old rule: a 30 ms quiet period, 120 ms minimum, 1500 ms hard cap.
- **A window never stays invisible.** Registrations expire after 15 seconds (1.2s for wildcard matches), unmatched windows are revealed immediately, and errors during placement restore opacity. If something goes wrong you get a normally placed window, not a ghost.

<details>
<summary>More internals</summary>

- **GNOME Terminal quirk.** GTK3/libvte terminals don't lay out their character grid until they get a keyboard focus change. The extension detects libvte via `/proc/<pid>/maps` and pulses focus while the window is still hidden. Other toolkits skip this.
- **Late resizes.** Right before the reveal, a resize that arrived late is corrected by re-anchoring, in up to two frame passes (GNOME 46 extension; the legacy 42-44 extension checks once). After the reveal the extension keeps a listener on the window's size changes: when the app resizes itself (font loading, client-side decorations) and the anchored position moves, the frame is moved back. The listener is dropped when the window closes, or one second after the last correction if the size then stays quiet. It does nothing while the window is maximized or fullscreen or while you are dragging it. A window that never needed a correction keeps the listener until it closes.
- **Concurrent spawns.** Requests go through a queue, so two hotkeys pressed together don't interleave their configure events.
- **Layout math.** Anchors, pivots, margins and clamping live in `spawn-at-core`, pure Rust with no display server dependency. Session type comes from `loginctl`, not `$XDG_SESSION_TYPE`.
- **Minimum-size handling.** An observation from development, not a tested guarantee (no document in this repo records it): GTK3 apps that end up larger than the requested size needed their own handling, and the first fix broke GTK4 apps. The documented minimum-size evidence is for the test window and for gnome-text-editor, zenity and firefox: see [docs/TEST_PLAN.md](docs/TEST_PLAN.md) sections 6.2 to 6.4.
</details>

## One CLI, a driver per desktop

The geometry model (10 anchors, 5 pivots, margins, workarea clamping) is shared. A driver only has to answer: where are the screens, where is the cursor, and how do I place and reveal a window.

The sequence on GNOME is the diagram under [How it works](#how-it-works).

Wayland is the worst case: no client-side placement, no global window API, and the compositor has to do everything. If one command can place a window with few or no flashes there, the same model should carry to the easier platforms.

## How well it works

Measured on one machine (GNOME 46, Wayland, one monitor, the project's own test window, not real apps) with a development build on top of commit `acccca8` (14 Oct 2026, the v0.2.0-beta series), same login, runs alternating between the old rule and the new one. A later version may change these numbers:

- **Far fewer flashes in our measurements on GNOME 46 Wayland.** Under heavy CPU load (22 busy threads), the old rule flashed in 26 of 40 runs and the ready-wait in 0 of 40, judged by wire time. Idle, neither flashed in 20 runs.
- **Wire time is the optimistic bound.** A "flash" here means the window was revealed before the app's first commit at its final size, read from the Wayland protocol. It says nothing about what a compositor frame actually showed.
- **No screen capture was done for these Wayland numbers.** Nobody measured pixels on screen.
- **Cost:** under load the window is hidden longer. The median was 45.3 ms (old rule) against 66.8 ms (new) in one measurement and 48.9 against 56.2 ms in a second one, so it varies between runs; idle there is no difference. In the second measurement 1 of 40 idle runs with the new rule hit the 250 ms cap (the app answered late); the cause is unknown.
- **XWayland, X11 and GNOME 42-44 still use the old rule** in v0.2.4 and on `main`, and flash. For XWayland there are now numbers with real apps, see [X11/XWayland](#x11xwayland-measured-flashes-and-an-experimental-fix) below.
- **An app already at its minimum size** (so it cannot answer a resize) makes the ready-wait run for the full `wait.cap_ms` (about +230 ms in our test). The same goes for an app that never answers (a hung one).

The numbers and method are on the [Findings](https://harshp2008.github.io/spawn-at/findings/) page of the documentation site (the measurements are in [docs/TEST_LOG.md](docs/TEST_LOG.md) sections 6.23 and 6.30).

## Settings

`spawn-at config` shows and changes a few behaviours. Nothing needs to be set: with no config file and no flags `spawn-at` behaves exactly as before.

| Key | Default | Allowed | What it does |
| :--- | :--- | :--- | :--- |
| `wait.cap_ms` | not sent (the extension's own default: 250 ms from this release, 150 ms before) | whole milliseconds, 1 to 1500 | The longest the extension waits for an app to answer a size request before it shows the window anyway. |
| `wait.strategy` | `auto` | `auto`, `legacy`, `ready-wait` | Which rule waits for the resized window. `auto` lets the extension choose; `legacy` is the original 30 ms quiet rule; `ready-wait` is the newer wait on GNOME Wayland. |
| `wait.x11_settle_ms` | 0 (off) | whole milliseconds, 0 to 500 | After 0.2.4, not in a release yet. A fixed extra wait for XWayland and X11 windows that `spawn` resizes, so the app has drawn before the window is shown. Native Wayland windows never wait; `wait.strategy legacy` turns it off too. |
| `spawn.window_timeout_ms` | 2000 | whole milliseconds, 200 to 60000 | How long `spawn` waits for the new window to appear before it warns that it did not (applies to the extension's claim and again to the fallback poll). |

```sh
spawn-at config                        # every setting, its value, and where the value comes from
spawn-at config set wait.cap_ms 400
spawn-at config get wait.cap_ms
spawn-at config unset wait.cap_ms      # back to the default
spawn-at config path                   # the file: $XDG_CONFIG_HOME/spawn-at/config.toml, or ~/.config/spawn-at/config.toml
spawn-at config reset                  # remove all of the settings above (update preferences and other keys stay)
```

A value on the command line beats the file, and the file beats the default; `show` names the source of each value (`default`, `file` or `flag`). A setting that is not set sends nothing to the extension. An unknown key in the file is a warning, a file that is not valid TOML is one warning with the line number, and in both cases `spawn` carries on with the defaults. Setting a key rewrites the file without comments. Set `SPAWN_AT_CONFIG=<path>` to use a different file (a path that does not exist means "no config").

**On a slow or busy machine:**
- Windows that still appear at the wrong size or jump just after they appear: raise `wait.cap_ms` (try 400). A longer cap costs nothing when the app answers in time; it only delays the window for an app that never answers. An app that is already at its minimum size is such an app: it costs the full cap on every spawn.
- `WARNING: ... did not appear within 2s` for a heavy app (a browser or an Electron app starting cold): raise `spawn.window_timeout_ms` (try 8000).
- To compare with the pre-0.2 behaviour: `spawn-at config set wait.strategy legacy`.
- XWayland or X11 windows that flash black or see-through when they appear: `spawn-at config set wait.x11_settle_ms 60`. Each such window then appears 60 ms later. `spawn-at config unset wait.x11_settle_ms` turns it off.

## Support

**Status of v0.2.4.** Only one configuration has been tested: GNOME Shell 46 on Wayland, on one machine with one monitor. GNOME Shell 50.1 on Wayland was run once for the 0.2.4 work and 9 of its 36 required cases failed, so it counts as partly tested (see the table). Sway is experimental and was run only against a private headless Sway 1.9 with the project's test window. X11 and the legacy GNOME 42-44 extension have not been thoroughly tested, and everything marked untested below may not work. Prebuilt binaries are published for Linux x86_64 only; Windows and macOS builds are compile-checked in CI and have never been run. Not verified anywhere: GNOME versions other than 46 (50.1 only partly, see the table), real Sway sessions and Sway versions other than 1.9, X11 or XWayland with real applications, more than two outputs and output scales other than 1 and 2 (on Sway), and removal at system scope. The behaviours that may surprise you are listed under [Known limits](https://harshp2008.github.io/spawn-at/known-limits/). Bug reports are welcome: [issues](https://github.com/harshp2008/spawn-at/issues).

| Environment | Status |
| :--- | :--- |
| GNOME 46, Wayland session | **Tested** |
| GNOME 46, X11 session | Partly tested (the test fixture only, no real apps) |
| XWayland windows (X11 apps on a Wayland session) | Uses the old rule, so it flashes: with real apps in a private GNOME Shell 50.1, Chrome's first start flashed in 40 of 40 runs (main `b6dd398`, 25 Dec 2026). An experimental fix is on a branch, see [below](#x11xwayland-measured-flashes-and-an-experimental-fix) |
| GNOME 42, 43, 44 (the legacy extension) | **Untested**: never run on a real GNOME 42-44, it may not work at all |
| GNOME 50 (run on 50.1, Ubuntu 26.04), Wayland session | **Partly tested, with failures.** One run of the `release-gate` cases on a clean build (`c2437c7`, one monitor, the test window only): of 36 required cases 16 passed, 9 failed, 4 were skipped and 7 await a human verdict. All 9 failures are "request below the minimum size" cases: a window asked to be 300x200 with a 300x200 minimum came out 300x300. The 4 skipped cloak cases are limited to Shell 42-48 by their spec. So 50.1 is **not** listed as tested. The maintainer also did a full install and one login on 50.1 and ran the stale-arm checks with a real app on 2026-10-21; those were not part of this run |
| GNOME 45, 47, 48, 49 and 51+ | Untested (the extension's metadata lists 45 to 50, but only 46 has been run in earnest) |
| Multi-monitor, fractional scaling | Untested |
| Real GTK apps | A few runs each, Wayland only: gnome-text-editor and nautilus (GTK4), gnome-terminal, zenity and firefox (snap), which we believe are GTK3 (the toolkit version was not checked). Firefox flashed in 6 of 6 runs under the old rule ([experiment 6.12](https://harshp2008.github.io/spawn-at/experiments/6-12-why-revealed-at-pre-resize-size/)). Chrome was never matched |
| Qt and Electron apps | Wayland: untested. XWayland: Qt 5, Qt 6 and VS Code measured in a private GNOME Shell only, see [below](#x11xwayland-measured-flashes-and-an-experimental-fix) |
| Other X11 desktops | Experimental native driver, untested. No cloaking, so you'll see the flash. |
| Sway (**experimental**, opt-in with `SPAWN_AT_BACKEND=sway`, see [below](#sway-experimental)) | Run only against a private headless Sway 1.9 with the test window: no real Sway session, no real apps, and a window can flash once |
| Hyprland, KDE, macOS, Windows | Not implemented |

On a GNOME version or session that is untested or only partly tested (the table above) the installer prints a notice saying what was and was not run, before it installs anything, and asks you to confirm; in a headless or non-interactive run it prints the notice and goes on. Apps that refuse a requested size can still end up larger than you asked for, but they're positioned using their final size, so anchors land correctly.

### X11/XWayland: measured flashes, and an experimental fix

Measured with in-compositor capture (GNOME's own picture of each window, frame by frame) in a private headless GNOME Shell 50.1 on one laptop, XWayland 24.1.10, 25 Dec 2026. Not in a live session and not on the real screen; a re-test on the real screen is planned. A later version may change every number here.

- **The released X11 rule flashes.** With `main` at `b6dd398` (the same X11 behaviour as v0.2.4: the old 30 ms rule), real X11 apps showed an empty, black, half-drawn or old picture in most runs: Chrome first start 40 of 40, Chrome already running 30 of 40, VS Code 39 of 40, Qt 6 37 of 40, image viewer 21 of 40, text editor with one window open 17 of 40, calculator 31 of 80, ffplay 15 of 40 (an undrawn title bar). So zero flicker on X11 does **not** hold for any released version.
- **An experimental fix, not released:** a faint marker painted into the hidden window, so spawn-at can tell when the app has really drawn (setting `wait.x11_marker`, commit `7eaf862` on the branch `feat/x11-marker-gate`, off by default, not merged). With it: no empty, black or see-through frame in 1160 runs; Chrome's first start, the text editor, the image viewer and black or clear terminals showed no flash. **Not fixed:** Qt showed one frame laid out for another window size in 50 of 160 (Qt 5) and 30 of 160 (Qt 6) runs, and VS Code (9 of 40) and Chrome already running (1 of 40) showed their window buttons one or two frames late. Windows appear later: about 11 to 26 ms for most apps, 186 ms for Chrome's first start.
- **On a busy laptop** (Chrome with animated tabs, a text window, the file manager, a video, busy loops and 1 GiB held; load average median 6.6 on 8 threads): the released rule flashed in 20 of 20 runs for Chrome, VS Code, the image viewer and both Qt apps, and in 19 of 20 for a clear kitty. The marker build flashed in 0 of 20 for every app except Qt (13 of 20 Qt 5, 11 of 20 Qt 6), and Chrome's first window appeared 437 ms later than without it. With the default `spawn.window_timeout_ms` of 2000 ms, VS Code's window came too late under this load and was not placed.
- **A GNOME Shell crash in v0.2.4, fixed on a branch:** if an X11 window closes while spawn-at still hides it, the extension moved it anyway, and GNOME Shell 50.1 then stops (you are logged out). In a private GNOME Shell 50.1 this happened in 33 of 40 runs on a busy laptop, for a window that closed 50 or 100 ms after it appeared, and in 0 of 198 runs on an idle one. The fix (branch `fix/x11-longhold-crash`, draft pull request, not merged) stops the placement when the window is gone: 0 of 40 on the same busy laptop. Record: [6.56](https://harshp2008.github.io/spawn-at/experiments/6-56-x11-longhold-crash/) (page not on the site yet).
- How the checks work, what they cannot see and how we proved they catch flashes (and, run by run on 26 Dec, how often they were wrong: 25 of 1600 runs, [record 6.57](https://harshp2008.github.io/spawn-at/experiments/6-57-flash-detector-check/)): [How we look for flashes](https://harshp2008.github.io/spawn-at/project/flash-detection/) ([docs/FLASH_DETECTION.md](docs/FLASH_DETECTION.md)). The marker itself: experiment record [6.55](https://harshp2008.github.io/spawn-at/experiments/6-55-x11-marker/). Earlier X11 attempts that did not work (the X sync counter, an `LD_PRELOAD` shim, a pixel helper): records 6.23 to 6.35 and 6.52 to 6.53, and [docs/DESIGN_READY_WAIT.md](docs/DESIGN_READY_WAIT.md) sections 12 to 15.

## Sway (experimental)

An opt-in backend for [Sway](https://swaywm.org/) that talks to its IPC socket. It is **never chosen automatically**: a Sway session without the variable below gets an "unsupported desktop" error (`SPAWN_AT_BACKEND=x11` opts in to the X11 driver there). Nothing needs installing; `spawn-at install` has nothing to do for it.

```bash
# inside a Sway session ($SWAYSOCK is set by Sway)
SPAWN_AT_BACKEND=sway spawn-at spawn --anchor top-right -m 24 --size 600 400 -- foot
# in the Sway config
bindsym $mod+Shift+Return exec env SPAWN_AT_BACKEND=sway spawn-at spawn --anchor center -- foot
```

If `SPAWN_AT_BACKEND=sway` is set and `$SWAYSOCK` is missing, empty or not a Sway socket, spawn-at stops with an error that names `$SWAYSOCK`; it does not fall back to X11.

What works: `spawn` with anchors, margins, `--size` and `--monitor <index>` (the default work area; `--area screen` and `unbounded` were not tried); `query layout`, `query windows`, `transform`, `close`, `focus`. Windows are made floating and placed with the same layout math as on GNOME. `--size` is the size of the whole window including its border and title bar, as on GNOME; a window cannot be made smaller than Sway lets it (75x50 for a floating window in the one setup tried), and then it is placed using the size it ended up with.

What is different or missing:
- **It can flash.** Sway has no way to keep a new window invisible until it is placed, so the window may show for one frame at its tiled position first. That has not been measured.
- `--anchor cursor` and `--monitor cursor` do not work: Sway has no pointer query, so `spawn` places the window as if the pointer were at (0, 0) and does not report an error (`src/commands/spawn.rs`). `query pointer`, `maximize`, `minimize`, `restore` and `defocus` are not supported and exit 1 with a "does not support this feature" error. `--monitor` counts outputs in the order Sway lists them; monitor 0 is reported as primary because Sway has none.
- A window is matched to the launched process by pid, then by parent process, then by app id. If none shows up within 5 seconds spawn-at warns that the application was started but not placed, and moves nothing else. `spawn` exits 0 in that case.
- i3 is not supported.

Tested: a private headless Sway 1.9 and the repo's own test window, with `scripts/sway-live.sh` (one output, then a scale-2 output with a bar plus a second output). Not tested: a real Sway session, real applications, XWayland windows, any other Sway version, frame timing. Design and measurements: [docs/DESIGN_SWAY.md](docs/DESIGN_SWAY.md).

## Roadmap

**Done in v0.2.0:** the code is restructured for other platforms, there is an experimental, opt-in Sway backend, and a non-GNOME Wayland session is an error instead of a silent fall back to X11. None of this changes GNOME placement behavior. **Next:** groundwork for other platforms is still to come. No dates and no promises: other compositors (Hyprland, KDE) are not implemented, Sway is experimental and opt-in, and support only gets claimed for an environment once its live test suite passes there. Ideas for choosing the wait method per app are in [docs/DESIGN_READY_WAIT.md](docs/DESIGN_READY_WAIT.md) section 15; they need real-app testing that has not been done.

## More install options

```bash
# Pin a version
curl -fsSL https://raw.githubusercontent.com/harshp2008/spawn-at/main/install.sh | bash -s -- --version v0.2.4

# Newest release including pre-releases
curl -fsSL https://raw.githubusercontent.com/harshp2008/spawn-at/main/install.sh | bash -s -- --prerelease

# Skip the confirmation shown on an untested GNOME version (the notice is still printed)
curl -fsSL https://raw.githubusercontent.com/harshp2008/spawn-at/main/install.sh | bash -s -- --yes

# Remove an existing install (binary, extension, login update check) first, without asking; your config file is kept (an install in a terminal asks for and writes the [update] choices; one without a terminal keeps the keys the file has)
curl -fsSL https://raw.githubusercontent.com/harshp2008/spawn-at/main/install.sh | bash -s -- --clean-install

# Headless
curl -fsSL https://raw.githubusercontent.com/harshp2008/spawn-at/main/install.sh | bash -s -- --headless --scope user

# From source
git clone https://github.com/harshp2008/spawn-at.git && cd spawn-at
cargo build --release && ./target/release/spawn-at install
```

## Contributing a backend

Compositors sit behind the `CompositorBackend` trait in [`src/platform/mod.rs`](src/platform/mod.rs). The core of it:

```rust
#[async_trait::async_trait]
pub trait CompositorBackend: Driver + Send + Sync {
    fn name(&self) -> &'static str;  // required, no default
    fn resolve_id(&self, command: &[String], explicit_class: Option<&str>) -> String;  // required, no default
    async fn get_cursor_position(&self) -> Result<(i32, i32), DriverError>;  // has a default
    async fn get_workareas(&self) -> Result<Vec<Rect>, DriverError>;  // has a default
    async fn transform_window(&self, target_id: &str, params: PlacementParams, current_w: u32, current_h: u32) -> Result<(), DriverError>;  // has a default
    // ...plus focus, state, query and post_spawn methods, all with defaults
}
```

The required methods are `name`, `resolve_id` and `Driver::arm` (from `spawn-at-core`). Every other method has a default, and most defaults report the operation as unsupported, so a backend overrides only what it can do.

Add a module under `src/platform/linux/` and register it in `LinuxBackend::bootstrap()`.

<details>
<summary><strong>CLI reference</strong></summary>

Run `spawn-at --help` or `spawn-at <command> --help` for the full list.

| Command | Description |
| :--- | :--- |
| `spawn <cmd...>` | Pre-arm geometry and launch a new app (`--json` outputs single structured result object on stdout). |
| `transform` | Reposition and resize an already-open window. |
| `focus` / `defocus` | Raise a window, or give focus away (`--to-desktop`, `--to-window <ID>`). |
| `maximize` / `minimize` / `restore` | Change window state. |
| `close` | Request graceful closure of a target window. |
| `query layout\|pointer\|windows` | Print monitors, cursor position, or open windows (`query windows` reports `GEOMETRY` in global screen coordinates, and a maximized window sits at the work area's origin). `--json` on layout and windows. |
| `install` / `uninstall` | Manage the binary and the GNOME Shell extension. |
| `update` | Check for or apply releases (`--check`, `--channel stable\|beta`, `--force`). `beta` also offers pre-releases; `all` is a deprecated alias of `beta`. |

| Group | Flag | Description |
| :--- | :--- | :--- |
| **Reference area** | `--area` | `workarea` (default), `screen`, or `unbounded`. Sets the reference boundary and coordinate space for positions, anchors, margins, and clamping. |
| | `--monitor` | Monitor index, `cursor`, or `primary` (default). |
| **Anchor and pivot** | `--anchor` | `center`, `top-left`, `top-right`, `bottom-left`, `bottom-right`, `top`, `bottom`, `left`, `right`, `cursor` (cursor defaults to `top-left` pivot). |
| | `--pivot` | Which point of the window sits on the anchor: `center`, `top-left`, `top-right`, `bottom-left`, `bottom-right`. |
| **Position and size** | `-p, --pos <X> <Y>` / `-o, --offset <X> <Y>` | Absolute position in pixels within the chosen area, or offset from anchor when `--anchor` is specified (aliases for the same option). |
| | `-s, --size <W> <H>` | Window size in pixels. |
| **Bounds** | `--clamp <true\|false>` | Keeps the window inside the chosen area minus the margin (default true; rejected with `--area unbounded`). |
| | `-m, --margin <PX>` | Universal margin in pixels (default 16; rejected with `--area unbounded`). |
| | `--mt`, `--mb`, `--ml`, `--mr` | Per-side margins. |
| **Behavior** | `--focus` / `--no-focus` / `--defocus` | Control focus after the action on `transform`, `maximize` and `restore`. On `spawn` they are accepted but currently have no effect: the spawn path never reads them. |
| | `--json` | Output single structured JSON object on stdout (`spawn`, `query layout`, `query windows`). Diagnostics stay on stderr. |
| | `--no-wait` | Exit without waiting for the compositor. |
| **Target & command** | `--id` / `-c, --class` / `-t, --title` / `--pid` / `--focused` | Pick which window to act on (`--id` matches exact numeric ID from `query windows`). |
| | `<COMMAND>...` | Command to spawn along with any trailing flags/arguments. |

### Coordinate Model

`--area` sets the coordinate space; `--anchor` / `--pivot` choose the reference point; `-p` / `-o` is the offset/position; `--clamp`, `-m`, and `--mt`/`--mb`/`--ml`/`--mr` bound the result.

- **`--area workarea` (default)**: The usable work area of the target monitor (excluding top bar, docks, panels). `-p` / `-o` is relative to that area's raw top-left corner `(wa.x, wa.y)`. Clamped inside the work area minus margins.
- **`--area screen`**: The full physical rectangle of the target monitor `(screen.x, screen.y)`. `-p` / `-o` is relative to that monitor's raw top-left corner. Clamped inside the screen rectangle minus margins.
- **`--area unbounded`**: The global desktop layout across all monitors (the exact same coordinate space as `GEOMETRY` in `query windows`). `-p` / `-o` are absolute global coordinates. No margin, no border, and no clamp.
  - Allowed with `unbounded`: `-p` / `-o`, `--pivot`, `--size`, `--anchor cursor`.
  - Rejected with a clear error: any other `--anchor`, `--clamp`, `-m` / `--mt` / `--mb` / `--ml` / `--mr`, `--monitor`.
  - Windows straddling monitors are allowed by Mutter; `spawn-at` prints an `INFO` diagnostic naming the straddled monitors without modifying coordinates.

#### Concrete Examples

Assuming a display with screen `1920x1080@(0,0)`, work area `1920x1040@(0,40)` (top bar height 40px), and default margin 16:
- `spawn-at spawn -p 700 300 app` &rarr; screen `(700, 340)` (offset relative to work area top-left `(0, 40)`).
- `spawn-at spawn --area screen -p 700 300 app` &rarr; screen `(700, 300)` (offset relative to screen top-left `(0, 0)`).
- `spawn-at spawn --area unbounded -p 700 300 app` &rarr; screen `(700, 300)` (absolute desktop coordinate).
- `spawn-at spawn -p 0 0 app` &rarr; screen `(16, 56)` (requested `(0, 0)` in work area; clamped to margin `16px` &rarr; `(0+16, 40+16)`).

#### `-p` vs Anchors

- **Without `--anchor`**: The reference point is the area's **raw top-left corner** (no margin added to the requested position). Margins still define the clamping boundary. Default pivot is `top-left`.
- **With `--anchor`**: Anchor points include margins (e.g. `top-left` anchor is positioned at `(wa.x + ml, wa.y + mt)`). `-p` / `-o` acts as an offset from that anchored reference point.
- **`--pivot`**: Defines which point of the window aligns with the target position or anchor (`top-left`, `top-right`, `bottom-left`, `bottom-right`, `center`).

Centering and rounding rule: Centering along an axis is computed as `origin + floor((area_size - window_size) / 2)`. An odd remainder puts the extra pixel on the right/bottom.

Placement defaults: A window moves only when requested.
- Neither `--anchor` nor `-p`/`-o` given: no move instruction is sent. With `--size` alone: resize only (on transform the window keeps its top-left; on spawn the app opens where it opens, resized).
- `-p` / `-o` without `--anchor`: position relative to the reference area; pivot defaults to `top-left`.
- `-p` / `-o` with `--anchor`: offset from the anchor point.
- `--pivot` without `--anchor` and without `-p`/`-o` on `transform`: resize around that point of the window (center keeps center fixed, bottom-right keeps that corner fixed); no move otherwise.
- Default pivots: When `--pivot` is omitted, each anchor defaults to its matching alignment point (`center` -> `center`, `top` -> top-center, `bottom` -> bottom-center, `left` -> left-center, `right` -> right-center, corners -> matching corner, `cursor` -> `top-left`).
- Clamping applies by default after any move or resize (if the result leaves the area, clamped inside with an INFO note; `--clamp false` disables).

Margins and centering: Edge and center anchors center along their axis relative to the **whole reference area** (not the margin-inset area). Directional margins (`--mt`, `--mb`, `--ml`, `--mr`) offset the anchored boundary edge. Clamping subsequently enforces all directional margins if the window dimensions exceed the available inset bounds.

</details>

## License

MIT. See [LICENSE](LICENSE).
