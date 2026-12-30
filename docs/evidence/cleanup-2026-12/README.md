# cleanup-2026-12

A cleanup of the repository on 2026-12-30: unused code removed, large files split, comments added
and the documentation brought in line. It was meant to change nothing a user can see. The run
measured whether that held: the tests before and after, the test names, the `--help` text and the
fixture files.

Branch `cleanup/2026-12`, from `origin/main` `adc23bc` (v0.2.5). The last code commit measured is
`0bc9894`; the commits after it only add these records.

## Files

| File | What it is |
| :-- | :-- |
| `findings.md` | The story of the run, the numbers and what is left to decide |
| `data/test-counts-baseline.txt` | Tests per program before any change |
| `data/test-counts-final.txt` | The same after the last code commit |
| `data/pure-move-proof.txt` | The whole difference in test names, `--help` text and fixture hashes |
| `data/open-pr-conflicts.txt` | For each open pull request, the files that would newly conflict |
| `data/merged-branches.txt` | Remote branches already merged into `main`. None was deleted |
| `data/scratch-folder.txt` | What takes space in `scratch/` of the main checkout. Nothing was deleted |

The session record with the machine, the commit list and how to undo each one is
`docs/experiments/2026-12-30-cleanup.md`.
