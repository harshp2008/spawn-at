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
- 04:45 reproduced the empty test and both verdicts (quiet and busy): the main and built rows are identical to
  `c7-verdict-quiet.txt` and `c7-verdict-busy.txt` (MEASURED, `diff` empty). So every judgement below starts from
  exactly the published numbers.
- 04:40 survey of the probe logs (`scratch/audit/survey.py`, `gaps.py`): 1600 runs, 24,956 saved pictures. No
  shown frame inside the capture span lacks its picture (0 gaps). Shown frames after the capture ended: calculator
  4527, text editor 402, image viewer 21, none for the other apps. Average capture span per run: calculator
  231 ms, Chrome 222 to 238 ms, Qt 5 65 ms, Qt 6 61 ms, xterm 18 ms (MEASURED).
- 04:45 wrote the audit (`scratch/audit/audit.py`), a shared detector module (`detector.py`, rule `orig` is
  verdict.py), the planting test (`plant.py`, 17 kinds at 5 places) and a contact-sheet tool (`sheets.py`).
  OpenCV 5.1.0 headless installed in a user venv (no sudo).
- 04:48 planting test on 3 runs: the original verdict misses, as its rule says it must, a 3x3 dot, a whole
  window 16 brighter, a quarter of the window 20 brighter, a header bar drawn black or white, a white window
  that stays white for the whole capture, and in runs with one picture every kind except black, clear and half
  see-through. Full counts follow.
- 05:00 to 05:55 full audit of the 1600 runs (`audit.py`, 2 workers, 55 min): 23,356 earlier frames, each
  compared with its settled frame by the original rule and by the OpenCV judge; every frame that differs was
  saved as a full-resolution crop (frame, settled frame, changed pixels).
- 06:00 the OpenCV judge against the verdict (MEASURED, `audit/out/runs-joined.csv`): every one of the 5,471
  frames that only the OpenCV judge calls visibly changed below the title band lies inside a named spot (caret,
  cursor). The verdict flags 20 runs that the OpenCV judge does not: 8 one-picture runs (editor, calculator, main)
  and 10 busy Chrome first-start runs on main whose settled frame is itself 98.7 to 99.0% empty (Chrome had not
  drawn when the capture ended), plus 2 more of those. The empty test caught them; the per-pixel test alone
  would have passed all 18.
- 06:05 by eye, all 123 runs the verdict flags for the built version, in 21 groups by where the change is (one
  member per group at full resolution, `scratch/audit/eye/labels-built-groups.csv`): real flash in 110 runs
  (Qt 5 50 quiet + 13 busy, Qt 6 30 quiet + 7 busy, VS Code 9, Chrome running 1), not a flash in 13: Qt 6 4 quiet
  + 8 busy (grey inactive-window labels, and a status text the app shows and clears) and 1 calculator run (caret
  outside the named spot, which is fixed for one window size).
- 06:10 by eye, a seeded sample of 68 runs the verdict flags for main (4 per app and load): 68 of 68 real.
- 06:15 by eye, all 31 frames of passed runs whose only change is in the skipped top 46 px: 17 are real flashes
  (ffplay main: title bar not drawn yet, desktop blue or see-through, or drawn at the old width; kitty main busy:
  title bar not drawn), 14 are focus restyles (VS Code buttons grey to white, editor and viewer header icons).
  Measured split (`audit/out/band.csv`): every real one has at least 2% of the band newly empty; every restyle
  has 0% newly empty and at most 4.2% of the band changed.

### To do

- Finish the sample of passed runs (changes under the threshold, one-picture runs, settled frames).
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
