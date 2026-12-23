# X11 content helper, round 2: experiment record (CC-X11-XWATCH-HELPER-02)

**Status:** stopped before the end (two GNOME Shell crashes). Not shipped. Record written 2026-12-23
from the progress log (`2026-12-21-x11-xwatch-helper-02-progress.md`) and the copied rig logs. No new
measuring was done for it.

## Metadata

| Item | Value |
| :-- | :-- |
| Machine | **Main laptop**: HP Laptop 15-fd1xxx, Intel Core Ultra 7 155H (22 threads), Intel Arc Graphics (Meteor Lake-P), 22 GiB RAM, built-in eDP-1 1920x1080 |
| OS | Ubuntu 24.04.5 LTS, kernel 7.0.0-56-generic |
| GNOME Shell, mutter, XWayland | 46.0, 46.2-1ubuntu0.24.04.18, 23.2.6-1ubuntu0.8 |
| Date, IST | 2026-12-21 17:13 to 2026-12-22 00:19 (two stops) |
| Model | Claude Opus 5.5 |
| Branch, commit | `docs/x11-xwatch-helper-02`, on top of `1082f9d` (PR #107's head) |
| spawn-at binary | `DEV BUILD` 0.2.4, previous commit `45ad853`, the same file in both versions |
| Extension under test | main: `extension.js` sha256 `413a9ee…` (same as `main` `9aa9458`); helper: `84174a6…` (throwaway wait hook) |
| Rust version | not recorded |
| Tool hashes | `docs/evidence/x11-blank-frame-04/data/round2-tool-hashes.sha256` |
| Evidence | `docs/evidence/x11-blank-frame-04/` |

## Running record

### Done

- Task A: black and clear windows make the grid helper hit its cap (30 of 30), main never waits.
- Task E: noise marker built, smoke tested, dropped.
- Edge fix (inset by the frame extents), checked in G81 and G82.
- Phase 1: main against grid+edges, 40 runs per setup, calculator 80.
- Cap tiers 1000, 1500, 4000 ms (not analysed); 10,000 ms started.

### To do (not done when it stopped)

- The rest of the 10,000 ms tier, slow windows at 250 ms, the one-core check.
- Recheck the blank column with the stricter pixel test and by eye.
- Analyse the cap tiers.

### Bugs found (rig and prototype only; no product code changed)

| Bug | Where it started | Fix |
| :-- | :-- | :-- |
| A client that Mutter later framed was filled with noise twice | noise design | a framed client is no longer a top-level; a target filled at its size is not filled again |
| Old noise copied after a resize | noise design | restore at the old geometry first |
| 45 separate patch reads took 225 to 263 ms | noise design | 9 strip reads |
| A 40 ms fallback could show an older frame | test hook | removed |
| Edge patches sat in the GTK shadow border (90 of 120 cap hits) | edge sampling added in this round | inset by `_GTK_FRAME_EXTENTS` |
| Private Shell aborted in the 10,000 ms tier | not known | not fixed, not investigated |

## Result

Phase 1, main laptop, GNOME 46.0, cap 250 ms, 520 runs per version, all XWayland.

| Count | main | grid+edges helper | Label |
| :-- | --: | --: | :-- |
| Blank runs (probe's test) | 163 | 28 | REPORTED |
| Helper cap hits | 0 | 128 | REPORTED; recounted 127 (MEASURED) |
| Old-size runs | 1 | 7 | REPORTED |
| Wrong final size | 48 | 52 | REPORTED |

| Point | main | helper | Label |
| :-- | --: | --: | :-- |
| Black or clear windows that waited the full cap | n/a | 120 of 120 | MEASURED |
| Text editor first start, blank | 2 of 40 | 16 of 40 | REPORTED |
| Calculator, blank | 0 of 80 | 9 of 80 | REPORTED |
| Chrome first start, shown later by | | 75 ms | REPORTED |

The session reported that the pass rule set in advance was not met. No production code was written.

The edge-inset fix (G81 and G82, 20 runs per setup): eog 0 cap hits, editor one open 0, editor with
saved size deleted 2 (MEASURED total for the two editor setups: 2 of 40).

**Task E, dropped:** our noise reached the screen in 7 of 120 runs (window writes) and 1 of 32
(pixmap writes) (REPORTED). The design's safety rule was that it never does.

## Crashes

**Live GNOME Shell, 21 Dec 19:35.**

- MEASURED: pid 6613 logged X error `BadWindow`, request code 25 (SendEvent), then "GNOME Shell
  crashed with signal 5" at 19:35:59. New Shell pid 255389 at 19:42:59. No rig batch was running; an
  offline PNG checker and an idle private Shell (pid 138393) were.
- INFERRED: no rig batch caused it.
- Not known: whether the idle private Shell played a part. Owner: a known Mutter BadWindow/SendEvent
  crash (also 23 Nov and 18 Dec); no cause is claimed here.

**Private headless Shell, 22 Dec 00:18 (batch S91, ffplay black, cap 10,000 ms, run 1).**

- MEASURED: "already disposed" errors on a window object from `cloak.js` and `extension.js`, then
  `meta_window_get_work_area_for_monitor: assertion 'which_monitor >= 0' failed`, then
  `meta_window_get_workspaces: code should not be reached`, "Bail out!". The live Shell (255389) was
  unaffected.
- INFERRED: the Shell aborted on the `meta_window_get_workspaces` check, and the window was already
  gone while the extension still acted on it.
- HYPOTHESIS: the long wait lets a window close while the extension holds it hidden.

## Not run

See `docs/evidence/x11-blank-frame-04/findings.md` section 8.

## Undo

No product code, no install, no release. Only docs commits on this branch; `git revert` them.
