// The Firestore rules (firebase/firestore.rules) in the Firestore emulator.
//
// Needs a running emulator; it is not part of `node --test tests/*.js`. Run:
//   cd firebase && firebase emulators:exec --only firestore --project demo-spawn-at \
//     'node --test tests/'
// or, with an emulator already running on 127.0.0.1:8080:
//   FIRESTORE_EMULATOR_HOST=127.0.0.1:8080 node --test firebase/tests/
//
// The good document is tests/upload_fields.json, written by spawn-at-core from the same Upload
// the CLI sends (test_the_rules_fixture_is_what_this_build_sends), with fresh ids and the current
// hour. Every other case changes one thing in it and expects a refusal. No library: plain fetch
// on the emulator's REST API. "Bearer owner" is the emulator's admin token, which skips the rules,
// and is used only to look at what was stored.

import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { randomBytes } from 'node:crypto';

const HOST = process.env.FIRESTORE_EMULATOR_HOST ?? '127.0.0.1:8080';
const PROJECT = process.env.GCLOUD_PROJECT ?? 'demo-spawn-at';
const BASE = `http://${HOST}/v1/projects/${PROJECT}/databases/(default)/documents`;
const FIELDS = JSON.parse(readFileSync(new URL('./upload_fields.json', import.meta.url), 'utf8'));

const hexId = () => randomBytes(16).toString('hex');
const nowHour = () => Math.floor(Date.now() / 3600000) * 3600000;

/** A good upload's fields, with fresh ids and this hour. */
function good() {
    const f = structuredClone(FIELDS);
    const rid = hexId();
    f.record_id = { stringValue: rid };
    f.install_id = { stringValue: hexId() };
    f.hour_unix_ms = { integerValue: String(nowHour()) };
    return { rid, f };
}

/** The commit the CLI sends: create only, `received` set to the server's time. */
async function commit(collection, id, fields, { transform = true, auth } = {}) {
    const write = {
        update: { name: `projects/${PROJECT}/databases/(default)/documents/${collection}/${id}`, fields },
        currentDocument: { exists: false },
    };
    if (transform)
        write.updateTransforms = [{ fieldPath: 'received', setToServerValue: 'REQUEST_TIME' }];
    const headers = { 'Content-Type': 'application/json' };
    if (auth)
        headers.Authorization = auth;
    const r = await fetch(`${BASE}:commit`, { method: 'POST', headers, body: JSON.stringify({ writes: [write] }) });
    return { status: r.status, body: await r.text() };
}

async function ownerGet(path) {
    const r = await fetch(`${BASE}/${path}`, { headers: { Authorization: 'Bearer owner' } });
    return { status: r.status, json: r.status === 200 ? await r.json() : null };
}

async function expectRefused(collection, id, fields, opts) {
    const r = await commit(collection, id, fields, opts);
    assert.equal(r.status, 403, `expected 403, got ${r.status}: ${r.body.slice(0, 300)}`);
    assert.match(r.body, /PERMISSION_DENIED/);
    assert.equal((await ownerGet(`${collection}/${id}`)).status, 404, 'nothing was stored');
}

test('a good upload is stored with the server time', async () => {
    const { rid, f } = good();
    const r = await commit('flash_records', rid, f);
    assert.equal(r.status, 200, r.body);
    const got = await ownerGet(`flash_records/${rid}`);
    assert.equal(got.status, 200);
    assert.ok(got.json.fields.received.timestampValue, 'received is a server timestamp');
    assert.equal(got.json.fields.app.stringValue, 'google-chrome');
});

test('the same record sent twice is stored once and the retry is refused', async () => {
    const { rid, f } = good();
    assert.equal((await commit('flash_records', rid, f)).status, 200);
    const again = await commit('flash_records', rid, f);
    // Seen in emulator v1.23.0: the precondition fails before the rules run (see findings.md).
    assert.notEqual(again.status, 200, again.body);
    console.log(`retry of an existing record: HTTP ${again.status} ${again.body.replace(/\s+/g, ' ').slice(0, 200)}`);
});

test('nobody can read, list, change or delete records', async () => {
    const { rid, f } = good();
    assert.equal((await commit('flash_records', rid, f)).status, 200);
    const get = await fetch(`${BASE}/flash_records/${rid}`);
    assert.equal(get.status, 403);
    const list = await fetch(`${BASE}/flash_records`);
    assert.equal(list.status, 403);
    const del = await fetch(`${BASE}/flash_records/${rid}`, { method: 'DELETE' });
    assert.equal(del.status, 403);
    const patch = await fetch(`${BASE}/flash_records/${rid}?updateMask.fieldPaths=app`, {
        method: 'PATCH',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ fields: { app: { stringValue: 'firefox' } } }),
    });
    assert.equal(patch.status, 403);
    assert.equal((await ownerGet(`flash_records/${rid}`)).json.fields.app.stringValue, 'google-chrome');
});

test('an extra field or a missing field is refused', async () => {
    let { rid, f } = good();
    f.window_title = { stringValue: 'secret.txt - gedit' };
    await expectRefused('flash_records', rid, f);
    ({ rid, f } = good());
    delete f.detail;
    await expectRefused('flash_records', rid, f);
    ({ rid, f } = good());
    delete f.cause_guess;
    await expectRefused('flash_records', rid, f);
});

test('a string over its limit is refused', async () => {
    let { rid, f } = good();
    f.detail = { stringValue: 'x'.repeat(6001) };
    await expectRefused('flash_records', rid, f);
    ({ rid, f } = good());
    f.app = { stringValue: 'a'.repeat(33) };
    await expectRefused('flash_records', rid, f);
    ({ rid, f } = good());
    f.spawn_at_version = { stringValue: 'v'.repeat(81) };
    await expectRefused('flash_records', rid, f);
    // Exactly at the limit is fine.
    ({ rid, f } = good());
    f.detail = { stringValue: 'x'.repeat(6000) };
    f.spawn_at_version = { stringValue: 'v'.repeat(80) };
    for (const k of ['app', 'backend', 'reason', 'window_kind', 'shell_version'])
        f[k] = { stringValue: 'a'.repeat(32) };
    const r = await commit('flash_records', rid, f);
    assert.equal(r.status, 200, r.body);
});

test('wrong types and values are refused', async () => {
    const cases = [
        f => { f.verdict = { stringValue: 'maybe' }; },
        f => { f.upload_schema = { integerValue: '2' }; },
        f => { f.record_schema = { stringValue: '2' }; },
        f => { f.extension_protocol = { stringValue: '8' }; },
        f => { f.first_frame_flash = { integerValue: '1' }; },
        f => { f.cause_guess = { stringValue: 'yes' }; },
        f => { f.cause_guess = { nullValue: null }; },
        f => { f.install_id = { stringValue: 'not-hex' }; },
        f => { f.install_id = { stringValue: 'A'.repeat(32) }; },
        f => { f.detail = { mapValue: { fields: { a: { stringValue: 'x' } } } }; },
        f => { f.detail = { nullValue: null }; },
        f => { f.app = { nullValue: null }; },
    ];
    for (const change of cases) {
        const { rid, f } = good();
        change(f);
        await expectRefused('flash_records', rid, f);
    }
});

test('optional envelope fields may be null', async () => {
    const { rid, f } = good();
    for (const k of ['reason', 'window_kind', 'shell_version', 'extension_protocol', 'first_frame_flash'])
        f[k] = { nullValue: null };
    const r = await commit('flash_records', rid, f);
    assert.equal(r.status, 200, r.body);
});

test('the document id must be the record id', async () => {
    const { f } = good();
    await expectRefused('flash_records', hexId(), f);
});

test('the hour must be whole, not in the future and at most 90 days old', async () => {
    let { rid, f } = good();
    f.hour_unix_ms = { integerValue: String(nowHour() + 1) };
    await expectRefused('flash_records', rid, f);
    ({ rid, f } = good());
    f.hour_unix_ms = { integerValue: String(nowHour() + 3600000) };
    await expectRefused('flash_records', rid, f);
    ({ rid, f } = good());
    f.hour_unix_ms = { integerValue: String(nowHour() - 91 * 86400000) };
    await expectRefused('flash_records', rid, f);
    ({ rid, f } = good());
    f.hour_unix_ms = { integerValue: String(nowHour() - 89 * 86400000) };
    assert.equal((await commit('flash_records', rid, f)).status, 200);
});

test('received must be the server time, not a time the client chose', async () => {
    let { rid, f } = good();
    await expectRefused('flash_records', rid, f, { transform: false });
    ({ rid, f } = good());
    f.received = { timestampValue: new Date().toISOString() };
    await expectRefused('flash_records', rid, f, { transform: false });
});

test('a deletion request is stored once per install id', async () => {
    const iid = hexId();
    const fields = () => ({
        upload_schema: { integerValue: '1' },
        install_id: { stringValue: iid },
        hour_unix_ms: { integerValue: String(nowHour()) },
    });
    const r = await commit('deletion_requests', iid, fields());
    assert.equal(r.status, 200, r.body);
    assert.notEqual((await commit('deletion_requests', iid, fields())).status, 200);
    assert.equal((await fetch(`${BASE}/deletion_requests/${iid}`)).status, 403);
    const other = hexId();
    await expectRefused('deletion_requests', other, fields());
    const extra = { ...fields(), install_id: { stringValue: other }, note: { stringValue: 'x' } };
    await expectRefused('deletion_requests', other, extra);
});

test('any other collection is refused', async () => {
    const { rid, f } = good();
    await expectRefused('notes', rid, f);
});
