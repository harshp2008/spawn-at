# x11-blank-frame-04

The question: does a fixed version of the outside helper (it also reads the window edges, and tries a
noise marker for black or clear apps) pass the rule that round 1 (`x11-blank-frame-03`) failed?

Run 2026-12-21 17:13 to 2026-12-22 00:19 IST, model Claude Opus 5.5, task CC-X11-XWATCH-HELPER-02.
It ran on the **main laptop**: HP Laptop 15-fd1xxx, Intel Core Ultra 7 155H (22 threads), Intel Arc
Graphics (Meteor Lake-P), 22 GiB RAM, kernel 7.0.0-56-generic, Ubuntu 24.04.5 LTS, GNOME Shell 46.0,
mutter 46.2-1ubuntu0.24.04.18, XWayland 23.2.6-1ubuntu0.8, built-in display 1920x1080. All runs used
a private headless GNOME Shell on that laptop. The run stopped twice, both times on a GNOME Shell
crash, and was not finished. Read `findings.md` first.

Files:

- `findings.md`: what was done, the numbers, both crashes and what was not run.
- `data/helper-caps-phase1.csv`: one row per run of the grid helper in phase 1 (520 rows). Columns:
  `round` (rig batch), `cls` (window class), `proto`, `run_window`, `hook` (how the helper wait
  ended), `waited_ms`, `cap` (1 when the helper hit its time limit).
- `data/helper-caps-edge-fix.csv`: the same columns, for batch G51 (before the edge fix) and G81, G82
  (after it).
- `data/private-shell-crash-S91.txt`: the last lines of the private Shell before it aborted.
- `data/round2-tool-hashes.sha256`: hashes of the rig binaries and the two extension copies used.

The two cap files were counted on 2026-12-23 from the rig's Shell and helper logs. A run is one size
request. It hit the cap when the helper logged a `cap` event within 1.6 s after the request.

The per-run result files (blank frames, old-size frames, final size) were **not** copied to the old
laptop. They are on the main laptop, in the gitignored rig folder of the `spawn-at-blankframe-wt`
worktree (`scratch/blank/rig/scratch/xflash03/cells/`). The rig and its tools are throwaway and are
not committed.
