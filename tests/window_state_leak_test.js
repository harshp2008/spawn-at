// The extension's per-window state is removed when the window closes, in both copies.
import test from 'node:test';
import assert from 'node:assert/strict';
import { register } from 'node:module';

register('./gi_loader.js', import.meta.url);

// The per-window state map (_windowStates) must forget a window when it closes ('unmanaged'),
// for both the modern (GNOME 45+) and legacy (42-44) copies. Before the fix every window ever
// created stayed in the map, and so stayed alive, until gnome-shell exited.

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
        get_workspace_manager: () => ({
            get_active_workspace: () => ({
                get_work_area_for_monitor: () => ({ x: 0, y: 40, width: 1920, height: 1040 }),
            }),
        }),
        get_tab_list: () => [],
        unset_input_focus: () => {},
    },
    window_manager: {
        connect: () => 1,
        disconnect: () => {},
        get_window_actor_for_meta_window: () => null,
    },
    backend: {
        get_monitor_manager: () => null,
    },
    get_current_time: () => Date.now(),
    get_pointer: () => [500, 500],
};

globalThis.imports = {
    gi: {
        Gio: (await import('gi://Gio')).default,
        Meta: (await import('gi://Meta')).default,
        GLib: (await import('gi://GLib')).default,
        Clutter: (await import('gi://Clutter')).default,
    },
    misc: {
        extensionUtils: {
            getCurrentExtension: () => null,
        },
    },
};

const { default: ModernExtension } = await import('../assets/gnome/modern/extension.js');
const { SpawnAtExtension: LegacyExtension } = await import('../assets/gnome/legacy/extension.js');

// A Meta.Window stand-in whose signals can be fired and whose live handlers can be counted.
function fakeWindow(wmClass) {
    const handlers = new Map();
    let nextId = 1;
    return {
        get_wm_class: () => wmClass,
        get_gtk_application_id: () => '',
        connect(signal, cb) {
            const id = nextId++;
            handlers.set(id, { signal, cb });
            return id;
        },
        disconnect(id) {
            handlers.delete(id);
        },
        emit(signal) {
            for (const { signal: s, cb } of [...handlers.values()])
                if (s === signal)
                    cb();
        },
        liveHandlers: () => handlers.size,
    };
}

const arm = w => JSON.stringify([{ SetSize: { w, h: 100 } }]);

const variants = [
    ['modern', () => new ModernExtension({ path: '/dummy' })],
    ['legacy', () => new LegacyExtension()],
];

for (const [name, make] of variants) {
    const newExtension = () => {
        const ext = make();
        ext.enable();
        return ext;
    };

    test(`${name}: a window's state is removed when the window closes`, () => {
        const ext = newExtension();
        const win = fakeWindow('org.example.App');
        ext._getState(win);
        assert.equal(ext._windowStates.size, 1);
        assert.equal(win.liveHandlers(), 1, 'one unmanaged handler while open');

        win.emit('unmanaged');
        assert.equal(ext._windowStates.size, 0, 'state gone after close');
        assert.equal(win.liveHandlers(), 0, 'no handlers left on the closed window');
        ext.disable();
    });

    test(`${name}: the state survives while the window is open (no second placement)`, () => {
        const ext = newExtension();
        const win = fakeWindow('org.example.App');
        ext._getState(win).dispatched = true;
        // A later map or lookup sees the same record, so 'dispatched' still blocks a re-run.
        assert.equal(ext._getState(win).dispatched, true);
        assert.equal(ext._windowStates.size, 1);
        assert.equal(win.liveHandlers(), 1, 'a repeat lookup does not connect again');
        ext.disable();
    });

    test(`${name}: a late lookup after close does not store a new entry`, () => {
        const ext = newExtension();
        const win = fakeWindow('org.example.App');
        ext._getState(win);
        win.emit('unmanaged');

        const late = ext._getState(win);
        assert.equal(late.dispatched, false);
        assert.equal(ext._windowStates.size, 0, 'nothing stored for a closed window');
        assert.equal(win.liveHandlers(), 0, 'nothing connected to a closed window');
        ext.disable();
    });

    test(`${name}: closing a held window also releases the hold`, () => {
        const ext = newExtension();
        const win = fakeWindow('org.example.App');
        ext._getState(win);
        ext._heldWindows.add(win);
        win.emit('unmanaged');
        assert.equal(ext._heldWindows.has(win), false);
        ext.disable();
    });

    test(`${name}: disable() disconnects every handler and empties the map`, () => {
        const ext = newExtension();
        const a = fakeWindow('org.example.A');
        const b = fakeWindow('org.example.B');
        ext._getState(a);
        ext._getState(b).notifyIds.push(b.connect('notify::wm-class', () => {}));
        assert.equal(b.liveHandlers(), 2);

        ext.disable();
        assert.equal(ext._windowStates.size, 0);
        assert.equal(a.liveHandlers(), 0);
        assert.equal(b.liveHandlers(), 0);
    });

    test(`${name}: an armed name still claims its window, and the claim is forgotten on close`, () => {
        const ext = newExtension();
        const TARGET = 'org.example.Named';
        // ArmSpawn exists in both copies; ArmSpawnEntry is modern-only.
        ext.ArmSpawn(TARGET, arm(640));
        const win = fakeWindow(TARGET);

        assert.equal(Boolean(ext._claimInstructions(win)), true);
        assert.equal(ext._getState(win).instructions[0].args.w, 640);
        assert.equal(ext._armedSpawns.size, 0, 'the claimed arm leaves the queue as before');

        win.emit('unmanaged');
        assert.equal(ext._windowStates.size, 0);

        // A new arm for the same name still claims the next window of that name.
        ext.ArmSpawn(TARGET, arm(800));
        const next = fakeWindow(TARGET);
        assert.equal(Boolean(ext._claimInstructions(next)), true);
        assert.equal(ext._getState(next).instructions[0].args.w, 800);
        ext.disable();
    });

    test(`${name}: many open-and-close cycles leave the map empty`, () => {
        const ext = newExtension();
        for (let i = 0; i < 500; i++) {
            const win = fakeWindow(`org.example.W${i % 7}`);
            ext._getState(win);
            win.emit('unmanaged');
        }
        assert.equal(ext._windowStates.size, 0);
        ext.disable();
    });
}
