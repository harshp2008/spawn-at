# X11 blank frame 06: the marker works after six cycles, with one gap left

Run 2026-12-23 23:17 to 2026-12-25 (end time in the record), in two sessions. **Machine: OLD-LAPTOP** (ASUS VivoBook X521FL, i7-10510U, 7.1 GiB, Ubuntu
26.04.1, GNOME Shell 50.1, XWayland 24.1.10; for leak tests also XWayland 23.2.6, the version of the 21 Dec runs). Private headless Shell only.
Experiment branch `exp/x11-marker-03`, product branch `feat/x11-marker-gate`. Step by step story:
`docs/experiments/2026-12-23-x11-marker-03.md`.

Labels: MEASURED (we ran it; a file is named), READ (from code), GUESS (not tested).

## In short

Versions: main `b6dd398` (after v0.2.4, not released) and the built version `7eaf862` (branch `feat/x11-marker-gate`, setting on, not released).
All pictures are compositor frame captures, not the real screen. A later version may change every number.

- **The marker works.** `spawn-at` paints something of its own into a hidden X11 window. When the program has painted over it, the program has drawn,
  also when it drew plain black or clear.
- On 21 Dec the marker got on screen in 7 of 120 runs. We found out why, fixed it, and saw it in 0 of 400 runs of the fixed build, on both
  versions of XWayland.
- It is built into the product, off by default (`wait.x11_marker`). With the fixed build no run had an empty, black or see-through frame:
  0 of 400 against 205 of 400 on main (the empty test), and 0 in the black and clear programs too (the per-pixel test).
- **Not zero flicker.** A stricter per-pixel test, added on 25 Dec, found that Qt can still show one picture laid out for another window size:
  Qt 5 in 50 of 160 runs, Qt 6 in 34 of 160 (fault G, section 5). The old empty test passed all of them.
- The price: windows appear later, because `spawn-at` waits for the program. 16 ms for Chrome when it is running already, 186 ms for its first start.

## 1. Words used here

- **Marker**: 45 patches of 4x4 pixels painted into the hidden window. As **noise** (strong random colours) in tests, so that it can be found in
  captured frames. As **ink** (at most 1 of 255 away from the empty window per colour) in the product, so that nobody could see a trace of it.
- **Leak**: a frame on screen that holds the marker.
- **Seen bad** (the empty test): a shown frame with at least 10% of the window see-through, black or desktop background. It cannot judge programs that
  really draw black or clear.
- **Per-pixel test**: a shown frame that differs from the settled window, whatever the colour or size. Method and proof: `docs/FLASH_DETECTION.md`.
- **Setup**: one program in one state, for example "Chrome, already running". There are 12, with 40 runs each (calculator 80).

## 2. Why it leaked on 21 Dec, and what else was wrong

| Fault | What happened | Fix | Cycle |
| :-- | :-- | :-- | :-- |
| A | XWayland 23.2.6 keeps spare copies of a window and forgets to update one after a program shows its own buffer. A spare copy with our marker was sent later | Declare the whole window changed after the clean-up | 1, 3, 4 |
| B | At the time limit the window was shown without asking whether the marker was out | The limit takes the marker out first | 1, 2 |
| C | The repair covered only the patches | It covers the whole window | 4 |
| D | A half-empty first picture counted as finished | Such a window must be quiet for 100 ms, or be drawn 3 times | 4 |
| E | Six black dots stayed in a finished Qt 5 window: we had put "empty" back where the program did not draw again | Ask the program to repaint those places (an Expose event) | 5 |
| Ink | A pixel whose marker value was the same as before counted as painted over, about 1 in 8 | Such pixels are left out. Found by a unit test | 6 |
| F | The time of the drawing was reported too early, so a picture from before it was shown (Qt 6 black for one frame) | One X event per drawing (ef1ee7b); read the frame window, not its pixmap (7eaf862) | 7 |
| G | A drawing made at another size just before the resize counts as drawn: Qt shows one picture laid out for another size | **Not fixed**, section 5 | product |

A is MEASURED for this laptop with XWayland 23.2.6 (2 leaks in 80 runs, 0 in 20 on 24.1.10; `data/c1-spare-buffer-*.csv`,
`data/c1-editor-23.2.6-rounds383-385.csv`, `data/c1-leak-V385-run8-timeline.txt`). That it also explains the 21 Dec leaks is a GUESS: same version, same
two programs, same patch counts, but those runs have no XWayland log. One leak (F372 run 0, 1 patch, marker injected on purpose) stays unexplained.

What the data says about the four ideas of the prompt: (a) the program's own buffer keeps the marker: not seen in 160 runs; (b) Mutter shows a
picture from before the clean-up: not enough alone, forced in 10 runs with 0 leaks; (c) a program's frame overwrites the clean-up: not
seen in the same 160 runs; (d) something else: yes, A and B.

## 3. The cycles

| Cycle | Change | Leak test (4 setups) | Full matrix against the rule |
| :-- | :-- | :-- | :-- |
| 1 | None, find the cause | Causes A and B | - |
| 2 | Show only on the second picture after the clean-up | Leaked: 2 of 240 runs, and 1 of 40 with the marker injected at the worst moment (all on 23.2.6) | Not run |
| 3 | Repair at the patches after the clean-up | 0 of 320, and 0 by eye. But new faults C and D: 3 of 40 editor runs with a bad first frame | Not run, would have failed |
| 4 | Repair the whole window; settle rule | 0 of 320, and 0 by eye | Fail: Chrome first start 5 of 40 bad, clear kitty at the limit in 16 of 40, Chrome running +48 ms |
| 5 | Ask the program to repaint left-over patches | Five patches left over on purpose: repaired in 38 of 44 runs with the request, 27 of 44 without | Not run |
| 6 | Show on the program's own picture, in the same paint as the move; limit 1900 + 100 ms | 0 of 320, and 0 by eye | **Pass** |
| Built version | The same in Rust and in the extension | 0 of 320 | **Pass** |

## 4. The pass rule (round 2's, unchanged) and the built version

"Bad runs at most 2 of 40 per app family; no new old-size frames; no more wrong final sizes than main; no new cap hits; median added delay under
20 ms on warm cells." MEASURED: `data/prod-matrix-rounds611-624.csv`, `data/prod-matrix-picture-test.csv`. Main is the same product without the marker.
Highest load of any run 2.47.

| Rule | Main | Built version | |
| :-- | :-- | :-- | :-- |
| Bad runs per setup, limit 2 of 40 | up to 40 of 40 | Qt 6 1 of 40, all others 0 | pass |
| Old-size frames | 0 | 0 | pass |
| Wrong final sizes | 100 of 520 | 100 of 520, the same setups | pass |
| Time limit reached | 8 of 520 | 0 of 520 | pass |
| Added delay, text editor with one open | - | +14.3 ms | pass |
| Added delay, Chrome already running | - | +11.9 ms | pass |

All setups, medians from the size request to the first shown frame, in ms. Main and grid helper are the GNOME 50 baseline of the cycle 6 matrix, taken in the
same nights as the prototype (`data/c6-full-matrix-rounds501-514.csv`).

| Setup | Main, bad | Grid, bad | Prototype ink, bad | Built, bad | Main | Grid | Prototype ink | Main (built run) | Built |
| :-- | --: | --: | --: | --: | --: | --: | --: | --: | --: |
| Text editor, after a settings reset | 4 of 40 | 4 of 40 | 0 of 40 | 0 of 40 | 95.5 | 102.1 | 102.5 | 95.3 | 99.5 |
| Text editor, one open | 17 of 40 | 0 of 40 | 0 of 40 | 0 of 40 | 32.8 | 40.9 | 32.4 | 29.9 | 44.2 |
| Calculator | 37 of 80 | 4 of 80 | 0 of 80 | 0 of 80 | 110.3 | 115.8 | 111.0 | 111.5 | 116.2 |
| Image viewer (eog) | 22 of 40 | 0 of 40 | 0 of 40 | 0 of 40 | 32.7 | 105.4 | 102.5 | 32.7 | 99.3 |
| Qt 5 Assistant | 8 of 40 | 0 of 40 | 0 of 40 | 0 of 40 | 37.6 | 64.0 | 48.4 | 37.3 | 61.8 |
| Qt 6 Assistant | 18 of 40 | 0 of 40 | 0 of 40 | 1 of 40 | 34.5 | 66.0 | 48.2 | 35.9 | 61.4 |
| VS Code | 40 of 40 | 0 of 40 | 0 of 40 | 0 of 40 | 32.9 | 134.4 | 111.2 | 32.8 | 109.9 |
| Chrome, first start | 40 of 40 | 2 of 40 | 0 of 40 | 0 of 40 | 48.5 | 251.9 | 230.8 | 48.7 | 231.9 |
| Chrome, already running | 25 of 40 | 0 of 40 | 0 of 40 | 0 of 40 | 48.1 | 81.5 | 54.4 | 47.1 | 59.0 |
| ffplay, black video | - | - | - | - | 31.5 | 302.9 | 99.2 | 32.0 | 107.3 |
| kitty, clear | - | - | - | - | 39.5 | 297.6 | 162.3 | 33.5 | 133.9 |
| xterm, black | - | - | - | - | 55.5 | 302.2 | 126.2 | 56.6 | 127.8 |

- "-": cannot be judged by the picture test, because the program draws black or clear. There the proof is the marker itself: 120 of 120 runs ended because
  the program had painted over it. The grid helper can only wait for its limit there.
- All 520 marker runs of the built version ended with "drawn". Every first frame was at its final place and size.
- Marker on screen, test build with noise: 0 of 160 on XWayland 24.1.10 and 0 of 160 on 23.2.6 (`data/prod-leak-test-rounds631-634.csv`,
  `data/leaks-per-run.csv`). In every run the search also found three patches planted on purpose.
- The built version added 10 ms more than the prototype with a text editor open (+14.3 against -0.4 ms). Not looked into; two different nights.
- The product branch was put on top of a newer main (b6dd398) after this. The extension and helper files did not change. A smoke test on top of it showed fault F again (1 of 4 Qt 6 runs), which led to cycle 7.

## 4b. The fixed build (cycle 7)

MEASURED: `data/c7-fixed-build-rounds711-724.csv`, `data/c7-fixed-build-old-test-*.txt`, `data/c7-fixed-build-times-rounds711-724.txt`,
`data/c7-verdict-quiet.txt`. 30 rounds, 11:59 to 16:32 on 25 Dec, isolation OK 30 times, highest load 3.7. Same rule as above.

| Rule | Main | Fixed build | |
| :-- | :-- | :-- | :-- |
| Bad runs per setup (empty test), limit 2 of 40 | up to 40 of 40, 205 of 400 in all | 0 in every setup; Qt 0 of 160 each | pass |
| Old-size frames, wrong place or size of the first frame | 0 | 0 of 1280 | pass |
| Wrong final sizes | 100 of 520 | 100 of 520, the same setups | pass |
| Time limit reached | 8 of 520 | 0 of 520 | pass |
| Added delay, text editor with one open | - | +10.9 ms | pass |
| Added delay, Chrome already running | - | +15.9 ms (11.9 ms before cycle 7) | pass |

- All 1160 marker runs ended with "drawn". Marker on screen: 0 of 400 (visible test build, 240 on XWayland 24.1.10, 160 on 23.2.6). The search found
  the planted marker in 398 of 400 runs; 2 Qt runs had no noise logged.
- So the fixed build passes round 2's rule. **But that rule uses the empty test, which cannot see fault G.** The per-pixel test can; its table per app is
  in `docs/FLASH_DETECTION.md`, section "What the checks say".

### Busy laptop (rounds 753 and 754)

MEASURED: `data/c7-busy-rounds753-754.csv`, `data/c7-verdict-busy.txt`, `data/c7-busy-times-rounds753-754.txt`, `data/c7-busy-marker-place-load.txt`,
`data/c7-per-pixel-test-busy.txt`. 20 runs per setup and version, 8 setups, 20:26 to 21:35 on 25 Dec. Load inside the same private Shell: Chrome with
3 animated tabs, `zenity --text-info --editable` on 2000 lines, the file manager, a 30 fps ffplay test video, 4 busy loops, 1 GiB held.
Load average (1 min) at the runs: median 6.61, 3.14 to 10.75, 8 threads. `spawn.window_timeout_ms = 10000` on both sides (a first try at 2000 ms
lost VS Code's window: `no_window`, not counted).

| Setup | Main busy | Built busy | Built added (median) |
| :-- | --: | --: | --: |
| Chrome first start | 20 of 20 | 0 of 20 | +436.6 ms |
| Chrome running | 20 of 20 | 0 of 20 | +94.1 ms |
| VS Code | 20 of 20 | 0 of 20 | +191.6 ms |
| Text editor, one open | 0 of 20 | 0 of 20 | -2.8 ms |
| Image viewer | 20 of 20 | 0 of 20 | +68.1 ms |
| kitty clear | 18 of 20 | 0 of 20 | +239.5 ms |
| Qt 5 | 20 of 20 | 13 of 20 | +41.2 ms |
| Qt 6 | 20 of 20 | 15 of 20 | +44.3 ms |

The built Qt flashes are of the fault G kind by size and place (1 to 3 frames, up to 3.5% of the window); GUESS for the busy runs, as they were not
looked at by eye. Fault G is worse under load: 28 of 40 against 84 of 320 quiet.

Correction (2026-12-26, 6.57, `docs/evidence/flash-detector-01/`): looked at by eye in that run, 4 of the 15 busy built Qt 6
runs are not flashes (grey inactive labels and a status text the app clears), so it is 11 of 20; busy main kitty is
19 of 20, not 18 (one title bar not drawn). Quiet: main ffplay 15 of 40, not 0; built Qt 6 30 of 160, not 34; built
VS Code 9 and Chrome running 1 are missing window buttons and icons (small real flashes), not focus changes.

## 5. The gap that is left: fault G

Fault F (a picture from before the drawing was shown, Qt 6 black for one frame in 2 of 44 runs of the first build) is fixed: 0 black or empty frames in
400 Qt runs of the fixed build. My first explanation of it (10:36 on 25 Dec, "a drawing at the old size counts as drawn") was wrong for that black frame;
the two causes are in the record (11:11 and 11:31).

That first explanation turned out to be right for a different, smaller fault, found on 25 Dec by the per-pixel test and called **fault G**:

- MEASURED (`data/c7-per-pixel-test-fixed-build.csv`, pictures checked by eye in 7 runs): with the fixed build Qt 5 showed one or two frames laid out for
  another window size in 50 of 160 runs, Qt 6 one frame in 34 of 160. Panels were 2 to 30 px away from their final place and text was wrapped
  differently, up to 8.4% of the window. Then the right picture came. The first build (cd41899) had it too: Qt 5 20 of 40, Qt 6 10 of 40
  (`data/c7-per-pixel-test-build-before-fix-rounds611-634.txt`).
- READ (`x11_marker/patches.rs`): a patch that already holds a drawing is left alone and counts as drawn. So a program that has drawn at another size
  just before the resize is taken for finished.
- Main has the same and worse: Qt 5 25 of 40 and Qt 6 37 of 40 runs differ from the settled window (most of them black or empty).
- Proposed, not built: put ink also into patches that hold a drawing, so that only a new drawing counts. The old pixels are known, so it can be
  taken out as before. It needs a new measurement of all setups with the per-pixel test, because a window that does not draw again would wait longer.

## 6. The whole-window marker

The owner's first design, filling the whole hidden window. MEASURED in the cycle 6 matrix (520 runs): 0 leaks at any pixel, 0 bad runs of 400. But it is slower
than the patches in 11 of 12 setups, and added 20.1 ms with Chrome running, just over the limit of 20. It found nothing that the patches missed. So the
product uses patches.

## 7. Corrections

- Round 2 (6.52, `x11-blank-frame-04`) dropped the marker as a dead end. It was not: the leak had two causes outside the idea itself, and both can be fixed.
- This run first said that 48 runs of the whole window had been made on the first try; it was 24.
- 2026-12-25: the first session wrote at 10:29 that the built version "passes the rule" and that the gap was "a drawing at the old size". The build
  had fault F (2 of 44 Qt 6 runs black for one frame); fixed in cycle 7. "Passes the rule" is true for the fixed build, but only for the empty test.
- 2026-12-25: the second session first wrote 1040 marker runs and 0 of 320 test-build runs for the fixed build. The right counts are 1160 and 0 of 400.
- 2026-12-25: "0 bad" by the empty test does not mean "no flash". It cannot see an old layout, a white page or a patch under 10% (0 of 435 planted flashes found).
- Cycle 4's ink arm counted some untouched pixels as painted over (the ink fault above). Its numbers are kept and marked in the record.

## 8. Not run

- A live GNOME session, the real screen (no capture hardware), a real Xorg session, any other GNOME version, any other computer. Several monitors, scaling.
- The built version was checked by eye only where the per-pixel test flagged it (7 Qt runs, and one run each of VS Code, Chrome, kitty, the editors and the calculator). The full check by eye was made on the prototype with the same rules (24 of 24 planted leaks found, 0 in 959 other pictures).
- Runs above load 4 that were not repeated: N311/N312 1, U313/U314 6, E331/E332 6 (that test was not valid anyway), and 2 of the viewer test.
  No run of the cycle 6 matrix or of the built version was above 4.
- What happens when the `spawn-at` process is killed while the marker is in the window. From the code: the window is shown at 2000 ms and may keep ink until the program paints there.

## 9. Not sure

- Whether other programs draw at another size as Qt does. Of the 12 setups only Qt did, in these runs.
- How the added time feels in daily use: 60 to 180 ms for programs that main shows empty.
- Whether 23.2.6 is the only XWayland version with fault A. Only 23.2.6 and 24.1.10 were tried.
