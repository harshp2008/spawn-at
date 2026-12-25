# X11 blank frame 04: the helper, round 2 (stopped before the end)

Run 2026-12-21 17:13 to 2026-12-22 00:19 IST. Written up 2026-12-23. **Machine: main laptop** (HP
Laptop 15-fd1xxx, Core Ultra 7 155H, Intel Arc, 22 GiB, Ubuntu 24.04.5, GNOME Shell 46.0, mutter
46.2, XWayland 23.2.6, 1920x1080; full list in `README.md`). Private headless Shell only. Branch
`docs/x11-xwatch-helper-02`, on top of `1082f9d`. No product code was changed.

## In short

- A helper outside GNOME Shell reads XWayland's own picture of each window and tells a test copy of
  the extension when the app has drawn. Round 2 also read the window edges, so that a thin strip
  cannot hide, with a 250 ms time limit.
- Over 520 runs per version, the probe's blank test found a blank window in 163 runs on main and 28
  with the helper. The session reported that the pass rule set in advance was **not** met. Nothing
  was built into spawn-at.
- Black or clear windows make the helper wait the full limit every time (120 of 120 runs).
- A second idea, painting a noise marker into the hidden window so that black content can be told
  from "nothing drawn", was dropped. The noise reached the screen.
- The run stopped on two GNOME Shell crashes: first the live Shell, later the private test Shell.

## Words used here

- **Helper**: the throwaway program that reads XWayland's window picture (`xready`, later `xnoise`).
- **Cap**: the longest the extension waits for the helper before it shows the window anyway.
- **Blank (probe's test)**: the older test in the paint probe. Round 1 showed that it misses many
  one-frame flashes.
- Labels: MEASURED (we ran it; a file or log is named), READ (from code or a document), INFERRED (our
  reading of measured lines), HYPOTHESIS or GUESS (not tested), REPORTED (stated by the session that
  ran it; the per-run files are not on this laptop, so it was not re-checked).

## 1. What changed from round 1

- The grid test reads 45 small patches, including patches at the edges.
- Task A check, 10 runs per version on three black or clear windows (ffplay with a black source, kitty
  with a fully clear background, xterm on black): the helper hit its cap in 30 of 30 runs and main
  never waited. REPORTED. The grid test treats black and see-through real content as "empty".

## 2. The noise marker (Task E): tried and dropped

The idea: before the app draws, write random but known pixels into the sampled patches of the hidden
window. A patch counts as drawn by the app once our noise is gone. The helper restores the pixels
before the window is shown, so our noise must never be seen.

- Our noise reached the screen in 7 of 120 runs when written into the window (batch N51) and in 1 of
  32 runs when written into XWayland's window picture (batch Y46). Only Chrome and the text editor,
  15 to 25 patches in one frame. REPORTED, found by an exact match to the logged seed.
- The design's safety rule was "our noise never reaches the screen", so it was **dropped**.
- Writing a whole 1900x1003 window cost 22 to 42 ms under a server lock and delayed that window's
  reveal by about 80 ms. So only the patches were filled. REPORTED.
- GUESS: the app keeps a copy of the filled picture that we cannot see, and shows it on a later
  buffer swap. Not tested.
- Bugs found and fixed in the smoke runs, before it was dropped: a window filled twice after Mutter
  framed it; old noise copied after a resize; 45 separate reads taking 225 to 263 ms; a 40 ms
  fallback that could show an older frame. REPORTED.

## 3. Edge fix: inset by the frame extents

GTK and Chrome windows have a see-through shadow border (`_GTK_FRAME_EXTENTS`). The new edge patches
sat in it, so they never looked drawn. The fix moves the patches inside the border.

| Batch | Edge fix | Cap hits | MEASURED in |
| :-- | :-- | :-- | :-- |
| G51 (12 setups, 10 runs each) | no | 90 of 120 | `data/helper-caps-edge-fix.csv` |
| G81 and G82 (eog) | yes | 0 of 20 | same file |
| G81 and G82 (text editor, both setups) | yes | 2 of 40 | same file |

The session reported the 2 as both in the "saved size deleted" setup, and 0 in "one already open".

## 4. Phase 1: main against the grid helper

40 runs per setup and version, calculator 80. 12 setups: text editor with its saved size deleted,
text editor with one window open, calculator, eog, Qt 6, VS Code, Qt 5, Chrome first start, Chrome
already running, ffplay black, kitty clear, xterm black. All windows were XWayland. Cap 250 ms, edge
fix in.

| Count, over 520 runs each | main | grid helper | Label |
| :-- | --: | --: | :-- |
| Blank runs (probe's test) | 163 | 28 | REPORTED |
| Helper cap hits | 0 | 128 | REPORTED; recounted 127 of 520 (MEASURED, `data/helper-caps-phase1.csv`) |
| Runs with an old-size frame | 1 | 7 | REPORTED |
| Wrong final size | 48 | 52 | REPORTED |

The recount and the report differ by one cap hit. The reason was not found. The main version has no
helper wait, and its saved Shell logs hold no helper line (MEASURED, batches M51, M53 to M58; the log
of M52 was never saved).

Recounted cap hits by app (MEASURED): ffplay 40 of 40, kitty 40 of 40, xterm 40 of 40, text editor 4
of 80, calculator 3 of 80, all other setups 0.

Where the helper did worse than main (REPORTED, probe's test):

- Text editor, saved size deleted: blank in 16 of 40 runs with the helper, 2 of 40 on main.
- Calculator: blank in 9 of 80 runs with the helper, 0 of 80 on main.
- Chrome first start: the window appeared 75 ms later (median).

The "blank" column comes from the probe's own test. It was **not** rechecked with the stricter pixel
test of round 1 or by eye, so the two versions' blank counts may both be too low.

## 5. Crash 1: the live GNOME Shell (21 Dec, 19:35)

| Claim | Label |
| :-- | :-- |
| The live Shell (pid 6613) logged an X error `BadWindow`, request code 25 (SendEvent), then "GNOME Shell crashed with signal 5" at 19:35:59. systemd marked it core-dump at 19:40:31 and started a new Shell (pid 255389) at 19:42:59. | MEASURED (journal, read by the session) |
| No rig batch was running at 19:35. Running: an offline frame checker that only reads PNG files, and an idle private headless Shell (pid 138393, started 18:58:49). | MEASURED |
| No batch of ours caused it, since none was running. | INFERRED |
| Whether the idle private Shell played any part. | not known |
| The owner says this is a known Mutter crash (also 23 Nov and 18 Dec). No cause is claimed here. | owner's statement |

A second line at 19:43:46 from the new Shell, `g_hash_table_steal_extended: assertion 'hash_table !=
NULL'`, came 47 s after it started, before any of our work resumed (MEASURED). The session then
resumed, with the owner's answers.

## 6. Crash 2: the private test Shell (22 Dec, 00:18)

It happened in the first 10,000 ms cap run on ffplay black (batch S91).

| Claim | Label |
| :-- | :-- |
| Just before the end, the log shows "already disposed" errors on a window object, with stack traces in the extension's `cloak.js` and `extension.js`. | MEASURED (`data/private-shell-crash-S91.txt`) |
| Then `meta_window_get_work_area_for_monitor: assertion 'which_monitor >= 0' failed`, then spawn-at's "Window is oversized (700x500)" warning. | MEASURED |
| Then `libmutter:ERROR:../src/core/window.c:5532:meta_window_get_workspaces: code should not be reached`, "Bail out!", and XWayland lost its connection. | MEASURED |
| The private Shell was gone at 00:19:07. The live Shell was unaffected. | MEASURED (rig isolation log) |
| The Shell died on the `meta_window_get_workspaces` check, which aborts the process. The work-area line is the step before it, not the fatal one. | INFERRED |
| The window was already closed while the extension still acted on it. | INFERRED (from the "disposed" lines) |
| The 10,000 ms wait lets a window close while the extension still holds it hidden, and the extension then moves a window that has no monitor. | HYPOTHESIS, not tested |

Correction (2026-12-23): the round 2 progress log names only the work-area assertion. The log also
holds the fatal `meta_window_get_workspaces` line after it.

This extension copy was the throwaway test version with the helper wait. The crash was not
investigated further.

## 7. Cap tiers

The cap tiers ran the grid helper with a longer limit, 10 runs per setup, on 16 setups (the 12 above
and 4 synthetic slow-start windows). MEASURED from the rig logs:

| Cap | Runs | Synthetic slow windows | Black or clear | State |
| --: | --: | --: | --: | :-- |
| 1000 ms | 160 | 40 | 30 | finished |
| 1500 ms | 160 | 40 | 30 | finished |
| 4000 ms | 160 | 40 | 30 | finished |
| 10,000 ms | 81 | 0 | 1 | stopped by crash 2 |

The blank counts of these tiers were **not** analysed, and their per-run files are not on this laptop.

Correction (2026-12-23): the brief for the write-up listed "remaining cap tiers, synthetic slow-start
windows" as not run. The rig logs show tiers 1000, 1500 and 4000 did run, slow windows included. What
did not run: the 10,000 ms tier after its first ffplay run, the slow windows at 250 ms, and the
one-core check.

## 8. Not run

- 10,000 ms cap tier beyond its first 81 runs.
- Synthetic slow-start windows at the 250 ms cap.
- One-core (slow laptop) check.
- Analysis of the 1000, 1500 and 4000 ms tiers.
- The stricter pixel test and the check by eye on the phase 1 "blank" column.
- A real screen, real Xorg, other GNOME versions, the GNOME 42 to 44 extension.
- Building anything into spawn-at (no config switch, no revert commit needed).

## 9. Not sure

- All REPORTED numbers: the per-run files are not here.
- Why the recount gives 127 cap hits and the report 128.
- Why the helper did worse than main on the text editor's first start and the calculator.
- Both crash causes.

## Corrections

- 2026-12-23: the round 2 progress log named only the work-area assertion for crash 2 (section 6).
- 2026-12-23: the write-up brief listed the cap tiers and slow windows as not run (section 7).
- 2026-12-23 (from `x11-blank-frame-05`): the 10,000 ms tier never held a window for 10 s. The
  product's `cloak.js` shows any hidden window after 6 s, so that tier tested a wait of about 6 s at
  most (sections 6 and 7).
- 2026-12-26 (from `x11-blank-frame-07`): correction to the line above. It is true for what the screen
  showed. The placement still waited the full 10,000 ms and then moved the window; the private Shell crash
  of this run came then. Cause and fix: `docs/evidence/x11-blank-frame-07/findings.md`.
- 2026-12-23 (from `x11-blank-frame-05`): the same crash chain was seen again on GNOME 50.1, on another
  machine. There the helper was not blank more often than main on the text editor or the calculator.
