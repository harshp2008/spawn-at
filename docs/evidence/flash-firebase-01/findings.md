# FLASH-FIREBASE-01 findings

**Status:** in progress. **Run date:** 2026-12-26, from 01:44 IST. Old laptop
(`harsh-patel-asus-vivobook`, specs in `README.md`).

## The question

Harsh asked (26 Dec, 00:33 IST) for the flash watch records to reach us automatically, without
users having to email anything. He suggested Firebase (free) with one record per file, in a
document store. He also asked for more diagnostic fields that help find the cause of a flash and
its cost.

Kept from PR #113: the watch and the sending stay off until the user says yes; the notice says
exactly what is sent; `NOTICE_VERSION` goes up so people are asked again; nothing sent names a
screenshot, a window title, an app id, a path, an argument, a user name or a host name.

## Prerequisite

This run builds on `feat/flash-diagnostics` (draft PR #113), which is not merged. The item says
to build on it, so this branch starts from `origin/feat/flash-diagnostics` `86dbaac`, not from
`main`, and its draft PR targets `feat/flash-diagnostics`. If #113 changes before it merges, this
branch must be rebased onto it.

## Running lists

### Done

- Read the item, PR #113's report, `docs/DESIGN_FLASH_WATCH_SENDING.md`, the flash watch code and
  the KNOWLEDGE entries about it.

### To do

- Pure core: what is sent, the Firestore encoding, the limits shared with the rules.
- Firestore rules and the emulator setup, with rules tests.
- CLI: outbox (one file per record), the sender, the background start from `spawn`, commands.
- Notice version 2 and the install question for sending.
- End-to-end run of the real binary against the emulator.
- Extra diagnostic fields in the extension.
- Docs: privacy page, guide page, setup steps for the owner, TEST_LOG, INDEX, KNOWLEDGE,
  CHANGELOG, README.

### Bugs

None yet.

## Choices (each with its undo)

None yet.
