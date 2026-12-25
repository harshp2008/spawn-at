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
- 21:56 built the CLI from `origin/main` (`b6dd398`, prints "DEV BUILD 0.2.4") and from tag `v0.2.4`
  (`07228c4`, prints "spawn-at 0.2.4") in scratch worktrees (`scratch/wt-main`, `scratch/wt-v024`), to test the
  released extension with its own CLI. No tag was created.
- 21:58 wrote the test window `xlife` (`scratch/root/xlife.c`, our own client, guard of `guard.h`). It maps a
  640x480 X11 window that never draws (or has a black background) and, a set time after its MapNotify,
  destroys, withdraws, minimizes or moves itself, or exits. Guard: refused with no sandbox and with `DISPLAY=:0`
  (exit 4), accepted inside `psh` on the private `:2`.
- 21:59 rig `scratch/root/lh.sh` (start a private Shell with a chosen extension and no probe, one CSV row per
  run) and `mx.sh` (a list of cells; restarts the private Shell after each crash).
- 22:00 **first repro, first try** (H1b): test copy, 10,000 ms hold, window destroyed 1 s after map. The private
  Shell (pid 2676910) aborted 10 s after the map with the same lines and the same script frames as S225
  (extension.js 236, 213, 236, 957, 1005, 251, then 911). Live Shell unchanged.
- 22:01 C backtrace (MEASURED): apport saved the private Shell's core in `/var/crash` (see Bugs). Unpacked into
  scratch, symbols from Ubuntu's `libmutter-18-0-dbgsym_50.1-0ubuntu2.6` package (downloaded and unpacked in
  scratch, not installed), resolved with `addr2line`: `meta_window_move_resize_internal` →
  `meta_window_update_monitor` → `meta_window_recalc_features` → `meta_window_get_work_area_for_logical_monitor`
  → `meta_window_get_workspaces` → `g_assertion_message_expr` → abort, called from gjs through libffi. This is
  the chain read in the source. `meta_window_move_frame` itself is not in the trace (inlined into the call).
- 22:04 to 22:16 phase A (test copy, every X11 window held for the full cap because no helper runs):
  destroy at 1 s: 10 of 10 crashes at 10,000 ms, 10 of 10 at 6000 ms, 10 of 10 at 4000 ms. Destroy at 5 s with a
  4000 ms cap (the hold had ended): 0 of 5. Window that stays: 0 of 5.

### To do

- Build a test window (`xlife`) that closes, unmaps, exits, minimizes or moves itself while hidden.
- Reproduce with the test copy (`scratch/root/helperext`) at 4000, 6000 and 10,000 ms; find the smallest case.
- Run the same cases against the released extension (`main` and tag `v0.2.4`) with its 250 ms cap.
- Fix the test copy, prove it (smallest case 0 crashes in 40 runs, then the long-hold set).
- If the released extension has it: fix on `fix/x11-longhold-crash`, unit tests, CI checks, draft PR.
- Docs: evidence folder, TEST_LOG 6.56, KNOWLEDGE, index row, site page, README check, docs-site build.

### Bugs

1. 22:03 my `mx.sh` read the cell lines with `read`, which split the repo path at its space; the first start
   failed before any run and left an empty sandbox (`/tmp/xflash-priv.xgntJ8`, 0 bytes, no process, no mount).
   Removed it; the cells now name the extension and binary relative to `scratch/root`. No data lost.
2. Every private Shell abort makes apport write `/var/crash/_usr_bin_gnome-shell.1000.crash` and a `.upload`
   marker, and `whoopsie` is active on this laptop. So the crash report may be sent to Ubuntu's error tracker,
   as it may have been for the 21 and 23 Dec crashes. It holds the private Shell's memory only. I did not change
   or delete it (system setting, the owner's choice). Apport keeps only the first report while it is unread.
3. Load above 4 during cells A06 to A10s (up to 5.15): another Claude session (a work-queue job in
   `spawn-at-flash-diag-wt`, started before the quiet flag) ran `cargo test`. Not mine to stop. Runs above load 4
   are redone (see Results).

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
