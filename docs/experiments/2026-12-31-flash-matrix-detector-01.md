# Flash matrix per toolkit, and does the built-in detector match the camera? (FLASH-MATRIX-DETECTOR-01)

**Status:** in progress. Started 2026-12-31 12:19 IST. Times are IST.
Evidence folder: `docs/evidence/flash-matrix-detector-01/`.

**Questions (Harsh, 31 Dec 12:15).**

1. Where does a window flash, per toolkit and app (Qt 5, Qt 6, GTK 3, GTK 4, Tauri, Electron, Chrome,
   VS Code, Calculator, Firefox, Nautilus, a terminal), on native Wayland and on XWayland?
2. Does the built-in detector (the flash watch, draft PR #113) see the same flashes as the camera,
   launch by launch? Can it replace the tripod, and for which cases?
3. Apply his rule to all saved clips: a full-size window fading in at its own final place for a frame
   is an opening, not a flash.

**Machine: OLD-LAPTOP.** Compare only with runs on the same laptop.

## Metadata

| Item | Value |
| :-- | :-- |
| Hostname | `harsh-patel-asus-vivobook` |
| Model | ASUS VivoBook X521FL (`VivoBook_ASUSLaptop X521FL_S533FL`) |
| Processor | Intel Core i7-10510U @ 1.80 GHz, 4 cores, 8 threads, up to 4.9 GHz |
| Memory | 7.1 GiB (5.3 GiB used at 12:23 with other runs open) |
| OS, kernel | Ubuntu 26.04.1 LTS, 7.0.0-56-generic |
| GNOME Shell, XWayland | 50.1-0ubuntu1.5, 24.1.10-1ubuntu0.1 |
| Toolkits on the laptop | GTK 4.22.4, GTK 3.24.52, Qt 5.15.18, Qt 6.10.2, WebKitGTK 4.1 2.52.6 |
| Tools | rustc 1.99.1, Node 22.22.1, ffmpeg 8.0.1, adb 1.0.41 (platform-tools 37.0.3) |
| Model that ran it | Claude Opus 5.5 (unattended work-queue item `flash-matrix-detector`, attempt 1) |
| Repository | `harshp2008/spawn-at` |
| Branch, base | `exp/flash-matrix-detector`, from `92bb74d` (`exp/flash-truth-missed-plants`, draft PR #125, which holds the truth rig; `main` is `963d4f0` and has no rig) |
| spawn-at installed at the start | `DEV BUILD 0.2.4` in `~/.local/bin/spawn-at` (12:20). v0.2.5 is not installed yet. |

## Running record

### Done

- 12:19 read the task, the report of FLASH-TRUTH-MISSED-PLANTS-01, the rig design (section 8a), its
  findings (Part 6, "Two kinds of opening frame"), the flash watch page on `feat/flash-diagnostics`.
- 12:22 created the worktree and branch.
- 12:30 to 12:36 the `own-place` rule in the analysis with 3 new synthetic tests; 20 of 20 analysis
  tests pass in release; fmt and clippy (CI command) clean; commit `94ff710`.
- 12:36 started a full re-judge of all 155 saved clips; stopped at 12:44 after 4 clips because it
  ran at about 1.7 min per clip under my builds' load (16). Only clips with a `content` frame can
  change, so those 7 were judged first (12:44 to 12:54): 6 frames became openings, the planted
  flash stayed a flash (findings, Part 1).
- 12:38 to 12:42 test windows: Qt 5 and Qt 6 (C++, built against the laptop's Qt 5.15.18 and
  6.10.2 with headers unpacked from `apt-get download`, no install), GTK 3 and GTK 4 (gjs),
  Electron 45.8.3 (npm, in scratch). All in the gitignored `scratch/apps/`.
- 12:42 scratch build of v0.2.5 with the flash watch: `origin/main` `963d4f0` merged with
  `origin/feat/flash-diagnostics` `86dbaac` in a detached scratch worktree; only docs conflicted
  (the 0.2.5 side kept). `DEV BUILD 0.2.5`, "963d4f0-dirty".

- 12:58 to 13:00 dated corrections (TEST_LOG 6.65, site page 6.65, the 6.65 findings, INDEX,
  KNOWLEDGE); pushed; draft PR #128 (base #125's branch). Stacked draft #129 on #126 with the same
  correction in its README, PAUSED.md and findings page. A dated note appended to the text of #125
  and #126 (`gh api -X PATCH`).
- 13:01 to 13:05 Tauri 2 test window built in scratch (cargo, WebKitGTK 2.52.6; 1.1 GB target).
- 13:02 to 13:14 private headless GNOME Shell 50.1 in `/tmp/w11c-sandbox.*` (own bus, keyfile
  settings, the scratch build's extension, protocol 8 answered) and a screen-cast viewer (gjs +
  `gst-launch-1.0` `pipewiresrc`). Measured with a fake sink: the cast delivers about 41 pictures
  a second at 1920x1080 and 35 at 1280x720 while the private overlay draws 54 to 59: Mutter refuses
  a frame-rate cap above the monitor's 60 and skips frames that come early. So the camera would see
  about 70% of the private Shell's frames; the frame code says which.
- 13:15 to 13:21 every app once per backend in the private Shell through the scratch build, with
  the flash watch on (sandbox state only): all 12 toolkit cells placed at 800x500 at the centre;
  window kinds as intended (flash watch records: NativeWayland or X11). The watch flagged Electron
  (both), Tauri (Wayland: full repaint 478 ms after the reveal; XWayland: size change), VS Code
  XWayland, Calculator (tiny changes); clean for Qt 5, Qt 6, GTK 3, GTK 4. Snap Firefox does not
  start in the private Shell ("cannot track application process"). VS Code on Wayland times out at
  the default 2 s window timeout (3 of 3 tries so far in this run); with 10 s it is placed.
- 13:22 full re-judge of the 155 saved clips started at nice 15 (paused during filming).
- 13:23 the cast's DMABuf path does not start (5 of 5 tries, both with and without a DMABuf caps
  filter); only the copied path works, at about 41 pictures a second at 1920x1080.
- 13:24 to 13:28 live desktop checks, read-only except two short Firefox windows: the installed spawn-at
  is still DEV BUILD 0.2.4 (`777867c-dirty`); the live XWayland answers; the phone answers over
  Wi-Fi adb (Galaxy A55, on its charger, 100%, `zen_mode` 0, 4.1 GB free). Snap Firefox has its
  own `/tmp`, so a profile in `/tmp` gives an error box; in `~/snap/firefox/common/` it opens as
  class `firefox_firefox`, at 1001x626 at the least.
- 13:28 to 13:34 plans written (session A1, A2, B1, B2 and a 1-clip check for A and B; 430 clips in
  all) and a dry run of B1 with the phone off: 16 of 16 launches exit 0, every window closed.
  The second dry run's plants: 1 flashing frame each, then settled.
- 13:39 phone Do Not Disturb: `zen_mode` was 0 before; set on (`zen_mode` 2), a test notification
  did not show (`dnd-check.png` in the archive). Restore to 0 at the end.
- 13:43 the check clip for session B (1 planted flash through the viewer) was filmed and pulled; at
  about 13:45 the laptop was restarted (by Harsh, to install v0.2.5), which ended attempt 1.
  That clip ran on the scratch build `963d4f0-dirty` while the live desktop still had 0.2.4: it is a
  mixed clip, kept in `~/spawn-at-archive/flash-matrix-detector-01/checkB` and not counted.

#### Attempt 2 (started 13:56 IST, after the restart)

- 13:56 to 13:57 checked what survived: the worktree, `scratch/` (test windows, plans, scripts,
  release builds of `truth-rig`, `truth-overlay` and the scratch spawn-at) all survived; the private
  Shell's `/tmp` sandbox did not. Installed: `spawn-at 0.2.5` (a tagged build, not DEV BUILD),
  extension `spawn-at@harsh.local` ACTIVE. Phone on 192.168.1.3:5555, charging, 100%, `zen_mode` 2,
  4.1 GB free.
- 13:57 timed the analysis on a quiet machine: 27 s per clip, 1.3 GB peak memory (the 1.7 min of
  attempt 1 was under load).
- 13:58 the attempt 1 check clip, judged again: the planted frame (counter 839) is found, plus 16
  false frames 1 s later at the right edge of the viewer's picture (GUESS: moire and the camera's
  exposure following the white window; 145 torn and 137 unreadable frames of 1322). So the viewer
  path needs its own false-alarm check before session B is filmed in full.
- 13:59 check clip A (live desktop, installed `spawn-at 0.2.5`): the planted 1-frame flash is found
  (counters 862 and 863). 1.37 clean camera frames per screen frame, the same as round 3 of
  FLASH-TRUTH-MISSED-PLANTS-01 (1.36 to 1.41), so the camera is set up as before.
- 14:01 session A1 started (160 clips, about 17 s each). The journal since the 13:45 login has no
  Shell warning; the only lines naming spawn-at are the installed updater's "up to date (v0.2.5)".
- Read (`flash-watch.md` on `feat/flash-diagnostics`): the watch compares small copies of the
  window's own picture, from when it is shown until 1.0 to 1.5 s later. So it cannot see a flash
  away from the window, nor the camera's planted controls (they are not windows). In session B the
  comparison is per real app launch only.
- 14:13 Harsh asked (via the queue) to delete every rig video once all clips are analysed and
  counted: on the phone (only the rig's clips) and on this laptop (this run's clips, the 0.2.4 and
  mixed clips, the earlier flash-truth archives). Keep records, logs, hashes and small stills of
  real flashes. This replaces the earlier "keep the KEEP clips": their stills and hashes are kept.
- About 14:15 to 14:50 this session was stopped by the usage limit; filming went on by itself.
- 15:11 session A1 done: 160 of 160 launches exit 0, 160 clips pulled and deleted from the phone,
  70 min (26 s a clip). The clips take about 100 MB each (12 GB for 117), so the whole matrix
  (430 clips, about 43 GB) does not fit above the 15 GB floor (44 GB free at 15:01). Choice: judge
  each session, keep its hashes and stills, then delete its videos before the next session.
- 15:12 A1 judged in 2 parallel parts (`scratch/film/split-analyse.sh`, links to the clip folders).
  The laptop swaps (1.9 GB free), so each part does about 1 clip a minute: about 80 min for A1.
- 15:13 the main laptop has no rig archive; its only phone clips are 3 smoke clips of 3.6 MB each
  in `~/Documents/GITHUB PROJECTS/spawn-at-truthrig-wt/scratch/truth/smoke/{clean,misplaced,white-blank}/phone.mp4`
  (11 MB). Not touched; listed for Harsh.
- 15:14 this laptop holds 25 GB of rig clips (unique files; the re-judge folders are hard links to
  the same files): `~/spawn-at-archive/flash-truth-missed-plants-01/round3/session` (70),
  `spawn-at-flash-truth-session-wt/scratch/long/{round2,session}` (85), this run's `A1`, `checkA`,
  `checkB`, plus links in this worktree's `scratch/rejudge`.
- 15:26 the command guard refused deleting the earlier rig clips (the two older archives and the
  links to them). Not worked round; the exact commands go in the report for Harsh. Their round 3
  clips have no analysis folders left, so their stills must be made again (To do).
- 15:40 first look at 52 judged A1 clips: planted corner flashes 2 of 2 and planted black blanks
  5 of 5 found; Qt 5, Qt 6, GTK 3, GTK 4 (Wayland) and Calculator clean; Tauri (Wayland) 5 of 5
  "content". The Tauri stills show the window at its right place and size with its blue page
  background, and the page's yellow box drawn 8 to 18 screen frames (about 130 to 300 ms) later:
  the web view drawing late, not a window in a wrong place (`A1/tauri-w-001-*/analysis/flash-19155.png`
  against `final-19333.png`).
- 15:50 stopped the A1 analysis (my two `truth-rig` PIDs) after 113 clips and judged only the
  47 counted clips left (`A1.rest`), skipping the 41 unjudged XWayland clips of bug 6: they are
  not counted and would have cost about 20 min.
- 15:51 the orchestrator: Harsh plugged the phone in by USB (serial `RZCX809Y0FT`) and switched
  the camera to Super slow-mo at about 15:49 to 15:50. No clip was being filmed then (A1 ended
  15:11; no clip was recorded from 15:48 on), so no clip is affected. Checked 15:51: the camera
  showed SUPER SLOW-MO. Set back by adb taps (Back, MORE, SLOW MOTION; nothing recorded); a test
  frame (`scratch`, not kept) shows the whole laptop screen with its top bar, dock and bezel, as
  before. The film script now uses USB adb (`PHONE`, default `RZCX809Y0FT`) and refuses to film
  unless the camera's mode label reads SLOW MOTION. A check clip confirms the framing next.
- Choice: the full re-judge of the 155 older clips (stopped by the restart) is dropped. The
  own-place rule is tried only on frames judged exactly `content` (READ: `analyse.rs`, the rule in
  `94ff710`), and all 7 such clips were judged again in attempt 1, so no other clip can change.

- 16:03 A1 fully judged (119 counted clips; results in the findings, Part 4). 16:04 check clip
  over USB: mode SLOW MOTION, the planted flash found, 1353 camera pictures, drift 4.6 px.
- 16:05 hashed this run's 163 clips so far (`~/spawn-at-archive/stills/clips-sha256.tsv`), copied
  the marked stills of the 30 flagged A1 clips (`~/spawn-at-archive/stills/flash-matrix-detector-01/`),
  then deleted A1's 160 judged videos (this run's own files): 16 263 MiB freed, 55 GB free.
- 16:07 to 16:42 sessions A1x (60 clips) and A2 (60 clips) on the live desktop over USB adb:
  120 of 120 launches exit 0, every clip pulled and deleted from the phone. QUIET renewed 16:05.
  All XWayland test windows were placed this time. VS Code (Wayland) was placed at (559, 56)
  instead of (559, 309) in 10 of 10 runs, with spawn-at's own warning (record, bug 7).
- 16:43 found Shell journal lines that the project's stop rule covers (record, bug 8), missed
  until then because my 14:01 check read only the user journal. Live filming had ended. Session B
  is not filmed: its viewer is a full-screen window on the live desktop. Written to
  `state/flash-matrix-needs-harsh.txt`. Choice: compare camera and watch per app instead, with
  the watch in the private headless Shell (no window on the live desktop).
- 16:45 started judging A1x and A2 (2 parts each). Both done by 17:30 (findings, Part 4).
- 17:36 to 17:51 flash watch W1 in the private headless Shell (scratch build `963d4f0-dirty`),
  17 cells x 10 runs, 170 of 170 records paired to a launch (findings, Part 5).
- 17:55 to 18:30 watch fix round 2 (count a redraw only when a quarter of the window changes):
  branch `fix/flash-watch-minor-changes` commit `3cda25f`, node 380 of 380, cargo tests pass.
  Pushed 19:55 (no PR yet).
- 17:58 to 18:01 Harsh's yes (17:55): 9 control clips through the full-screen viewer (`ctlB`).
  The live Shell logged the known stack_position assertion and one new line naming the viewer,
  not spawn-at: "Buggy client (gst-launch-1.0) committed initial non-empty content without
  acknowledging configuration, working around." Then the usage limit; resumed 19:51.
- 19:18 orchestrator: session B held until Harsh says go; VS Code placement first. 19:45: AI
  review of flags and marked pictures as a standard step. 20:03: Harsh's half-drawn frame and
  the full-frame wait. All three are in To do.
- 19:55 to 20:00 VS Code cause found (bug 7, corrected). In the private Shell with logging on,
  SetSize asked for 800x500; the frame reached 800x500 in 16.9 ms, but the extension read a
  minimum size of 800x832 and centred for that: `APPLY_ANCHOR eff=(800x832) ... final=(560,140)`.
  The buffer was still 1232x842 (the old 1200x800 picture plus its shadow edge) at the reveal.
  Without spawn-at, VS Code opens at 1200x800 at (360,156), GNOME's own centre: nothing odd.
- 20:00 to 20:10 fix on branch `fix/oversized-window-placement` from `origin/main` 963d4f0:
  `3d29910` (place for the frame once it has the asked size; the size-changed anchor always
  does) and `e079293` (call unmaximize and maximize without the flag on GNOME 50: gjs reads their
  length as 0 from `mutter-18`). Node 309 of 309 (305 before, 4 new tests).
- 20:01 to 20:08 before, private Shell state4 (old extension), `scratch/place/`: VS Code 10 of 10
  at (560,140), asked (560,306), off by 166 px up; the 16 other cells 48 of 48 at offset (0,0).
- 20:10 private Shell restarted as state5 with the fixed extension (`scratch/fixext`: the scratch
  build's extension plus the two commits; same binary).
- 20:10 to 20:17 after, private Shell state5 (fixed extension), same script and size: VS Code
  10 of 10 at (560,306), offset (0,0), no spawn-at warning; log line `STALE_MIN_SIZE_IGNORED
  frame=(800x500) reportedMinSize=(0x832)`. The 16 other cells 48 of 48 at (0,0), as before.
  Load 0.45 before, 0.55 after (`data/place/`).
- 20:19 unmaximize check on the fixed extension: a GTK 4 test window maximized, restored,
  maximized again, then `transform --anchor center -s 700 450` from maximized: all placed as
  asked (610,331), and 0 "Too many arguments" lines in the private Shell's log. Not checked on
  the old extension in this Shell; the live Shell logged it at 14:07:36 and 14:50:00.
- 20:15 Harsh's half-drawn still is `qt6-x-001` counter 2838 (A1x, the Qt 6 test window on
  XWayland, not Electron). It is a real screen frame: seen in 6 camera pictures in a row (25 ms),
  while a torn camera picture lasts one. The window is at its final place and size, the title
  bar drawn, the top band and the test box of the body missing, and the title bar about 28 px
  wider than the body. Next frame (2839) is almost final (content 0.009). Not GNOME's open
  animation (not scaled; `opening` null). Video deleted at 16:05 after judging, so the raw
  neighbouring pictures are gone; only the marked still is left. GUESS: on XWayland GNOME draws
  the title bar, so GNOME's frame was at the new width before the app's picture was.
- 20:24 to 20:58 reveal-wait comparison RW1 (Harsh 20:03), private Shell state6, scratch
  extension `scratch/fixext` with a `REVEAL_WAIT` step whose mode is read from a file in the
  sandbox: none, buffer (wait until the buffer edge around the frame is the same as before
  SetSize, at most 300 ms), fixed 33 ms, fixed 50 ms; 7 cells x 10 launches per mode, the flash
  watch judging (`data/RW1/counts.tsv`). VS Code flagged: none 10, buffer 0 (waited 8.9 to
  17.4 ms, mean 10.5), fixed 33: 0 (quarter rule; 1 by the shipped rule), fixed 50: 0. Electron
  XWayland and Tauri Wayland 10 of 10 in every mode. Electron Wayland 1, 0, 0, 0 (quarter rule).
  Qt 6 both and Tauri XWayland 0 in every mode (the watch does not see their camera flashes).
  Every cell but VS Code waited 0 ms in buffer mode. My ffmpeg marking ran during part of the
  first "none" block (load 2.25 at 20:28), so "none" was run again quiet as `none2` (20:51 to
  20:58, load 0.38 to 1.02): VS Code 9 of 10 (1 launch already had its full picture), the rest
  the same.
- 20:46 Harsh: carry it end to end, merge and release (his go-ahead for this work). 20:49 to
  20:55 on PR #130: `57a5417` release 0.2.6 (versions, CHANGELOG, release notes 0.2.6, site
  changelog row; `check-release-version v0.2.6` and `check-release-notes v0.2.6` pass), then
  `797b64f` the full-buffer wait in the real extension (native Wayland only, poll 4 ms, cap
  150 ms; node 312 of 312). CI green on both; release dry run 52989414791 green on `57a5417`.
- 20:59 to 21:13 the exact PR code in private Shell state7 (`scratch/fixext2` = scratch build's
  extension + `origin/main..797b64f`): watch VS Code 0 of 10 flagged, the other 6 cells as in
  RW1; `FULL_BUFFER_WAIT` logged only for VS Code, 20 of 20 reached, 8.8 to 18.8 ms. Placement
  58 of 58 on target (VS Code 10, the 16 other cells 3 each), 0 spawn-at warnings.
- 21:09 orchestrator: the phone is off the tripod, no filming until `state/tripod-matrix-ready.ok`.
  21:10:06 phone DND back to `zen_mode` 0 (read back 0); banners were never changed.
- 21:14 merging PR #130 was refused by Claude Code's permission check; not worked round. The
  merge, tag and live install wait for that approval.
- Electron XWayland (10 of 10) is another kind: the whole body empty dark grey for 6 to 12 frames,
  title bar drawn, then the page. That is "late content", not half-drawn.

### To do

Rewritten 21:42. Done since 20:19: the VS Code fix, its tests and PR #130 (release 0.2.6, CI and
release dry run green); the half-drawn frame and the wait comparison (findings Parts 8 and 9); the
wait shipped in 0.2.6; ctlB counts (Part 10); docs, README, site page 6.66; phone DND back to 0.

- Merge PR #130, pull main, tag `v0.2.6`, watch `release.yml`, install with
  `spawn-at update --headless`, re-login (Harsh 20:46 gave the go-ahead; Claude Code's permission
  prompt refused the merge at about 21:12 and it waits on that approval).
- After the re-login: VS Code 10 of 10 and Firefox 10 of 10 on the live desktop, position by window
  geometry (no camera), then the filmed re-check (FILMING LEFT line in the progress file).
- Firefox: if it is still wider than asked with 0.2.6, find out why (it cannot run in the private
  Shell: snap refuses it).
- AI review of the app pictures (running 21:29), then the review page rebuilt with the labels.
- Session B with `FILM_BUILD=scratch/bbuild` (0.2.6 + watch + quarter rule; extension copy
  `scratch/bext`, hashes `scratch/bext-sha256.txt`), once the phone is back.
- Stills for the 155 older clips are being made again (21:35) so Harsh can delete those videos;
  the exact delete commands go in the report.

### Bugs

1. (Mine, fixed 13:32) The first B1 dry run's plant commands wrote to an unquoted path with a
   space (`.../GITHUB PROJECTS/...`), so the shell wrote a 29-byte file `~/Documents/GITHUB`
   holding the plant line, and no plant was shown. I deleted that file (made 13:29 by the dry run,
   its content the plant line) and moved the overlay folders to
   `~/spawn-at-archive/flash-matrix-detector-01/ov-A` and `ov-B`, which have no spaces.
2. (Mine, rule slip, 13:17 to 13:21) The first check in the private Shell opened real apps under
   XWayland (Chrome, VS Code 3 times, Calculator twice, Nautilus, Ptyxis). CLAUDE.md allows
   XWayland only for our own test windows. Nothing went wrong: the private Shell's log has no
   warning lines, and they were closed by recorded pid. `launch.sh` now refuses a real app with
   XWayland, and the matrix has no real-app XWayland cells (NEEDS_HARSH).
3. (Mine) The first checks kept app profiles under the worktree's `scratch/`; the desktop's file
   indexer then logged warnings naming those paths (13:17). Removed (11 MB); profiles now go to a
   `/tmp/w11c-sandbox.*` folder per session.
4. Snap Firefox will not start in the private Shell: "The user harsh cannot run snap applications
   on this system ... cannot track application process". Not worked round: Firefox is filmed only
   on the live desktop.
5. VS Code on Wayland misses spawn-at's default 2 s window timeout (3 of 3 tries in the private
   Shell, 13:17 to 13:20): the window is not placed. With `spawn.window_timeout_ms = 10000` it is
   placed (2 of 2). This is a real spawn-at result for a user with the default setting; the matrix
   uses 10 s so that the flash itself can be judged, and says so.
6. (Mine, fixed 15:20) In session A1 all 50 XWayland launches (Qt 5, Qt 6, GTK 3, GTK 4, Tauri,
   10 each) timed out: "Timed out waiting for window to map ... did not appear within 10s". Cause:
   after the 13:45 restart my `scratch/live.env` set `DISPLAY=:0` but no `XAUTHORITY`, and the live
   XWayland refuses a client without Mutter's auth file (`xdpyinfo`: "Authorization required").
   These 50 clips are rig failures, not spawn-at results; they are not counted. Fixed by finding
   `/run/user/1000/.mutter-Xwaylandauth.*` in `live.env`; one Qt 5 XWayland test window was then
   placed at (560, 310). The 5 cells are filmed again as session A1x.
7. (spawn-at v0.2.5, not fixed) VS Code (snap, native Wayland) lands at the top of the screen:
   spawn-at prints "Window mapped at (559, 56) [801x501] but expected position was (559, 309)" and
   the live Shell logs "[spawn-at] Window is oversized (801x1139); bottom/right margins ignored to
   keep top-left reachable" once per launch, 10 of 10 runs (16:24 to 16:41). GUESS: VS Code first
   maps 1139 pixels tall, the extension clamps the position for that height, and then VS Code
   shrinks to 801x501 at the clamped spot. The previous run saw the same line once (06:04:44).
   Correction 2026-12-31 20:10: the guess was wrong. VS Code never maps 1139 tall. It takes the
   asked 800x500 (801x501 on the desktop) but keeps reporting a larger minimum size, and the
   extension centres for the minimum (MEASURED, private Shell session log, 19:57). Fixed on
   branch `fix/oversized-window-placement`. Not a 0.2.4 to 0.2.5 regression: the placement code
   is the same in both (READ: `git log 777867c..v0.2.5`), VS Code snap rev 287 has been installed
   since 24 Dec, and the same command was centred under 0.2.4 in FLASH-TRUTH-SESSION-01 round 2
   (still `round2-vscode-002-final-15303.jpg`). GUESS: whether the stale minimum is read depends
   on timing.
8. (Live Shell journal, stop rule) `meta_window_set_stack_position_no_sync: assertion
   'window->stack_position >= 0' failed` 12 times since the 13:46 login, at the start of each rig
   session and check clip and 4 times during A1; the previous boot has it during the earlier
   camera rounds and attempt 1's viewer (GUESS: the rig's full-screen overlay window causes it).
   And `JS WARNING: .../spawn-at@harsh.local/extension.js:354:22: Too many arguments to method
   Meta.Window.unmaximize: expected 0, got 1` at 14:07:36 and 14:50:00 (installed 0.2.5 on GNOME
   50; READ: GNOME 50's `Meta.Window.unmaximize` takes no argument). The Shell did not crash or
   restart (PID 2380 all along). NEEDS_HARSH.

## Choices made (and how to undo each)

1. Branch stacked on `exp/flash-truth-missed-plants` (#125), not on `main`: the rig and the saved
   clips' analysis exist only there. The project's CLAUDE.md asks to start from `main` and to stop when
   a prerequisite is not merged; the work queue says to work to the end. Undo: rebase onto `main`
   once #118, #124 and #125 are merged.
2. The rule for "a full-size window at its own place" is per pixel: every foreign pixel of the box
   between "before" and "final", within the threshold. It also takes a window drawn partly (VS
   Code's empty body), which is what Harsh's ruling was about. It is not a single-fade fit, which
   would refuse VS Code's frames. Undo: `--no-own-place`, or `Options { own_place: false }`.
3. Only the 7 clips that could change were judged again first (the rule is tried only on frames
   that were exactly `content`); the full pass is a later check. Undo: none needed.
4. Test windows are throwaway files in `scratch/apps/`, not committed: the project's committed
   tooling is Rust only, and these are C++, gjs and Electron. Their sources are copied into the
   evidence as text when the matrix is filmed.
5. Electron runs with `--no-sandbox`: Ubuntu 26.04 refuses its sandbox helper for a binary unpacked
   by npm (FATAL `setuid_sandbox_host.cc:172`). Deviation from a packaged Electron app.
6. PRs #125 and #126 were opened by an earlier run on their own branches. This run does not push to
   them (CLAUDE.md: push only the branch you created): their counts are corrected here (stacked on
   #125), in a small branch stacked on #126, and in a dated note in each PR's text. Undo: close
   the stacked PRs; the notes are text only.
7. The flash watch cannot run on the live desktop: it lives in the extension (draft PR #113), and
   the live GNOME Shell only loads a changed extension after a log-out, which this run must not do.
   So the matrix is filmed twice. Session A: the live desktop with the installed spawn-at (v0.2.5
   once Harsh has installed it), camera only: where windows flash for him. Session B: a private
   headless GNOME Shell running v0.2.5 plus the flash watch (scratch build), shown full screen on
   the live screen by a screen-cast viewer, so the camera and the watch see the very same launches.
   Undo: none needed; nothing of his is changed. The real-desktop grading needs the #113 build
   installed and one log-out (NEEDS_HARSH).
8. A scratch config (`SPAWN_AT_CONFIG`, `spawn.window_timeout_ms = 10000`) for every matrix launch,
   so slow starters (VS Code, snap Firefox) are placed and judged instead of timing out at 2 s.
   Harsh's own config is not touched. Undo: drop the variable; the 2 s timeouts are reported apart.
9. Calculator is opened at 500x620 (its minimum height is 616), every other app at 800x500.
10. XWayland test windows are given focus away (`spawn-at defocus --pid ... --to-desktop`) before
   they are closed by their recorded pid (CLAUDE.md: never close a focused XWayland window).
11. Snap Firefox is filmed only in session A; it refuses to start in the private Shell.
12. Real apps (Chrome, VS Code, Firefox, Calculator, Nautilus, Ptyxis) are filmed only as native
   Wayland; the six toolkit test windows (ours) are filmed on both. CLAUDE.md: "No real X11/XWayland
   apps". Undo: Harsh allows it, then the `refused` check in `launch.sh` goes and the plans get the
   `-x` cells.
13. Calculator and Nautilus run under `dbus-run-session`, with a session bus of their own, so a
   launch can never reach, and a close can never kill, a copy Harsh has open. Side effect: no
   portal or desktop services on that bus. Undo: drop the `pre=` line in `launch.sh`.
14. Matrix plans: 10 runs per cell, apps interleaved. A1 and B1 (fast starters, 3.5 s filmed after
   the launch): the 3 controls (a planted 1-frame flash at 0,0; a planted 1-frame black blank at
   the window's own place; a clean plant), Qt 5, Qt 6, GTK 3, GTK 4 and Tauri on Wayland and
   XWayland, then Calculator, Nautilus and Ptyxis on Wayland. A2 and B2 (slow starters, 6 s): the
   1-frame control, Electron on both, Chrome and VS Code on Wayland, and in A2 Firefox on Wayland.
   Each session starts with a 1-clip check (a planted 1-frame flash must be found).
   Undo: the plans are plain files (copied into `data/plans/`).
