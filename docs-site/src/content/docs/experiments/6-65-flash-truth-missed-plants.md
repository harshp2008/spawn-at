---
title: "6.65 Why were 3 planted flashes missed, and does the fix find them?"
---

**Status:** closed

**Run date:** 2026-12-31

## Summary

**What we asked.** In [6.64](/spawn-at/experiments/6-64-flash-truth-first-filmed-session/) the
camera rig found a planted one-frame flash in only 7 of 10 clips. Why were 3 missed? Does a fix
find them? And what do real apps show when they are judged again and filmed again?

**What we did.** We looked at the 3 missed clips picture by picture, fixed the analysis, and added
tests built from those clips. We judged all 85 saved clips again. Then the phone filmed a new
round of 70 clips: planted flashes of 1 and 2 frames at two corners, and Chrome, VS Code and GNOME
Calculator opened through spawn-at (the installed DEV BUILD 0.2.4, on GNOME 50.1 on the old
laptop). The analysis build measured is `9dbfb3d`.

**What we found and how sure we are.** One cause for all 3 misses: the camera sees the top of the
screen about one frame early, so the analysis's "before" picture already showed the planted
window. After the fix, 50 of 50 planted flashes were found, in old and new clips. No real app
window was shown in a wrong place in any of 40 clips. Chrome's extra frames, called flashes in
6.64, are GNOME's own open animation.

## Result

Round 3, filmed 06:01 to 06:25, judged with `9dbfb3d`:

| What | Clips | Result |
| :-- | --: | :-- |
| Planted flash, 1 frame, at 0,0 and at 1250,540 | 20 | 20 found |
| Planted flash, 2 frames, at 0,0 and at 1250,540 | 20 | 20 found |
| Planted clean | 10 | 10 clean |
| GNOME Calculator | 5 | 5 clean |
| Chrome, new profile | 5 | 4 clean, 1 flash (1 frame at its place) |
| Chrome, same profile | 5 | 5 clean |
| VS Code | 5 | 2 clean, 1 flash (1 frame at its place), 2 no window |

The old clips, judged again:

| What | Clips | Before the fix | After |
| :-- | --: | :-- | :-- |
| Planted flash at 0,0 | 10 | 7 found | 10 found |
| Chrome | 10 | 9 flash | 10 clean |
| VS Code | 5 | 4 flash, 1 cannot judge | the same |
| Calculator | 5 | 5 clean | 5 clean |
| Test window | 30 | 29 clean, 1 flash | 30 clean |

GNOME's open animation: a new window grows from the bottom centre of its place, from see-through
to solid, in 150 ms, about 3 screen frames. The analysis calls a frame that fits this "opening",
not a flash, but only when the picture is inside the window's final place. A window that shows
anywhere else, even for one frame, is still a flash. 30 Chrome frames fit the animation. 16 more
frames (the test window and VS Code) are a full-size window fading in at its place; they are also
called "opening", while 5 VS Code frames that look the same are called flashes.

## What it means

- A window drawn in the wrong place for one frame is seen by the rig: 50 of 50.
- spawn-at put no real window in a wrong place in any filmed clip.
- Chrome's growing frames are GNOME, not spawn-at, and every app gets them.
- VS Code often shows one frame of an empty window at its place before it draws. That is VS Code.

## Not sure

- Clean verdicts are not complete: 45 of 46 clean clips had frames seen only in torn pictures, so
  a flash at the window's own place in such a frame could be missed.
- Whether the full-size fade at the window's place should count as a flash. Left to the owner.
- A dark camera band at the screen's sides made 2 false "misplaced" frames in 71 clips. Neither
  changed a verdict.
- 2 of 5 VS Code launches timed out in spawn-at ("did not appear within 2s").

## Not run

- XWayland and X11, other GNOME versions, the new laptop, the flash watch.

## Corrections

- 2026-12-31: 6.64's cause of the 3 misses and its "first paint" for Chrome; see the corrections
  on that page.
- 2026-12-31 (FLASH-MATRIX-DETECTOR-01): the project owner decided that a full-size window fading in at its
  own place for a frame is an opening, not a flash. With that rule (`own-place`), the 5 VS Code
  frames and the 1 Chrome frame counted as flashes above are openings. The planted flash judged in
  the same batch is still found. New counts: Chrome 20 of 20 clean; VS Code of 10: 7 clean,
  0 flash, 2 no window, 1 cannot judge; Calculator 10 of 10. The "Not sure" point about the
  full-size fade is settled.
- 2026-12-31 ([6.66](/spawn-at/experiments/6-66-flash-matrix/)): "no real app window was shown
  in a wrong place" was never checked. The rig judges the frames during a launch, not where the
  window ends up. Round 3's journal has spawn-at's line "Window is oversized (801x1139)" for VS
  Code: GNOME reported a stale minimum size, and spawn-at placed VS Code for that size. With 0.2.5
  the same command ended 253 px too high in 10 of 10 launches. Where VS Code ended in round 3 was
  not recorded. Fixed in 0.2.6.

## Files

- [README](https://github.com/harshp2008/spawn-at/blob/main/docs/evidence/flash-truth-missed-plants-01/README.md)
- [findings](https://github.com/harshp2008/spawn-at/blob/main/docs/evidence/flash-truth-missed-plants-01/findings.md)
- [raw data](https://github.com/harshp2008/spawn-at/tree/main/docs/evidence/flash-truth-missed-plants-01/data)

## Sources

- `docs/TEST_LOG.md`, section 6.65
- `docs/evidence/flash-truth-missed-plants-01/findings.md`
