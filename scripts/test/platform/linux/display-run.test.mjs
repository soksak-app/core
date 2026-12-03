// The display run of the Linux test targets: it ends the command and then its display session after the command ended and after a
// signal of the run, and the Makefiles start no display through xvfb-run. The session is injected, so the owners run on any system;
// the Linux test targets run the display run against Xvfb and dbus-daemon.
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { EventEmitter } from 'node:events';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { test } from 'node:test';
import { runInDisplay } from '../../../platform/linux/display-run.mjs';

const ROOT = join(import.meta.dirname, '../../../..');

/** A session that records its end in `events`, and fails its end with `failure` when one is given. */
function session(events, failure) {
  return async () => {
    events.push('open');
    return { env: { DISPLAY: ':77' }, end: async () => { events.push('end'); if (failure) throw new Error(failure); } };
  };
}

/** start of runInDisplay that records the end of the command in `events` and checks the variables of the session. */
function recordingStart(events) {
  return (command, args, options) => {
    assert.equal(options.env.DISPLAY, ':77');
    const child = spawn(command, args, { ...options, stdio: 'ignore' });
    child.once('exit', (code, signal) => events.push(`exit ${code} ${signal}`));
    return child;
  };
}

test('a signal of the run ends the command, then the session, and the run answers 128 plus the signal number', { timeout: 10000 }, async () => {
  const events = [];
  const written = [];
  const signals = new EventEmitter();
  const start = recordingStart(events);
  const run = runInDisplay('sleep', ['30'], {
    openSession: session(events), signals, write: (text) => written.push(text),
    start: (command, args, options) => {
      const child = start(command, args, options);
      child.once('spawn', () => signals.emit('SIGTERM', 'SIGTERM'));
      return child;
    },
  });
  assert.equal(await run, 143);
  assert.deepEqual(events, ['open', 'exit null SIGTERM', 'end']);
  assert.deepEqual(written, ['sleep ended with signal SIGTERM']);
  assert.equal(signals.listenerCount('SIGTERM'), 0);
});

test('the run answers the status of the command, and 1 when the session of a command that succeeded did not end cleanly', { timeout: 10000 }, async () => {
  const events = [];
  const written = [];
  const options = (failure) => ({ openSession: session(events, failure), start: recordingStart(events), signals: new EventEmitter(), write: (text) => written.push(text) });
  assert.equal(await runInDisplay('sh', ['-c', 'exit 3'], options()), 3);
  assert.equal(await runInDisplay('true', [], options('Xvfb ended with code 1')), 1);
  assert.deepEqual(events, ['open', 'exit 3 null', 'end', 'open', 'exit 0 null', 'end']);
  assert.deepEqual(written, ['the display session did not end cleanly: Xvfb ended with code 1']);
});

test('a command that cannot start is reported and its session ends', { timeout: 10000 }, async () => {
  const events = [];
  const written = [];
  const status = await runInDisplay('/nonexistent/command', [], { openSession: session(events), start: spawn, signals: new EventEmitter(), write: (text) => written.push(text) });
  assert.equal(status, 1);
  assert.deepEqual(events, ['open', 'end']);
  assert.match(written[0], /^cannot start \/nonexistent\/command: spawn \/nonexistent\/command ENOENT$/);
});

test('the Makefiles start the displays of the Linux test targets through the display run and none through xvfb-run', () => {
  for (const file of ['Makefile', 'packages/native/Makefile']) {
    const lines = readFileSync(join(ROOT, file), 'utf8').split('\n');
    const starts = lines.flatMap((line, index) => (/xvfb-run/.test(line) && !line.trimStart().startsWith('#') ? [`${file}:${index + 1}: ${line.trim()}`] : []));
    assert.deepEqual(starts, [], `${file} starts xvfb-run, which leaves its Xvfb server after a signal ends it`);
    assert.ok(lines.some((line) => line.includes('scripts/platform/linux/display-run.mjs')), `${file} does not start the display run`);
  }
});
