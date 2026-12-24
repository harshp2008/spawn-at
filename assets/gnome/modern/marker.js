/**
 * spawn-at — X11 marker (`wait.x11_marker`, off by default).
 *
 * An X11 window can be on screen before its application has drawn it. With the marker on, the
 * `spawn-at` process that armed the spawn paints a faint pattern into the hidden window and tells
 * us when the application has painted over it (src/platform/linux/x11_marker). This file is the
 * Shell's half: it asks for that, counts the pictures Mutter receives from the window, and decides
 * when a picture without the pattern has arrived, so the window can be shown.
 *
 * All times are CLOCK_MONOTONIC in milliseconds, in both processes. The numbers were measured in
 * docs/evidence/x11-blank-frame-06.
 */

/** Longest the window stays hidden, from the resize on. The helper gives up 100 ms earlier. */
export const MARKER_CAP_MS = 2000;
/** Without any answer from the helper after this long, the texture gate is used instead. */
export const MARKER_ANSWER_MS = 150;
/** With nothing drawn for this long before the picture, no older picture is still on its way. */
export const MARKER_CALM_MS = 25;
const MARKER_POLL_MS = 4;

/** The spellings of `State` in src/platform/linux/x11_marker/mod.rs. */
const MARKER_STATES = new Set(['watching', 'ready', 'gave-up', 'unsupported']);

/**
 * Has Mutter received a picture that XWayland sent after the application's drawing? XWayland sends
 * the next picture only after the last one was painted, so at most one older picture is under way:
 * the second picture after the drawing is always new. The first one is new, too, when the window
 * had been quiet before the drawing and Mutter received a picture during that quiet time.
 *
 * @param {number[]} commits - times at which Mutter received a picture
 * @param {{draw: number, quiet: number}} report - when the application's picture was finished and
 *     how long nothing was drawn before it
 * @returns {string|null} `second` or `first` for the rule that holds, or null to wait on
 */
export function cleanPicture(commits, { draw, quiet }) {
    const after = commits.filter(t => t >= draw).length;
    if (after >= 2)
        return 'second';
    const calm = quiet >= MARKER_CALM_MS && commits.some(t => t > draw - quiet && t < draw);
    return after >= 1 && calm ? 'first' : null;
}

export class MarkerGate {
    /**
     * @param {object} host - `nowMs`, `addTimer(ms, cb)`, `removeTimer`, `tryConnect`,
     *     `safeDisconnect`, `logTime`, and `emit(name, helper, numbers)` for the D-Bus signals
     */
    constructor(host) {
        this._host = host;
        this._marks = new Map();
    }

    /**
     * Asks `helper` to mark `window`. Call it right after the resize, while the window is hidden.
     *
     * @returns {object|null} the mark for `wait`, or null when the window has no X11 id
     */
    arm(window, actor, helper) {
        const text = window.get_description?.() ?? '';
        const xid = parseInt(text.match(/0x[0-9a-f]+/)?.[0] ?? '', 16);
        if (!xid || !actor)
            return null;
        const host = this._host;
        const mark = { window, actor, helper, xid, since: host.nowMs(), commits: [], report: null, gone: false, notify: null };
        mark.damagedId = host.tryConnect(actor, 'damaged', () => {
            mark.commits.push(host.nowMs());
            mark.notify?.();
        });
        mark.unmanagedId = host.tryConnect(window, 'unmanaged', () => {
            mark.gone = true;
            mark.notify?.();
        });
        this._marks.set(xid, mark);
        const { width, height } = window.get_buffer_rect();
        host.emit('X11MarkerArm', helper, [xid, width, height]);
        return mark;
    }

    /** A report of the helper (D-Bus `X11MarkerReport`). Unknown windows and states are ignored. */
    report(xid, state, w, h, draw, quiet) {
        const mark = this._marks.get(xid);
        if (!mark || !MARKER_STATES.has(state))
            return;
        mark.report = { state, w, h, draw, quiet };
        mark.notify?.();
    }

    /** Ends a mark: no more signals from the window, and the helper leaves it alone. */
    release(mark) {
        if (this._marks.get(mark.xid) !== mark)
            return;
        this._marks.delete(mark.xid);
        mark.notify = null;
        if (!mark.gone) {
            this._host.safeDisconnect(mark.actor, mark.damagedId);
            this._host.safeDisconnect(mark.window, mark.unmanagedId);
        }
        this._host.emit('X11MarkerShown', mark.helper, [mark.xid]);
    }

    /**
     * Holds the batch until the window can be shown.
     *
     * @returns {Promise<string>} `drawn`; `gave-up` or `cap` when a time limit ended it; `gone`
     *     when the window was closed; `no-answer` or `unsupported` when the helper cannot do it
     */
    wait(mark) {
        const host = this._host;
        return new Promise(resolve => {
            let timer = 0;
            const finish = (reason, rule = 'none') => {
                host.removeTimer(timer);
                this.release(mark);
                const r = mark.report;
                host.logTime('X11_MARKER_RESOLVED',
                    `reason=${reason} rule=${rule} waited_ms=${(host.nowMs() - mark.since).toFixed(1)} ` +
                    `cap=${MARKER_CAP_MS} commits=${mark.commits.length} ` +
                    `drawn_ms=${r?.draw ? (r.draw - mark.since).toFixed(1) : 'none'} quiet_ms=${r ? r.quiet.toFixed(1) : 'none'}`,
                    mark.gone ? null : mark.window);
                resolve(reason);
            };
            // Returns true when the wait is over.
            const look = () => {
                const waited = host.nowMs() - mark.since;
                const r = mark.report;
                if (mark.gone)
                    finish('gone');
                else if (r?.state === 'unsupported')
                    finish('unsupported');
                else if (!r && waited >= MARKER_ANSWER_MS)
                    finish('no-answer');
                else if (waited >= MARKER_CAP_MS)
                    finish('cap');
                else {
                    if (r?.state !== 'ready' && r?.state !== 'gave-up')
                        return false;
                    const buffer = mark.window.get_buffer_rect();
                    const rule = r.w === buffer.width && r.h === buffer.height ? cleanPicture(mark.commits, r) : null;
                    if (!rule)
                        return false;
                    finish(r.state === 'ready' ? 'drawn' : 'gave-up', rule);
                }
                return true;
            };
            const poll = () => {
                timer = 0;
                if (!look())
                    timer = host.addTimer(MARKER_POLL_MS, poll);
            };
            mark.notify = look;
            poll();
        });
    }

    /** Ends every mark (the extension is being disabled). */
    destroy() {
        for (const mark of [...this._marks.values()])
            this.release(mark);
    }
}
