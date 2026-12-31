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

A full pass over all 155 clips was started, stopped by the 13:45 restart, and then dropped: the
rule is tried only on frames judged exactly `content` (READ, `analyse.rs` in `94ff710`), and all 7
such clips are in the table above, so no other clip can change. This is reasoning from the code,
not a measurement of the other 148.

## Part 4: the live desktop, installed v0.2.5 (session A1, MEASURED)

What was filmed: Harsh's live desktop (GNOME 50.1, Wayland), the installed `spawn-at 0.2.5`
(tagged build) and extension 0.2.5, 31 Dec 14:01 to 15:11. Every app opened at 800x500 at the
centre (Calculator 500x620; Nautilus' smallest size is 890x550, which spawn-at used), 10 times,
apps taking turns. Scratch config: `window_timeout_ms = 10000`. Camera: Samsung Slow motion,
1280x720, about 1.34 to 1.41 clean camera pictures per screen frame. Judged with `94ff710`,
`--luma --shift-px 1`. Load: `data/A1/A1-load-start.txt` and `-end.txt`. Data: `data/A1/`
(`counts.tsv`, `verdicts-summary.jsonl`, `spawn-at-lines.tsv`, the plan and the rig log).

| Cell | Runs | Flash | Opening only | Clean | Notes |
| :-- | --: | --: | --: | --: | :-- |
| Planted 1-frame flash at the corner (control) | 10 | 10 | 0 | 0 | all found |
| Planted 1-frame black blank at the window's place (control) | 10 | 10 | 0 | 0 | all found |
| Planted window, no flash (control) | 10 | 0 | 0 | 10 | no false alarm |
| Qt 5, Wayland | 10 | 0 | 0 | 10 | |
| Qt 6, Wayland | 10 | 0 | 0 | 10 | |
| GTK 3, Wayland | 10 | 0 | 0 | 10 | |
| GTK 4, Wayland | 10 | 0 | 0 | 10 | |
| Tauri 2, Wayland | 10 | 10 (content) | 0 | 0 | late page draw, see below |
| GNOME Calculator, Wayland | 10 | 0 | 0 | 10 | |
| Nautilus, Wayland | 10 | 0 | 7 | 3 | |
| Ptyxis terminal, Wayland | 10 | 0 | 5 | 5 | |

"Opening only" means the camera saw the window appear at its own place (GNOME's open animation,
or a fade or partial draw at the final place, Harsh's rule) and nothing else.

Every clean clip is incomplete: some screen frames were seen only in torn pictures, so a one-frame
flash could hide there. The planted 1-frame flashes were still found 20 of 20.

Tauri: in all 10 runs the window appears at the right place and size with its blue page background,
and the page's yellow box is drawn 8 to 18 screen frames later (about 130 to 300 ms). The camera
counts the frames without the box as `content` flashes at the window's own place. Nothing appears
in a wrong place. It is the web view drawing its page late, not spawn-at showing the window too
early in a wrong spot. Whether that counts as a flash for Harsh is an open question (NEEDS_HARSH).
Stills: `~/spawn-at-archive/stills/flash-matrix-detector-01/A1/tauri-w-*`.

The 50 XWayland clips of A1 do not count: my rig gave the X11 test windows no X authority after
the restart, so no window appeared (record, bug 6). They are filmed again as session A1x.
