---
title: "6.60 Can the X11 marker stop XWayland apps from showing a frame laid out for another size?"
---

**Status:** open (draft pull request #120)

**Run date:** 2026-12-26

## Summary

**What we asked.** With the experimental setting `wait.x11_marker`, XWayland windows no longer flashed empty. But Qt 5,
Qt 6 and VS Code still sometimes showed one or two frames laid out for the size they had before `spawn-at` resized them.
Can the marker wait until the picture is really the one for the new size, on an idle and on a busy laptop?

**What we did.** We traced what the programs draw after a resize, inside a private GNOME Shell 50.1 with no screen,
separate from the desktop in use. Then we changed the marker helper in six steps. We compared the version before
(`d167a03`) with the new one (`ba1bcc7`) on 12 apps, 40 runs each on an idle laptop and 20 runs each under the same
fixed load as record 6.55. Every frame the Shell showed was saved and compared pixel by pixel with the settled frame.

**What we found and how sure we are.** Frames laid out for another size went from 25 of 480 runs to 0 of 480 when idle,
and from 33 of 160 flagged runs to 1 of 160 under load (that one was the app moving a row of its own contents tree).
Qt windows now appear about 45 to 49 ms later when idle, and about 74 to 81 ms later under load. The other apps are 0 to
19 ms later. These numbers come from one laptop and a private test session, not from the real screen.

## Result

| App | Before, idle | After, idle | Before, busy | After, busy |
| :-- | --: | --: | --: | --: |
| Qt 5 (Qt Assistant) | 16 of 40 | 1 of 40 | 14 of 20 | 1 of 20 |
| Qt 6 (Qt Assistant) | 17 of 40 | 0 of 40 | 16 of 20 | 0 of 20 |
| VS Code | 3 of 40 | 0 of 40 | 2 of 20 | 0 of 20 |
| Chrome, running | 0 of 40 | 0 of 40 | 1 of 20 | 0 of 20 |
| Chrome first start, text editor, eog, kitty | 0 of 40 each | 0 of 40 each | 0 of 20 each | 0 of 20 each |
| calculator, ffplay, xterm (idle only) | 0 of 40 each | 0 of 40 each | not run | not run |

The Qt 5 runs left after the change are Qt Assistant moving one row of its own contents tree as it finishes loading.
That is the app changing its own content, not a frame for another size. The busy Chrome run before the change was an
empty frame: the helper's answer reached the Shell after its 150 ms limit.

What it costs (median time from the resize to the window being shown):

| App | Before | After |
| :-- | --: | --: |
| Qt 5, idle | 47.0 ms | 96.3 ms |
| Qt 6, idle | 49.2 ms | 94.3 ms |
| eog, idle | 103.8 ms | 122.4 ms |
| VS Code, idle | 101.7 ms | 111.2 ms |
| Chrome running, idle | 53.3 ms | 61.0 ms |
| Chrome first start, idle | 209.0 ms | 215.2 ms |

## What it means for you

If you turn on `wait.x11_marker`, Qt and Electron apps should no longer show their old layout for a frame, and Qt
windows appear about a twentieth of a second later. The setting is still off by default and not in a release.

## Why

The first picture a program draws after a resize is often still for its old layout, even into an empty window. Qt
draws its whole window several times and moves its panels in a later drawing. VS Code first sends its old frame cut
down to the new size. Mutter never asks these programs for the "I have drawn at the new size" signal, so the helper
has to tell from the picture. For apps whose window declares rounded corners (Chromium, Electron), the helper now waits
until those corners are see-through: an opaque corner means old content cut down. For windows that declare no shape
(Qt and other plain X11 apps), it waits until the program has stopped drawing for 40 ms, at most 100 ms.

## Not tested

A normal desktop session; the real screen; other GNOME versions; X11 sessions; other Qt or Electron apps.

## Sources

- `docs/TEST_LOG.md`, section 6.60
- `docs/experiments/2026-12-26-zero-flash-06.md`
- `docs/evidence/zero-flash-01/findings.md`
- `src/platform/linux/x11_marker/window.rs` (`fits_shape`, `still_drawing`, `QUIET_MS`, `SHAPE_MAX_MS`),
  `src/platform/linux/x11_marker/patches.rs` (`Marker::plan`, `drawn`)
