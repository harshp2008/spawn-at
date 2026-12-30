// The window cloak (modern cloak.js): a window hidden during placement is always shown again,
// also on a timeout, on disable() and when its actor is destroyed.
import test from 'node:test';
import assert from 'node:assert/strict';

/**
 * Mock Clutter.Actor for unit testing cloak mechanics and invariants.
 */
class MockActor {
    constructor() {
        this.opacity = 255;
        this.visible = true;
        this._destroyed = false;
        this._listeners = new Map();
        this._stage = {};
    }

    remove_all_transitions() {}
    set_offscreen_redirect() {}
    set_easing_duration() {}
    show() { this.visible = true; }
    is_destroyed() { return this._destroyed; }
    get_stage() { return this._destroyed ? null : this._stage; }

    connect(signal, cb) {
        if (!this._listeners.has(signal))
            this._listeners.set(signal, new Set());
        this._listeners.get(signal).add(cb);
        return cb;
    }

    disconnect(id) {
        for (const set of this._listeners.values())
            set.delete(id);
    }
}

class MockStage {
    constructor() {
        this.listeners = new Set();
    }
    connect(signal, cb) {
        this.listeners.add(cb);
        return cb;
    }
    disconnect(cb) {
        this.listeners.delete(cb);
    }
    emitAfterUpdate() {
        for (const cb of [...this.listeners])
            cb();
    }
}

import { CloakManager } from '../assets/gnome/modern/cloak.js';

test('cloak: standard cloak and uncloak flow', () => {
    const stage = new MockStage();
    const cm = new CloakManager(stage);
    const actor = new MockActor();

    assert.equal(actor.opacity, 255);
    cm.cloak(actor);
    assert.equal(actor.opacity, 0);
    assert.equal(cm.stageListenerId !== null, true);

    cm.uncloak(actor);
    assert.equal(actor.opacity, 255);
    assert.equal(cm.stageListenerId, null);
});

test('cloak: watchdog uncloaks unconditionally on timeout', () => {
    let triggeredCb = null;
    const mockTimers = {
        setTimeout: (cb, ms) => {
            triggeredCb = cb;
            return 42;
        },
        clearTimeout: () => {},
    };

    const stage = new MockStage();
    const cm = new CloakManager(stage, mockTimers);
    const actor = new MockActor();

    cm.cloak(actor);
    assert.equal(actor.opacity, 0);

    // Trigger watchdog callback
    assert.equal(typeof triggeredCb, 'function');
    triggeredCb();

    assert.equal(actor.opacity, 255);
    assert.equal(cm.cloakedActors.size, 0);
    assert.equal(cm.stageListenerId, null);
});

test('cloak: disable() unconditionally uncloaks all cloaked actors', () => {
    const stage = new MockStage();
    const cm = new CloakManager(stage);
    const actor1 = new MockActor();
    const actor2 = new MockActor();

    cm.cloak(actor1);
    cm.cloak(actor2);
    assert.equal(actor1.opacity, 0);
    assert.equal(actor2.opacity, 0);

    cm.disable();
    assert.equal(actor1.opacity, 255);
    assert.equal(actor2.opacity, 255);
    assert.equal(cm.cloakedActors.size, 0);
    assert.equal(cm.stageListenerId, null);
});

test('cloak: destroyed actor during after-update is pruned and uncloaked', () => {
    const stage = new MockStage();
    const cm = new CloakManager(stage);
    const actor = new MockActor();

    cm.cloak(actor);
    assert.equal(cm.cloakedActors.size, 1);

    // Simulate actor destruction
    actor._destroyed = true;
    stage.emitAfterUpdate();

    assert.equal(cm.cloakedActors.size, 0);
    assert.equal(cm.stageListenerId, null);
});

test('cloak: batch error finally block guarantees uncloak', () => {
    const stage = new MockStage();
    const cm = new CloakManager(stage);
    const actor = new MockActor();

    const ctx = { revealed: false };
    try {
        try {
            cm.cloak(actor);
            throw new Error('Simulated D-Bus or Mutter failure');
        } finally {
            if (!ctx.revealed)
                cm.uncloak(actor);
        }
    } catch (_expected) {}

    assert.equal(actor.opacity, 255);
    assert.equal(cm.cloakedActors.size, 0);
});

// x11-blank-frame-07: a window that closed while cloaked left its destroyed actor in the cloaked
// set, and the after-update listener and the 6000 ms watchdog then set opacity on it ("already
// disposed" criticals in GNOME Shell 50.1). The 'destroy' handler must drop it first.
test('cloak: an actor destroyed while cloaked is forgotten and never touched again', () => {
    const cleared = [];
    const timers = { setTimeout: () => 42, clearTimeout: id => cleared.push(id) };
    const stage = new MockStage();
    const cm = new CloakManager(stage, timers);
    const actor = new MockActor();

    cm.cloak(actor);
    assert.equal(actor._listeners.get('destroy')?.size, 1);
    for (const cb of [...actor._listeners.get('destroy')])
        cb();
    // from here any read or write of opacity is a touch of a disposed object
    const touched = [];
    Object.defineProperty(actor, 'opacity', {
        get: () => { touched.push('get'); return 0; },
        set: () => { touched.push('set'); },
    });
    actor._destroyed = true;
    stage.emitAfterUpdate();

    assert.deepEqual(cleared, [42]);
    assert.equal(cm.cloakedActors.size, 0);
    assert.equal(cm.watchdogs.size, 0);
    assert.equal(cm.stageListenerId, null);
    assert.deepEqual(touched, []);
});

test('cloak: forget() destroys the snapshot clone and needs nothing from the actor', () => {
    const stage = new MockStage();
    const cm = new CloakManager(stage);
    let cloneDestroyed = false;
    // an actor every property read of which throws, like a disposed GJS wrapper
    const actor = new Proxy({}, { get: () => { throw new Error('disposed'); } });
    cm.snapshots.set(actor, { destroy: () => { cloneDestroyed = true; } });
    cm.cloakedActors.add(actor);

    cm.forget(actor);

    assert.equal(cloneDestroyed, true);
    assert.equal(cm.snapshots.size, 0);
    assert.equal(cm.cloakedActors.size, 0);
});

test('cloak: uncloak disconnects the destroy handler', () => {
    const stage = new MockStage();
    const cm = new CloakManager(stage);
    const actor = new MockActor();

    cm.cloak(actor);
    cm.uncloak(actor);
    assert.equal(actor._listeners.get('destroy')?.size ?? 0, 0);
    assert.equal(actor._spawnAtDestroyId, undefined);
});
