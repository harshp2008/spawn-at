# x11-blank-frame-07: why a long-hidden X11 window crashes GNOME Shell, and the fix

Run CC-X11-LONGHOLD-CRASH-04, 2026-12-25 21:50 to 2026-12-26 01:30 IST, on OLD-LAPTOP (GNOME Shell 50.1,
mutter 50.1-0ubuntu2.6, XWayland 24.1.10). Private headless GNOME Shell only. The record with the timeline,
the machine and every choice is `docs/experiments/2026-12-25-x11-longhold-crash-04.md`.

Labels: MEASURED (we ran it; the file is named), READ (from source code), GUESS (reasoning, not tested).

## The answer in plain words

- **What crashes GNOME.** spawn-at hides a new X11 window, waits for it to get its size, then moves it and
  shows it. If the window closes during that wait, the extension still moves it. Mutter 50.1 then stops
  GNOME Shell on purpose (`code should not be reached`), which ends the whole desktop session.
- **Can users hit it?** Yes, with the released extension (`main` and tag `v0.2.4`), but only when the window
  closes while it is still hidden. On an idle laptop the released extension hides an X11 window for about
  20 to 40 ms, so the window must close within that time: 0 of 198 runs crashed below load 2. On a busy
  laptop the hide lasts longer, and 33 of 40 runs crashed when the window closed 50 or 100 ms after it
  appeared (MEASURED, phase L). A splash screen or an app that quits at once, on a busy machine, is the kind
  of window that can do this (GUESS: not tried with a real app).
- **What fixed it.** Every step of the placement now checks first whether the window is still there and
  stops when it is not. The hidden window's picture is let go without touching it. The focus pulse and the
  X11 texture wait stop too. Under the same busy laptop the fixed extension crashed 0 of 40 times, and it
  placed ordinary windows exactly where the released one does (20 of 20, MEASURED, phase E).

## Cause (READ in the source, confirmed by a core dump)

Mutter source: upstream `mutter-50.1` with the 38 Ubuntu patches of `50.1-0ubuntu2.6` (line numbers of the
patched tree, which match the abort line 6043 in the log).

1. Our `_runBatch` (`assets/gnome/modern/extension.js`, before the fix) runs Cloak, SetSize, `await`
   WaitForCommit, SetPositionAnchored, `await` Uncloak. Nothing between the steps asked whether the window
   had closed.
2. When an X11 window closes, `meta_window_unmanage` (`src/core/window.c` 1788) sets the window's workspace
   to NULL (line 1913) and its monitor to NULL (1930 to 1935). The `MetaWindow` object stays alive because
   our script still holds it.
3. After the wait, `_computeAnchoredPosition` calls `get_work_area_for_monitor(get_monitor())`. The monitor is
   now -1, so Mutter prints `assertion 'which_monitor >= 0' failed` (6457) and returns an empty rectangle.
   That empty rectangle makes our "Window is oversized" warning.
4. `_moveFrame` calls `window.move_frame(true, x, y)`. `meta_window_move_resize_internal` (4484) skips the
   constraints because the monitor is NULL (4579), then calls `meta_window_update_monitor` (4732). For X11,
   `meta_window_x11_update_main_monitor` (`src/x11/window-x11.c` 1723) gives the window a monitor again.
5. The monitor changed, so `meta_window_recalc_features` runs (4468). It asks for the work area of the
   current monitor (6322, then 6406), which calls `meta_window_get_workspaces` (6032). The window is not on
   all workspaces and has no workspace, so it reaches `g_assert_not_reached ()` at 6043 and the Shell aborts.

MEASURED: the C backtrace of the private Shell's core (run H1b, `data/backtrace-H1b.txt`) has exactly this
chain: `meta_window_move_resize_internal`, `meta_window_update_monitor`, `meta_window_recalc_features`,
`meta_window_get_work_area_for_logical_monitor`, `meta_window_get_workspaces`, `g_assertion_message_expr`,
abort, called from gjs through libffi. Symbols came from Ubuntu's `libmutter-18-0-dbgsym` package,
downloaded and unpacked in `scratch/`, not installed.

The "already disposed" lines before the abort do no harm on their own. They come from our code touching the
destroyed actor of the closed window (signal disconnects, opacity), and from the X11 observer (logging only).

Why the earlier crashes needed a long wait (MEASURED in the S225 log, `x11-blank-frame-05`): the crash came
from the first window of the batch. The rig closed it 5.3 s after it appeared, and its 10,000 ms helper wait
ran out 10.16 s after it started, during the next run. The wait was in the test copy only.

## Test window

`xlife` (`data/tools/xlife.c`, our own client) maps a 640x480 X11 window that never draws (or is black), and
a set time after it appears it destroys itself, withdraws (unmaps), exits, minimizes, moves to workspace 1,
or moves to (2100,100). With `-fixed` its smallest and largest size are both 640x480. It refuses every display
but the private one (`guard.h`): refused with no sandbox and with `DISPLAY=:0`, exit 4 (MEASURED).

The rig (`data/tools/lh.sh`, `mx.sh`) starts a private Shell with the extension under test, runs
`spawn-at spawn -c xlife --anchor bottom-right --size 1000 700 -m 24` with xlife as the app, and saves the
Shell log of each run. A run is a **crash** when the private Shell died or logged the abort.

## Results (MEASURED, `data/runs.csv`, one row per run)

Load is the 1-minute load average when the run started (8 threads).

### 1. The test copy (helper wait, 4 to 10 s), before and after the fix

| Case | Before (unfixed test copy) | After (fixed test copy) |
| :-- | :-- | :-- |
| Window destroyed 1 s after it appears, 4000 ms wait (smallest case) | 10 of 10 crash (A04) | **0 of 40** (D04) |
| Same, 6000 ms | 10 of 10 (A06) | 0 of 10 (D06) |
| Same, 10,000 ms | 10 of 10 (A10), 1 of 1 (H1b) | 0 of 10 (D10) |
| Withdrawn (unmapped) at 1 s, 10,000 ms | 5 of 5 (A10u) | 0 of 5 |
| App exits at 1 s, 10,000 ms | 5 of 5 (A10x) | 0 of 5 |
| Black window destroyed at 1 s, 10,000 ms | 5 of 5 (A10b) | 0 of 5 |
| Destroyed at 5 s, after a 4000 ms wait had ended | 0 of 5 (A04late) | 0 of 5 |
| Window stays | 0 of 5 (A10s) | 0 of 5 |
| Minimized at 1 s | 0 of 5 (A10i) | 0 of 5 |
| Moved to workspace 1 at 1 s | 0 of 5 (A10d) | 0 of 5 |

Before: 45 of 45 runs crashed when the window closed (destroy, unmap or exit) during the wait. After: 0 of 95
runs in all. A window that is minimized or moved to another workspace does not crash: it is still managed.

Phase A ran partly above load 4 (another job on the laptop, see the record). Phase R redid the 8 cells that
had such runs, 50 runs, highest load 1.47: the same in every cell. The window closed during the wait: 30 of 30
crashes (R04, R06, R10x, R10b). Destroyed after the wait, stays, minimized, moved to workspace 1: 0 of 20.

### 2. The original rig cases (6.52, 6.53): slowwin never-drawing window and ffplay black, helper running

`data/rig-arms.csv`. Each arm is one private Shell; an abort ends the arm.

| Wait | Unfixed test copy | Fixed test copy |
| :-- | :-- | :-- |
| 4000 ms | 0 crashes in 20 runs (U4) | 0 in 20 (F4) |
| 6000 ms | 3 of 3 Shells aborted, each after 1 finished run (ffplay twice, slowwin once) | 0 in 20 (F6) |
| 10,000 ms | 3 of 3 Shells aborted, each after 2 finished runs (ffplay twice, slowwin once) | 0 in 20 (F10) |

The rig closes the slowwin window 3 s after it settles. With a 4000 ms wait the wait ends first, so there is no
crash; with 6000 or 10,000 ms the window closes during the wait and the Shell aborts when the wait ends.
ffplay is a real program (a black test video); the owner asked for these cases by name.

### 3. The released extension (250 ms texture gate), by load

Released `main` (`b6dd398`) and tag `v0.2.4`, each with its own CLI: 245 runs in phases B and C, and the 40
released runs of phase L, 285 in all. By the load when the run started:

| Load | Crashes |
| :-- | :-- |
| below 2 | 0 of 198 |
| 2 to 4 | 3 of 19 |
| 4 to 8 | 10 of 20 |
| 8 and above | 35 of 48 |

The rows above load 2 are all from phases B and L. At idle, the released extension positions the window
about 22 ms after it appears (B100b run 0: gate matched after 17 ms), before any of our test windows closed.
A window that cannot take the asked size (`-fixed`) does not hold the gate longer: the gate compares the
texture with the window's own buffer, which matched at once (C100f: `waited_ms=0.0`), 0 of 75 crashes.

### 4. Same busy laptop, released against fixed (phase L)

8 busy loops of our own (`data/tools/hog.sh`), load 6 to 13. The two extensions took turns, 10 runs a cell.

| Window destroyed after | Released `main` | Fixed (`fix/x11-longhold-crash` `7fa5464`) |
| :-- | :-- | :-- |
| 100 ms | 6 of 10 (L1m), 8 of 10 (L3m, one of them late, see Bugs) | 0 of 10 (L1f), 0 of 10 (L3f) |
| 50 ms | 9 of 10 (L2m), 10 of 10 (L4m) | 0 of 10 (L2f), 0 of 10 (L4f) |
| **Total** | **33 of 40** | **0 of 40** |

In the 20 fixed runs of L1f and L2f, the batch stopped on the closed window in 14 (13 before the move, 1
after the frame wait of Uncloak; the texture gate itself stopped with `window-closed` in 13). The other 6 windows
had been placed and shown before they closed.

### 5. Fixed extension, idle laptop (phase E)

Window that stays: placed at (896, 356) at 1000x700 in 20 of 20 runs (never-drawing and black), the same as
the released extension (5 of 5, B000s). Destroyed or withdrawn at 100 ms: 0 of 20 crashes.

## The fix (`fix/x11-longhold-crash`, draft PR)

- `extension.js`: `_windowGone(window)` is true when the window is in `_closedWindows` (our 'unmanaged'
  handler) or when Mutter says it has no workspace and is not on all workspaces (true only after
  `meta_window_unmanage`). `_runBatch` checks it before every step and after each wait in Uncloak, logs
  `BATCH_WINDOW_CLOSED before=<step>` once, and stops. Its `finally` then calls `CloakManager.forget(actor)`
  instead of uncloaking.
- `cloak.js`: `cloak()` connects the actor's 'destroy' signal to `forget(actor)`, which drops the actor from
  the cloaked set, clears its 6000 ms watchdog and destroys our snapshot clone, without touching the actor.
- `commit.js`: the X11 texture gate finishes with `window-closed` when the window is gone; the commit wait
  does not disconnect from a destroyed actor.
- `pulse.js`: the focus pulse stops after each wait when the window is gone.
- `x11_observe.js` (logging only): no disconnects from the actor on 'unmanaged'.
- The same checks in the legacy extension (GNOME 42 to 44), not run live.
- Tests: 12 new node tests and one changed one; 305 of 305 pass. Without the fix, 8 of the new tests fail and
  the 4 others (controls) pass; the changed observer test fails without its fix. Rust: 1411 passed,
  5 ignored, fmt and clippy clean (no Rust file changed).

The test copy got the same change plus a stop in its own helper wait (`data/tools/test-copy-fix.diff`).

## Bugs in this run

1. `mx.sh` split the repo path at its space on the first try; the cells now use paths relative to
   `scratch/root`. No data lost.
2. Each private Shell abort made apport write a crash report in `/var/crash` with an `.upload` marker, and
   `whoopsie` is active. Reports of the private Shell may have gone to Ubuntu's error tracker. Not changed.
3. Phase A ran partly above load 4 (another session's `cargo test`). Redone in phase R.
4. The released crash under load can come late: L3m run 9 aborted 4.05 s after the spawn, after the run's
   3.3 s wait, so its row says `ok` (`data/runs-corrections.txt`). A late abort can also land in the next run.
   So the released counts under load in phases B and L1 to L3 are lower bounds. L4 used an 8 s wait.
5. `iso.sh` stopped phase L once, rightly: a private Shell log held the assertion. `lh.sh` now restarts the
   Shell after a run with the assertion and no abort (result `assert`); none happened after the change.
6. `mx.sh` leaves its last private Shell running. One idle private Shell (pid 3199062) ran beside the rig
   cases and phase E from 00:50 to 01:12. It was stopped with `psh-stop`; no sandbox is left.

## Corrections

- `docs/KNOWLEDGE.md` said "Cause unverified" for this crash. The cause is found (above).
- 6.52's correction (2026-12-23) said the 10,000 ms tier "never held a window for 10 s" because `cloak.js`
  shows a hidden window after 6 s. That is true for what the screen shows, but the batch kept waiting the full
  10 s and then moved the window; the crash comes at the end of the wait (10.16 s in S225).

## Not run

- A live session, a real screen, Xorg, other GNOME versions (the legacy fix for 42 to 44 is not run at all).
- Real apps with splash screens or that quit at once, with the released extension.
- Two monitors with a window that changes monitor while hidden: one cell (B100m, move at 100 ms) with the
  released extension at idle, 0 of 5; the window was placed before it moved.
- The main laptop (GNOME 46).

## Not sure

- How often real users hit it. It needs an X11 window that closes while hidden; how long that is depends on
  load, the app and the wait settings. No user report is known.
- Whether a native Wayland window that closes while hidden can crash the same way. The fix covers it (a node
  test), but the abort path read above is the X11 monitor update; not run.
- Why one released run aborted 4 s after the spawn under load: the timers that end the waits were late (GUESS).
