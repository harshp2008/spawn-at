---
title: "6.57 Can flash watch records reach us automatically, without giving away more than they must?"
---

**Status:** open (built and tested against the Firestore emulator; no Firebase project exists yet,
so nothing has been sent)

**Run date:** 2026-12-26

## Summary

**What we asked.** The [flash watch](/spawn-at/flash-watch/) writes its records on the user's
computer. The owner asked for them to reach the developers on their own, through Firebase, one
record per document, with more numbers that point at the cause and the cost of a flash.

**What we did.** We built sending as a second yes, `spawn-at flash-watch send on`. Each new
record goes to an outbox on the computer, and a background run sends it to a Firestore database
with `curl`. The database rules allow new records and refuse every read. We added the time from
spawn to reveal, GNOME Shell's frame timing during the watch, the monitor scale, the Shell's
memory and the nvidia driver version. We tested it against the Firestore emulator on one laptop.
No real server was used.

**What we found and how sure we are.** It works end to end against the emulator: records sent,
reads refused, a bad record refused, waiting and retrying without a network, and deletion by
install id. Nothing stored held the user name, the host name, a path or the private program's
name. Writing the outbox file did not make the spawn path measurably slower (21.3 ms against
21.2 ms, medians of 20 runs). Twice, checking every field in the rules went over a Firestore
limit and every record was refused; the fix was to check 15 fields and keep the rest in one text
field. All of this is one laptop and the emulator. Nothing ran in a live GNOME session.

## Result

| Check (emulator v1.23.0) | Result |
| :-- | :-- |
| Rules tests, final rules | 12 of 12 pass |
| Rules tests, a check per field, after the new diagnostics | 7 of 13 fail: every good record refused (over 1000 expressions) |
| Records sent, end to end | 2 of 2 stored; the private program stored as `other` |
| A read without the owner's key | refused (HTTP 403) |
| A record edited by hand to break the rules | refused and dropped; still 2 stored |
| No server | the record waits; next try after 1 minute |
| `forget` | 1 deletion request stored; 3 records found for that install id |
| Search of everything stored for the watch key, private program, user, host, `/home`, `/opt` | 0 hits each |
| Length of the `detail` text | 1,229 characters (test record); 3,124 at most; the rules allow 6000 |

| Spawn path, `flash-watch status` with one new result, 20 runs each | Median | Range |
| :-- | --: | --: |
| Sending on (writes the outbox file) | 21.3 ms | 15.8 to 27.0 ms |
| Sending off | 21.2 ms | 15.4 to 23.8 ms |

## What it means

- Once the owner creates the Firebase project, a user who says yes twice will send each new
  record without doing anything else, and a spawn will not wait for it.
- What is sent is less than what is recorded: the hour, not the time; a common program's name or
  `other`; error kinds, not error texts. [What is sent](/spawn-at/flash-watch-privacy/) lists
  every field.
- The rules check the 15 fields the console filters on, and only the length of the rest. A
  hand-made request can put any text of up to 6000 characters there. It still cannot read or
  change anything.
- The new frame timing should show whether GNOME Shell stalled around a flash. That is untested
  until it runs in a live session.

## Not sure

- Whether Clutter.Stage `after-paint` fires as expected in a live GNOME Shell 50.1. It exists in
  Mutter 18 (introspection), and the node tests use a stand-in.
- What Firestore does with requests past the free daily quota. The quota page does not say; we
  think they are refused until the reset, which the sender treats as "try later".
- How the sender behaves on slow networks, captive portals and proxies.

## Not run

- A real Firebase project: it does not exist. Nothing was sent to any real server.
- A live GNOME session, real apps, the private Shell rig (another run uses it).
- The cost of starting the background sender inside a real spawn.
- Other GNOME versions, X11, Sway.

## Corrections

None to earlier pages. [6.56](/spawn-at/experiments/6-56-opt-in-flash-watch/) said nothing is
sent; that is still true of its build. With this branch, sending is a separate yes.

## Files

- `docs/evidence/flash-firebase-01/findings.md`: the record of the run.
- `docs/evidence/flash-firebase-01/data/`: the rules tests, the end-to-end runs, the test counts
  and the spawn-path timing.
- [TEST_LOG 6.57](https://github.com/harshp2008/spawn-at/blob/main/docs/TEST_LOG.md).

## Sources

- `docs/TEST_LOG.md`, section 6.57
- `docs/evidence/flash-firebase-01/findings.md`
- `crates/spawn-at-core/src/flash_send.rs` (what is sent), `src/flash_send.rs` (the sender)
- `firebase/firestore.rules`, `firebase/tests/rules_test.mjs`, `firebase/README.md`
- `assets/gnome/modern/flash_watch.js` (the frame timing)
