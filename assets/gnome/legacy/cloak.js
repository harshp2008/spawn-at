/**
 * spawn-at — actor opacity cloaking and snapshot management (Legacy GNOME 42-44).
 */

var CloakManager = class CloakManager {
    constructor(stage, timers, options = {}) {
        this.stage = stage;
        this.timers = timers || {
            setTimeout: (cb, ms) => setTimeout(cb, ms),
            clearTimeout: id => clearTimeout(id),
        };
        this.Clutter = options.Clutter || (typeof globalThis !== 'undefined' && globalThis.Clutter ? globalThis.Clutter : (typeof imports !== 'undefined' && imports.gi ? imports.gi.Clutter : null));
        this._helper = options.helper || null;
        this.cloakedActors = new Set();
        this.watchdogs = new Map();
        this.snapshots = new Map();
        this.stageListenerId = null;
    }

    cloak(actor) {
        if (!actor)
            return;

        this.cloakedActors.add(actor);
        this.ensureStageListener();

        if (!this.watchdogs.has(actor)) {
            const timerId = this.timers.setTimeout(() => {
                if (this.cloakedActors.has(actor)) {
                    if (typeof log !== 'undefined')
                        log('[spawn-at] Watchdog deadline reached for cloaked actor; uncloaking unconditionally.');
                    this.uncloak(actor);
                }
            }, 6000);
            this.watchdogs.set(actor, timerId);
        }

        try {
            actor.remove_all_transitions?.();

            if (typeof actor.set_offscreen_redirect === 'function' && this.Clutter?.OffscreenRedirect)
                actor.set_offscreen_redirect(this.Clutter.OffscreenRedirect.NEVER);

            actor.opacity = 0;

            if (!actor._spawnAtOpacityId && typeof actor.connect === 'function') {
                actor._spawnAtOpacityId = actor.connect('notify::opacity', () => {
                    if (this.cloakedActors.has(actor) && actor.opacity !== 0) {
                        actor.remove_all_transitions?.();
                        actor.opacity = 0;
                    }
                });
            }
            // A window that closes while cloaked destroys its actor. Without this the watchdog
            // and the after-update listener would set opacity on the destroyed actor later.
            if (!actor._spawnAtDestroyId && typeof actor.connect === 'function')
                actor._spawnAtDestroyId = actor.connect('destroy', () => this.forget(actor));
        } catch (_e) {}
    }

    // Drops every hold on an actor that is destroyed or about to be, without reading or setting
    // any of its properties: it leaves the cloaked set, its watchdog is cleared and its snapshot
    // clone (our own actor) is destroyed.
    forget(actor) {
        if (!actor)
            return;
        this.cloakedActors.delete(actor);
        if (this.watchdogs.has(actor)) {
            this.timers.clearTimeout(this.watchdogs.get(actor));
            this.watchdogs.delete(actor);
        }
        const clone = this.snapshots.get(actor);
        if (clone) {
            try {
                clone.destroy?.();
            } catch (_e) {}
            this.snapshots.delete(actor);
        }
        this.maybeDisconnectStageListener();
    }

    uncloak(actor) {
        if (!actor)
            return;

        this.cloakedActors.delete(actor);
        if (this.watchdogs.has(actor)) {
            this.timers.clearTimeout(this.watchdogs.get(actor));
            this.watchdogs.delete(actor);
        }
        this.maybeDisconnectStageListener();

        try {
            if (actor._spawnAtOpacityId && typeof actor.disconnect === 'function') {
                actor.disconnect(actor._spawnAtOpacityId);
                delete actor._spawnAtOpacityId;
            }
            if (actor._spawnAtDestroyId && typeof actor.disconnect === 'function') {
                actor.disconnect(actor._spawnAtDestroyId);
                delete actor._spawnAtDestroyId;
            }
            actor.remove_all_transitions?.();
            if (typeof actor.set_offscreen_redirect === 'function' && this.Clutter?.OffscreenRedirect)
                actor.set_offscreen_redirect(this.Clutter.OffscreenRedirect.AUTOMATIC_FOR_OPACITY);
            if (typeof actor.set_easing_duration === 'function')
                actor.set_easing_duration(0);
            actor.opacity = 255;
            if (actor.visible === false && typeof actor.show === 'function')
                actor.show();
        } catch (_e) {}
    }

    ensureStageListener() {
        if (!this.stageListenerId && this.cloakedActors.size > 0 && this.stage?.connect) {
            this.stageListenerId = this.stage.connect('after-update', () => {
                if (this.cloakedActors.size === 0) {
                    this.maybeDisconnectStageListener();
                    return;
                }
                for (const actor of [...this.cloakedActors]) {
                    if (actor.is_destroyed?.() || (actor.get_stage && !actor.get_stage())) {
                        this.uncloak(actor);
                        continue;
                    }
                    if (actor.opacity !== 0) {
                        actor.remove_all_transitions?.();
                        actor.opacity = 0;
                    }
                }
            });
        }
    }

    maybeDisconnectStageListener() {
        if (this.cloakedActors.size === 0 && this.stageListenerId && this.stage?.disconnect) {
            this.stage.disconnect(this.stageListenerId);
            this.stageListenerId = null;
        }
    }

    createSnapshot(actor, window = null) {
        if (!actor || this.snapshots.has(actor) || !this.Clutter?.Clone)
            return;
        if (window && (window.minimized || (typeof window.is_hidden === 'function' && window.is_hidden())))
            return;
        try {
            const parent = actor.get_parent?.();
            if (!parent)
                return;
            const clone = new this.Clutter.Clone({ source: actor, x: actor.x, y: actor.y });
            parent.add_child?.(clone);
            this.snapshots.set(actor, clone);
            const isVisible = Boolean(typeof clone.is_visible === 'function' ? clone.is_visible() : clone.visible);
            const parentName = parent.constructor?.name || (typeof parent.toString === 'function' ? parent.toString() : 'Actor');
            const extra = `visible=${isVisible} pos=(${clone.x},${clone.y}) size=(${clone.width}x${clone.height}) opacity=${clone.opacity} parent=${parentName}`;
            this._helper?.logTime('SNAPSHOT_CREATED', extra, window);
        } catch (_e) {}
    }

    destroySnapshot(actor, window = null) {
        const clone = this.snapshots.get(actor);
        if (!clone)
            return;
        try {
            clone.destroy?.();
        } catch (_e) {}
        this.snapshots.delete(actor);
        this._helper?.logTime('SNAPSHOT_DESTROYED', '', window);
    }

    disable() {
        for (const actor of [...this.cloakedActors])
            this.uncloak(actor);
        for (const t of this.watchdogs.values())
            this.timers.clearTimeout(t);
        this.watchdogs.clear();

        for (const actor of [...this.snapshots.keys()])
            this.destroySnapshot(actor);
        this.snapshots.clear();

        this.maybeDisconnectStageListener();
    }
};

if (typeof module !== 'undefined' && module.exports) {
    module.exports = { CloakManager };
}
