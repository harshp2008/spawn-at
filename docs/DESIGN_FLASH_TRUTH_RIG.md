# Design: the flash truth rig (a phone that films the screen in slow motion)

**Status:** built and tested without the phone, on branch `feat/flash-truth-rig` (draft pull request, not merged). Nothing here has run on the Galaxy A55 or on the old laptop's screen yet. Section 8 is what the owner does when the tripod is set up. Record of the run: `docs/evidence/flash-truth-rig-01/`.

## 1. Why

spawn-at's own flash checks look at the window from inside the desktop: the GNOME extension's flash watch compares pictures of the window, and `spawn-at-verify` reads the compositor's log. Both can be wrong in the same way the desktop is wrong. A camera looking at the real screen cannot. The rig films each spawn with a phone in slow motion, finds the screen in the clip, and says for each run whether a window flashed. That answer is then used to grade the built-in watch: true flashes, false alarms and misses, per app.

A flash here is one of two things the eye can see:

- `misplaced`: for one or more screen frames, the window is drawn somewhere other than where it settles.
- `content`: at its final place, the window shows something other than its final picture for a frame, such as a black or white rectangle.

The desktop's own open animation (the window grows and fades in at its final place) is not a flash. Section 6 says how it is told apart.

## 2. The parts

| Part | Where | What it does |
| :-- | :-- | :-- |
| Overlay | `crates/spawn-at-verify/src/bin/truth-overlay.rs`, `src/truth/{layout,render,code,markers}.rs` | A full-screen window with 4 corner markers, two frame-code strips and a frame counter. Logs every frame it presents. |
| Runner | `src/truth/session.rs`, `truth-rig run` | For each run: tell the phone to record, wait, launch the command, wait, collect the clip. |
| Phone app | `android/flash-truth/` (Kotlin, Jetpack Compose, Material 3 Expressive) | Records one high-speed clip per command, named after the run. |
| Analysis | `src/truth/{analyse,homography,video}.rs`, `truth-rig analyse`, `truth-rig analyse-session` | From a clip to a verdict, with proof frames. |
| Grading | `src/truth/grade.rs`, `truth-rig grade` | Joins runs with the flash watch's records and counts per app. |
| Stand-in phone | `src/truth/synth.rs`, `truth-rig synth` | Synthetic clips with a known truth, for tests and for trying the analysis. |

All laptop code is Rust, in `spawn-at-verify`, with no OpenCV (record, "Choices", 1 and 2). Video goes in and out through the `ffmpeg` and `ffprobe` programs.

## 3. The overlay

`truth-overlay --log-dir DIR` opens a borderless full-screen window (app id `spawn-at-truth-overlay`) and redraws it every frame. It needs the `fixture` feature, as the test fixture does.

The screen is split into three bands (numbers for 1920x1080, from `truth-rig layout 1920 1080`):

- Top and bottom bands, 230 px each: a 6x6-cell marker in each corner (138 px, white quiet zone of 46 px), and in the middle a strip of 42 cells, 32 px each. The bottom band also has a ladder of 8 cells, one lit per frame (counter mod 8), and the counter as text, for a person looking at a frame by eye.
- The stage between them (y 230 to 850): plain mid-grey (`#5C6670`). Test windows open here. Mid-grey, not black, so that a black and a white blank frame both differ from it.

Each strip is the frame code: cell 0 black and cell 1 white (the brightness references), then 24 bits of frame counter, 8 bits of refresh rate in Hz, and a CRC-8 (polynomial 0x07). Both strips show the same code. A phone picture taken while the screen changed shows the old code in one strip and the new one in the other (a torn picture) or grey cells (a blended one); both are skipped.

The overlay writes `overlay.json` (layout version, screen size, Hz) and `frames.tsv` (counter, Unix time in ms, monotonic time in µs) for every frame, just before it is presented. The runner's launch time is turned into a counter with this log.

On Wayland it paces itself with the compositor's frame callbacks (`pre_present_notify`), so it draws once per refresh. In a private headless Sway it presented 240 of 240 frames, with 224 of 239 gaps between 15 and 17 ms (record, Part 2). It has not run on GNOME.

## 4. The phone app and its protocol

The laptop talks to the phone over `adb` only: no network, no open port.

| Step | Laptop | Phone |
| :-- | :-- | :-- |
| Start | `adb shell am start -n PKG/.MainActivity -a PKG.RECORD --es run_id <id> --el duration_ms <ms>` | Opens the camera if needed, starts a high-speed recording |
| Recording | polls `adb shell cat .../files/runs/<id>.status` every 100 ms, up to 6 s | appends `recording <unix ms>` |
| Done | polls up to 15 s for `done <bytes>`, then `adb pull .../files/runs/<id>.mp4` | appends `done <bytes>` or `error <text>` |
| Capabilities | `truth-rig probe` sends action `PKG.PROBE` and reads `.../files/probe.json` | writes every camera's high-speed sizes and rates; opens no camera, changes no setting |

`PKG` is the app id (`applicationId` in `android/flash-truth/app/build.gradle.kts`, also `APP_PACKAGE` in `session.rs`), and `...` is `/sdcard/Android/data/PKG`. The run id allows letters, digits, `-` and `_`, up to 120 characters; the duration is 200 to 60000 ms.

The app picks the highest constrained high-speed rate the back camera offers, at the largest size for that rate (Camera2 `SESSION_HIGH_SPEED`). It locks exposure and white balance while it records. It says so on screen when the best rate is under 120 fps ("low confidence"). Web sources say the A55's back camera offers 720p at up to 240 fps in this mode (record, Part 1: READ, not confirmed on the phone).

Plan B, if the app cannot get a high rate: `phone = "samsung"` in the plan. The runner presses volume down (`input keyevent KEYCODE_VOLUME_DOWN`) to start and stop Samsung's own camera, which must already be open in Slow motion, and pulls the newest file in `/sdcard/DCIM/Camera`.

## 5. The runner and the plan file

`truth-rig run --plan plan.toml --out SESSION [--serial SERIAL]` refuses a session folder that exists. For each repetition it runs every app once, in order, so the apps interleave and a slow drift in the machine does not land on one app.

```toml
reps = 10          # runs per app (default 10)
lead_ms = 800      # filming before the launch (default 800)
record_ms = 3000   # filming after the launch (default 3000)
between_ms = 1500  # pause after each run (default 1500)
phone = "app"      # "app" (default), "samsung" or "none"

[[app]]
name = "calc"
launch = ["spawn-at", "spawn", "--anchor", "center", "-s", "800", "500", "--", "gnome-calculator"]
after = ["spawn-at", "close", "--class", "org.gnome.Calculator"]   # optional

[[app]]
name = "edit"
launch = ["spawn-at", "spawn", "--anchor", "center", "-s", "800", "500", "--", "gnome-text-editor"]
after = ["spawn-at", "close", "--class", "org.gnome.TextEditor"]
```

Keep each window inside the stage (620 px tall at 1080p): a window that covers a strip leaves only the other strip to read, and one that covers both makes the clip unreadable. The launch commands are whatever you want graded. The class names above are the usual GNOME app ids; check them with `spawn-at query windows` if a close does nothing.

The session folder gets `plan.toml`, `runs.jsonl` (one line per run: run id `<app>-<rep>-<unix ms>`, the launch command and time, exit code, what the phone did), and per run a folder with the launch's stdout and stderr and `phone.mp4`.

## 6. The analysis

`truth-rig analyse-session --session SESSION --overlay-dir DIR` judges every clip of a session; `truth-rig analyse --clip ... --overlay-json ... --launch-counter N --out DIR` judges one.

1. Calibrate. Find the corner markers in the first 12 pictures (at least 3 of 4) and fit the map from screen pixels to phone pixels from their corners. The phone is on a tripod, so one map serves the whole clip. The mean error of the fit is reported (`residual_px`).
2. Read every picture's two strips. Clean: both read the same code, or one reads and the other is covered. Torn (the two disagree) and unreadable pictures are counted and skipped.
3. Group clean pictures by counter, one group per screen frame. The middle picture of each group is warped to a flat 480 px wide view of the stage, with brightness mapped so the strip's black cell is 0 and its white cell 255.
4. "Before" is the last screen frame at or before the launch; "final" is the last one in the clip. The last 3 screen frames must agree, or the verdict is `cannot_judge` ("film longer"). If final differs from before in under 0.2% of the stage, the verdict is `no_window`. Otherwise the pixels that changed between them give the window's box.
5. For every screen frame between them, a pixel is foreign when it differs by more than 40 levels from both before and final (after a 3x3 erosion, which drops lines one pixel wide). Foreign pixels outside the box, grown by 2% of the stage width, over 0.2% of the stage: `misplaced`. Foreign pixels inside the box over 5% of it: `content`.
6. Open animation: a frame with only `content` is fitted as the final window scaled about the box's centre (0.70 to 1.00) and faded over before. If that explains all but 5% of the box, the frame is labelled `opening` and not counted. `Options::allow_opening` turns this off.
7. Missing frames: screen frames between before and final that no clean picture saw. A clean verdict with any missing is marked `complete: false`, since a flash could hide there. Under 1.5 clean pictures per screen frame also earns a warning.

Verdicts: `flash`, `clean` (with `complete`), `no_window`, `cannot_judge`. Each judged clip gets, in `<run>/analysis/`: `verdict.json`, `screen-frames.tsv` (per screen frame: the pictures that saw it and both shares), the before and final views, and for up to 6 flashing frames the view and a marked copy (red: foreign outside the box; yellow: foreign inside).

The numbers (40 levels, 0.2%, 5%, 2%, 0.70) were set on synthetic clips only. They are the first thing to check on real clips (section 9).

## 7. Grading and truth labels

`truth-rig grade --session SESSION --records records.jsonl` reads each run's `verdict.json` and the flash watch's records (`~/.local/state/spawn-at/flash-watch/records.jsonl`, from draft pull request #113; only the fields `key`, `unix_ms`, `app` and `verdict` are read). A record belongs to a run when its time is 0 to 10 s after the run's launch; each record is used once.

| Truth | Watch | Outcome |
| :-- | :-- | :-- |
| flash | flash | true flash |
| flash | clean | miss (counted apart when the truth saw only `misplaced`: the watch compares pictures of the window, not its place, so it cannot see these) |
| clean | flash | false alarm |
| clean | clean | true clean |
| flash or clean | none, `cannot_judge`, `no_result` | no watch answer |
| anything else | any | no truth |

It writes `grade.md` (the table per app), `pairs.jsonl` and `truth_labels.jsonl`: one line per watch record with a usable truth, keyed by the record's `key`, with the truth, `complete`, the kinds and `labeller: "flash-truth-rig/1"`. How those labels reach the Firebase flash records (draft pull request #116) is the owner's choice (record, section "Needs the owner").

## 8. The tripod day: what the owner does

The phone is the Galaxy A55 (SM-A556E); the screen is the old laptop's. Commands run on the old laptop, in a checkout of this branch.

1. Phone: turn on USB debugging, connect the cable, accept the laptop's key. Keep it charging. Turn on Do Not Disturb.
2. Laptop: `adb devices -l` must list the phone. If another device is attached, use its serial with `--serial` below.
3. Build and install the app: `cd android/flash-truth && ./gradlew :app:assembleDebug`, then `adb -s SERIAL install -r app/build/outputs/apk/debug/app-debug.apk`. Open it once and allow the camera.
4. `cargo run --release -p spawn-at-verify --bin truth-rig -- probe --serial SERIAL > probe.json`. Look at `chosen` in it: the size and rate the app will use. 240 fps or more at 720p is the goal; 120 is usable; under 120 the app says "low confidence".
5. Screen: brightness to 100%, so the backlight does not flicker (many laptops dim with PWM, which a 240 fps camera sees as stripes). Turn off night light and automatic brightness for the session. These are your settings; put them back afterwards.
6. Start the overlay on the screen under test: `cargo run --release -p spawn-at-verify --features fixture --bin truth-overlay -- --log-dir OVERLAY`. Leave it running for the whole session. Stop it with Ctrl+C or by closing it.
7. Frame the phone: landscape, square to the screen, the whole screen and all 4 corner markers in the picture, about 80% of it, no glare on the screen. The app's preview shows a frame guide. Then do not touch the tripod.
8. Check the framing with one run: a plan with `reps = 1` and one app, then `truth-rig analyse-session`. The verdict must not be `cannot_judge`, `residual_px` should be under 2, and `phone_frames_per_screen_frame` should be about 4 at 240 fps on a 60 Hz screen. Look at `before-*.png` and `final-*.png`.
9. Turn the flash watch on if it is to be graded (`spawn-at flash-watch on`, from draft pull request #113; that build must be installed).
10. The session: `truth-rig run --plan plan.toml --out SESSION --serial SERIAL`. Do not use the screen while it runs.
11. Judge: `truth-rig analyse-session --session SESSION --overlay-dir OVERLAY`.
12. Grade: run `spawn-at flash-watch status` once (it joins finished checks into records), copy `~/.local/state/spawn-at/flash-watch/records.jsonl`, then `truth-rig grade --session SESSION --records records.jsonl`.
13. Keep `SESSION` and `OVERLAY`. Put the small files (`runs.jsonl`, `verdicts.jsonl`, `grade.md`, a few proof PNGs) in a new `docs/evidence/` run folder; the clips are too big for the repository.

If test windows open behind the overlay instead of over it, start the overlay with `--windowed 1920x1080` (or the screen's size) instead of full screen (GUESS: a focused full-screen window can stay above new windows on GNOME; not tried).

## 9. What is tested, and what is not

Tested (MEASURED, record Part 4 and 5): the frame code reads back at 3 screen sizes; marker detection and calibration on synthetic tripod views (4 of 4 markers, residual under 1.5 px); 10 analysis cases on synthetic clips (clean, misplaced, black and white blanks, no window, blended and torn pictures, missing frames, a clip that starts too late, proof files, open animation); 2 cases through real H.264 files made by ffmpeg (one clip, and a 6-run session graded end to end); the runner against a stand-in `adb` (3 cases).

Not tested: the phone, the app on a phone, the A55's real high-speed modes, a real camera's blur, rolling shutter, compression and exposure; the overlay on GNOME and on the old laptop's screen and refresh rate; the thresholds on real clips; the flash watch's real records.

Open questions:

- Does the A55 give 240 fps through Camera2 to a third-party app, or only to Samsung's camera? `probe` answers it.
- Does GNOME play its open animation for windows spawn-at places? The `opening` frames in `verdict.json` will show it.
- At 120 Hz a 240 fps phone sees each frame only twice, so blended pictures could leave frames missing. The `missing_count` says how often.
