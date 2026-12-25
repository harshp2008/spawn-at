/**
 * spawn-at — the Shell side of the flash watch: picture, shrink, system moment, result file.
 *
 * Loaded by extension.js with a dynamic import at enable, so node tests of extension.js never
 * load `gi://Shell` or `gi://GdkPixbuf`. Every function here is called only while a watch runs,
 * and a watch runs only for a spawn the CLI asked to watch (`spawn-at flash-watch on`).
 *
 * Checked in a private headless GNOME Shell 50.1 (docs/evidence/flash-diagnostics-01): with a
 * clip rectangle `paint_to_content` returned a 28x188 texture for a 640x480 frame, so no clip is
 * passed and `composite_to_stream` crops the frame out of the whole buffer instead.
 * `Clutter.Stage.read_pixels` is not used: GJS aborted the Shell on it in an earlier run
 * (docs/evidence/x11-flash-03, crash-1-read-pixels.md on exp/x11-flash-03).
 */

import GLib from 'gi://GLib';
import Gio from 'gi://Gio';
import Shell from 'gi://Shell';
import GdkPixbuf from 'gi://GdkPixbuf';
import * as Config from 'resource:///org/gnome/shell/misc/config.js';

/** Most result files kept waiting for the CLI; past this a result is not written. */
export const MAX_PENDING_RESULTS = 200;

const clampInt = (v, lo, hi) => Math.max(lo, Math.min(hi, Math.round(v)));

/**
 * Takes a GPU copy of the window's current picture, synchronously, and the frame rectangle
 * inside it (the buffer includes the shadow). The copy is what the next stage paint shows.
 * Returns `{handle, width, height}`; `width` and `height` are the frame in texture pixels.
 */
export function capture(window, actor) {
    const fr = window.get_frame_rect();
    const br = window.get_buffer_rect();
    const content = actor.paint_to_content(null);
    const tex = content.get_texture();
    const tw = tex.get_width(), th = tex.get_height();
    // A scaled monitor gives a texture larger than the buffer rect in logical pixels.
    const sx = tw / Math.max(1, br.width), sy = th / Math.max(1, br.height);
    const x = clampInt((fr.x - br.x) * sx, 0, tw - 1);
    const y = clampInt((fr.y - br.y) * sy, 0, th - 1);
    const w = clampInt(fr.width * sx, 1, tw - x);
    const h = clampInt(fr.height * sy, 1, th - y);
    return { handle: { content, tex, x, y, w, h }, width: w, height: h };
}

/**
 * Reads the copy back, crops the frame, and shrinks it by the whole factor `s` (box filter).
 * `composite_to_stream` also writes a PNG into the memory stream; it is closed and dropped
 * here, never written anywhere. Returns `{width, height, rowstride, data}` (RGBA bytes).
 */
export async function shrink(handle, s) {
    const stream = Gio.MemoryOutputStream.new_resizable();
    // Scale 1/s asks the Shell for the shrunk picture, so the PNG it also makes is s*s times
    // smaller. If the picture comes back larger than wanted, it is shrunk here as before.
    const pixbuf = await Shell.Screenshot.composite_to_stream(
        handle.tex, handle.x, handle.y, handle.w, handle.h, 1 / s, null, 0, 0, 1, stream);
    stream.close(null);
    const wantW = Math.max(1, Math.round(handle.w / s));
    const wantH = Math.max(1, Math.round(handle.h / s));
    let small = pixbuf;
    if (pixbuf.get_width() > wantW + 1 || pixbuf.get_height() > wantH + 1)
        small = pixbuf.scale_simple(wantW, wantH, GdkPixbuf.InterpType.TILES);
    if (!small.get_has_alpha())
        small = small.add_alpha(false, 0, 0, 0);
    return {
        width: small.get_width(),
        height: small.get_height(),
        rowstride: small.get_rowstride(),
        data: small.read_pixel_bytes().toArray(),
    };
}

/** Lets the GPU copy go. */
export function dropHandle(handle) {
    handle.content = null;
    handle.tex = null;
}

function readText(path) {
    try {
        const [ok, bytes] = GLib.file_get_contents(path);
        return ok ? new TextDecoder().decode(bytes).trim() : null;
    } catch (_e) {
        return null;
    }
}

/**
 * The computer's state at the reveal, as the kernel prints it (the CLI parses it): the load
 * average, CPU and memory pressure, four lines of /proc/meminfo, and the `VmRSS` and `VmSwap`
 * lines of the Shell's own /proc/self/status (this code runs inside GNOME Shell). No other
 * process data, nothing about the user.
 */
export function readMoment() {
    const mem = readText('/proc/meminfo');
    const keep = ['MemTotal', 'MemAvailable', 'SwapTotal', 'SwapFree'];
    const self = readText('/proc/self/status');
    return {
        loadavg: readText('/proc/loadavg'),
        pressure_cpu: readText('/proc/pressure/cpu'),
        pressure_memory: readText('/proc/pressure/memory'),
        meminfo: mem === null ? null : mem.split('\n').filter(l => keep.some(k => l.startsWith(`${k}:`))).join('\n'),
        shell_status: self === null ? null : self.split('\n').filter(l => l.startsWith('VmRSS:') || l.startsWith('VmSwap:')).join('\n'),
    };
}

/** The results folder, `$XDG_STATE_HOME/spawn-at/flash-watch/results`. */
export function resultsDir() {
    return GLib.build_filenamev([GLib.get_user_state_dir(), 'spawn-at', 'flash-watch', 'results']);
}

/**
 * Writes `<key>.json` (0600, folder 0700) in one atomic step. Refuses when
 * `MAX_PENDING_RESULTS` files already wait, so a CLI that never collects cannot fill the disk.
 */
export function writeResult(key, obj) {
    const dir = resultsDir();
    GLib.mkdir_with_parents(dir, 0o700);
    const folder = Gio.File.new_for_path(dir);
    const en = folder.enumerate_children('standard::name', Gio.FileQueryInfoFlags.NONE, null);
    let n = 0;
    while (en.next_file(null) !== null)
        n++;
    en.close(null);
    if (n >= MAX_PENDING_RESULTS)
        throw new Error(`${n} results already wait`);
    const path = GLib.build_filenamev([dir, `${key}.json`]);
    const bytes = new TextEncoder().encode(`${JSON.stringify(obj)}\n`);
    GLib.file_set_contents_full(path, bytes, GLib.FileSetContentsFlags.CONSISTENT, 0o600);
}

/** The running Shell's version, for example "50.1". */
export function shellVersion() {
    return Config.PACKAGE_VERSION;
}
