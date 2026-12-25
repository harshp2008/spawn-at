// Makes the flash-watch result fixtures with the real flash_watch.js and a fake host: a window
// that is white at the reveal and green 120 ms later (XWayland, a flash), and one that is green
// throughout (native Wayland, clean). The Rust tests read these files
// (crates/spawn-at-core/src/flash_watch/tests.rs), so both sides agree on one format.
//
// tests/flash_watch_contract_test.js checks the committed files equal what this makes now.
// After a change to the result format, rewrite them with:
//   node tests/fixtures/flash_watch/make_fixtures.mjs
import { writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { dirname, join } from 'node:path';
import { FlashWatch } from '../../../assets/gnome/modern/flash_watch.js';

const frame = rgba => {
    const d = new Uint8Array(120 * 100 * 4);
    for (let i = 0; i < 120 * 100; i++)
        d.set(rgba, i * 4);
    return { width: 120, height: 100, data: d };
};
const WHITE = [255, 255, 255, 255];
const GREEN = [38, 115, 77, 255];

const MOMENT = {
    loadavg: '2.31 1.80 1.20 3/812 41234',
    pressure_cpu: 'some avg10=4.50 avg60=3.00 avg300=1.00 total=123456\nfull avg10=0.00 avg60=0.00 avg300=0.00 total=0',
    pressure_memory: 'some avg10=12.40 avg60=6.00 avg300=2.00 total=999\nfull avg10=3.10 avg60=1.00 avg300=0.50 total=444',
    meminfo: 'MemTotal:        7405760 kB\nMemAvailable:    2927328 kB\nSwapTotal:       7897176 kB\nSwapFree:        2211000 kB',
    shell_status: 'VmRSS:\t  412344 kB\nVmSwap:\t   90112 kB',
};

/**
 * One watch: `first` at the reveal, green after a redraw at 120 ms. The stage paints 16 and
 * 32 ms after the reveal, then (a 98 ms gap, slow) at 130 ms and at 146 ms. The reveal's wall
 * time is 1500 ms after the key's spawn time, on a monitor with scale 1.25. Resolves to the
 * result.
 */
async function watchOnce(first, key, kind, spawnMs) {
    let now = 5000;
    let pic = first;
    const timers = [];
    let damaged = null;
    let painted = null;
    let out = null;
    const host = {
        nowMs: () => now,
        addTimer: (ms, cb) => { timers.push({ at: now + ms, cb }); return timers.length; },
        removeTimer: () => {},
        idle: cb => { cb(); return 0; },
        connect: (_t, sig, cb) => {
            if (sig === 'damaged')
                damaged = cb;
            if (sig === 'after-paint')
                painted = cb;
            return 1;
        },
        disconnect: () => {},
        stage: () => ({ stage: true }),
        wallMs: () => spawnMs + 1500,
        monitorScale: () => 1.25,
        capture: () => ({ handle: pic, width: pic.width, height: pic.height }),
        // Each read-back takes 20 ms of wall time here, so the cost fields are not all 0.
        shrink: async h => { now += 20; return h; },
        dropHandle: () => {},
        readMoment: () => MOMENT,
        writeResult: (_k, o) => { out = o; },
        shellVersion: () => '50.1',
        log: () => {},
    };
    new FlashWatch(host).start({}, {}, key, { kind, protocol: 8 });
    const t0 = now;
    for (const t of [16, 32]) {
        now = t0 + t;
        painted();
    }
    now = t0 + 120;
    pic = frame(GREEN);
    damaged();
    for (const t of [130, 146]) {
        now = t0 + t;
        painted();
    }
    while (out === null && timers.length > 0) {
        timers.sort((a, b) => a.at - b.at);
        const t = timers.shift();
        now = Math.max(now, t.at);
        t.cb();
        await new Promise(resolve => setImmediate(resolve));
    }
    for (let i = 0; i < 10 && out === null; i++)
        await new Promise(resolve => setImmediate(resolve));
    return out;
}

/** The fixture texts, by file name. */
export async function makeFixtures() {
    const flash = await watchOnce(frame(WHITE), 'fw-4242-1766680000000', 'XWayland', 1766680000000);
    const clean = await watchOnce(frame(GREEN), 'fw-4242-1766680001000', 'NativeWayland', 1766680001000);
    return {
        'result_flash.json': `${JSON.stringify(flash, null, 2)}\n`,
        'result_clean.json': `${JSON.stringify(clean, null, 2)}\n`,
    };
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
    const dir = dirname(fileURLToPath(import.meta.url));
    for (const [name, text] of Object.entries(await makeFixtures()))
        writeFileSync(join(dir, name), text);
}
