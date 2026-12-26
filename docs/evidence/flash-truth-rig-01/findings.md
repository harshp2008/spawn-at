# FLASH-TRUTH-RIG-01: findings

Labels: MEASURED = run on this machine; READ = read from code, docs or the web (source named);
GUESS = reasoning, not tested.

## Running list

| Part | State |
| :-- | :-- |
| 1. What the Galaxy A55 allows (high-speed video) | done from the web; the phone was not connected (the app's `probe` checks it on the tripod day) |
| 2. Laptop side: overlay (markers, frame code, fps mark) and runner | done; overlay tested in headless Sway, runner against a stand-in adb |
| 3. Android app (Kotlin, Material 3 Expressive, green accent) | done; builds, 19 JVM tests pass; not run on a phone |
| 4. Analysis on the laptop (markers, warp, frame code, flash verdict, proof frames) | done on synthetic clips; 10 cases plus 2 through `ffmpeg` pass |
| 5. Grading the built-in flash watch against the truth | done; tested on made-up records only, since no real truth exists yet |
| Owner steps for the tripod day | done: `docs/DESIGN_FLASH_TRUTH_RIG.md`, section 8 |
| Docs, site page, PR, report | done (see the final report) |

## Next steps

The tripod day (NEEDS_HARSH 1): probe the phone, frame it, one check run, then a session of
10 runs per app. Then tune the thresholds on the real clips and grade the flash watch.

## Part 1: what the Galaxy A55 allows

### What was checked on the phone

Nothing. MEASURED at 05:28 IST: on the old laptop (`harsh-patel-asus-vivobook`),
`~/Android/Sdk/platform-tools/adb devices -l` listed no device and `lsusb` showed no Samsung device.
On this laptop `adb devices -l` listed one Samsung device, but it is a tablet (`model:SM_X616B`,
`product:gts9fepins`), not the A55. The tablet was not queried further and nothing was installed on
it, because the run was told to use only the A55, and only read-only.

### What the web says (READ, not confirmed on the phone)

- Samsung's own camera app records slow motion at 240 fps at HD (720p) on the A55. Source: the
  spec listings on [phonemore.com](https://www.phonemore.com/specs/samsung/galaxy-a55/sm-a556eds-256gb/)
  and Samsung's product pages (for example
  [samsung.com/in](https://www.samsung.com/in/multistore/icsi/feature.SM-A556EZKGINS)).
- One developer's notes say the A55's back camera (camera 0) declares the Camera2 capability
  `CONSTRAINED_HIGH_SPEED_VIDEO` with 720p up to 240 fps, and the front cameras declare none.
  Source: [BeyGram issue #234](https://github.com/Beykus-Y/BeyGram/issues/234). This is one
  secondhand report.
- Users report that Samsung keeps some video modes (1080p at 120 or 240 fps, 4K60) for its own camera
  app. Sources: [Samsung Members](https://r2.community.samsung.com/t5/Questions/Key-feedback-regarding-the-Galaxy-A55-and-its-omissions/m-p/22900376),
  [Samsung developer forum](https://forum.developer.samsung.com/t/recording-video-at-120fps-using-a-third-party-app-seems-not-possible-o/28043/2).

### What this means for the rig

GUESS, to be checked with the app's `probe` command on the tripod day: a third-party app can most
likely record 720p at 120 or 240 fps through a constrained high-speed session on the back camera.
720p is enough: the analysis warps the screen to 480x270 by default and reads frame-code cells that
are 1/64 of the screen wide.

The app therefore has two record paths, and the `probe` command decides which one to use:

1. Plan A, the app records. Camera2 `createConstrainedHighSpeedCaptureSession` with the highest
   fps from `getHighSpeedVideoFpsRanges()` at a size of at least 1280x720, into `MediaRecorder`.
   If the phone declares no high-speed size, the app falls back to a normal session at the highest
   AE fps range (likely 60 fps). 60 fps is enough to see a one-screen-frame flash only when the
   phone frame lines up with the screen frame, so a 60 fps clip is marked "low confidence".
2. Plan B, Samsung's own camera in slow motion over ADB: Harsh puts the camera in Slow motion once,
   the runner presses the shutter with `adb shell input keyevent KEYCODE_VOLUME_DOWN` (Samsung's
   camera takes the volume key as the shutter by default; READ from Samsung's camera settings
   "Shooting methods", not tried on this phone), and pulls the newest file from `DCIM/Camera`.
   Written as a runner option; it changes no phone setting by itself.

## Part 2: the overlay and the runner

Code: `crates/spawn-at-verify/src/truth/` (`code.rs`, `layout.rs`, `markers.rs`, `render.rs`,
`image.rs`, `session.rs`), binaries `truth-overlay` (needs the `fixture` feature, for winit and
softbuffer) and `truth-rig`. Commit `a6dd4dc`.

What the overlay shows (`data/overlay-sway-1920x1080.png`): a dark slate stage, a white square in
each corner with a 6x6 marker, a frame-code strip at the top and one at the bottom (42 cells: black
reference, white reference, 24 counter bits, 8 refresh-rate bits, CRC-8), an 8-cell phase ladder
(one green cell, counter mod 8) and the text `#<counter>  <hz> Hz`. Test windows should open in the
stage, y 230 to 850 at 1920x1080.

MEASURED, private headless Sway 1.9 (pixman renderer, 1920x1080, not the live session; script
`data/overlay-sway.sh.txt`, output `data/overlay-sway-run.txt`): 240 of 240 frames logged and the
overlay exited 0. The first frame was drawn at 800x600, before Sway made the window full screen;
frames 1 to 239 were 1920x1080. Gaps between frames: 224 of 239 were 15 to 17 ms, 2 were 34 and
36 ms (a skipped refresh), 2 were 5 ms. Headless Sway reports refresh rate 0, so the code carried
`0 Hz`; the analysis then takes the rate from `frames.tsv`.

Not run: the overlay on GNOME (live or private Shell), so it is not known whether GNOME keeps the
full-screen overlay below a newly opened window, or how evenly it paces frames there.

The runner, `truth-rig run --plan plan.toml --out <session>`: tested only against a stand-in adb
(`tests/truth_session_test.rs`, 3 tests, all pass): app mode records, launches and pulls 4 of 4
clips, a phone error stops the launch, and Samsung mode presses the volume key twice and pulls only
the new file.

## Part 3: the Android app

Code: `android/flash-truth/` (commit `f032681`), package `dev.harshp.flashtruth`, minSdk 31,
targetSdk 36, compileSdk 37.1, AGP 9.3.3, Kotlin 2.2.21, Compose BOM 2026.12.00 (material3 1.5.0,
the first stable release with Material 3 Expressive; READ: the
[Compose Material 3 release page](https://developer.android.com/jetpack/androidx/releases/compose-material3)
lists 1.5.0 as stable, newest alpha 1.6.0-alpha03).

What it does:

- `adb shell am start -n dev.harshp.flashtruth/.MainActivity -a dev.harshp.flashtruth.RECORD --es run_id <id> --el duration_ms <ms>`
  films one clip into `Android/data/dev.harshp.flashtruth/files/runs/<id>.mp4` and writes
  `recording`, then `done <bytes>` or `error <text>`, into `<id>.status`. A cold start queues the
  run until the camera session is ready. A second run while one records gets `error busy`.
- `-a dev.harshp.flashtruth.PROBE` writes `files/probe.json`: every camera's high-speed sizes and
  fps, AE fps ranges, recorder sizes, hardware level, and the mode it picked. It opens no camera
  and changes no setting.
- Mode choice (`ModePlanner`): a fixed high-speed range with a short side of at least 720 px,
  highest fps first, back camera first; otherwise a normal session at up to 1920x1080 and the
  highest fixed AE range up to 60 fps. Under 120 fps the screen shows a warning and the laptop marks
  the clip low confidence.
- The session is opened once with a persistent recorder surface, so a run only prepares a new
  MediaRecorder. Auto exposure and white balance are locked while a clip records, so the screen's
  brightness in the clip changes only when the screen does.

Where processing happens: on the laptop. The phone only films and names the clip. Reasons: the
analysis needs the overlay's frame log and the runner's launch times, which are on the laptop; it is
Rust code tested with the rest of `spawn-at-verify`; and a phone recording at 240 fps should not be
busy decoding at the same time. Undo: none needed; a phone-side pass could be added later.

Where the app lives: in this repository, `android/flash-truth/`, not a new repository. The runner
(`session.rs`) and the app share a protocol (action names, extras, status lines, paths), and one
pull request keeps both sides in step. Undo: `git mv android/flash-truth` into a new repository and
leave a README pointer. The project rule "committed tooling is Rust" names no exception for an
Android app; it is listed under NEEDS_HARSH.

MEASURED (`./gradlew --offline testDebugUnitTest lintDebug assembleDebug`, JDK 21): BUILD
SUCCESSFUL; 19 of 19 JVM tests pass (Commands 5, ModePlanner 6, Status 3, Screen 5); lint 0 errors,
2 warnings (targetSdk 36 is not the newest, 37; the landscape lock is ignored on large screens from
Android 16). The debug APK is 32,823,756 bytes (after minSdk 31). The screen tests render the panel under Robolectric
(Android 15 runtime, 891x411 dp landscape); their PNGs are in `data/app-screens/`.

Not run: the app on any phone or emulator (no emulator image is installed, and the A55 was not
connected). Nothing of `Recorder.kt` (Camera2, MediaRecorder) has run. Whether adb can read
`Android/data/dev.harshp.flashtruth/files` on the A55 is not checked (READ: the shell user usually
can on Android 11 to 14; if not, the debug build allows `adb shell run-as dev.harshp.flashtruth`).

### Material 3 Expressive: what was followed and every deviation

Followed: `MaterialExpressiveTheme` with `MotionScheme.expressive()`; every colour from a colour
role (no raw colours in the screen except the scheme); the M3 type scale (`headlineSmall`,
`titleMedium`, `bodyMedium`, `bodySmall`, `titleSmall`); shape tokens (`extraLarge` for the preview,
`large` for cards and the list); 4 dp grid spacing (8 and 16 dp); expressive buttons with shape
morphing (`ButtonDefaults.shapes()`); the expressive `LinearWavyProgressIndicator` for a recording;
`ListItem` for runs; a dark and a light scheme following the system.

Deviations, with reasons:

1. The brand colour is UScreen Pro's green (#34D399 dark primary, #047857 light primary, its
   containers and green-tinted surfaces, copied from `UScreen/android/.../ui/Theme.kt`) instead of
   the baseline purple or dynamic colour. Harsh's rule asks for this. Dynamic colour is off.
2. No top app bar. The phone sits on a tripod in landscape and the preview needs the height; the
   app's name is a `headlineSmall` heading in the side panel.
3. Two buttons in a row instead of the `ButtonGroup` component: material3 1.5.0's `ButtonGroup`
   is built around an overflow menu, which two always-visible actions do not need. Both buttons use
   the expressive shapes.
4. The activity asks for `sensorLandscape`. Android 16 ignores that on large screens, so the layout
   stacks the panel under the preview when the window is taller than wide.
5. Default `Typography()` and `Shapes()`: Expressive keeps the baseline type scale, and the
   emphasised styles were not needed.
6. Not checked on a device: touch target sizes, TalkBack labels beyond the preview's content
   description, and how the wavy indicator moves.

## Part 4: the analysis (markers, warp, frame code, verdict, proof)

What it does is in `docs/DESIGN_FLASH_TRUTH_RIG.md`, section 6. The code is `src/truth/analyse.rs`,
`homography.rs`, `markers.rs` (finding), `video.rs` and `synth.rs` in `crates/spawn-at-verify`.

Without the phone, the stand-in is `truth::synth`: it draws the overlay and a window, then
"films" it through a tilted, keystoned view (the screen fills about 80% of the picture), with
noise of plus or minus 6 levels per channel, 3 or 4 pictures per screen frame, and on request
blended pictures (half of the next frame) and torn ones (top half one frame, bottom half the next).
Each clip knows which screen frames flashed. A screen recording would not have served: it has no
perspective, no noise and no torn pictures, and it cannot show a flash on demand.

**Tests (MEASURED).** `cargo test --locked -p spawn-at-verify --features tui,fixture`: 682 passed,
0 failed, 7 ignored (was 639 and 5 on `main`). The new ones:

| Test | What it checks | Result |
| :-- | :-- | :-- |
| `truth_analyse_test`, calibration | 4 of 4 markers found, residual under 1.5 phone px, fitted map within 1.5 px of the true one at 5 points | pass |
| clean | `clean`, complete, 60 Hz read from the code, 3.0 pictures per screen frame, window box within 1% of the real one | pass |
| misplaced (1 frame) | `flash`, kind includes `misplaced`, the flash counter is the true one | pass |
| black and white blanks (2 frames each) | `flash`, kind `content`, the true counters | 2 of 2 pass |
| no window | `no_window` | pass |
| blended and torn pictures | clean stays clean, the misplaced flash is still found with the right counter | pass |
| 1 picture per screen frame, every 4th torn | `clean` but `complete: false`, missing frames counted, "under 2" warning | pass |
| clip starts after the launch | `cannot_judge` | pass |
| proof files | the flash frame, its marked copy, `verdict.json` and `screen-frames.tsv` are written; the JSON reads back | pass |
| open animation (5 frames growing from 85% and fading in) | `clean`, 3 frames labelled `opening`; with `allow_opening` off, the same 3 are `content` flashes | pass |
| `truth_e2e_test` (ignored by default, needs `ffmpeg`), run with `--ignored` | a misplaced clip written as H.264 at 240 fps by `ffmpeg` and read back: 640x360, 240 fps, every picture read, the right flash counter | pass |
| `truth_e2e_test`, session | 6 runs of 2 apps through `analyse_session` from files: verdicts clean, clean, flash, clean, clean, flash as made; then graded | pass |

The analysis tests took 18 to 43 s in the debug build across the runs of this session, because the synthetic clips are drawn pixel by
pixel; in `--release` the 9 analysis tests took 3.4 s.

**CLI smoke run (MEASURED).** `truth-rig synth --rough` then `truth-rig analyse` on 3 clips of 52
pictures at 240 fps: misplaced gave `flash` at counter 5006 (the truth), white blank gave `flash`
(`content`) at 5006, clean gave `clean, every screen frame seen`. 3 of 3 right. The proof frames of
the misplaced clip are in `data/synthetic/` (re-saved compressed with `ffmpeg`; the rig writes PNGs
without compression, about 230 KB each).

**What this does not show (not run).** Everything about a real camera: motion blur, the rolling
shutter of a real sensor, H.264 at the phone's bit rate, auto exposure (the app locks it), the
screen's backlight flicker, glare, and the markers under room light. The thresholds (40 levels,
0.2% of the stage, 5% of the box, 2% margin) were set on synthetic clips only.

## Part 5: grading the flash watch against the truth

`truth-rig grade` (`src/truth/grade.rs`) joins `runs.jsonl` and each run's `verdict.json` with the
flash watch's `records.jsonl` (draft pull request #113, not merged). It reads only `key`,
`unix_ms`, `app` and `verdict`, checked against `struct Record` in
`crates/spawn-at-core/src/flash_watch.rs` on `origin/feat/flash-diagnostics` (READ). A record
belongs to a run when its time is 0 to 10 s after the launch; each record is used once.

Outputs: `grade.md` (per app: true flashes, false alarms, misses, misses where the truth saw only a
misplaced window, true cleans, cleans with an incomplete truth, no truth, no watch answer),
`pairs.jsonl` and `truth_labels.jsonl` (one line per watch record with a usable truth, keyed by the
record's `key`).

The watch compares pictures of the window itself (READ: `docs-site/src/content/docs/flash-watch.md`
on that branch), so it cannot see a window drawn at the wrong place. Misses of that kind are counted
apart so that they are not read as watch bugs.

**Tests (MEASURED).** 3 unit tests in `truth::grade` (matching by time, each record used once, an
early record matching nothing, a run that never launched; `cannot_judge` from the watch is "no watch
answer", not a miss; a misplaced-only miss is counted apart) and the session test above: calc 3 runs
(1 true flash, 1 false alarm, 1 true clean), edit 3 runs (1 miss, 2 true clean), as made.

**Feeding back into the detector and the Firebase records: not done.** No real truth exists yet,
so there is nothing to tune the watch with. `truth_labels.jsonl` is the hand-off: keyed by the
record key that both the local records and the Firebase records carry. Whether and how labels are
uploaded is the owner's call (NEEDS_HARSH 3).

## Bugs found in this run

1. Test-only: the stand-in adb's `ls` read the wrong argument, so the Samsung test timed out after
   10 s on the first try. Fixed before the commit.
2. App: `MediaRecorder(Context)` needs API 31 but minSdk was 29, so the app would have crashed on
   Android 10 and 11 (lint `NewApi`, 1 error). Fixed by minSdk 31 before the commit.
3. App, test-only: Robolectric cannot draw a `TextureView` ("Either hardware renderer ... or
   deferredUpdater: 0 is invalid"), so 3 of 4 screen tests failed. The screen got a `cameraView`
   switch that only the tests turn off.
4. Analysis, design: GNOME's open animation (grow and fade in at the final place) would have been
   called a `content` flash, since such frames differ from both before and final. Found by reading,
   before any real clip. Fixed with the `opening` fit (section 6.6 of the design); tested on a
   synthetic animation only. Whether GNOME plays that animation for spawn-at's windows is unknown.
5. Test-only: two test expectations were wrong at first. A misplaced window that overlaps its
   final box also counts as `content` (the test now checks that `misplaced` is among the kinds), and
   the faintest frames of a fade (about 24 levels from the background) are under the threshold, so
   only 3 of 5 animation frames are flagged at all.
6. CLI: `truth-rig analyse` printed `complete: false` for a flash, where the field means nothing.
   Fixed: it is printed only for a clean verdict.
7. Open, minor: the proof PNGs are written without compression (about 230 KB for a 480x160 view).
   Undo or fix: a deflate encoder in `image.rs`, or re-save them with `ffmpeg` as done for `data/`.
8. Open, docs: the TEST_LOG number 6.56 is used by two open branches (`feat/flash-diagnostics` and
   `exp/x11-longhold-crash-04`). Not changed here; this run takes 6.59, the first free number.
9. Build, CI: `truth-rig` did not compile for Windows, because the `spawn-at-verify` library is
   `#![cfg(unix)]` and is empty there. Found by reading the `check-other-os` job of CI after the
   pull request was opened, and reproduced here with `cargo check --workspace --target
   x86_64-pc-windows-gnu` (errors "cannot find `truth` in `spawn_at_verify`"). Fixed as `spawn-at-verify` does it: the
   commands moved to `src/bin/truth-rig/cli.rs` behind `cfg(unix)`, and off unix `main` only says it
   needs unix. After: the Windows and both macOS checks pass (MEASURED).

## Choices made (and how to undo each)

1. All laptop code is Rust inside `spawn-at-verify` (module `truth`, two binaries), not a new crate:
   the project's rules keep committed tooling in Rust, and the crate already has winit and
   softbuffer for the fixture. Undo: revert the `feat(verify)` commits of this branch.
2. No OpenCV. The analysis needs marker finding, a homography and pixel sampling, which take a few
   hundred lines of Rust. The `opencv` Rust crate needs libclang and the system OpenCV headers on
   every CI runner, and Python OpenCV is ruled out by the no-Python rule. Undo: add the `opencv`
   crate behind a feature and swap `markers.rs` for `cv::aruco`.
3. Own marker codes instead of the ArUco dictionary, so no table had to be copied; a test checks
   that the 4 codes differ in at least 6 of 16 cells in every rotation. Undo: replace
   `MARKER_CODES` with ArUco DICT_4X4_50 ids 0 to 3.
4. The overlay is an ordinary full-screen window behind the test window, not an always-on-top
   layer (a Wayland client cannot ask for that). The markers and strips sit in bands at the top and
   bottom, so a test window in the stage never covers them. Undo: none needed; a window taller than
   the stage covers a strip and the analysis then reads the other one.
5. The phone protocol is files plus adb (`am start` with the run id, a status file, `adb pull`),
   not a network socket, so it needs no Wi-Fi pairing and no open port. Undo: add a socket listener
   in the app and a client in `session.rs`.
6. The stage is mid-grey (`#5C6670`), not dark, so a black and a white blank frame both differ
   from it by more than the threshold. Undo: `BACKGROUND` in `render.rs` (and re-run the tests).
7. The open animation is not counted as a flash by default (`Options::allow_opening`). Undo: set it
   to `false` in `Options::default()`.
8. The analysis runs on the laptop, not the phone: the phone only records. The laptop has the CPU,
   the code is shared with the tests, and the clip is kept as evidence. Undo: none needed; the app
   could later do the strip reading if clips grow too big to pull.
9. Synthetic clips, not a screen recording, as the stand-in for the phone (reasons in Part 4).
10. The 2 `ffmpeg` tests are ignored by default, so CI does not need `ffmpeg`. Undo: remove the
    `#[ignore]` and install `ffmpeg` in `ci.yml`.
11. The design doc writes the app id as `PKG`: the site's mirror refuses pages that contain the
    owner's name, and the id `dev.harshp.flashtruth` does. Undo: rename the app id (it is in
    `android/flash-truth/app/build.gradle.kts`, `AndroidManifest.xml` and `APP_PACKAGE` in
    `session.rs`).
12. Parts 4 and 5 went into one commit with the CLI, since they share `truth-rig` and the
    end-to-end test; two smaller commits followed (the open animation, misplaced-only misses).

## NEEDS_HARSH

Everything below waits for the owner; nothing else depends on it.

1. The tripod day: the steps are in `docs/DESIGN_FLASH_TRUTH_RIG.md`, section 8. Until then the
   phone is untouched; nothing in this run read from it or changed its settings.
2. The phone app is Kotlin in `android/flash-truth/`, an exception to "committed tooling is Rust"
   (an Android app cannot be Rust without a much bigger toolchain). Keep it here, or move it to its
   own repository?
3. Truth labels and Firebase: should `truth_labels.jsonl` be uploaded into the Firebase flash
   records (draft pull request #116), as a field keyed by the record key? That sends data to a
   service, so it was not built.
4. The flash watch (draft pull request #113) is not merged, so grading needs a build from that
   branch installed on the old laptop for the session.
5. Only the main laptop's tablet (SM-X616B) was attached during this run; it was not used. Say if
   the app may be tried on it as a stand-in camera (it is not the A55, so its numbers would not
   count).

## Not run

- Anything on the Galaxy A55: it was not connected (Part 1). The owner sets up the tripod first.
- The app on any phone; its camera code ran only as JVM tests with Robolectric.
- The overlay on GNOME (it ran only in a private headless Sway) and on the old laptop's screen.
- Real phone clips through the analysis; the thresholds on real clips.
- The flash watch's real records (its branch is not merged), and any upload to Firebase.
- Nothing on a second machine.
- X11, XWayland, other GNOME versions, macOS, Windows: the rig is for GNOME Wayland only.
- Checks that did run at the end: `cargo xtask docs-site --require-full-history` (exit 0, 1272 HTML
  files, no broken internal link), `fmt`, `clippy`, every test suite named in Part 4.

## Not sure

- Whether the A55 gives 240 fps through Camera2 to a third-party app (READ: one GitHub issue says
  720p up to 240 on camera 0; not confirmed).
- Whether GNOME plays its open animation for windows spawn-at places, and whether the `opening`
  fit matches the real animation's curve (it was tested on a linear grow-and-fade only).
- Whether new windows open above the full-screen overlay on GNOME (GUESS: a focused full-screen
  window can stay on top; `--windowed` is the fallback).
- Whether 6-pixel strip cells (the 640x360 test size) survive real H.264 compression; at 1280x720
  they are about 12 pixels.

## Corrections

- 2026-12-26: the module doc of `src/truth/render.rs` said "a dark stage" after the stage colour
  was changed to mid-grey in commit `71250fb`. Fixed in the docs commit of Part 4 and 5.

End: 06:50 IST, 2026-12-26 (after the last check; the pull request and the report followed).
