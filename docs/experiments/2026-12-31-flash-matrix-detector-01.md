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
- 12:30 to 12:36 the `own-place` rule in the analysis with 3 new synthetic tests; 20 of 20 analysis
  tests pass in release; fmt and clippy (CI command) clean; commit `94ff710`.
- 12:36 started a full re-judge of all 155 saved clips; stopped at 12:44 after 4 clips because it
  ran at about 1.7 min per clip under my builds' load (16). Only clips with a `content` frame can
  change, so those 7 were judged first (12:44 to 12:54): 6 frames became openings, the planted
  flash stayed a flash (findings, Part 1).
- 12:38 to 12:42 test windows: Qt 5 and Qt 6 (C++, built against the laptop's Qt 5.15.18 and
  6.10.2 with headers unpacked from `apt-get download`, no install), GTK 3 and GTK 4 (gjs),
  Electron 45.8.3 (npm, in scratch). All in the gitignored `scratch/apps/`.
- 12:42 scratch build of v0.2.5 with the flash watch: `origin/main` `963d4f0` merged with
  `origin/feat/flash-diagnostics` `86dbaac` in a detached scratch worktree; only docs conflicted
  (the 0.2.5 side kept). `DEV BUILD 0.2.5`, "963d4f0-dirty".

### To do

- Part 1: dated corrections in the docs (done 12:58: TEST_LOG 6.65, site page 6.65, the 6.65
  findings, INDEX, KNOWLEDGE); new counts in the text of PRs #125 and #126; the full re-judge pass.
- Part 2: Tauri test window; launch commands for Wayland and XWayland; a check of each in a
  private Shell.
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
2. The rule for "a full-size window at its own place" is per pixel: every foreign pixel of the box
   between "before" and "final", within the threshold. It also takes a window drawn partly (VS
   Code's empty body), which is what Harsh's ruling was about. It is not a single-fade fit, which
   would refuse VS Code's frames. Undo: `--no-own-place`, or `Options { own_place: false }`.
3. Only the 7 clips that could change were judged again first (the rule is tried only on frames
   that were exactly `content`); the full pass is a later check. Undo: none needed.
4. Test windows are throwaway files in `scratch/apps/`, not committed: the project's committed
   tooling is Rust only, and these are C++, gjs and Electron. Their sources are copied into the
   evidence as text when the matrix is filmed.
5. Electron runs with `--no-sandbox`: Ubuntu 26.04 refuses its sandbox helper for a binary unpacked
   by npm (FATAL `setuid_sandbox_host.cc:172`). Deviation from a packaged Electron app.
6. PRs #125 and #126 were opened by an earlier run on their own branches. This run does not push to
   them (CLAUDE.md: push only the branch you created): their counts are corrected here (stacked on
   #125), in a small branch stacked on #126, and in a dated note in each PR's text. Undo: close
   the stacked PRs; the notes are text only.
