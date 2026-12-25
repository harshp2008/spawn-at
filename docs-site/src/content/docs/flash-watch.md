---
title: "Flash watch (opt-in)"
---

The flash watch checks, on your own computer, whether a window that spawn-at places changes after
it is shown. A window that is shown and then changes is called a *flash* here. The watch is off
unless you turn it on. It sends nothing anywhere unless you also turn on sending, a separate
choice (see [Sending records](#sending-records)).

It needs the GNOME extension (GNOME 45 to 50, extension protocol 8). Sway and X11 have no watch.

## Turn it on, off, and delete what it recorded

```sh
spawn-at flash-watch on          # prints exactly what is recorded, then turns it on
spawn-at flash-watch status      # on or off, how many records, where they are
spawn-at flash-watch summary     # flashes, clean spawns and "could not be judged", per program
spawn-at flash-watch list        # the newest 20 records (--last 0 for all, --json for the raw lines)
spawn-at flash-watch off         # turn it off; the records stay
spawn-at flash-watch off --delete
spawn-at flash-watch delete      # delete every record, keep the on or off choice
```

`spawn-at install` asks once, in a terminal, on GNOME: "Turn on the flash watch? It only records on
this computer". The default answer is no. A build that has somewhere to send to then asks a
second question, "Also send new records to the spawn-at developers?", also no by default. No
released build has somewhere to send to yet, so today only the first question is asked. Your answer is stored, so a reinstall or an update does not
ask again. `install --headless` never asks and never changes the answer.

## What is recorded

Everything is in `~/.local/state/spawn-at/flash-watch/` (or `$XDG_STATE_HOME/spawn-at/flash-watch/`).
The folder is readable only by you (mode 0700, files 0600).

| File | What it holds |
| :-- | :-- |
| `consent.json` | Your choice: on or off, the version of the notice you agreed to, and when. |
| `records.jsonl` | One line per watched spawn, at most 1000 lines (the oldest go first). |
| `pending/` | One small file per spawn whose check has not finished yet. |
| `results/` | What the extension found, until the next `spawn-at` run joins it into a record. |
| `outbox/` | With sending on: one file per record not sent yet, exactly what will be sent (at most 200). |
| `sender.json` | With sending on: when the sender last reached the server, its last problem, and when it tries next. |
| `install_id` | With sending on: the random id sent with your records, for deletion requests. |
| `send.lock` | Stops two senders running at once. |

Each line of `records.jsonl` holds:

- the time, the program's file name only (for example `google-chrome`), the spawn-at version, the
  backend, the size and anchor you asked for;
- what the check found: `flash`, `clean`, `cannot_judge` (with the reason) or `no_result`; how
  much of the window changed (a share and a size class), when, and whether the size changed;
  the window kind (native Wayland or XWayland), the extension protocol and GNOME Shell version;
- how long the window took to appear (from the start of `spawn-at spawn` to the reveal), the scale
  of the window's monitor, and GNOME Shell's frame timing during the watch: how many frames it
  drew, the first one after the reveal, the longest and the middle gap between frames, and how
  many gaps were longer than 50 ms;
- the computer at that moment: load averages, CPU and memory pressure over the last 10 seconds,
  free memory and free swap, and how much memory GNOME Shell used (resident and swapped out);
- the computer itself: CPU model and thread count, RAM, swap, each graphics chip's PCI vendor and
  device number, its kernel driver and, for nvidia, the driver version, the kernel version, the system name from `/etc/os-release`,
  the session type and desktop;
- a short cause. It says `GUESS:` when it is our reasoning and not something the check saw. A
  flash with a gap of more than 100 ms between frames says so;
- what the check itself cost the Shell, in milliseconds.

It never records screenshots, the contents of a window, window titles, the window's app id or
class, the command's arguments or path, your user name, your host name or your files.

## How it works

1. With the watch on, `spawn-at spawn` gives the extension a random key with the window's
   placement, and writes `pending/<key>.json` with the program's file name and your request.
2. When the extension shows the window, it takes a small copy of the window's picture in GNOME
   Shell's memory. Then it takes one more each time the window redraws (at most 8). After the
   window has been quiet for 150 ms, it takes a last copy. The watch ends 1000 ms after the window
   is shown at the earliest and 1500 ms at the latest.
3. It shrinks each copy so the longer side is at most 480 pixels and compares it with the last
   one, pixel by pixel. A pixel differs when red, green, blue or alpha differs by more than 24
   (of 255). A picture differs when at least one 4x4 block of the full-size window differs. The
   top 46 pixels (the title bar) are skipped, but never more than a quarter of the window.
4. The copies are dropped as soon as they are compared. Only the numbers go to `results/`.
5. The next `spawn-at` run (a spawn, `status`, `list` or `summary`) joins each result with its
   pending file and the computer's facts, and appends the record.

## What it misses

- **A change later than the watch.** A window that changes more than about 1 to 1.5 seconds after
  it is shown is recorded as clean.
- **Windows it cannot judge.** A window that stays almost all dark or see-through looks the same as
  an empty window, so it is recorded as `cannot_judge (dark-or-clear)`, never as a flash or as
  clean. A window that keeps redrawing (an animation or a video) is `cannot_judge
  (still-changing)`. Also not judged: a window closed during the watch, and copies that failed.
- **What you saw before the reveal.** spawn-at hides the window until it is placed. The watch looks
  only after that, which is what you see.
- **Tiny changes.** A change smaller than one 4x4 block at full size, or of 24 or less per colour
  channel, is not counted.
- **More than 4 windows at once.** Extra windows are skipped and counted, not watched.
- **An older extension.** Until you log out and back in after an update, the old extension ignores
  the key, and those spawns are recorded as `no_result` after 2 minutes.

## What it costs

Measured in a private GNOME Shell 50.1 with no screen, on an Intel i7-10510U laptop under a load
of about 8 to 11, with a 900x640 test window: GNOME Shell used about 0.18 s of CPU time per
watched spawn, and about 0.115 s per spawn with the watch off (medians of 12 spawns each), so the
watch added about 0.065 s. The part on the Shell's main thread was 7 to 68 ms per window over the
whole watch (18 windows). The median time of `spawn` itself was 25 to 35 ms longer with the watch
on, which is inside the spread between runs (466 to 903 ms with it off). After 24 spawns the Shell's
memory was 1 MB lower in one run and 19 MB higher in the other; no longer leak test was run. A real desktop with a real graphics card may differ. See [experiment 6.56](/spawn-at/experiments/6-56-opt-in-flash-watch/).

## Sending records

Sending is a second choice, off unless you turn it on, and only while the watch is on:

```sh
spawn-at flash-watch send on      # prints exactly what is sent, then turns it on
spawn-at flash-watch send show    # the records waiting, exactly as they will be sent
spawn-at flash-watch send status  # on or off, waiting, sent, the last problem, the next try
spawn-at flash-watch send now     # send what is waiting now
spawn-at flash-watch send off     # stop; records not sent yet are dropped
spawn-at flash-watch forget       # ask the developers to delete everything sent from here
```

With sending on, each new record is copied to `outbox/` and sent to the developers' Firebase
database. Records made before you turned sending on are never sent. A spawn starts the sender in
the background and never waits for it. Without a network, up to 200 records wait and go later;
after a failed try the sender waits 1 minute, then 2, 4, and so on up to 6 hours.

What is sent is less than what is recorded: the hour instead of the exact time, the program's name
only when it is a common one (anything else is sent as `other`), and error kinds instead of error
texts. [Flash watch: what is sent](/spawn-at/flash-watch-privacy/) lists every field, what is
never sent, who can read it and how deletion works.

No released build sends yet: the Firebase project has not been created. Until it is, `send on`
says there is nowhere to send to and changes nothing. How the choice was made:
[Design: flash sending](/spawn-at/project/design-flash-watch-sending/).

## Sources

- `src/commands/flash_watch.rs` (the commands, the notice text and the install question)
- `src/flash_watch.rs` (the folder, its modes, the pending files and the computer facts)
- `src/flash_send.rs` (the outbox, the sender, its lock and backoff, `forget`) and
  `crates/spawn-at-core/src/flash_send.rs` (what is sent, the size limits, the program list)
- `firebase/firestore.rules` (what the database accepts)
- `crates/spawn-at-core/src/flash_watch.rs` (the record format, the 1000-record cap, the cause guess)
- `assets/gnome/modern/flash_watch.js` (the timing limits, `WATCH`) and
  `assets/gnome/modern/flash_compare.js` (the per-pixel rule, `RULE`)
- `docs/evidence/flash-diagnostics-01/findings.md` (the measured cost) and
  `docs/evidence/flash-firebase-01/findings.md` (sending, tested against the Firestore emulator)
