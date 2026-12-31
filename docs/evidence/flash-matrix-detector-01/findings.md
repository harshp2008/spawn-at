# FLASH-MATRIX-DETECTOR-01: findings

Run record (machine, times, running list, choices): `docs/experiments/2026-12-31-flash-matrix-detector-01.md`.
Labels: MEASURED (ran it; file named), READ (from code or docs; file named), GUESS (reasoning, not tested).

## Part 1: the saved clips under Harsh's rule (MEASURED)

Harsh, 31 Dec 12:15: "you can count that as an opening" for a full-size window fading in at its
own final place for a frame. FLASH-TRUTH-MISSED-PLANTS-01 had left this open: 16 such frames were
called `opening`, 5 VS Code frames that looked the same were called flashes.

The rule in the analysis (commit `94ff710`, `crates/spawn-at-verify/src/truth/analyse.rs`,
`own_place_share`; READ):

- It is tried only for a frame whose foreign pixels are all inside the window's final box
  (kinds exactly `content`) and that neither scaling model explains. A window shown anywhere else
  stays `misplaced`, as before.
- The frame is an opening (`opening_model: "own-place"`) when every foreign pixel of the box lies
  between "before" and "final": in brightness (with `--luma`) or in each colour, within the
  threshold (40) of the range the two span. A window fading in fits that. So does a window whose
  parts are drawn while the rest still shows the desktop through it (VS Code's empty first frame).
- A black or white blank does not fit, unless the final window is itself that dark or light there.
  A window drawn at the wrong size at its own corner does not fit.
- `--no-own-place` gives the old rule back.

Tests (MEASURED, `cargo test --release -p spawn-at-verify --features tui,fixture --test
truth_analyse_test`: 20 passed, 0 failed): a full-size fade over 1, 2 and 3 frames is clean; a
window with its top bar not drawn, its body half see-through and one block drawn is clean with the
rule and a `content` flash without it; black and white blanks of 1 and 2 frames stay `content`
flashes at the planted frames; the wrong-size window stays a flash.

Which saved clips could change: only those with a frame whose kinds were exactly `content`, since
the rule is tried nowhere else and every other decision is the same. In the final verdicts of
FLASH-TRUTH-MISSED-PLANTS-01 (`9dbfb3d`) that is 7 of 155 clips: 4 VS Code clips of round 2, and
in round 3 `chrome-cold-001`, `vscode-005` and the planted `plant1-topleft-b-001` (misplaced and
content). Those 7 were judged again with `94ff710`, `--luma --shift-px 1`, from hardlinked copies
of the clips (the originals and their old analysis were not touched). Data: `data/rejudge/`.

| Clip | Frame | Before (`9dbfb3d`) | Now (`94ff710`) |
| :-- | --: | :-- | :-- |
| round 2 `vscode-001` | 6589 | flash (content) | opening, own-place |
| round 2 `vscode-002` | 15141 | flash (content) | opening, own-place |
| round 2 `vscode-004` | 32117 | flash (content) | opening, own-place |
| round 2 `vscode-005` | 40391 | flash (content) | opening, own-place |
| round 3 `chrome-cold-001` | 4277 | flash (content) | opening, own-place (4278: opening, bottom-centre, as before) |
| round 3 `vscode-005` | 79685 | flash (content) | opening, own-place |
| round 3 `plant1-topleft-b-001` | 9040, 9041 | flash (misplaced, content) | the same: flash (misplaced, content) |

In all 6 frames the rule left 0.00 of the box unexplained (`data/rejudge/flagged-frames-94ff710.tsv`).

New counts for the filmed real apps (native Wayland, DEV BUILD 0.2.4 `777867c-dirty`, GNOME 50.1):

| App | Clips | Before | Now |
| :-- | --: | :-- | :-- |
| Chrome (new and same profile) | 20 | 19 clean, 1 flash | 20 clean |
| VS Code | 10 | 2 clean, 5 flash, 2 no window, 1 cannot judge | 7 clean, 0 flash, 2 no window, 1 cannot judge |
| GNOME Calculator | 10 | 10 clean | 10 clean |
| Test window (long session) | 30 | 30 clean | 30 clean (no `content` frame, so not re-run) |

What it means: on the camera, no filmed real-app launch flashed in a wrong place or with a blank,
and the frames that looked like flashes were the window appearing at its own place. Clean clips are
still not complete (frames seen only half), as FLASH-TRUTH-MISSED-PLANTS-01 says.

A full pass over all 155 clips, to confirm by measurement that the other 148 do not change, is
planned for idle time; see the running list.
