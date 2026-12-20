# POST-MERGE-CLEANUP-01: findings

Labels: **MEASURED** = read from the journal, GitHub or a file, copied to `data/`. **READ** = read in
source code. **GUESS** = reasoning, not tested.

## Verdict

- **The 321 notices are expected.** A test script moved a window with spawn-at about 32 times a second.
  Each move wrote one notice.
- **The 26 assertions are not new.** The same line is in the journal on 32 of the 32 days from
  2026-11-17 to 2026-12-18. What triggers it is not known.
- **`main` is fine.** The last of the three merges passed CI, and the site is live with both dates.
- **The memory logger is still stopped.** It was not started again, for the reason below.

## The 321 notices

- All of them are from 17:07:59 to 17:08:14 on 2026-12-18. That is 1 h 40 min after the 15:27 log-in;
  none came in the first minutes (MEASURED, `data/notices.txt`).
- At that time a test of another project ran on this machine. Its script wrote its own time marks. In its
  phase C it runs `spawn-at transform --area unbounded` in a loop for 10 seconds. 320 notices fall
  inside phase C. The last one comes 0.4 s after the script's "done" mark, when it moves the window once
  more (MEASURED).
- The window was a Chrome window of 960x1040 (MEASURED). It was mostly on a tablet used as a second
  screen, which is 1464x915. The window is taller than that screen, and that is what the notice says
  (READ, `assets/gnome/modern/anchor.js`).
- The same project moved a 900x760 window the same way an hour earlier. That size fits, and there were 0
  notices (MEASURED).
- With `--area unbounded` the position is not limited, so the window went where it was asked to go. The
  notice still says "bottom/right margins ignored", which does not apply in that mode (READ, `anchor.js`:
  the size check does not look at `clamp`). This is a wording problem, not a placement problem. Nothing
  was changed.

## The 26 assertions

- Text: `meta_window_set_stack_position_no_sync: assertion 'window->stack_position >= 0' failed`. All
  2,816 lines since 2026-11-17 have the same text, so it is the older, known one (MEASURED,
  `data/assertions.txt`).
- The first one came at 15:42, 15 minutes after the log-in (MEASURED).
- They come in groups: 5 from 15:42 to 15:45, 1 at 15:59, 5 at 16:51, 5 from 20:13 to 20:15, and 10 from
  21:08 to 21:14 (MEASURED).
- 4 of the 5 at 16:51 came 0.2 to 0.4 s after the screenshot tool Flameshot was started. For the other
  22 the journal names no app (MEASURED).
- What it means: something asked Mutter to raise or lower a window that is not in its stacking list. The
  function then returns without changing anything (READ, mutter 46.2, `src/core/stack.c:971` and
  `src/core/window.c:5050`). It is a warning. It does not stop the Shell.
- The regular groups look like scripted tests that bring a window to the front (GUESS).
- It is not from the leak fix: the line was there a month before it (MEASURED). Whether spawn-at causes
  some of them is not known. The extension can raise windows, and it was installed on all 32 days.

## The memory logger

- It is a shell script, `~/.local/share/shell-leak-log/log.sh`. systemd ran it as the user service
  `shell-leak-log.service`, last started on 2026-12-17 at 01:15:56 IST (MEASURED, `data/logger.txt`).
- No unit file for it exists now. So it was most likely started with `systemd-run --user`, which leaves
  nothing behind after a restart (GUESS; the command itself was not found).
- It stopped at 11:15:37 on 2026-12-17, when the laptop restarted (MEASURED).
- It reads `/proc` and the journal. But each sample also asks GNOME Shell for its list of windows over
  D-Bus. This run was only allowed to start a logger that leaves the Shell alone, so it was not started.
- Added 2026-12-21: a different sampler, which only reads `/proc`, has been running since 2026-12-20
  11:29 IST, after this check. It records the Shell's memory, threads and open files every 270 s
  (MEASURED, its script and process start time). Its numbers have not been analysed, so the memory
  saved by the leak fix is still not measured.

## CI and the site (MEASURED, `data/ci-runs.txt`)

| Merge commit | CI | Docs and deploy |
| :-- | :-- | :-- |
| `58ea386` (#99) | cancelled | cancelled |
| `8132b88` (#95) | cancelled | cancelled |
| `9aa9458` (#101) | pass | pass, deployed |

The first two were cancelled because the next merge came 39 and 68 seconds later. Both workflows stop an
older run when `main` moves on. `9aa9458` holds all three changes, so the code on `main` is tested. The
first two commits were not tested on their own.

Two live pages were read. `install` shows "Created: 2026-10-16. Last updated: 2026-10-24." and
`project/config` shows "Created: 2026-10-13. Last updated: 2026-10-20."

## Corrections

- `window-state-leak-01`, `window-state-leak-02` and the site page 6.42 put the restart at 11:12 IST on
  2026-12-17. It was at 11:15. 11:12 was the last sample. Dated notes were added.
- `window-state-leak-02` said the cause of the 321 notices was not traced. It is now.

## Bugs found

No new bug. The notice wording with `--area unbounded` is listed above.

## Not sure

- Which apps caused 22 of the 26 assertions, and which call in Mutter or in an extension it was.
- Why 2026-12-04 has 1,936 assertions and 2026-12-05 has 258. Other days have 1 to 58.

## Not run

- Any memory measurement. It is still not shown that the leak fix lowers memory use or stops freezes.
- Any attempt to cause the assertion on purpose. That needs a private Shell.
- Rust and node tests on this machine. This branch changes only Markdown files; CI runs them.

## How to undo

After a merge: `git revert -m 1 <merge commit>`. The branch has three commits: the changelog, the logger
notes and this record.
