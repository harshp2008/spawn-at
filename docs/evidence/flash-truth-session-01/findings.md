# FLASH-TRUTH-SESSION-01: findings

Labels: MEASURED = run on this machine (file named); READ = from code or docs (source named);
GUESS = reasoning, not tested.

## Running list

| Part | State |
| :-- | :-- |
| Probe: phone over adb, camera sees the markers | done (01:26 to 01:36): sharp enough |
| Check run, verdict file in 10 minutes | done (01:36): `flash-truth-session.check.md` |
| Top-left corner kept clear (layout version 2), camera drift followed | done, committed `7780bce` |
| Planted test flash, delete checked clips from the phone | done, committed `cd5d82e` |
| Proof run: planted flash at 0,0 (9 clips, 02:02) | done; analysis fixed three times until it read the real panel |
| Runner: wake the phone, camera in front, camera idle, recording confirmed | done, committed `794e937`, `6ec2f20` |
| Long session (50 clips, 02:58 to 03:11) | filmed 50 of 50; its 20 planted clips drew nothing (bug 7), so it has no flash control |
| Brightness scale fix (static screen read as "still changing") | done, committed `22f1525` |
| Round 2: planted flashes, clean plants, blank Chrome, VS Code, Calculator (35 clips) | filmed 35 of 35; planted flash found 7 of 10 |
| Grading the flash watch | not possible: its build (draft PR #113) is not installed (NEEDS_HARSH 1) |
| Docs, PR, report | see the final report |

## What was asked, in short

Film the old laptop's screen with the Galaxy A55 while windows open, turn each clip into a verdict,
and grade the flash watch per app. Nothing leaves the laptop. Prove first, with a planted flash at
0,0, that a flash in the top-left corner is found (Harsh, 01:29 and 01:39). Later (03:34): make the
analysis trustworthy before any conclusion, film long enough, then add a real-app round (Chrome
cold and warm, VS Code, GNOME Calculator) with blank windows.

## Timeline (IST, 2026-12-31)

| Time | What |
| :-- | :-- |
| 01:26 | start; phone on Wi-Fi adb `192.168.1.3:5555`; Samsung Camera already open in Slow motion |
| 01:31 | check clip 1 (layout 1): markers 4 of 4, residual 1.19 px, bottom strip reads, top strip covered by a GNOME banner |
| 01:36 | check verdict written: sharp enough |
| 01:39 to 01:55 | Harsh's notes: keep 0,0 clear, banners off, close the overlay when not filming; layout 2 built and tested |
| 02:02 to 02:05 | proof run: 9 clips (3 planted flash at 0,0, 3 planted clean, 3 fixture); 9 of 9 pulled and deleted from the phone after a sha256 match |
| 02:05 to 02:40 | analysis fixed for the real panel (bugs 3 to 6) |
| 02:44 to 02:49 | the camera started recording 3 times by itself: its voice commands heard "Record Video" (bug 8) |
| 02:51 | camera voice commands turned off |
| 02:58 to 03:11 | long session: 50 of 50 clips filmed, recording confirmed, pulled and deleted |
| 03:12 | journal check: Mutter warnings (see "GNOME log"); live tests paused |
| 03:34 | Harsh (through Duet): the warning is harmless, resume; make the analysis trustworthy first |
| 03:41 | round 2 started |

## The camera and the picture (MEASURED)

- Samsung Camera 17.0.00.82, Slow motion, 1280x720. Check clip 1: 766 pictures in about 3.8 s,
  about 200 pictures per second. The laptop runs at 60 Hz, so a screen frame is seen in about 3.3
  pictures.
- Markers: 4 of 4 (layout 1), then 3 of 3 (layout 2) in every first picture. Fit residual 1.13 to
  1.21 px on the 9 proof clips.
- Black reference about 15, white about 250 (out of 255) on the bottom strip: strong contrast.
- The camera drifted: 17 px in 3.8 s in check clip 1; 1.8 to 4.9 px per proof clip. The analysis now
  follows the markers in every picture.
- A strong moire pattern (colour waves) covers the grey stage at this distance. Comparing brightness
  only (`--luma`) removes most of it.
- Dimming (Duet, 02:28): no clip was hurt. 10 of 10 clips up to then had their full length (567 to
  709 pictures) and steady brightness at picture 100 (plant clips 110.3 to 115.0, fixture clips
  93.6 to 95.9).

## Bugs found (all fixed unless marked open)

1. Check clip 1 judged nothing (`cannot_judge`): a picture counted only when both strips agreed,
   and a GNOME banner covered the top strip. Fixed: one strip may read the picture (`6f22453`,
   `14119a0`).
2. The camera drifted 17 px in one clip: one map per clip blurred the edges into false changes.
   Fixed: markers are found again in every picture (`7780bce`).
3. Proof run, first analysis: 9 of 9 `cannot_judge`. On this panel and camera both strips almost
   never read in one picture (each read in about 27% of pictures, top 189 of 690, bottom 193 of 690,
   MEASURED with a scratch tool), and the rule wanted a two-strip anchor. Fixed: groups need support
   instead (2+ pictures, a two-strip read or a neighbour counter).
4. The strict read never saw an even counter (93 of 185 frames read, all odd): the lowest counter
   cell is still grey a frame after it turns black. Fixed: soft decoding, one flip of the 4 least
   certain cells when exactly one passes the CRC. On clip plant-topleft-002: 185 of 185 frames read,
   1 of 1093 reads off the expected sequence (`af1426e`).
5. A planted flash was missed after torn pictures were used: a torn picture served as "before" and
   its top half already showed the flash. Fixed: torn-only frames never serve as before or final.
6. False `content` flashes along the window's top edge (counters 1417, 1419 and 1429 of a proof
   clip): the picture was shifted by a pixel or two. Fixed with `--shift-px 1`.
7. Mine, in the run plan, not the code: the long session's planted clips wrote the plant file
   through `sh -c "printf ... > /home/harsh/Documents/GITHUB PROJECTS/..."`. The path has a space,
   so the shell wrote a file `/home/harsh/Documents/GITHUB` instead and nothing was drawn (0 planted
   frames in the overlay's log). That file held only the plant line; it was deleted at 03:20.
   Round 2 used `/tmp/fts-ov5/plant`.
8. Samsung Camera's voice commands started recordings by themselves at 02:44:45, 02:46:26 and
   02:49:14 (phone log: `onResults : Record Video`, `inputType = VOICE_COMMAND`, file
   `data/phone/record-log.txt`). A volume-down press then stops instead of starting, so the runner
   and the clip disagree. Fixed in the runner: it refuses to press unless the camera's screen shows
   its "Start recording" button, and it confirms the start from the camera's log (`6ec2f20`). Voice
   commands were also turned off for filming (choice 6).
9. On a screen where nothing changed, 13 of 20 clips said "still changing" and 3 found a window in
   noise: each picture's brightness was scaled by the strip that happened to read, and the camera
   sees the top and bottom of the screen at different brightness. Fixed: both strips' reference
   cells scale every picture; 20 of 20 such clips then gave the true `no_window` (`22f1525`).
10. Test-only: the session test's stand-in adb failed with "Text file busy" in 1 of 4 runs (a
    parallel test forked while the script was open for writing). Fixed: wait until it runs; 0 of 30
    after (`794e937`).
11. Open, in my process: I did not read the GNOME journal after the first overlay starts, as the
    project rules ask; I read it first at 03:12.

## GNOME log (MEASURED, `data/journal.txt`)

- `meta_window_set_stack_position_no_sync: assertion 'window->stack_position >= 0' failed`: in the
  same second as each of the 4 overlay starts whose frame log was kept (01:31:36, 02:01:47,
  02:45:30, 02:58:29), once more at 01:31:21 (GUESS: an earlier overlay start whose log was
  overwritten), and once at 21:00:31 the day before, before this run.
- `Tried to ping window W.. (spawn-at-fixture) with a bad serial! Not allowed.`: 33 lines, one per
  fixture window (3 in the proof run, 30 in the long session), 8 to 9 s after each launch, when the
  runner closes the window (GUESS: it belongs to the close).
- gnome-shell kept its PID (5127, up 7 h 50 min at 03:12): no crash or restart.
- Harsh (03:34, through Duet): the assertion is a known harmless Mutter warning; the crash files in
  `/var/crash` are from 30 Dec, before this boot. Live tests resumed.

## Choices made (and how to undo each)

1. Samsung's own camera (Plan B) instead of the rig's app: the app's Gradle build hung for 60 min
   installing Build-Tools 36; it was stopped by its PIDs and the half-installed
   `~/Android/Sdk/build-tools/36.0.0` (12 KB, only an install marker) removed. Undo: build and
   install the app (design section 8).
2. Layout version 2: top-left marker dropped, top strip right-aligned, text moved, the whole screen
   is the stage with masks. Undo: revert `7780bce` (clips of version 1 are then readable again; the
   analysis refuses mixed versions).
3. Soft decoding, support grouping, torn fallback (bugs 3 to 5). Undo: revert `af1426e`.
4. `--luma --shift-px 1` for the real clips (the defaults stay off and 0, so the synthetic tests are
   unchanged). Undo: drop the flags.
5. Lead time 1600 ms instead of 800: 3 of 9 proof clips started after the launch. Undo: the plan.
6. Camera voice commands off while filming (02:51:48 to 03:16, and again from 03:40). Restored
   after the long session (03:16, switch read back on); round 2: see "Restored at the end". Undo:
   Camera, Settings, Shooting methods, Voice commands.
7. Notification banners: Harsh turned them off; they stay off until the results are published
   (his rule). See the report.
8. Real apps for round 2, which the project rules otherwise forbid (Harsh asked at 03:34). Each runs
   with a throwaway profile in `/tmp` (`fts-chrome-cold`, recreated each run; `fts-chrome-warm`,
   kept; `fts-code`), shows no private content, and is closed by the PID in its own lock file
   (Chrome `SingletonLock`, VS Code `code.lock`), never by name. Chrome and VS Code are forced to
   native Wayland (`--ozone-platform=wayland`), so no XWayland window is closed; XWayland is
   therefore not measured. Calculator is closed with `spawn-at close --class org.gnome.Calculator`
   (no other Calculator was open).
9. Chrome gets `--window-size=800,500`: in a dry run it mapped at 1151x1293, taller than the screen,
   which covers the markers and strips. spawn-at still places it. A flash caused by Chrome's own
   size choice is therefore not tested.
10. The long session's clips were analysed before and after the brightness fix; the numbers below
    say which.

## Phone files (MEASURED)

- Rig clips: every rig clip was deleted from the phone only after its sha256 on the phone matched
  the laptop copy (9 proof, 50 long session, round 2: see below), plus one test clip of mine
  (`20261231_024639.mp4`, started by my press, pulled and checked first).
- Left on the phone, not made by the rig's presses: `20261231_012516.mp4` (1.0 GB, the slow-motion
  clip that started by itself before this run), `20261231_024445.mp4` (753 MB),
  `20261231_024626.mp4` (70 MB) and `20261231_024914.mp4` (535 MB), the three started by voice
  commands. Harsh's photos and videos were not touched. Free space: 3.7 GB at the lowest, 4.3 GB at
  03:16.

## Results

### Proof run (02:02 to 02:05, 9 clips, before the brightness fix; MEASURED, `data/proof1/`)

| App | Verdicts |
| :-- | :-- |
| plant-topleft (planted 400x300 flash at 0,0 for 1 frame) | flash 2 of 3, each at the planted counter (1411, 3306); 1 cannot_judge (clip started after the launch) |
| plant-clean (no flash planted) | clean 2 of 3; 1 cannot_judge (started late) |
| fixture (800x500, centre) | clean 2 of 3; 1 cannot_judge (started late) |

### Long session (02:58 to 03:11, 50 clips; MEASURED, `data/long/`)

- 50 of 50 filmed, recording confirmed, pulled and deleted from the phone; runner exit 0 each.
- The 20 planted clips drew nothing (bug 7): they are static-screen clips. With the brightness fix,
  20 of 20 gave the true `no_window` (`data/long/verdicts-static-after-fix.jsonl`).
- The fixture window, before the brightness fix: centre clean 10 of 10, left clean 10 of 10,
  top-left clean 9 of 10 and 1 cannot_judge. No clip saw every screen frame cleanly (17 to 23
  frames per clip only in torn pictures or not seen).
- The same 30 clips after the brightness fix (MEASURED, finished 04:20,
  `data/long/verdicts-fixture-after-fix.jsonl`): centre clean 9 of 10 and flash 1 of 10, left clean
  10 of 10, top-left clean 10 of 10. The one flash (fixture-center-005, counter 21034, kind content)
  is the fixture's own first paint: for one frame the window shows its text with no dark blue
  background, then the background fills in (`data/long/fixture-center-005-flash-marked-final.png`).
  It is at the final place, not misplaced. The earlier analysis had called this clip clean.
  Correction (2026-12-31): with the final analysis of FLASH-TRUTH-MISSED-PLANTS-01 (`9dbfb3d`)
  this clip is clean again: its 2 frames are taken as the open animation (a full-size window
  fading in at its place). Whether that is right is an open question in that record.

### Round 2 (03:41 to 03:53, 35 clips, 5 s each; MEASURED, `data/round2/`)

35 of 35 filmed, recording confirmed, pulled and deleted from the phone; runner exit 0 each.
Analysis: `truth-rig analyse-session --luma --shift-px 1`, with the brightness fix.

| App | Clips | flash | clean | cannot_judge | Kind |
| :-- | --: | --: | --: | --: | :-- |
| plant-topleft (planted flash at 0,0, 1 frame) | 10 | 7 | 3 | 0 | each of the 7 includes the planted counter |
| plant-clean | 5 | 0 | 5 | 0 | |
| Chrome, new profile each time ("cold") | 5 | 5 | 0 | 0 | content, 1 or 2 screen frames |
| Chrome, same profile ("warm") | 5 | 4 | 1 | 0 | content, 1 or 2 screen frames |
| VS Code, throwaway profile | 5 | 4 | 0 | 1 | content, 1 screen frame |
| GNOME Calculator | 5 | 0 | 5 | 0 | |

What this shows:

- The planted 0,0 flash: found in 7 of 10 clips, at the right frame. This is not yet reliable. In
  the 3 misses the camera saw only part of the plant: 3.1%, 3.4% and 6.1% of the stage changed
  (the plant is about 5% of the screen), and the third was taken for the open animation. GUESS: the
  plant was on screen for one frame and the camera caught it mostly in torn pictures; plant clips
  give only 1.1 to 1.3 clean pictures per screen frame, against 1.9 to 2.6 for the app clips.
  Correction 2026-12-31 (FLASH-TRUTH-MISSED-PLANTS-01): the guess was wrong, and the 3.1%, 3.4%
  and 6.1% are shares of the window's box, not of the stage. The camera saw the plant fully, in 4
  to 6 pictures each. The analysis missed it because its "before" picture already showed the
  plant (the camera sees the top of the screen a frame early). Fixed on branch
  `exp/flash-truth-missed-plants`; superseded by `docs/evidence/flash-truth-missed-plants-01/`.
- No false flash: 5 of 5 clean plants and 5 of 5 Calculator clips were clean.
- No window was flagged as misplaced: spawn-at put every real-app window at its final place from
  the first frame the camera saw it (0 of 20 real-app clips with a misplaced frame).
- Chrome and VS Code showed a one- or two-frame change of their own content at the final place.
  The proof pictures (`data/round2/*-flash-marked-final.png`) show what it is. VS Code shows one
  frame where the window is drawn but empty, so the background shows through, before it paints its
  dark theme. Chrome shows a frame where the new window is part drawn, a pale outline at its final
  size around a smaller dark area (GUESS: drawn at its first size before it grew to its minimum,
  970x593). This is the app's own first paint, not spawn-at moving the window. Whether a person
  calls it a flash is for Harsh to judge from the pictures.
  Correction (2026-12-31, FLASH-TRUTH-MISSED-PLANTS-01): the Chrome frames are not Chrome's first
  paint. They are GNOME Shell's open animation (the window grows from the bottom centre of its
  place over 150 ms; read from GNOME 50.1's `windowManager.js`). The fixed analysis counts them as
  `opening`, and Chrome is 10 of 10 clean. The VS Code frames stay as described, and stay flashes.
  The 3 missed planted flashes were the analysis taking "before" from a picture of the planted
  frame; after the fix 10 of 10 are found. See
  `docs/evidence/flash-truth-missed-plants-01/findings.md`.
- Size: spawn-at asked for 800x500. Chrome's minimum is 970x593 and VS Code took 801x501;
  Calculator's minimum height is 616 (from the launch log). Each was still centred.
- The 26 Dec idle-run numbers (VS Code 9 of 40, Chrome opening 1 of 40, Calculator 1 of 80) are
  the built-in detector's suspects, never checked by eye. Here the camera saw no misplaced frame
  for these apps (0 of 15). It did see first-paint changes in Chrome and VS Code, which the 26 Dec
  numbers may or may not refer to; this run cannot say.

### Grading the flash watch

Not done. The flash watch (draft PR #113) is not installed on this laptop, so there are no watch
records to grade against these truths. Installing it is Harsh's call (NEEDS_HARSH 1).

## Restored at the end

- Camera voice commands: back on at 04:00 (switches read back on, off, on as before).
- Camera closed (phone on its launcher). No photo or video of Harsh's was touched.
- Overlay closed after every round. QUIET set to 0 after every timing run.
- Test apps: every Chrome, VS Code and Calculator process started by the runs was closed; none left
  (checked with `ps` at 03:54).
- Notification banners: still off, as Harsh asked, until the results are published.

## Load (MEASURED, `data/load.txt`)

Load average at the start of the long session 1.02, at its end 0.25; round 2 started at 0.38 and
ended at 0.55. QUIET was set for each filmed round.

## Corrections

- None to earlier pages. 6.59 said the rig had not been used with the phone; that was true then and
  this run adds the first real clips.

## Not run

- The flash watch: not installed (above).
- XWayland: Chrome and VS Code were forced to native Wayland (choice 8).
- X11, other GNOME versions, the new laptop.
- The rig's own phone app (Plan A).

## Not sure

- Why 3 of 10 planted flashes were missed. The cause given above is a guess. (Correction
  2026-12-31: found and fixed, see `docs/evidence/flash-truth-missed-plants-01/`.)
- What the Chrome and VS Code first-paint frames look like to a person at normal speed.
- Whether the "bad serial" GNOME lines (now also for Calculator: 5 lines, one per run) matter.
- Whether the moire pattern hides small changes. Brightness-only comparison reduces it but does not
  remove it.

## Tracker entry

- Run: FLASH-TRUTH-SESSION-01, 2026-12-31 01:26 to 04:20 IST (Correction 2026-12-31: this said
  `END_TIME`), old laptop, branch
  `exp/flash-truth-session`.
- Question: can the filmed screen tell whether a window flashed, per app?
- Result: the rig works end to end with the phone (94 of 94 clips filmed and confirmed). The planted
  0,0 flash is found in 7 of 10 clips, so the analysis is not yet trustworthy enough for a final
  verdict. No real app was misplaced (0 of 20). Chrome (9 of 10) and VS Code (4 of 5) showed a one-
  or two-frame first-paint change at their final place. Calculator was clean 5 of 5.
- Next: make the planted flash 10 of 10 (plant for 2 frames as well as 1, look at the misses), then
  install the flash watch and grade it.
