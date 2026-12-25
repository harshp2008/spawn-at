import test from 'node:test';
import assert from 'node:assert/strict';

import { FlashWatch, WATCH, KEY_RE, RESULT_SCHEMA, stageSummary, SLOW_GAP_MS, MAX_STAGE_PAINTS } from '../assets/gnome/modern/flash_watch.js';

// The flash watch's lifecycle with a fake host: a manual clock, timers, idle callbacks and
// signal handlers that the test fires by hand. A "picture" here is a small RGBA frame that the
// fake capture returns as its handle and the fake shrink hands back unchanged. What a real Shell
// captures is covered by the rig run (docs/evidence/flash-diagnostics-01), not here.

// 120x100 has a shrink of 1; the 46 px top band leaves rows 46 to 99 compared. A frame lower
// than 47 px would compare nothing and pass every flash as clean.
function frame(rgba, w = 120, h = 100) {
    const data = new Uint8Array(w * h * 4);
    for (let i = 0; i < w * h; i++)
        data.set(rgba, i * 4);
    return { width: w, height: h, data };
}
const GREEN = [38, 115, 77, 255];
const WHITE = [255, 255, 255, 255];

function makeHost() {
    let now = 1000;
    let nextId = 1;
    const timers = new Map();
    const idles = new Map();
    const handlers = new Map(); // id -> { target, signal, cb }
    const results = [];
    const logs = [];
    const dropped = [];
    const host = {
        timers, idles, handlers, results, logs, dropped,
        picture: frame(GREEN),
        failCapture: false,
        failShrink: false,
        momentCalls: 0,
        get now() { return now; },
        advance(ms) {
            now += ms;
            // fire due timers in order
            for (;;) {
                const due = [...timers.entries()].filter(([, t]) => t.at <= now).sort((a, b) => a[1].at - b[1].at);
                if (due.length === 0)
                    break;
                const [id, t] = due[0];
                timers.delete(id);
                t.cb();
            }
        },
        runIdles() {
            for (const [id, cb] of [...idles.entries()]) {
                idles.delete(id);
                cb();
            }
        },
        emit(target, signal) {
            for (const h of [...handlers.values()])
                if (h.target === target && h.signal === signal)
                    h.cb();
        },
        nowMs: () => now,
        addTimer: (ms, cb) => { const id = nextId++; timers.set(id, { at: now + ms, cb }); return id; },
        removeTimer: id => timers.delete(id),
        idle: cb => { const id = nextId++; idles.set(id, cb); return id; },
        removeIdle: id => idles.delete(id),
        connect: (target, signal, cb) => { const id = nextId++; handlers.set(id, { target, signal, cb }); return id; },
        disconnect: (_t, id) => handlers.delete(id),
        capture: () => {
            if (host.failCapture)
                throw new Error('no texture');
            const p = host.picture;
            return { handle: p, width: p.width, height: p.height };
        },
        shrink: async handle => {
            if (host.failShrink)
                throw new Error('encode failed');
            return handle;
        },
        dropHandle: h => dropped.push(h),
        readMoment: () => { host.momentCalls++; return { loadavg: '0.50 0.40 0.30 1/200 999\n' }; },
        writeResult: (key, obj) => results.push({ key, obj }),
        shellVersion: () => '50.1',
        log: (tag, extra) => logs.push(`${tag} ${extra}`),
    };
    return host;
}

const WIN = { name: 'window' };
const ACTOR = { name: 'actor' };

/** Lets the async _finish run to its end. */
const settle = () => new Promise(resolve => setImmediate(resolve));

test('keys: only short plain names are accepted', () => {
    assert.ok(KEY_RE.test('fw-1234-1700000000000'));
    assert.ok(!KEY_RE.test(''));
    assert.ok(!KEY_RE.test('../etc/passwd'));
    assert.ok(!KEY_RE.test('a b'));
    assert.ok(!KEY_RE.test('x'.repeat(65)));
    const h = makeHost();
    const fw = new FlashWatch(h);
    assert.equal(fw.start(WIN, ACTOR, '../x', {}), false);
    assert.equal(h.results.length, 0);
    assert.equal(h.handlers.size, 0);
});

test('a window that never redraws: one picture plus the end picture, clean, ends at minMs', async () => {
    const h = makeHost();
    const fw = new FlashWatch(h);
    assert.equal(fw.start(WIN, ACTOR, 'k1', { kind: 'NativeWayland', protocol: 8 }), true);
    h.advance(WATCH.minMs - 1);
    assert.equal(h.results.length, 0);
    h.advance(1);
    await settle();
    assert.equal(h.results.length, 1);
    const r = h.results[0].obj;
    assert.equal(r.schema, RESULT_SCHEMA);
    assert.equal(r.key, 'k1');
    assert.equal(r.verdict, 'clean');
    assert.equal(r.captures, 2);
    assert.equal(r.window_kind, 'NativeWayland');
    assert.equal(r.protocol, 8);
    assert.equal(r.shell_version, '50.1');
    assert.equal(r.quiet, true);
    assert.equal(r.watch_ms, WATCH.minMs);
    assert.deepEqual(r.frame_size, [120, 100]);
    assert.equal(r.moment.loadavg.startsWith('0.50'), true);
    assert.equal(h.handlers.size, 0, 'every handler is disconnected');
    assert.equal(fw.active, 0);
    assert.equal(h.dropped.length, 2, 'both pictures are dropped');
});

test('white first, then the content: a flash on the first frame', async () => {
    const h = makeHost();
    const fw = new FlashWatch(h);
    h.picture = frame(WHITE);
    fw.start(WIN, ACTOR, 'k2', { kind: 'XWayland' });
    h.advance(120);
    h.picture = frame(GREEN);
    h.emit(ACTOR, 'damaged');
    h.runIdles();
    h.advance(WATCH.minMs);
    await settle();
    const r = h.results[0].obj;
    assert.equal(r.verdict, 'flash');
    assert.equal(r.first_frame_flash, true);
    assert.equal(r.flash_frames, 1);
    assert.equal(r.worst.size_class, 'large');
    assert.equal(r.worst.t_ms, 0);
    assert.equal(r.damage_events, 1);
    assert.equal(r.captures, 3);
});

test('a redraw near minMs moves the end until the window has been quiet for quietMs', async () => {
    const h = makeHost();
    const fw = new FlashWatch(h);
    fw.start(WIN, ACTOR, 'k3', {});
    h.advance(WATCH.minMs - 50);
    h.emit(ACTOR, 'damaged');
    h.runIdles();
    h.advance(50); // minMs reached, but quiet for 50 ms only
    assert.equal(h.results.length, 0);
    h.advance(WATCH.quietMs - 50 - 1);
    assert.equal(h.results.length, 0);
    h.advance(1);
    await settle();
    assert.equal(h.results[0].obj.watch_ms, WATCH.minMs - 50 + WATCH.quietMs);
    assert.equal(h.results[0].obj.quiet, true);
});

test('a window that redraws all the time is cut at hardMs and cannot be judged', async () => {
    const h = makeHost();
    const fw = new FlashWatch(h);
    fw.start(WIN, ACTOR, 'k4', {});
    let flip = false;
    for (let t = 0; t < WATCH.hardMs + 100 && h.results.length === 0; t += 16) {
        flip = !flip;
        h.picture = frame(flip ? WHITE : GREEN);
        h.emit(ACTOR, 'damaged');
        h.runIdles();
        h.advance(16);
    }
    await settle();
    const r = h.results[0].obj;
    assert.equal(r.verdict, 'cannot_judge');
    assert.equal(r.reason, 'still-changing');
    assert.equal(r.quiet, false);
    assert.ok(r.watch_ms >= WATCH.hardMs && r.watch_ms < WATCH.hardMs + 16);
    assert.ok(r.captures <= WATCH.maxCaptures, `captures ${r.captures}`);
});

test('pictures are capped at maxCaptures, the end picture included', async () => {
    const h = makeHost();
    const fw = new FlashWatch(h);
    fw.start(WIN, ACTOR, 'k5', {});
    for (let i = 0; i < 20; i++) {
        h.emit(ACTOR, 'damaged');
        h.runIdles();
        h.advance(5);
    }
    h.advance(WATCH.hardMs);
    await settle();
    assert.equal(h.results[0].obj.captures, WATCH.maxCaptures);
    assert.equal(h.results[0].obj.damage_events, 20);
});

test('several redraws before the idle callback make one picture', async () => {
    const h = makeHost();
    const fw = new FlashWatch(h);
    fw.start(WIN, ACTOR, 'k6', {});
    h.emit(ACTOR, 'damaged');
    h.emit(ACTOR, 'damaged');
    h.emit(ACTOR, 'damaged');
    assert.equal(h.idles.size, 1);
    h.runIdles();
    h.advance(WATCH.hardMs);
    await settle();
    assert.equal(h.results[0].obj.captures, 3); // reveal, one damaged, end
});

test('a window closed during the watch: cannot judge, nothing left connected', async () => {
    const h = makeHost();
    const fw = new FlashWatch(h);
    fw.start(WIN, ACTOR, 'k7', {});
    h.emit(ACTOR, 'damaged');
    h.emit(WIN, 'unmanaged');
    await settle();
    const r = h.results[0].obj;
    assert.equal(r.verdict, 'cannot_judge');
    assert.equal(r.reason, 'closed-during-watch');
    assert.equal(h.handlers.size, 0);
    assert.equal(h.timers.size, 0);
    assert.equal(h.idles.size, 0);
    h.advance(WATCH.hardMs);
    await settle();
    assert.equal(h.results.length, 1, 'no second result');
});

test('a failed capture is named; no picture at all is "no-capture"', async () => {
    const h = makeHost();
    h.failCapture = true;
    const fw = new FlashWatch(h);
    fw.start(WIN, ACTOR, 'k8', {});
    h.advance(WATCH.minMs);
    await settle();
    const r = h.results[0].obj;
    assert.equal(r.verdict, 'cannot_judge');
    assert.equal(r.reason, 'no-capture');
    assert.ok(r.errors.some(e => e.startsWith('capture-reveal:no texture')));
});

test('a picture that cannot be shrunk makes the watch "capture-failed", never clean', async () => {
    const h = makeHost();
    h.failShrink = true;
    const fw = new FlashWatch(h);
    fw.start(WIN, ACTOR, 'k9', {});
    h.advance(WATCH.minMs);
    await settle();
    assert.equal(h.results[0].obj.reason, 'capture-failed');
});

test('at most maxWatches run at once; the next is skipped and counted', async () => {
    const h = makeHost();
    const fw = new FlashWatch(h);
    for (let i = 0; i < WATCH.maxWatches; i++)
        assert.equal(fw.start({ i }, { i }, `m${i}`, {}), true);
    assert.equal(fw.start({}, {}, 'extra', {}), false);
    assert.ok(h.logs.some(l => l.startsWith('FLASH_WATCH_SKIPPED key=extra')));
    assert.equal(fw.start({}, {}, 'm0', {}), false, 'a key already watched is refused');
    h.advance(WATCH.hardMs);
    await settle();
    assert.equal(h.results.length, WATCH.maxWatches);
    assert.equal(h.results[0].obj.skipped_before, 1);
});

test('stopAll ends every watch without a result and disconnects', () => {
    const h = makeHost();
    const fw = new FlashWatch(h);
    fw.start(WIN, ACTOR, 'a', {});
    fw.start({}, {}, 'b', {});
    fw.stopAll();
    assert.equal(fw.active, 0);
    assert.equal(h.handlers.size, 0);
    assert.equal(h.timers.size, 0);
    h.advance(WATCH.hardMs);
    assert.equal(h.results.length, 0);
});

test('the result has numbers only: no pixel data and no title field', async () => {
    const h = makeHost();
    const fw = new FlashWatch(h);
    fw.start(WIN, ACTOR, 'k10', {});
    h.advance(WATCH.minMs);
    await settle();
    const text = JSON.stringify(h.results[0].obj);
    assert.ok(!/"data"/.test(text));
    assert.ok(!/title/i.test(text));
    assert.ok(text.length < 4000, `result is ${text.length} bytes`);
});

test('a failing result write is logged, not thrown', async () => {
    const h = makeHost();
    h.writeResult = () => { throw new Error('disk full'); };
    const fw = new FlashWatch(h);
    fw.start(WIN, ACTOR, 'k11', {});
    h.advance(WATCH.minMs);
    await settle();
    assert.ok(h.logs.some(l => l.startsWith('FLASH_WATCH_WRITE_FAILED key=k11')));
});

// --- stage paint timing, reveal wall time, monitor scale (flash-firebase-01) ---

test('stageSummary: paints, first paint, longest and median gap, slow gaps', () => {
    assert.equal(stageSummary([]), null);
    // Gaps: 16 (to the first), 16, 98, 16.
    assert.deepEqual(stageSummary([16, 32, 130, 146]), {
        paints: 4, dropped: 0, first_ms: 16, max_gap_ms: 98, median_gap_ms: 16, slow_gaps: 1,
    });
    // An even count takes the middle two; exactly SLOW_GAP_MS is not slow.
    assert.deepEqual(stageSummary([10, 20 + SLOW_GAP_MS, 30 + SLOW_GAP_MS], 3), {
        paints: 3, dropped: 3, first_ms: 10, max_gap_ms: 60, median_gap_ms: 10, slow_gaps: 1,
    });
    assert.equal(stageSummary([SLOW_GAP_MS]).slow_gaps, 0);
    assert.equal(stageSummary([SLOW_GAP_MS + 0.5]).slow_gaps, 1);
});

test('the watch times stage paints, keeps the reveal wall time and the monitor scale', async () => {
    const h = makeHost();
    const STAGE = { name: 'stage' };
    h.stage = () => STAGE;
    h.wallMs = () => 1766680001500;
    h.monitorScale = w => (w === WIN ? 2 : null);
    const fw = new FlashWatch(h);
    fw.start(WIN, ACTOR, 'k20', {});
    const on = [...h.handlers.values()].filter(x => x.target === STAGE && x.signal === 'after-paint');
    assert.equal(on.length, 1, 'one after-paint handler on the stage');
    h.advance(16);
    h.emit(STAGE, 'after-paint');
    h.advance(84);
    h.emit(STAGE, 'after-paint');
    h.advance(WATCH.minMs);
    await settle();
    const r = h.results[0].obj;
    assert.deepEqual(r.stage, { paints: 2, dropped: 0, first_ms: 16, max_gap_ms: 84, median_gap_ms: 50, slow_gaps: 1 });
    assert.equal(r.reveal_unix_ms, 1766680001500);
    assert.equal(r.monitor_scale, 2);
    assert.equal(h.handlers.size, 0, 'the stage handler is disconnected too');
    // A paint after the end is not counted (and finds no handler).
    h.emit(STAGE, 'after-paint');
    assert.equal(r.stage.paints, 2);
});

test('the stage paints kept are capped, the rest counted as dropped', async () => {
    const h = makeHost();
    const STAGE = {};
    h.stage = () => STAGE;
    const fw = new FlashWatch(h);
    fw.start(WIN, ACTOR, 'k21', {});
    for (let i = 0; i < MAX_STAGE_PAINTS + 7; i++)
        h.emit(STAGE, 'after-paint');
    h.advance(WATCH.minMs);
    await settle();
    const s = h.results[0].obj.stage;
    assert.equal(s.paints, MAX_STAGE_PAINTS);
    assert.equal(s.dropped, 7);
});

test('a host without stage, wall clock or monitor scale gives nulls, not errors', async () => {
    const h = makeHost();
    h.monitorScale = () => { throw new Error('no monitor'); };
    const fw = new FlashWatch(h);
    fw.start(WIN, ACTOR, 'k22', {});
    h.advance(WATCH.minMs);
    await settle();
    const r = h.results[0].obj;
    assert.equal(r.stage, null);
    assert.equal(r.reveal_unix_ms, null);
    assert.equal(r.monitor_scale, null);
    assert.deepEqual(r.errors, []);
});
