import test from 'node:test';
import assert from 'node:assert/strict';
import { register } from 'node:module';

register('./gi_loader.js', import.meta.url);

// _watchStuckFrame: a Qt window on native Wayland can draw the requested size (its buffer) while
// Mutter keeps the old frame size. The extension must repair exactly that state (ask for a height
// 1 px smaller, then for the real one), and must send nothing extra to a window that answers normally, answers with another size,
// is slow, is closed, or is an X11 window. Run for the modern (GNOME 45+) and legacy (42-44) copies.

globalThis.global = {
    stage: {
        add_child: () => {},
        remove_child: () => {},
        connect: () => 1,
        disconnect: () => {},
        get_key_focus: () => null,
        set_key_focus: () => {},
    },
    display: {
        connect: () => 1,
        disconnect: () => {},
        get_n_monitors: () => 1,
        get_monitor_geometry: () => ({ x: 0, y: 0, width: 1920, height: 1080 }),
        get_tab_list: () => [],
        unset_input_focus: () => {},
    },
    workspace_manager: {
        get_active_workspace: () => ({
            get_work_area_for_monitor: () => ({ x: 0, y: 32, width: 1920, height: 1048 }),
        }),
    },
    window_manager: {
        connect: () => 1,
        disconnect: () => {},
        get_window_actor_for_meta_window: () => null,
    },
    backend: { get_monitor_manager: () => null },
    get_current_time: () => 0,
    get_pointer: () => [500, 500],
};

globalThis.imports = {
    gi: {
        Gio: (await import('gi://Gio')).default,
        Meta: (await import('gi://Meta')).default,
        GLib: (await import('gi://GLib')).default,
        Clutter: (await import('gi://Clutter')).default,
    },
    misc: { extensionUtils: { getCurrentExtension: () => null } },
};

const { default: ModernExtension } = await import('../assets/gnome/modern/extension.js');
const { SpawnAtExtension: LegacyExtension } = await import('../assets/gnome/legacy/extension.js');
const { validateInstructions } = await import('../assets/gnome/modern/validator.js');

const COPIES = [
    ['modern', () => new ModernExtension({ path: '/dummy' })],
    ['legacy', () => new LegacyExtension()],
];

// Bottom-right, 24 px margins, work area 0,32 1920x1048: 1100x760 belongs at (796, 296) and
// 700x500 at (1196, 556). These are the numbers of the measured runs.
const BATCH = JSON.stringify(['Cloak', { SetSize: { w: 1100, h: 760 } }, { WaitForCommit: { timeout_ms: 300 } },
    { SetPositionAnchored: {
        intended_w: 0, intended_h: 0,
        screen_anchor_x: 1896, screen_anchor_y: 1056,
        pivot_u: 1.0, pivot_v: 1.0, offset_x: 0, offset_y: 0,
        area: 'workarea',
        margin_top: 24, margin_bottom: 24, margin_left: 24, margin_right: 24,
        clamp: true,
    } }, 'Uncloak']);

/** A clock that only moves when nothing is left to run at the current time. */
function createClock() {
    let now = 0;
    let seq = 0;
    const timers = new Map();
    const flush = () => new Promise(resolve => setImmediate(resolve));
    const step = async until => {
        await flush();
        const next = [...timers.values()].sort((a, b) => a.due - b.due || a.id - b.id)[0];
        if (!next || next.due > until)
            return false;
        timers.delete(next.id);
        now = Math.max(now, next.due);
        next.callback();
        return true;
    };
    return {
        now: () => now,
        add: (ms, callback) => { timers.set(++seq, { id: seq, due: now + ms, callback }); return seq; },
        remove: id => timers.delete(id),
        pending: () => timers.size,
        async finish(promise) {
            let settled = false;
            const done = promise.then(() => { settled = true; });
            while (!settled)
                assert.ok(await step(Infinity) || settled, 'the batch never finished');
            await done;
        },
        async runUntil(until) {
            while (await step(until));
            now = Math.max(now, until);
        },
    };
}

// A window with separate frame and buffer sizes. `onResize(n, w, h)` is the app: it is called for
// the n-th size request (from 1) and answers with `commit(frame, buffer)`.
function createWindow(clock, { kind = 'wayland', start = [700, 500], shadow = 0, onResize }) {
    let pos = { x: 259, y: 47 };
    let frame = [...start];
    let buffer = [start[0] + shadow, start[1] + shadow];
    const requests = [];
    const handlers = new Map();
    let nextId = 1;
    const window = {
        requests,
        shadow,
        get_frame_rect: () => ({ ...pos, width: frame[0], height: frame[1] }),
        get_buffer_rect: () => ({ ...pos, width: buffer[0], height: buffer[1] }),
        get_id: () => 1,
        get_pid: () => 1,
        get_title: () => '',
        get_wm_class: () => 'assistant',
        get_client_type: () => (kind === 'wayland' ? 0 : 1),
        get_monitor: () => 0,
        get_work_area_for_monitor: () => ({ x: 0, y: 32, width: 1920, height: 1048 }),
        get_work_area_current_monitor: () => ({ x: 0, y: 32, width: 1920, height: 1048 }),
        allows_resize: () => true,
        move_resize_frame: (_user, x, y, w, h) => {
            requests.push([w, h]);
            pos = { x, y };
            onResize(requests.length, w, h);
        },
        move_frame: (_user, x, y) => { pos = { x, y }; },
        connect: (signal, callback) => { handlers.set(nextId, { signal, callback }); return nextId++; },
        disconnect: id => { handlers.delete(id); },
        has_focus: () => true,
        raise: () => {},
        activate: () => {},
        unminimize: () => {},
        /** A commit as Mutter applies it: `size-changed` comes only when the frame size changes. */
        commit(newFrame, newBuffer = newFrame) {
            const changed = newFrame[0] !== frame[0] || newFrame[1] !== frame[1];
            frame = [...newFrame];
            buffer = [newBuffer[0] + shadow, newBuffer[1] + shadow];
            for (const handler of changed ? [...handlers.values()] : [])
                if (handler.signal === 'size-changed') handler.callback();
        },
        place: () => [pos.x, pos.y, frame[0], frame[1]],
    };
    return window;
}

const createActor = () => ({
    opacity: 255,
    get_stage: () => globalThis.global.stage,
    is_destroyed: () => false,
    get_texture: () => null,
    connect: () => 1,
    disconnect: () => {},
    remove_all_transitions: () => {},
});

/** Runs one spawn batch; `options.onResize(window, clock, n)` is the app's answer to request n. */
async function spawn(makeExtension, options) {
    const clock = createClock();
    const ext = makeExtension();
    ext.enable();
    ext._addTimer = (ms, callback) => clock.add(ms, callback);
    ext._removeTimer = id => clock.remove(id);
    ext.nowMs = () => clock.now();
    ext._dbusManager = { emitSignal() {}, export() {}, unexport() {} };
    const logs = [];
    ext.logTime = (tag, extra) => { logs.push(`${tag} ${extra}`); };
    const window = createWindow(clock, {
        ...options,
        onResize: (n, w, h) => options.onResize(window, clock, n, w, h),
    });
    const run = clock.finish(ext._runBatch(window, createActor(), validateInstructions(BATCH), 'tgt-1'));
    return {
        clock, ext, window, run,
        repairs: () => logs.filter(line => line.startsWith('STUCK_FRAME_REPAIR')),
        has: text => logs.some(line => line.includes(text)),
    };
}

// Qt as measured: it answers after `delay` ms. The first `cut` answers are drawn at the new size but
// their frame is cut to the buffer that was attached before. A request for the size that is already
// drawn changes nothing, because Qt does not commit the same buffer twice.
const qt = ({ delay = 8, cut = 1 } = {}) => (window, clock, _n, w, h) => {
    clock.add(delay, () => {
        const old = window.get_buffer_rect();
        const shadow = window.shadow;
        if (old.width - shadow === w && old.height - shadow === h)
            return;
        const isCut = cut-- > 0;
        window.commit(isCut
            ? [Math.min(w, old.width - shadow), Math.min(h, old.height - shadow)]
            : [w, h], [w, h]);
    });
};

for (const [name, makeExtension] of COPIES) {
    test(`stuck frame (${name}): the window is repaired before it is placed and shown`, async () => {
        const s = await spawn(makeExtension, { onResize: qt() });
        await s.run;
        assert.deepEqual(s.window.requests, [[1100, 760], [1100, 759], [1100, 760]]);
        assert.deepEqual(s.window.place(), [796, 296, 1100, 760]);
        assert.deepEqual(s.repairs(),
            ['STUCK_FRAME_REPAIR n=1 frame=(700x500) drawn=(1100x760) target=(1100x760)']);
        assert.ok(s.has('reason=AT_TARGET'), 'the wait ended because the frame arrived, not at its limit');
        assert.ok(s.clock.now() < 120, `revealed after ${s.clock.now()} ms, not after the 250 ms limit`);
        s.ext.disable();
    });

    test(`stuck frame (${name}): a shadow margin around the frame is not taken for a drawn size`, async () => {
        const s = await spawn(makeExtension, { onResize: qt(), shadow: 52 });
        await s.run;
        assert.equal(s.repairs().length, 1);
        assert.deepEqual(s.window.place(), [796, 296, 1100, 760]);
        s.ext.disable();
    });

    test(`stuck frame (${name}): one axis grows and one shrinks; the frame changed but is still cut`, async () => {
        const s = await spawn(makeExtension, {
            start: [700, 900],
            onResize: (window, clock, n, w, h) => {
                if (n === 1) {
                    clock.add(4, () => window.commit([700, 760], [700, 900]));
                    clock.add(9, () => window.commit([700, 760], [1100, 760]));
                } else {
                    qt({ cut: 0 })(window, clock, n, w, h);
                }
            },
        });
        await s.run;
        assert.equal(s.repairs().length, 1);
        assert.deepEqual(s.window.place(), [796, 296, 1100, 760]);
        s.ext.disable();
    });

    test(`stuck frame (${name}): a window that answers normally gets one request, and the watch ends`, async () => {
        const s = await spawn(makeExtension, {
            onResize: (window, clock) => clock.add(8, () => window.commit([1100, 760])),
        });
        await s.run;
        await s.clock.runUntil(s.clock.now() + 20);
        assert.deepEqual(s.window.requests, [[1100, 760]]);
        assert.deepEqual(s.repairs(), []);
        s.ext.disable();
    });

    test(`stuck frame (${name}): a window that chooses another size is left alone`, async () => {
        const s = await spawn(makeExtension, {
            onResize: (window, clock) => clock.add(40, () => window.commit([1094, 752])),
        });
        await s.run;
        await s.clock.runUntil(2000);
        assert.deepEqual(s.window.requests, [[1100, 760]]);
        s.ext.disable();
    });

    test(`stuck frame (${name}): a window that never answers is not asked again, and the watch stops`, async () => {
        const s = await spawn(makeExtension, { onResize: () => {} });
        await s.run;
        await s.clock.runUntil(1499);
        const before = s.clock.pending();
        await s.clock.runUntil(1600);
        assert.ok(s.clock.pending() < before, 'the poll timer is gone after 1500 ms');
        assert.deepEqual(s.window.requests, [[1100, 760]]);
        s.ext.disable();
    });

    test(`stuck frame (${name}): a stuck answer after the reveal is still repaired, and the anchor follows`, async () => {
        const answer = { slow: qt({ delay: 600 }), fast: qt({ cut: 0 }) };
        const s = await spawn(makeExtension, {
            onResize: (window, clock, n, w, h) =>
                answer[n === 1 ? 'slow' : 'fast'](window, clock, n, w, h),
        });
        await s.run;
        assert.deepEqual(s.window.place(), [1196, 556, 700, 500]);
        await s.clock.runUntil(700);
        assert.equal(s.repairs().length, 1);
        assert.deepEqual(s.window.place(), [796, 296, 1100, 760]);
        s.ext.disable();
    });

    test(`stuck frame (${name}): a repair whose last answer is cut again is done once more`, async () => {
        const answers = [qt(), qt({ cut: 0 }), qt()];
        const s = await spawn(makeExtension, {
            onResize: (window, clock, n, w, h) =>
                (answers[n - 1] ?? qt({ cut: 0 }))(window, clock, n, w, h),
        });
        await s.run;
        await s.clock.runUntil(2000);
        assert.deepEqual(s.window.requests,
            [[1100, 760], [1100, 759], [1100, 760], [1100, 758], [1100, 760]]);
        assert.deepEqual(s.window.place(), [796, 296, 1100, 760]);
        s.ext.disable();
    });

    test(`stuck frame (${name}): it gives up after two repairs if every answer is cut`, async () => {
        const s = await spawn(makeExtension, { onResize: qt({ cut: Infinity }) });
        await s.run;
        await s.clock.runUntil(3000);
        assert.equal(s.window.requests.length, 5);
        s.ext.disable();
    });

    test(`stuck frame (${name}): a window that refuses the smaller height is asked for the real one at the end`, async () => {
        const s = await spawn(makeExtension, {
            onResize: (window, clock, n) => {
                if (n === 1) clock.add(8, () => window.commit([700, 500], [1100, 760]));
            },
        });
        await s.run;
        await s.clock.runUntil(3000);
        assert.deepEqual(s.window.requests, [[1100, 760], [1100, 759], [1100, 760]]);
        s.ext.disable();
    });

    test(`stuck frame (${name}): a closed window is not touched again`, async () => {
        const s = await spawn(makeExtension, {
            onResize: (window, clock) => clock.add(600, () => window.commit([700, 500], [1100, 760])),
        });
        await s.run;
        s.ext._closedWindows.add(s.window);
        await s.clock.runUntil(2000);
        assert.equal(s.window.requests.length, 1);
        s.ext.disable();
    });

    test(`stuck frame (${name}): an XWayland window is never watched`, async () => {
        const s = await spawn(makeExtension, { kind: 'x11', onResize: qt() });
        await s.run;
        await s.clock.runUntil(2000);
        assert.deepEqual(s.window.requests, [[1100, 760]]);
        assert.deepEqual(s.repairs(), []);
        s.ext.disable();
    });
}

test('stuck frame (modern): strategy legacy keeps the original behaviour, without the repair', async () => {
    const clock = createClock();
    const ext = new ModernExtension({ path: '/dummy' });
    ext.enable();
    ext._addTimer = (ms, callback) => clock.add(ms, callback);
    ext._removeTimer = id => clock.remove(id);
    ext.nowMs = () => clock.now();
    ext._dbusManager = { emitSignal() {}, export() {}, unexport() {} };
    const answer = qt();
    const window = createWindow(clock, { onResize: (n, w, h) => answer(window, clock, n, w, h) });
    const batch = BATCH.replace('{"timeout_ms":300}', '{"timeout_ms":300,"strategy":"legacy"}');
    assert.notEqual(batch, BATCH);
    await clock.finish(ext._runBatch(window, createActor(), validateInstructions(batch), 'tgt-1'));
    await clock.runUntil(2000);
    assert.deepEqual(window.requests, [[1100, 760]]);
    ext.disable();
});
