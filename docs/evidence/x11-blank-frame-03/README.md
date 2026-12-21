# x11-blank-frame-03

The question: can a helper outside GNOME Shell, which reads XWayland's own window picture, tell the
extension when an X11 window really has content, so the blank frame goes away without a fixed wait?

Run 2026-12-21 on the private headless GNOME Shell 46.0 rig only. Main against a throwaway helper
version, 40 runs per app setup (80 for the calculator), plus Chrome's first start with a 1000 ms cap
and a one-core slow-laptop check. Result: much better than main, but it failed the rule set in
advance, so nothing shipped. Read `findings.md` first.

Files:

- `findings.md`: the story, the numbers, the success rule and what was not run.
- `data/runs.csv`: one row per run (840 rows). Columns:
  - `arm`: `main`, `helper` (cap 250 ms) or `helper-cap1000`.
  - `round`, `cell`, `run`, `wid`: which run.
  - `requested`, `final`, `right_size`: the requested and final size.
  - `gnome_proto`, `x_side`, `xwayland`: the two XWayland checks; only rows with `xwayland=1` count.
  - `probe_blank`, `blank_frames`, `old_size`: the probe's own test.
  - `show_ms`: the first shown frame, ms after the size request.
  - `xready_ms`: when the helper first saw content at that size.
  - `helper_blank`: shown before that.
  - `gate`, `hook`, `hook_ms`: how the texture gate and the helper wait ended.
  - `seen_bad`, `seen_bad_frames`, `seen_first_bad_ms`, `seen_worst`: the stricter pixel test
    (`findings.md` section 2). The success rule used this one.
- `data/slow-runs.csv`: the one-core slow-laptop runs (360 rows), same columns; `arm` is `main`,
  `wait60` or `helper`.
- `visual/`: for a person to check.
  - `index.html`: one table per app setup with each run's three verdicts and times. Rows where the
    tests disagree are marked.
  - `<cell>.png`: the contact sheets, 5 main and 5 helper runs each. Runs where the tests disagree
    come first.
  - `<cell>-main-vs-helper-0.1x.mp4`: one main run (left) and one helper run (right) at 1/10 speed,
    from the probe's per-paint captures. Magenta means see-through. All are under 60 KB.

The tools (the helper `xready.c`, the summary `arms2.py`, the pixel test `look.py`, the sheets
`visual.py`) are throwaway and live only in the gitignored `scratch/root/` of the
`spawn-at-blankroot-wt` worktree.
