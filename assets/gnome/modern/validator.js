/**
 * Strict instruction validator with allow-listed operations and bounded numbers.
 * Zero external or gi:// dependencies - pure ES module.
 */

import { DEFAULT_POLICY } from './ready_wait.js';

const ALLOWED_OPS = new Set([
    'Snapshot',
    'Cloak',
    'DestroySnapshot',
    'SetSize',
    'WaitForCommit',
    'SetPositionAnchored',
    'Uncloak',
]);

const MAX_OPS = 64;
const MAX_STR_LEN = 128;
const MAX_COORD = 1_000_000;
const MAX_DIM = 65_535;
const MAX_MARGIN = 10_000;
const MAX_TIMEOUT_MS = 60_000;

function isFiniteNumber(val, min, max) {
    return typeof val === 'number' && Number.isFinite(val) && val >= min && val <= max;
}

/** The spellings of `WaitStrategy` in spawn-at-core (`wait_override.rs`). */
const WAIT_STRATEGIES = new Set(['auto', 'legacy', 'ready-wait']);

/** Largest accepted `x11_settle_ms`; X11_SETTLE_MAX_MS in crates/spawn-at-core/src/settings.rs. */
const MAX_X11_SETTLE_MS = 500;

/** Longest value text kept in an `ignored` entry, so a hostile value cannot flood the log. */
const MAX_IGNORED_VALUE_LEN = 32;

/**
 * Reads the developer override of a `WaitForCommit` (`strategy`, `cap_ms`, `x11_settle_ms`, whose 0
 * is kept because it means off). It never throws: an
 * invalid field is left out and named in `ignored` (`field=<JSON text of the value>`), because
 * the spawn must still happen. `auto` is the same as no override and adds nothing.
 *
 * @param {object} args - the instruction's argument object
 * @returns {{strategy?: string, cap_ms?: number, x11_settle_ms?: number, ignored: string[]}} only
 *   the valid fields
 */
function readWaitOverride(args) {
    const out = { ignored: [] };
    const describe = value => String(JSON.stringify(value)).slice(0, MAX_IGNORED_VALUE_LEN);

    if ('strategy' in args) {
        const value = args.strategy;
        if (typeof value === 'string' && WAIT_STRATEGIES.has(value)) {
            if (value !== 'auto')
                out.strategy = value;
        } else {
            out.ignored.push(`strategy=${describe(value)}`);
        }
    }
    if ('cap_ms' in args) {
        const value = args.cap_ms;
        if (Number.isInteger(value) && value >= 1 && value <= DEFAULT_POLICY.hard_ms)
            out.cap_ms = value;
        else
            out.ignored.push(`cap_ms=${describe(value)}`);
    }
    if ('x11_settle_ms' in args) {
        const value = args.x11_settle_ms;
        if (Number.isInteger(value) && value >= 0 && value <= MAX_X11_SETTLE_MS)
            out.x11_settle_ms = value;
        else
            out.ignored.push(`x11_settle_ms=${describe(value)}`);
    }
    return out;
}

export function validateInstruction(op) {
    if (typeof op === 'string') {
        if (!ALLOWED_OPS.has(op))
            throw new Error(`Unknown instruction name: "${op}"`);
        if (op === 'SetSize' || op === 'WaitForCommit' || op === 'SetPositionAnchored')
            throw new Error(`Instruction "${op}" requires an arguments object`);
        return { name: op, args: {} };
    }

    if (!op || typeof op !== 'object' || Array.isArray(op))
        throw new Error('Instruction must be a string or single-key object');

    const keys = Object.keys(op);
    if (keys.length !== 1)
        throw new Error(`Instruction object must contain exactly one key, found ${keys.length}`);

    const name = keys[0];
    if (!ALLOWED_OPS.has(name))
        throw new Error(`Unknown instruction name: "${name}"`);

    const args = op[name];
    if (!args || typeof args !== 'object' || Array.isArray(args))
        throw new Error(`Arguments for instruction "${name}" must be an object`);

    switch (name) {
        case 'Snapshot':
        case 'Cloak':
        case 'DestroySnapshot':
            return { name, args: {} };

        case 'SetSize': {
            const { w, h } = args;
            if (!isFiniteNumber(w, 1, MAX_DIM) || !isFiniteNumber(h, 1, MAX_DIM))
                throw new Error(`SetSize invalid dimensions: w=${w}, h=${h}`);
            return { name, args: { w: Math.round(w), h: Math.round(h) } };
        }

        case 'WaitForCommit': {
            const { timeout_ms } = args;
            if (!isFiniteNumber(timeout_ms, 0, MAX_TIMEOUT_MS))
                throw new Error(`WaitForCommit invalid timeout_ms: ${timeout_ms}`);
            // The override fields are added only when present, so an instruction without them
            // validates to exactly the object it always did.
            const override = readWaitOverride(args);
            const out = { timeout_ms: Math.round(timeout_ms) };
            if (override.strategy !== undefined)
                out.strategy = override.strategy;
            if (override.cap_ms !== undefined)
                out.cap_ms = override.cap_ms;
            if (override.x11_settle_ms !== undefined)
                out.x11_settle_ms = override.x11_settle_ms;
            if (override.ignored.length > 0)
                out.ignored = override.ignored;
            return { name, args: out };
        }

        case 'SetPositionAnchored': {
            const {
                screen_anchor_x, screen_anchor_y,
                pivot_u, pivot_v,
                offset_x, offset_y,
                area,
                margin_top, margin_bottom, margin_left, margin_right,
                clamp,
            } = args;

            if (!isFiniteNumber(screen_anchor_x, -MAX_COORD, MAX_COORD) ||
                !isFiniteNumber(screen_anchor_y, -MAX_COORD, MAX_COORD))
                throw new Error('SetPositionAnchored invalid screen_anchor coordinates');

            if (!isFiniteNumber(pivot_u, -100, 100) || !isFiniteNumber(pivot_v, -100, 100))
                throw new Error('SetPositionAnchored invalid pivot coordinates');

            const offX = offset_x !== undefined ? offset_x : 0;
            const offY = offset_y !== undefined ? offset_y : 0;
            if (!isFiniteNumber(offX, -MAX_COORD, MAX_COORD) || !isFiniteNumber(offY, -MAX_COORD, MAX_COORD))
                throw new Error('SetPositionAnchored invalid offsets');

            let validArea = undefined;
            if (area !== undefined && area !== null) {
                if (typeof area !== 'string' || area.length > MAX_STR_LEN)
                    throw new Error('SetPositionAnchored invalid area');
                if (area !== 'workarea' && area !== 'screen')
                    throw new Error(`SetPositionAnchored unknown area: "${area}"`);
                validArea = area;
            }

            const mt = margin_top !== undefined ? margin_top : 0;
            const mb = margin_bottom !== undefined ? margin_bottom : 0;
            const ml = margin_left !== undefined ? margin_left : 0;
            const mr = margin_right !== undefined ? margin_right : 0;
            for (const [mName, mVal] of [['margin_top', mt], ['margin_bottom', mb], ['margin_left', ml], ['margin_right', mr]]) {
                if (!isFiniteNumber(mVal, -MAX_MARGIN, MAX_MARGIN))
                    throw new Error(`SetPositionAnchored invalid ${mName}: ${mVal}`);
            }

            return {
                name,
                args: {
                    screen_anchor_x: Math.round(screen_anchor_x),
                    screen_anchor_y: Math.round(screen_anchor_y),
                    pivot_u: Number(pivot_u),
                    pivot_v: Number(pivot_v),
                    offset_x: Math.round(offX),
                    offset_y: Math.round(offY),
                    area: validArea,
                    margin_top: Math.round(mt),
                    margin_bottom: Math.round(mb),
                    margin_left: Math.round(ml),
                    margin_right: Math.round(mr),
                    clamp: clamp !== false,
                },
            };
        }

        case 'Uncloak': {
            const wake = args.wake !== undefined ? Boolean(args.wake) : true;
            return { name, args: { wake } };
        }
    }
}

export function validateInstructions(input) {
    let raw = input;
    if (typeof raw === 'string') {
        if (raw.length > 65_536)
            throw new Error('Instruction JSON exceeds maximum payload length');
        raw = JSON.parse(raw);
    }

    if (!Array.isArray(raw))
        throw new Error('Instructions must be an Array');

    if (raw.length === 0)
        throw new Error('Instructions array cannot be empty');

    if (raw.length > MAX_OPS)
        throw new Error(`Instructions array exceeds maximum length of ${MAX_OPS}`);

    return raw.map(op => validateInstruction(op));
}
