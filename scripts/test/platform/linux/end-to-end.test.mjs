// The Linux implementation of the end-to-end platform operations: the application artifact, the lock release wait, the process list
// and the files of the display session. The programs that the operations run are injected, so the owners run on any system;
// `make test-app-start-linux` runs them against Xvfb, dbus-daemon and flock on Linux.
import assert from 'node:assert/strict';
import { existsSync, mkdirSync, rmSync } from 'node:fs';
import { chmod, mkdir, mkdtemp, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';
import { verifyApplicationArtifact } from '../../../platform/linux/artifacts.mjs';
import { listProcesses, waitForLockRelease } from '../../../platform/linux/end-to-end.mjs';
import { boundToRun, busConfiguration, listedEngines, PORTALS_CONF, privilegesGained, removeEndedDisplaySession, sessionSocketFolder,
  sessionVariables, xauthority } from '../../../platform/linux/session.mjs';
import { endEndedRuns } from '../../../test-app.mjs';

test('listProcesses lists this process with its parent, executable and arguments', { timeout: 10000 }, async () => {
  const own = (await listProcesses()).find((record) => record.pid === process.pid);
  assert.deepEqual([own.ppid, own.executable], [process.ppid, process.execPath]);
  assert.ok(own.arguments.startsWith(process.execPath) && own.arguments.includes('end-to-end.test.mjs'), own.arguments);
});

test('waitForLockRelease reports a released lock, a lock still held at its limit, a removed lock file, and another end of flock as an error', { timeout: 10000 }, async () => {
  const runs = [];
  const closed = [];
  const files = { open: (path, flags) => { assert.deepEqual([path, flags], ['/c/process.lock', 'r']); return 17; }, close: (fd) => closed.push(fd) };
  const run = (code, signal = null) => async (spec, options) => { runs.push([spec, options]); return { code, signal }; };
  assert.equal(await waitForLockRelease('/c/process.lock', 60, { run: run(0), ...files }), true);
  assert.equal(await waitForLockRelease('/c/process.lock', 60, { run: run(75), ...files }), false);
  await assert.rejects(() => waitForLockRelease('/c/process.lock', 60, { run: run(66), ...files }), /^Error: flock ended with code 66$/);
  await assert.rejects(() => waitForLockRelease('/c/process.lock', 60, { run: run(null, 'SIGKILL'), ...files }), /^Error: flock ended with signal SIGKILL$/);
  // flock gets the open file as its descriptor 3, so it creates no lock file, and the run closes the file after flock ended.
  assert.deepEqual(runs[0], [{ file: 'flock', args: ['--shared', '--wait', '60', '--conflict-exit-code', '75', '3'] }, { stdio: ['ignore', 'ignore', 'ignore', 17] }]);
  assert.deepEqual(closed, [17, 17, 17, 17]);
  // The host removes process.lock at its normal close, so a file that no longer exists has no holder and flock does not run.
  const missing = Object.assign(new Error('ENOENT: no such file or directory'), { code: 'ENOENT' });
  assert.equal(await waitForLockRelease('/c/process.lock', 60, { run: run(0), open: () => { throw missing; }, close: () => {} }), true);
  assert.equal(runs.length, 4);
  const denied = Object.assign(new Error('EACCES: permission denied'), { code: 'EACCES' });
  await assert.rejects(() => waitForLockRelease('/c/process.lock', 60, { run: run(0), open: () => { throw denied; }, close: () => {} }),
    /^Error: cannot open \/c\/process.lock: EACCES: permission denied$/);
});

test('verifyApplicationArtifact accepts a complete application folder and names the folder and the reason otherwise', { timeout: 10000 }, async (t) => {
  const parent = await mkdtemp(join(tmpdir(), 'soksak-linux-artifact-'));
  t.after(() => rm(parent, { recursive: true, force: true }));
  const folder = join(parent, 'soksak');
  await mkdir(folder);
  const executable = async (name, mode = 0o755) => { await writeFile(join(folder, name), '#!/bin/sh\n'); await chmod(join(folder, name), mode); };
  await writeFile(join(folder, 'version'), '0.0.68\n');
  await executable('sok-tauriv2');
  await executable('sok');
  await writeFile(join(folder, 'libsoksak-linux.so'), '');
  await mkdir(join(folder, 'web-process'));
  await writeFile(join(folder, 'web-process', 'libsoksak-linux-web-process.so'), '');
  await verifyApplicationArtifact(folder);
  const fails = (pattern) => assert.rejects(() => verifyApplicationArtifact(folder), new RegExp(`^Error: the application folder ${folder} does not verify: ${pattern}$`));
  await writeFile(join(folder, 'version'), '0.0.68');
  await fails(`${join(folder, 'version')}: the version file must hold the version and one newline, found "0.0.68"`);
  await writeFile(join(folder, 'version'), '0.0.68\n');
  await executable('sok-mygo');
  await fails('the application folder holds 2 executables sok-<host>, not one');
  await rm(join(folder, 'sok-mygo'));
  await chmod(join(folder, 'sok'), 0o644);
  await fails(`EACCES: permission denied, access '${join(folder, 'sok')}'`);
  await chmod(join(folder, 'sok'), 0o755);
  await rm(join(folder, 'libsoksak-linux.so'));
  await fails(`ENOENT: no such file or directory, stat '${join(folder, 'libsoksak-linux.so')}'`);
  await mkdir(join(folder, 'libsoksak-linux.so'));
  await fails(`${join(folder, 'libsoksak-linux.so')} is not a regular file`);
  await rm(join(folder, 'libsoksak-linux.so'), { recursive: true });
  await writeFile(join(folder, 'libsoksak-linux.so'), '');
  const extension = join(folder, 'web-process', 'libsoksak-linux-web-process.so');
  await rm(extension);
  await fails(`ENOENT: no such file or directory, stat '${extension}'`);
  await assert.rejects(() => verifyApplicationArtifact(join(parent, 'missing')), /^Error: the application folder .*missing does not verify: ENOENT/);
});

test('the display session selects the gtk portal backend, listens on a socket of its own and admits the clients of its authority file', { timeout: 10000 }, () => {
  assert.equal(PORTALS_CONF, '[preferred]\ndefault=gtk\n');
  const bus = busConfiguration('/tmp');
  assert.match(bus, /<listen>unix:tmpdir=\/tmp<\/listen>/);
  assert.match(bus, /<standard_session_servicedirs\/>/);
  // The Xau entry: family FamilyWild, an empty address, an empty display number, the name and the cookie, each with its length.
  const cookie = Buffer.from('00112233445566778899aabbccddeeff', 'hex');
  assert.equal(xauthority(cookie).toString('hex'),
    `ffff000000000012${Buffer.from('MIT-MAGIC-COOKIE-1').toString('hex')}0010${cookie.toString('hex')}`);
});

// The home folder of pnpm on Linux, as pnpm reads it from the environment: PNPM_HOME, then $XDG_DATA_HOME/pnpm, then
// ~/.local/share/pnpm. The home holds the pnpm release that the packageManager field of package.json names.
const pnpmHome = (env) => env.PNPM_HOME ?? (env.XDG_DATA_HOME === undefined ? join(env.HOME, '.local/share/pnpm') : join(env.XDG_DATA_HOME, 'pnpm'));

test('the variables of the display session keep the pnpm home of the run while they give it a data folder of its own', { timeout: 10000 }, () => {
  const run = { display: ':5', authority: '/run/Xauthority', data: '/run/data' };
  for (const outer of [{ HOME: '/home/a' }, { HOME: '/home/a', XDG_DATA_HOME: '/data' }, { HOME: '/home/a', PNPM_HOME: '/tools/pnpm' }]) {
    const variables = sessionVariables(outer, run);
    assert.equal(variables.XDG_DATA_HOME, '/run/data');
    assert.equal(pnpmHome({ ...outer, ...variables }), pnpmHome(outer), `pnpm home for ${JSON.stringify(outer)}`);
  }
  assert.throws(() => sessionVariables({}, run), { message: 'neither PNPM_HOME, XDG_DATA_HOME nor HOME is set, so the pnpm home folder of the run is unknown' });
});

test('the display session starts each process through setpriv with SIGTERM as its parent death signal and a check of its parent', { timeout: 10000 }, () => {
  assert.deepEqual(boundToRun('Xvfb', ['-displayfd', '1'], 4321),
    ['setpriv', ['--pdeathsig', 'TERM', '--', 'sh', '-c', '[ "$PPID" -eq "$0" ] || exit 1; exec "$@"', '4321', 'Xvfb', '-displayfd', '1']]);
});

/** The lines of /proc/<pid>/status that privilegesGained reads, with the real and effective user and group and the capabilities. */
function status({ user = '1000\t1000', group = '1000\t1000', permitted = '0000000000000000', effective = permitted } = {}) {
  return `Name:\tprocess\nUid:\t${user}\t1000\t1000\nGid:\t${group}\t1000\t1000\nCapInh:\t0000000000000000\n`
    + `CapPrm:\t${permitted}\nCapEff:\t${effective}\nCapBnd:\t000001ffffffffff\n`;
}

test('a process of the display session that gained an identity or a capability at its start is told from one that did not', { timeout: 10000 }, () => {
  const file = '/proc/7/status';
  assert.equal(privilegesGained(status(), status(), file), false);
  assert.equal(privilegesGained(status({ permitted: '000001ffffffffff' }), status({ permitted: '000001ffffffffff' }), file), false);
  // A file with the capability CAP_IPC_LOCK (bit 14), as some distributions install gnome-keyring-daemon, gives it to a user without it.
  assert.equal(privilegesGained(status(), status({ permitted: '0000000000004000' }), file), true);
  assert.equal(privilegesGained(status(), status({ effective: '0000000000004000' }), file), true);
  assert.equal(privilegesGained(status(), status({ user: '1000\t0' }), file), true);
  assert.equal(privilegesGained(status(), status({ group: '1000\t0' }), file), true);
  assert.throws(() => privilegesGained(status(), 'Name:\tprocess\n', file), { message: '/proc/7/status has no Uid line' });
});

test('the engines of an answer of GetEnginesByNames are read from the GVariant text of gdbus', { timeout: 10000 }, () => {
  const answer = "([<('IBusEngineDesc', @a{sv} {}, 'hangul', 'Hangul', 'Korean Input Method', 'ko', 'GPL', '', 'ibus-hangul', 'kr', uint32 99)>, "
    + "<('IBusEngineDesc', {'note': <'a, b'>}, 'xkb:us::eng', 'English (US)', 'English (US)', 'en', 'GPL', '', 'ibus-keyboard', 'us', uint32 50)>],)\n";
  assert.deepEqual(listedEngines(answer), ['hangul', 'xkb:us::eng']);
  assert.deepEqual(listedEngines('(@av [],)\n'), []);
});

test('a run removes the socket folder of the session of each earlier run whose runner no longer runs, and keeps that of a run that still runs', { timeout: 10000 }, async (t) => {
  // A run that SIGKILL ended does not end its display session, so the socket folder of the session stays in the folder of the
  // temporary folders of the runs; the next run removes it with the services of that run.
  const base = await mkdtemp(join(tmpdir(), 'soksak-ended-runs-'));
  const runs = { ended: { pid: 2_000_001, arguments: 'node other.mjs' }, live: { pid: 2_000_002, arguments: 'node scripts/test-app.mjs --script verify' } };
  const sockets = {};
  for (const [name, { pid }] of Object.entries(runs)) {
    await mkdir(join(base, name, 'session'), { recursive: true });
    await writeFile(join(base, name, 'runner.json'), JSON.stringify({ pid }));
    sockets[name] = sessionSocketFolder(join(base, name, 'session'));
    mkdirSync(join(sockets[name], 'keyring'), { recursive: true, mode: 0o700 });
  }
  t.after(() => {
    for (const folder of [base, ...Object.values(sockets)]) rmSync(folder, { recursive: true, force: true });
  });
  const current = join(base, 'current');
  await mkdir(current);
  const lines = [];
  await endEndedRuns(base, current, (line) => lines.push(line), async () => Object.values(runs), removeEndedDisplaySession);
  assert.equal(existsSync(sockets.ended), false, `the socket folder ${sockets.ended} of the ended run remains`);
  assert.equal(existsSync(sockets.live), true, `the socket folder ${sockets.live} of the running run was removed`);
  assert.deepEqual(lines, [`removed ${sockets.ended}: the runner ${runs.ended.pid} of its run no longer runs`]);
  // A run whose session ended removed its socket folder, so a second removal finds none and writes nothing.
  await endEndedRuns(base, current, (line) => lines.push(line), async () => Object.values(runs), removeEndedDisplaySession);
  assert.equal(lines.length, 1, lines.join('\n'));
});
