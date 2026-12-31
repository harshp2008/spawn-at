/**
 * spawn-at — the per-pixel flash test of the opt-in flash watch (flash_watch.js).
 *
 * Input: the pictures of one window taken after spawn-at showed it, shrunk so that the longer
 * side is at most `maxSide` pixels, oldest first. The last picture is the settled window. Every
 * earlier picture is compared with it pixel by pixel; any picture that differs is a flash,
 * whatever its colour or size. This is the method of the 25 Dec per-pixel test (strict.py in
 * the spawn-at-03-finish run), moved into the extension and run on shrunk pictures.
 *
 * Pure module: no `gi://` import, no Shell API, so node tests it (tests/flash_compare_test.js).
 * It never sees a window title, and it returns numbers only: no pixel leaves this module.
 */

/**
 * The rule. Full-size numbers are scaled by the shrink factor at use.
 *
 * - channel: a pixel differs when any of R, G, B or alpha differs by more than this (0 to 255).
 *   24 is strict.py's threshold; its clean runs had a largest difference of 0.
 * - minBlockPx: a picture differs when at least this many full-size pixels differ (one 4x4 block,
 *   as in strict.py). On a picture shrunk by `s` that is 16 / s^2 pixels, at least 1.
 * - topBandPx: the top band left out of the test, in full-size pixels. A title bar changes colour
 *   when the window gets focus, which happens right after the reveal; strict.py left out 46 px.
 *   Never more than a quarter of the picture's height, so a window lower than 184 px loses less.
 * - maxSide: the longest side of a shrunk picture. 480 keeps a 1920x1080 window at a shrink of 4,
 *   where an 8x8 change still covers at least one whole shrunk pixel.
 * - dark / clearAlpha / darkShare: a settled picture with at least `darkShare` of its pixels black
 *   (all of R, G, B at `dark` or less) or see-through (alpha below `clearAlpha`) is "dark or
 *   clear". When nothing changed in such a window we cannot tell a dark app from one that has not
 *   drawn yet, so the result is "cannot judge", never "clean" and never "flash".
 * - minFlashShare: a picture that differs is a flash only when its size changed or at least this
 *   share of the compared pixels differ. A smaller difference is a "minor" picture: counted in
 *   `minorFrames`, never a flash. 0.25 is the `large` size class below. Set on 2026-12-31 from
 *   FLASH-MATRIX-DETECTOR-01: every app flash the phone camera also saw changed 96% to 100% of
 *   the window (Tauri on Wayland, Electron on XWayland), every redraw the camera did not count as
 *   a flash changed 0.5% to 6% (Ptyxis' bottom-right corner, Nautilus' file list). 0 gives back
 *   the strict rule of the 25 Dec proof, where an 8x8 change was a flash.
 */
export const RULE = Object.freeze({
    channel: 24,
    minBlockPx: 16,
    topBandPx: 46,
    maxSide: 480,
    dark: 8,
    clearAlpha: 250,
    darkShare: 0.9,
    minFlashShare: 0.25,
});

/** Size classes of the largest difference, by share of the compared pixels. */
export const SIZE_CLASSES = Object.freeze({ large: 0.25, patch: 0.01 });

/**
 * The whole-number shrink factor for a window of `width` x `height`: the smallest `s` with
 * `max(width, height) / s <= maxSide`, at least 1.
 */
export function shrinkFactor(width, height, maxSide = RULE.maxSide) {
    const longest = Math.max(1, Math.round(width), Math.round(height));
    return Math.max(1, Math.ceil(longest / maxSide));
}

/** How many shrunk pixels must differ for a picture to differ, for shrink `s`. */
export function minDiffPixels(s, rule = RULE) {
    return Math.max(1, Math.floor(rule.minBlockPx / (s * s)));
}

function checkFrame(f) {
    if (!f || !Number.isInteger(f.width) || !Number.isInteger(f.height) || f.width < 1 || f.height < 1)
        throw new Error('frame needs whole width and height of at least 1');
    const stride = f.rowstride ?? f.width * 4;
    if (!f.data || f.data.length < stride * (f.height - 1) + f.width * 4)
        throw new Error(`frame data too short: ${f.data?.length} for ${f.width}x${f.height} stride ${stride}`);
    return stride;
}

/**
 * Compares picture `a` with the settled picture `b` (same shrink `s`). Rows above the top band
 * are skipped. Returns the number of differing pixels, the number compared, the largest channel
 * difference and the bounding box of the differences as fractions of the picture (0 to 1), or
 * `sizeChanged: true` when the two have a different size (nothing else is compared then).
 */
export function diffFrames(a, b, s = 1, rule = RULE) {
    const sa = checkFrame(a), sb = checkFrame(b);
    if (a.width !== b.width || a.height !== b.height)
        return { sizeChanged: true, diffPixels: 0, comparedPixels: 0, maxDelta: 0, bbox: null };
    // At most a quarter of the picture is skipped, so a low window is still compared.
    const top = Math.min(Math.floor(b.height / 4), Math.ceil(rule.topBandPx / s));
    let diff = 0, maxDelta = 0;
    let x0 = Infinity, y0 = Infinity, x1 = -1, y1 = -1;
    for (let y = top; y < b.height; y++) {
        let ia = y * sa, ib = y * sb;
        for (let x = 0; x < b.width; x++, ia += 4, ib += 4) {
            const d = Math.max(
                Math.abs(a.data[ia] - b.data[ib]),
                Math.abs(a.data[ia + 1] - b.data[ib + 1]),
                Math.abs(a.data[ia + 2] - b.data[ib + 2]),
                Math.abs(a.data[ia + 3] - b.data[ib + 3]));
            if (d > maxDelta)
                maxDelta = d;
            if (d > rule.channel) {
                diff++;
                if (x < x0) x0 = x;
                if (x > x1) x1 = x;
                if (y < y0) y0 = y;
                if (y > y1) y1 = y;
            }
        }
    }
    const compared = (b.height - top) * b.width;
    const bbox = diff === 0 ? null : {
        x0: x0 / b.width, y0: y0 / b.height, x1: (x1 + 1) / b.width, y1: (y1 + 1) / b.height,
    };
    return { sizeChanged: false, diffPixels: diff, comparedPixels: compared, maxDelta, bbox };
}

/** Share of pixels of `f` that are black or see-through (see RULE). */
export function darkOrClearShare(f, rule = RULE) {
    const stride = checkFrame(f);
    let n = 0;
    for (let y = 0; y < f.height; y++) {
        for (let x = 0, i = y * stride; x < f.width; x++, i += 4) {
            const black = f.data[i] <= rule.dark && f.data[i + 1] <= rule.dark && f.data[i + 2] <= rule.dark;
            if (black || f.data[i + 3] < rule.clearAlpha)
                n++;
        }
    }
    return n / (f.width * f.height);
}

/** The size class of a difference share (0 to 1), or 'size' for a size change. */
export function sizeClass(share, sizeChanged = false) {
    if (sizeChanged)
        return 'size';
    if (share >= SIZE_CLASSES.large)
        return 'large';
    if (share >= SIZE_CLASSES.patch)
        return 'patch';
    return 'tiny';
}

const round4 = v => Math.round(v * 10000) / 10000;

/**
 * Judges one watch. `frames` is the list of shrunk pictures, oldest first, each with `t` (ms
 * after the reveal). `s` is the shrink factor they were made with. `quiet` is false when the
 * watcher saw the window redraw until the end of the watch (flash_watch.js waits for a quiet
 * spell before it takes the last picture, up to a hard limit).
 *
 * Results (`verdict`):
 * - 'cannot_judge' with `reason`:
 *   'no-capture' (no picture), 'still-changing' (`quiet` is false: an animation or video, so
 *   there is no settled window to compare with), 'dark-or-clear' (nothing changed and the window
 *   is dark or see-through).
 * - 'flash': at least one earlier picture differs from the settled one by a size change or by at
 *   least `rule.minFlashShare` of its pixels.
 * - 'clean': no earlier picture is a flash. Pictures that differ by less (a caret, a spinner, a
 *   list filling in) are counted in `minorFrames`. Also clean: only one picture (the app did not
 *   redraw after the reveal, so what was shown first is what stayed).
 *
 * The result has counts and shares only: `captures`, `flashFrames`, `minorFrames`,
 * `firstFrameFlash`, `worst` ({t, share, maxDelta, sizeChanged, bbox, sizeClass}; of the flash
 * pictures, or of the minor ones when there is no flash), `frames` (one {t, share, sizeChanged,
 * differs, minor} per earlier picture; `differs` means a flash picture), `darkShare` of the
 * settled picture, `shrink` and `minDiffPixels`.
 */
export function judge(frames, s = 1, { quiet = true, rule = RULE } = {}) {
    const base = { captures: frames?.length ?? 0, shrink: s, minDiffPixels: minDiffPixels(s, rule) };
    if (!frames || frames.length === 0)
        return { ...base, verdict: 'cannot_judge', reason: 'no-capture', flashFrames: 0, minorFrames: 0, frames: [] };

    const settled = frames[frames.length - 1];
    const need = minDiffPixels(s, rule);
    const minShare = rule.minFlashShare ?? 0;
    const per = [];
    let flashFrames = 0, minorFrames = 0, worst = null, minorWorst = null;
    for (let i = 0; i < frames.length - 1; i++) {
        const d = diffFrames(frames[i], settled, s, rule);
        const share = d.comparedPixels > 0 ? d.diffPixels / d.comparedPixels : 0;
        const changed = d.sizeChanged || d.diffPixels >= need;
        const differs = changed && (d.sizeChanged || share >= minShare);
        const minor = changed && !differs;
        per.push({ t: round4(frames[i].t ?? 0), share: round4(share), sizeChanged: d.sizeChanged, differs, minor });
        if (minor) {
            minorFrames++;
            if (!minorWorst || share > minorWorst.share)
                minorWorst = { t: round4(frames[i].t ?? 0), share: round4(share), maxDelta: d.maxDelta,
                    sizeChanged: false, bbox: d.bbox && Object.fromEntries(
                        Object.entries(d.bbox).map(([k, v]) => [k, round4(v)])) };
        }
        if (differs) {
            flashFrames++;
            const score = d.sizeChanged ? 2 : share;
            if (!worst || score > worst.score)
                worst = { score, t: round4(frames[i].t ?? 0), share: round4(share), maxDelta: d.maxDelta,
                    sizeChanged: d.sizeChanged, bbox: d.bbox && Object.fromEntries(
                        Object.entries(d.bbox).map(([k, v]) => [k, round4(v)])) };
        }
    }
    const darkShare = round4(darkOrClearShare(settled, rule));

    // The window was still redrawing when the watch ended (the watcher says so): there is no
    // settled picture to compare with.
    if (quiet === false) {
        return { ...base, verdict: 'cannot_judge', reason: 'still-changing', flashFrames, minorFrames,
            darkShare, frames: per };
    }
    if (flashFrames > 0) {
        delete worst.score;
        worst.sizeClass = sizeClass(worst.share, worst.sizeChanged);
        return { ...base, verdict: 'flash', flashFrames, minorFrames, firstFrameFlash: per[0].differs,
            worst, darkShare, frames: per };
    }
    if (darkShare >= rule.darkShare && minorFrames === 0)
        return { ...base, verdict: 'cannot_judge', reason: 'dark-or-clear', flashFrames: 0, minorFrames,
            darkShare, frames: per };
    if (minorWorst)
        minorWorst.sizeClass = sizeClass(minorWorst.share);
    return { ...base, verdict: 'clean', flashFrames: 0, minorFrames, firstFrameFlash: false,
        worst: minorWorst, darkShare, frames: per };
}
