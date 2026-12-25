# Is the flash detector right? (CC-FLASH-DETECTOR-CHECK-05)

**Status:** in progress. Started 2026-12-26 04:22 IST. Evidence folder: `docs/evidence/flash-detector-01/`.
Software only: it judges pictures that were already captured inside a private GNOME Shell. No phone, no
camera, no new GNOME session, no real screen. The phone check is a separate run (`flash-truth-rig`).

**Question.** The per-pixel test of `docs/FLASH_DETECTION.md` (check 5, `strict.py`, together with the empty
test `look.py`, joined by `verdict.py`) produced every flash count in record 6.55. Does it call real flashes
flashes (no misses), and does it call only real flashes flashes (no false alarms)?

**Machine: OLD-LAPTOP.** Compare only with runs on the same laptop.

## Metadata

| Item | Value |
| :-- | :-- |
| Hostname | `harsh-patel-asus-vivobook` |
| Model | ASUS VivoBook X521FL (`VivoBook_ASUSLaptop X521FL_S533FL`) |
| Processor | Intel Core i7-10510U @ 1.80 GHz, 4 cores, 8 threads, up to 4.9 GHz |
| Memory | 7.1 GiB, plus 4 GiB swap file and 3.5 GiB zram (both nearly full at the start: 2.2 GiB and 3.5 GiB used) |
| OS, kernel | Ubuntu 26.04.1 LTS, 7.0.0-56-generic |
| GNOME Shell, mutter, XWayland | 50.1-0ubuntu1.5, 50.1-0ubuntu2.6, 24.1.10-1ubuntu0.1 (of the laptop; the pictures were taken on 25 Dec with the same versions) |
| Model that ran it | Claude Opus 5.5 (main session, unattended work-queue item `spawn-at-detector-check`) |
| Repository | `harshp2008/spawn-at` |
| Branch, base | `exp/flash-detector-check-05`, from `e548a25` (`exp/x11-longhold-crash-04`, draft PR #115, which holds `docs/FLASH_DETECTION.md` and `docs/experiments/`; `main` is `b6dd398` and has neither) |
| Python for the judges | system Python 3.14.4 with numpy 2.3.5 and Pillow 12.1.1 for the original scripts; a user venv `~/.local/share/venvs/flashcv` (Python 3.14.4, OpenCV 5.1.0 headless, numpy 2.5.5, Pillow 13.0.0, scikit-image 0.26.0) for the new judge |
| Rust | rustc 1.99.1 (not needed: nothing in the product changed) |

## Input data

The pictures of cycle 7 of record 6.55 (`docs/evidence/x11-blank-frame-06/`), copied (not moved) from the
long-hold worktree's `scratch/root/rig/scratch/xflash03/cells/` into this branch's gitignored
`scratch/cells/` (140 cell folders, 550 MiB). Arms `main` (`b6dd398`) and `prodink` (built version `7eaf862`,
`wait.x11_marker` on). Quiet rounds 711 to 714, 721 to 724 (calculator) and 741 to 746 (Qt extra): 1280 runs.
Busy rounds 753 and 754: 320 runs. The noise test build (`prodnoise`) is left out: it is not a version anyone runs.

## Running record

### Done

- 04:22 read the task, `docs/FLASH_DETECTION.md`, the scripts `strict.py`, `look.py`, `verdict.py`, and the
  product port `assets/gnome/modern/flash_compare.js` on `feat/flash-diagnostics` (PR #113). The port uses the
  same rule (24 of 255, 16 pixels, 46 px top band), so any fault found here is in #113 too.
- 04:30 created the worktree and branch. Copied the data and the four scripts into `scratch/`.
- 04:36 reproduced the published per-pixel table with the original `strict.py` on the copy: the summary of
  rounds 711 to 724 is identical, row for row, to `c7-per-pixel-test-fixed-build.txt`, and the Qt rounds 741
  to 746 add up to the published 50 of 160 and 34 of 160 (MEASURED, `scratch/repro/quiet-strict.csv`, 5 min 31 s
  with 3 workers).

### To do

- Run the empty test and the busy set, and the verdict; check against `c7-verdict-quiet.txt` and `c7-verdict-busy.txt`.
- Save every flagged frame, cropped to the changed area at full resolution, next to the settled frame.
- Save a random sample of passed runs.
- Judge each by eye and with an OpenCV judge written for this run.
- Plant flashes of every kind, small and short ones included, and count the misses.
- Fix the detector where it is wrong, rerun the counts, write the table per app.
- Evidence folder, FLASH_DETECTION.md, KNOWLEDGE, TEST_LOG, INDEX, website page, draft PR.

### Bugs

(none yet)

### Choices (each with its undo)

- Base branch `exp/x11-longhold-crash-04` instead of `main`: `docs/FLASH_DETECTION.md` and `docs/experiments/`
  exist only there (and on `exp/x11-marker-03`). Undo: rebase this branch's commits onto `main` once #111 and
  #115 are merged, or cherry-pick them.
- Judge the existing cycle 7 pictures instead of capturing new ones: they are the exact pictures behind the
  published counts, and a new capture needs the private Shell rig of another run. Undo: none needed; a new
  capture can be judged with the same scripts.
