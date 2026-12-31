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

## Part 5: XWayland and the slow starters, installed v0.2.5 (sessions A1x and A2, MEASURED)

Same desktop, build, camera and judging as Part 4. A1x 16:07 to 16:23, A2 16:23 to 16:42, over
USB adb. Firefox opened at 1000x630. Data: `data/A1x/`, `data/A2/`.

| Cell | Runs | Flash | Opening only | Clean | Cannot judge | Notes |
| :-- | --: | --: | --: | --: | --: | :-- |
| Planted corner flash (control, A1x and A2) | 20 | 20 | 0 | 0 | 0 | all found |
| Qt 5, XWayland | 10 | 0 | 0 | 10 | 0 | |
| Qt 6, XWayland | 10 | 1 (content) | 0 | 9 | 0 | one half-drawn frame, Part 8 |
| GTK 3, XWayland | 10 | 0 | 0 | 10 | 0 | |
| GTK 4, XWayland | 10 | 0 | 0 | 10 | 0 | |
| Tauri 2, XWayland | 10 | 10 (content) | 0 | 0 | 0 | late page, as on Wayland |
| Electron, Wayland | 10 | 0 | 2 | 8 | 0 | |
| Electron, XWayland | 10 | 10 (content) | 0 | 0 | 0 | empty dark body 6 to 12 frames |
| Chrome, Wayland | 10 | 0 | 4 | 6 | 0 | |
| Firefox, Wayland | 10 | 10 (misplaced + content) | 0 | 0 | 0 | wider than asked 3 to 7 frames |
| VS Code, Wayland | 10 | 2 | 3 | 2 | 3 | and placed wrong in 10 of 10, Part 7 |

## Part 6: the built-in flash watch against the camera, per app (MEASURED)

The watch ran in a private, headless GNOME Shell 50.1 with the scratch build `963d4f0-dirty`
(0.2.5 plus the flash watch), 17 cells x 10 launches, 17:36 to 17:51, 170 of 170 records paired
to a launch (`data/W1-rule2.tsv`). These are not the camera's launches: the comparison is per
app, not per launch. Session B (the same launches seen by both) is not filmed yet.

- Same answer as the camera: 12 of 17 cells with the shipped rule. Extra alarms: Nautilus 10 of
  10 (changes of 0.75 to 6% of the window), the terminal 10 of 10 (0.5%, a corner), Electron
  Wayland 2 of 10. Missed: Tauri XWayland 10 of 10, Qt 6 XWayland 1 of 10.
- With the fix on draft PR #131 (count a change only if it covers a quarter of the window, or
  the size changed), applied to the same saved records: 14 of 17. Nautilus and the terminal go to
  0. Electron Wayland stays 2 (those changes cover 96% of the window). The two misses stay.
- Verdict so far: the watch is right for most apps once small redraws are ignored. It cannot see
  a misplaced window (by design) and it missed Tauri on XWayland in every launch. GUESS: Tauri's
  XWayland window is captured after its page is drawn, or the capture misses the early frames.

## Part 7: VS Code's wrong spot, cause and fix (MEASURED)

- Cause: VS Code takes the asked 800x500, but GNOME 50.1 reports a larger minimum size (800x832
  in the private Shell, 801x1139 on the desktop), and the extension centred the window for that
  minimum (`data/place/vscode-trace-old-ext.txt`). Without spawn-at VS Code opens normally at
  1200x800, centred by GNOME.
- Not new in 0.2.5: the placement code is the same as in 0.2.4 (READ: `git log 777867c..v0.2.5`),
  and 0.2.4 centred the same command in an earlier camera run. GUESS: whether the stale minimum
  is read depends on timing.
- Fix (PR #130, release 0.2.6): place for the frame once it has the asked size. Private Shell,
  same binary, only the extension changed (`data/place/`):

| Extension | VS Code on target | 16 other cells on target |
| :-- | --: | --: |
| 0.2.5 scratch build | 0 of 10 (166 px too high) | 48 of 48 |
| with the fix | 10 of 10 | 48 of 48 |
| exact 0.2.6 code (with the wait in Part 9) | 10 of 10 | 48 of 48 |

- Also fixed: GNOME 50's "Too many arguments to method Meta.Window.unmaximize" warning
  (maximize, restore and transform from maximized: 0 warning lines after).
- Not run: the live desktop with 0.2.6 (needs the release installed), VS Code on XWayland (the
  project rules allow XWayland only for our own test windows), GNOME 45 to 49.

## Part 8: the half-drawn Qt 6 frame Harsh pointed at (MEASURED and GUESS)

`qt6-x-001` (A1x), screen frame 2838. It was on screen: 6 camera pictures in a row saw it (about
25 ms); a torn camera picture lasts one. The window is at its final place and size with the title
bar drawn, but the top band and the test box of the body are missing, and the title bar is about
28 px wider than the body. The next frame is almost final. It is not GNOME's open animation (not
scaled). The video was deleted after judging, so only the marked still is left. GUESS: on
XWayland GNOME draws the title bar at the new width before the app's own picture catches up.
This kind gets its own label, `half_drawn`, in the AI review (Part 11).

## Part 9: wait for the first full picture, or a fixed delay? (MEASURED)

Harsh asked (20:03) to measure before adding a fixed 2 to 3 frame delay. Private Shell, the flash
watch judging, 7 cells x 10 launches per mode, 20:24 to 20:58 (`data/RW1/counts.tsv`):

| Cell | no wait | wait for full-size buffer | fixed 33 ms | fixed 50 ms |
| :-- | --: | --: | --: | --: |
| VS Code, Wayland | 10 (9 in the quiet rerun) | 0 | 0 | 0 |
| Electron, XWayland | 10 | 10 | 10 | 10 |
| Tauri, Wayland | 10 | 10 | 10 | 10 |
| Electron, Wayland | 1 | 0 | 0 | 0 |
| Qt 6 Wayland, Qt 6 XWayland, Tauri XWayland | 0 | 0 | 0 | 0 |
| Added time | 0 | VS Code 8.9 to 17.4 ms, every other cell 0 | 33 ms each | 50 ms each |

What it means: waiting for the app's first full-size picture removes VS Code's flagged frame at a
third to a fifth of the cost of a fixed delay, and costs nothing for apps that are already drawn.
A fixed delay of up to 50 ms does not help the apps whose page comes 100 to 300 ms later (Electron
on XWayland, Tauri). The wait works only on native Wayland: on XWayland the buffer size follows the
X window, not the painting, so the Qt 6 half-drawn frame is not covered.

Shipped in 0.2.6 (Harsh 20:46: "ship it if the numbers clearly support it"). The exact 0.2.6 code
in the private Shell: VS Code 0 of 10 flagged, waits 8.8 to 18.8 ms, only VS Code waited
(`data/RW2/`). The camera has not seen it yet.

## Part 10: viewer controls for session B (MEASURED)

Nine control clips through the full-screen viewer (private Shell shown on the live screen),
17:58 to 18:01: black own-place blank 3 of 3 found, clean plant 3 of 3 clean, one-frame corner
plant 2 of 3 found (1 missed). The viewer gives about 5.5 to 5.8 camera pictures per screen frame.
GUESS: the viewer shows the private Shell at a lower frame rate, so a one-frame flash can fall
between viewer frames.
