/**
 * spawn-at — the opt-in flash watch: did the window change after spawn-at showed it?
 *
 * Off unless the user turned it on (`spawn-at flash-watch on`); the CLI then puts a watch key on
 * the spawn's `Uncloak` step. At the reveal this module takes a picture of the window's own
 * pixels, then one after each redraw of the window (`damaged`), and a last one once the window
 * has been quiet for `quietMs` (at the earliest `minMs` after the reveal, at the latest `hardMs`).
 * The last picture is the settled window; flash_compare.js compares every earlier one with it.
 *
 * Privacy: pictures stay in memory, shrunk to at most 480 pixels a side, and are dropped as soon
 * as the result is known. The result file has numbers only (no pixels, no title, no app name;
 * the CLI adds the app's command name). It is written to
 * `$XDG_STATE_HOME/spawn-at/flash-watch/results/<key>.json` (0600, folder 0700).
 *
 * No `gi://` import and no GJS-only API: every Shell call comes in through `host`, so the
 * lifecycle is tested in plain node (tests/flash_watch_test.js). extension.js builds the host.
 */

import { judge, shrinkFactor } from './flash_compare.js';

/**
 * Timing and size limits.
 * - minMs: the earliest end of the watch after the reveal. At 500 ms the rig missed 2 of 6
 *   windows that changed about 500 ms after the reveal (flash-diagnostics-01, out-func2), so it
 *   is 1000 ms; a window that does not redraw still costs only its two pictures.
 * - quietMs: the window must not redraw for this long before the last picture is taken.
 * - hardMs: the latest end; a window that still redraws then is "still changing".
 * - maxCaptures: most pictures per window, the last one included. Each is a GPU copy of the
 *   window until the result is known, so this bounds the memory of one watch.
 * - maxWatches: most windows watched at once; more are skipped and counted, not queued.
 */
export const WATCH = Object.freeze({
    minMs: 1000,
    quietMs: 150,
    hardMs: 1500,
    maxCaptures: 8,
    maxWatches: 4,
});

/** A watch key: what the CLI sends, used as the result's file name. */
export const KEY_RE = /^[A-Za-z0-9._-]{1,64}$/;

/** The result file's format version. The CLI refuses other versions. */
export const RESULT_SCHEMA = 1;

const round3 = v => Math.round(v * 1000) / 1000;

/**
 * Stage paints kept per watch. At 144 Hz a 1.5 s watch has about 216 paints; past this the
 * summary says how many were dropped from it.
 */
export const MAX_STAGE_PAINTS = 400;
/** A gap between two stage paints longer than this counts as slow (3 frames at 60 Hz). */
export const SLOW_GAP_MS = 50;

/**
 * Sums up the stage paint times of one watch (ms after the reveal, in order): how many paints,
 * when the first came, the longest and the median gap between two, and how many gaps were longer
 * than `SLOW_GAP_MS`. The gap before the first paint counts too. `null` for no paint at all.
 * A long gap is not always a stall: the stage paints only when something on screen changed.
 */
export function stageSummary(times, dropped = 0) {
    if (!times.length)
        return null;
    const gaps = [times[0]];
    for (let i = 1; i < times.length; i++)
        gaps.push(times[i] - times[i - 1]);
    const sorted = [...gaps].sort((a, b) => a - b);
    const mid = sorted.length >> 1;
    const median = sorted.length % 2 ? sorted[mid] : (sorted[mid - 1] + sorted[mid]) / 2;
    return {
        paints: times.length,
        dropped,
        first_ms: round3(times[0]),
        max_gap_ms: round3(sorted[sorted.length - 1]),
        median_gap_ms: round3(median),
        slow_gaps: gaps.filter(g => g > SLOW_GAP_MS).length,
    };
}

export class FlashWatch {
    /** @param {object} host - the Shell side (see extension.js `_flashWatchHost`). */
    constructor(host) {
        this._host = host;
        this._watches = new Map(); // key -> watch
        this._skipped = 0;
    }

    /** How many watches are running. */
    get active() {
        return this._watches.size;
    }

    /**
     * Starts watching `window` at its reveal. `info` holds `kind` (the window kind of
     * extension.js) and `protocol`. Returns false (and does nothing) for a bad key, a key already
     * watched, or when `maxWatches` are running.
     */
    start(window, actor, key, info = {}) {
        if (typeof key !== 'string' || !KEY_RE.test(key) || this._watches.has(key))
            return false;
        if (this._watches.size >= WATCH.maxWatches) {
            this._skipped++;
            this._host.log?.('FLASH_WATCH_SKIPPED', `key=${key} reason=too-many active=${this._watches.size}`, window);
            return false;
        }
        const h = this._host;
        const w = {
            key, window, actor, info,
            t0: h.nowMs(),
            lastDamage: null,
            damage: 0,
            captures: [], // { t, handle, width, height }
            errors: [],
            captureMainMs: 0,
            pendingIdle: 0,
            timer: 0,
            ids: [],
            done: false,
            moment: null,
            stagePaints: [], // ms after the reveal
            stageDropped: 0,
            revealUnixMs: null,
            monitorScale: null,
        };
        w.lastDamage = w.t0;
        this._watches.set(key, w);
        try {
            w.moment = h.readMoment();
        } catch (e) {
            w.errors.push(`moment:${String(e?.message ?? e).slice(0, 80)}`);
        }
        // Wall time of the reveal: the CLI subtracts the spawn's start, which gives how long the
        // window was hidden. The scale of the window's monitor (1, 1.25, 2, ...).
        w.revealUnixMs = h.wallMs?.() ?? null;
        try {
            w.monitorScale = h.monitorScale?.(window) ?? null;
        } catch (_e) {
            w.monitorScale = null;
        }
        this._take(w, 'reveal');
        w.ids.push([actor, h.connect(actor, 'damaged', () => this._onDamaged(w))]);
        w.ids.push([window, h.connect(window, 'unmanaged', () => this._finish(w, 'closed'))]);
        // Every stage paint during the watch: the compositor's own frame times around the
        // reveal. The handler only stores a number.
        const stage = h.stage?.() ?? null;
        if (stage) {
            w.ids.push([stage, h.connect(stage, 'after-paint', () => {
                if (w.stagePaints.length < MAX_STAGE_PAINTS)
                    w.stagePaints.push(h.nowMs() - w.t0);
                else
                    w.stageDropped++;
            })]);
        }
        w.timer = h.addTimer(WATCH.minMs, () => this._checkEnd(w));
        h.log?.('FLASH_WATCH_START', `key=${key} kind=${info.kind ?? 'na'}`, window);
        return true;
    }

    /** Ends every watch without a result (extension disabled). */
    stopAll() {
        for (const w of [...this._watches.values()])
            this._release(w);
        this._watches.clear();
    }

    _onDamaged(w) {
        if (w.done)
            return;
        w.damage++;
        w.lastDamage = this._host.nowMs();
        // Leave room for the last picture; coalesce redraws until the idle callback runs.
        if (w.pendingIdle || w.captures.length >= WATCH.maxCaptures - 1)
            return;
        w.pendingIdle = this._host.idle(() => {
            w.pendingIdle = 0;
            if (!w.done)
                this._take(w, 'damaged');
        });
    }

    _take(w, why) {
        const h = this._host;
        const start = h.nowMs();
        try {
            const c = h.capture(w.window, w.actor);
            w.captures.push({ t: start - w.t0, handle: c.handle, width: c.width, height: c.height, why });
        } catch (e) {
            w.errors.push(`capture-${why}:${String(e?.message ?? e).slice(0, 80)}`);
        }
        w.captureMainMs += h.nowMs() - start;
    }

    _checkEnd(w) {
        w.timer = 0;
        if (w.done)
            return;
        const now = this._host.nowMs();
        const quietFor = now - w.lastDamage;
        const elapsed = now - w.t0;
        if (quietFor >= WATCH.quietMs || elapsed >= WATCH.hardMs) {
            w.quiet = quietFor >= WATCH.quietMs;
            this._take(w, 'end');
            this._finish(w, 'ended');
            return;
        }
        const next = Math.min(WATCH.quietMs - quietFor, WATCH.hardMs - elapsed);
        w.timer = this._host.addTimer(Math.max(1, Math.ceil(next)), () => this._checkEnd(w));
    }

    _release(w) {
        w.done = true;
        const h = this._host;
        if (w.timer)
            h.removeTimer(w.timer);
        if (w.pendingIdle)
            h.removeIdle?.(w.pendingIdle);
        w.timer = 0;
        w.pendingIdle = 0;
        for (const [target, id] of w.ids)
            h.disconnect(target, id);
        w.ids = [];
    }

    async _finish(w, how) {
        if (w.done)
            return;
        this._release(w);
        const h = this._host;
        const endT = h.nowMs() - w.t0;
        const captures = w.captures;
        w.captures = [];
        let result;
        let shrinkWallMs = 0, judgeMainMs = 0;
        if (how === 'closed') {
            result = { verdict: 'cannot_judge', reason: 'closed-during-watch', captures: captures.length, flashFrames: 0, frames: [] };
        } else {
            const last = captures[captures.length - 1];
            const s = last ? shrinkFactor(last.width, last.height) : 1;
            const frames = [];
            const t1 = h.nowMs();
            for (const c of captures) {
                try {
                    const px = await h.shrink(c.handle, s);
                    frames.push({ ...px, t: c.t });
                } catch (e) {
                    w.errors.push(`shrink:${String(e?.message ?? e).slice(0, 80)}`);
                }
            }
            shrinkWallMs = h.nowMs() - t1;
            const t2 = h.nowMs();
            if (frames.length < captures.length) {
                // A lost picture could be the flash: do not call what is left clean.
                result = { verdict: 'cannot_judge', reason: 'capture-failed', captures: captures.length, flashFrames: 0, frames: [] };
            } else {
                result = judge(frames, s, { quiet: w.quiet !== false });
            }
            judgeMainMs = h.nowMs() - t2;
            frames.length = 0;
        }
        for (const c of captures)
            h.dropHandle?.(c.handle);
        this._watches.delete(w.key);

        const out = {
            schema: RESULT_SCHEMA,
            key: w.key,
            window_kind: w.info.kind ?? null,
            protocol: w.info.protocol ?? null,
            shell_version: h.shellVersion?.() ?? null,
            verdict: result.verdict,
            reason: result.reason ?? null,
            captures: result.captures,
            flash_frames: result.flashFrames,
            first_frame_flash: result.firstFrameFlash ?? null,
            worst: result.worst ? {
                t_ms: round3(result.worst.t),
                share: result.worst.share,
                max_delta: result.worst.maxDelta,
                size_changed: result.worst.sizeChanged,
                size_class: result.worst.sizeClass,
                bbox: result.worst.bbox,
            } : null,
            frames: (result.frames ?? []).map(f => ({ t_ms: round3(f.t), share: f.share, size_changed: f.sizeChanged, differs: f.differs })),
            dark_share: result.darkShare ?? null,
            shrink: result.shrink ?? null,
            quiet: w.quiet ?? null,
            damage_events: w.damage,
            watch_ms: round3(endT),
            frame_size: captures.length ? [captures[captures.length - 1].width, captures[captures.length - 1].height] : null,
            cost: {
                capture_main_ms: round3(w.captureMainMs),
                shrink_wall_ms: round3(shrinkWallMs),
                judge_main_ms: round3(judgeMainMs),
            },
            moment: w.moment,
            stage: stageSummary(w.stagePaints, w.stageDropped),
            reveal_unix_ms: w.revealUnixMs,
            monitor_scale: w.monitorScale,
            errors: w.errors,
            skipped_before: this._skipped,
        };
        try {
            h.writeResult(w.key, out);
        } catch (e) {
            h.log?.('FLASH_WATCH_WRITE_FAILED', `key=${w.key} error=${String(e?.message ?? e).slice(0, 80)}`, w.window);
        }
        h.log?.('FLASH_WATCH_RESULT',
            `key=${w.key} verdict=${out.verdict} reason=${out.reason ?? 'none'} captures=${out.captures} ` +
            `flash_frames=${out.flash_frames} watch_ms=${out.watch_ms} capture_main_ms=${out.cost.capture_main_ms} ` +
            `judge_main_ms=${out.cost.judge_main_ms}`, w.window);
        return out;
    }
}
