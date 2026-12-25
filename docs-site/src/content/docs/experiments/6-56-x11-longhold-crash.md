---
title: "6.56 Why a long-hidden X11 window crashes GNOME Shell, and the fix"
---

**Status:** done; fix in a draft pull request on branch `fix/x11-longhold-crash` (not merged).

**Run date:** 2026-12-25 to 2026-12-26.

**Versions:** released `main` `b6dd398` and tag `v0.2.4`, a test copy of the extension that waits for a
helper, and the fixed versions of both.

**Machine:** OLD-LAPTOP (GNOME Shell 50.1, mutter 50.1-0ubuntu2.6, XWayland 24.1.10, 8 processor
threads). Full specs are on the [experiments index](/spawn-at/experiments/).

## The short answer

- **What crashes GNOME.** spawn-at hides a new X11 window, waits for it to get its size, then moves it
  and shows it. If the window closes during that wait, the extension still moves it. Mutter (the part
  of GNOME that manages windows) then stops GNOME Shell on purpose. That ends the whole desktop
  session.
- **Can users hit it?** Yes, with the released extension (`main` and `v0.2.4`), when the window closes
  while it is still hidden. Below load 2 it crashed in 0 of 198 runs (load is the average number of
  tasks waiting to run). On a busy laptop, 33 of 40 runs crashed when the window closed 50 or 100 ms
  after it appeared (MEASURED). A splash screen or an app that quits at once could do this on a busy
  machine (GUESS: not tried with a real app).
- **What fixed it.** Every step of the placement now checks first that the window is still there, and
  stops when it is not. On the same busy laptop the fixed extension crashed in 0 of 40 runs
  (MEASURED).

All runs used a private GNOME Shell without a screen. A run is a crash when the private Shell died or
logged the abort. The counts come from `data/runs.csv` and `data/rig-arms.csv`.

## The cause

READ in the Mutter 50.1 source. MEASURED: the same chain is in the backtrace of a crashed private Shell
(`data/backtrace-H1b.txt`).

1. The extension hides the new window and waits. Nothing asked whether the window had closed.
2. The window closes. Mutter clears its workspace and its monitor (`meta_window_unmanage`).
3. The wait ends and the extension moves the window.
4. The move gives the window a monitor again.
5. Because the monitor changed, `meta_window_recalc_features` asks for the window's work area (the
   usable part of the screen).
6. `meta_window_get_workspaces` finds no workspace and reaches `g_assert_not_reached` (`window.c` line
   6043). GNOME Shell aborts.

## Test copy, 4 to 10 s wait, before and after

The test window is `xlife`, our own X11 program. It opens a 640x480 window that never draws (or is
black) and, a set time after it appears, closes or changes it. All counts are crashes (MEASURED,
`data/runs.csv`).

| Case | Before the fix | With the fix |
| :-- | :-: | :-: |
| Destroyed 1 s after it appears, 4000 ms wait (smallest case) | 10 of 10 | 0 of 40 |
| Same, 6000 ms wait | 10 of 10 | 0 of 10 |
| Same, 10,000 ms wait | 10 of 10 | 0 of 10 |
| Withdrawn (taken off screen) at 1 s, 10,000 ms | 5 of 5 | 0 of 5 |
| App exits at 1 s, 10,000 ms | 5 of 5 | 0 of 5 |
| Black window destroyed at 1 s, 10,000 ms | 5 of 5 | 0 of 5 |
| Destroyed at 5 s, after a 4000 ms wait had ended | 0 of 5 | 0 of 5 |
| Window stays | 0 of 5 | 0 of 5 |
| Minimized at 1 s | 0 of 5 | 0 of 5 |
| Moved to another workspace at 1 s | 0 of 5 | 0 of 5 |

When the window closed during the wait, the unfixed copy crashed in 45 of 45 runs. With the fix, all
cases together crashed in 0 of 95 runs.

Some of the "before" cells had runs above load 4. They were run again below load 4 (50 runs, highest
load 1.47), with the same result in every cell: 30 of 30 crashes when the window closed during the
wait, 0 of 20 otherwise.

## The original rig cases

These are the cases of [6.52](/spawn-at/experiments/6-52-x11-helper-round-2/) and
[6.53](/spawn-at/experiments/6-53-x11-helper-gnome-50/): `slowwin`, our window that never draws, and
`ffplay` with a black video, both with the helper running (MEASURED, `data/rig-arms.csv`).

| Wait | Unfixed test copy | Fixed test copy |
| :-- | :-- | :-- |
| 4000 ms | 0 crashes in 20 runs | 0 crashes in 20 runs |
| 6000 ms | 3 of 3 private Shells aborted, each after 1 finished run | 0 crashes in 20 runs |
| 10,000 ms | 3 of 3 private Shells aborted, each after 2 finished runs | 0 crashes in 20 runs |

## Released extension, by load

The released extension waits at most 250 ms for the window's picture (the texture gate). The table
holds 285 runs, grouped by the load when each run started (MEASURED).

| Load at the start | Crashes |
| :-- | :-: |
| below 2 | 0 of 198 |
| 2 to 4 | 3 of 19 |
| 4 to 8 | 10 of 20 |
| 8 and above | 35 of 48 |

At idle the released extension places the window about 22 ms after it appears, before any test window
had closed. A window that cannot take the asked size did not make it wait longer (0 of 75 crashes).

## The same busy laptop, released against fixed

We ran 8 busy loops of our own (load 6 to 13). The window was destroyed 50 or 100 ms after it appeared.
The released and the fixed extension took turns (MEASURED).

| Extension | Crashes |
| :-- | :-: |
| Released `main` | 33 of 40 |
| Fixed | 0 of 40 |

The released count is a lower bound: one abort came after its run had ended.

At idle, the fixed extension placed a window that stays the same as the released one in 20 of 20 runs.
Windows that closed crashed it in 0 of 20 runs.

## The fix

Before every step, and after each wait while showing the window, `_runBatch` checks whether the window
is gone. If it is, it logs `BATCH_WINDOW_CLOSED` and stops. The code that hides windows (`cloak.js`)
forgets a destroyed window without touching it. The wait for the window's picture and the focus pulse
stop too. The X11 observer (logging only) no longer disconnects from a destroyed window.

The older extension for GNOME 42 to 44 has the same checks. They were not run. 12 new node tests;
305 of 305 pass. Rust: 1411 passed and 5 ignored.

## What it means

With the released versions, an X11 window that closes while spawn-at still hides it can end your
desktop session. In these runs it happened on a loaded laptop, not below load 2. The fix is not merged
and not in a release.

## Not sure

- How often real users hit it. It needs an X11 window that closes while hidden, and how long it stays
  hidden depends on load, the app and the wait settings. No user report is known.
- Whether a native Wayland window that closes while hidden can crash the same way. The fix covers it (a
  node test), but that path was not run.
- Why one released run aborted 4 s after the start under load. That the timers which end the waits were
  late is a GUESS.

## Not run

- A live session, a real screen, Xorg, other GNOME versions.
- The legacy extension (GNOME 42 to 44).
- Real apps that close while hidden.
- The main laptop.

## Corrections

**Correction (2026-12-26).** A correction of 2026-12-23 on
[6.52](/spawn-at/experiments/6-52-x11-helper-round-2/) said the 10,000 ms limit never held a window for
10 seconds. The 6 second safety timer only shows the window. The batch of steps still waited the full
10,000 ms and moved the window after it.

This run also confirms the guess on 6.52 that the long wait let the window close while the extension
still held it.

## Sources

- `docs/evidence/x11-blank-frame-07/README.md`: machine, files and columns
- `docs/evidence/x11-blank-frame-07/findings.md`: cause, tables, labels
- `docs/evidence/x11-blank-frame-07/data/runs.csv`: one row per run
- `docs/evidence/x11-blank-frame-07/data/backtrace-H1b.txt`: the backtrace of the first crash
- `docs/experiments/2026-12-25-x11-longhold-crash-04.md`: the full record
- `docs/TEST_LOG.md`, section 6.56
