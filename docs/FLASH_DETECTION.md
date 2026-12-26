# How we look for flashes on X11 and XWayland

**Status:** method as of 2026-12-25, used for experiment record 6.55 (`docs/evidence/x11-blank-frame-06/`). Checked
run by run on 2026-12-26 (record 6.57, `docs/evidence/flash-detector-01/`): see "Check 6". That check found 16 misses
and 9 false alarms in 1600 runs, and a revised rule; the corrections are marked in the tables below.
Every check on this page reads the pictures **inside the compositor**. None of them watches the real screen. A test on
the real screen is planned for a few days later and is described at the end. Until then, every flash count we publish is
"measured with in-compositor capture", not proof of what a person sees.

## What we call a flash

A window is shown when spawn-at makes it visible at its final place and size. A flash is any picture of that window
on screen after that moment that is not the finished window. That includes:

- an empty window: see-through, black, or the desktop colour showing through;
- a white or grey window that the program has not drawn into yet;
- a half-drawn window, or one laid out for an older, smaller size;
- our own marker, if it ever got on screen;
- a window at the wrong place or size for one frame.

A frame is one picture the compositor draws, about 16.7 ms at 60 Hz.

## Where the pictures come from: compositor frame capture

The test runs in a private GNOME Shell with no screen of its own (a headless Shell, 1920x1080). The real session is
never touched. A test copy of the extension (the probe) writes a line for every frame in which GNOME draws the window,
and while the window is shown it reads back the window's own pixels for each of those frames and saves them as PNG.

- What it sees: exactly the pixels GNOME composited for the window's frame rectangle, frame by frame, from the reveal
  until about 200 to 340 ms later.
- What it cannot see: the real screen and its timing (scan-out, tearing, the panel's own delay); the shadow border
  outside the frame rectangle; other windows; anything after the capture ends; a frame in which the window was
  not redrawn (the screen then still shows the previous picture, which we already have).
- Cost: the capture adds time. An open viewer of the private Shell added 8 to 18 ms, so it stays closed in timed rounds.

## Check 1: the empty test (10% rule)

Script: `look.py` (throwaway, in the working folder `scratch/root/`, not in the repository). For every shown frame it
shrinks the picture to at most 240x240 and counts the pixels that are see-through (alpha under 250), black (all of R, G, B
at 8 or less) or the GNOME default background blue (2, 60, 136, within 6). The frame is bad when 10% or more are.

- It catches: a window that is still mostly empty.
- It misses: a white or grey page, a half-drawn window, an old layout, any patch under 10% of the window.
- It cannot judge programs that draw black or clear on purpose (a black video, a clear terminal). It calls every
  one of their frames bad, so their numbers mean nothing and we write "cannot be judged".

## Check 2: the noise search (test builds only)

The product paints a faint marker (at most 1 of 255 per colour) into the hidden window. A faint marker cannot be
found in a picture, so a test build (`--features visible-marker`) paints strong random noise instead. The search
counts 4x4 blocks in which every pixel differs strongly from its neighbours to the right and below (more than 60 in
the sum of R, G and B), and compares them with the exact noise the helper logged for that window.

- Proof that it works: a marker planted into the saved frames on purpose was found in 398 of 400 runs (2 Qt runs had
  no noise logged).
- What it shows: whether our own marker ever reached the screen. 0 of 400 runs with the fixed build.
- What it misses: everything that is not our noise.

## Check 3: place and size of the first frame

Script: `posfirst.py`. It compares the place and size of the first shown frame with the window's final place and size.
0 of 1280 runs differed with the fixed build. It does not look at pixels.

## Check 4: a check by eye

For cycles 3, 4 and 6 a second model (Claude Sonnet 5.6) looked at contact sheets of frames without knowing which
version made them, and the answers were compared with a key afterwards (`data/c*-blind-check-key.csv`). It catches what
a person would call wrong. It is slow, so it covers samples, not every run.

## Check 5: the per-pixel test (added 25 Dec)

Script: `strict.py`. Written because the empty test could pass a run that a person would call a flash.

1. The settled window is the last frame captured while the window was shown.
2. Every earlier shown frame is compared with it pixel by pixel. A pixel differs when any of R, G, B or alpha differs
   by more than 24 of 255. A frame differs when 16 or more pixels differ (one 4x4 block), or when its size differs.
3. Colour does not matter. White, black, clear, an old picture or a small patch all count.
4. Programs change some pixels by themselves: Chrome's tab spinner, the text caret of the editor and calculator,
   kitty's block cursor, and title bars that change colour when the window gets focus. These spots were found by eye
   and are listed in the script (`SPOTS`, and a top band of 46 px). Changes only inside them do not count.

**Proof that it catches flashes.** We took 117 runs of the built version in which nothing changed outside those spots and
replaced the first shown frame with a made-up flash, five kinds per run:

| Planted flash | Found by the per-pixel test | Found by the empty test (apps that draw normally) |
| :-- | --: | --: |
| Whole window white | 117 of 117 | 0 of 87 |
| Old, smaller layout (the window shrunk to 70% in the top left) | 117 of 117 | 0 of 87 |
| Grey patch, 5% of the window | 117 of 117 | 0 of 87 |
| Light patch, 1% of the window | 117 of 117 | 0 of 87 |
| 8x8 pixels, each colour moved by 40 | 117 of 117 | 0 of 87 |

The empty test "found" the planted flashes in the 30 runs of black or clear programs only because it calls every frame
of those programs bad. Data: `data/c7-planted-flashes.txt`.

**Proof that it does not raise false alarms.** In the 529 built-version runs that it did not flag, the largest pixel
difference was 0 of 255. The capture itself adds no noise, so the threshold of 24 leaves room.

**What it misses.**

- A run in which only one picture was captured after the reveal: there is nothing to compare. On main this hid
  8 empty runs (calculator 4, text editor 4). The verdict therefore counts a run as bad when **either** the empty test
  or the per-pixel test says so (`verdict.py`).
- A window that is still wrong when the capture ends looks settled.
- A flash only inside one of the named spots, or only in the top 46 px. Correction (2026-12-26): this hid 15 of 40
  main ffplay runs and 1 of 20 busy main kitty runs whose title bar was not drawn yet (see Check 6).
- Everything that only happens on the real screen.

## What the checks say (25 Dec, quiet laptop)

Built version `7eaf862` (branch `feat/x11-marker-gate`, setting `wait.x11_marker` on) against main `b6dd398` (after
v0.2.4). 40 runs per app and version, calculator 80, Qt 160 with the built version. Private headless GNOME Shell 50.1,
XWayland 24.1.10, OLD-LAPTOP. A later version may change these numbers.

| App | Main: empty test | Main: either test | Built: empty test | Built: either test | What is left with the built version |
| :-- | --: | --: | --: | --: | :-- |
| Chrome, first start | 40 of 40 | 40 of 40 | 0 of 40 | 0 of 40 | nothing |
| Chrome, already running | 29 of 40 | 30 of 40 | 0 of 40 | 1 of 40 | window buttons and toolbar icons drawn one frame late (corrected 26 Dec; first called a focus change) |
| VS Code | 39 of 40 | 39 of 40 | 0 of 40 | 9 of 40 | window buttons missing and corners square for two frames (corrected 26 Dec; first called a focus change) |
| Text editor, after a reset | 5 of 40 | 5 of 40 | 0 of 40 | 0 of 40 | nothing |
| Text editor, one open | 17 of 40 | 17 of 40 | 0 of 40 | 0 of 40 | nothing |
| Image viewer | 21 of 40 | 21 of 40 | 0 of 40 | 0 of 40 | nothing |
| Calculator | 31 of 80 | 31 of 80 | 0 of 80 | 1 of 80 | not a flash: the text caret blinks outside the named spot (corrected 26 Dec; first called a focus ring) |
| Qt 5 Assistant | 9 of 40 | 25 of 40 | 0 of 160 | 50 of 160 | one or two frames laid out for another size |
| Qt 6 Assistant | 14 of 40 | 37 of 40 | 0 of 160 | 34 of 160 | one frame laid out for another size; 4 of the 34 are not flashes (grey inactive labels, a status text the app clears; 26 Dec) |
| kitty, clear | cannot be judged | 40 of 40 | cannot be judged | 0 of 40 | nothing |
| ffplay, black video | cannot be judged | 0 of 40 (corrected 26 Dec: 15 of 40, title bar not drawn yet) | cannot be judged | 0 of 40 | nothing |
| xterm, black | cannot be judged | 0 of 40 | cannot be judged | 0 of 40 | nothing |

So the empty test did not lie about empty frames, but it was blind to the Qt problem: Qt can show one picture that
was drawn for a different window size, and the empty test passed all of those runs. Data: `data/c7-verdict-quiet.txt`.

## What the checks say on a busy laptop (25 Dec)

Same two versions, 20 runs per app and version (rounds 753 and 754), with a load running in the same private Shell:
Chrome with 3 animated tabs, an editable text window with 2000 lines, the file manager, a 30 fps test video, 4 busy
loops and 1 GiB of memory held. Load average (1 minute) at the runs: median 6.61, highest 10.75, on 8 threads (quiet:
highest 3.7). spawn-at's window limit was raised to 10000 ms for both versions, because with the default 2000 ms
VS Code's window came too late and was not placed at all. Same capture, same caveat: this is not the physical screen.

| App | Main quiet | Main busy | Built quiet | Built busy |
| :-- | --: | --: | --: | --: |
| Chrome, first start | 40 of 40 | 20 of 20 | 0 of 40 | 0 of 20 |
| Chrome, already running | 30 of 40 | 20 of 20 | 1 of 40 | 0 of 20 |
| VS Code | 39 of 40 | 20 of 20 | 9 of 40 | 0 of 20 |
| Text editor, one open | 17 of 40 | 0 of 20 | 0 of 40 | 0 of 20 |
| Image viewer | 21 of 40 | 20 of 20 | 0 of 40 | 0 of 20 |
| kitty, clear | 40 of 40 | 18 of 20 | 0 of 40 | 0 of 20 |
| Qt 5 Assistant | 25 of 40 | 20 of 20 | 50 of 160 | 13 of 20 |
| Qt 6 Assistant | 37 of 40 | 20 of 20 | 34 of 160 | 15 of 20 |

Counts are "either test". The built quiet counts for Chrome running and VS Code were called focus changes here;
Correction (2026-12-26): they are buttons and icons drawn one or two frames late, small real flashes. Busy kitty on
main is 19 of 20, not 18 (one title-bar flash was missed), and busy Qt 6 built is 11 of 20, not 15 (4 false alarms). Under load the built
version waits longer before it shows a window: median +436.6 ms for Chrome's first start (quiet +186.1), +191.6 ms for
VS Code (quiet +84.0). Qt's fault G gets worse under load: 28 of 40 runs against 84 of 320 quiet. Data:
`data/c7-verdict-busy.txt`, `data/c7-busy-times-rounds753-754.txt`, `data/c7-busy-marker-place-load.txt`.

## Check 6: is the test right? (26 Dec)

Record 6.57, `docs/evidence/flash-detector-01/`. Every run of cycle 7 (1600 runs: main and the built version,
quiet and busy) was judged again: every flagged run of the built version by eye, frame by frame; a sample of main's
flagged runs by eye; every passed run with a change in the top band by eye; samples of the rest by eye; and all of
it by an independent OpenCV judge (colour distance in CIE Lab) and by measured checks. Results, against that truth:

| Rule | Right | False alarms | Misses |
| :-- | --: | --: | --: |
| Original (empty test or per-pixel test) | 1575 of 1600 | 9 (Qt 6 8, calculator 1) | 16 (ffplay main 15, kitty main busy 1) |
| Revised (`v3` in the run's scripts) | 1593 of 1600 | 7 (Qt 6 6, calculator 1) | 0 |

The revised rule keeps the empty test and the per-pixel test and changes four things:

1. **The top band is judged**, not skipped: a frame counts when 2% or more of the band is empty (see-through,
   black or desktop blue) in the frame but not in the settled frame, or when 25% or more of the band changed by more
   than 24. Restyles of a window that becomes active stayed at 0% and at most 4.2%.
2. **A faint change counts**: below the band and outside the spots, 2% or more of the window changed by more than 8.
   Real frames reached at most 0.032%. That a person sees such a change for one frame is a guess.
3. **A caret or a small restyle does not count**: changed pixels are grouped; a group that is a line at most 4 px
   wide and 8 to 48 px high is a caret, and a group whose box is under 2% of the window, with structure in both
   pictures and a normalised cross-correlation of 0.9 or more (same shapes, other colours) is a restyle.
4. **Missing content in the band counts**: a group in the band that is flat in the frame and drawn in the settled
   frame (a title or window buttons not drawn yet), 16 pixels or more.

Planted flashes (7,770 copies of 183 clean passed runs): both rules find whole-window white, clear and half
see-through frames, 5% and 1% patches and 8x8 and 4x4 changes in 429 of 429 one-frame copies each. Only the revised
rule finds the top 40 px drawn black or white (429 of 429, original 0), faint changes (429 of 429, original 0), and
black or old-layout frames of black apps, where only the title bar changes (429 of 429, original 393). Both miss
ffplay's title text shifted by 2 px (36 of 429), a 3x3 dot (under the 16-pixel minimum), a change inside a named
spot, a white window that never changes, and a wrong but not empty picture in a one-picture run. Full tables: `docs/evidence/flash-detector-01/findings.md`.

**Caution.** The band numbers were chosen from these same pictures. "0 misses" holds for this batch; a new batch
judged by eye first is needed to confirm it. The rule exists only in throwaway scripts of that run so far; the
extension's flash watch (`flash_compare.js`, draft PR #113) still has the original rule.

## Later: proof on the real screen

No capture hardware exists yet, so nothing above waits for it. Two ways to add it:

**An HDMI capture card used as a second monitor.** The laptop sends its picture to the card as if it were a monitor,
and a program (for example OpenCV) reads every frame and runs the same per-pixel test.

- It would catch: what the display hardware really sends, including frames the compositor capture never sees.
- Check first: a cheap USB 2.0 card may only take 720p at 60 fps, or drop frames. Show a frame counter on screen and
  check that no number is missing in the recording.
- Cost: a card, a cable, about an hour to set up, then the same batch scripts.

**A phone or camera filming the screen at 60 fps or more** (for example an older phone or a camera that films at 60 fps).

- It would catch: what a person sees, panel delay included.
- Limits: 60 fps filming of a 60 Hz screen can fall between two frames, so one-frame flashes can be missed or
  smeared; 120 fps or more is better. Light, focus and the angle matter.
- Use an on-screen frame counter to line the film up with the compositor's frame numbers.
- Cost: no money, but each run must be filmed and cut by hand or by a script, so about a day for a small matrix.

Until one of these is done, a live-session test is the next step the owner can start: install the built version,
log in again, turn on `wait.x11_marker`, and run the batch on the real session with the probe.

## Where the data is

- `docs/experiments/2026-12-23-x11-marker-03.md`, the run's record.
- `docs/evidence/x11-blank-frame-06/findings.md` and its `data/` folder.
- `docs/DESIGN_X11_MARKER.md` on the branch `feat/x11-marker-gate`, how the marker works.
- `docs/experiments/2026-12-26-flash-detector-check-05.md` and `docs/evidence/flash-detector-01/`, the check of the test itself (Check 6).
