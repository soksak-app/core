import assert from 'node:assert/strict';
import { mkdtemp, readFile, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';
import { processes } from '@soksak/window-check/platform/platform.mjs';
import { groupKind } from '@soksak/window-check/process-group.mjs';
import { runCommand } from '../test-command.mjs';

// The cases of a behavior that only the process group of macOS and Linux has are in platform/unix/test-command.test.mjs, because
// Windows has a job object instead of a process group (docs/spec/verification.md#process-groups).
const jobObject = groupKind() === 'job object';

const node = process.execPath;
const task = (source) => [node, ['-e', source]];
// A command that ends on its own gets this limit, so the limit only bounds a hang and never decides the result under load.
const hangMs = 60_000;
// The per-test limit of such a test is above the command limit and also only bounds a hang.
const testHangMs = 70_000;
// A child that stays until a signal ends it, so a limit, a cancellation or a heartbeat always comes before its end.
const forever = 'setInterval(() => {}, 1000)';

// An ended process remains a zombie until its parent reaps it, and kill(pid, 0) on a zombie succeeds. So the judgment uses the state in the
// process table: a process that SIGKILL ended is exiting until the system makes it a zombie, and both states have ended.
function assertEnded(pid) {
  const row = processes().find((entry) => entry.pid === pid);
  if (row === undefined) return;
  assert.notEqual(row.state, 'running', `process ${pid} is running`);
}

test('emits ordered start and terminal events with visible output', { timeout: testHangMs }, async () => {
  const events = [];
  const [command, args] = task("console.log('visible-out'); console.error('visible-err')");
  const result = await runCommand({ id: 'ordered', command, args, timeoutMs: hangMs, onEvent: (event) => events.push(event) });
  assert.equal(result.status, 'pass');
  assert.deepEqual(events.map((event) => event.type), ['start', 'pass']);
  assert.deepEqual(events.at(-1), { type: 'pass', id: 'ordered', elapsedMs: events.at(-1).elapsedMs, exitCode: 0, signal: null, error: null });
  assert.match(result.stdout, /visible-out/);
  assert.match(result.stderr, /visible-err/);
  assert.ok(events.every((event) => event.id === 'ordered' && Number.isFinite(event.elapsedMs)));
});

test('preserves UTF-8 stdout and stderr across split byte chunks', { timeout: testHangMs }, async () => {
  const source = "const out=Buffer.from('한글\\n'); const err=Buffer.from('오류\\n'); process.stdout.write(out.subarray(0,1)); process.stderr.write(err.subarray(0,1)); setTimeout(() => { process.stdout.write(out.subarray(1)); process.stderr.write(err.subarray(1)); }, 10);";
  const [command, args] = task(source);
  const result = await runCommand({ id: 'utf8-split', command, args, timeoutMs: hangMs, onEvent: () => {} });
  assert.equal(result.status, 'pass', JSON.stringify(result));
  assert.equal(result.stdout, '한글\n');
  assert.equal(result.stderr, '오류\n');
});

test('emits heartbeat progress while the command runs', { timeout: testHangMs }, async () => {
  const events = [];
  const controller = new AbortController();
  const [command, args] = task(forever);
  // The child stays until it is cancelled, and the first progress event cancels it, so the result shows the heartbeat.
  const result = await runCommand({ id: 'heartbeat', command, args, timeoutMs: hangMs, heartbeatMs: 30, signal: controller.signal, onEvent: (event) => {
    events.push(event);
    if (event.type === 'progress') controller.abort();
  } });
  assert.equal(result.status, 'cancelled', JSON.stringify(result));
  // The child runs until the group ends after the cancel, and each heartbeat of that time is a progress event, so the
  // number of progress events depends on the time the end takes; the order start, progress, cancelled does not.
  const types = events.map((event) => event.type);
  assert.deepEqual([types[0], types[1], types.at(-1)], ['start', 'progress', 'cancelled'], JSON.stringify(types));
  assert.ok(types.slice(1, -1).every((type) => type === 'progress'), JSON.stringify(types));
});

test('reports nonzero exit as fail', { timeout: testHangMs }, async () => {
  const [command, args] = task('process.exit(7)');
  const result = await runCommand({ id: 'nonzero', command, args, timeoutMs: hangMs, onEvent: () => {} });
  assert.equal(result.status, 'fail');
  assert.equal(result.exitCode, 7);
});

test('reports an absent executable as fail with an error', { timeout: testHangMs }, async () => {
  const events = [];
  const result = await runCommand({ id: 'enoent', command: 'definitely-not-a-command', args: [], timeoutMs: hangMs, onEvent: (event) => events.push(event) });
  assert.equal(result.status, 'fail');
  assert.equal(result.error.code, 'ENOENT');
  assert.equal(events.at(-1).error.code, 'ENOENT');
});

test('times out and reports timeout', { timeout: 2000 }, async () => {
  const events = [];
  const [command, args] = task(forever);
  const result = await runCommand({ id: 'timeout', command, args, timeoutMs: 50, heartbeatMs: 20, onEvent: (event) => events.push(event) });
  assert.equal(result.status, 'timeout');
  assert.equal(events.at(-1).type, 'timeout');
  // The timeout ends the group on every system. A process group ends the leader by SIGTERM; a job object of Windows ends it without a
  // signal, with the exit code 1 of the end of a job.
  const end = { exitCode: events.at(-1).exitCode, signal: events.at(-1).signal };
  assert.deepEqual(end, jobObject ? { exitCode: 1, signal: null } : { exitCode: null, signal: 'SIGTERM' });
  assert.equal(events.at(-1).error, null);
});

test('cancels and reports cancelled', { timeout: testHangMs }, async () => {
  const controller = new AbortController();
  const events = [];
  const [command, args] = task(forever);
  // The start event cancels the command, so the cancellation comes before the limit at any load.
  const result = await runCommand({ id: 'cancel', command, args, timeoutMs: hangMs, signal: controller.signal, onEvent: (event) => {
    events.push(event);
    if (event.type === 'start') controller.abort();
  } });
  assert.equal(result.status, 'cancelled');
  assert.equal(events.at(-1).type, 'cancelled');
  assert.equal(events.at(-1).error, null);
});

test('cleans descendants after the leader exits', { timeout: testHangMs }, async (t) => {
  const directory = await mkdtemp(join(tmpdir(), 'test-command-'));
  t.after(() => rm(directory, { recursive: true, force: true }));
  const pidFile = join(directory, 'pid');
  const source = `const {spawn}=require('node:child_process'); const {writeFileSync}=require('node:fs'); const child=spawn(process.execPath,['-e','setInterval(()=>{},1000)'],{stdio:'ignore'}); writeFileSync(${JSON.stringify(pidFile)},String(child.pid)); process.exit(0);`;
  const [command, args] = task(source);
  const result = await runCommand({ id: 'descendant', command, args, timeoutMs: hangMs, onEvent: () => {} });
  assert.equal(result.status, 'pass', JSON.stringify(result));
  const descendantPid = Number(await readFile(pidFile, 'utf8'));
  assertEnded(descendantPid);
});

test('cleans a descendant that inherits supervisor stdio before close', { timeout: testHangMs }, async (t) => {
  const directory = await mkdtemp(join(tmpdir(), 'test-command-inherit-'));
  t.after(() => rm(directory, { recursive: true, force: true }));
  const pidFile = join(directory, 'pid');
  const source = `const {spawn}=require('node:child_process'); const {writeFileSync}=require('node:fs'); const child=spawn(process.execPath,['-e','setInterval(()=>{},1000)'],{stdio:'inherit'}); writeFileSync(${JSON.stringify(pidFile)},String(child.pid)); process.exit(0);`;
  const [command, args] = task(source);
  const result = await runCommand({ id: 'inherited-stdio', command, args, timeoutMs: hangMs, onEvent: () => {} });
  assert.equal(result.status, 'pass', JSON.stringify(result));
  const descendantPid = Number(await readFile(pidFile, 'utf8'));
  assertEnded(descendantPid);
});

test('turns an event callback exception into a failure and cleans the child', { timeout: testHangMs }, async () => {
  const events = [];
  const [command, args] = task(forever);
  const result = await runCommand({ id: 'callback-error', command, args, timeoutMs: hangMs, heartbeatMs: 20, onEvent: (event) => {
    if (event.type === 'progress') throw new Error('event callback failed');
    events.push(event);
  } });
  assert.equal(result.status, 'fail');
  assert.equal(result.error.message, 'event callback failed');
  assert.equal(events.at(-1).type, 'fail');
});

test('reports a terminal observer exception instead of claiming success', { timeout: testHangMs }, async () => {
  const [command, args] = task('process.stdout.write(\'output-before-terminal\')');
  const result = await runCommand({ id: 'terminal-callback-error', command, args, timeoutMs: hangMs, onEvent: (event) => {
    if (event.type === 'pass') throw new Error('terminal observer failed');
  } });
  assert.equal(result.status, 'fail');
  assert.equal(result.error.message, 'terminal observer failed');
});

test('rejects invalid arguments', { timeout: 2000 }, () => {
  assert.throws(() => runCommand({ id: '', command: node, args: [], timeoutMs: 1, onEvent: () => {} }), /id/);
  assert.throws(() => runCommand({ id: 'bad-timeout', command: node, args: [], timeoutMs: 0, onEvent: () => {} }), /timeoutMs/);
  assert.throws(() => runCommand({ id: 'fractional-timeout', command: node, args: [], timeoutMs: 1.5, onEvent: () => {} }), /timeoutMs/);
  assert.throws(() => runCommand({ id: 'large-timeout', command: node, args: [], timeoutMs: 600001, onEvent: () => {} }), /timeoutMs/);
  assert.throws(() => runCommand({ id: 'large-heartbeat', command: node, args: [], timeoutMs: 1, heartbeatMs: 5001, onEvent: () => {} }), /heartbeatMs/);
  assert.throws(() => runCommand({ id: 'bad-command', command: '', args: [], timeoutMs: 1, onEvent: () => {} }), /command/);
  assert.throws(() => runCommand({ id: 'bad-callback', command: node, args: [], timeoutMs: 1, onEvent: true }), /onEvent/);
  assert.throws(() => runCommand({ id: 'bad-signal', command: node, args: [], timeoutMs: 1, signal: {} }), /signal/);
});

test('keeps a process error and a cleanup error together when both occur', async () => {
  const { combineFailures } = await import('../test-command.mjs');
  const processError = new Error('spawn failed');
  const cleanupError = Object.assign(new Error('SIGTERM to process group 10: kill EPERM; running: pid 10 S'), { code: 'EPERM' });
  const both = combineFailures(processError, cleanupError);
  assert.ok(both instanceof AggregateError, 'the cleanup error replaced the process error');
  assert.deepEqual(both.errors, [processError, cleanupError]);
  assert.equal(combineFailures(processError, null), processError);
  assert.equal(combineFailures(null, cleanupError), cleanupError);
  assert.equal(combineFailures(null, null), null);
});
