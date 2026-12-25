---
title: "6.52 Can a helper that also reads window edges stop the X11 blank window?"
---

**Status:** open. The run stopped before the end, after two GNOME Shell crashes.

**Run date:** 2026-12-21 to 2026-12-22.

**Machine:** main laptop (GNOME Shell 46.0, Ubuntu 24.04.5). Full specs are on the
[experiments index](/spawn-at/experiments/).

**What we asked.** An X11 window can appear empty for a moment after spawn-at resizes it. Round 1
tried a small program outside GNOME Shell that watches the window and says when the app has drawn. It
helped, but failed our pass rule. Round 2 asked whether a version that also checks the window edges
would pass.

**What we did.** We ran a private GNOME Shell and compared main with a test copy of the extension that
waits for the helper, for at most 250 ms. We made 40 runs per app setup and version (80 for the
calculator), over 12 setups.

**What we found and how sure we are.** The helper cut blank runs from 163 to 28 of 520, but it did not
pass the rule set in advance, so nothing was built into spawn-at. These counts are reported by the
session that ran them and were not re-checked. The stricter pixel test of round 1 was not applied, so
both counts may be too low.

## Result

| Count, over 520 runs each | main | with the helper | How sure |
| :-- | :-: | :-: | :-- |
| Blank window (the older test) | 163 | 28 | reported |
| Helper reached its 250 ms limit | 0 | 128 | reported; recounted as 127 (MEASURED) |
| Old-size frame seen | 1 | 7 | reported |
| Wrong final size | 48 | 52 | reported |

- **Black or clear windows** (ffplay with a black video, kitty with a clear background, xterm on
  black) reached the limit in 120 of 120 runs (MEASURED). The helper cannot tell black content from
  nothing drawn.
- **Worse than main** (reported): the text editor's first start was blank in 16 of 40 runs against 2;
  the calculator in 9 of 80 against 0; Chrome's first window came 75 ms later.
- **Edge check** (MEASURED): the first try looked inside the see-through shadow around GTK windows, and
  90 of 120 runs reached the limit. Looking inside the shadow border instead: the image viewer 0 of
  20, the text editor 2 of 40.
- **Noise marker, dropped** (reported): to handle black windows we tried painting known random pixels
  into the hidden window. They showed on screen in 7 of 120 runs one way and 1 of 32 the other way, so
  the idea was dropped.

## The two crashes

| When | Which Shell | What happened | How sure |
| :-- | :-- | :-- | :-- |
| 21 Dec 19:35 | the real desktop's | An X error `BadWindow` on a `SendEvent` request, then "crashed with signal 5". No test batch was running. The owner says this is a known GNOME (Mutter) crash. | MEASURED; "known crash" is the owner's statement |
| 22 Dec 00:18 | the private test one | In the first ffplay run with a 10,000 ms limit: the extension touched a window that was already gone, Mutter logged `meta_window_get_work_area_for_monitor: assertion 'which_monitor >= 0' failed`, then `meta_window_get_workspaces: code should not be reached`, and the Shell stopped. | MEASURED |

HYPOTHESIS, not tested: the long wait let the window close while the extension still held it hidden.
This was the test copy of the extension. The crash was not investigated further.

Update (2026-12-26): the private Shell crash was explained in [6.56](/spawn-at/experiments/6-56-x11-longhold-crash/)
(a window that closed during the wait was still moved; Mutter then aborts).

## What it means

- Nothing changed in spawn-at. There is no new setting and nothing to update.
- A helper outside the Shell still looks useful for apps that draw late, but it costs the full limit on
  apps whose real content is black or see-through.

## Not sure

- Every "reported" number: the per-run files stayed on the main laptop.
- Why the recount gives 127 limit hits and the report 128.
- Why the helper did worse than main on two apps.
- What caused either crash.

Update (2026-12-26): the private Shell crash was explained in [6.56](/spawn-at/experiments/6-56-x11-longhold-crash/)
(a window that closed during the wait was still moved; Mutter then aborts).

## Not run

- The 10,000 ms limit after its first 81 runs.
- The synthetic slow-start windows at 250 ms, and the check on one processor core.
- The 1000, 1500 and 4000 ms limits did run (160 runs each, MEASURED), but their blank counts were not
  analysed.
- A real screen, Xorg, other GNOME versions, the GNOME 42 to 44 extension.

## Corrections

**Correction (2026-12-23).** The run's progress log named only the work-area assertion for the second
crash. The log also holds the `meta_window_get_workspaces` line, which is where the Shell stopped.

**Correction (2026-12-23).** The first summary of this run said the other time limits and the slow
windows were not run. The logs show the 1000, 1500 and 4000 ms limits did run, slow windows included.

**Correction (2026-12-23, from [6.53](/spawn-at/experiments/6-53-x11-helper-gnome-50/)).** The
10,000 ms limit never held a window for 10 seconds. spawn-at shows any hidden window after 6 seconds.
Correction (2026-12-26, from [6.56](/spawn-at/experiments/6-56-x11-longhold-crash/)): that is true for
what the screen showed. The placement still waited the full 10 seconds and then moved the window, and
that is when the crash came.

**Note (2026-12-23).** [6.53](/spawn-at/experiments/6-53-x11-helper-gnome-50/) repeated the comparison
on another machine with GNOME 50.1. The same crash happened there. The helper was not blank more often
than main on the text editor or the calculator.

## Sources

- `docs/evidence/x11-blank-frame-04/README.md`: machine, files and columns
- `docs/evidence/x11-blank-frame-04/findings.md`: the method, both crashes, labels for each number
- `docs/evidence/x11-blank-frame-04/data/`: limit hits per run, crash lines, tool hashes
- `docs/experiments/2026-12-21-x11-xwatch-helper-02.md`: the experiment record
- `docs/TEST_LOG.md`, section 6.52
