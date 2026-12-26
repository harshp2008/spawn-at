# FLASH-TRUTH-RIG-01: a phone slow-motion camera rig that says for sure whether a window flashed

Read `findings.md` first.

| Item | Value |
| :-- | :-- |
| When | 2026-12-26, 05:25 to 06:50 IST |
| Model | Claude Opus 5.5, unattended queue run `flash-truth-rig`, attempt 1 |
| Branch | `feat/flash-truth-rig`, from `origin/main` `b6dd398` |
| Machine | `harsh`: HP Laptop 15-fd1xxx, Intel Core Ultra 7 155H, 16 cores, 22 threads, 22 GiB RAM |
| System | Ubuntu 24.04.5 LTS, GNOME Shell 46.0 (Wayland), kernel 7.0.0-56-generic |
| Tools | rustc 1.98.1, cargo 1.98.1, ffmpeg 6.1.1, adb 1.0.41 (34.0.4-debian), Gradle 9.5.1, OpenJDK 25.0.5.1 and 21, OpenCV 4.6.0 (system, not used, see findings) |
| Load | 2.97 (1 min) and 13 `claude` processes at the start; 2.61 and 12 at 06:38; 5.71 at 06:44 |

The phone under test (Galaxy A55, SM-A556E) and the screen under test belong to the old laptop. The
phone was not connected to either laptop during this run, so nothing here ran on it.

| File | What it holds |
| :-- | :-- |
| `findings.md` | what was built and tested, choices and their undo, bugs, NEEDS_HARSH, what was not run |
| `data/overlay-sway-*` | the overlay in a private headless Sway: a screenshot, the frame log summary and the script used |
| `data/app-screens/` | the phone app's screen in 5 states, drawn by the JVM screen tests (not a phone) |
| `data/synthetic/` | one synthetic misplaced clip: `truth.json` (what was drawn), `verdict.json` (what the analysis said) and the before, final, flash and marked-flash views (re-saved compressed) |

Design and the owner's steps for the tripod day: `docs/DESIGN_FLASH_TRUTH_RIG.md`. Site page: 6.59.
