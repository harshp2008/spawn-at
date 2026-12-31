---
title: "Findings"
---

What was measured, how, and what each result cannot tell you. All numbers come from the
repository's test logs. They were taken on **one machine** (GNOME Shell 46, Wayland, one monitor)
with the **project's own test window**, not with real applications, unless a line says otherwise.
None of them was captured from the screen.

## How a "flash" is decided

The test window writes its own events to a file with the system's monotonic clock: when it first
paints, and when it is resized or moved. With the protocol dump turned on (the default), the paint
time is the client's `wl_surface.commit` on the Wayland wire. The GNOME extension logs when it
cloaks and reveals the window, using its own clock. The harness ties the two clocks together by
bracketing the log switch with timestamps; the uncertainty measured for that was 1.5 to 3.0 ms.

A run counts as a flash when the reveal came before the client's first paint at the final size, or
the size or position changed by more than 2 pixels within 1500 ms after the reveal. A reveal that
precedes the paint by at least one frame period (16.7 ms at 60 Hz) is labelled `certain`; a smaller
lead is `possible`.

Limits: this is "wire time", the optimistic bound. It says nothing about what the compositor drew in
a given frame. No one captured pixels. A run with no flash means no late paint was found, not that
none can happen.

**Correction (2026-12-31).** "No one captured pixels" is true for the measurements on this page up to
Sway. Since then a phone camera has filmed the screen: see "Filmed with a phone camera" below.

## GNOME Wayland: the ready-wait against the old rule

Two measurements, same method: the test window anchored bottom-right and asked for a smaller size
(400x300 to 200x150, spec `bottom-right-smaller`) and a larger one (`bottom-right-larger`); the old
30 ms rule (arm A) against the default ready-wait (arm D), alternating each run, in one login. "Loaded" means 22 busy threads
(`xtask burn-cpu`) after a 70 s warm-up.

| | Old rule | Ready-wait (default) |
| :--- | :--- | :--- |
| Idle, first measurement | 0 of 20 flashed | 0 of 20 |
| Loaded, first measurement | **26 of 40** flashed | **0 of 40** |
| Loaded, repeat after other changes | 27 of 40 | 0 of 40 |
| Idle, repeat | 0 of 40 | 1 of 40 (hit the 250 ms cap, cause unknown) |
| Loaded cloak median (ms), first | 45.3 | 66.8 |
| Loaded cloak median (ms), repeat | 48.9 | 56.2 |

Reading it:

- Under load the ready-wait stopped the flashes in these runs. Idle there was nothing to separate.
- The price is that the window is hidden longer under load. The two measurements put the increase at
  21.5 ms and 7.3 ms at the median; the medians varied between batches, and no one repeated an
  identical batch to measure that spread.
- Idle there is no difference in cloak time (about 19.5 ms median in both arms, first measurement).
- The old rule's loaded flash rate is not a constant of nature: other logins gave 15 of 20
  (the baseline login, `TEST_LOG.md` 6.18 table) and 40 of 40 (`TEST_LOG.md` 6.19, line 862). The log suggests a difference between logins; the cause was not examined.
- In the repeat, 1 of 40 idle ready-wait runs hit the 250 ms cap: the app did not answer in time, the
  window was revealed at its old size and corrected 49 ms later. The cause of the stall was not found.

## Apps that cannot answer

A test window that is told to answer late, or never, shows what the cap does:

- An app **already at its minimum size** cannot answer a resize. The ready-wait then runs to
  `wait.cap_ms`: about +230 ms in one test.
- An app that **never answers** (hung) behaves the same.
- A `--resize-delay-ms` test window that answers after the cap is revealed at its old size and
  corrected afterwards, so it flashes; with the old rule it flashed too.

## Real applications

A few runs each, Wayland only: `gnome-text-editor`, `nautilus`, `gnome-terminal`, `zenity`, `firefox`.
Firefox flashed in 6 of 6 runs under the old rule. The README states that the ready-wait
measurements above used the test window, not real apps; the documented minimum-size evidence
covers the test window, `gnome-text-editor`, `zenity` and `firefox`. `zenity --text-info` has a real minimum of about 300 by
201, found while checking an earlier wrong claim of 300 by 400.

## X11 and XWayland

All of the signals tried to detect an X11 client's paint failed on the test window; the X11 flash
numbers are "possible" almost always because the reveal precedes the paint by construction. The
table and the numbers are on [X11 and XWayland](/spawn-at/environments/x11-xwayland/).

## Filmed with a phone camera (GNOME 50.1 Wayland)

On 2026-12-31 a phone on a tripod filmed the old laptop's screen in slow motion (about 200 pictures
a second; the screen shows 60) while spawn-at opened windows. spawn-at was the installed DEV BUILD
0.2.4 (`777867c-dirty`), not v0.2.5; one monitor; Chrome, VS Code and GNOME Calculator ran as
native Wayland windows. The rig draws planted flashes itself to check that it can see them.

| What | Clips | Result |
| :--- | ---: | :--- |
| Planted flash, 1 or 2 frames, at two corners | 50 | 50 found (after a fix to the analysis; before it, 7 of 10) |
| GNOME Calculator | 10 | 10 clean |
| Chrome | 20 | 19 clean, 1 flash of 1 frame at its own place |
| VS Code | 10 | 2 clean, 5 with 1 frame of an empty window at its own place, 2 no window (spawn-at timed out), 1 cannot judge |

No window was shown in a wrong place in any of the 40 app clips. Chrome's growing first frames are
GNOME Shell's own open animation, which every window gets; the rig counts them apart. A clean clip
is not proof of no flash at the window's own place: in 45 of 46 clean clips some frames were seen
only half. The work is on draft pull requests #124 and #125, not merged. Record:
[flash-truth-missed-plants-01](https://github.com/harshp2008/spawn-at/tree/exp/flash-truth-missed-plants/docs/evidence/flash-truth-missed-plants-01)
(experiment pages 6.64 and 6.65 are on those pull requests).

**Correction (2026-12-31).** Harsh decided that a full-size window appearing at its own final place
for a frame (fading in, or drawn empty) is the window opening, not a flash. Judged again with that
rule (draft pull request #128, FLASH-MATRIX-DETECTOR-01), the Chrome frame and the 5 VS Code frames
in the table above are openings. Chrome: 20 of 20 clean. VS Code of 10: 7 clean, 0 flash, 2 no
window, 1 cannot judge. The planted flash judged with them was still found.

## Sway

62 live checks passed on a private headless Sway 1.9, and 15 catalog specs passed. These check
positions and commands, not timing: **the one-frame flash that Sway can have has not been measured**,
and the harness's flash analysis cannot run there. See [Sway](/spawn-at/environments/sway/).

## What no result covers

- GNOME versions other than 46; multi-monitor; fractional scaling.
- Qt and Electron apps; Chrome (never matched).
- Anything under a different Shell build or a different login than the logs describe.
- Pixels on screen. (Correction 2026-12-31: now filmed once, on GNOME 50.1 with a DEV BUILD; see
  above. Still not filmed: GNOME 46, X11, XWayland, v0.2.5.)

**Correction (2026-10-31).** The line above says Chrome was never matched. That is wrong. In run 04,
the texture gate matched in 20 of 20 Chrome runs, after a median of 9 to 13 ms and at most 58 ms.
Chrome's remaining problem is blank frames at the right size: 18 of 20 runs before the gate and 18 of
20 after it (MEASURED, `docs/evidence/x11-flash-04/findings.md`, on branch `exp/x11-flash-03`).

## Sources

- `README.md` ("How well it works"). Its pointer says `docs/TEST_PLAN.md` sections 6.22 and 6.23; the two measurement pairs above are in `docs/TEST_LOG.md` sections 6.23 and 6.30 (the plan only links there)
- `docs/TEST_LOG.md`, 6.19 (login-to-login variation), 6.22, 6.23 and 6.30
- `docs/TEST_COVERAGE_AUDIT.md`, section 4.2 (how flash is computed; X11 and XWayland run counts)
- `docs/TEST_PLAN.md`, section 6.0 (the zenity minimum) and 7
- `docs/DESIGN_READY_WAIT.md`, section 12
- `docs/DESIGN_SWAY.md`, section 5
