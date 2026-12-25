# x11-blank-frame-07: data of the long-hold crash run (CC-X11-LONGHOLD-CRASH-04)

Status: done, 2026-12-25 21:50 to 2026-12-26 01:30 IST. The story and the results are in `findings.md`. The
timeline, the machine and every choice are in `docs/experiments/2026-12-25-x11-longhold-crash-04.md`.

Machine: OLD-LAPTOP, GNOME Shell 50.1, mutter 50.1-0ubuntu2.6, XWayland 24.1.10. Private headless GNOME Shell
only; the live Shell (pid 4500, started 23 Dec 15:39) was checked after every cell and never changed.

## Files in `data/`

| File | What it holds | Runs |
| :-- | :-- | :-- |
| `runs.csv` | One row per run of the xlife rig: round (cell), run, extension, CLI, what the window did and when, cap, result (`ok`, `crash`, `assert`), counts of the abort, `which_monitor`, "already disposed", "no handler", "oversized" and watchdog lines in that run's Shell log, load at the start, private Shell pid, start time | 577 |
| `runs-corrections.txt` | One row whose result is wrong (L3m run 9 crashed after the run ended) | 1 |
| `rig-arms.csv` | The original rig cases (slowwin never-drawing and ffplay black with the xready helper), one row per private Shell | 10 |
| `backtrace-H1b.txt` | The C backtrace of the first crash, with the libmutter frames named | 1 |
| `logs/` | Shell log lines of six runs, trimmed to spawn-at, critical and error lines (sandbox paths shortened to `ext/`) | 6 |
| `tools/` | The test window `xlife.c`, the rig scripts `lh.sh`, `mx.sh`, `hog.sh`, `arms-lh.sh`, the cell lists `cells-*.txt`, and the test-copy fix `test-copy-fix.diff` | |

Cell names in `runs.csv`: `H` first tries, `A` test copy unfixed, `B` released at any load, `C` released at
idle, `V` and `W` tag `v0.2.4`, `D` test copy fixed, `L` busy laptop (`m` released, `f` fixed), `E` fixed at
idle, `R` redo of `A` below load 4. The extension column says `modern` for both released copies; the cell lists
say which one (`../wt-main` is `main` `b6dd398`, `../wt-v024` is tag `v0.2.4`).

## Logs

| File | Run |
| :-- | :-- |
| `A10-0-test-copy-crash.log` | Test copy, 10,000 ms wait, window destroyed at 1 s: disposed lines, assertion, abort |
| `B100-0-released-crash-load7.log` | Released `main`, load 7.1, window destroyed at 100 ms: the same chain |
| `L3m-9-released-late-crash.log` | Released `main`, load 13: the abort 4.05 s after the spawn |
| `B100b-0-released-idle-ok.log` | Released `main`, idle: the window is placed 22 ms after it appears |
| `D04-0-test-copy-fixed-stop.log` | Fixed test copy: `X11_READY reason=window-closed`, `BATCH_WINDOW_CLOSED`, no abort |
| `L2f-1-fixed-stop-load13.log` | Fixed product extension, load 13: `X11_GATE_RESOLVED reason=window-closed`, `BATCH_WINDOW_CLOSED` |

Not kept: the core dump (366 MB, private Shell memory) and the full Shell logs, in the gitignored `scratch/`.
