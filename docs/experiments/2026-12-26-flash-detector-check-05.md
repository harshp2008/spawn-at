# Is the flash detector right? (CC-FLASH-DETECTOR-CHECK-05)

**Status:** done. 2026-12-26, 04:22 to 07:50 IST. Times below are IST, read from the clock and from file times; a
first draft of this list had guessed times for 05:33 to 05:45 and was corrected at 06:00. Correction (2026-12-26 06:59):
the version pushed at 06:58 had guessed times 06:10, 06:20 and 07:05 for the random sample, the cross-run check and the
planted test; they are now 06:08, 06:10 and 06:46, from file times. Evidence folder: `docs/evidence/flash-detector-01/`.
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
- 04:32 reproduced the published per-pixel table with the original `strict.py` on the copy: the summary of
  rounds 711 to 724 is identical, row for row, to `c7-per-pixel-test-fixed-build.txt`, and the Qt rounds 741
  to 746 add up to the published 50 of 160 and 34 of 160 (MEASURED, `scratch/repro/quiet-strict.csv`, 5 min 31 s
  with 3 workers).
- 04:38 reproduced the empty test and both verdicts (quiet and busy): the main and built rows are identical to
  `c7-verdict-quiet.txt` and `c7-verdict-busy.txt` (MEASURED, `diff` empty). So every judgement below starts from
  exactly the published numbers.
- 04:41 survey of the probe logs (`scratch/audit/survey.py`, `gaps.py`): 1600 runs, 24,956 saved pictures. No
  shown frame inside the capture span lacks its picture (0 gaps). Shown frames after the capture ended: calculator
  4527, text editor 402, image viewer 21, none for the other apps. Average capture span per run: calculator
  231 ms, Chrome 222 to 238 ms, Qt 5 65 ms, Qt 6 61 ms, xterm 18 ms (MEASURED).
- 04:43 wrote the audit (`scratch/audit/audit.py`), a shared detector module (`detector.py`, rule `orig` is
  verdict.py), the planting test (`plant.py`, 17 kinds at 5 places) and a contact-sheet tool (`sheets.py`).
  OpenCV 5.1.0 headless installed in a user venv (no sudo).
- 04:44 planting test on 3 runs: the original verdict misses, as its rule says it must, a 3x3 dot, a whole
  window 16 brighter, a quarter of the window 20 brighter, a header bar drawn black or white, a white window
  that stays white for the whole capture, and in runs with one picture every kind except black, clear and half
  see-through. Full counts follow.
- 04:45 to 05:33 full audit of the 1600 runs (`audit.py`, 2 workers, 48 min): 23,356 earlier frames, each
  compared with its settled frame by the original rule and by the OpenCV judge; every frame that differs was
  saved as a full-resolution crop (frame, settled frame, changed pixels).
- 05:33 the OpenCV judge against the verdict (MEASURED, `audit/out/runs-joined.csv`): every one of the 5,471
  frames that only the OpenCV judge calls visibly changed below the title band lies inside a named spot (caret,
  cursor). The verdict flags 20 runs that the OpenCV judge does not: 8 one-picture runs (editor, calculator, main)
  and 10 busy Chrome first-start runs on main whose settled frame is itself 98.7 to 99.0% empty (Chrome had not
  drawn when the capture ended), plus 2 more of those. The empty test caught them; the per-pixel test alone
  would have passed all 18.
- 05:34 to 05:39 by eye, all 123 runs the verdict flags for the built version, in 21 groups by where the change is (one
  member per group at full resolution, `scratch/audit/eye/labels-built-groups.csv`): real flash in 110 runs
  (Qt 5 50 quiet + 13 busy, Qt 6 30 quiet + 7 busy, VS Code 9, Chrome running 1), not a flash in 13: Qt 6 4 quiet
  + 8 busy (grey inactive-window labels, and a status text the app shows and clears) and 1 calculator run (caret
  outside the named spot, which is fixed for one window size).
- 05:42 by eye, a seeded sample of 68 runs the verdict flags for main (4 per app and load): 68 of 68 real.
- 05:45 by eye, all 31 frames of passed runs whose only change is in the skipped top 46 px: 17 are real flashes
  (ffplay main: title bar not drawn yet, desktop blue or see-through, or drawn at the old width; kitty main busy:
  title bar not drawn), 14 are focus restyles (VS Code buttons grey to white, editor and viewer header icons).
  Measured split (`audit/out/band.csv`): every real one has at least 2% of the band newly empty; every restyle
  has 0% newly empty and at most 4.2% of the band changed.

- 05:48 by eye, 40 seeded frames of passed runs whose only change is inside a named spot: 40 of 40 are the
  app's own caret (calculator, editor), tab spinner (Chrome) or cursor (kitty).
- 05:50 OpenCV shape test (`scratch/audit/shape.py`, normalised cross-correlation per changed group): the grey
  inactive-window labels of Qt 6 score 0.957 and 1.0 (same shapes, other colour); missing text, missing panels
  and moved panels score below 0.9 or have no structure in one of the two pictures. A first version with Canny
  edges found only 2 of the 12 restyles (grey text has weak edges) and was dropped.
- 06:00 the revised rule `v2` (`scratch/audit/detector.py`) on the 123 flagged built runs: 8 of the 12 Qt 6
  "not a flash" runs pass, 4 stay flagged. **Correction to my own labels (06:00):** those 4 have a real flash in a
  later frame (the Open Pages panel drawn about 5 px off in frame 1, 2 or 3); I had looked only at each run's first
  flagged frame. After looking at every flagged frame of the 13 runs: real 114 of 123, not a flash 9 (Qt 6 8,
  calculator 1). File: `labels-correction.csv`.
- 06:05 sub-threshold changes (`faint.py`, 6,094 frames whose largest change is 1 to 24): the largest share
  changed by more than 8 is 0.032% of the window (image viewer, 265 pixels, a header bar restyle, seen by eye);
  most change by 4 or less. So no faint flash was found in real data, and a faint-change rule at 2% raises no
  false alarm here.

- 06:08 by eye, 24 randomly chosen passed runs (first frame next to settled frame, whole window): 24 of 24
  look finished. I first called one of them (busy built kitty, round 753 run 3, half white) a miss; the
  cross-run check below showed that the white is a load window seen through the see-through terminal, so it is
  not a flash. Withdrawn at 06:12.
- 06:10 cross-run check (`medoid.py`, about 05:44 to 06:10, one process): each run's settled frame against the usual settled
  frame of the same app and size. Only these differ by 10% or more: runs the verdict already flags (main Chrome,
  VS Code, one-picture editor and calculator runs) and kitty in the busy rounds (built 20, main 2). In quiet
  rounds the see-through kitty shows pure desktop blue (2, 60, 136); in busy rounds parts are pure white
  (255, 255, 255), and the white share changes with where the window was placed (36.8% at 700x460, 54.6% at
  1000x700): a load window behind the terminal. So the one-picture runs are right (every one matches the usual
  picture or is flagged), and no run was still unfinished when its capture ended except those the empty test
  catches. Choice: the cross-run check is **not** added to the rule (22 false alarms for see-through apps under
  load, 0 real finds).
- 06:25 accuracy of the original verdict against the truth set: 1575 of 1600 runs right, 9 false alarms (Qt 6 8,
  calculator 1), 16 misses (ffplay main 15 of 40 quiet, kitty main 1 of 20 busy). Table in findings.
- 06:46 planted test (8,018 copies of 188 passed runs, seeded sample of 8 per app and version plus up to 8
  one-picture runs; 06:05 to 06:46). **Bug in my first revision (v2a):** it let a small group pass when the frame had
  structure and the settled frame was flat (meant for a status text the app clears). A planted patch on a flat
  background looks the same: v2a found 1% patches in 12 of 156 first-frame copies against 156 of 156 for the
  original, and 8x8 and 4x4 changes in 16 and 23 of 156. All 61 sampled misses came from that class. Dropped.
  With it gone, v2 keeps all 114 real flashes among the built version's flagged runs and clears 2 of the 9 false
  alarms (pure restyles); the 6 Qt 6 runs where the app also clears a status text stay flagged.

- 07:01 whole batch with the fixed v2 (`rejudge.py`, 1600 runs, two processes, 06:52 to 07:01): it differs from the original
  on 18 runs only: the 16 misses found (all by the band rule), 2 Qt 6 false alarms gone. Accuracy 1593 of 1600
  against 1575 of 1600. Table: `docs/evidence/flash-detector-01/data/accuracy-table.md`.
- 07:00 to 07:13 docs: findings, FLASH_DETECTION.md check 6 and corrections, TEST_LOG 6.57, website page 6.57,
  INDEX row, KNOWLEDGE, README counts, corrections on the 6.55 pages. `cargo xtask docs-check-src`: exit 0.
- 07:11 planted test for the fixed v2 (06:52 to 07:11). New misses found: a title bar drawn white (title text and
  window buttons gone, 684 to 5,815 pixels changed) was found in only 84 of 444 copies, all of them for VS Code
  and the image viewer; the 25% band limit is too high for it. Also: the passed-run sample holds 5 runs that are
  real flashes themselves (main ffplay), so every copy of them is flagged whatever was planted; they are left
  out of the planted table.
- 07:13 `v3`: inside the band, a changed group that is flat in the frame and drawn in the settled frame counts
  (a title or buttons not drawn yet). A first try that counted every band group that was not a caret or a
  restyle flagged the text editor's header restyle in 6 of 24 band-change runs; the narrowed rule got 24 of 24
  right. Running on all 1600 runs and all planted copies.
- 07:32 `v3` on all 1600 runs (07:14 to 07:32): the same verdict as `v2` in 1600 of 1600 runs. Accuracy stays
  1593 of 1600.
- 07:44 planted test for `v3` (07:14 to 07:44). Counted on the 183 sampled runs that are clean (7,770 copies):
  top 40 px white 429 of 429 (v2 74), top 40 px black 429, faint 429 and 429, black and old layout 429,
  5% and 1% patches, 8x8 and 4x4 429 each; still missed: ffplay title shifted by 2 px 36 of 429, 3x3 dot 429 of
  429, change inside a spot 243 of 243, white in every frame 151 of 151, wrong single picture.
- 07:46 `cargo xtask docs-site` (with `ASTRO_TELEMETRY_DISABLED=1`): exit 0, "site OK: no broken internal link,
  no missing id, no third-party request"; page 6.57 and the flash page carry the new numbers.

### Result

| Rule | Right | False alarms | Misses |
| :-- | --: | --: | --: |
| Original (empty test or per-pixel test) | 1575 of 1600 | 9 | 16 |
| Revised (`v3`) | 1593 of 1600 | 7 | 0 (on this batch, which the band limits were tuned on) |

Per app, version and load: `docs/evidence/flash-detector-01/data/accuracy-table.md`.

### To do

- Done: pushed, draft PR #119 (base `exp/x11-longhold-crash-04`), report and done file for the work queue.
- Not for this run: port `v2` into `flash_compare.js` (#113); judge a new batch by eye before running the rule.

### Bugs

- Original rule, top 46 px skipped: 16 missed title-bar flashes (main ffplay 15 of 40, busy main kitty 1 of 20).
  Fixed in `v2` (band rule). Open in `assets/gnome/modern/flash_compare.js` on #113 (not touched here).
- Original rule, 9 false alarms (built Qt 6 8, calculator 1). `v2` clears 2; 7 open (status text Qt clears; a
  caret next to a changing button).
- 6.55 labels: VS Code 9 and Chrome running 1 were called focus changes; they are late window buttons and icons.
  Corrected with dated lines on every page that said it.
- My own, found and fixed in this run: guessed step times (corrected from file times); eye labels from the
  first flagged frame only (4 Qt 6 runs, corrected); a withdrawn "miss" (busy kitty, a load window behind it);
  a Canny shape test that found 2 of 12 restyles (replaced); a caret rule on the dilated box (now the tight
  box); `v2a` "removed item" class that hid small planted patches (dropped).

### Choices (each with its undo)

- Base branch `exp/x11-longhold-crash-04` instead of `main`: `docs/FLASH_DETECTION.md` and `docs/experiments/`
  exist only there (and on `exp/x11-marker-03`). Undo: rebase this branch's commits onto `main` once #111 and
  #115 are merged, or cherry-pick them.
- Judge the existing cycle 7 pictures instead of capturing new ones: they are the exact pictures behind the
  published counts, and a new capture needs the private Shell rig of another run. Undo: none needed; a new
  capture can be judged with the same scripts.
- What counts as a flash: any picture after the reveal that is not the finished window; not a flash: a change the
  app makes on purpose while it runs and the restyle of a window turning active. Undo: relabel the 9 runs in
  `data/runs.csv` (`truth`), the table is recomputed from that column.
- Main's flagged runs are counted real from a sample of 68 by eye plus the OpenCV judge, not every run by eye.
  Undo: look at the remaining 355 runs (`scratch/audit/eye/` has the sheet script).
- Band limits 2% newly empty and 25% changed, band missing content (flat under 8 against 8 or more, 16 px),
  faint rule 2% over 8, restyle 0.9 normalised cross-correlation:
  picked from these runs (largest restyle 0% and 4.2%, largest real faint 0.032%). Undo: change the constants at
  the top of `scratch/audit/detector.py` and rerun `rejudge.py`.
- The cross-run check (settled frame against the usual one) is not part of the rule: 22 false alarms for
  see-through apps, nothing real found. Undo: run `medoid.py` and add its 10% limit to `v2`.
- The OpenCV judge, the eye-check sheets and every script stay in `scratch/` (gitignored, no Python committed).
  Python venv at `~/.local/share/venvs/flashcv` (OpenCV 5.1.0 headless, scikit-image 0.26.0), made with `uv`.
  Undo: `rm -rf ~/.local/share/venvs/flashcv`.
- Number 6.57 for the log and the website page, because 6.56 is used twice (#113 and #115). Undo: renumber
  when those merge.

## Revert

Docs only; no code, no product file, no install changed. To undo: close the draft PR and delete the branch
`exp/flash-detector-check-05`, or `git revert` its commits. Outside the repo: `rm -rf ~/.local/share/venvs/flashcv`.
The worktree's `scratch/` (gitignored) holds the copied pictures and the scripts: `scratch/cells` 550 MiB,
`scratch/audit` (outputs and crops); delete with the worktree (`git worktree remove`).

## Not run

- No new capture, no private Shell, no live session, no real screen, no camera (separate run `flash-truth-rig`).
- Xorg, other GNOME versions, the main laptop, other apps.
- 355 of main's 423 flagged runs were not looked at by eye (sample of 68, plus the OpenCV judge).
- `flash_compare.js` (#113) was read, not changed.
- No timing measurement, so no QUIET file. No Rust code changed, so fmt, clippy and the test suites were not
  rerun; `cargo xtask docs-check-src` and `cargo xtask docs-site` were.

## Not sure

- Whether a person sees a 3x3 dot or a faint change of 16 levels for one frame (GUESS: the dot no, faint maybe).
- Whether the Qt 6 grey labels are only the inactive palette (READ from the pictures; the probe logs no focus).
- Why VS Code and Chrome draw their window buttons late (not measured).
- Whether the band limits hold on a new batch (tuned on this one).

## Tracker entry

2026-12-26, OLD-LAPTOP, item spawn-at-detector-check (CC-FLASH-DETECTOR-CHECK-05): the flash test of 6.55 was
right in 1575 of 1600 runs (16 missed title-bar flashes on main, 9 false alarms on the built version); the
revised rule gets 1593 of 1600 and finds title-bar and faint planted flashes the old one missed. Docs on branch
`exp/flash-detector-check-05` (draft PR #119, stacked on #115). Next: port the rule to `flash_compare.js` (#113) and
judge a fresh batch by eye first.
