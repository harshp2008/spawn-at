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

Layout version 2 (2026-12-31; numbers for 1920x1080, from `truth-rig layout 1920 1080`). The top-left corner is kept plain, because windows flash there first:

- Three 6x6-cell corner markers (138 px, white quiet zone of 46 px): top-right, bottom-left and bottom-right. The top-left marker of version 1 was dropped.
- Two strips of 42 cells. The top one has 20 px cells and is right-aligned (x 792 to 1632); the bottom one has 32 px cells (x 288 to 1632). The bottom band also has a ladder of 8 cells, one lit per frame (counter mod 8), and the counter as text to the right of the ladder, for a person looking at a frame by eye.
- Everything else is the stage: plain mid-grey (`#5C6670`), the whole screen. Mid-grey, not black, so that a black and a white blank frame both differ from it.
- The analysis does not judge the masked parts: the three marker squares, the top strip, and one block round the bottom strip, ladder and text, each grown by 23 px. `Layout::masked` lists them. A test checks that the top-left quarter is plain at 4 screen sizes.

Each strip is the frame code: cell 0 black and cell 1 white (the brightness references), then 24 bits of frame counter, 8 bits of refresh rate in Hz, and a CRC-8 (polynomial 0x07). Both strips show the same code.

A planted test flash: write `FX FY FW FH N LX LY LW LH` (screen pixels) to `<log-dir>/plant`. The overlay then draws a test window at the first box for N frames, then at the second box, until the file changes or is removed. `frames.tsv` marks those frames (`plant` column: 1 flashing, 2 settled). It gives a flash with a known frame and place, for checking the analysis on real clips. An optional tenth word, `black` or `white`, draws the first box filled with that colour for the N frames instead of the test window; with both boxes the same, that is a blank frame at the window's own place, which must stay a `content` flash under the `own-place` opening rule (added 2026-12-31, FLASH-MATRIX-DETECTOR-01).

The overlay writes `overlay.json` (layout version, screen size, Hz) and `frames.tsv` (counter, Unix time in ms, monotonic time in µs, plant state) for every frame, just before it is presented. The runner's launch time is turned into a counter with this log. `analyse` refuses clips filmed with another layout version.

On Wayland it paces itself with the compositor's frame callbacks (`pre_present_notify`), so it draws once per refresh. In a private headless Sway it presented 240 of 240 frames, with 224 of 239 gaps between 15 and 17 ms (record flash-truth-rig-01, Part 2). On GNOME 50.1 on the old laptop the gaps were mostly 14 to 18 ms (record flash-truth-session-01). Pass `--hz 60` there: the monitor's rate was read as 0.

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

Plan B, if the app cannot get a high rate: `phone = "samsung"` in the plan. The runner presses volume down (`input keyevent KEYCODE_VOLUME_DOWN`) to start and stop Samsung's own camera, which must already be open in Slow motion, and pulls the newest file in `/sdcard/DCIM/Camera`. This is what the first filmed session used (1280x720, about 200 pictures per second). Before each start press it:

1. wakes the screen (`KEYCODE_WAKEUP`; a phone waiting on a tripod dims);
2. checks that Samsung's camera has the focus (`dumpsys window`); on another app, volume down only changes the volume;
3. checks that the camera is idle: a screen dump (`uiautomator dump` to `/data/local/tmp`, removed after) must show the "Start recording" button. The camera's voice commands started 3 recordings by themselves on 2026-12-31 after hearing "Record Video"; a press then stops that recording instead.

After the start press it waits up to 4 s for the camera's log to show `changeRecordingState : ... -> RECORDING` (`adb logcat -v epoch -s RecordingManager:I`) and records `recording_confirmed`. If any check fails, the app is not launched. After the stop press it waits until the new file's size holds, then pulls it.

`delete_phone_clips = true` deletes each clip from the phone after the pull, only when: the name is a camera video name (`YYYYMMDD_HHMMSS.mp4`) in `DCIM/Camera`, the file changed after the run started, and its sha256 on the phone equals the laptop copy's. Turn off the camera's voice commands for a session (Camera settings, Shooting methods), and put them back afterwards.

## 5. The runner and the plan file

`truth-rig run --plan plan.toml --out SESSION [--serial SERIAL]` refuses a session folder that exists. For each repetition it runs every app once, in order, so the apps interleave and a slow drift in the machine does not land on one app.

```toml
reps = 10          # runs per app (default 10)
lead_ms = 800      # filming before the launch (default 800; use 1600 with "samsung")
record_ms = 3000   # filming after the launch (default 3000)
between_ms = 1500  # pause after each run (default 1500)
phone = "app"      # "app" (default), "samsung" or "none"
delete_phone_clips = false  # "samsung" only: delete each checked clip from the phone

[[app]]
name = "calc"
launch = ["spawn-at", "spawn", "--anchor", "center", "-s", "800", "500", "--", "gnome-calculator"]
after = ["spawn-at", "close", "--class", "org.gnome.Calculator"]   # optional

[[app]]
name = "edit"
launch = ["spawn-at", "spawn", "--anchor", "center", "-s", "800", "500", "--", "gnome-text-editor"]
after = ["spawn-at", "close", "--class", "org.gnome.TextEditor"]
```

Keep each window off the markers and strips (section 3): a window that covers a strip leaves only the other strip to read, one that covers both makes the clip unreadable, and one that covers a marker weakens the tracking. With Samsung's camera, `lead_ms = 800` was too short: its recording starts up to about 0.3 s late, and 3 of 9 proof clips started after the launch. The launch commands are whatever you want graded. The class names above are the usual GNOME app ids; check them with `spawn-at query windows` if a close does nothing.

The session folder gets `plan.toml`, `runs.jsonl` (one line per run: run id `<app>-<rep>-<unix ms>`, the launch command and time, exit code, what the phone did), and per run a folder with the launch's stdout and stderr and `phone.mp4`.

## 6. The analysis

`truth-rig analyse-session --session SESSION --overlay-dir DIR` judges every clip of a session; `truth-rig analyse --clip ... --overlay-json ... --launch-counter N --out DIR` judges one. Both take `--luma`, `--shift-px N` and `--threshold N`.

1. Calibrate. Find the 3 corner markers in the first 12 pictures and fit the map from screen pixels to phone pixels from their corners. The mean error of the fit is reported (`residual_px`).
2. Follow the camera. A phone on a tripod still drifted 17 px in 3.8 s in the first check clip, so the markers are found again in every picture: 3 markers refit the map (`refit_frames`), 1 or 2 shift it by their mean offset (`shifted_frames`), none keeps the last map. `max_drift_px` is the largest corner move.
3. Read every picture's two strips. A strip reads when every data cell is clearly black or white and the CRC matches; failing that, flipping one of the 4 least certain cells is tried, and kept when exactly one flip passes the CRC (`decode_levels_soft`). The old laptop's panel leaves a cell grey for a frame after it turns black, so the lowest counter bit is often grey: without this, no even counter was ever read. Clean: both strips read the same code, or one reads (`one_strip_frames`). Torn: they read two counters. On this panel and camera both strips almost never read in the same picture, because the screen and the camera both scan from top to bottom.
4. Group pictures by counter, one group per screen frame, closed 12 pictures after its last one. A group is kept when it has support: 2 or more pictures, a two-strip read, or a neighbouring counter seen. A lone read with no support is dropped (`implausible_frames`): it is most likely a CRC false accept. A torn picture whose counters differ by 1 is kept for both frames, as a fallback when a frame has no clean picture (`torn_only_groups`). Every pixel of such a picture shows one of the two frames, so it can show a flash, but it never serves as before or final. The middle picture of each group is warped to a flat 480 px wide view of the whole screen, with brightness mapped so the strip's black cell is 0 and its white cell 255. Masked pixels are painted one colour and not judged.
5. "Before" is the last screen frame before the launch frame (not the launch frame itself); "final" is the last one in the clip. The camera sees the top of the screen about one frame ahead of the bottom, so a picture read only by its bottom strip can already show the next frame at the top. When "before" was the launch frame, 3 of 10 filmed planted flashes were missed because "before" already held the plant (FLASH-TRUTH-MISSED-PLANTS-01, fixed 2026-12-31). The last 3 screen frames must agree, or the verdict is `cannot_judge` ("film longer"). If final differs from before in under 0.2% of the judged pixels, the verdict is `no_window`. Otherwise the pixels that changed between them give the window's box.
6. For every screen frame between them, a pixel is foreign when it differs by more than 40 levels from both before and final (after a 3x3 erosion, which drops lines one pixel wide). Foreign pixels outside the box, grown by 2% of the stage width, over 0.2% of the judged pixels: `misplaced`. For this check the top half of the screen is judged on the group's middle picture whose top strip read the frame, and the bottom half on the one whose bottom strip read it, for the same reason as in step 5. Foreign pixels inside the box over 5% of it: `content`. Two options for real clips: `--luma` compares brightness only, which ignores the colour moire a close camera sees on the screen's pixel grid; `--shift-px N` counts a pixel as different only if it differs from every pixel within N stage pixels, which forgives a picture shifted by tracking error. The first session used `--luma --shift-px 1`.
7. Open animation: a frame with only `content` is fitted as the final window scaled and faded over before, about the box's centre (0.70 to 1.00) or about its bottom centre the way GNOME Shell 50.1 opens a window (width `0.01 + 0.99 p`, height `0.05 + 0.95 p`, opacity `p`, progress `p` from 0.20 to 1.00; `windowManager.js`, `_mapWindow`). A picture may hold two steps of the animation, and the previous frame's picture may add an after-image when that frame was not a flash. The pivot comes from the window's own connected area. A bottom-centre fit may not shrink by more than 0.05 from an earlier one. If the fit explains all but 5% of the box, the frame is labelled `opening` (with `opening_model`) and not counted. Pixels outside the box are never part of the animation: a window shown elsewhere first stays `misplaced`. `Options::allow_opening` turns this off. Added 2026-12-31 (`7a337fd`): before, only the centre model existed, and Chrome's open animation was called a `content` flash. Third model, `own-place` (the owner's rule of 2026-12-31, `94ff710`): when neither scaling fits, a content-only frame is still `opening` if every foreign pixel of the box lies between "before" and "final" (within the threshold): the window at full size at its own place, fading in or partly drawn (VS Code's empty first frame). A black or white blank does not fit unless the final window is that dark or light there. `--no-own-place` turns it off.
8. Missing frames: screen frames between before and final that no clean picture saw (frames seen only in torn pictures count as missing). A clean verdict with any missing is marked `complete: false`, since a flash could hide there. Under 1.5 clean pictures per screen frame also earns a warning.

Verdicts: `flash`, `clean` (with `complete`), `no_window`, `cannot_judge`. Each judged clip gets, in `<run>/analysis/`: `verdict.json`, `screen-frames.tsv` (per screen frame: the pictures that saw it and both shares), the before and final views, and for up to 6 flashing frames the view and a marked copy (red: foreign outside the box; yellow: foreign inside).

The numbers (40 levels, 0.2%, 5%, 2%, 0.70) were set on synthetic clips. On real clips they were checked with planted flashes and clean controls only (record flash-truth-session-01), not with real app windows.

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
7. Frame the phone: landscape, square to the screen, the whole screen and all 3 corner markers in the picture, about 80% of it, no glare on the screen. The app's preview shows a frame guide. Then do not touch the tripod. Turn off notification banners on the laptop (`gsettings set org.gnome.desktop.notifications show-banners false`, and back to `true` after): GNOME keeps a banner up while nobody touches the laptop, and one covered the top strip in the first check clip.
8. Check the framing with one run: a plan with `reps = 1` and one app, then `truth-rig analyse-session`. The verdict must not be `cannot_judge`, `residual_px` should be under 2, and `phone_frames_per_screen_frame` should be about 4 at 240 fps on a 60 Hz screen. Look at `before-*.png` and `final-*.png`. Better still, add two planted apps (section 3): one with N = 1 must give `flash` at the planted counter, one with N = 0 must give `clean`.
9. Turn the flash watch on if it is to be graded (`spawn-at flash-watch on`, from draft pull request #113; that build must be installed).
10. The session: `truth-rig run --plan plan.toml --out SESSION --serial SERIAL`. Do not use the screen while it runs.
11. Judge: `truth-rig analyse-session --session SESSION --overlay-dir OVERLAY`.
12. Grade: run `spawn-at flash-watch status` once (it joins finished checks into records), copy `~/.local/state/spawn-at/flash-watch/records.jsonl`, then `truth-rig grade --session SESSION --records records.jsonl`.
13. Keep `SESSION` and `OVERLAY`. Put the small files (`runs.jsonl`, `verdicts.jsonl`, `grade.md`, a few proof PNGs) in a new `docs/evidence/` run folder; the clips are too big for the repository.

If test windows open behind the overlay instead of over it, start the overlay with `--windowed 1920x1080` (or the screen's size) instead of full screen (GUESS: a focused full-screen window can stay above new windows on GNOME; not tried).

### 8a. The next tripod session: planted flashes first (written 2026-12-31)

Nothing the rig says about a real app counts until every planted flash in the same session is found. The first filmed session found 7 of 10, and the cause (the "before" picture already held the plant) was fixed in FLASH-TRUTH-MISSED-PLANTS-01. This is the plan for the next session with Samsung's own camera (Plan B), the setup that worked.

What the owner does (about 10 minutes, then hands off):

1. Phone on the tripod, landscape, square to the old laptop's screen, close enough that the whole screen fills most of the picture with all 3 corner markers in view (the first session: about 1100 of 1280 phone pixels across). Plug it into the charger. Turn on Do Not Disturb.
2. Wi-Fi adb: phone and laptop on the same Wi-Fi, Developer options, Wireless debugging on. On the laptop, `adb connect 192.168.1.3:5555` (the phone's address may change; Wireless debugging shows it) and check `adb devices -l` lists it.
3. On the phone, open Samsung Camera and pick Slow motion (not Super slow-mo). In Camera settings, Shooting methods, turn Voice commands off (they started 3 recordings by themselves in the first session). Leave the camera open.
4. On the laptop: screen brightness 100%, night light off, notification banners off (`gsettings set org.gnome.desktop.notifications show-banners false`), no other windows over the screen, no other queue run measuring.
5. Tell Claude "tripod ready". Do not touch the laptop or the phone until it says it has finished (about 45 minutes of filming, then about an hour of analysis that needs nothing from you).
6. Afterwards: Voice commands back on, Do Not Disturb off, banners back on if you want them.

What the run does (Claude, unattended):

1. One check clip with a planted 1-frame flash: it must be found at the planted counter, with the 3 markers found and a fit residual under 2 phone pixels. If not, stop and say why.
2. The session (plan like `docs/evidence/flash-truth-missed-plants-01/data/round3/plan.toml`, with `reps = 10`): planted 1-frame flashes 20 (10 at 0,0, 10 at 1250,540) and planted 2-frame flashes 20 (the same split), 10 clean plants, and 10 each of Chrome cold, Chrome warm, VS Code and GNOME Calculator through spawn-at. About 140 clips; each clip is checked, pulled, compared by sha256 and deleted from the phone.
3. `truth-rig analyse-session --luma --shift-px 1`. Target: 40 of 40 planted flashes found (each at its planted counter or the next), 10 of 10 clean plants clean. Only if both hold are the real-app verdicts reported as results; otherwise the misses are looked into first, as in FLASH-TRUTH-MISSED-PLANTS-01.

## 9. What is tested, and what is not

Tested (MEASURED, record Part 4 and 5): the frame code reads back at 3 screen sizes; marker detection and calibration on synthetic tripod views (4 of 4 markers, residual under 1.5 px); 10 analysis cases on synthetic clips (clean, misplaced, black and white blanks, no window, blended and torn pictures, missing frames, a clip that starts too late, proof files, open animation); 2 cases through real H.264 files made by ffmpeg (one clip, and a 6-run session graded end to end); the runner against a stand-in `adb` (3 cases).

Not tested: the phone, the app on a phone, the A55's real high-speed modes, a real camera's blur, rolling shutter, compression and exposure; the overlay on GNOME and on the old laptop's screen and refresh rate; the thresholds on real clips; the flash watch's real records.

Open questions:

- Does the A55 give 240 fps through Camera2 to a third-party app, or only to Samsung's camera? `probe` answers it.
- Does GNOME play its open animation for windows spawn-at places? The `opening` frames in `verdict.json` will show it. Answered 2026-12-31: yes, on GNOME Shell 50.1, Chrome grows from its bottom centre over about 3 filmed frames (FLASH-TRUTH-MISSED-PLANTS-01).
- At 120 Hz a 240 fps phone sees each frame only twice, so blended pictures could leave frames missing. The `missing_count` says how often.
