# x11-blank-frame-02

The question: what is the blank frame an XWayland window can show right after spawn-at resizes it,
and can waiting remove it? Run on 2026-12-21 in a private headless GNOME Shell 46.0 with Xwayland
23.2.6. Branch `fix/x11-blank-frame-wait`. Start with `findings.md`.

The change it produced is the commit `feat: add wait.x11_settle_ms, a fixed wait after the X11
texture gate`, `9cb5740`. To undo it: `git revert 9cb5740`. The documentation commit
after it can stay.

## Files in `data/`

- `arms-summary.txt`: the three versions (main, 60 ms wait, sync answer) per app: blank runs,
  old-size runs, wrong final sizes, cap hits, time until shown, what the blank frames look like.
- `runs-arms.csv`: one row per run (720 rows) behind that summary. `show_ms` is the first visible
  frame minus the size request; `empty_frames` is the probe's blank count; `first_look` is black,
  see-through or partial.
- `calc-check.txt`: the extra 80 calculator runs per version (main and wait), made after the main
  comparison.
- `trace-summary.txt`: the X-side trace, 10 runs per app: when the resize was seen, when commits were
  allowed again, when real content arrived, and when the sync answer came.
- `sync-answers.txt`: for every window that got our sync request, whether a resize followed and
  whether it answered.
- `chrome-cold-timeline.txt`: when Chrome's processes started, when the window appeared, and when its
  first content came, 10 first starts.
- `plain-control.txt`: launches without spawn-at. Inconclusive; see findings section 4.
- `sync-answer-prototype.diff`: the throwaway extension change that waited for the sync answer. Not
  shipped.

The raw cells (pictures per paint, logs, the 2 MB X traces) and the throwaway scripts stay in the
gitignored `scratch/` of the worktree. They are not committed.
