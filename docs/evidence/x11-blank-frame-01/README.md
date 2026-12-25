# X11-BLANK-FRAME-01

Question: after the texture gate, can spawn-at avoid showing blank frames on X11 and XWayland without
adding visible delay?

Answer: not with what was tried. See `findings.md`.

- Dates: 2026-12-20 16:39 to 18:03 IST (runs); written up 2026-12-21 from 00:13 IST.
- Models: Claude Opus 5.5 (runs), Claude Sonnet 5.5 (write-up).
- Code: `main` at `9aa9458`. No product code changed.
- Environment: private headless GNOME Shell 46.0 and Xwayland. The live session was not used.

## Files

| File | What it is |
| :-- | :-- |
| `findings.md` | the story, the numbers and what is not known |
| `data/runs-compare.csv` | one row per run, 240 for main and 240 for the candidate |
| `data/compare.txt` | per cell summary of those rows |
| `data/blankframes.txt` | what the blank frames of main look like, and the repaints around them |
| `data/simple-rules-simulated.txt` | repaint-count, quiet-time and fixed-time rules replayed on main |
| `data/get-image-smoke.txt` | the smoke checks that used `get_image` |
| `data/candidate-raw_gate.js.txt` | the throwaway pixel check (kept as text, not part of the product) |
| `data/candidate-extension.diff` | the two-line change that called it |
| `data/live-journal.txt` | the live Shell's journal lines that stopped the run |
| `data/load.txt` | the computer's load during each cell |

The rig is the one from `x11-flash-05`, run with `tools/warm-cell.sh` for the warm cells. The analysis
scripts and the screenshots stayed in `scratch/`, which is not committed.
