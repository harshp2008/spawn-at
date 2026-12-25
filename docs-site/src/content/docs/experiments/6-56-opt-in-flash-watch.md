---
title: "6.56 Can spawn-at notice its own flashes during normal use, cheaply and privately?"
---

**Status:** open (built and tested in a private Shell; not yet run on a real desktop)

**Run date:** 2026-12-25

## Summary

**What we asked.** Our flash numbers come from test rigs. Does "no flash" hold on people's own
computers, with their apps and their load? We wanted an opt-in check that runs while spawn-at is
used normally, writes down on the computer when a window flashes and when it does not, with the
computer's facts at that moment, and sends nothing anywhere.

**What we did.** We built the [flash watch](/spawn-at/flash-watch/). The GNOME extension copies a
window's picture when it shows it and each time it redraws, for 1 to 1.5 seconds, and compares the
copies pixel by pixel in GNOME Shell's memory. The CLI joins the result with the computer's facts
into one line per spawn. We tested it in a private GNOME Shell 50.1 with no screen, apart from the
desktop in use, with small test windows of our own and the real CLI and extension.

**What we found and how sure we are.** With the final settings, the watch found 9 of 9 test
windows that flashed after they were shown, and judged 3 of 3 steady windows clean. It called
3 of 3 black and 3 of 3 animated windows "could not be judged", never a flash. With a 500 ms
watch it missed 2 of 6 windows that changed about 500 ms after they were shown, so the watch now
lasts at least 1000 ms. It added about 0.065 s of GNOME Shell CPU time per spawn. All of this is
one laptop, under a load of 7 to 11, with our own test windows; no real app and no real desktop.

## Result

| Window (900x640) | 500 ms minimum | 1000 ms minimum | 1000 ms, Shell shrinks |
| :-- | :-- | :-- | :-- |
| Draws its picture at once | 3 of 3 clean | 3 of 3 clean | 3 of 3 clean |
| White for 150 ms, then the picture | 3 of 3 flash | 2 of 3 flash, 1 clean | 3 of 3 flash |
| White for 600 ms, then the picture | 2 of 3 flash, 1 clean | 3 of 3 flash | 3 of 3 flash |
| A 30x30 grey patch for 600 ms | 2 of 3 flash, 1 clean | 3 of 3 flash | 3 of 3 flash |
| All black | 3 of 3 cannot judge | 3 of 3 cannot judge | 3 of 3 cannot judge |
| A square that moves every 16 ms | 3 of 3 cannot judge | 3 of 3 cannot judge | 3 of 3 cannot judge |
| Watch off | no record (2 of 2) | no record (2 of 2) | no record (2 of 2) |

| Cost, 12 spawns each (medians) | Watch on | Watch off |
| :-- | --: | --: |
| GNOME Shell CPU per spawn, before the change | 215 ms | 120 ms |
| GNOME Shell CPU per spawn, Shell shrinks the picture | 180 ms | 115 ms |
| Watch time on the Shell's main thread, per window (18 windows) | 7 to 68 ms | none |
| `spawn` time, median difference | 25 to 35 ms longer | |

## What it means

- If you turn the watch on, you get a local list of which programs flashed, when, and how busy
  the computer was. That list is what we lacked: a measure from real use, not only from our rig.
- A white or half-drawn window shown by spawn-at is caught when the change comes within about a
  second of the reveal. A later change is recorded as clean.
- Dark apps (terminals, video players) and animated windows are named "could not be judged". They
  do not raise the flash count.
- The cost is a fraction of a second of Shell CPU per spawn, and the spawn itself is not slower
  by more than the spread between runs.

## Not sure

- Whether the 150 ms white window that was judged clean once was really hidden by spawn-at's
  cloak. Its record shows one redraw after the reveal with the same picture, so we think so. We
  did not look at the pixels, because they are not stored.
- Whether GNOME Shell really shrinks the picture when asked (scale 1/s), or the CPU saving came
  from something else. The picture sizes were not logged.
- How the cost looks on a real desktop with a real graphics card, or on an idle laptop.

## Not run

- A real GNOME session, real apps, XWayland windows: the project's rules keep tests to the
  private Shell and our own test windows.
- The legacy extension (GNOME 42 to 44): it has no watch.
- Other GNOME versions than 50.1.
- Sending records anywhere: not decided ([options](/spawn-at/project/design-flash-watch-sending/)).

## Corrections

None.

## Files

- `docs/evidence/flash-diagnostics-01/findings.md`: the record of the run.
- `docs/evidence/flash-diagnostics-01/data/`: the records of each rig run, the spawn times and
  the Shell CPU and memory per spawn.
- [TEST_LOG 6.56](https://github.com/harshp2008/spawn-at/blob/main/docs/TEST_LOG.md).

## Sources

- `docs/TEST_LOG.md`, section 6.56
- `docs/evidence/flash-diagnostics-01/findings.md`
- `assets/gnome/modern/flash_watch.js`, `flash_compare.js`, `flash_capture.js` (the watch, the
  per-pixel test, the Shell calls)
- `crates/spawn-at-core/src/flash_watch.rs` (the records and the cause guess),
  `src/flash_watch.rs`, `src/commands/flash_watch.rs` (the files and the command)
