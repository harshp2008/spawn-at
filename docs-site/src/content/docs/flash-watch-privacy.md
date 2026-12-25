---
title: "Flash watch: what is sent"
---

This page is for people who think about turning on sending. It says what leaves your computer,
what never does, who can read it, and how to have it deleted.

Sending is off unless you turn it on. You can turn it on only while the
[flash watch](/spawn-at/flash-watch/) is on, and it is a separate yes. No released build sends
yet: the developers' Firebase project has not been created.

## The short version

- Only records made after you turn sending on are sent. Older ones stay on your computer.
- Each record holds numbers about one window placement and about your computer. It holds no
  picture, no window title, no file path, no command line, no user name and no computer name.
- The records go to a Google Firebase database. Only the spawn-at developers can read it.
- `spawn-at flash-watch send show` prints exactly what will be sent, before it is sent.
- `spawn-at flash-watch forget` asks for everything sent from your computer to be deleted.

## What one record holds

Each record is one document. The first group of fields can be filtered in the database console.
The rest sits in one text field called `detail`.

| Field | Example | Why |
| :-- | :-- | :-- |
| record id | `e709461e...` (32 random hex digits) | so a retry is not stored twice |
| install id | `48a035f3...` (32 random hex digits) | so you can ask for deletion; made on your computer, not linked to your name |
| hour | `2026-12-25 20:00 UTC` | the hour of the spawn, never the minute |
| program | `firefox`, or `other` | the program's file name, only if it is one of 85 common desktop programs |
| spawn-at version, backend | `v0.3.0`, `gnome` | which build placed the window |
| verdict and reason | `flash`, `clean`, `cannot_judge` (`dark-or-clear`) | what the check found |
| window kind, GNOME version, extension protocol | `XWayland`, `50.1`, `8` | where flashes happen |
| first-frame flash, cause is a guess | `true`, `true` | the main finding |
| record format | `2` | so old and new records can be told apart |

Inside `detail`:

- what the check saw: how many pictures it took, how many differed, how much of the window
  changed and when, whether the size changed, the window size it saw and the size and corner you
  asked for, how long it watched;
- the time from the start of `spawn-at spawn` to the window being shown, the scale of the
  window's monitor, and GNOME Shell's frame timing during the check (frames drawn, the first one,
  the longest and middle gap, gaps over 50 ms);
- the computer at that moment: load averages, CPU and memory pressure, total and free memory and
  swap, GNOME Shell's memory;
- the computer itself: CPU model and thread count, RAM, swap, up to 4 graphics chips as PCI
  vendor and device numbers with their kernel driver (and the nvidia driver version), the kernel
  version, the system name (for example `Ubuntu 26.04.1 LTS`), the session type and desktop;
- the short cause text, and how long the check itself took in GNOME Shell;
- the kinds of any errors (for example `capture-reveal`), never their text.

Text fields are cut to fixed lengths (for example 32 characters for the program, 400 for the
cause). The database refuses a `detail` longer than 6000 characters; the longest spawn-at can
make is 3,124. The `detail` of our test record is 1,218 characters.

## What is never sent

- Screenshots, or anything that was in a window. The check compares small copies of the window's
  pictures inside GNOME Shell and drops them; they are never written to disk.
- Window titles, app ids or window classes.
- The command you ran, its arguments, or any path.
- Your user name, your computer's name, or your files.
- The exact time of a spawn, and the watch key (it holds a process id).
- Records made while sending was off.

Google, which runs Firebase, receives your IP address with each request, like any web request.
The records do not store it.

## Who can read it

The database accepts new records from anyone who sends one in the right shape, and refuses every
request to read, change or delete through the same address. Only the spawn-at developers can
read the records, in the Firebase console. The rules that decide this are in
`firebase/firestore.rules` in the repository.

## How sending works on your computer

- Each new record is first written to `~/.local/state/spawn-at/flash-watch/outbox/`, one file
  each, exactly as it will be sent. At most 200 wait; the oldest are dropped first.
- A spawn starts the sender in the background. The spawn never waits for it.
- The sender uses `curl` over HTTPS, 5 seconds to connect and 15 seconds per record, at most 20
  records a run. After a failure it waits 1 minute, then 2, 4 and so on, up to 6 hours.
- `send off` stops sending and drops the records not sent yet. `flash-watch off` turns off both.

## Deletion

`spawn-at flash-watch forget` sends one request with your install id. The developers then delete
every record sent with that id. Your computer drops the records not sent yet and the old id; if
sending stays on, new records get a new id, so they cannot be linked to the old ones.

The deletion is done by hand by the developers, so it is not instant. Records on your own
computer are not touched; `spawn-at flash-watch delete` removes those.

## Asked again when this changes

The notice you agree to has a version number. When what is recorded or sent changes, the number
goes up and spawn-at asks you again. Today it is version 2.

## Sources

- `src/commands/flash_watch.rs` (`SEND_NOTICE`, the text you agree to)
- `crates/spawn-at-core/src/flash_send.rs` (`Upload`, what is sent; `KNOWN_APPS`; the limits)
- `src/flash_send.rs` (the outbox, the sender, `forget`)
- `firebase/firestore.rules` and `firebase/README.md`
- `docs/evidence/flash-firebase-01/findings.md` (tested against the Firestore emulator only)
