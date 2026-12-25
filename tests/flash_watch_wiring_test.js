import test from 'node:test';
import assert from 'node:assert/strict';
import { register } from 'node:module';

// The flash watch wired into the extension: the validator keeps or drops the key, a batch whose
// Uncloak carries a key starts a watch at the reveal (and one without a key does not), and
// disable ends a running watch. The Shell calls (flash_capture.js) are replaced by a fake
// module on the extension; the real ones ran only in the private Shell rig.

register('./gi_loader.js', import.meta.url);

globalThis.global = {
    stage: {
        add_child: () => {}, remove_child: () => {}, connect: () => 1, disconnect: () => {},
        get_key_focus: () => null, set_key_focus: () => {},
    },
    display: {
        connect: () => 1, disconnect: () => {}, get_n_monitors: () => 1,
        get_monitor_geometry: () => ({ x: 0, y: 0, width: 1920, height: 1080 }),
        get_workspace_manager: () => ({
            get_active_workspace: () => ({
                get_work_area_for_monitor: () => ({ x: 0, y: 40, width: 1920, height: 1040 }),
            }),
        }),
        get_tab_list: () => [], unset_input_focus: () => {},
    },
    window_manager: { connect: () => 1, disconnect: () => {}, get_window_actor_for_meta_window: () => null },
    backend: { get_monitor_manager: () => null },
    get_current_time: () => Date.now(),
    get_pointer: () => [500, 500],
};

const { default: SpawnAtExtension } = await import('../assets/gnome/modern/extension.js');
const { validateInstructions } = await import('../assets/gnome/modern/validator.js');

function createWindow() {
    const frameRect = { x: 50, y: 90, width: 400, height: 300 };
    const handlers = new Map();
    let next = 1;
    const connect = (sig, cb) => { const id = next++; handlers.set(id, { sig, cb }); return id; };
    const window = {
        get_frame_rect: () => ({ ...frameRect }), get_buffer_rect: () => ({ ...frameRect }),
        get_id: () => 301, get_pid: () => 7001, get_wm_class: () => 'test.flash', get_client_type: () => 0,
        get_monitor: () => 0,
        get_work_area_current_monitor: () => ({ x: 0, y: 40, width: 1920, height: 1040 }),
        get_work_area_for_monitor: () => ({ x: 0, y: 40, width: 1920, height: 1040 }),
        move_resize_frame: () => {}, move_frame: () => {},
        connect, disconnect: id => handlers.delete(id), handlers,
        has_focus: () => true, raise: () => {}, activate: () => {}, unminimize: () => {}, delete: () => {},
    };
    const actor = {
        opacity: 255, get_stage: () => globalThis.global.stage, is_destroyed: () => false,
        connect, disconnect: id => handlers.delete(id), remove_all_transitions: () => {},
    };
    return { window, actor, handlers };
}

/** A fake flash_capture.js: records calls, returns a 120x100 picture, keeps results in memory. */
function fakeCapture() {
    const calls = [];
    const results = [];
    const px = { width: 120, height: 100, data: new Uint8Array(120 * 100 * 4).fill(90) };
    for (let i = 3; i < px.data.length; i += 4)
        px.data[i] = 255; // opaque grey, so "clean" and not "dark or clear"
    return {
        calls, results,
        capture: () => { calls.push('capture'); return { handle: px, width: 120, height: 100 }; },
        shrink: async h => { calls.push('shrink'); return h; },
        dropHandle: () => calls.push('drop'),
        readMoment: () => { calls.push('moment'); return { loadavg: '1.00 1.00 1.00 1/1 1' }; },
        writeResult: (key, obj) => results.push({ key, obj }),
        shellVersion: () => '50.1',
    };
}

const batch = uncloak => JSON.stringify(['Cloak', uncloak]);

test('validator: a valid flash_watch key on Uncloak is kept', () => {
    const [, u] = validateInstructions(batch({ Uncloak: { wake: true, flash_watch: 'fw-12-34' } }));
    assert.deepEqual(u, { name: 'Uncloak', args: { wake: true, flash_watch: 'fw-12-34' } });
});

test('validator: a bad flash_watch key is dropped and the batch still validates', () => {
    for (const bad of ['../../x', '', 'a b', 42, null, 'x'.repeat(65)]) {
        const [, u] = validateInstructions(batch({ Uncloak: { wake: true, flash_watch: bad } }));
        assert.deepEqual(u, { name: 'Uncloak', args: { wake: true } }, `key ${JSON.stringify(bad)}`);
    }
});

test('validator: a plain Uncloak validates to exactly what it did before protocol 8', () => {
    const [, u] = validateInstructions(batch('Uncloak'));
    assert.deepEqual(u, { name: 'Uncloak', args: {} });
    const [, v] = validateInstructions(batch({ Uncloak: { wake: false } }));
    assert.deepEqual(v, { name: 'Uncloak', args: { wake: false } });
});

async function runBatch(uncloak, { keepEnabled = false } = {}) {
    const ext = new SpawnAtExtension({ path: '/dummy' });
    ext.enable();
    const fake = fakeCapture();
    // The real module's import (started by enable) must settle first, or it replaces the fake.
    await ext._flashCaptureLoad;
    ext._flashCapture = fake;
    const tags = [];
    const orig = ext.logTime.bind(ext);
    ext.logTime = (tag, extra, win) => { tags.push(`${tag} ${extra}`); orig(tag, extra, win); };
    const { window, actor, handlers } = createWindow();
    await ext._runBatch(window, actor, validateInstructions(batch(uncloak)));
    if (!keepEnabled)
        ext.disable();
    return { ext, fake, tags, handlers };
}

test('a batch whose Uncloak carries a key starts a watch at the reveal, with the window kind', async () => {
    const { ext, fake, tags } = await runBatch({ Uncloak: { wake: true, flash_watch: 'fw-1' } }, { keepEnabled: true });
    assert.equal(ext._flashWatch.active, 1);
    assert.deepEqual(fake.calls.slice(0, 2), ['moment', 'capture']);
    const start = tags.find(t => t.startsWith('FLASH_WATCH_START'));
    assert.equal(start, 'FLASH_WATCH_START key=fw-1 kind=NativeWayland');
    assert.ok(tags.indexOf('UNCLOAK_4D_REVEAL' + tags.find(t => t.startsWith('UNCLOAK_4D_REVEAL')).slice(17)) <
        tags.indexOf(start), 'the watch starts after the reveal line');
    ext.disable();
    assert.equal(ext._flashWatch.active, 0, 'disable ends the watch');
    assert.equal(fake.results.length, 0, 'an ended watch writes nothing');
});

test('a batch without a key starts no watch and calls no capture', async () => {
    const { fake, tags } = await runBatch('Uncloak');
    assert.equal(fake.calls.length, 0);
    assert.ok(!tags.some(t => t.startsWith('FLASH_WATCH')));
});

test('the watch writes its result through the capture module when it ends', async () => {
    const { ext, fake } = await runBatch({ Uncloak: { wake: true, flash_watch: 'fw-2' } }, { keepEnabled: true });
    await new Promise(resolve => setTimeout(resolve, 700));
    await new Promise(resolve => setImmediate(resolve));
    assert.equal(fake.results.length, 1);
    const r = fake.results[0].obj;
    assert.equal(r.key, 'fw-2');
    assert.equal(r.protocol, 8);
    assert.equal(r.window_kind, 'NativeWayland');
    // a grey 90/90/90 picture that never changes is not dark: clean
    assert.equal(r.verdict, 'clean');
    ext.disable();
});

test('without the capture module the watch records the error, it does not throw into the batch', async () => {
    const ext = new SpawnAtExtension({ path: '/dummy' });
    ext.enable();
    await ext._flashCaptureLoad;
    ext._flashCapture = null;
    ext._flashCaptureError = 'no gi://Shell';
    const { window, actor } = createWindow();
    await ext._runBatch(window, actor, validateInstructions(batch({ Uncloak: { wake: true, flash_watch: 'fw-3' } })));
    const w = ext._flashWatch._watches.get('fw-3');
    assert.ok(w.errors.some(e => e.includes('capture module not loaded: no gi://Shell')), JSON.stringify(w.errors));
    ext.disable();
});
