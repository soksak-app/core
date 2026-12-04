// The display session of a Linux run ends with the run also when SIGKILL ends the run, which the run cannot handle. The test starts
// a real display run on Xvfb, dbus-daemon, gnome-keyring-daemon and ibus-daemon, so it is a system owner of Linux that the Linux test target
// `make -C packages/native test` runs (docs/operations/examples.md#linux-system-packages).
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { once } from 'node:events';
import { rmSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { test } from 'node:test';
import { processes } from '@soksak/window-check/platform/platform.mjs';
import { boundToRun } from '../../../../platform/linux/session.mjs';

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
  try {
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
    rmSync(dirname(authority), { recursive: true });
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
