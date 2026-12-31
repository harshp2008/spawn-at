import test from 'node:test';
import assert from 'node:assert/strict';

import {
    RULE, shrinkFactor, minDiffPixels, diffFrames, darkOrClearShare, sizeClass, judge,
} from '../assets/gnome/modern/flash_compare.js';

// The per-pixel flash test of the flash watch. The pictures are made here: a full-size RGBA
// picture is drawn, then shrunk with a box filter (the mean of each s x s block), which is what
// GdkPixbuf's TILES filter does to the real captures. What a real Shell captures is not shown
// here; the rig run in docs/evidence/flash-diagnostics-01 covers that.

/** A full-size picture filled with `rgba`. */
function picture(w, h, rgba = [38, 115, 77, 255]) {
    const data = new Uint8Array(w * h * 4);
    for (let i = 0; i < w * h; i++)
        data.set(rgba, i * 4);
    return { width: w, height: h, data };
}

/** Paints a rectangle into a full-size picture. */
function rect(p, x, y, w, h, rgba) {
    for (let yy = y; yy < Math.min(p.height, y + h); yy++)
        for (let xx = x; xx < Math.min(p.width, x + w); xx++)
            p.data.set(rgba, (yy * p.width + xx) * 4);
    return p;
}

/** Adds a fixed pattern of `delta` to each channel of an s x s area (an 8x8 "faint" change). */
function nudge(p, x, y, w, h, delta) {
    for (let yy = y; yy < y + h; yy++)
        for (let xx = x; xx < x + w; xx++)
            for (let c = 0; c < 3; c++) {
                const i = (yy * p.width + xx) * 4 + c;
                p.data[i] = Math.max(0, Math.min(255, p.data[i] + delta));
            }
    return p;
}

/** A content-like settled window: green background and six coloured bars, like the rig client. */
function settledWindow(w, h) {
    const p = picture(w, h);
    for (let i = 0; i < 6; i++)
        rect(p, Math.round(w * (0.03 + i * 0.14)), Math.round(h * (0.08 + (i % 2) * 0.12)),
            Math.round(w * 0.11), Math.round(h * 0.25), [230 - i * 25, 77 + i * 25, 51, 255]);
    return p;
}

/** Box-filter shrink by whole factor s (rounded mean of each block), as GdkPixbuf TILES does. */
function shrink(p, s) {
    const w = Math.max(1, Math.round(p.width / s)), h = Math.max(1, Math.round(p.height / s));
    const out = new Uint8Array(w * h * 4);
    for (let y = 0; y < h; y++)
        for (let x = 0; x < w; x++)
            for (let c = 0; c < 4; c++) {
                let sum = 0, n = 0;
                for (let yy = y * s; yy < Math.min(p.height, (y + 1) * s); yy++)
                    for (let xx = x * s; xx < Math.min(p.width, (x + 1) * s); xx++) {
                        sum += p.data[(yy * p.width + xx) * 4 + c];
                        n++;
                    }
                out[(y * w + x) * 4 + c] = n ? Math.round(sum / n) : 0;
            }
    return { width: w, height: h, data: out };
}

/** Shrinks full-size pictures with the factor the watch would use, and stamps times. */
function watch(fullFrames) {
    const s = shrinkFactor(fullFrames[0].width, fullFrames[0].height);
    return { s, frames: fullFrames.map((f, i) => ({ ...shrink(f, s), t: i * 16.7 })) };
}

function clone(p) {
    return { width: p.width, height: p.height, data: new Uint8Array(p.data) };
}

const SIZES = [[640, 480], [1100, 760], [1920, 1080]];

test('shrink factor keeps the longer side at 480 or less, at least 1', () => {
    assert.equal(shrinkFactor(300, 200), 1);
    assert.equal(shrinkFactor(480, 480), 1);
    assert.equal(shrinkFactor(481, 100), 2);
    assert.equal(shrinkFactor(640, 480), 2);
    assert.equal(shrinkFactor(1920, 1080), 4);
    assert.equal(shrinkFactor(3840, 2160), 8);
    assert.equal(shrinkFactor(0, 0), 1);
});

test('a 4x4 block at full size is the smallest difference at every shrink', () => {
    assert.equal(minDiffPixels(1), 16);
    assert.equal(minDiffPixels(2), 4);
    assert.equal(minDiffPixels(4), 1);
    assert.equal(minDiffPixels(8), 1);
});

test('no picture cannot be judged', () => {
    const r = judge([], 1);
    assert.equal(r.verdict, 'cannot_judge');
    assert.equal(r.reason, 'no-capture');
});

test('one picture only is clean: nothing was redrawn after the reveal', () => {
    const { s, frames } = watch([settledWindow(640, 480)]);
    const r = judge(frames, s);
    assert.equal(r.verdict, 'clean');
    assert.equal(r.captures, 1);
});

for (const [w, h] of SIZES) {
    test(`identical pictures are clean at ${w}x${h}`, () => {
        const a = settledWindow(w, h);
        const { s, frames } = watch([a, clone(a), clone(a)]);
        const r = judge(frames, s);
        assert.equal(r.verdict, 'clean');
        assert.equal(r.flashFrames, 0);
    });

    test(`a change of 20 in every channel everywhere is below the threshold at ${w}x${h}`, () => {
        const a = settledWindow(w, h);
        const noisy = nudge(clone(a), 0, 0, w, h, 20);
        const r = judge(watch([noisy, a]).frames, shrinkFactor(w, h));
        assert.equal(r.verdict, 'clean');
    });

    // The five planted flashes of the 25 Dec proof (docs FLASH_DETECTION.md on exp/x11-marker-03).
    const planted = {
        'whole window white': settled => rect(clone(settled), 0, 0, w, h, [255, 255, 255, 255]),
        'old smaller layout (70% in the top left)': settled => {
            const old = picture(w, h, [250, 250, 250, 255]);
            const small = settledWindow(Math.round(w * 0.7), Math.round(h * 0.7));
            for (let y = 0; y < small.height; y++)
                old.data.set(small.data.subarray(y * small.width * 4, (y + 1) * small.width * 4), y * w * 4);
            return old;
        },
        'grey patch, 5% of the window': settled => {
            const side = Math.round(Math.sqrt(0.05 * w * h));
            return rect(clone(settled), Math.round(w / 3), Math.round(h / 3), side, side, [128, 128, 128, 255]);
        },
        'light patch, 1% of the window': settled => {
            const side = Math.round(Math.sqrt(0.01 * w * h));
            return rect(clone(settled), Math.round(w / 2), Math.round(h / 2), side, side, [200, 200, 200, 255]);
        },
        '8x8 pixels, each colour moved by 40': settled => nudge(clone(settled), 101, 203, 8, 8, 40),
        'see-through first frame (nothing drawn)': () => picture(w, h, [0, 0, 0, 0]),
    };
    // The strict rule (minFlashShare 0) is the 25 Dec proof's: all six are flashes.
    const STRICT = { ...RULE, minFlashShare: 0 };
    // With the default rule (0.25 of the window) the three small ones are minor pictures.
    const small = new Set(['grey patch, 5% of the window', 'light patch, 1% of the window',
        '8x8 pixels, each colour moved by 40']);
    for (const [name, make] of Object.entries(planted)) {
        test(`planted flash is found by the strict rule: ${name} at ${w}x${h}`, () => {
            const settled = settledWindow(w, h);
            const { s, frames } = watch([make(settled), settled, clone(settled)]);
            const r = judge(frames, s, { rule: STRICT });
            assert.equal(r.verdict, 'flash', JSON.stringify(r));
            assert.equal(r.flashFrames, 1);
            assert.equal(r.firstFrameFlash, true);
            assert.equal(r.frames[1].differs, false);
        });
        test(`default rule: ${name} at ${w}x${h} is ${small.has(name) ? 'a minor picture' : 'a flash'}`, () => {
            const settled = settledWindow(w, h);
            const { s, frames } = watch([make(settled), settled, clone(settled)]);
            const r = judge(frames, s);
            if (small.has(name)) {
                assert.equal(r.verdict, 'clean', JSON.stringify(r));
                assert.equal(r.flashFrames, 0);
                assert.equal(r.minorFrames, 1);
                assert.equal(r.frames[0].minor, true);
                assert.equal(r.frames[0].differs, false);
            } else {
                assert.equal(r.verdict, 'flash', JSON.stringify(r));
                assert.equal(r.flashFrames, 1);
                assert.equal(r.minorFrames, 0);
            }
        });
    }
}

test('the 8x8 change is found wherever it sits against the shrink grid (1920x1080, shrink 4)', () => {
    const settled = settledWindow(1920, 1080);
    let found = 0, minor = 0, tried = 0;
    for (let off = 0; off < 4; off++) {
        for (const [x, y] of [[100, 200], [900, 500], [1500, 900]]) {
            tried++;
            const { s, frames } = watch([nudge(clone(settled), x + off, y + off, 8, 8, 40), settled]);
            if (judge(frames, s, { rule: { ...RULE, minFlashShare: 0 } }).verdict === 'flash')
                found++;
            if (judge(frames, s).minorFrames === 1)
                minor++;
        }
    }
    assert.equal(found, tried);
    assert.equal(minor, tried);
});

// Shapes measured in FLASH-MATRIX-DETECTOR-01 (private GNOME Shell 50.1, 800x500 windows, shrink 2;
// docs/evidence/flash-matrix-detector-01). The phone camera counted none of the first two as a
// flash, and both of the last two.
test('a 0.5% redraw in the bottom-right corner in 6 pictures (Ptyxis) is clean with 6 minor pictures', () => {
    const settled = settledWindow(800, 500);
    // bbox x 0.9025 to 0.995, y 0.94 to 0.992 of the window, share 0.0051 of the compared pixels.
    const corner = () => rect(clone(settled), 722, 470, 74, 26, [250, 250, 250, 255]);
    const { s, frames } = watch([corner(), corner(), corner(), corner(), corner(), corner(), settled]);
    const r = judge(frames, s);
    assert.equal(r.verdict, 'clean', JSON.stringify(r));
    assert.equal(r.minorFrames, 6);
    assert.equal(r.flashFrames, 0);
    assert.equal(r.worst.sizeClass, 'tiny');
});

test('a 6% patch of a list filling in (Nautilus) is clean with a minor picture of class patch', () => {
    const settled = settledWindow(800, 500);
    const empty = rect(clone(settled), 252, 120, 420, 48, [250, 250, 250, 255]);
    const { s, frames } = watch([empty, settled]);
    const r = judge(frames, s);
    assert.equal(r.verdict, 'clean', JSON.stringify(r));
    assert.equal(r.minorFrames, 1);
    assert.equal(r.worst.sizeClass, 'patch');
});

test('a body drawn late over the whole window (Tauri, Electron on XWayland: 96 to 100%) is a flash', () => {
    const settled = settledWindow(800, 500);
    const blank = rect(clone(settled), 0, 46, 800, 454, [40, 40, 40, 255]);
    const { s, frames } = watch([blank, settled]);
    const r = judge(frames, s);
    assert.equal(r.verdict, 'flash', JSON.stringify(r));
    assert.equal(r.flashFrames, 1);
    assert.equal(r.worst.sizeClass, 'large');
});

test('a dark window with only a minor redraw is clean, not "cannot judge" (the app drew)', () => {
    const black = rect(picture(640, 480, [0, 0, 0, 255]), 0, 0, 640, 30, [200, 200, 200, 255]);
    const caret = rect(clone(black), 300, 300, 8, 16, [255, 255, 255, 255]);
    const r = judge(watch([caret, black]).frames, 2);
    assert.equal(r.verdict, 'clean', JSON.stringify(r));
    assert.equal(r.minorFrames, 1);
});

test('a change only inside the top band (title bar) is not a flash', () => {
    const settled = settledWindow(640, 480);
    const focused = rect(clone(settled), 0, 0, 640, 40, [250, 250, 250, 255]);
    const { s, frames } = watch([focused, settled]);
    assert.equal(judge(frames, s).verdict, 'clean');
});

test('a size change is a flash of class size', () => {
    const before = watch([settledWindow(600, 400)]).frames[0];
    const after = watch([settledWindow(640, 480)]).frames[0];
    const s = shrinkFactor(640, 480);
    const r = judge([{ ...before, t: 0 }, { ...after, t: 30 }], s);
    assert.equal(r.verdict, 'flash');
    assert.equal(r.worst.sizeChanged, true);
    assert.equal(r.worst.sizeClass, 'size');
});

test('a window still redrawing at the end cannot be judged, even when frames differ', () => {
    const settled = settledWindow(640, 480);
    const { s, frames } = watch([rect(clone(settled), 0, 0, 640, 480, [255, 255, 255, 255]), settled]);
    const r = judge(frames, s, { quiet: false });
    assert.equal(r.verdict, 'cannot_judge');
    assert.equal(r.reason, 'still-changing');
});

test('a black window that stays black cannot be judged (dark app or not drawn yet)', () => {
    const black = picture(640, 480, [0, 0, 0, 255]);
    const { s, frames } = watch([black, clone(black)]);
    const r = judge(frames, s);
    assert.equal(r.verdict, 'cannot_judge');
    assert.equal(r.reason, 'dark-or-clear');
    assert.equal(r.darkShare, 1);
});

test('a see-through window that stays see-through cannot be judged', () => {
    const clear = picture(640, 480, [30, 30, 30, 100]);
    const r = judge(watch([clear, clone(clear)]).frames, 2);
    assert.equal(r.reason, 'dark-or-clear');
});

test('a black window that turns into content is a flash, not "cannot judge"', () => {
    const settled = settledWindow(640, 480);
    const r = judge(watch([picture(640, 480, [0, 0, 0, 255]), settled]).frames, 2);
    assert.equal(r.verdict, 'flash');
});

test('a dark app with mostly black content and no change is cannot judge, with 10% content it is clean', () => {
    const mostlyBlack = rect(picture(640, 480, [0, 0, 0, 255]), 0, 0, 640, 40, [200, 200, 200, 255]);
    assert.equal(judge(watch([mostlyBlack, clone(mostlyBlack)]).frames, 2).reason, 'dark-or-clear');
    const tenth = rect(picture(640, 480, [0, 0, 0, 255]), 0, 0, 640, 60, [200, 200, 200, 255]);
    assert.equal(judge(watch([tenth, clone(tenth)]).frames, 2).verdict, 'clean');
});

test('the worst frame, its size class and box are reported, first-frame flag only for frame 0', () => {
    const settled = settledWindow(640, 480);
    const small = rect(clone(settled), 320, 240, 20, 20, [128, 128, 128, 255]);
    const white = rect(clone(settled), 0, 0, 640, 480, [255, 255, 255, 255]);
    const { s, frames } = watch([settled, small, white, settled]);
    const r = judge(frames, s);
    assert.equal(r.verdict, 'flash');
    // The 20x20 grey square is 0.13% of the window: a minor picture, not a flash.
    assert.equal(r.flashFrames, 1);
    assert.equal(r.minorFrames, 1);
    assert.equal(r.firstFrameFlash, false);
    assert.equal(r.worst.sizeClass, 'large');
    assert.equal(r.worst.t, frames[2].t);
    assert.ok(r.worst.bbox.x0 <= 0.01 && r.worst.bbox.x1 >= 0.99);
});

test('size classes split at 1% and 25%', () => {
    assert.equal(sizeClass(0.001), 'tiny');
    assert.equal(sizeClass(0.01), 'patch');
    assert.equal(sizeClass(0.2499), 'patch');
    assert.equal(sizeClass(0.25), 'large');
    assert.equal(sizeClass(0.5, true), 'size');
});

test('diffFrames honours a row stride wider than the picture', () => {
    const a = { width: 2, height: 2, rowstride: 12, data: new Uint8Array(24) };
    const b = { width: 2, height: 2, rowstride: 12, data: new Uint8Array(24) };
    b.data.set([255, 255, 255, 255], 12); // second row, first pixel
    a.data.set([1, 2, 3, 4], 8); // padding of row 0: must be ignored
    const d = diffFrames(a, b, 1, { ...RULE, topBandPx: 0 });
    assert.equal(d.diffPixels, 1);
    assert.equal(d.comparedPixels, 4);
});

test('short pixel data is refused, not read past its end', () => {
    assert.throws(() => diffFrames({ width: 2, height: 2, data: new Uint8Array(8) },
        { width: 2, height: 2, data: new Uint8Array(16) }), /too short/);
});

test('darkOrClearShare counts black and see-through pixels', () => {
    const p = rect(picture(10, 10, [0, 0, 0, 255]), 0, 0, 10, 5, [100, 100, 100, 255]);
    assert.equal(darkOrClearShare(p), 0.5);
});

test('a window lower than the top band is still compared (at most a quarter is skipped)', () => {
    const settled = picture(300, 40);
    const white = picture(300, 40, [255, 255, 255, 255]);
    const r = judge([{ ...white, t: 0 }, { ...settled, t: 20 }], 1);
    assert.equal(r.verdict, 'flash');
    const d = diffFrames(white, settled, 1);
    assert.equal(d.comparedPixels, 300 * 30);
});
