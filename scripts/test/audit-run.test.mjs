import assert from 'node:assert/strict';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';

import { auditRun } from '../audit-run.mjs';

const objectFields = (properties = {}, required = Object.keys(properties)) => ({
  $schema: 'https://json-schema.org/draft/2020-12/schema',
  type: 'object',
  properties,
  required,
});

const catalog = {
  schema: 3,
  layers: ['host', 'native', 'sidecar'],
  chains: { input: ['host.sidecar.request'] },
  budget: { lifecycle: { events: 1e12, bytes: 1e15 }, io: { events: 1e12, bytes: 1e15 } },
  events: {
    'host.sidecar.request': { layer: 'host', class: 'io', level: 'info', cids: 'required', fields: objectFields({ name: { type: 'string' } }) },
    'log.open': { layer: 'host', class: 'lifecycle', level: 'info', fields: objectFields({ schema: { type: 'number' }, pid: { type: 'number' }, role: { type: 'string' }, boot: { type: 'string' } }) },
    'host.test.start': { layer: 'host', class: 'lifecycle', level: 'info', fields: objectFields({ name: { type: 'string' }, run: { type: 'string' } }) },
    'host.test.end': { layer: 'host', class: 'lifecycle', level: 'info', fields: objectFields({ name: { type: 'string' }, run: { type: 'string' }, result: { type: 'string' } }) },
    'host.window.event': { layer: 'host', class: 'lifecycle', level: 'info', fields: objectFields({ window: { type: 'string' }, kind: { type: 'string' } }) },
    'host.update.start': { layer: 'host', class: 'lifecycle', level: 'info', fields: objectFields() },
    'native.workspace.notified': { layer: 'native', class: 'lifecycle', level: 'info', fields: objectFields({ name: { type: 'string' }, bundle: { type: ['string', 'null'] } }) },
    'log.policy': { layer: 'host', class: 'lifecycle', level: 'info', fields: objectFields({ source: { type: 'string' }, classes: { type: 'object' } }) },
    'host.record.<level>': { layer: 'host', class: 'lifecycle', level: ['error', 'info'], fields: objectFields({ where: { type: 'string' }, text: { type: 'string' } }) },
    'sidecar.record.<level>': { layer: 'sidecar', class: 'lifecycle', level: ['error', 'info'], fields: objectFields({ where: { type: 'string' }, text: { type: 'string' } }) },
  },
};

const BOOT = '1-2';
const US = 1_791_000_000_000_000;
const event = (seq, name, fields, extra = {}) => JSON.stringify({ ts_us: US + seq * 1000, mono_ns: 7_000_000_000 + seq * 1_000_000, seq, level: 'info', class: 'lifecycle', layer: 'host', event: name, fields, ...extra });
const open = (role, boot, seq = 1) => event(seq, 'log.open', { schema: 3, pid: 3, role, boot }, { layer: role === 'host' ? 'host' : 'sidecar' });
const start = (seq, name) => event(seq, 'host.test.start', { name, run: 'run-1' });
const end = (seq, name, result = 'pass') => event(seq, 'host.test.end', { name, run: 'run-1', result });
const failure = (seq, text) => event(seq, 'host.record.error', { where: 'place', text }, { level: 'error' });
const workspace = (seq, name) => event(seq, 'native.workspace.notified', { name, bundle: null }, { layer: 'native' });
const focus = (seq) => event(seq, 'host.window.event', { window: 'w', kind: 'focus' });

/** A run folder with a configuration folder holding `files` (name to lines) and `marks` (records of marks.jsonl). */
function fixture(t, { files, marks, manifest }) {
  const root = mkdtempSync(join(tmpdir(), 'audit-run-'));
  t.after(() => rmSync(root, { recursive: true }));
  const config = join(root, 'config');
  mkdirSync(join(config, 'logs'), { recursive: true });
  for (const [name, lines] of Object.entries(files)) writeFileSync(join(config, 'logs', name), `${lines.join('\n')}\n`);
  const folder = join(root, 'run');
  mkdirSync(folder);
  const mark = (record) => ({ run: 'run-1', app: 'fixture', config, name: 't1', ts_us: US, ...record });
  writeFileSync(join(folder, 'marks.jsonl'), marks(mark).map((record) => JSON.stringify(record)).join('\n') + '\n');
  // The manifest of the test runner: `{name, started_us, ended_us}` of each test file of the run.
  if (manifest !== undefined) writeFileSync(join(folder, 'manifest.json'), JSON.stringify({ schema: 1, run: 'run-1', tests: manifest }));
  return { root, config, folder, host: join(config, 'logs', `host-${BOOT}.jsonl`) };
}

const judgment = (folder) => JSON.parse(readFileSync(join(folder, 'judgment.json'), 'utf8'));

test('mixed run marks cannot produce a current passing judgment', { timeout: 5000 }, (t) => {
  const { folder } = fixture(t, {
    files: { [`host-${BOOT}.jsonl`]: [open('host', BOOT), start(2, 't1'), end(3, 't1')] },
    marks: (mark) => [mark({ kind: 'start', boot: BOOT, seq: 2 }),
      mark({ kind: 'end', boot: BOOT, seq: 3, run: 'another-run' })],
  });
  writeFileSync(join(folder, 'judgment.json'), JSON.stringify({ schema: 1, run: 'old', audit: { status: 'pass', findings: [] } }));
  assert.throws(() => auditRun(catalog, folder), /marks belong to different runs/);
  assert.equal(judgment(folder).audit.status, 'fail');
});

test('a test whose range holds its expected events and only declared errors passes, and its row names the lines', (t) => {
  const { folder, host } = fixture(t, {
    files: { [`host-${BOOT}.jsonl`]: [open('host', BOOT), start(2, 't1'), focus(3), failure(4, 'cannot open: /x'), end(5, 't1')] },
    marks: (mark) => [
      mark({ kind: 'start', boot: BOOT, seq: 2 }),
      mark({ kind: 'expect_error', pattern: 'cannot open: .*', flags: '' }),
      mark({ kind: 'expect_event', event: 'host.window.event' }),
      mark({ kind: 'end', boot: BOOT, seq: 5 }),
    ],
  });
  assert.deepEqual(auditRun(catalog, folder), []);
  const { tests, audit } = judgment(folder);
  assert.deepEqual(audit, { status: 'pass', findings: [] });
  assert.equal(tests.length, 1);
  assert.deepEqual(tests[0], {
    name: 't1', app: 'fixture', result: 'pass', boot: BOOT,
    from: { seq: 2, file: host, line: 2 }, to: { seq: 5, file: host, line: 5 },
    errors: [{ file: host, line: 4, text: 'error host place: cannot open: /x', declared: true }],
    expected: [{ event: 'host.window.event', found: 1 }], missing: [], sleeps: [],
  });
});

test('an error that a test declares with expectRecords by its event and pattern is declared, and another event name is not', (t) => {
  const { folder, host } = fixture(t, {
    files: { [`host-${BOOT}.jsonl`]: [open('host', BOOT), start(2, 't1'), failure(3, 'cannot open: /x'), end(4, 't1'),
      start(5, 't2'), failure(6, 'cannot open: /y'), end(7, 't2')] },
    marks: (mark) => [
      mark({ kind: 'start', boot: BOOT, seq: 2 }),
      mark({ kind: 'expect_record', event: 'host.record.error', pattern: 'cannot open', flags: '', reason: 'the check opens a missing file' }),
      mark({ kind: 'end', boot: BOOT, seq: 4 }),
      mark({ kind: 'start', name: 't2', boot: BOOT, seq: 5 }),
      mark({ kind: 'expect_record', name: 't2', event: 'workbench.record.error', pattern: 'cannot open', flags: '', reason: 'a declaration of another event' }),
      mark({ kind: 'end', name: 't2', boot: BOOT, seq: 7 }),
    ],
  });
  assert.deepEqual(auditRun(catalog, folder), [`${host}:6: undeclared error place: cannot open: /y`]);
  assert.deepEqual(judgment(folder).tests.map(({ name, result }) => [name, result]), [['t1', 'pass'], ['t2', 'fail']]);
});

test('an error in the range that the test did not declare is a finding with the file and the line, and the row fails', (t) => {
  const { folder, host } = fixture(t, {
    files: { [`host-${BOOT}.jsonl`]: [open('host', BOOT), start(2, 't1'), failure(3, 'boom'), end(4, 't1')] },
    marks: (mark) => [mark({ kind: 'start', boot: BOOT, seq: 2 }), mark({ kind: 'end', boot: BOOT, seq: 4 })],
  });
  assert.deepEqual(auditRun(catalog, folder), [`${host}:3: undeclared error place: boom`]);
  const [row] = judgment(folder).tests;
  assert.equal(row.result, 'fail');
  assert.deepEqual(row.errors.map(({ declared }) => declared), [false]);
});

test('a sleep of the system or of the displays in the range of a test is a finding that names it, and the row fails', (t) => {
  const { folder, host } = fixture(t, {
    files: { [`host-${BOOT}.jsonl`]: [open('host', BOOT), start(2, 't1'), workspace(3, 'NSWorkspaceWillSleepNotification'),
      workspace(4, 'NSWorkspaceDidWakeNotification'), end(5, 't1'), start(6, 't2'), workspace(7, 'NSWorkspaceScreensDidSleepNotification'),
      end(8, 't2'), start(9, 't3'), workspace(10, 'NSWorkspaceDidActivateApplicationNotification'), end(11, 't3')] },
    marks: (mark) => [mark({ kind: 'start', boot: BOOT, seq: 2 }), mark({ kind: 'end', boot: BOOT, seq: 5 }),
      mark({ kind: 'start', name: 't2', boot: BOOT, seq: 6 }), mark({ kind: 'end', name: 't2', boot: BOOT, seq: 8 }),
      mark({ kind: 'start', name: 't3', boot: BOOT, seq: 9 }), mark({ kind: 'end', name: 't3', boot: BOOT, seq: 11 })],
  });
  assert.deepEqual(auditRun(catalog, folder), [
    `${host}:3: test t1 of fixture ran while the system slept (NSWorkspaceWillSleepNotification), so its waits for frames and its times measured no work of the application`,
    `${host}:7: test t2 of fixture ran while the displays slept (NSWorkspaceScreensDidSleepNotification), so its waits for frames and its times measured no work of the application`,
  ]);
  const rows = judgment(folder).tests;
  assert.deepEqual(rows.map(({ result }) => result), ['fail', 'fail', 'pass']);
  assert.deepEqual(rows[0].sleeps, [{ file: host, line: 3, name: 'NSWorkspaceWillSleepNotification' }]);
  assert.deepEqual(rows[2].sleeps, []);
});

test('a test that omits an expected event fails with the missing name at its end mark', (t) => {
  const { folder, host } = fixture(t, {
    files: { [`host-${BOOT}.jsonl`]: [open('host', BOOT), start(2, 't1'), end(3, 't1')] },
    marks: (mark) => [
      mark({ kind: 'start', boot: BOOT, seq: 2 }), mark({ kind: 'expect_event', event: 'host.update.start' }), mark({ kind: 'end', boot: BOOT, seq: 3 }),
    ],
  });
  assert.deepEqual(auditRun(catalog, folder), [
    `${join(folder, 'marks.jsonl')}:3: test t1 of fixture expected the event host.update.start and ${host} lines 2-3 hold none`,
  ]);
  const [row] = judgment(folder).tests;
  assert.equal(row.result, 'fail');
  assert.deepEqual(row.missing, ['host.update.start']);
});

test('an error between the tests of the run, and a start mark without an end mark, are findings', (t) => {
  const { folder, host } = fixture(t, {
    files: { [`host-${BOOT}.jsonl`]: [open('host', BOOT), start(2, 't1'), end(3, 't1'), failure(4, 'between'), start(5, 't2'), focus(6)] },
    marks: (mark) => [mark({ kind: 'start', boot: BOOT, seq: 2 }), mark({ kind: 'end', boot: BOOT, seq: 3 }),
      mark({ kind: 'start', name: 't2', boot: BOOT, seq: 5 })],
    manifest: [{ name: 'e2e/x.test.mjs', started_us: US, ended_us: US + 7000 }],
  });
  assert.deepEqual(auditRun(catalog, folder), [
    `${host}:4: undeclared error place: between`,
    `${join(folder, 'marks.jsonl')}:3: test t2 of fixture has a start mark and no end mark; its range ends with its file process e2e/x.test.mjs`,
  ]);
  assert.equal(judgment(folder).tests[1].result, 'fail');
});

test('a start mark without an end mark ends at the end of its file process, so a later error that a later test declares is not charged to it', (t) => {
  // The process of the file a.test.mjs ends after seq 3 while t1 runs; t2 of b.test.mjs declares the error at seq 6.
  const { folder, host } = fixture(t, {
    files: { [`host-${BOOT}.jsonl`]: [open('host', BOOT), start(2, 't1'), focus(3), focus(4), start(5, 't2'), failure(6, 'later'), end(7, 't2')] },
    marks: (mark) => [mark({ kind: 'start', boot: BOOT, seq: 2, ts_us: US + 2100 }),
      mark({ kind: 'start', name: 't2', boot: BOOT, seq: 5, ts_us: US + 5100 }),
      mark({ kind: 'expect_error', name: 't2', pattern: 'later', flags: '', ts_us: US + 5200 }),
      mark({ kind: 'end', name: 't2', boot: BOOT, seq: 7, ts_us: US + 7100 })],
    manifest: [{ name: 'e2e/a.test.mjs', started_us: US, ended_us: US + 3500 }, { name: 'e2e/b.test.mjs', started_us: US + 4000, ended_us: US + 8000 }],
  });
  assert.deepEqual(auditRun(catalog, folder), [
    `${join(folder, 'marks.jsonl')}:1: test t1 of fixture has a start mark and no end mark; its range ends with its file process e2e/a.test.mjs`,
  ]);
  const [first, second] = judgment(folder).tests;
  assert.deepEqual(first.errors, []);
  assert.deepEqual(second.errors, [{ file: host, line: 6, text: 'error host place: later', declared: true }]);
});

test('a run whose last test has no end mark audits a log of more events than the call stack holds arguments', { timeout: 60000 }, (t) => {
  const events = Array.from({ length: 300_000 }, (_, i) => focus(i + 3));
  const { folder } = fixture(t, {
    files: { [`host-${BOOT}.jsonl`]: [open('host', BOOT), start(2, 't1'), ...events] },
    marks: (mark) => [mark({ kind: 'start', boot: BOOT, seq: 2 })],
    manifest: [{ name: 'e2e/x.test.mjs', started_us: US, ended_us: US + 400_000_000 }],
  });
  assert.deepEqual(auditRun(catalog, folder), [`${join(folder, 'marks.jsonl')}:1: test t1 of fixture has a start mark and no end mark; its range ends with its file process e2e/x.test.mjs`]);
  assert.equal(judgment(folder).volume[0].classes.lifecycle.events, 300_001);
});

test('an error before the first start mark or after the last end mark of the run belongs to no test of the run and is not judged', (t) => {
  // A configuration folder holds the logs of earlier runs and of a person's use of the application.
  const { folder } = fixture(t, {
    files: { [`host-${BOOT}.jsonl`]: [open('host', BOOT), failure(2, 'an earlier run'), start(3, 't1'), end(4, 't1'), failure(5, 'a later use')] },
    marks: (mark) => [mark({ kind: 'start', boot: BOOT, seq: 3 }), mark({ kind: 'end', boot: BOOT, seq: 4 })],
  });
  assert.deepEqual(auditRun(catalog, folder), []);
  assert.equal(judgment(folder).tests[0].result, 'pass');
});

test('a chain finding of an earlier process before the first start mark belongs to no test of the run and is not judged', (t) => {
  // An earlier process of the configuration folder left a chain that stops after its first event. Both processes apply
  // the policy that stores every level, as the debug switch sets it; under the default policy, which stores only error,
  // the chain asks for no hop.
  const chained = { ...catalog, chains: { input: ['host.sidecar.request', 'host.update.start'] } };
  const request = (seq, cid) => event(seq, 'host.sidecar.request', { name: 'n' }, { class: 'io', cids: [cid] });
  const debugOn = (seq) => event(seq, 'log.policy', { source: 'file', classes: { lifecycle: 'trace', input: 'trace', call: 'trace', io: 'trace', frame: 'trace' } });
  const { folder, config } = fixture(t, {
    files: {
      'host-0-1.jsonl': [open('host', '0-1'), debugOn(2), request(3, 'c-old')],
      [`host-${BOOT}.jsonl`]: [open('host', BOOT, 10), debugOn(11), start(12, 't1'), request(13, 'c-new'), end(14, 't1')],
    },
    marks: (mark) => [mark({ kind: 'start', boot: BOOT, seq: 12 }), mark({ kind: 'end', boot: BOOT, seq: 14 })],
  });
  assert.deepEqual(auditRun(chained, folder), [`${join(config, 'logs', `host-${BOOT}.jsonl`)}:4: chain input of c-new lacks host.update.start`]);
});

test('a class that stores more events or bytes per minute than its budget over a run of a minute or more is a finding, and the judgment holds the volume of each class', (t) => {
  // Three lifecycle events in the span of 90 s between the marks are 2 events per minute.
  const tight = { ...catalog, budget: { ...catalog.budget, lifecycle: { events: 1, bytes: 100000000 } } };
  const late = (seq, name) => event(seq, 'host.test.end', { name, run: 'run-1', result: 'pass' }, { ts_us: US + 2000 + 90_000_000 });
  const { folder, config } = fixture(t, {
    files: { [`host-${BOOT}.jsonl`]: [open('host', BOOT), start(2, 't1'), focus(3), late(4, 't1')] },
    marks: (mark) => [mark({ kind: 'start', boot: BOOT, seq: 2 }), mark({ kind: 'end', boot: BOOT, seq: 4 })],
  });
  const findings = auditRun(tight, folder);
  assert.equal(findings.length, 1);
  assert.match(findings[0], /marks\.jsonl:1: the class lifecycle of .+ stored 2 events per minute, above its budget of 1/);
  assert.deepEqual(judgment(folder).audit, { status: 'fail', findings },
    'a global volume failure must remain failed even when every test row passes');
  const volume = judgment(folder).volume;
  assert.deepEqual(volume.map(({ config: folderOf, classes }) => [folderOf, Object.keys(classes)]), [[config, ['lifecycle']]]);
  assert.equal(volume[0].classes.lifecycle.events, 3);
  assert.equal(volume[0].minutes, 1.5);
});

test('the trace events of a class are counted in its volume and not judged against its budget', (t) => {
  // Three trace events and one info event of the class lifecycle in the span of 90 s: the info event is 1 event per minute, within
  // the budget of 1, and the trace events are counted apart.
  const tight = { ...catalog, budget: { ...catalog.budget, lifecycle: { events: 1, bytes: 100000000 } } };
  const late = (seq, name) => event(seq, 'host.test.end', { name, run: 'run-1', result: 'pass' }, { ts_us: US + 2000 + 90_000_000 });
  const traced = (seq) => event(seq, 'host.window.event', { window: 'w', kind: 'focus' }, { level: 'trace' });
  const { folder } = fixture(t, {
    files: {
      [`host-${BOOT}.jsonl`]: [open('host', BOOT), start(2, 't1'), late(6, 't1')],
      [`host-${BOOT}.debug.jsonl`]: [open('host', BOOT, 1), traced(3), traced(4), traced(5)],
    },
    marks: (mark) => [mark({ kind: 'start', boot: BOOT, seq: 2 }), mark({ kind: 'end', boot: BOOT, seq: 6 })],
  });
  assert.deepEqual(auditRun(tight, folder), []);
  const { lifecycle } = judgment(folder).volume[0].classes;
  assert.equal(lifecycle.events, 2);
  assert.equal(lifecycle.eventsPerMinute, 1);
  assert.equal(lifecycle.trace.events, 3);
  assert.equal(lifecycle.trace.eventsPerMinute, 2);
});

test('a run shorter than a minute records the volume of each class without judging it against the budget', (t) => {
  // Three lifecycle events in 2 ms are 90000 events per minute, a rate of a burst and not of a minute.
  const tight = { ...catalog, budget: { ...catalog.budget, lifecycle: { events: 1000, bytes: 100000000 } } };
  const { folder } = fixture(t, {
    files: { [`host-${BOOT}.jsonl`]: [open('host', BOOT), start(2, 't1'), focus(3), end(4, 't1')] },
    marks: (mark) => [mark({ kind: 'start', boot: BOOT, seq: 2 }), mark({ kind: 'end', boot: BOOT, seq: 4 })],
  });
  assert.deepEqual(auditRun(tight, folder), []);
  assert.equal(judgment(folder).volume[0].classes.lifecycle.eventsPerMinute, 90000);
});

test('a catalog without a budget, or a class of a run that the budget does not name, is refused or a finding', (t) => {
  const { folder } = fixture(t, {
    files: { [`host-${BOOT}.jsonl`]: [open('host', BOOT), start(2, 't1'), end(3, 't1')] },
    marks: (mark) => [mark({ kind: 'start', boot: BOOT, seq: 2 }), mark({ kind: 'end', boot: BOOT, seq: 3 })],
  });
  const { budget, ...none } = catalog;
  assert.throws(() => auditRun(none, folder), /the catalog declares no budget/);
  assert.equal(judgment(folder).audit.status, 'fail');
  assert.match(judgment(folder).audit.findings.join('\n'), /the catalog declares no budget/);
  const partial = { ...catalog, budget: { io: budget.io } };
  assert.match(auditRun(partial, folder)[0], /the class lifecycle of .+ has no budget/);
});

test('the logs of every layer under the configuration folders of the marks are audited, and a sidecar error is placed by time', (t) => {
  const sidecar = (seq, text, offset) => JSON.stringify({ ts_us: US + offset, mono_ns: 7_000_000_000 + offset * 1000, seq, level: 'error', class: 'lifecycle', layer: 'sidecar', event: 'sidecar.record.error', fields: { where: 'probe', text } });
  const { folder, config } = fixture(t, {
    files: {
      [`host-${BOOT}.jsonl`]: [open('host', BOOT), start(2, 't1'), event(3, 'host.window.event', { window: 'w' }), end(4, 't1')],
      // The error at 99 ms is after the last end mark of the run, so the run does not judge it.
      'probe-3-4.jsonl': [open('probe', '3-4'), sidecar(2, 'inside', 2500), sidecar(3, 'late', 99000)],
    },
    marks: (mark) => [mark({ kind: 'start', boot: BOOT, seq: 2 }), mark({ kind: 'end', boot: BOOT, seq: 4 })],
  });
  const probe = join(config, 'logs', 'probe-3-4.jsonl');
  assert.deepEqual(auditRun(catalog, folder), [
    `${join(config, 'logs', `host-${BOOT}.jsonl`)}:3: fields do not match the schema of host.window.event: data must have required property 'kind'`,
    `${probe}:2: undeclared error probe: inside`,
  ]);
  const [row] = judgment(folder).tests;
  assert.deepEqual(row.errors.map(({ line, declared }) => [line, declared]), [[2, false]]);
});

test('a run without marks.jsonl, a malformed mark, or a declaration without a start is an error that names the file and line', (t) => {
  const empty = mkdtempSync(join(tmpdir(), 'audit-run-'));
  t.after(() => rmSync(empty, { recursive: true }));
  assert.throws(() => auditRun(catalog, empty), /marks\.jsonl: the run left no test marks/);
  const bad = fixture(t, { files: { [`host-${BOOT}.jsonl`]: [open('host', BOOT)] }, marks: (mark) => [mark({ kind: 'start', boot: BOOT, seq: 1 }), { kind: 'sideways' }] });
  assert.throws(() => auditRun(catalog, bad.folder), /marks\.jsonl:2: kind sideways is not start, end, expect_error, expect_event or expect_record/);
  const orphan = fixture(t, { files: { [`host-${BOOT}.jsonl`]: [open('host', BOOT)] }, marks: (mark) => [mark({ kind: 'expect_event', event: 'host.update.start' })] });
  assert.throws(() => auditRun(catalog, orphan.folder), /marks\.jsonl:1: expect_event of t1 has no open start mark/);
});

test('a start mark without an end mark in a run without a manifest, or in no test file of the manifest, is an error that names the mark', (t) => {
  const files = { [`host-${BOOT}.jsonl`]: [open('host', BOOT), start(2, 't1')] };
  const marks = (mark) => [mark({ kind: 'start', boot: BOOT, seq: 2 })];
  const bare = fixture(t, { files, marks });
  assert.throws(() => auditRun(catalog, bare.folder), /manifest\.json: the manifest of the run, which ends the range of a test without an end mark \(.*marks\.jsonl:1\), cannot be read/);
  const outside = fixture(t, { files, marks, manifest: [{ name: 'e2e/x.test.mjs', started_us: US + 10, ended_us: US + 20 }] });
  assert.throws(() => auditRun(catalog, outside.folder), /marks\.jsonl:1: the start mark of t1 at ts_us \d+ lies in 0 test files of .*manifest\.json; the range of a test without an end mark ends with the process of exactly one file/);
});

test('the events of a sidecar installed in a configuration folder of the run are audited against its catalog', (t) => {
  const alpha = JSON.parse(readFileSync(new URL('../../docs/spec/cases/log-contract/extension/alpha.json', import.meta.url), 'utf8'));
  const { folder, config } = fixture(t, {
    files: {
      [`host-${BOOT}.jsonl`]: [open('host', BOOT), start(2, 't1'), end(3, 't1')],
      'alpha-3-4.jsonl': [open('alpha', '3-4'), event(2, 'sidecar.alpha.start', { pid: 3 }, { layer: 'sidecar' }), event(3, 'sidecar.alpha.surprise', {}, { layer: 'sidecar' })],
    },
    marks: (mark) => [mark({ kind: 'start', boot: BOOT, seq: 2 }), mark({ kind: 'end', boot: BOOT, seq: 3 })],
  });
  const path = 'sidecars/alpha/1.0.0/platform';
  mkdirSync(join(config, 'plugins'));
  mkdirSync(join(config, path), { recursive: true });
  writeFileSync(join(config, 'plugins', 'installed.json'), JSON.stringify({ format: 3, plugins: {}, sidecars: { alpha: { version: '1.0.0', path } } }));
  writeFileSync(join(config, path, 'sidecar.json'), JSON.stringify({ displayName: 'soksak://sidecar/alpha', executable: 'bin/alpha', protocol: 1, events: 'events.json' }));
  writeFileSync(join(config, path, 'events.json'), JSON.stringify(alpha));
  assert.deepEqual(auditRun(catalog, folder), [`${join(config, 'logs', 'alpha-3-4.jsonl')}:3: event sidecar.alpha.surprise is not declared`]);
});
