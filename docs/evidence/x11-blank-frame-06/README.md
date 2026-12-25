# x11-blank-frame-06: data of the noise marker run (CC-X11-MARKER-03)

Status: running. The story so far is in `docs/experiments/2026-12-23-x11-marker-03.md`. `findings.md`
is written when the run ends.

Machine: OLD-LAPTOP, GNOME Shell 50.1, private headless Shell only. Full specs are in the record.

## Files in `data/`

| File | What it holds | Runs |
| :-- | :-- | :-- |
| `c1-traced-U302-U305.csv` | Round 2's helper with a trace, XWayland 24.1.10 | 160 |
| `c1-untraced-and-one-core.csv` | Round 2's helper unchanged (N311, N312), and traced on one core (U313, U314) | 160 |
| `c2-fix-and-first-injection.csv` | The Cycle 2 fix (`mark2`), and the first injection test. That test was not valid | 280 |
| `c2-checked-injection-E341.csv` | The rewritten injection, first-commit rule | 20 |
| `c2-round2-rule-slow-shell.csv` | Round 2's rule against the fix, race injected, private Shell slowed on purpose | 80 |
| `c1-xwayland-23.2.6-smoke-N360.csv` | Round 2's helper unchanged on XWayland 23.2.6 | 4 |
| `c1-xwayland-23.2.6-N-against-fix.csv` | XWayland 23.2.6: round 2's helper against the fix, 40 runs per setup each. 52 of the 320 runs were above load 4 | 320 |
| `c1-xwayland-23.2.6-injected-J-F.csv` | XWayland 23.2.6, race injected: round 2's rule against the fix | 80 |
| `c1-spare-buffer-23.2.6-round381.csv`, `c1-spare-buffer-24.1.10-round382.csv` | Nothing injected, commits go on after the reveal. One-pixel kick (`kickon-1px`, V) against repair kick (`kickon-repair`, L) | 40 + 40 |
| `c1-editor-23.2.6-rounds383-385.csv` | The leaking setup only (text editor, XWayland 23.2.6), V against L | 120 |
| `c1-leak-V385-run8-timeline.txt` | One leaked run: every XWayland commit with the area it declared as changed, the helper's steps and Mutter's paints, in ms | 1 |
| `c3-repair-kick-rounds401-404.csv` | The Cycle 3 fix on the four leaky setups, 40 runs each: `mark3wl` on XWayland 23.2.6, `mark2` on 24.1.10 (same helper) | 320 |
| `c3-stall-600ms-round405.csv` | The helper's first check made 600 ms late on purpose: round 2 (`stall-round2`) against Cycle 3 (`stall-mark3`) | 40 |
| `c3-redo-chrome-warm-round406.csv` | Redo of the Chrome round that had one run above load 4 (`mark3wl`, XWayland 23.2.6) | 10 |
| `c3-blind-check-key.csv` | Check by eye: which run and frame each picture tile is, and which 30 tiles were known leaks | 320 |
| `c4-smoke-round440.csv` | Cycle 4 fix, first try on all twelve setups, 2 runs each, load not controlled | 24 |
| `c4-whole-window-kick-rounds441-444.csv` | The Cycle 4 fix on the four leaky setups, 40 runs each: `mark4wl` on XWayland 23.2.6, `mark4` on 24.1.10 (same helper) | 320 |
| `c4-blind-check-key.csv` | Check by eye of Cycle 4: which run and frame each tile is, and which 25 tiles were known leaks | 320 |
| `c4-full-matrix-rounds411-424.csv` | Full matrix: 12 setups, main, grid helper, marker at 250 ms (`mark4`), marker as ink at 1000 ms (`mark4ink1000`). 15 runs were above load 4 | 2080 |
| `c4-full-matrix-picture-test.csv` | The same runs with the pass rule's picture test (`seen_bad`) | 2080 |
| `c5-left-over-patches-round460.txt` | Five patches left over on purpose: did the app paint them again? `k` asked with an Expose event, `y` not asked, `z` asked with `XClearArea` | 132 |
| `c6-smoke-round470.csv` | Cycle 6 (reveal on the app's own picture, limit 1900 + 100 ms), first try on all setups (`mark6`) | 48 |
| `c6-chrome-warm-rounds471-472.csv` | Chrome already running: main against cycle 6, 40 runs each | 80 |
| `c6-leak-test-rounds481-483-partial.csv` | Cycle 6 leak test on XWayland 23.2.6, stopped after 130 of 160 runs (`mark6wl`) | 130 |
| `c6-leak-test-rounds481-485.csv` | The rest of that leak test: XWayland 23.2.6 (`mark6wl`, 30 runs) and 24.1.10 (`mark6`, 160 runs) | 190 |
| `c6-whole-window-round450.csv` | The whole-window marker (`whole`), first try on all twelve setups, 2 runs each | 24 |
| `c6-ink-smoke-round490.csv` | The marker as ink after its mask fix (`mark6ink`), all twelve setups, 2 runs each | 24 |
| `c6-viewer-cost-rounds521-528.csv` | Does the live viewer slow the marker (`mark6`)? Closed: 521, 523, 525, 527. Open at full rate: 522, 524. Open at 5 pictures a second: 526, 528. 2 runs were above load 4 | 160 |
| `c6-full-matrix-rounds501-514.csv` | Full matrix of cycle 6: 12 setups, main, grid helper, marker (`mark6`), marker as ink (`mark6ink`), whole-window marker (`whole`). Highest load 3.75 | 2600 |
| `c6-full-matrix-picture-test.csv` | The same runs with the pass rule's picture test (`seen_bad`) | 2600 |
| `c6-blind-check-key.csv` | Check by eye of cycle 6: which run and frame each tile is, and which 24 tiles were known leaks | 320 |
| `leaks-per-run.csv` | For every run above except the main, grid and ink runs (their marker is not visible, so there is nothing to look for): did a shown frame hold our marker (`leaked` 1 or 0). It looks at the 45 patches only, also for `whole` | 4170 |
| `c7-fixed-build-rounds711-724.csv` | Cycle 7, the fixed build `7eaf862` against main `b6dd398`, quiet laptop, one row per run | 1280 |
| `c7-fixed-build-old-test-rounds711-724.txt`, `c7-fixed-build-old-test-rounds731-746.txt` | The empty (10%) test per setup and version; extra Qt and test-build rounds | - |
| `c7-fixed-build-times-rounds711-724.txt` | Time until shown, added time, time-limit and final-size counts | - |
| `c7-fixed-build-marker-place-load.txt` | Marker reasons, marker on screen (visible test build), place and size of the first frame, load per setup | - |
| `c7-per-pixel-test-fixed-build.csv`, `.txt` | The per-pixel test on the quiet runs, one row per run, and its summary | 1680 |
| `c7-per-pixel-test-build-before-fix-rounds611-634.txt` | The per-pixel test on the build before the fault F fix | - |
| `c7-planted-flashes.txt` | Planted white, old-layout, 5%, 1% and 8x8 flashes: what each test found | - |
| `c7-verdict-quiet.txt`, `c7-verdict-busy.txt` | Both tests joined run by run, quiet and busy: runs with a flash per setup | - |
| `c7-busy-rounds753-754.csv` | Busy laptop, rounds 753 and 754, one row per run | 320 |
| `c7-busy-old-test.txt`, `c7-per-pixel-test-busy.csv`, `c7-per-pixel-test-busy.txt` | Both tests on the busy runs | 320 |
| `c7-busy-times-rounds753-754.txt`, `c7-busy-marker-place-load.txt` | Busy runs: times, marker reasons, load per setup and the run log lines | - |
| `tool-hashes.sha256` | sha256 of the helpers, test extensions and both XWayland binaries; `c7` lines for the cycle 7 scripts | - |

`arm_round` is the arm letter and the round. N: round 2's helper. U: the same with a trace. B: the fix.
E: first-commit rule with the race injected. F: the fix with the race injected. J: round 2's rule with
the race injected.

Pictures (`visual/`): `c3-blind-check-editor-reset-23.2.6.png` is one of the eight pages of the check by eye.
Each tile shows the 25 inner patches of one shown frame, enlarged. `c3-odd-first-frames.png` shows the four odd
first frames of Cycle 3 (magenta = see-through). `c4-blind-check-chrome-cold-23.2.6.png` is one page of the
Cycle 4 check: T041, T069 and T097 are planted leaks, the four magenta tiles are the first Chrome starts.
`c4-black-dots-qt5.png`: the finished Qt 5 window of matrix run j412 qt5 2, with our black dots in the menu bar.
