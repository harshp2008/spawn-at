# zero-flash-01: the frames the X11 marker still let through

**What this run was.** Work toward zero flashes for XWayland programs with the experimental setting
`wait.x11_marker`. It started from the frames that the per-pixel test still flagged in record 6.55: Qt 5,
Qt 6 and VS Code showed one or two frames laid out for another size (fault G). The run changed the marker
helper in five steps, traced what the programs draw after a resize, and measured the base against the fix.
OLD-LAPTOP (ASUS VivoBook, i7-10510U, 7 GiB), 2026-12-26. Capture was in-compositor: a private headless
GNOME Shell 50.1 at 1920x1080 saved every shown frame. It is not the real screen and not a live session.

Record: `docs/experiments/2026-12-26-zero-flash-06.md`. Results: `findings.md`.

**Versions.** Base `d167a03` (head of `feat/x11-marker-gate`, PR #112). Fix steps on branch
`spawn-at-zero-flash`: `24b9c75` (step 1), `61b2f94` (step 2), `732e3f2` (step 3, replaced), `effc464`
(step 4), `80bec81` (step 5, the version measured as "fix"). Every binary was built from a `git archive` of its
commit, with its own target folder; the sha256 of each is in `data/binaries.txt`.

**How to read the files.**

- `data/matrix.csv`: one row per run of the quiet matrix (rounds 961 to 964). `arm` is `s` (base) or `l`
  (fix), `cell` the app, `label` the app, the X11 or native kind and the size, `orig` and `v3` the verdicts
  of the per-pixel test (1 = flash) as defined in record 6.57, `orig_why` and `v3_why` the check that
  flagged it, `marker` and `marker_waited_ms` the outcome the extension logged.
- `data/matrix-busy.csv`: the busy rounds 991 and 992 (arms `s` base, `o` step 6), same columns.
- `data/waits-busy.txt`: median and 90th percentile of `marker_waited_ms` for those rounds.
- `data/leak.txt`: per app, runs of the visible-marker build (round 995) with a marker patch found in a shown frame,
  and runs whose planted control was found.
- `data/trace-*.txt`: timelines of the traced test builds, runs 0 to 4 of each traced cell (`T` the first trace
  build, `U` the second). One line per event: ms after the helper started
  watching, then the helper's view (a drawing with its size and place, `covered`, `ready`) or a frame the
  probe saw shown, with the per-pixel verdict of that frame against the settled one.
- `data/qt-drawings.txt`: for every traced Qt run, the times of the drawings of 100x100 px or more.
- `data/chrome-first-start.txt`: time from the resize order to the first frame with content, from the
  6.55 cells (no new capture).
- `data/load.txt`: the load at the start and the end of each round.
