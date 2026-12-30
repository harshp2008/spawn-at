// install.sh's check of the download against the release's SHA256SUMS.
import test from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { mkdtempSync, writeFileSync, chmodSync, mkdirSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

// How install.sh checks the archive against the release's SHA256SUMS (#53), with a stand-in
// curl and a stand-in spawn-at. Nothing is downloaded and nothing is installed: the stand-in
// only prints that it ran.

const INSTALL_SH = fileURLToPath(new URL('../install.sh', import.meta.url));
const TAR = 'spawn-at-x86_64-unknown-linux-gnu.tar.gz';
const RAN = 'FAKE spawn-at ran';

// Runs install.sh --version v1.2.3. `sums(hash)` gives the text served as SHA256SUMS for an
// archive with that hash; null answers 404; { curlExit } makes that one curl call fail.
function install(sums) {
    const dir = mkdtempSync(join(tmpdir(), 'spawn-at-sum-test-'));
    try {
        const bin = join(dir, 'bin');
        const pkg = join(dir, 'pkg');
        mkdirSync(bin);
        mkdirSync(pkg);
        writeFileSync(join(pkg, 'spawn-at'), `#!/bin/sh\necho "${RAN}"\n`);
        chmodSync(join(pkg, 'spawn-at'), 0o755);
        const tgz = join(dir, 'pkg.tgz');
        assert.equal(spawnSync('tar', ['-czf', tgz, '-C', pkg, './spawn-at']).status, 0);
        const hash = createHash('sha256').update(readFileSync(tgz)).digest('hex');

        const served = sums(hash);
        const list = join(dir, 'sums');
        let answer = `: > "$out"; printf '404 %s' "$url"; exit 0`;
        if (typeof served === 'string') {
            writeFileSync(list, served);
            answer = `cp "${list}" "$out"; printf '200 %s' "$url"; exit 0`;
        } else if (served !== null) {
            answer = `echo "curl: (7) stand-in failure" >&2; printf '000 %s' "$url"; exit ${served.curlExit}`;
        }
        writeFileSync(join(bin, 'curl'), `#!/bin/sh
out=""; hdr=""; url=""
while [ $# -gt 0 ]; do case "$1" in
  -o) out="$2"; shift 2;; -D) hdr="$2"; shift 2;;
  -w|-H|--connect-timeout|--max-time|--retry|--retry-delay|--speed-time|--speed-limit|-r) shift 2;;
  -*) shift;; *) url="$1"; shift;; esac; done
echo "$url" >> "${dir}/calls.log"
: > "$hdr"
case "$url" in */SHA256SUMS) ${answer};; esac
cp "${tgz}" "$out"; printf '200 %s' "$url"
`);
        chmodSync(join(bin, 'curl'), 0o755);
        const r = spawnSync('bash', [INSTALL_SH, '--version', 'v1.2.3'], {
            env: { PATH: `${bin}:/usr/bin:/bin`, HOME: dir, XDG_CURRENT_DESKTOP: 'GNOME' },
            stdio: ['ignore', 'pipe', 'pipe'],
            encoding: 'utf8',
        });
        const calls = readFileSync(join(dir, 'calls.log'), 'utf8').trim().split('\n');
        const text = (r.stdout + r.stderr).replace(/\x1b\[[0-9;]*m/g, '');
        return { status: r.status, text, calls, hash };
    } finally {
        rmSync(dir, { recursive: true, force: true });
    }
}

test('a matching SHA256SUMS is verified and the installer runs', () => {
    for (const line of [h => `${h}  ${TAR}\n`, h => `0  other\n${h.toUpperCase()} *${TAR}\r\n`]) {
        const r = install(line);
        assert.equal(r.status, 0, r.text);
        assert.ok(r.text.includes('Checksum verified (SHA256SUMS).'), r.text);
        assert.ok(r.text.includes(RAN), r.text);
        assert.ok(r.calls.includes(
            'https://github.com/harshp2008/spawn-at/releases/download/v1.2.3/SHA256SUMS'),
        r.calls.join('\n'));
    }
});

test('a release without SHA256SUMS warns and installs', () => {
    const r = install(() => null);
    assert.equal(r.status, 0, r.text);
    assert.ok(r.text.includes('publishes no SHA256SUMS; the download is not verified.'), r.text);
    assert.ok(r.text.includes(RAN), r.text);
});

test('a wrong hash, a list without the archive and a failed download install nothing', () => {
    const cases = [
        [() => `${'0'.repeat(64)}  ${TAR}\n`, 'Checksum mismatch'],
        [h => `${h}  ${TAR}.sig\n`, 'has no entry for'],
        [() => '<html>oops</html>\n', 'has no entry for'],
        [() => ({ curlExit: 7 }), 'Could not download SHA256SUMS'],
    ];
    for (const [sums, message] of cases) {
        const r = install(sums);
        assert.equal(r.status, 1, r.text);
        assert.ok(r.text.includes('nothing was installed'), r.text);
        assert.ok(r.text.includes(message), r.text);
        assert.ok(!r.text.includes(RAN) && !r.text.includes('Extracting'), r.text);
    }
});
