---
title: "6.64 With a real camera, is a planted flash found, and do real apps flash?"
---

**Status:** closed

**Run date:** 2026-12-31

**Correction (2026-12-31).** This run found the planted flash in 7 of 10 clips and guessed that the
camera had seen too little of it. That guess was wrong: the camera saw it fully, and the analysis
missed it because its "before" picture already showed the planted window. After the fix, the same
10 saved clips give 10 of 10. See
[6.65](/spawn-at/experiments/6-65-flash-truth-missed-plants/).

**Correction (2026-12-31).** The Chrome frames below are not Chrome's first drawing. They are GNOME
Shell's own open animation: a new window grows from the bottom centre of its place over 150 ms.
6.65 counts them as "opening", not as flashes, and Chrome is then 10 of 10 clean. The VS Code and
test window frames are as described here. Superseded in part by 6.65.

## Summary

**What we asked.** With the phone on a tripod filming the old laptop's screen, is a planted
one-frame flash at the top-left corner found? And when spawn-at opens real apps, do they flash?

**What we did.** A Galaxy A55 filmed the screen in Samsung's Slow motion mode (1280x720, about 200
pictures per second; the screen shows 60 frames per second) while windows opened: the rig's own
planted flash, its test window, and blank Chrome, VS Code and GNOME Calculator windows opened through
spawn-at (the installed DEV BUILD 0.2.4). The laptop turned each clip into a verdict. Real clips
needed 8 fixes to the analysis and the runner first.

**What we found and how sure we are.** 94 of 94 clips were filmed and checked. The planted flash
was found in only 7 of 10 clips, so on that day a "clean" from the camera was not proof (see the
correction above). No real app window was shown in a wrong place in any of 20 clips. Chrome and
VS Code showed one or two frames of their own first drawing at the final place.

## Result

Round 2, 5-second clips, judged with `--luma --shift-px 1`:

| App | Clips | Flash | Clean | Cannot judge |
| :-- | --: | --: | --: | --: |
| Planted flash at 0,0, 1 frame | 10 | 7 (each at the planted frame) | 3 | 0 |
| Planted clean | 5 | 0 | 5 | 0 |
| Chrome, new profile | 5 | 5 (content) | 0 | 0 |
| Chrome, same profile | 5 | 4 (content) | 1 | 0 |
| VS Code | 5 | 4 (content) | 0 | 1 |
| GNOME Calculator | 5 | 0 | 5 | 0 |

"Content" means the window was at its final place but showed something else for a frame: here
the app's own first paint (VS Code empty for one frame, Chrome partly drawn). No frame was
"misplaced" (drawn somewhere else).

The long session's 20 planted clips drew nothing (a quoting bug in the plan) and became
static-screen checks: 20 of 20 "no window". The test window: 29 of 30 clean and 1 flash (one frame
of its own first paint at the final place).

## What it means

- spawn-at did not put a real window in a wrong place in any filmed clip (0 of 20).
- Chrome and VS Code still show one or two frames of their own drawing as they open. That is the
  app, at the right place; spawn-at does not hide it.
- The 7 of 10 meant the camera's verdicts could not yet be trusted. That is fixed in 6.65.

## Not sure

- Whether a person notices the Chrome and VS Code first-paint frames at normal speed.
- Whether the moire the camera sees on the screen hides small changes.

## Not run

- The flash watch (not installed, so not graded).
- XWayland (Chrome and VS Code ran as native Wayland windows), X11, other GNOME versions, the new
  laptop, the rig's own phone app.

## Corrections

- 2026-12-31: the cause of the 3 missed planted flashes; see the correction at the top.
- 2026-12-31 ([6.66](/spawn-at/experiments/6-66-flash-matrix/)): "no real app window was shown
  in a wrong place" was never checked. The rig judges the frames during a launch, not where the
  window ends up. This run's journal has spawn-at's line "Window is oversized (801x1139)" for VS
  Code: GNOME reported a stale minimum size, and spawn-at placed VS Code for that size. With 0.2.5
  the same command ended 253 px too high in 10 of 10 launches. Where VS Code ended in this run was
  not recorded. Fixed in 0.2.6.

## Files

- [README](https://github.com/harshp2008/spawn-at/blob/main/docs/evidence/flash-truth-session-01/README.md)
- [findings](https://github.com/harshp2008/spawn-at/blob/main/docs/evidence/flash-truth-session-01/findings.md)
- [raw data](https://github.com/harshp2008/spawn-at/tree/main/docs/evidence/flash-truth-session-01/data)

## Sources

- `docs/TEST_LOG.md`, section 6.64
- `docs/evidence/flash-truth-session-01/findings.md`
