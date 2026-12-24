import test from 'node:test';
import assert from 'node:assert/strict';

import {
    MarkerGate, cleanPicture, MARKER_CAP_MS, MARKER_ANSWER_MS,
} from '../assets/gnome/modern/marker.js';
import { validateInstruction } from '../assets/gnome/modern/validator.js';

// The Shell's half of the X11 marker with a fake host: a manual clock, timers and signals. The
// helper's half (src/platform/linux/x11_marker) needs an X server and is not covered here.

const HELPER = ':1.42';

function setup({ description = '0x1c00007 (Calculator)', buffer = { width: 410, height: 666 } } = {}) {
    let now = 1000, nextId = 1;
    const timers = new Map(), signals = new Map(), emitted = [], logs = [];
    const host = {
        nowMs: () => now,
        addTimer: (ms, cb) => { timers.set(nextId, { at: now + ms, cb }); return nextId++; },
        removeTimer: id => timers.delete(id),
        tryConnect: (target, signal, cb) => { signals.set(nextId, { target, signal, cb }); return nextId++; },
        safeDisconnect: (_target, id) => signals.delete(id),
        logTime: (tag, extra, window) => logs.push({ tag, extra, window }),
        emit: (name, helper, numbers) => emitted.push([name, helper, ...numbers]),
    };
    const window = { get_description: () => description, get_buffer_rect: () => buffer };
    const actor = {};
    const gate = new MarkerGate(host);
    return {
        gate, window, actor, buffer, timers, signals, emitted, logs,
        arm: () => gate.arm(window, actor, HELPER),
        fire: name => { for (const s of [...signals.values()]) if (s.signal === name) s.cb(); },
        /** Moves the clock in steps of 1 ms and runs what is due. */
        run(ms) {
            for (const end = now + ms; now < end;) {
                now++;
                for (const [id, t] of [...timers])
                    if (t.at <= now) { timers.delete(id); t.cb(); }
            }
        },
    };
}

/** Collects the result of a wait without blocking the test. */
async function resultOf(promise) {
    const pending = Symbol('pending');
    await null;
    const r = await Promise.race([promise, new Promise(done => setImmediate(done, pending))]);
    return r === pending ? 'pending' : r;
}

test('the second picture after the drawing is clean, whatever came before', () => {
    assert.equal(cleanPicture([], { draw: 100, quiet: 0 }), null);
    assert.equal(cleanPicture([90, 101], { draw: 100, quiet: 5 }), null, 'one picture may be an old one');
    assert.equal(cleanPicture([101, 117], { draw: 100, quiet: 5 }), 'second');
});

test('the first picture is clean only after a quiet time with a picture in it', () => {
    assert.equal(cleanPicture([80, 101], { draw: 100, quiet: 30 }), 'first');
    assert.equal(cleanPicture([80, 101], { draw: 100, quiet: 24 }), null, 'quiet for less than 25 ms');
    assert.equal(cleanPicture([60, 101], { draw: 100, quiet: 30 }), null, 'the last picture came before the quiet time');
    assert.equal(cleanPicture([80], { draw: 100, quiet: 30 }), null, 'nothing after the drawing');
});

test('arm sends the X11 id and the buffer size to the one helper', () => {
    const s = setup();
    assert.ok(s.arm());
    assert.deepEqual(s.emitted, [['X11MarkerArm', HELPER, 0x1c00007, 410, 666]]);
});

test('a window without an X11 id is not marked', () => {
    const s = setup({ description: 'W12' });
    assert.equal(s.arm(), null);
    assert.deepEqual(s.emitted, []);
    assert.equal(s.signals.size, 0);
});

test('the window is held until the picture is ready and has reached Mutter', async () => {
    const s = setup();
    const wait = s.gate.wait(s.arm());
    s.gate.report(0x1c00007, 'watching', 410, 666, 0, 0);
    s.run(50);
    s.fire('damaged');
    assert.equal(await resultOf(wait), 'pending', 'a picture alone says nothing');
    s.gate.report(0x1c00007, 'ready', 410, 666, 1051, 5);
    s.run(2);
    s.fire('damaged');
    assert.equal(await resultOf(wait), 'pending');
    s.run(16);
    s.fire('damaged');
    assert.equal(await resultOf(wait), 'drawn');
    assert.deepEqual(s.emitted.at(-1), ['X11MarkerShown', HELPER, 0x1c00007]);
    assert.equal(s.signals.size, 0, 'signals disconnected');
    assert.equal(s.timers.size, 0, 'no timer left');
    assert.match(s.logs[0].extra, /reason=drawn rule=second/);
});

test('ready for another size does not show the window', async () => {
    const s = setup();
    const wait = s.gate.wait(s.arm());
    s.gate.report(0x1c00007, 'ready', 800, 600, 1000, 0);
    s.run(2);
    s.fire('damaged');
    s.fire('damaged');
    assert.equal(await resultOf(wait), 'pending');
    s.gate.report(0x1c00007, 'ready', 410, 666, 1000, 0);
    assert.equal(await resultOf(wait), 'drawn');
});

test('"watching" after "ready" takes the ready back', async () => {
    const s = setup();
    const wait = s.gate.wait(s.arm());
    s.gate.report(0x1c00007, 'ready', 410, 666, 1000, 0);
    s.gate.report(0x1c00007, 'watching', 410, 666, 1000, 0);
    s.fire('damaged');
    s.fire('damaged');
    assert.equal(await resultOf(wait), 'pending');
});

test('a silent helper gives way to the texture gate, a helper that cannot do it at once', async () => {
    const silent = setup();
    const a = silent.gate.wait(silent.arm());
    silent.run(MARKER_ANSWER_MS - 1);
    assert.equal(await resultOf(a), 'pending');
    silent.run(8);
    assert.equal(await resultOf(a), 'no-answer');

    const unable = setup();
    const b = unable.gate.wait(unable.arm());
    unable.gate.report(0x1c00007, 'unsupported', 410, 666, 0, 0);
    assert.equal(await resultOf(b), 'unsupported');
});

test('no window stays hidden longer than 2000 ms', async () => {
    assert.equal(MARKER_CAP_MS, 2000);
    const s = setup();
    const wait = s.gate.wait(s.arm());
    s.gate.report(0x1c00007, 'watching', 410, 666, 0, 0);
    s.run(1999);
    assert.equal(await resultOf(wait), 'pending');
    s.run(4);
    assert.equal(await resultOf(wait), 'cap');
});

test('a window closed while hidden ends the wait and is not touched again', async () => {
    const s = setup();
    const mark = s.arm();
    const wait = s.gate.wait(mark);
    s.fire('unmanaged');
    assert.equal(await resultOf(wait), 'gone');
    assert.equal(mark.gone, true);
    assert.equal(s.logs[0].window, null, 'the logger must not read a closed window');
    assert.equal(s.timers.size, 0);
});

test('reports for unknown windows and unknown states are ignored', () => {
    const s = setup();
    const mark = s.arm();
    s.gate.report(0x99, 'ready', 410, 666, 1, 1);
    s.gate.report(0x1c00007, 'READY', 410, 666, 1, 1);
    assert.equal(mark.report, null);
});

test('disabling the extension tells the helper to leave every window alone', () => {
    const s = setup();
    s.arm();
    s.gate.destroy();
    assert.deepEqual(s.emitted.at(-1), ['X11MarkerShown', HELPER, 0x1c00007]);
    assert.equal(s.signals.size, 0);
});

test('the validator keeps a unique bus name and drops everything else', () => {
    const wait = args => validateInstruction({ WaitForCommit: { timeout_ms: 300, ...args } }).args;
    assert.deepEqual(wait({ x11_marker: ':1.42' }), { timeout_ms: 300, x11_marker: ':1.42' });
    for (const bad of ['org.gnome.Shell', '', ':1', true, 7, null, ':1.42 '])
        assert.deepEqual(wait({ x11_marker: bad }),
            { timeout_ms: 300, ignored: [`x11_marker=${JSON.stringify(bad)}`] });
});
