# Flash matrix per toolkit, and does the built-in detector match the camera? (FLASH-MATRIX-DETECTOR-01)

**Status:** in progress. Started 2026-12-31 12:19 IST. Times are IST.
Evidence folder: `docs/evidence/flash-matrix-detector-01/`.

**Questions (Harsh, 31 Dec 12:15).**

1. Where does a window flash, per toolkit and app (Qt 5, Qt 6, GTK 3, GTK 4, Tauri, Electron, Chrome,
   VS Code, Calculator, Firefox, Nautilus, a terminal), on native Wayland and on XWayland?
2. Does the built-in detector (the flash watch, draft PR #113) see the same flashes as the camera,
   launch by launch? Can it replace the tripod, and for which cases?
3. Apply his rule to all saved clips: a full-size window fading in at its own final place for a frame
   is an opening, not a flash.

**Machine: OLD-LAPTOP.** Compare only with runs on the same laptop.

## Metadata

| Item | Value |
| :-- | :-- |
| Hostname | `harsh-patel-asus-vivobook` |
| Model | ASUS VivoBook X521FL (`VivoBook_ASUSLaptop X521FL_S533FL`) |
| Processor | Intel Core i7-10510U @ 1.80 GHz, 4 cores, 8 threads, up to 4.9 GHz |
| Memory | 7.1 GiB (5.3 GiB used at 12:23 with other runs open) |
| OS, kernel | Ubuntu 26.04.1 LTS, 7.0.0-56-generic |
| GNOME Shell, XWayland | 50.1-0ubuntu1.5, 24.1.10-1ubuntu0.1 |
| Toolkits on the laptop | GTK 4.22.4, GTK 3.24.52, Qt 5.15.18, Qt 6.10.2, WebKitGTK 4.1 2.52.6 |
| Tools | rustc 1.99.1, Node 22.22.1, ffmpeg 8.0.1, adb 1.0.41 (platform-tools 37.0.3) |
| Model that ran it | Claude Opus 5.5 (unattended work-queue item `flash-matrix-detector`, attempt 1) |
| Repository | `harshp2008/spawn-at` |
| Branch, base | `exp/flash-matrix-detector`, from `92bb74d` (`exp/flash-truth-missed-plants`, draft PR #125, which holds the truth rig; `main` is `963d4f0` and has no rig) |
| spawn-at installed at the start | `DEV BUILD 0.2.4` in `~/.local/bin/spawn-at` (12:20). v0.2.5 is not installed yet. |

## Running record

### Done

- 12:19 read the task, the report of FLASH-TRUTH-MISSED-PLANTS-01, the rig design (section 8a), its
  findings (Part 6, "Two kinds of opening frame"), the flash watch page on `feat/flash-diagnostics`.
- 12:22 created the worktree and branch.

### To do

- Part 1: the "own place" opening rule in the analysis, with tests; judge every saved clip again;
  new counts in PRs #125 and #126 and the docs.
- Part 2: test apps for each toolkit, launch commands for Wayland and XWayland.
- Part 3: a way for the flash watch to watch the filmed launches without touching the installed
  extension.
- Part 4: filming, after `state/tripod-matrix-ready.ok`.
- Part 5 and 6: counts per cell, agreement camera against detector, fixes and re-tests.
- Part 7: report, docs, cleanup.

### Bugs

(none yet)

## Choices made (and how to undo each)

1. Branch stacked on `exp/flash-truth-missed-plants` (#125), not on `main`: the rig and the saved
   clips' analysis exist only there. The project's CLAUDE.md asks to start from `main` and to stop when
   a prerequisite is not merged; the work queue says to work to the end. Undo: rebase onto `main`
   once #118, #124 and #125 are merged.
