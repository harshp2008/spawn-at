---
title: "6.53 Does the X11 blank-window helper behave the same on GNOME 50?"
---

**Status:** open. The last step stopped with a crash of the private test GNOME Shell.

**Run date:** 2026-12-23.

**Machine:** OLD-LAPTOP (GNOME Shell 50.1, Ubuntu 26.04.1, 1920x1080). Full specs are on the
[experiments index](/spawn-at/experiments/). Do not compare these numbers with
[6.52](/spawn-at/experiments/6-52-x11-helper-round-2/) as if they came from one machine.

**What we asked.** An X11 window can appear empty for a moment after spawn-at resizes it. A small
program outside GNOME Shell, the helper, watches the window and says when the app has drawn. spawn-at
keeps the window hidden until then, up to a time limit. Does this work on GNOME 50, and do longer
limits help?

**What we did.** We ran a private GNOME Shell and compared main with a test copy of the extension that
waits for the helper. A run is "seen bad" when a frame on screen is at least 10% see-through, black or
background colour.

**What we found and how sure we are.** On six ordinary app setups, at a 250 ms limit, main was seen bad
in 130 of 281 runs and the helper version in 12 of 274. With limits of 1000 ms or more it was 0 of 239.
These are measured, on one machine, in a private Shell and not on a real screen. Nothing was built into
spawn-at.

## Result: 250 ms limit

| App setup | Seen bad, main | Seen bad, helper | Helper reached the limit | Typical time until shown, main and helper |
| :-- | :-: | :-: | :-: | :-: |
| Text editor, first start | 4 of 40 | 4 of 40 | 4 of 40 | 97 and 107 ms |
| Text editor, one window open | 17 of 40 | 0 of 40 | 0 of 40 | 38 and 51 ms |
| Calculator | 23 of 84 | 5 of 75 | 8 of 75 | 142 and 147 ms |
| Image viewer (eog) | 17 of 37 | 0 of 40 | 0 of 40 | 33 and 106 ms |
| Chrome, first start | 40 of 40 | 3 of 39 | 5 of 39 | 50 and 262 ms |
| Chrome, already running | 29 of 40 | 0 of 40 | 0 of 40 | 49 and 90 ms |
| ffplay, black video | 40 of 40 | 40 of 40 | 40 of 40 | 32 and 294 ms |
| kitty, clear background | 40 of 40 | 40 of 40 | 40 of 40 | 40 and 294 ms |
| xterm on black | 40 of 40 | 40 of 40 | 40 of 40 | 50 and 303 ms |

The last three rows cannot be judged by this test: black or see-through is what those apps really show.
For the person using spawn-at, it means such apps would only appear later.

## Longer limits

| Limit | Six ordinary setups, seen bad | Black, clear and never-drawing windows |
| --: | :-: | :-- |
| 1000 ms | 0 of 60 | all still seen bad, shown after about 1.05 s |
| 1500 ms | 0 of 60 | all still seen bad, shown after about 1.55 s |
| 4000 ms | 0 of 59 | not run on the black and clear apps |
| 10,000 ms | 0 of 60 | not run on the black and clear apps |

- We also used our own test window that stays empty for a set time. With a 4000 ms limit, a window that
  draws after 2 or 4 seconds was never seen bad. One that draws after 8 seconds was, in 10 of 10 runs.
- spawn-at shows any hidden window after 6 seconds, whatever the limit. So 10,000 ms really tests about
  6 seconds. Correction (2026-12-26, from [6.56](/spawn-at/experiments/6-56-x11-longhold-crash/)): that
  is true for what the screen shows. The placement still waits the full limit and then moves the window,
  and that is when the crash came.

## Slow laptop check

With the Shell and the apps held on one processor core, Chrome's first window was blank in 10 of 10
runs with the helper. It reached the 250 ms limit every time. Chrome already running was blank in 10 of
10 runs on main and 0 of 10 with the helper.

## The crash

In the last step the private test Shell stopped, on a window that never draws, with the 10,000 ms
limit. It logged the same lines as the crash on GNOME 46 in 6.52. The real desktop was not affected.
The test copy had the helper wait added. Whether the released extension can hit this is not known.

Update (2026-12-26): the private Shell crash was explained in [6.56](/spawn-at/experiments/6-56-x11-longhold-crash/)
(a window that closed during the wait was still moved; Mutter then aborts).

## The load correction

Other programs on the laptop loaded it during part of the run. The calculator showed an old-size frame
on main in 29 of 46 loaded runs and 2 of 84 quiet runs. The tables above use quiet runs only, and the
affected calculator rounds were repeated.

## Not sure

- Why the two calculator results differ from 6.52: the helper reached its limit more often here.
- Whether the quiet runs were quiet enough. The desktop session was running.
- What the released extension would do under the same crash conditions.

## Not run

- 9 of 10 runs of the never-drawing window at 10,000 ms, because of the crash.
- VS Code, Qt 5 and Qt 6 Assistant, which are not installed on this laptop.
- A real screen, Xorg, other GNOME versions.

## Sources

- `docs/evidence/x11-blank-frame-05/README.md`: machine, files and columns
- `docs/evidence/x11-blank-frame-05/findings.md`: the method, each table, labels
- `docs/evidence/x11-blank-frame-05/data/`: one row per run, crash lines, rig changes
- `docs/experiments/2026-12-23-x11-xwatch-helper-02b-old-laptop.md`: the experiment record
- `docs/TEST_LOG.md`, section 6.53
