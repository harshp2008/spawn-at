# flash-detector-01: is the flash detector right?

**What this run was.** A check of the flash test that produced the counts of record 6.55
(`docs/FLASH_DETECTION.md`: the empty test, the per-pixel test, and the verdict that joins them). It looks
again at the exact pictures behind those counts (cycle 7 of `x11-blank-frame-06`: 1600 runs, main and the
built version `7eaf862`, quiet and busy) and asks, run by run: is a flagged run a real flash, and is a
passed run really free of flashes? Software only, on OLD-LAPTOP, 2026-12-26. No new capture, no real screen.

Record: `docs/experiments/2026-12-26-flash-detector-check-05.md`. Results: `findings.md`.

**How to read the files.**

- `data/runs.csv`: one row per run (1600). `verdict` is the original verdict (empty test or per-pixel test),
  `v2` the second revision, `v3` the final revised rule and `v3_why` the check that flagged it (`band-empty`,
  `band-changed`, `band-missing`, `faint`, `pixel`, `size`, `empty`), `cv_below_title` the OpenCV judge, `shots` the number of saved pictures, `busy` 1 for
  rounds 753 and 754. `truth` is what the run is after the checks by eye and the measured checks (see
  `findings.md`, "How the truth was set"), `truth_source` says which check set it.
- `data/eye-built-groups.csv` and `data/eye-built-members.csv`: the 21 groups of the built version's 123
  flagged runs, the label given by eye to each group, and which run is in which group.
- `data/eye-correction.csv`: 4 runs whose label changed after every flagged frame (not only the first) was
  looked at.
- `data/band.csv`: every frame with a change in the top 46 px band, with the share of the band that became
  empty (see-through, black or desktop blue).
- `data/faint.csv.gz`: every frame whose largest change is under the threshold (1 to 24 of 255), with how
  much of the window changed by more than 4, 8 and 16.
- `data/settled-vs-usual.csv`: each run's settled frame against the usual settled frame of the same app and
  size.
- `data/planted.csv`: the planted flashes, one row per copy (8,018): the copied run, its `run_truth`, the kind
  and place of the made-up frame, the verdict of `orig`, `v2a`, `v2` and `v3`, and how many pixels it changes
  by more than 24 and by more than 8.
- `data/accuracy-table.md`: right, false alarms and misses per app, version and load, for both rules.
- `data/shape-built.csv`: the OpenCV shape test (normalised cross-correlation per changed area).
- `visual/`: `built-group-G00.png` to `G20.png`, one member of each group of the built version's flagged runs
  (frame, settled frame and changed pixels in magenta, at full resolution); `correction-later-frame-*.png`, the
  later frames that changed 4 labels; `sheet-*.png`, sheets used for the check by eye (top-band frames of passed
  runs, random passed runs, a sample of main's flagged runs, a sample of spot-only frames). Saved with a
  128-colour palette to keep them small.

The scripts are throwaway (gitignored `scratch/audit/` on the run's branch, Python with OpenCV), as the
rules of this repository ask. Their rules are written out in `findings.md` and `docs/FLASH_DETECTION.md`.
