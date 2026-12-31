# spawn-at is paused

**Status:** paused on 2026-12-31. Nobody is working on spawn-at now. The last release is v0.2.5
(2026-12-30). This page says what works, what is not built, what is not fixed, and how to start again.
Each line names where its facts come from. A line marked READ was taken from a file or a GitHub page;
a line marked MEASURED comes from a run whose record is named.

## What works

- `spawn-at spawn` starts an app and puts its window at a set place and size. On GNOME Shell the
  window stays invisible until it has been placed (READ: `README.md`, "How it works").
- GNOME Shell 46 on Wayland is the one setup tested in earnest, with builds before v0.2.5. The tagged
  v0.2.5 was not run in a live session (READ: `README.md`, "Support").
- GNOME Shell 50.1 on Wayland is partly tested: one run with 9 of 36 required cases failed, all "below
  the minimum size" cases (READ: `README.md`, "Support"; issue #89).
- Filmed with a phone camera on 2026-12-31 (old laptop, GNOME Shell 50.1 on Wayland, the installed DEV
  BUILD 0.2.4 at commit `777867c-dirty`, one monitor, native Wayland apps): no Chrome, VS Code or
  GNOME Calculator window was shown in a wrong place, in 0 of 40 clips. The rig found 50 of 50
  planted one- and two-frame flashes after its fix, so a wrong place is seen. Calculator was clean in
  10 of 10 clips and Chrome in 19 of 20 (its growing frames are GNOME's own open animation). VS Code
  showed one frame of an empty window at its place in 5 of 10 clips, and 2 of 10 launches timed out
  in spawn-at (MEASURED: `docs/evidence/flash-truth-session-01/` and
  `docs/evidence/flash-truth-missed-plants-01/` on the branches of #124 and #125, analysis build
  `9dbfb3d`). A clean verdict is not proof of no flash at the window's own place: 45 of 46 clean
  clips had frames the camera saw only in torn pictures. Correction (2026-12-31): under Harsh's rule
  that a full-size window appearing at its own place is an opening, Chrome is clean in 20 of 20 and
  VS Code in 7 of 10, with 0 flashes (the other 3: 2 no window, 1 cannot judge). Judged again in
  draft pull request #128 (FLASH-MATRIX-DETECTOR-01).
- Install, update and uninstall: `install.sh`, `spawn-at update` (checks the download's SHA-256 since
  v0.2.5, and takes a lock) and `spawn-at uninstall` (READ: `CHANGELOG.md`, 0.2.5).
- The documentation site: <https://harshp2008.github.io/spawn-at/>.

## What is not built

- Keeping a window always on top or always at the bottom.
- A widget layer (windows that sit on the desktop like widgets).
- More Linux distributions: only Ubuntu was used (24.04 with GNOME 46 and 26.04 with GNOME 50.1).
  Fedora, Arch, Debian and others were never run.
- Real Sway sessions, other Sway versions, i3, KDE, Windows and macOS. Sway exists only as an
  experimental backend run against a private headless Sway 1.9 (READ: `README.md`, "Sway
  (experimental)").
- Work that is written but not merged, all as draft pull requests: the local flash watch (#113,
  with #116 on top), the X11 marker wait (#112, with #120 on top), the Qt size repair (#104),
  `wait.x11_settle_ms` (#106), the phone camera rig (#118, with #124 and #125 on top), and design and
  record pages (#102, #103, #105, #107, #108, #110, #111, #115, #119, #122, #123).

## What is not fixed

- Open issues #55 (GNOME 46 cannot read a window's minimum size, so `SET_SIZE_CLAMPED` never fires)
  and #89 (the GNOME 50.1 failures above).
- Issues #52, #53, #54, #61, #62, #91 and #92 are listed as fixed in v0.2.5 (`CHANGELOG.md`) but
  were still open on GitHub on 2026-12-31. They need closing by hand after a check.
- X11 and XWayland windows can still flash. They keep the old 30 ms rule; since v0.2.5 they also wait
  for a picture of the new size, but that cannot see a blank picture. The fix in #120 (0 old-size
  frames in a private GNOME Shell) is not merged and was never filmed (READ: `README.md`, "Support";
  #120).
- The 26 December flash detector check (TEST_LOG 6.57, #119) found that VS Code (9 of 40 runs) and
  Chrome (1 of 40) drew their window buttons one or two frames late, in a private headless GNOME Shell
  with XWayland. The camera never filmed XWayland, so this is not confirmed on a real screen.
- The camera rig itself: on 2026-12-31 its analysis missed 3 of 10 planted flashes until it was fixed
  (#125). A dark band the camera sees on the screen can be judged as a one-frame "misplaced" flash
  away from any window (MEASURED: `docs/evidence/flash-truth-missed-plants-01/findings.md`).

## How to pick it up again

1. Start from an up-to-date `main` and read `CLAUDE.md` (the project rules), then the table of
   contents of `docs/KNOWLEDGE.md`.
2. Decide on the open pull requests. Each stacked one names the pull request it waits for; merge the
   base first, then point the next one at `main`.
3. Run the checks CI runs (they are listed in `CLAUDE.md` under "Build and test commands") and compare
   the test counts with the last ones in `docs/TEST_LOG.md`.
4. For flashes on a real screen, use the phone camera rig: `docs/DESIGN_FLASH_TRUTH_RIG.md`
   (branch of #118 and the stacked #124 and #125), section 8a lists what to do on the day.
5. Record every run as `CLAUDE.md` says under "Recording results".

## Where the facts come from

- `README.md`, `CHANGELOG.md`, `docs/TEST_LOG.md` (6.57), the open issues and pull requests on GitHub
  on 2026-12-31.
- `docs/evidence/flash-truth-session-01/` and `docs/evidence/flash-truth-missed-plants-01/` (on the
  branches of #124 and #125).
