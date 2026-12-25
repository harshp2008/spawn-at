# X11 blank frame 06: the marker works after six cycles

Run 2026-12-23 23:17 to 2026-12-25 (end time in the record). **Machine: OLD-LAPTOP** (ASUS VivoBook X521FL, i7-10510U, 7.1 GiB, Ubuntu
26.04.1, GNOME Shell 50.1, XWayland 24.1.10; for leak tests also XWayland 23.2.6, the version of the 21 Dec runs). Private headless Shell only.
Experiment branch `exp/x11-marker-03`, product branch `feat/x11-marker-gate`. Step by step story:
`docs/experiments/2026-12-23-x11-marker-03.md`.

Labels: MEASURED (we ran it; a file is named), READ (from code), GUESS (not tested).

## In short

- **The marker works.** `spawn-at` paints something of its own into a hidden X11 window. When the program has painted over it, the program has drawn,
  also when it drew plain black or clear.
- On 21 Dec the marker got on screen in 7 of 120 runs. We found out why, fixed it, and saw it in 0 of 320 runs of the same kind, on both
  versions of XWayland.
- It is now built into the product, off by default (`wait.x11_marker`). The built version passes round 2's rule: runs with an empty
  frame went from 206 of 400 to 1 of 400.
- The price: windows appear later, because `spawn-at` waits for the program. 12 ms for Chrome when it is running already, 183 ms for its first start.
- One gap is left, seen with Qt only: a drawing made at the old size just before the resize counts as drawn (section 5).

## 1. Words used here

- **Marker**: 45 patches of 4x4 pixels painted into the hidden window. As **noise** (strong random colours) in tests, so that it can be found in
  captured frames. As **ink** (at most 1 of 255 away from the empty window per colour) in the product, so that nobody could see a trace of it.
- **Leak**: a frame on screen that holds the marker.
- **Seen bad**: a shown frame with at least 10% of the window see-through, black or desktop background. It cannot judge programs that
  really draw black or clear.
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
| F | A drawing made at the old size counts as drawn (Qt) | **Not fixed**, section 5 | product |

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
- The product branch was put on top of a newer main (b6dd398) after this. The extension and helper files did not change. @@SMOKE@@

## 5. The gap that is left: fault F

In 1 of 40 Qt 6 runs the window showed its title bar with a black inside for one frame, 15 ms, and in 2 of 38 Qt 5 runs its old, wider layout for one frame
(`visual/prod-qt-first-frames.png`, `data/prod-first-frame-against-last.txt`). Main does this too, and more: 14 of 40 and 15 of 31.

- MEASURED: in these runs the helper had its answer 0.5 to 11 ms after the resize.
- READ (`x11_marker/patches.rs`): a patch that already holds a drawing is left alone and counts as drawn. So a program that has drawn at its old size just
  before the resize is taken for finished.
- GUESS: in the Qt 6 run the window was emptied again by the resize after the helper had looked. No log shows this.
- Proposed, not built: put ink also into patches that hold a drawing, so that only a new drawing counts. The old pixels are known, so it can be
  taken out as before. It needs a new measurement of all setups, because a window that does not draw again would wait longer.

## 6. The whole-window marker

The owner's first design, filling the whole hidden window. MEASURED in the cycle 6 matrix (520 runs): 0 leaks at any pixel, 0 bad runs of 400. But it is slower
than the patches in 11 of 12 setups, and added 20.1 ms with Chrome running, just over the limit of 20. It found nothing that the patches missed. So the
product uses patches.

## 7. Corrections

- Round 2 (6.52, `x11-blank-frame-04`) dropped the marker as a dead end. It was not: the leak had two causes outside the idea itself, and both can be fixed.
- This run first said that 48 runs of the whole window had been made on the first try; it was 24.
- Cycle 4's ink arm counted some untouched pixels as painted over (the ink fault above). Its numbers are kept and marked in the record.

## 8. Not run

- A live GNOME session, a real Xorg session, any other GNOME version, any other computer. Several monitors, scaling, a loaded computer.
- The built version was not checked by eye. The check by eye was made on the prototype with the same rules (24 of 24 planted leaks found, 0 in 959 other pictures).
- Runs above load 4 that were not repeated: N311/N312 1, U313/U314 6, E331/E332 6 (that test was not valid anyway), and 2 of the viewer test.
  No run of the cycle 6 matrix or of the built version was above 4.
@@REDO@@
- What happens when the `spawn-at` process is killed while the marker is in the window. From the code: the window is shown at 2000 ms and may keep ink until the program paints there.

## 9. Not sure

- Whether other programs draw at the old size as Qt does.
- How the added time feels in daily use: 60 to 180 ms for programs that main shows empty.
- Whether 23.2.6 is the only XWayland version with fault A. Only 23.2.6 and 24.1.10 were tried.
