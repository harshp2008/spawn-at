// The focus pulse (pulse.js) leaves a window alone when it closes during one of the waits.
import test from 'node:test';
import assert from 'node:assert/strict';
import { register } from 'node:module';

// The focus pulse (pulse.js) waits twice and then focuses the window. If the window closed during
// a wait it must not be focused or cloaked again: Mutter has unmanaged it, and window calls on an
// unmanaged window are what aborted GNOME Shell 50.1 in x11-blank-frame-07. The helper here is a
// stand-in for the extension; its timers fire on the next turn of the event loop.

register('./gi_loader.js', import.meta.url);
const { FocusPulse } = await import('../assets/gnome/modern/pulse.js');

function makePulse({ closeOn = null, resize = false } = {}) {
    const calls = [];
    let gone = false;
    const handlers = new Map();
    let nextId = 1;
    const window = {
        get_id: () => 401,
        get_frame_rect: () => ({ x: 0, y: 0, width: 800, height: 600 }),
        get_buffer_rect: () => ({ x: 0, y: 0, width: 800, height: 600 }),
        has_focus: () => false,
        connect: (signal, callback) => {
            const id = nextId++;
            handlers.set(id, { signal, callback });
            // `resize`: the terminal answers the defocus with a size change, before the 100 ms timer
            if (resize && signal === 'size-changed')
                setImmediate(() => handlers.get(id)?.callback());
            return id;
        },
        disconnect: id => { handlers.delete(id); },
    };
    const helper = {
        logTime: tag => calls.push(`log ${tag}`),
        addTimer: (_ms, callback) => setImmediate(callback),
        removeTimer: () => {},
        tryConnect: (target, signal, callback) => target.connect(signal, callback),
        safeDisconnect: (target, id) => target.disconnect(id),
        isDisabled: () => false,
        isWindowGone: () => gone,
        defocusWindow: () => {
            calls.push('defocus');
            if (closeOn === 'defocus')
                gone = true;
        },
        focusWindow: () => calls.push('focus'),
        cloak: () => calls.push('cloak'),
    };
    const latch = {
        waitForSizeQuiet: async () => {
            if (closeOn === 'quiet')
                gone = true;
        },
    };
    const pulse = new FocusPulse(helper, latch);
    return { pulse, calls, ctx: { window, actor: { opacity: 0 }, targetW: 800, targetH: 600 } };
}

test('pulse: an open window that does not resize is refocused (early exit)', async () => {
    const { pulse, calls, ctx } = makePulse();
    await pulse.execute(ctx);
    assert.deepEqual(calls.filter(c => !c.startsWith('log')), ['defocus', 'focus']);
});

test('pulse: a window that closes during the first wait is not refocused', async () => {
    const { pulse, calls, ctx } = makePulse({ closeOn: 'defocus' });
    await pulse.execute(ctx);
    assert.deepEqual(calls.filter(c => !c.startsWith('log')), ['defocus']);
});

test('pulse: a window that resized and then closed during the settle wait is not cloaked or refocused', async () => {
    const { pulse, calls, ctx } = makePulse({ closeOn: 'quiet', resize: true });
    await pulse.execute(ctx);
    assert.deepEqual(calls.filter(c => !c.startsWith('log')), ['defocus']);
    assert.ok(calls.includes('log FOCUS_PULSE_FULL_EXECUTION_START'));
});
