# X11 blank frame 05: the helper rig on GNOME 50

Run 2026-12-23, 17:10 to 23:05 IST for the measuring. **Machine: OLD-LAPTOP** (ASUS VivoBook X521FL,
i7-10510U, 7.1 GiB, Ubuntu 26.04.1, GNOME Shell 50.1, mutter 50.1, XWayland 24.1.10, 1920x1080; full
list in `README.md`). Private headless Shell only. Branch `docs/x11-xwatch-helper-02`. No product code
changed.

Labels: MEASURED (we ran it; a file is named), READ (from code), INFERRED (our reading of measured
lines), GUESS (not tested).

## In short

- The rig works on GNOME 50 after a few changes to its own scripts.
- At the 250 ms cap, on the 6 ordinary setups, the stricter pixel test failed in 130 of 281 runs on
  main and 12 of 274 with the helper.
- On black and see-through apps the helper waited the full 250 ms in 120 of 120 runs and changed
  nothing.
- With a cap of 1000 ms or more, the pixel test failed in 0 of 239 runs on the ordinary setups.
- The run ended with a crash of the private test Shell, the second of this kind. The live Shell was not
  touched. No pull request was opened.
  (Note, 24 Dec: the branch was pushed and a draft pull request opened after the run, on the owner's
  standing yes. The crash gets its own investigation in a later run, before anyone raises the wait
  above 250 ms.)
- Other jobs loaded the laptop for part of the run. Those runs are reported apart.

## Words used here

- **Helper**: the throwaway program that reads XWayland's window picture and tells a test copy of the
  extension when the app has drawn.
- **Cap**: the longest the extension waits for the helper.
- **Probe's blank**: the older blank test in the paint probe.
- **Seen bad**: the stricter pixel test of `x11-blank-frame-03`: a frame on screen with at least 10% of
  the window see-through, black or the GNOME background colour.
- **Ordinary setups**: text editor (saved size deleted), text editor (one window open), calculator,
  eog, Chrome first start, Chrome already running. The other three are ffplay showing black, a clear
  kitty and a black xterm.
- **Quiet run**: the laptop's 1-minute load was 4 or lower when the run started.

## 1. The rig on GNOME 50 (MEASURED)

- The private headless Shell (mutter 50.1) started on the first try, with XWayland on `:2`, both test
  extensions active and the isolation check OK.
- Changes needed: `gnome-shell` has no `--sm-disable`, and the paint probe's metadata allowed GNOME 46
  only. The other changes are for this laptop, for safety or for the later batches. The C, shell and
  Rust changes are in `data/rig-gnome50.diff`; all are listed in the experiment record.
- All four X tools refused `:0`, `:1` and `:3` and accepted only the private `:2`
  (`data/guard-tests.txt`). Two of them (`xwatch`, `slowwin`) had no guard before this run.
- On GNOME 50 the extension's log labels XWayland windows `proto=X11`. `Meta.is_wayland_compositor`
  is gone, so the extension takes the X11 branch of its label (`extension.js`, `logger.js`, READ).
  Every branch on the label treats `X11` and `XWayland` the same, so only the log is wrong (READ). The
  summary script first discarded all 90 smoke runs for this; it now accepts both labels, and still
  requires the helper to have seen the X window.

## 2. Smoke (MEASURED, `data/smoke-runs.csv`, `data/smoke-seen.csv`)

9 setups, 5 runs per version, cap 250 ms. This checks that the rig works. It is not a result. All 90
runs were XWayland. All 18 cells ended normally and every isolation check was OK. The helper wait ran
in the helper version only. It hit its cap in 18 of 45 runs.

## 3. Load from other jobs

While the baseline ran, a `pytest` suite of another project and a CPU burner started by another session
loaded the laptop. The 1-minute load reached 25 on 8 threads. The first run over 4 was at 19:00. They
were not ours and were left alone.

- A run with a load over 4 is called loaded. We chose this cut after seeing the loads.
- The calculator-only baseline rounds (215 to 218) were mostly loaded. They were redone as rounds 231
  to 235 once the laptop was quiet. Both sets are kept.
- From then on every batch waited until the load had been under 2.5 for a minute before it started a
  Shell.

Load changed a result (MEASURED, `data/baseline-runs.csv`, `data/calc-redo-runs.csv`). On main the
calculator showed an old-size frame in 29 of 46 loaded runs and 2 of 84 quiet runs.

## 4. GNOME 50 baseline: main against the helper, cap 250 ms

40 runs per setup and version, calculator at least 80. Quiet runs only (rounds 211 to 218 and 231 to
235). MEASURED in `data/baseline-runs.csv` and `data/calc-redo-runs.csv`.

| Setup | Version | Runs | Probe's blank | Seen bad | Helper cap | Show median ms |
| :-- | :-- | --: | --: | --: | --: | --: |
| Text editor, saved size deleted | main | 40 | 0 | 4 | - | 97 |
| Text editor, saved size deleted | helper | 40 | 0 | 4 | 4 | 107 |
| Text editor, one window open | main | 40 | 0 | 17 | - | 38 |
| Text editor, one window open | helper | 40 | 0 | 0 | 0 | 51 |
| Calculator | main | 84 | 1 | 23 | - | 142 |
| Calculator | helper | 75 | 0 | 5 | 8 | 147 |
| eog | main | 37 | 0 | 17 | - | 33 |
| eog | helper | 40 | 0 | 0 | 0 | 106 |
| Chrome first start | main | 40 | 40 | 40 | - | 50 |
| Chrome first start | helper | 39 | 3 | 3 | 5 | 262 |
| Chrome already running | main | 40 | 27 | 29 | - | 49 |
| Chrome already running | helper | 40 | 0 | 0 | 0 | 90 |
| ffplay black | main | 40 | 0 | 40 | - | 32 |
| ffplay black | helper | 40 | 0 | 40 | 40 | 294 |
| kitty clear | main | 40 | 0 | 40 | - | 40 |
| kitty clear | helper | 40 | 0 | 40 | 40 | 294 |
| xterm black | main | 40 | 0 | 40 | - | 50 |
| xterm black | helper | 40 | 0 | 40 | 40 | 303 |
| All 6 ordinary setups | main | 281 | 68 | 130 | - | 55 |
| All 6 ordinary setups | helper | 274 | 3 | 12 | 17 | 110 |
| All 9 setups | main | 401 | 68 | 250 | - | 49 |
| All 9 setups | helper | 394 | 3 | 132 | 137 | 151 |

- The pixel test cannot judge the black and clear setups: their real content is black or see-through.
  All 120 runs of each version count as bad.
- Wrong final size: 99 of 401 on main, 100 of 394 with the helper. Chrome stayed at least 544 px high
  (asked 480), eog at least 511 (asked 420), and xterm resizes in whole character cells (INFERRED from
  the sizes).
- The 250 ms gate cap of the extension was hit in 13 quiet runs of each version.
- The 105 loaded runs are not in this table. Old-size frames among them: main 29 of 49, helper 0 of 56.

## 5. Next to the 21 Dec run, on another machine

These two runs are on different machines and GNOME versions, and have different setups. Do not add
them up or compare the totals.

| Machine | Setups, runs per version | Version | Probe's blank | Helper cap | Old size | Wrong final size |
| :-- | :-- | :-- | --: | --: | --: | --: |
| Main laptop, GNOME 46.0, 21 Dec | 12, 520 | main | 163 | - | 1 | 48 |
| Main laptop, GNOME 46.0, 21 Dec | 12, 520 | helper | 28 | 128 (recount 127) | 7 | 52 |
| OLD-LAPTOP, GNOME 50.1, 23 Dec | 9, 401 quiet | main | 68 | - | 2 | 99 |
| OLD-LAPTOP, GNOME 50.1, 23 Dec | 9, 394 quiet | helper | 3 | 137 | 1 | 100 |

Source for 21 Dec: `x11-blank-frame-04/findings.md` section 4 (REPORTED there).

The 21 Dec run had two setups where the helper was blank more often than main. That did not happen
here:

| Machine | Setup | main blank | helper blank |
| :-- | :-- | --: | --: |
| Main laptop, 21 Dec | Text editor, saved size deleted | 2 of 40 | 16 of 40 |
| OLD-LAPTOP, 23 Dec | Text editor, saved size deleted | 0 of 40 | 0 of 40 |
| Main laptop, 21 Dec | Calculator | 0 of 80 | 9 of 80 |
| OLD-LAPTOP, 23 Dec | Calculator, quiet | 1 of 84 | 0 of 75 |

We do not know why.

## 6. Longer caps (helper version only, 10 runs per setup)

MEASURED in `data/tiers-runs.csv`, `data/long-runs.csv` and `data/slowlong-runs.csv`. The 4000 and
10,000 ms caps were not run on the black and clear setups (owner's decision, 18:10).

**The 6 ordinary setups, quiet runs:**

| Cap | Runs | Probe's blank | Seen bad | Helper cap hits | Show median ms | Show max ms |
| --: | --: | --: | --: | --: | --: | --: |
| 250 ms (section 4) | 274 | 3 | 12 | 17 | 110 | 690 |
| 1000 ms | 60 | 0 | 0 | 1 | 110 | 1033 |
| 1500 ms | 60 | 0 | 0 | 0 | 107 | 1057 |
| 4000 ms | 59 | 0 | 0 | 0 | 107 | 1087 |
| 10,000 ms | 60 | 0 | 0 | 0 | 103 | 1071 |

**Black and clear setups:** at 1000 and 1500 ms all 30 runs per cap were still seen bad. They were only
shown later, after about 1.05 s and 1.55 s.

**Slow-start test windows** (our own window that stays empty for 2, 4 or 8 seconds, or for ever). Each
cell is "seen bad of 10, median time until shown":

| Cap | 2 s | 4 s | 8 s | never |
| --: | :-- | :-- | :-- | :-- |
| 250 ms, main (no helper) | 10, 42 ms | 10, 38 ms | 10, 31 ms | 10, 35 ms |
| 250 ms, helper | 10, 0.31 s | 10, 0.31 s | 10, 0.31 s | 10, 0.30 s |
| 1000 ms | 10, 1.05 s | 10, 1.05 s | 10, 1.05 s | 10, 1.05 s |
| 1500 ms | 10, 1.55 s | 10, 1.55 s | 10, 1.56 s | 10, 1.55 s |
| 4000 ms | 0, 2.02 s | 0, 4.03 s | 10, 4.04 s | 10, 4.04 s |
| 10,000 ms | 0, 2.02 s | 0, 4.02 s | 10, 5.98 s | crashed, see section 8 |

A 10,000 ms cap does not hold a window for 10 seconds. The product's `cloak.js` shows any hidden window
after 6 seconds (READ, line 49). The 8 s window at that cap was shown after 5.98 s, still empty
(MEASURED). So the 10,000 ms tiers here and on 21 Dec only ever tested a wait of about 6 s.

## 7. One core (slow laptop check), cap 250 ms

The private Shell, the helper and the apps ran on CPU 0, the Shell at nice 10. XWayland stayed on all
CPUs, because it was already running. 10 runs per setup and version. MEASURED in
`data/onecore-runs.csv`, quiet runs.

| Setup | Version | Runs | Probe's blank | Seen bad | Helper cap |
| :-- | :-- | --: | --: | --: | --: |
| Chrome first start | main | 7 | 7 | 7 | - |
| Chrome first start | helper | 10 | 10 | 10 | 10 |
| Chrome already running | main | 10 | 10 | 10 | - |
| Chrome already running | helper | 10 | 0 | 0 | 0 |
| All 6 ordinary setups | main | 57 | 17 | 26 | - |
| All 6 ordinary setups | helper | 60 | 10 | 11 | 12 |

On one core, Chrome's first start beat the 250 ms cap in 10 of 10 runs, and the window was blank in all
of them.

## 8. The crash

At 23:04:33 the private test Shell aborted (MEASURED, `data/private-shell-crash-S225.txt`). It was the
second run of the never-drawing window at the 10,000 ms cap.

The lines, in order: "object ... already disposed" errors from the test copy of `extension.js`, then
`meta_window_get_work_area_for_monitor: assertion 'which_monitor >= 0' failed`, then
`meta_window_get_workspaces: code should not be reached`, which ends the process.

The same chain ended the 21 Dec run on GNOME 46 at the same cap (`x11-blank-frame-04`, section 6).

- HYPOTHESIS: the extension keeps using a window that was destroyed while it was still waiting for it.
  Not tested.
- Whether the released extension can do this is not known. The crashing copy had the test wait added.
  The released one waits at most 250 ms.

Nothing was rerun or investigated after the crash (the run's stop rule). The live Shell (pid 4500) was
unchanged, its journal had no line about spawn-at or Mutter windows, and no rig process or sandbox was
left.

## 9. Not run

- 9 of 10 runs of the never-drawing window at the 10,000 ms cap (the crash).
- VS Code (not installed: third-party repository), Qt 5 and Qt 6 Assistant (not installed).
- 4000 and 10,000 ms on the black and clear setups.
- A real screen. The noise marker. The released extension under any of these caps.
- The push and the draft pull request (both done on 24 Dec, after the run).
- The investigation of the crash. It is a later run, and comes before anyone raises the wait above
  250 ms.

## 10. Not sure

- Why the calculator hit the helper cap more often here (8 of 75 quiet) than on 21 Dec (3 of 80).
- Whether a load under 4 is low enough. Quiet runs still shared the laptop with the owner's desktop.
- The three black and clear apps and the slow windows were rebuilt from their descriptions. The 21 Dec
  commands may have differed.
- Longer caps were measured with 10 runs per setup.

## Corrections

- 2026-12-23: `x11-blank-frame-04` and TEST_LOG 6.52 report a 10,000 ms cap tier. The window can be
  held 6 s at most (section 6), so that tier never tested 10 s. Dated notes were added there.
