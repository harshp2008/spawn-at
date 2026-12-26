---
title: "X11 and XWayland"
---

**Status: fallback only, experimental, untested with real applications.** Two different things share
this name, and they behave differently.

## 1. XWayland and X11 windows on a GNOME Wayland session

The GNOME extension handles them like any window, but it keeps the older, shorter wait: a 30 ms
quiet period, a 120 ms minimum, a 1500 ms hard cap. The newer ready-wait is native-Wayland only.

After 0.2.4 (not in a release yet) the modern extension adds a texture gate for such a window when
it has a size request: it stays hidden until the size of its surface texture equals the size of its
buffer rect, or for 250 ms (`wait.cap_ms` changes the 250, `wait.strategy legacy` turns the gate off).
Each gated window logs `X11_GATE_START` and `X11_GATE_RESOLVED reason=texture-matched|cap|unreadable`.
In a private headless GNOME 46 Shell the gate removed the old-size frame of eog, gnome-text-editor and
gnome-calculator (0 or 1 of 20 runs per size, from 10 to 20 of 20 at the larger sizes). It cannot see
a frame of the right size that has nothing painted in it. Those still happen: gnome-text-editor in 5
of 100 gated runs, gnome-calculator in 5 of 40, Qt Assistant in 3 of 4 and Chrome in 2 of 4 in a later
session (04 and 05 findings; counts and conditions on [Known shortcomings](/spawn-at/shortcomings/)).
The gate is not useless for Chrome: it reached the texture match in 20 of 20 runs, and the blank frame
is what remains. The added hidden time and what was not run are there too. Windows can still flash; no
live session or real Xorg session was used.

### The X11 marker (experimental)

`spawn-at config set wait.x11_marker true` turns on a second, stronger check. It is off by default, not
in a release yet, and needs GNOME 45 or newer.

An XWayland window exists before its program has drawn it, and an empty window looks the same as one
that was drawn black or clear. So size and content cannot tell whether the program is done. With
the marker on, `spawn-at` paints a faint pattern into 45 small spots of the window while it is still
hidden. When the program has painted over the spots, it has drawn, also if it drew plain black. The
rest of the pattern is then taken out and the window is shown. The pattern differs from the empty window
by at most 1 of 255 per colour, so you could not see it even if a trace of it stayed.

- The window stays hidden for at most 2 seconds, then it is shown as it is.
- If the marker cannot be used (no answer within 150 ms), the texture gate above decides.
- It does nothing for native Wayland windows, windows without a size request, `--no-wait`, and GNOME 42
  to 44.
- The window appears later than without it, because `spawn-at` waits for the program: 4 to 14 ms more for the
  text editor and the calculator, 12 ms for Chrome when it is running already, 183 ms for its first start.
- Measured in a private test session on GNOME 50.1 only, not in a normal desktop session: runs that showed an empty
  frame went from 206 of 400 to 1 of 400 over nine setups. The one that was left was a Qt 6 program.
- Known gap, now closed on an idle laptop (work in progress on the branch `spawn-at-zero-flash`, record 6.60):
  a program's first drawing after the resize can still be laid out for the old size, even when the window was
  empty. Qt redraws its dock panels later, and VS Code sends its old frame cut down. The marker now also waits
  until the picture fits the window's declared shape (Chromium and Electron: rounded corners that are see-through),
  or, for windows that declare no shape (Qt, Xt), until the program has stopped drawing for 40 ms. On an idle
  laptop, frames laid out for another size went from 25 of 480 runs (Qt 5 5 of 40, Qt 6 17 of 40, VS Code 3 of
  40) to 0 of 480, over 12 apps with 40 runs each. The price: Qt windows appear about 45 to 49 ms later, eog 19 ms,
  VS Code 10 ms, Chrome 6 to 8 ms, the others 0 to 6 ms. An earlier measurement on this page said Qt 5 showed its
  old layout in 2 of 38 runs; record 6.55 later found 50 of 160 for Qt 5 and 34 of 160 for Qt 6, and the base of
  this run 5 of 40 and 17 of 40.
- What the test still counts: programs that change their own content just after their first picture. Qt
  Assistant moved one row of its contents tree in 1 of 40 runs, and the calculator drew its caret and focus ring in
  2 of 80. These are not frames for another size.
- Chrome's first start: its content appears at the same moment with the marker as without it. The time the window
  waits is Chrome drawing its first frame. What the marker removes is the empty window that was shown at about 49 ms.

## 2. The native X11 driver

A separate backend (`src/platform/linux/x11/`) that talks to the X server with EWMH atoms
(`_NET_CLIENT_LIST`, `_NET_WM_PID`, `_NET_WORKAREA`, `_NET_MOVERESIZE_WINDOW`, `_NET_WM_STATE`) and
XRandR (`src/platform/linux/x11/atoms.rs` and `session.rs`; the other files there are `mod.rs`,
`interception.rs` and `tests.rs`). It needs no helper to install (`needs_helper: false` in
`x11/mod.rs`). Because it uses EWMH it presumably needs a window manager that supports EWMH; no
window manager other than GNOME's was tried. It has no cloak: placement happens after the window is mapped, so the window can show at its default place
and then move.

It is used when:

- you are in a real X11 session, on any desktop, with nothing set;
- you set `SPAWN_AT_BACKEND=x11`, which forces it, including on a non-GNOME Wayland session, where it
  sees XWayland windows only and "may or may not work";
- a GNOME session's D-Bus connection fails: it falls back to the X11 backend.

On a non-GNOME Wayland session without `SPAWN_AT_BACKEND`, spawn-at exits with an error instead; see
[Unsupported desktops](/spawn-at/environments/unsupported-desktops/).

### How well it is tested

- GNOME on X11: partly, with the test window only.
- The X11 backend has 8 unit tests (token generation, rectangle arithmetic, clamping). **No test
  talks to an X server.** The tests named "supported on X11" for `transform`, `focus`, `maximize`
  and `close` call the real X11 backend but check only that an error message lacks a phrase; without
  an X server they pass on a connection error.
- No tests at all for the X11 backend's `query layout`, `query windows`, `query pointer`, `defocus`,
  `minimize` and `restore`.

## What was tried to make X11 flicker-free

The question was how to tell that an X11 client has painted at its new size. Between 2026-10-13 and
2026-10-14 several signals were measured on the project's test window (160 runs idle and under
load for the first table). Nothing from this ships.

| Candidate | Result | Why it fails |
| :--- | :--- | :--- |
| First `damaged` after `set_size` | Before the client's final paint in 59 of 80 runs | It comes about 5 ms after `set_size` when idle and tracks the shell, not the client (the exact cause is a hypothesis in the source) |
| `first-frame` | One per run, before the client's resize and paint in 80 of 80 runs | It is a map event |
| Actor size, buffer rect | Equal the frame size in 351 of 351 lines | They are the window manager's size, set at once |
| Texture size | Equals the target at the first `damaged` in 80 of 80 runs, up to 359 ms before the client painted under load | Same moment as the first `damaged` |
| Hold the cloak, wait for a second `damaged` | Not usable (160 runs) | The second one arrives about 30 ms after `set_size` whatever the client does |
| Resize before the map, reveal on `first-frame` | Not usable | `first-frame` arrived 205 to 300 ms before a loaded app painted |
| Window ping | No API exposes the reply | `Meta.Window.check_alive` has no reply signal |
| Pixel probe (read pixels from the window texture) | Read a blank buffer, then the fixture's colour, in 3 smoke runs | In the first batch `get_image` returned a NULL surface, GJS aborted on it and **GNOME Shell crashed** (signal 5, `TEST_LOG.md` 6.29). It was removed. No batch data exists |
| Screen-capture rig | Not built | No local consumer could attach to the Mutter ScreenCast stream, and the portal needs a user prompt |

Two later leads, both only on our own GTK4 test client on one machine:

- **X sync counter** (`_NET_WM_SYNC_REQUEST_COUNTER`, `TEST_LOG.md` 6.33): the extended counter
  stepped a few ms after the client's final paint in 100 of 100 runs. The basic counter never moved
  in that client (Mutter did not send it a sync request); a client with only a basic counter, which
  the survey in `DESIGN_READY_WAIT.md` section 3.2 found in Chromium and two Electron apps, was not
  tested. That survey's table has 10 windows: 3 (GTK4) with two counters, 3 (Chromium and Electron)
  with one, and 4 (the test window, xterm, xclock, xcalc) that do not advertise sync. `TEST_LOG.md`
  6.31 sums the same survey up as "6 of 9", which does not match the 10 rows. Only the two-counter
  kind showed a usable signal. A sync request that spawn-at sent itself was
  negative at the timing tried (6.34).
- **`LD_PRELOAD` geometry shim** (`TEST_LOG.md` 6.35): windows were born at the target size in 80 of
  80 runs with the shim, and loaded flashes were 0 of 40 against 36 of 40 without it. It covers no
  xcb client, does not exempt override-redirect windows, left popups untested, and reveals later:
  10 of 40 idle runs took more than 30 ms from cloak to reveal (none of 40 without the shim). The
  log read for one such run puts the delay in the one-frame wait before the reveal, and the log marks
  the reason as a hypothesis. It carries the security and compatibility cost of injecting a library
  into applications. It is not recommended to ship.

The code for the failed experiments is not in the current tree. It was removed by later commits but
is still in the git history of `main`, up to the commit `673e6f2` (2026-10-14): that commit is an
ancestor of `origin/main`, and the removed files such as `assets/gnome/modern/x11_probe.js` and
`x11_premap.js` appear as deletions in `git diff 673e6f2 origin/main -- assets`.

### Future work, not a plan

The design notes sketch choosing a method per application type and falling back to the old rule:
native Wayland uses the ready-wait; GTK4 on X11 reads the sync counter; applications with a size or
position launch option get it on the command line; the geometry shim only as an opt-in; everything
else keeps the old rule. Nothing of it is implemented, and none of it has been tested on real
applications. The proposed order starts with testing real apps, then opt-in native-Wayland launch
variables for apps that can run on Wayland.

## Limits of the flicker measurement

- Nothing captures pixels. "Flash" is computed from the client's own paint time against the
  extension's reveal time, with a stated clock uncertainty of 1.5 to 3.0 ms.
- On X11 the reveal comes before the client paints by construction: 19 of 20 recorded X11 runs were
  flagged, all as "possible" (leads 3.1 to 15.1 ms, `TEST_LOG.md` 6.16). On XWayland the same test
  window flashed in 1 of 10 runs in the baseline login (6.17) and in 9 of 10 and 10 of 10 runs in
  two batches of a later login (6.18, around line 742); the legacy path was unchanged by diff. The
  log's explanation (an earlier reveal in the later login) is a hypothesis, and it concludes that
  XWayland should be treated as flashing on that machine. So "possible" is not a noise floor there.
- The "possible" probability assumes the reveal lands at a random point of the frame; the code
  itself calls that a hypothesis.
- None of it is measured for Sway or the native X11 backend: it needs the GNOME extension's clock.

## Sources

- `README.md` ("Support", "X11/XWayland windows can still flash empty by default")
- `docs/DESIGN_READY_WAIT.md`, sections 12 to 15 (the candidate table, the status after 6.31 to 6.35, the future direction)
- `docs/TEST_LOG.md`, sections 6.16 to 6.18 (flash counts on X11 and XWayland), 6.23 to 6.35 (the experiments; 6.29 for the crash, 6.33 and 6.34 for the sync counter, 6.35 for the shim)
- `docs/DESIGN_PLATFORMS.md`, sections 3 (Leak 11) and 5 ("X11")
- `docs/TEST_COVERAGE_AUDIT.md`, section 3 and gap 3, section 4.2 and gap 10
- `src/platform/linux/x11/` (file list, `atoms.rs`, `session.rs`, `mod.rs`)
- `git merge-base --is-ancestor 673e6f2 origin/main`, `git branch -r --contains 673e6f2`, `git diff --stat 673e6f2 origin/main -- assets` (read only; nothing pushed)
