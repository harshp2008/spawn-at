# FLASH-TRUTH-RIG-01: findings

Labels: MEASURED = run on this machine; READ = read from code, docs or the web (source named);
GUESS = reasoning, not tested.

## Running list

| Part | State |
| :-- | :-- |
| 1. What the Galaxy A55 allows (high-speed video) | done from the web; the phone was not connected (the app's `probe` checks it on the tripod day) |
| 2. Laptop side: overlay (markers, frame code, fps mark) and runner | done; overlay tested in headless Sway, runner against a stand-in adb |
| 3. Android app (Kotlin, Material 3 Expressive, green accent) | done; builds, 19 JVM tests pass; not run on a phone |
| 4. Analysis on the laptop (markers, warp, frame code, flash verdict, proof frames) | to do |
| 5. Grading the built-in flash watch against the truth | to do |
| Owner steps for the tripod day | to do |
| Docs, site page, PR, report | to do |

## Next steps

Part 4: the analysis.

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

## Bugs found in this run

1. Test-only: the stand-in adb's `ls` read the wrong argument, so the Samsung test timed out after
   10 s on the first try. Fixed before the commit.
2. App: `MediaRecorder(Context)` needs API 31 but minSdk was 29, so the app would have crashed on
   Android 10 and 11 (lint `NewApi`, 1 error). Fixed by minSdk 31 before the commit.
3. App, test-only: Robolectric cannot draw a `TextureView` ("Either hardware renderer ... or
   deferredUpdater: 0 is invalid"), so 3 of 4 screen tests failed. The screen got a `cameraView`
   switch that only the tests turn off.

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

## NEEDS_HARSH

None yet.
