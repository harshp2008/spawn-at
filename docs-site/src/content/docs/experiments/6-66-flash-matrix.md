---
title: "6.66 Which apps flash when spawn-at opens them, per toolkit?"
---

**Status:** open (the camera check of 0.2.6 and session B are not filmed yet)

**Run date:** 2026-12-31

## Summary

**What we asked.** Which toolkits and apps flash when spawn-at opens them, on Wayland and on
XWayland? Does the built-in flash watch (a check inside the extension that compares the first
pictures of a window with its final one) see what the camera sees?

**What we did.** A phone filmed the screen in slow motion while spawn-at 0.2.5, the installed
release, opened 20 kinds of window 10 times each on GNOME 50.1 on the old laptop. Planted test
flashes checked that the camera finds what it should. The flash watch ran on the same apps in a
private, headless GNOME Shell. When VS Code ended in the wrong place, we found the cause, fixed it
and measured the fix in the private Shell. We also measured a wait for an app's first full
picture against fixed delays.

**What we found and how sure we are.** Most toolkits open without a flash, 10 of 10. VS Code
ended 253 px too high in 10 of 10 launches with 0.2.5; the fix in 0.2.6 puts it on target in 10 of
10 in the private Shell. Tauri, and Electron on XWayland, show their window in the right place
before the page is drawn. The flash watch agrees with the camera for 14 of 17 apps once small
redraws are ignored. The 0.2.6 fixes are not yet filmed on the desktop.

## Result

Camera, live desktop, spawn-at 0.2.5, 10 launches per row:

| App | Result |
| :-- | :-- |
| Planted flashes (controls) | 40 of 40 found; 10 of 10 clean plants clean |
| Qt 5, GTK 3, GTK 4 (Wayland and XWayland), Qt 6 Wayland | no flash, 10 of 10 each |
| Calculator, Nautilus, terminal, Chrome, Electron Wayland | no flash, 10 of 10 each (GNOME's open animation in some) |
| Qt 6, XWayland | 1 of 10 with one half-drawn frame, about 25 ms |
| Tauri (Wayland and XWayland), Electron XWayland | 10 of 10: right place, page drawn 100 to 300 ms later |
| Firefox | 10 of 10 wider than asked for 50 to 115 ms |
| VS Code | 10 of 10 ended 253 px above the asked spot |

VS Code's wrong spot, private Shell, same binary, only the extension changed:

| Extension | VS Code on target | 16 other apps on target |
| :-- | --: | --: |
| 0.2.5 | 0 of 10 | 48 of 48 |
| 0.2.6 | 10 of 10 | 48 of 48 |

Wait before showing a resized window, private Shell, the flash watch judging, flagged launches
of 10:

| App | No wait | Wait for the full picture | Fixed 33 ms | Fixed 50 ms |
| :-- | --: | --: | --: | --: |
| VS Code | 10 | 0 | 0 | 0 |
| Electron XWayland | 10 | 10 | 10 | 10 |
| Tauri Wayland | 10 | 10 | 10 | 10 |
| Electron Wayland | 1 | 0 | 0 | 0 |
| Added time | 0 | VS Code 9 to 17 ms, others 0 | 33 ms | 50 ms |

Flash watch against the camera, per app (not the same launches): same answer for 12 of 17 apps,
14 of 17 when a change must cover a quarter of the window (draft PR #131).

## What it means

- For most apps spawn-at 0.2.5 opens the window in place without a flash.
- VS Code users on GNOME 50 got the window in the wrong place. 0.2.6 fixes that, and waits 9 to 19
  ms for VS Code's first full picture. Other apps do not wait.
- Tauri apps, and Electron apps under XWayland, draw their page late. spawn-at puts the window in
  the right place; a short wait does not hide the late page.

## Not sure

- Whether VS Code reads the stale minimum every time depends on timing (a guess); an earlier run
  with 0.2.4 centred it.
- Why the flash watch misses Tauri on XWayland.
- Whether Firefox's wide frames have the same cause as VS Code's (a guess; Firefox cannot run in
  the private Shell).

## Not run

- The live desktop with 0.2.6: it is not merged and installed yet.
- Session B: the same launches seen by the flash watch and the camera.
- VS Code and Firefox on XWayland (the project's rules allow XWayland only for its own test
  windows); GNOME 45 to 49; X11; the new laptop.

## Corrections

- This run corrects [6.64](/spawn-at/experiments/6-64-flash-truth-first-filmed-session/) and
  [6.65](/spawn-at/experiments/6-65-flash-truth-missed-plants/): "no real app window was shown in
  a wrong place" was never checked; VS Code's stale minimum is in both runs' logs.

## Files

- [README](https://github.com/harshp2008/spawn-at/blob/main/docs/evidence/flash-matrix-detector-01/README.md)
- [findings](https://github.com/harshp2008/spawn-at/blob/main/docs/evidence/flash-matrix-detector-01/findings.md)
- [raw data](https://github.com/harshp2008/spawn-at/tree/main/docs/evidence/flash-matrix-detector-01/data)

## Sources

- `docs/TEST_LOG.md`, section 6.66
- `docs/evidence/flash-matrix-detector-01/findings.md`
