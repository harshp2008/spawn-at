# FLASH-TRUTH-RIG-01: findings

Labels: MEASURED = run on this machine; READ = read from code, docs or the web (source named);
GUESS = reasoning, not tested.

## Running list

| Part | State |
| :-- | :-- |
| 1. What the Galaxy A55 allows (high-speed video) | done from the web; the phone was not connected (the app's `probe` checks it on the tripod day) |
| 2. Laptop side: overlay (markers, frame code, fps mark) and runner | done; overlay tested in headless Sway, runner against a stand-in adb |
| 3. Android app (Kotlin, Material 3 Expressive, green accent) | to do |
| 4. Analysis on the laptop (markers, warp, frame code, flash verdict, proof frames) | to do |
| 5. Grading the built-in flash watch against the truth | to do |
| Owner steps for the tripod day | to do |
| Docs, site page, PR, report | to do |

## Next steps

Part 3: the Android app.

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

## Bugs found in this run

1. Test-only: the stand-in adb's `ls` read the wrong argument, so the Samsung test timed out after
   10 s on the first try. Fixed before the commit.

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
