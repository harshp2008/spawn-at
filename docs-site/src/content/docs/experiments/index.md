---
title: "Experiments"
---

One record for each experiment the project ran, written from `docs/TEST_LOG.md`. The log itself is a
long dated notebook that is not published here: it names the owner and local paths, and its raw
results live in directories under `scratch/` that git ignores. These pages are written, not copied.
"6.x" in an ID or a link is the section number in the experiment log (`docs/TEST_LOG.md`).

Each record opens with a short paragraph and a table (ID, date, build, verdict, raw results), then
has the sections What was tested, Result, Not verified and Sources. A field the log does not record
is written "not recorded". Where the log gives the commands only in prose the page says "exact
command line not recorded" and keeps the prose. Nothing was re-run to write these pages: every
number comes from the log.

**Build.** The log names the tree or binary it ran on as a commit hash (and sometimes a branch), not as
a version string. The output of `spawn-at --version` is recorded once, in section 6.30 (a regression
check, not an experiment), as `DEV BUILD` with the previous commit `acccca8`. Each record gives the
hash the log gives, or says it is not recorded, and does not infer a version from a hash. The
releases of that time (`v0.2.0-beta.1` and `v0.2.0-beta.2` were tagged on 2026-10-14) are not matched
to any experiment, because the log does not say which build was a release.

**Raw results.** The header of the log says its raw results and scripts are not in the repository:
the result directories (`scratch/p23r` to `scratch/p36r`) are archived outside it, and names such as
`verify-results/...` are gitignored working files. The throwaway clients, watchers and the shim used
in the X11 experiments are not in the repository either. The numbers in the log are what is kept.

## Machines

Two laptops run these experiments. Results from one are not comparable with results from the other.

**Records from 2026-12-23 on ran on OLD-LAPTOP unless they say otherwise. Records before that ran on
the main laptop.**

| Item | Main laptop | OLD-LAPTOP |
| :-- | :-- | :-- |
| Model | HP Laptop 15-fd1xxx | ASUS VivoBook X521FL |
| Processor | Intel Core Ultra 7 155H, 22 threads | Intel Core i7-10510U, 8 threads |
| Graphics | Intel Arc (Meteor Lake-P) | Intel UHD (CometLake-U GT2) and NVIDIA MX250 |
| Memory | 22 GiB | 7.1 GiB |
| System | Ubuntu 24.04.5 LTS | Ubuntu 26.04.1 LTS |
| Kernel | 7.0.0-56-generic | 7.0.0-56-generic |
| GNOME Shell | 46.0 | 50.1 |
| Mutter | 46.2-1ubuntu0.24.04.18 | 50.1-0ubuntu2.6 |
| XWayland | 23.2.6-1ubuntu0.8 | 24.1.10-1ubuntu0.1 |
| Built-in display | eDP-1, 1920x1080 | eDP-1, 1920x1080 at 59.98 Hz, scale 1.0 |

The main laptop's values were read on 2026-12-23. Private test Shells use their own virtual screen of
1920x1080, not the built-in display.

## GNOME placement and the late resize (2026-10-12)

| ID | Experiment | Verdict |
| :--- | :--- | :--- |
| [6.10](/spawn-at/experiments/6-10-placement-resize-specs/) | Placement resize specs | 29.7% and 99.4% in two isolated batches; late-resize bug |
| [6.11](/spawn-at/experiments/6-11-late-resize-fix-live/) | Live results after the late-resize fix | Idle 100%; loaded 66% on the printed rectangle |
| [6.11.1](/spawn-at/experiments/6-11-1-final-state-oracle/) | Final-state oracle and re-measure | 0 of 640 fail on the final rectangle; stale printed rectangle remains |
| [6.12](/spawn-at/experiments/6-12-why-revealed-at-pre-resize-size/) | Why the window is revealed at its old size | Mechanism found; "accept" recommended; no fix built |

## Flash detection and the Mutter investigation (2026-10-12 to 2026-10-13)

| ID | Experiment | Verdict |
| :--- | :--- | :--- |
| [6.13](/spawn-at/experiments/6-13-cloak-starves-frame-callbacks/) | Does the cloak starve frame callbacks (H4) | H4 not supported |
| [6.14](/spawn-at/experiments/6-14-mutter-api-and-arrival-wait/) | Mutter API leads and an arrival-wait simulation | Do not build the arrival wait with the cap as the only stop |
| [6.15](/spawn-at/experiments/6-15-flash-aware-verdict/) | Flash-aware verdict (harness) | The extension cannot see a slow client's late paint |
| [6.16](/spawn-at/experiments/6-16-flash-numeric-headline/) | Flash: numeric headline and visibility label | 19 of 20 numeric flashes; model 55 to 57% against about 70% by eye |

## The ready-wait (2026-10-13)

| ID | Experiment | Verdict |
| :--- | :--- | :--- |
| [6.17](/spawn-at/experiments/6-17-flash-baseline/) | Flash baseline before the ready-wait change | Baseline: idle 0 of 80; loaded 15 of 20; XWayland 1 of 10 |
| [6.18](/spawn-at/experiments/6-18-ready-wait-live-validation/) | Ready-wait: live validation | Criteria 2 and 3 not met, 4 not shown |
| [6.19](/spawn-at/experiments/6-19-ready-wait-abc/) | Same-session A/B/C with the override | Cap 250 recommended; B and C not separable |
| [6.20](/spawn-at/experiments/6-20-why-b-and-c-still-flash/) | Why B and C still flash under load | `reached` flashes are a late stamp; B timeouts are real |
| [6.21](/spawn-at/experiments/6-21-default-cap-250-wire-paint-time/) | Default cap 250 and the wire paint time | Wire time 0 of 40 flashes for B and C against 24 for A; no timeouts |
| [6.22](/spawn-at/experiments/6-22-hostile-apps/) | Hostile apps | Cells match except two product findings; hard limit run live |
| [6.23](/spawn-at/experiments/6-23-post-reinstall-live-check/) | Post-reinstall check and XWayland signals | Loaded D 0 of 40 against A 26 of 40; no XWayland signal reliable |
| [6.24](/spawn-at/experiments/6-24-texture-reader/) | Texture reader and texture size as a signal | Reader works; texture size not usable |

## X11 and XWayland investigation (2026-10-14)

The question was how to tell that an X11 client has painted at its new size. The summary table is on
[X11 and XWayland](/spawn-at/environments/x11-xwayland/#what-was-tried-to-make-x11-flicker-free).

| ID | Experiment | Verdict |
| :--- | :--- | :--- |
| [6.25a](/spawn-at/experiments/6-25a-window-ping/) | Window ping | No usable ping/pong API |
| [6.25b](/spawn-at/experiments/6-25b-capture-rig/) | Screen-capture rig | No prompt-free method reached a frame; rig not built |
| [6.25c](/spawn-at/experiments/6-25c-x11-hold-damage-built/) | Hold the cloak, built | Built and tested offline only |
| [6.26](/spawn-at/experiments/6-26-x11-hold-damage-live/) | Hold the cloak, live A/B | Not usable as a ready signal |
| [6.27](/spawn-at/experiments/6-27-premap-and-pixel-probe-built/) | Pre-map resize and pixel probe: timeline, built | No live run |
| [6.28](/spawn-at/experiments/6-28-premap-and-pixel-probe-live/) | Pre-map resize and pixel probe: live | Probe failed at the first call; pre-map not usable |
| [6.29](/spawn-at/experiments/6-29-pixel-probe-retry-shell-crash/) | Pixel probe retry | **GNOME Shell crashed (signal 5)**; probe must not be used |
| [6.31](/spawn-at/experiments/6-31-sync-counter-feasibility/) | X sync counter: feasibility | Inconclusive; fixture cannot be tested |
| [6.32](/spawn-at/experiments/6-32-gtk4-client-legacy-rule/) | Sync-capable GTK4 client, legacy rule | Flashes as much as the fixture when loaded |
| [6.33](/spawn-at/experiments/6-33-sync-counter-moves-on-repaint/) | Does the sync counter move on repaint | Usable as an experimental signal for GTK4 only |
| [6.34](/spawn-at/experiments/6-34-self-sent-sync-request/) | Self-sent sync request | Counter A never moved; stopped |
| [6.35](/spawn-at/experiments/6-35-ld-preload-geometry-shim/) | `LD_PRELOAD` geometry shim | Good on one toolkit; not recommended to ship |

Section 6.30 of the log, "Regression after the removal of the X11 experiments", is a regression
check and has no record here.

## Extension memory

| ID | Experiment | Verdict |
| :--- | :--- | :--- |
| [6.42](/spawn-at/experiments/6-42-window-state-leak/) | Does the extension keep closed windows in memory? | Yes, it did; fixed on a branch, live effect not measured yet |

## X11 blank window, the outside helper and the marker (2026-12-21 to 26)

Sections 6.50 and 6.51 of the log have no record here yet.

| ID | Experiment | Machine | Verdict |
| :--- | :--- | :--- | :--- |
| [6.52](/spawn-at/experiments/6-52-x11-helper-round-2/) | Can a helper that also reads window edges stop the X11 blank window? | main | Fewer blank runs, pass rule not met; stopped by two Shell crashes |
| [6.53](/spawn-at/experiments/6-53-x11-helper-gnome-50/) | Does the helper behave the same on GNOME 50, and do longer limits help? | OLD-LAPTOP | Far fewer bad frames on ordinary apps, none at 1000 ms or more; no help for black or clear apps; a third Shell crash |
| [6.55](/spawn-at/experiments/6-55-x11-marker/) | Can a marker painted into the hidden window tell when a program has drawn? | OLD-LAPTOP | Yes for empty frames: 0 in 1160 runs, passed the rule. Built as a setting, off by default, not released. Not zero flicker: Qt can show one frame of another size (Qt 5 50 of 160, Qt 6 34 of 160; 30 of 160 after the check in 6.57) |
| [6.56](/spawn-at/experiments/6-56-x11-longhold-crash/) | Why does a long-hidden X11 window crash GNOME Shell? | OLD-LAPTOP | A window closed during the wait was still moved. Busy laptop: released 33 of 40 crashes, fixed 0 of 40. Fix in a draft pull request, not merged |
| [6.57](/spawn-at/experiments/6-57-flash-detector-check/) | Is the flash test of 6.55 right, run by run? | OLD-LAPTOP | Right in 1575 of 1600 runs: 16 missed title-bar flashes, 9 false alarms. A revised rule: 1593 of 1600 on the same runs, not yet in spawn-at |

How the flash checks of 6.52 to 6.57 work, what they cannot see, and how we proved they catch flashes:
[How we look for flashes](/spawn-at/project/flash-detection/).

## Proposed and not run

| ID | Experiment | State |
| :--- | :--- | :--- |
| [P8](/spawn-at/experiments/p8-sway-flicker-not-run/) | Sway flicker experiment | Proposed in the test coverage audit; never run |

## Where the code is

The code of the failed X11 experiments (the hold-the-cloak, pre-map and pixel-probe modules) is not in
the current tree. It was removed by the commit `80ced02` and is still in the history of `main`; see
[X11 and XWayland](/spawn-at/environments/x11-xwayland/).

## Log tags

The records quote lines of the extension's log and of the test window's event file. What the code
that writes each tag records:

| Tag | What it records |
| :--- | :--- |
| `COMMIT_RESOLVED` | The end of the wait for a window's size after a resize request. `reason=` is `AT_TARGET`, `SIZE_SETTLED`, `TIMEOUT_NO_CHANGE`, `HARD_CAP` or `SKIPPED`; the line also gives the final frame, the target and the safe size. |
| `AT_TARGET` | A `COMMIT_RESOLVED` reason: the frame reached the requested size. |
| `SIZE_SETTLED` | A `COMMIT_RESOLVED` reason: the frame stopped changing for the quiet period without being at the requested size. |
| `UNCLOAK_4B` | The start of the reveal step, with `wantWake`, `clamped` and `isVte`. |
| `UNCLOAK_4C` | A check before the reveal: the size the window was positioned at against its size now (`needsReanchor=true` when they differ). |
| `ANCHOR_CORRECTION` | A window moved to keep its anchor after its size changed (`from` and `to` positions). |
| `LATE_RESIZE_CORRECTED` | The same kind of move made right before the reveal, when the frame size differs from the size it was positioned at. |
| `ANCHOR_RELEASED` | The extension stopped tracking the anchor of a window; `reason=` says why. |
| `ARM_SPAWN` | The extension received a registration of a placement for a target name, before the program starts. |
| `READY_WAIT_START`, `READY_WAIT_RESOLVED` | The start and the end of the wait for a window to be ready, with `strategy=ready-wait` or `legacy`; the end gives `outcome`, `elapsed_ms` and `reason`. |
| `X11_OBS_START`, `X11_OBS_MARK`, `X11_OBS_SIGNAL`, `X11_OBS_END` | Observation-only lines for X11 and XWayland windows: the window kind and which signals exist; a point of the spawn (`set_size`, `commit_resolved`, reveal); one `damaged`, `first-frame` or `thawed` emission with the sizes at that moment; why the watch ended and how many signals it saw. |
| `FIRST_PAINT` | Written by the test window, not the extension: `FIRST_PAINT WxH` the first time it paints a buffer of that size, stamped after `present()` returns. |

## Sources

- `docs/TEST_LOG.md` (sections 6.25 to 6.35, 6.42, 6.52 and 6.53)
- `docs/experiments/README.md` (the two machines)
- `assets/gnome/modern/commit.js`, `assets/gnome/modern/extension.js`, `assets/gnome/modern/x11_observe.js` (the log tags)
- `crates/spawn-at-verify/src/bin/fixture/trace.rs` (`FIRST_PAINT`)
- `docs/KNOWLEDGE.md` ("Dead ends")
