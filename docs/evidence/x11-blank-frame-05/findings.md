# X11 blank frame 05: the helper rig on GNOME 50

Run 2026-12-23, 17:10 IST onwards. **Machine: OLD-LAPTOP** (ASUS VivoBook X521FL, i7-10510U, 7.1 GiB,
Ubuntu 26.04.1, GNOME Shell 50.1, mutter 50.1, XWayland 24.1.10, 1920x1080; full list in
`README.md`). Private headless Shell only. Branch `docs/x11-xwatch-helper-02`. No product code changed.

Labels: MEASURED (we ran it; a file is named), READ (from code), INFERRED (our reading of measured
lines), GUESS (not tested).

## Words used here

- **Helper**: the throwaway program that reads XWayland's window picture and tells a test copy of the
  extension when the app has drawn.
- **Cap**: the longest the extension waits for the helper (250 ms here).
- **Probe's blank**: the older blank test in the paint probe.
- **Seen bad**: the stricter pixel test of `x11-blank-frame-03`: a frame on screen with at least 10% of
  the window see-through, black or the GNOME background colour.

## 1. The rig on GNOME 50 (MEASURED)

- The private headless Shell (mutter 50.1) started on the first try, with XWayland on `:2`, both test
  extensions active and the isolation check OK.
- Changes needed: `gnome-shell` has no `--sm-disable`, and the paint probe's metadata allowed GNOME 46
  only. The other changes are fixes for this laptop and safety fixes; all are in
  `data/rig-gnome50.diff`, listed in the experiment record.
- All four X tools refused `:0`, `:1` and `:3` and accepted only the private `:2`
  (`data/guard-tests.txt`). Two of them (`xwatch`, `slowwin`) had no guard before this run.
- On GNOME 50 the extension's log labels XWayland windows `proto=X11`. `Meta.is_wayland_compositor`
  is gone, so the extension takes the X11 branch of its label (`extension.js`, `logger.js`, READ).
  Every branch on the label treats `X11` and `XWayland` the same, so only the log is wrong (READ). The
  summary script first discarded all 90 smoke runs for this; it now accepts both labels, and still
  requires the helper to have seen the X window.

## 2. Smoke (MEASURED, `data/smoke-runs.csv`, `data/smoke-seen.csv`)

9 setups, 5 runs per version, cap 250 ms. This checks that the rig works. It is not a result. All 90
runs were XWayland. All 18 cells ended normally and 43 of 43 isolation checks were OK.

- The helper wait ran in the helper version and not in main. It hit its cap in 18 of 45 runs: all 15
  black or clear runs, and one each in the text editor first start, calculator and Chrome first start.
- Probe's blank: main 8 of 45, helper 1 of 45.
- Wrong final size: 12 of 45 in both. Chrome stayed at least 544 px high (asked 480), eog at least
  511 (asked 420), and xterm resizes in whole character cells (INFERRED from the sizes).
- The stricter pixel test cannot judge the black and clear setups: their real content is black or
  see-through, so every run of both versions counts as bad.

## 3. Not run

VS Code (not installed: third-party repository), Qt 5 and Qt 6 Assistant (not installed), any cap
other than 250 ms, the slow-laptop check, a real screen.
