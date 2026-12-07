// The display session of a Linux run ends with the run also when SIGKILL ends the run, which the run cannot handle. The test starts
// a real display run on Xvfb, dbus-daemon, gnome-keyring-daemon and ibus-daemon, so it is a system owner of Linux that the Linux test target
// `make -C packages/native test` runs (docs/operations/examples.md#linux-system-packages).
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { once } from 'node:events';
import { connect } from 'node:net';
import { existsSync, mkdtempSync, readdirSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { basename, join } from 'node:path';
import { test } from 'node:test';
import { processes } from '@soksak/window-check/platform/platform.mjs';
import { sessionFolderOf } from '../../../../platform/linux/display-run.mjs';
import { processFolderRoot } from '../../../../platform/linux/linux.mjs';
import { boundToRun, openDisplaySession, sessionSocketFolder } from '../../../../platform/linux/session.mjs';

const DISPLAY_RUN = join(import.meta.dirname, '../../../../platform/linux/display-run.mjs');
/** The time that the processes of the session have to exit after the run ended: the limit of the services of the bus in session.mjs. */
const END_LIMIT_MS = 30_000;

/** The first line of the standard output of `child`; its exit first rejects. */
function firstLine(child) {
  return new Promise((resolve, reject) => {
    let text = '';
    child.stdout.setEncoding('utf8');
    child.stdout.on('data', (chunk) => {
      text += chunk;
      const end = text.indexOf('\n');
      if (end >= 0) resolve(text.slice(0, end));
    });
    child.once('exit', (code, signal) => reject(new Error(`the display run ended with ${code ?? signal} before its command wrote its first line`)));
  });
}

/** The processes of the process groups `groups` that have not exited. */
function members(groups) {
  return processes().filter((row) => groups.has(row.pgid) && row.state !== 'zombie');
}

/**
 * The members of `groups` once none remains, or those that remain after END_LIMIT_MS. The processes of the session are no children of
 * the test, so no wait status tells their exit, and the process table is read until the groups are empty.
 */
async function untilGroupsEnd(groups) {
  const bound = Date.now() + END_LIMIT_MS;
  for (;;) {
    const remaining = members(groups);
    if (remaining.length === 0 || Date.now() >= bound) return remaining;
    await new Promise((resolve) => setTimeout(resolve, 50));
  }
}

/** Sends `signal` to `pid` through kill(2); a process that already ended is the end that the step waits for. */
function signal(pid, name) {
  try {
    process.kill(pid, name);
  } catch (error) {
    if (error.code !== 'ESRCH') throw error;
  }
}

/**
 * The command of the run: it has the bus activate xdg-desktop-portal, as the native library does at start, writes its pid and the
 * authority file of the session, which lies in the folder of the session, and then sleeps.
 */
const COMMAND = 'gdbus call --session --dest org.freedesktop.portal.Desktop --object-path /org/freedesktop/portal/desktop'
  + ' --method org.freedesktop.DBus.Peer.Ping > /dev/null || exit 1; echo "$$ $XAUTHORITY"; exec sleep 600';

test('SIGKILL of a display run ends Xvfb, the session bus, the services of the bus, the Secret Service and the IBus daemon of its session', { timeout: 120_000 }, async () => {
  const run = spawn(process.execPath, [DISPLAY_RUN, 'sh', '-c', COMMAND], { stdio: ['ignore', 'pipe', 'inherit'] });
  const [command, authority] = (await firstLine(run)).split(' ');
  const groups = new Set();
  let folder;
  try {
    folder = sessionFolderOf(authority);
    const session = processes().filter((row) => row.ppid === run.pid && row.pid !== Number(command));
    assert.deepEqual(session.map(({ name }) => name).sort(), ['Xvfb', 'dbus-daemon', 'gnome-keyring-d', 'ibus-daemon'],
      'the display run has other children than Xvfb, dbus-daemon, gnome-keyring-daemon and ibus-daemon');
    for (const { pgid } of session) groups.add(pgid);
    assert.ok(members(groups).some(({ name }) => name === 'xdg-desktop-por'), 'the bus of the session runs no xdg-desktop-portal');
    run.kill('SIGKILL');
    await once(run, 'exit');
    const remaining = await untilGroupsEnd(groups);
    assert.deepEqual(remaining.map(({ pid, ppid, name }) => `${pid} ${name} (parent ${ppid})`), [],
      `processes of the display session remain ${END_LIMIT_MS / 1000}s after SIGKILL ended the run`);
  } finally {
    signal(run.pid, 'SIGKILL');
    signal(Number(command), 'SIGKILL');
    // A process of the session that remains is ended, so the test leaves none.
    for (const { pid } of members(groups)) signal(pid, 'SIGTERM');
    const stayed = await untilGroupsEnd(groups);
    for (const { pid } of stayed) signal(pid, 'SIGKILL');
    // A path that names no session folder is refused above, so the removal reaches no folder that the run did not create.
    if (folder !== undefined) {
      rmSync(folder, { recursive: true });
      rmSync(sessionSocketFolder(folder), { recursive: true });
    }
  }
});

test('a process that boundToRun starts runs its file only while its parent is the run that it names', { timeout: 10_000 }, async () => {
  const start = async (runPid) => {
    const [file, args] = boundToRun('sh', ['-c', 'echo ran'], runPid);
    const child = spawn(file, args, { stdio: ['ignore', 'pipe', 'inherit'] });
    let output = '';
    child.stdout.setEncoding('utf8');
    child.stdout.on('data', (chunk) => { output += chunk; });
    const [code, signal] = await once(child, 'exit');
    return { code, signal, output };
  };
  assert.deepEqual(await start(process.pid), { code: 0, signal: null, output: 'ran\n' });
  // A parent other than the named run stands for a run that exited before setpriv set the parent death signal.
  assert.deepEqual(await start(1), { code: 1, signal: null, output: '' });
});

// ibus-daemon has the session bus activate its portal, org.freedesktop.portal.IBus, at its start, and the portal connects to the bus
// of the daemon through the address file of the daemon, which it finds by its own XDG_CONFIG_HOME, the one of the session bus.
test('the IBus daemon of a display session starts its portal on the session bus without a failed activation', { timeout: 120_000 }, async () => {
  const folder = mkdtempSync(join(processFolderRoot(), 'soksak-display-portal-'));
  try {
    const session = await openDisplaySession(folder);
    const sockets = sessionSocketFolder(folder);
    let waited;
    let control;
    try {
      control = existsSync(join(sockets, 'keyring', 'keyring', 'control'));
      waited = await new Promise((resolve, reject) => {
        const wait = spawn('gdbus', ['wait', '--address', session.env.DBUS_SESSION_BUS_ADDRESS, '--timeout', '30', 'org.freedesktop.portal.IBus'],
          { stdio: ['ignore', 'ignore', 'pipe'] });
        let reason = '';
        wait.stderr.setEncoding('utf8');
        wait.stderr.on('data', (chunk) => { reason += chunk; });
        wait.once('error', reject);
        wait.once('exit', (code) => resolve({ code, reason: reason.trim() }));
      });
    } finally {
      await session.end();
    }
    const ibusLog = readFileSync(join(folder, 'ibus.log'), 'utf8');
    const busLog = readFileSync(join(folder, 'bus.log'), 'utf8');
    assert.equal(ibusLog.includes('portal is not running'), false, `ibus-daemon wrote that its portal does not run: ${ibusLog.trim()}`);
    assert.equal(/Activated service 'org\.freedesktop\.portal\.IBus' failed/.test(busLog), false,
      `the session bus failed the activation of the IBus portal: ${busLog.trim()}`);
    assert.deepEqual(waited, { code: 0, reason: '' }, 'the IBus portal owns no name on the session bus');
    assert.equal(control, true, `the Secret Service has no control socket in the socket folder ${sockets}`);
    assert.equal(existsSync(sockets), false, `the socket folder ${sockets} remains after the end of its session`);
  } finally {
    rmSync(folder, { recursive: true });
  }
});

/** The X connection setup request of the X11 protocol in little-endian byte order with the MIT-MAGIC-COOKIE-1 cookie `cookie`. */
function xSetupRequest(cookie) {
  const name = Buffer.from('MIT-MAGIC-COOKIE-1');
  const head = Buffer.alloc(12);
  head.write('l', 0);
  head.writeUInt16LE(11, 2);
  head.writeUInt16LE(name.length, 6);
  head.writeUInt16LE(cookie.length, 8);
  return Buffer.concat([head, name, Buffer.alloc((4 - (name.length % 4)) % 4), cookie]);
}

/** The answer of the X server on `socket` to a setup request: `success`, the status byte of another reply, or how the connection ended. */
function xSetupAnswer(socket) {
  return new Promise((resolve) => {
    socket.once('data', (data) => resolve(data[0] === 1 ? 'success' : `setup status ${data[0]}`));
    socket.once('end', () => resolve('connection ended by the server'));
    socket.once('error', (error) => resolve(`connection failed with ${error.code}`));
  });
}

// An X server without -noreset resets when its last client disconnects and closes every connection whose setup it has not answered,
// so a test process that opened the display while the last test process of a shared display ended failed in XOpenDisplay. The
// test holds a connection before its setup while the only client of the display leaves, which is that order without its timing.
// The client libraries of X open a connection and send its setup in one call, so the test writes the setup request of the protocol
// itself.
test('a display session answers the setup of a connection that was open when the last client of the display left', { timeout: 120_000 }, async () => {
  const folder = mkdtempSync(join(processFolderRoot(), 'soksak-display-reset-'));
  try {
    const session = await openDisplaySession(folder);
    let answer;
    try {
      const authority = readFileSync(session.env.XAUTHORITY);
      const setup = xSetupRequest(authority.subarray(authority.length - 16));
      const path = `/tmp/.X11-unix/X${session.env.DISPLAY.slice(1)}`;
      const waiting = connect(path);
      await once(waiting, 'connect');
      const last = connect(path);
      await once(last, 'connect');
      const lastAnswer = xSetupAnswer(last);
      last.write(setup);
      assert.equal(await lastAnswer, 'success', 'the X server refused the setup of the only client of the display');
      last.end();
      await once(last, 'close');
      const waitingAnswer = xSetupAnswer(waiting);
      waiting.write(setup);
      answer = await waitingAnswer;
      waiting.destroy();
    } finally {
      await session.end();
    }
    assert.equal(answer, 'success', 'the X server ended a connection that waited for its setup when the last client of the display left');
  } finally {
    rmSync(folder, { recursive: true });
  }
});

// The session folder holds the X authority file, the keyring and the IBus files of a running session, so a folder that stays after its
// run is not removed by name by any other process: the run that created it removes it, and keeps the logs of a failed session in
// the evidence folder.
test('a display run whose command fails removes its session folder and keeps the logs of the session in the evidence folder', { timeout: 120_000 }, async (t) => {
  const evidence = mkdtempSync(join(tmpdir(), 'soksak-display-evidence-'));
  t.after(() => rmSync(evidence, { recursive: true, force: true }));
  const run = spawn(process.execPath, [DISPLAY_RUN, 'sh', '-c', 'echo "$XAUTHORITY"; exit 3'],
    { stdio: ['ignore', 'pipe', 'pipe'], env: { ...process.env, DISPLAY_RUN_EVIDENCE: evidence } });
  let output = '';
  let errors = '';
  run.stdout.setEncoding('utf8');
  run.stderr.setEncoding('utf8');
  run.stdout.on('data', (chunk) => { output += chunk; });
  run.stderr.on('data', (chunk) => { errors += chunk; });
  const [code] = await once(run, 'exit');
  // A run that failed before its command started wrote no path, and sessionFolderOf refuses it, so the removal below reaches only the
  // session folder of the run.
  assert.equal(code, 3, errors);
  const folder = sessionFolderOf(output.trim());
  // The run has ended, so a folder that it left is removed here and the test leaves no folder after a failure.
  t.after(() => rmSync(folder, { recursive: true, force: true }));
  assert.match(basename(folder), /^soksak-display-/);
  assert.equal(existsSync(folder), false, `the session folder ${folder} remains after its run`);
  const kept = join(evidence, basename(folder));
  assert.equal(errors, `display-run: the logs of the display session ${folder} are in ${kept}\n`);
  assert.deepEqual(readdirSync(kept).sort(), ['bus.log', 'ibus.log', 'keyring.log', 'xvfb.log']);
});
