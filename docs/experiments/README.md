# Experiment records

One file per experiment the owner asked to have recorded here. Measured runs also keep their data in
`docs/evidence/` (list: `docs/evidence/INDEX.md`) and a numbered entry in `docs/TEST_LOG.md`.

| Record | Machine | State |
| :-- | :-- | :-- |
| `2026-12-21-x11-blank-frame-rootcause.md` | main | done |
| `2026-12-21-x11-xwatch-helper-progress.md` | main | done, failed its rule |
| `2026-12-21-x11-xwatch-helper-02-progress.md` | main | log of round 2 |
| `2026-12-21-x11-xwatch-helper-02.md` | main | stopped by two Shell crashes |
| `2026-12-23-x11-xwatch-helper-02b-old-laptop.md` | OLD-LAPTOP | stopped by a private Shell crash in the last step |
| `2026-12-23-x11-marker-03.md` | OLD-LAPTOP | done, passed its rule; built behind an off-by-default setting |
| `2026-12-25-x11-longhold-crash-04.md` | OLD-LAPTOP | done; cause found, released extension fixed on `fix/x11-longhold-crash` (draft PR) |
| `2026-12-26-flash-detector-check-05.md` | OLD-LAPTOP | done; flash test right in 1575 of 1600 runs, revised rule 1593 of 1600 (scripts only, not in the product) |

## Machines

**Records from 2026-12-23 on ran on OLD-LAPTOP unless they say otherwise. Records before that ran on
the main laptop.** Every record names its machine and specs. Results from the two laptops are never
pooled or compared without a machine column.

| Item | Main laptop | OLD-LAPTOP |
| :-- | :-- | :-- |
| Model | HP Laptop 15-fd1xxx | ASUS VivoBook X521FL (`X521FL_S533FL`) |
| Processor | Intel Core Ultra 7 155H, 22 threads | Intel Core i7-10510U, 4 cores, 8 threads, up to 4.9 GHz |
| Graphics | Intel Arc (Meteor Lake-P) | Intel UHD (CometLake-U GT2); NVIDIA MX250, driver 580.196.07 |
| Memory | 22 GiB | 7.1 GiB, plus 4 GiB swap file and 3.5 GiB zram |
| System | Ubuntu 24.04.5 LTS | Ubuntu 26.04.1 LTS |
| Kernel | 7.0.0-56-generic | 7.0.0-56-generic |
| GNOME Shell | 46.0 | 50.1 (package 50.1-0ubuntu1.5) |
| Mutter | 46.2-1ubuntu0.24.04.18 | 50.1-0ubuntu2.6 |
| XWayland | 23.2.6-1ubuntu0.8 | 24.1.10-1ubuntu0.1 |
| Display | eDP-1, 1920x1080 | eDP-1, 1920x1080 at 59.98 Hz, scale 1.0 |

Main laptop values read 2026-12-23 17:17 IST. OLD-LAPTOP values read 2026-12-23 about 17:20 IST. A
private test Shell uses its own 1920x1080 virtual screen; on OLD-LAPTOP it renders on the Intel GPU.
