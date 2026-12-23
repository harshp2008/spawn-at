# x11-blank-frame-05

The questions: does the round 2 test rig work on GNOME 50, and what do main and the grid helper
(with the edge inset) score there?

Run 2026-12-23, task CC-X11-XWATCH-HELPER-02b, model Claude Sonnet 5.6. **Machine: OLD-LAPTOP**, ASUS
VivoBook X521FL, Intel Core i7-10510U (8 threads), Intel UHD and NVIDIA MX250, 7.1 GiB RAM, kernel
7.0.0-56-generic, Ubuntu 26.04.1 LTS, GNOME Shell 50.1, mutter 50.1-0ubuntu2.6, XWayland 24.1.10,
built-in display 1920x1080 at scale 1.0. Private headless Shell with its own 1920x1080 screen.

These numbers are a new baseline. Do not pool or compare them with the 21 Dec runs
(`x11-blank-frame-03` and `-04`), which ran on the main laptop on GNOME 46.0.

Read `findings.md` first. Files:

- `findings.md`: the port, the smoke, the baseline and what was not run.
- `data/rig-gnome50.diff`: every change made to the throwaway rig for this laptop.
- `data/guard-tests.txt`: the X tools' display guard checks.
- `data/smoke-runs.csv`, `data/smoke-seen.csv`: the smoke, one row per run; columns as in
  `x11-blank-frame-03/README.md`. `seen` is the stricter pixel test.

The rig itself is throwaway, in the gitignored `scratch/root/` of the `spawn-at-blankroot-wt`
worktree. The sandboxes under `/tmp/xflash-priv.*` are removed after each batch.
