---
title: "6.57 Is the flash test right? A run-by-run check"
---

**Status:** done; the revised rule exists only in the run's own scripts so far. Draft pull request,
not merged.

**Run date:** 2026-12-26.

**Versions judged:** released `main` `b6dd398` and the built marker version `7eaf862` (branch
`feat/x11-marker-gate`, setting `wait.x11_marker`), as captured for
[6.55](/spawn-at/experiments/6-55-x11-marker/).

**Machine:** OLD-LAPTOP (GNOME Shell 50.1, XWayland 24.1.10, 8 processor threads). Full specs are on
the [experiments index](/spawn-at/experiments/). This run took no new pictures; it judged 6.55's.

## The short answer

- **The flash test was right in 1575 of 1600 runs.** It missed 16 flashes and raised 9 false alarms
  (MEASURED).
- **What it missed.** A title bar that was not drawn yet: ffplay on `main` in 15 of 40 runs, kitty
  on `main` in 1 of 20 busy runs. The test skipped the top 46 px of every window, where the title bar
  is.
- **False alarms.** Qt 6 with the built version, 8 runs: its labels are grey for one frame (the
  window is not active yet), and a status text appears and goes. The calculator, 1 run: its text
  caret blinks where the test did not expect it.
- **Labels that were wrong.** 6.55 called VS Code's 9 of 40 and Chrome's 1 of 40 "focus colour
  changes". They are not: the window buttons (and Chrome's toolbar icons) are missing for one or two
  frames and then appear. That is a small real flash.
- **A revised rule** gets 1593 of 1600 right: 0 misses and 7 false alarms on these runs. It is not
  yet in spawn-at itself.

For the person using spawn-at: the released X11 rule flashes a little more often than 6.55 said
(ffplay too). The marker version's counts stand, but its "focus changes" in VS Code and Chrome are
small half-drawn frames.

## How the truth was found

Each of the 1600 runs got a label, real flash or not, from these checks:

- **Every run the test flagged for the built version (123), every flagged frame, by eye** at full
  size: 114 real, 9 not.
- **The test's flags for `main` (423 runs):** a sample of 68 by eye, all 68 real. The rest agree with
  a second, separate judge written with OpenCV (an image library). It measures colour difference the
  way the eye does (CIE Lab colour distance over 10) and asks for a group of at least 16 changed
  pixels.
- **Passed runs:** every frame with a change only in the title bar area (31 frames) by eye, 17 real;
  40 frames with a change only where a caret or spinner sits, all 40 a caret, spinner or cursor;
  24 random passed runs by eye, all 24 finished.
- **Frames that changed too little to count** (under 24 of 255): none changed more than 0.032% of the
  window by more than 8.
- **The last picture of every run** was compared with the usual last picture of that app and size,
  to find windows still unfinished when the capture ended. Only runs already flagged, and the clear
  kitty under load (it shows the load windows behind it), differ.

## Accuracy per app

The original rule against the revised one. "Right" counts runs where the rule and the truth agree.
Only rows where a rule was wrong are listed; every other row is right in every run.

| App | Version | Load | Runs | Real flashes | Original: wrong | Revised: wrong |
| :-- | :-- | :-- | --: | --: | :-- | :-- |
| ffplay, black video | main | quiet | 40 | 15 | 15 missed | 0 |
| kitty, clear | main | busy | 20 | 19 | 1 missed | 0 |
| Calculator | built | quiet | 80 | 0 | 1 false alarm | 1 false alarm |
| Qt 6 Assistant | built | quiet | 160 | 30 | 4 false alarms | 3 false alarms |
| Qt 6 Assistant | built | busy | 20 | 11 | 4 false alarms | 3 false alarms |
| **All 40 setups** | | | 1600 | 553 | **25 wrong** | **7 wrong** |

The full table with every app is in the evidence folder (`data/accuracy-table.md`).

## Planted flashes

To test for misses on purpose, 183 clean passed runs were copied 7,770 times, each with one made-up
bad frame (MEASURED). Both rules found 429 of 429 copies with a white, clear or half see-through
window, a 5% or 1% patch, or an 8x8 or 4x4 change.

| Planted bad frame (one frame) | Original | Revised |
| :-- | --: | --: |
| Top 40 px black (title bar not drawn) | 0 of 429 | 429 of 429 |
| Top 40 px white (title and buttons gone) | 0 of 429 | 429 of 429 |
| Whole window 16 levels off | 0 of 429 | 429 of 429 |
| Black window, or old layout | 393 of 429 | 429 of 429 |
| Content shifted by 2 px | 393 of 429 | 393 of 429 |
| 3x3 dot (9 pixels) | 0 of 429 | 0 of 429 |
| Change inside a named spot | 0 of 243 | 0 of 243 |

The 36 shifted copies both rules miss are ffplay, where only the title text moves by 2 px.

Neither rule can find a window that is white for the whole capture, or a single wrong but not empty
picture: both compare a run with itself. Neither finds a 3x3 dot (under the 16-pixel minimum); we
guess a person would not see one either.

## The revised rule

The empty test stays. The per-pixel test changes in three ways:

1. **The title bar area is judged.** A frame counts when 2% or more of it is empty (see-through, black
   or desktop blue) but is not empty at the end, when 25% or more of it changed, or when a title or
   window button is still missing (flat where the final picture has a drawing). A window turning
   active changed it by at most 4.2% and made none of it empty.
2. **A faint change counts:** 2% or more of the window changed by more than 8 of 255.
3. **A caret line, or a small change that keeps the same shapes in other colours, does not count.**

Two versions were dropped on the way. One also let a small removed item pass (for Qt's status
text); it then found only 25 of 429 planted 1% patches. One without the missing-title check found a
white title bar in only 74 of 429 copies.

**Caution.** The 2% and 25% limits were chosen from these same pictures. Before we trust "0
misses", a new batch must be judged by eye first.

## What was not run

- No new capture, no live session, no real screen and no camera. The camera check is a separate run.
- Xorg, other GNOME versions, the main laptop.
- Not every flagged `main` run was looked at by eye (68 of 423).
- spawn-at's own flash watch (draft pull request #113) still uses the original rule.

## Corrections made by this run

- [6.55](/spawn-at/experiments/6-55-x11-marker/) and [How we look for flashes](/spawn-at/project/flash-detection/):
  main ffplay 15 of 40, not 0 of 40; VS Code and Chrome running are missing buttons, not focus changes;
  the calculator's run is not a flash; Qt 6 built is 30 of 160 quiet and 11 of 20 busy, not 34 and
  15; busy main kitty is 19 of 20, not 18.

## Sources

- `docs/evidence/flash-detector-01/README.md`: what the run was and how to read the files
- `docs/evidence/flash-detector-01/findings.md`: how the truth was found, every table, corrections
- `docs/evidence/flash-detector-01/data/runs.csv`: one row per run, with both rules and the truth
- `docs/evidence/flash-detector-01/data/accuracy-table.md`: accuracy for every app and version
- `docs/evidence/flash-detector-01/data/planted.csv`: one row per planted copy
- `docs/experiments/2026-12-26-flash-detector-check-05.md`: the full record, every choice and how to
  undo it
- `docs/TEST_LOG.md`, section 6.57
