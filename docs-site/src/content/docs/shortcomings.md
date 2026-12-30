---
title: "Known shortcomings"
---

What is broken, missing or unmeasured in spawn-at, taken from the project's own audits. Nothing here
is a plan. How each command behaves (exit codes, waits, how windows are matched) is on
[Known limits](/spawn-at/known-limits/).

## Behaviour that may surprise you

### spawn ignores the focus flags

`spawn --focus`, `--no-focus` and `--defocus` are **accepted and do nothing**. They are deprecated:
`--help` no longer lists them and using one prints a warning. You cannot choose who has focus at
launch. Details are on [spawn](/spawn-at/commands/spawn/).

### Some GNOME commands see only the active workspace

On GNOME, `focus`, `defocus`, `maximize`, `minimize`, `restore` and `close` find windows on the
active workspace only. For a window on another workspace the extension answers "false". The command
then fails with an error that says the compositor failed.

### A window that cannot answer a resize costs the full cap

The ready-wait holds a new window hidden until the app answers the resize request. See
[Concepts](/spawn-at/concepts/#cloak-and-waiting-for-the-app). An app already at its minimum size, or
a hung app, never answers. The window then **stays hidden until the cap**, `wait.cap_ms`, which is 250 ms
by default. The README reports about 230 ms extra in one test.

### Under load the window is hidden longer

Median time the window stayed hidden under load, in two measurements:

| Measurement | Old rule | Ready-wait |
| :-- | :-- | :-- |
| First | 45.3 ms | 66.8 ms |
| Second | 48.9 ms | 56.2 ms |

Idle, there was no difference. In the second measurement, 1 of 40 idle runs reached the 250 ms cap.
The cause is unknown.

### Sway can flash once

Sway cannot hold a new window invisible, so a window can show before it is placed. This was not
measured.

### XWayland and X11 windows can still flash (the old-size frame is fixed for GTK in 0.2.5)

Status: **partly fixed** in 0.2.5. The gate removes the old-size frame for GTK programs, but it
cannot see a blank frame at the right size, and those still happen. Every release up to 0.2.4 has
both. The counts below were measured before 0.2.5 was tagged (CLI of `main` `0984e11`,
2026-10-30), before the closed-window check below was added to the same code.

The flash on XWayland is the Shell showing a window whose surface texture still has the old size,
before the program has committed its final-size buffer. The frame is already final at that point, so
no size event announces the late buffer. The extension now holds an XWayland or X11 window that has a
size request hidden until the texture size equals the buffer rect, or for at most 250 ms
(`wait.cap_ms` replaces the cap, `wait.strategy legacy` switches the hold off). Windows without a
size request, native Wayland windows and the legacy extension (GNOME 42 to 44) are not touched.

Measured in a private headless GNOME Shell 46.0 with Xwayland (not a live session), 20 runs per
size, one run at a time, with the same CLI before and after, counting windows that showed a frame
at the wrong texture size:

| Program | Size | Before | After |
| :-- | :-- | --: | --: |
| eog | 600 px wide | 0 of 20 | 0 of 20 |
| eog | 1100 px wide | 16 of 20 | 0 of 20 |
| eog | 1700 px wide | 17 of 20 | 0 of 20 |
| gnome-text-editor (forced X11) | 640x420 | 11 of 20 | 0 of 20 |
| gnome-text-editor (forced X11) | 1100x760 | 10 of 20 | 1 of 20 |
| gnome-calculator (forced X11) | 500x400 | 18 of 20 | 0 of 20 |
| gnome-calculator (forced X11) | 900x700 | 20 of 20 | 0 of 20 |

The editor row at 1100x760 does not count one window per side that never got a final-size buffer at
all; counting it, the rows are 11 and 2 of 20.

What it does **not** fix, and what it costs:

- **A frame of the right size with nothing painted in it** is still shown. The gate reads sizes, not
  pixels. In the same private headless GNOME 46 Shell (04 and 05, capture mode), after the gate:

  - gnome-text-editor: 5 of 100 gated runs. That is 0 of 20 at 1100x760 cold, 3 of 20 at 1100x760
    warm, 2 of 10 at 1100x760 after its saved size was deleted, and 0 of 50 at 640x420.
  - gnome-calculator: 5 of 40 at 900x700.
  - Qt Assistant: 5 of 20 in 04 at 1000x700 and 700x500 (10 each), and 3 of 4 in 05's coarse cell.
  - Chrome: 18 of 20 cold runs in 04 (1200x800 and 700x480, 10 each) and 2 of 4 warm runs in 05.
  - The pure-black frame seen once in the live session at 640x420 was not reproduced in 50 gated
    runs at that size.

  The editor's frame is pure black; Qt and Chrome are near black. The blank frame is the main
  remaining problem for Chrome. The gate is not useless for Chrome: it reached the texture match in
  20 of 20 runs after a median of 9 to 13 ms (at most 58 ms), so it is not a cap case. Qt's drop from
  16 of 20 blank runs before the gate to 5 of 20 after is not explained.
- **A texture that does not arrive in 250 ms** is not fixed. The gate fixed the old-size frame for
  runs whose texture arrives before the cap, but it still stops waiting at 250 ms, and a later
  texture can still show the old frame. In 04, 2 of 20 editor runs at 1100x760 reached the cap in the
  capture cell (0 of 20 in the passive cell): in one the texture arrived 68 ms after the reveal (318
  ms after the hold began, so the probe counted a bad frame) and in the other the window never got a
  final-size buffer in 2.5 s. In 05, one of 100 gated editor runs at 1100x760 (after the saved size
  was deleted) reached the cap at 251.3 ms, with the texture at 822x642 against a buffer of 1222x882;
  the texture arrived before the first captured frame, so it was not counted as a bad frame. What a
  user saw in that run was not measured. The cap was not raised; the tail is still there. With the
  cap forced down to 5 ms, eog at 1700 px flashed again in 7 of 10 runs, and a screenshot showed a
  540x450 viewer in the corner of a 1700x1000 frame.
- **gnome-calculator resets itself to 360x492.** Before the gate it did so in 20 of 80 runs and after
  in 21 of 80, all in the test sandbox. That sandbox had no saved window size. With a saved size, 0 of
  30 runs ended at the wrong size (05, Task B). The live rate is not measured; the live user has a
  saved size. The gate does not prevent the reset, and the window is placed for the size it ends
  with.

  **Correction (2026-10-31).** Earlier text said this happened in "about a quarter" of runs. That
  figure came from the test sandbox, which had no saved window size. With a saved size, 0 of 30 runs
  were wrong, and the live rate is not measured (`docs/evidence/x11-flash-05/findings.md`, Task B).

- **The window appears later.** Median time hidden, passive cells, before then after: eog 2.4 to 8.5
  ms (600 px), 2.6 to 17.5 ms (1100 px), 3.0 to 24.6 ms (1700 px); gnome-text-editor 4.9 to 35.6 ms
  (640x420; at 1100x760 the median stays 4 to 5 ms and the 90th percentile goes from 11.6 to 88.2 ms);
  gnome-calculator 7.3 to 82.0 ms and 36.2 to 86.5 ms (up to 115 ms); Qt Assistant, Chrome and Java
  Swing 0 to 9 ms more at the median; xterm none.
- **Only GNOME 46 in a private session was run**: no live session, no real Xorg session, no other
  Shell version, no loaded machine, and only three GTK programs plus four regression programs (xterm, Java
  Swing, Qt Assistant, Chrome). The numbers are from one session per side, and eog at
  1100 px varied from 3 to 8 of 10 between batches of one earlier session.

### A window that closed while still hidden could abort the Shell

Status: **fixed** in 0.2.5 (closed-window crash). Releases up to 0.2.4 have the same code path.

The extension hides a new X11 or XWayland window while it gets its size, then moves it and shows it.
If the window closed during that wait (a splash screen, an app that quits at once), the extension
still moved it. On GNOME Shell 50.1 that move ends in Mutter's `meta_window_get_workspaces`, which
aborts the Shell, and you are logged out. Since 0.2.5 every step first checks that the window is
still there.

Measured in a private headless GNOME Shell 50.1 on one laptop, with a test window that closes 50 or
100 ms after it appears:

| Extension measured | Busy laptop (load 6 to 13) | Idle laptop (load below 2) |
| :-- | --: | --: |
| `main` `b6dd398`, before the fix (not a release) | 33 of 40 crashed | 0 of 168 crashed |
| Release 0.2.4 | not run | 0 of 30 crashed |
| The fix, `7fa5464`, the same extension files as 0.2.5 | 0 of 40 crashed | 0 of 20 close cases crashed |

That 0.2.4 moves a closed window too is read from its code; no crash of 0.2.4 itself was reproduced.

Not run: a live session, a real screen, Xorg, GNOME 46 and other versions, real apps that close while
hidden, and the legacy extension (GNOME 42 to 44), which has the same check. When a window closes
during placement the command ends with a "did not appear within 2s" message, and that wording is
wrong: the window appeared and then closed. The run records are in
[pull request #115](https://github.com/harshp2008/spawn-at/pull/115).

### Closing a focused GTK4 window that runs on XWayland could abort the Shell

Status: **fixed** in 0.2.5. Releases up to 0.2.4 have the bug.

Until now `spawn` gave the program a startup id of the form `spawn-at-<pid>-<ms>_TIME<ms>`, where
`<ms>` is the time in milliseconds since 1970 (13 digits). GDK, the GTK display layer, reads the
number after `_TIME` as an X11 server timestamp and cuts it to 32 bits. On Wayland that value is
about 16 days ahead of Mutter's clock. A GTK4 program on XWayland then asked to be activated with that
time, Mutter kept it as the time of the last focus change, and when the window was closed while it had
focus, Mutter refused to hand focus to the next window. GNOME Shell then stopped with `meta_window_unmanage:
assertion failed: (window->display->focus_window != window)` and took every window of the session
with it.

The id is now `spawn-at-<pid>-<ms>_TIME0`. It is still unique and still the value the window is
matched by. The part after `_TIME` is 0, which X11 reads as "no timestamp", so a program cannot take
it for a time in the future.

Who was affected, as far as it was measured:

- gnome-text-editor started with `GDK_BACKEND=x11` on Ubuntu 24.04 (GNOME Shell 46.0, Mutter 46.2),
  in a private headless Shell with Desktop Icons NG (`ding@rastersoft.com`, installed by default)
  loaded: the Shell stopped on 10 of 10 closes with the old id and on 0 of 10 with the new one.
- DING is not required. With the old id the Shell aborted in 2 of 2 runs without it, and with the
  fixed id 50 of 50 focused closes were clean (03b, `docs/evidence/x11-flash-03/findings.md`). The
  cause is the long `_TIME` value in the startup id, fixed in PR #94.
- The investigation before this fix also tried gnome-calculator, eog, gnome-terminal, Chrome and Qt
  Assistant with the old id and Desktop Icons NG (5 runs each); the Shell did not stop. Those runs
  were not repeated for this change. Whether another toolkit would stop it is unknown.

**Correction (2026-10-31).** Earlier text said whether the bug needs DING was not shown. DING is not
required: 2 of 2 old-id aborts happened without it, and 50 of 50 closes with the fixed id were clean
(`docs/evidence/x11-flash-03/findings.md`, 03b).

Not established: other GNOME or Mutter versions (Mutter's development branch still has the assertion),
other programs, whether the two Shell stops seen on a live session were this cause (they are
consistent with it), and whether Mutter will change. The bug was never reproduced on a live session
after the fix, and no live session was used to test the fix.

The exit status of the state commands and the cursor options on Sway are covered on
[Known limits](/spawn-at/known-limits/).

## Not verified anywhere

| Area | Status |
| :-- | :-- |
| GNOME 46 on Wayland | The only setup tested in earnest: one machine, one monitor. |
| GNOME 42 to 44 | The legacy extension was never run on a real GNOME 42 to 44. It **may not work at all**. |
| GNOME 50 (50.1, Ubuntu 26.04), Wayland | Partly tested, with failures. One `release-gate` run on a clean build: of 36 required cases 16 passed, 9 failed (every "request below the minimum size" case came out 300x300 instead of 300x200), 4 cloak cases were skipped (their spec limits them to Shell 42-48) and 7 await a human verdict. The extension logged `reportedMinSize=(0x300)` for the test window, which may explain the extra height (not investigated). |
| GNOME 45, 47, 48, 49 and 51 and later | The extension's metadata lists 45 to 50, but only 46 has been run in earnest. |
| GNOME layouts and apps | Multi-monitor, fractional scaling, Qt and Electron apps: untested. |
| X11 and XWayland | The native X11 driver: test window only. The extension's XWayland path: eog, gnome-text-editor, gnome-calculator, xterm, Java Swing, Qt Assistant and Chrome in a private headless GNOME 46 Shell; never a live session or a real Xorg session. No test touches an X server. |
| Sway | A private headless Sway 1.9 only. No real session, no other version, no i3. |
| Sway layouts | More than two outputs and output scales other than 1 and 2: untried. |
| Windows and macOS | Not implemented. The code is only compile-checked, never run. |
| KDE and Hyprland | Not implemented. |
| `spawn-at uninstall --scope system` | Not run. |
| `spawn-at update` off Linux x86_64 | Only Linux x86_64 builds are published, so no other release file was ever picked. |

More on each environment: [GNOME on Wayland](/spawn-at/environments/gnome-wayland/),
[Sway](/spawn-at/environments/sway/), [X11 and XWayland](/spawn-at/environments/x11-xwayland/).

## Limits of the flash measurement

- **No pixels are captured.** Nobody has measured what was on screen.
- A clean result is not a guarantee. It means no late paint or move was found in the runs made.
- "Flash" is computed from the Wayland protocol: the window was revealed before the app's first
  commit at its final size. That is the optimistic bound. It says nothing about what a frame showed.
- A flash with a lead under one frame (16.7 ms at 60 Hz) is labelled "possible". The code itself calls
  its probability a hypothesis. On X11, 19 of 20 recorded runs were "possible", so this is the normal
  state there, not a noise floor.
- Only GNOME `spawn` is measured for flash. GNOME `transform` is informational and not yet run on a
  real session. The other commands are not measured. Sway and X11 cannot be, because it needs the
  GNOME extension's clock.
- The extension's log has entries for `spawn` and `transform`, only some for `focus` and `minimize`,
  and none for the rest, so a flash or ordering check works for the first two on GNOME and only
  partly for the others. What it logs for each command is in the
  [runner setup](/spawn-at/project/design-runner-setup/) document.
- All numbers come from one GNOME 46 Wayland machine with the project's test window.

The gaps in the test suite itself are on [Testing and the verify tool](/spawn-at/testing/#limits-of-the-test-suite).

## Sources

- `docs/TEST_COVERAGE_AUDIT.md`, sections 3, 4 and 7 (gaps 1 to 18 and their updates)
- `README.md` ("How well it works", "Support", the `--focus` note)
- `docs/KNOWLEDGE.md` ("Testing and fixtures", "Gotchas", "Open questions")
- `docs/DESIGN_RUNNER_SETUP.md`, section 5.5 (what the extension logs per command)
- `assets/gnome/modern/extension.js` (the workspace lookup, the log calls)
- `src/commands/spawn.rs` (the test that pins the ignored focus flags) and `src/update/binary.rs`
  (the release file name is built from the build target; only Linux x86_64 is published)
- `docs/TEST_PLAN.md` (the live checks that are still open)
- `docs/TEST_LOG.md`, section 6.23 (the measured costs)
