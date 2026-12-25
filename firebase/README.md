# Firebase for flash watch records

This folder holds what the spawn-at developers' Firebase project needs: the Firestore rules
(`firestore.rules`), the Firebase CLI settings (`firebase.json`) and the rules tests
(`tests/`). spawn-at sends a flash watch record here only when the user has turned on both the
flash watch and sending (`spawn-at flash-watch send on`). See the guide pages "Flash watch" and
"Flash watch: what is sent".

No project exists yet. Until the owner creates one and pastes its id into the code, every build
has nowhere to send to: `FIREBASE_PROJECT_ID` is `None`, `flash-watch send on` says so, and the
install question about sending is not asked.

## What the database holds

- `flash_records/<record id>`: one document per record. 15 fields that can be filtered in the
  console (`install_id`, `hour_unix_ms`, `app`, `spawn_at_version`, `backend`, `verdict`,
  `reason`, `window_kind`, `shell_version`, `extension_protocol`, `first_frame_flash`,
  `cause_guess`, `record_id`, `record_schema`, `upload_schema`), one `detail` string with the
  rest of the record as JSON, and `received`, the server's time.
- `deletion_requests/<install id>`: one document per `spawn-at flash-watch forget`.

The rules let anyone create a document that passes their checks. Nobody can read, change or
delete anything through the client API. The owner reads the data in the Firebase console, which
skips the rules.

## Owner steps: create the project (about 15 minutes)

These steps are for Harsh. Nothing here was done by the automated run; it sent nothing to any
real server.

1. Go to <https://console.firebase.google.com/>, sign in, and choose **Create a project**.
   Name it, for example, `spawn-at-flash`. Note the **project id** shown under the name (for
   example `spawn-at-flash` or `spawn-at-flash-1a2b3`). Google Analytics is not needed: turn it
   off.
2. Stay on the free **Spark** plan. Do not add a billing account. The free quota per day is
   20,000 document writes, 50,000 reads and 20,000 deletes, and 1 GiB stored (READ,
   <https://firebase.google.com/docs/firestore/quotas>, 26 Dec 2026; quotas reset around
   midnight Pacific time). With no billing account there is nothing to charge, so abuse can use
   up the day's quota but cannot cost money. What Firestore does with requests past the quota
   is not on that page; GUESS: they are refused until the reset, which the sender treats as
   "try later".
3. In the left menu choose **Build > Firestore Database > Create database**. Pick the
   **Standard** edition if asked, a location near most users (it cannot be changed later), and
   **Start in production mode** (everything refused until the rules are published).
4. Publish the rules. Either:
   - in the console, **Firestore Database > Rules**, replace the text with the whole of
     `firebase/firestore.rules` and press **Publish**; or
   - with the Firebase CLI (`npm install -g firebase-tools`; it needs Java 25 or newer only for
     the emulator, not for deploying): from this folder run
     `firebase login`, then `firebase deploy --only firestore --project <project id>`. That
     publishes the rules and `firestore.indexes.json`, which turns off indexing of `detail`
     (an indexed value over 1500 bytes is cut short in the index, and nobody filters on it).
     With the console instead, add the same exemption under **Indexes > Single field**.
5. Get the Web API key: **Project settings** (the gear) **> General > Web API key**. If no key is
   shown, add a web app (**Add app > Web**, any nickname, no hosting) and the key appears. The key
   is not a secret: it only names the project. Optionally, in Google Cloud console **APIs &
   Services > Credentials**, restrict that key to the **Cloud Firestore API**.
6. Paste both into `crates/spawn-at-core/src/flash_send.rs`:

   ```rust
   pub const FIREBASE_PROJECT_ID: Option<&str> = Some("<project id>");
   pub const FIREBASE_API_KEY: Option<&str> = Some("<web api key>");
   ```

   In the same commit, change the line `assert_eq!(FIREBASE_PROJECT_ID, None);` in
   `crates/spawn-at-core/src/flash_send/tests.rs` (it fails on purpose once an id is pasted) to
   `assert_eq!(FIREBASE_PROJECT_ID, Some("<project id>"));`.
7. Test against the real project from your own computer before any release. Build, then:
   `spawn-at flash-watch on`, `spawn-at flash-watch send on`, spawn one window, and run
   `spawn-at flash-watch send now`. The console should show one document in `flash_records`.
   Then `spawn-at flash-watch forget` and check `deletion_requests`.
8. Ship it the usual way: PR, merge, pull `main`, then tag. A build sends only after this.

Not available without billing: TTL deletes, the automatic expiry of old documents (READ, same
quotas page). Managed export (`gcloud firestore export`) probably needs billing too (unverified).
Old records are deleted by hand or by an admin script.

## Owner steps: answer a deletion request

`spawn-at flash-watch forget` stores `deletion_requests/<install id>`. For each one:

1. In **Firestore Database > Data**, open `flash_records` and **Filter** by `install_id` equal to
   the request's id.
2. Delete every document listed, then delete the request itself.

The console deletes one document at a time. If requests become common, a small admin script
(Firebase Admin SDK, run by the owner, outside this repo's shipped code) can do both steps. Not
written yet.

## Reading the data

Filter in the console on the envelope fields (for example `verdict == flash` and
`window_kind == XWayland`). For anything inside `detail` (stage timing, memory, load, graphics
devices), read the documents with the Admin SDK and parse the `detail` JSON. Not written yet.

## Run the rules tests

The tests need the Firestore emulator: firebase-tools 16 and Java 25 or newer. From this folder:

```sh
firebase emulators:exec --only firestore --project demo-spawn-at 'node --test tests/rules_test.mjs'
```

`emulators:exec` starts a fresh emulator for each run. A long-running emulator's rules hot
reload stopped applying changes after a few quick saves in flash-firebase-01, so do not trust a
reload. `tests/upload_fields.json` is the exact document this build sends for the shared flash
fixture; rewrite it with `SPAWN_AT_WRITE_FIXTURES=1 cargo test -p spawn-at-core flash_send`.

To point a debug build at the emulator (never at any other server):

```sh
SPAWN_AT_FLASH_SEND_EMULATOR=127.0.0.1:8080 SPAWN_AT_FLASH_SEND_PROJECT=demo-spawn-at \
  spawn-at flash-watch send now
```

The build refuses any emulator address that is not loopback and any project that does not
start with `demo-`.
