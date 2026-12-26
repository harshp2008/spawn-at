---
title: "6.59 Can a phone filming the screen say for sure whether a window flashed?"
---

**Status:** open

**Run date:** 2026-12-26

## Summary

**What we asked.** spawn-at's own flash checks look at the window from inside the desktop, so they
can be wrong in the same way the desktop is. A camera looking at the real screen cannot. Can a phone
on a tripod, filming in slow motion, tell for each run whether the window flashed? And can that
answer be used to grade the flash watch?

**What we did.** We built the whole rig: a full-screen overlay with corner markers and a frame
counter, a runner that starts the phone and launches each command, a phone app that records on
command, the analysis and the grading. The phone was not connected, so we tested the analysis with
synthetic clips: pictures of the overlay and a window, seen at an angle with noise, whose flashes we
know because we drew them.

**What we found and how sure we are.** On synthetic clips the analysis gave the right answer in all
10 cases and in both cases that went through real H.264 video files, including the screen frame
the flash was in. That shows the method works on clean, made-up pictures. It does not show it works
with a real camera: nothing here came from the phone.

## Result

| Case | Verdict | Flash frame found |
| :-- | :-- | :-- |
| Clean window | clean, every frame seen | not needed |
| Window drawn at the wrong place for 1 frame | flash (misplaced) | yes |
| Black rectangle for 2 frames | flash (content) | yes |
| White rectangle for 2 frames | flash (content) | yes |
| No window | no window | not needed |
| Blended and torn pictures, clean and misplaced | clean; flash | yes |
| 1 picture per screen frame, every 4th torn | clean, but not every frame seen | not needed |
| Clip that starts after the launch | cannot judge | not needed |
| Window that grows and fades in at its place, 5 frames | clean (3 frames taken as the animation) | not needed |
| H.264 video at 240 fps, misplaced | flash (misplaced) | yes |
| 6 runs of 2 apps from video files, then graded | 6 of 6 as made, grade as made | yes |

| Check | Result |
| :-- | :-- |
| Overlay in a private headless Sway | 240 of 240 frames; 224 of 239 gaps between 15 and 17 ms |
| Phone app tests (on the laptop, not a phone) | 19 of 19 pass |
| `spawn-at-verify` tests | 682 passed, 0 failed, 7 ignored |
| Other Rust tests | 772 passed |
| Node tests | 293 of 293 |

## What it means

- Nothing changes for someone using spawn-at yet. The rig is a developer tool; it is not in the
  release.
- Once the phone is on the tripod, each run of a session gets a verdict and the frames as proof.
  The steps are in [Design: flash truth rig](/spawn-at/project/design-flash-truth-rig/), section 8.
- Until then no flash figure on this site comes from a camera.

## Not sure

- Whether the phone gives 240 frames per second to an app other than Samsung's camera. Web sources
  say it does at 720p; the app checks it on the day.
- The thresholds (40 levels of 255, 0.2% of the stage, 5% of the window) were set on synthetic
  clips only. A real camera adds blur, compression and screen flicker.
- Whether GNOME plays its open animation for windows spawn-at places, and whether the real animation
  matches the grow-and-fade the analysis expects.

## Not run

- The phone, and the app on a phone.
- The overlay on GNOME and on the screen under test (only in a private headless Sway).
- Real clips, and the flash watch's real records (the flash watch is not merged yet).
- X11, XWayland, other GNOME versions.

## Corrections

none

## Files

- [README](https://github.com/harshp2008/spawn-at/blob/main/docs/evidence/flash-truth-rig-01/README.md)
- [findings](https://github.com/harshp2008/spawn-at/blob/main/docs/evidence/flash-truth-rig-01/findings.md)
- [raw data](https://github.com/harshp2008/spawn-at/tree/main/docs/evidence/flash-truth-rig-01/data)

## Sources

- `docs/TEST_LOG.md`, section 6.59
- `docs/evidence/flash-truth-rig-01/findings.md`
- `docs/DESIGN_FLASH_TRUTH_RIG.md`
- `crates/spawn-at-verify/src/truth/`, `crates/spawn-at-verify/tests/truth_analyse_test.rs`,
  `crates/spawn-at-verify/tests/truth_e2e_test.rs`
