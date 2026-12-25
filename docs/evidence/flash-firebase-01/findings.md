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
- Emulator tools, in the sandbox `/tmp/w11c-sandbox.nnA2H8` (HOME pointed inside it, nothing in
  the real home): firebase-tools 16.0.1 (npm), Firestore emulator
  `cloud-firestore-emulator-v1.23.0.jar`, OpenJDK 25.0.5.1 (Temurin JRE tarball). Java 21 was
  tried first; firebase-tools 16 refuses Java before 25.
- Pure core `spawn_at_core::flash_send` (commit `93b9df4`, fixed in `674fa8a`): the `Upload`
  (what is sent), the Firestore REST encoding, the `documents:commit` body (create only, and
  `received` set to the server's time), the answer sorting, the backoff, the endpoint rule.
  13 Rust tests.
- Firestore rules `firebase/firestore.rules` and the emulator test
  `firebase/tests/rules_test.mjs`: 12 of 12 pass in a fresh emulator. MEASURED,
  `data/rules-test-1.txt`. A retry of a record already stored gets HTTP 409 `ALREADY_EXISTS`
  (MEASURED, same file), so the sender counts a 409 as "already there".

- CLI (commit `96162d3`): `spawn-at flash-watch send on|off|status|now|show` and
  `flash-watch forget`; the outbox (one file per record, exactly the JSON that is sent); the
  sender with its lock and backoff; the background start from `spawn`; `NOTICE_VERSION` 2; the
  second install question (asked only by a build that has a project). `cargo test -p spawn-at`:
  553 unit tests and 49 in 7 integration binaries, 0 failed (MEASURED, 26 Dec ~02:12 IST).
- End-to-end, the debug binary against a fresh emulator, 14 steps (MEASURED, `data/e2e-1.txt`):
  a record made before sending was on stayed local; 2 records sent, the private program sent as
  `other`; a client read refused (HTTP 403); a record edited by hand to break the rules refused
  and dropped (1 refused, still 2 stored); with no server the record waited and a 1-minute
  backoff started; a background run inside the backoff sent nothing, and after it one record
  went (3 stored); `forget` stored one deletion request for the old install id and removed the
  id; an owner query found the 3 records of that id. In everything stored: 0 hits for the watch
  key, the private program name, the user name, the host name, `/home` and `/opt`.

- Extra diagnostic fields (commit `53e6e23`). The extension times GNOME Shell's stage paints
  (Clutter.Stage `after-paint`) during the watch and keeps a summary: paints, first paint,
  longest and median gap, gaps over 50 ms. It also keeps the reveal's wall time (so the CLI
  works out `hidden_ms`, spawn start to reveal), the window's monitor scale, and the Shell's
  own memory (`VmRSS`, `VmSwap`). Records are schema 2; a schema-1 line still parses. A flash
  with a stage gap over 100 ms says so in its cause text. READ: `after-paint` exists on
  Clutter.Stage in Mutter 18 (gjs introspection, GNOME 50.1); not yet seen firing in a live
  Shell.
- Uploads changed to an envelope: 15 fields the rules check one by one, plus one `detail`
  string with the rest as compact JSON (B3). MEASURED: rules tests 12 of 12 pass
  (`data/rules-test-3.txt`); end-to-end 14 steps as expected again (`data/e2e-2.txt`); the
  stored detail of the fixture record is 1,218 characters and holds the stage summary, the
  monitor scale and the Shell memory. The largest possible detail is 3,124 characters
  (`test_the_largest_upload_fits_the_detail_limit`); the rules allow 6000.
- Tests after `53e6e23` (MEASURED, 26 Dec ~02:30 IST): `cargo fmt --check` clean; workspace
  clippy with the verify features clean; spawn-at 553 unit + 49 integration; spawn-at-core
  94 + 2 + 2; xtask 147 + 2; `node --test tests/*.js` 362 of 362.

### To do

- Docs: privacy page, guide page, setup steps for the owner, TEST_LOG, INDEX, KNOWLEDGE,
  CHANGELOG, README.

### Bugs

- B1, fixed in `674fa8a`. The first rules refused every good upload: "the maximum of 1000
  expressions to evaluate has been reached" (emulator v1.23.0). Each field check called helper
  functions (`str(v, limitShort())`, `optStr`), and each graphics device was a map of three
  checked fields. Bisecting in the emulator showed the cost is the sum over all fields, not one
  part. Fix: one string per graphics device, the error kinds as one joined string, no range
  checks on plain numbers, and every check written out with a literal limit. MEASURED: 12 of 12
  rules tests pass after it, 6 of 12 before (`data/rules-test-1.txt`; the "before" run was not
  kept as a file, its output is quoted here).
- B2, a test-tool problem, worked around. The emulator's rules hot reload stopped applying
  changes after a few quick saves: it printed "Rules updated" but kept refusing even
  `allow create: if true`. The first rerun after the mutation check (7 of 12 failed) is kept in
  `data/rules-test-0-during-reload.txt`; it does not test the committed rules. Work-around: run
  the rules tests with `firebase emulators:exec`, which starts a fresh emulator each time.
- B3, fixed in `53e6e23`. Adding the new diagnostics (a stage map of 6 checked numbers, 2
  memory numbers, 2 top-level numbers) took the per-field rules over the 1000-expression limit
  again: 7 of 13 rules tests failed, every good upload refused (MEASURED,
  `data/rules-test-2.txt`). Removing `hasOnly` from every map check did not bring it under
  (MEASURED, one run, not kept as a file). Fix: the envelope (choice C9).

## Choices (each with its undo)

- C1. Firestore REST through `curl`, the same way `update.rs` already talks to GitHub. No HTTP
  library and no Firebase SDK in the binary. Undo: replace `src/flash_send.rs`'s transport.
- C2. No sign-in. Anyone may create a document that passes the rules; nobody can read one through
  the client API. Firebase anonymous sign-in or App Check would need more Google calls from every
  computer and do not stop a determined sender. On the free Spark plan with no billing account,
  abuse can use up the free quota (20,000 writes a day) but cannot cost money. Undo: add
  `request.auth != null` to the rules and a sign-in call in the sender.
- C3. One write per request, with `currentDocument.exists = false` and the server time in
  `received`. A retry after a lost answer gets 409 and is counted as sent, so a record is never
  stored twice. Undo: `commit_body` in `flash_send.rs`.
- C4. Program names are sent only when they are on `KNOWN_APPS` (85 common desktop programs),
  else `other`. Undo: `shared_app_name`.
- C5. The spawn time is sent rounded down to the hour; the watch key (it holds a process id) is
  not sent; error texts are cut to their kind (`capture-reveal`). Undo: `Upload::from_record`.
- C6. Each graphics device is one string `vendor device driver`, and the error kinds one string
  joined with commas, to stay under the 1000-expression rules limit (B1). Undo: the rules would
  need another way to stay under the limit. Correction (26 Dec, later the same run): since C9
  these strings sit inside the detail and the rules no longer check them; the shapes stay.
- C7. Numbers in the upload are checked for their type only, not their range (B1). A NaN time
  is accepted; it holds no data. Undo: add range checks and drop other checks to make room.
  Correction (26 Dec, later the same run): superseded by C9; the numbers now sit inside the
  detail, which the rules do not open.
- C8. The endpoint is either the project compiled into the build (`FIREBASE_PROJECT_ID`, `None`
  in this branch) or an emulator on a loopback address with a `demo-` project. The environment
  cannot point the binary at any other server. Undo: `endpoint_from`.
- C9. Uploads are an envelope plus one `detail` string (B3). The rules check the 15 envelope
  fields (ids, hour, app, version, backend, verdict, reason, window kind, GNOME version,
  protocol, first-frame flash, cause guess) and only the type and length (at most 6000) of the
  detail. The cost: the rules no longer check each field inside the detail, so a hand-made
  request can put any text of up to 6000 characters there. It still cannot read anything, cannot
  change a stored record, and cannot go over the free quota's size. Our own build sends only
  what `Upload` holds, which `send show` prints. The gain: new diagnostic numbers need no rule
  change, and the rules stay far under the limit. Firestore cannot filter on fields inside the
  detail; an export (or reading the detail in a script) can. Undo: `upload_fields` sends the
  plain `Upload` again, and the rules go back to per-field checks (the version in `93b9df4` /
  `674fa8a`), with fewer fields.
- C10. The stage paints kept per watch are capped at 400 (a 1.5 s watch at 240 Hz is 360); the
  rest are counted as dropped. A slow gap is over 50 ms (3 frames at 60 Hz); the cause text names
  a gap over 100 ms. Both thresholds are judgements, not measurements. Undo: `MAX_STAGE_PAINTS`,
  `SLOW_GAP_MS` in `flash_watch.js`, `STALL_NOTE_MS` in core `flash_watch.rs`.
