---
title: "6.55 Can a marker show when an X11 program has drawn its window?"
---

**Status:** done. Built as the setting `wait.x11_marker`, off by default, on a branch that is not merged.
Not in any release.

**Run date:** 2026-12-23 to 2026-12-25.

**Versions:** main `b6dd398` (after v0.2.4; its X11 behaviour is the same as v0.2.4) and the built version
`7eaf862` on the branch `feat/x11-marker-gate`. A later version may change these numbers.

**Machine:** OLD-LAPTOP (GNOME Shell 50.1, Ubuntu 26.04.1, 1920x1080). Full specs are on the
[experiments index](/spawn-at/experiments/).

**How we looked.** Every number on this page comes from GNOME's own picture of each window, frame by
frame, inside a private GNOME Shell without a screen. Nobody watched the real screen. A test on the real
screen is planned. How each check works and what it cannot see:
[How we look for flashes](/spawn-at/project/flash-detection/).

**What we asked.** An X11 window can appear empty for a moment. To avoid that, spawn-at has to know when
the program has drawn. A window that is drawn black or clear looks the same as an empty one. So we paint
something of our own, the marker, into the hidden window. When it is gone, the program has drawn.
In [6.52](/spawn-at/experiments/6-52-x11-helper-round-2/) the marker itself got on screen in 7 of 120
runs, and we dropped it. Why did that happen, and can it be fixed?

**What we found and how sure we are.** It works for empty frames: with the marker, no run showed an empty,
black or see-through frame, and the marker was on screen in 0 of 400 runs. But it is not zero flicker:
Qt can still show one frame drawn for another window size (Qt 5 in 50 of 160 runs, Qt 6 in 34 of 160).
Our first test could not see that; a stricter test added on 25 Dec could. These are measured, on one
computer, never in a normal desktop session.

## Why the marker got on screen

- XWayland, the program that runs X11 windows on Wayland, keeps spare copies of each window. Version
  23.2.6 does not always bring them up to date. An old copy that still held our marker was shown
  later. We now tell XWayland that the whole window has changed.
- When the time limit was reached, the window was shown without a check that the marker was out.
  Now the marker is taken out first.

## Result: the built version

Two tests. The empty test calls a run bad when a frame on screen is at least 10% see-through, black or
background colour; it cannot judge programs that draw black or clear. The per-pixel test calls a run bad
when a frame on screen differs from the finished window, whatever its colour. "Either" counts a run
that one of them calls bad. 40 runs per row and side, calculator 80, Qt 160 with the marker.

| Program | Without: empty test | Without: either | With: empty test | With: either | Shown after, without | Shown after, with |
| :-- | :-: | :-: | :-: | :-: | :-: | :-: |
| Chrome, first start | 40 of 40 | 40 of 40 | 0 of 40 | 0 of 40 | 48 ms | 234 ms |
| Chrome, already running | 29 of 40 | 30 of 40 | 0 of 40 | 1 of 40 (focus) | 48 ms | 64 ms |
| VS Code | 39 of 40 | 39 of 40 | 0 of 40 | 9 of 40 (focus) | 33 ms | 117 ms |
| Text editor, after a settings reset | 5 of 40 | 5 of 40 | 0 of 40 | 0 of 40 | 97 ms | 101 ms |
| Text editor, one already open | 17 of 40 | 17 of 40 | 0 of 40 | 0 of 40 | 31 ms | 42 ms |
| Calculator | 31 of 80 | 31 of 80 | 0 of 80 | 1 of 80 (focus) | 113 ms | 118 ms |
| Image viewer (eog) | 21 of 40 | 21 of 40 | 0 of 40 | 0 of 40 | 33 ms | 100 ms |
| Qt 5 Assistant | 9 of 40 | 25 of 40 | 0 of 160 | 50 of 160 | 33 ms | 60 ms |
| Qt 6 Assistant | 14 of 40 | 37 of 40 | 0 of 160 | 34 of 160 | 39 ms | 64 ms |
| kitty, clear background | cannot be judged | 40 of 40 | cannot be judged | 0 of 40 | 36 ms | 170 ms |
| ffplay, black video | cannot be judged | 0 of 40 | cannot be judged | 0 of 40 | 32 ms | 124 ms |
| xterm on black | cannot be judged | 0 of 40 | cannot be judged | 0 of 40 | 57 ms | 128 ms |

"Focus": title buttons, corners, toolbar icons or a focus ring change colour when the window gets focus.
We checked these by eye; they are not flashes.
Correction (2026-12-26, [6.57](/spawn-at/experiments/6-57-flash-detector-check/)): for VS Code and Chrome already running
this was wrong. Their window buttons (and Chrome's toolbar icons) are missing in the first one or two
frames and appear later: a small real flash. The calculator's one run is a text caret, not a flash.
ffplay on main showed a title bar that was not drawn yet in 15 of 40 runs, not 0: the test skipped
the top 46 px. Qt 6 built is 30 of 160, not 34 (4 runs were grey labels and a status text).

For the person using spawn-at: with the marker,
windows appear a little later, but with something in them, except that Qt may jump once.

## Result on a busy laptop

The same two versions, 20 runs per row and side, while the laptop ran Chrome with 3 animated tabs, a
text window, the file manager, a playing video, 4 busy loops and 1 GiB of held memory. Load average:
median 6.61, highest 10.75, on 8 threads (quiet rounds: highest 3.7). Counts are "either test".

| Program | Without, quiet | Without, busy | With, quiet | With, busy | Shown later with the marker, busy |
| :-- | :-: | :-: | :-: | :-: | :-: |
| Chrome, first start | 40 of 40 | 20 of 20 | 0 of 40 | 0 of 20 | 437 ms (quiet 186 ms) |
| Chrome, already running | 30 of 40 | 20 of 20 | 1 of 40 | 0 of 20 | 94 ms (quiet 16 ms) |
| VS Code | 39 of 40 | 20 of 20 | 9 of 40 | 0 of 20 | 192 ms (quiet 84 ms) |
| Text editor, one already open | 17 of 40 | 0 of 20 | 0 of 40 | 0 of 20 | about 0 ms (quiet 11 ms) |
| Image viewer (eog) | 21 of 40 | 20 of 20 | 0 of 40 | 0 of 20 | 68 ms (quiet 67 ms) |
| kitty, clear background | 40 of 40 | 18 of 20 | 0 of 40 | 0 of 20 | 240 ms (quiet 134 ms) |
| Qt 5 Assistant | 25 of 40 | 20 of 20 | 50 of 160 | 13 of 20 | 41 ms (quiet 26 ms) |
| Qt 6 Assistant | 37 of 40 | 20 of 20 | 34 of 160 | 15 of 20 | 44 ms (quiet 26 ms) |

The window limit was raised to 10000 ms for both sides. With the default 2000 ms, VS Code's window
came too late under this load and spawn-at did not place it at all. For the person using spawn-at:
on a busy laptop the released version flashes in almost every X11 start; the marker removes that,
except for Qt, and it makes Chrome's first window wait up to about half a second longer.
Correction (2026-12-26, [6.57](/spawn-at/experiments/6-57-flash-detector-check/)): busy main kitty is 19 of 20, not 18,
and busy built Qt 6 is 11 of 20, not 15.

## What we tried on the way

| Cycle | What changed | Result |
| :-- | :-- | :-- |
| 1 | Nothing, we looked for the cause | Two causes found |
| 2 | Wait for a second picture after taking the marker out | 2 leaks in 240 runs |
| 3 | Repair the places we had painted | 0 leaks in 320, but 3 of 40 text editor runs with a bad first frame |
| 4 | Repair the whole window | 0 leaks in 320, failed the rule: Chrome 48 ms later, some empty frames |
| 5 | Ask the program to paint again where our marker was left | Worked in 38 of 44 runs, 27 of 44 without |
| 6 | Show the program's own picture at once | 0 leaks in 320, passed the rule |
| 7 | The built version was black for one frame with Qt 6 in 2 of 44 runs: the time of the drawing was reported too early. Two causes fixed | 0 black or empty frames in 400 Qt runs |

We also filled the whole window with the marker instead of 45 small spots. It worked, but was too slow
with Chrome running: 20.1 ms more, and the rule allows 20.

## Did our old test miss flashes?

Yes, one kind. We planted made-up flashes into 117 clean runs: a white window, an old smaller layout, a
5% patch, a 1% patch and an 8x8 patch. The per-pixel test found 585 of 585. The empty test found 0 of
the 435 planted into programs that draw normally. Run on the real data, the per-pixel test found the
Qt problem below, which the empty test had passed in every run. For empty frames the two tests agree.

## What is not fixed

When a program has drawn at another size just before the resize, that drawing counts as drawn. We saw
it with Qt only: one or two frames laid out for another size, panels 2 to 30 px away, up to 8.4% of the
window. A fix is proposed (mark also the places that already hold a drawing) but not built.

## Not sure

- Whether the same XWayland fault caused the leaks in 6.52. The version and the programs are the same, but
  those runs have no XWayland log.
- How the later appearance feels in daily use.
- What the real screen shows. The capture inside GNOME is the only view we have.

## Not run

- A normal desktop session, the real screen, Xorg, other GNOME versions, other computers.
- A full check by eye of the built version. The last test version was checked by eye.

## Sources

- `docs/evidence/x11-blank-frame-06/findings.md`: causes, cycles, tables, labels
- `docs/evidence/x11-blank-frame-06/data/`: one row per run
- `docs/experiments/2026-12-23-x11-marker-03.md`: the full record
- `docs/FLASH_DETECTION.md`: how the checks work
- `docs/TEST_LOG.md`, section 6.55
