# Why a long-hidden X11 window crashes GNOME Shell, and the fix (CC-X11-LONGHOLD-CRASH-04)

**Status:** in progress. Started 2026-12-25 21:50 IST. Evidence folder: `docs/evidence/x11-blank-frame-07/`.

**Machine: OLD-LAPTOP.** Compare only with runs on the same laptop (`x11-blank-frame-05`, `-06`).

## Metadata

| Item | Value |
| :-- | :-- |
| Model | ASUS VivoBook X521FL (`X521FL_S533FL`) |
| Processor | Intel Core i7-10510U, 4 cores, 8 threads, up to 4.9 GHz |
| Graphics | Intel UHD (CometLake-U GT2), the private Shell's GPU; NVIDIA MX250, driver 580.196.07 |
| Memory | 7.1 GiB, plus 4 GiB swap file and 3.5 GiB zram |
| OS | Ubuntu 26.04.1 LTS, kernel 7.0.0-56-generic |
| GNOME Shell, mutter | 50.1-0ubuntu1.5, 50.1-0ubuntu2.6 |
| XWayland, gjs | 24.1.10-1ubuntu0.1, 1.88.0-1 |
| Display | eDP-1 1920x1080 at 59.98 Hz, scale 1.0; the private Shell has its own 1920x1080 virtual screen |
| Model that ran it | Claude Opus 5.5 (main session) |
| Branch, start commit | `exp/x11-longhold-crash-04`, from `94968f3` (`exp/x11-marker-03`, the newer of the two named bases) |
| Rust, C compiler | rustc 1.99.1, gcc 15.2.0 |
| Source read | upstream `mutter-50.1.tar.xz` and `gnome-shell-50.1.tar.xz` (sha256 checked against download.gnome.org), with the 38 patches of Ubuntu `mutter_50.1-0ubuntu2.6.debian.tar.xz` applied. Line numbers below are of the patched tree; they match the abort line 6043 in the crash log. Kept in the gitignored `scratch/src50/`. |

## Running record

### Done

- 21:50 read the two crash logs (`x11-blank-frame-04/data/private-shell-crash-S91.txt`,
  `x11-blank-frame-05/data/private-shell-crash-S225.txt`), the KNOWLEDGE entries and section 6 and 8 of the
  `x11-blank-frame-05` findings. Created the branch.
- 21:55 read the private Shell log of the crashed batch S225 (`scratch/root/rig-shell-S225.log`). The
  disposed actor `0x5f7d5e15dc00` belongs to the **first** window of the batch (id 2211925071), not the window
  that was open at the crash. The rig closed that first window at 23:04:28.218, 5.3 s after its map. Its
  helper wait had started at 23:04:22.910 with a 10,000 ms cap; the crash came at 23:04:33.069, 10.16 s after
  that start. So the wait ran on after the window was gone, ran out, and the batch went on with a dead window.
- 22:00 to 22:10 read Mutter 50.1 and our extension. The chain is in "Cause" below (READ, not yet run).

### To do

- Build a test window (`xlife`) that closes, unmaps, exits, minimizes or moves itself while hidden.
- Reproduce with the test copy (`scratch/root/helperext`) at 4000, 6000 and 10,000 ms; find the smallest case.
- Run the same cases against the released extension (`main` and tag `v0.2.4`) with its 250 ms cap.
- Fix the test copy, prove it (smallest case 0 crashes in 40 runs, then the long-hold set).
- If the released extension has it: fix on `fix/x11-longhold-crash`, unit tests, CI checks, draft PR.
- Docs: evidence folder, TEST_LOG 6.56, KNOWLEDGE, index row, site page, README check, docs-site build.

### Bugs

(none yet)

## Cause (READ in source, 2026-12-25 22:10; to be confirmed by runs)

1. The extension holds a window in `_runBatch` (`assets/gnome/modern/extension.js` 711 to 791): Cloak,
   SetSize, `await` WaitForCommit, SetPositionAnchored, `await` Uncloak. Nothing between the steps checks
   whether the window was closed. The test copy's helper wait (`_protoReady`, test copy only) polls until
   its cap and never stops on close.
2. When an X11 window closes, Mutter unmanages it: `meta_window_unmanage` (`src/core/window.c` 1788) sets
   `window->workspace` to NULL (1913, `set_workspace_state (window, FALSE, NULL)`) and clears
   `window->monitor` (1930 to 1935). The `MetaWindow` object stays alive while our script holds it.
3. After the wait, `_stepPosition` calls `_computeAnchoredPosition`, which calls
   `window.get_work_area_for_monitor(window.get_monitor())`. `get_monitor()` is now -1, so Mutter prints
   `meta_window_get_work_area_for_monitor: assertion 'which_monitor >= 0' failed` (window.c 6457) and returns
   an empty rectangle. That makes our "Window is oversized" warning.
4. `_applyAnchoredPosition` then calls `window.move_frame(true, x, y)` (`_moveFrame`, extension.js 338).
   `meta_window_move_frame` (4770) calls `meta_window_move_resize_internal` (4484). It skips the
   constraints because `window->monitor` is NULL (4579), then calls `meta_window_update_monitor` (else branch,
   4732). For X11, `meta_window_x11_update_main_monitor` (`src/x11/window-x11.c` 1723) gives the window
   a monitor again from its frame rectangle.
5. The monitor changed (NULL to a monitor), so `meta_window_update_monitor` calls
   `meta_window_recalc_features` (4468). That calls `meta_window_get_work_area_current_monitor` (6322) because the
   window can be maximized and now has a monitor. That calls `meta_window_get_work_area_for_logical_monitor`
   (6406), which calls `meta_window_get_workspaces` (6032). The window is not on all workspaces, has no
   workspace and is not being built, so it reaches `g_assert_not_reached ()` at line 6043 and the Shell
   aborts.

The "already disposed" lines before the abort are harmless on their own: the window's actor was destroyed,
and our code still disconnects signals from it and changes its opacity (`cloak.js` after-update handler at
lines 112 to 114, `_safeDisconnect`).
