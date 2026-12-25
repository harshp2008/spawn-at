---
title: "6.55 Can a marker show when an X11 program has drawn its window?"
---

**Status:** done. Built as the setting `wait.x11_marker`, off by default, on a branch that is not merged.

**Run date:** 2026-12-23 to 2026-12-25.

**Machine:** OLD-LAPTOP (GNOME Shell 50.1, Ubuntu 26.04.1, 1920x1080). Full specs are on the
[experiments index](/spawn-at/experiments/).

**What we asked.** An X11 window can appear empty for a moment. To avoid that, spawn-at has to know when
the program has drawn. A window that is drawn black or clear looks the same as an empty one. So we paint
something of our own, the marker, into the hidden window. When it is gone, the program has drawn.
In [6.52](/spawn-at/experiments/6-52-x11-helper-round-2/) the marker itself got on screen in 7 of 120
runs, and we dropped it. Why did that happen, and can it be fixed?

**What we did.** We looked for the cause, fixed it, and measured again, six times. Then we built the marker
into spawn-at and measured that version. Everything ran in a private GNOME Shell without a screen.

**What we found and how sure we are.** It works, and it passes the rule we had set before. Runs with an
empty frame went from 206 of 400 to 1 of 400. The marker was on screen in 0 of 320 runs. These are
measured, on one computer, never in a normal desktop session.

## Why the marker got on screen

- XWayland, the program that runs X11 windows on Wayland, keeps spare copies of each window. Version
  23.2.6 does not always bring them up to date. An old copy that still held our marker was shown
  later. We now tell XWayland that the whole window has changed.
- When the time limit was reached, the window was shown without a check that the marker was out.
  Now the marker is taken out first.

## Result: the built version

A run is "empty" when a frame on screen is at least 10% see-through, black or background colour. 40 runs
per row and side, calculator 80.

| Program | Empty, without | Empty, with | Shown after, without | Shown after, with |
| :-- | :-: | :-: | :-: | :-: |
| Text editor, after a settings reset | 4 of 40 | 0 of 40 | 95 ms | 100 ms |
| Text editor, one already open | 16 of 40 | 0 of 40 | 30 ms | 44 ms |
| Calculator | 31 of 80 | 0 of 80 | 112 ms | 116 ms |
| Image viewer (eog) | 21 of 40 | 0 of 40 | 33 ms | 99 ms |
| Qt 5 Assistant | 11 of 40 | 0 of 40 | 37 ms | 62 ms |
| Qt 6 Assistant | 14 of 40 | 1 of 40 | 36 ms | 61 ms |
| VS Code | 40 of 40 | 0 of 40 | 33 ms | 110 ms |
| Chrome, first start | 40 of 40 | 0 of 40 | 49 ms | 232 ms |
| Chrome, already running | 29 of 40 | 0 of 40 | 47 ms | 59 ms |
| ffplay, black video | cannot be judged | cannot be judged | 32 ms | 107 ms |
| kitty, clear background | cannot be judged | cannot be judged | 34 ms | 134 ms |
| xterm on black | cannot be judged | cannot be judged | 57 ms | 128 ms |

For the person using spawn-at: windows appear a little later, but with something in them. In the
last three rows the marker itself is the proof: all 120 runs ended because the program had painted over it.

## What we tried on the way

| Cycle | What changed | Result |
| :-- | :-- | :-- |
| 1 | Nothing, we looked for the cause | Two causes found |
| 2 | Wait for a second picture after taking the marker out | 2 leaks in 240 runs |
| 3 | Repair the places we had painted | 0 leaks in 320, but 3 of 40 text editor runs with a bad first frame |
| 4 | Repair the whole window | 0 leaks in 320, failed the rule: Chrome 48 ms later, some empty frames |
| 5 | Ask the program to paint again where our marker was left | Worked in 38 of 44 runs, 27 of 44 without |
| 6 | Show the program's own picture at once | 0 leaks in 320, passed the rule |

We also filled the whole window with the marker instead of 45 small spots. It worked, but was too slow
with Chrome running: 20.1 ms more, and the rule allows 20.

## What is not fixed

When a program draws at its old size just before the resize, that drawing counts. We saw it with Qt only.
Qt 6 was black inside for one frame in 1 of 40 runs. Qt 5 showed its old layout for one frame in 2 of 38
runs. Without the marker, Qt 5 had such a first frame in 15 of 31 runs.

## Not sure

- Whether the same XWayland fault caused the leaks in 6.52. The version and the programs are the same, but
  those runs have no XWayland log.
- How the later appearance feels in daily use.

## Not run

- A normal desktop session, Xorg, other GNOME versions, other computers, a busy computer.
- A check by eye of the built version. The last test version was checked by eye.

## Sources

- `docs/evidence/x11-blank-frame-06/findings.md`: causes, cycles, tables, labels
- `docs/evidence/x11-blank-frame-06/data/`: one row per run
- `docs/experiments/2026-12-23-x11-marker-03.md`: the full record
- `docs/TEST_LOG.md`, section 6.55
