import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';

import { makeFixtures } from './fixtures/flash_watch/make_fixtures.mjs';

// The result files that the Rust side parses (crates/spawn-at-core/src/flash_watch/tests.rs)
// must be what flash_watch.js writes today. A change to the result format fails here until the
// fixtures are made again (node tests/fixtures/flash_watch/make_fixtures.mjs) and the Rust
// tests pass on them.

test('the committed flash-watch result fixtures equal what flash_watch.js writes now', async () => {
    const made = await makeFixtures();
    for (const [name, text] of Object.entries(made)) {
        const committed = readFileSync(new URL(`./fixtures/flash_watch/${name}`, import.meta.url), 'utf8');
        assert.equal(committed, text, `${name} is out of date`);
    }
});

test('the flash fixture is a first-frame flash and the clean one is clean', async () => {
    const made = await makeFixtures();
    const flash = JSON.parse(made['result_flash.json']);
    const clean = JSON.parse(made['result_clean.json']);
    assert.equal(flash.verdict, 'flash');
    assert.equal(flash.first_frame_flash, true);
    assert.equal(clean.verdict, 'clean');
});
