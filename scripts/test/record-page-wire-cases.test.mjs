import assert from 'node:assert/strict';
import {execFileSync, spawnSync} from 'node:child_process';
import {mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
import test from 'node:test';
import {fileURLToPath} from 'node:url';

const SCRIPT = fileURLToPath(new URL('../record-page-wire-cases.mjs', import.meta.url));

// A fixture repository: the committed case folder and the test files that open its cases. The test file of a case writes the case
// when PAGE_WIRE_RECORD names it, as the recorder does, and fails when PAGE_WIRE_FAIL names it.
function fixture(committed) {
  const root = mkdtempSync(join(tmpdir(), 'record-page-wire-'));
  const cases = join(root, 'cases');
  const tests = join(root, 'tests');
  mkdirSync(cases, {recursive: true});
  mkdirSync(tests, {recursive: true});
  for (const [name, kase] of Object.entries(committed)) writeFileSync(join(cases, `${name}.json`), `${JSON.stringify(kase, null, 2)}\n`);
  const git = (...args) => execFileSync('git', ['-c', 'user.name=t', '-c', 'user.email=t@example.invalid', ...args], {cwd: cases, stdio: 'pipe'});
  git('init', '-q');
  git('add', '.');
  git('commit', '-q', '-m', 'cases');
  return {root, cases, tests};
}

const step = (name, payload) => ({call: {name, payload}});
const reply = (result) => ({reply: {result}});

// The record of a case: the test writes the recorded steps to the case file, or fails.
const recordingTest = (name, steps, members = {}) => `
import {writeFileSync} from 'node:fs';
import test from 'node:test';
function selectPageWire(name) { return name; }
selectPageWire('${name}');
test('records ${name}', () => {
  if (process.env.PAGE_WIRE_RECORD !== '${name}') return;
  const steps = ${JSON.stringify(steps)};
  writeFileSync(new URL('../cases/${name}.json', import.meta.url), JSON.stringify({name: '${name}', description: 'recorded', replay: true, ...${JSON.stringify(members)}, steps}, null, 2) + '\\n');
  if (process.env.PAGE_WIRE_FAIL === '${name}') throw new Error('the page answered an unknown call');
});
`;

function run(args, env = {}) {
  return spawnSync(process.execPath, [SCRIPT, ...args], {encoding: 'utf8', env: {...process.env, ...env}, stdio: 'pipe'});
}

test('a batch records each case, classifies the change against HEAD, and writes the TSV report', () => {
  const same = [step('a', {x: 1}), reply({ok: true})];
  const f = fixture({
    order: {name: 'order', description: 'd', replay: true, steps: [step('a', {x: 1}), reply({ok: true}), step('b', {}), reply({ok: 2})]},
    logged: {name: 'logged', description: 'd', replay: true, steps: [step('a', {x: 1}), reply({ok: true})]},
    split: {name: 'split', description: 'd', replay: true, steps: same},
    other: {name: 'other', description: 'd', replay: true, steps: same},
    failing: {name: 'failing', description: 'd', replay: true, steps: same},
  });
  // The recorded steps of each case; the order case swaps its two calls, the logged case adds a log call and its reply.
  writeFileSync(join(f.tests, 'order.test.mjs'), recordingTest('order', [step('b', {}), reply({ok: 2}), step('a', {x: 1}), reply({ok: true})]));
  writeFileSync(join(f.tests, 'logged.test.mjs'), recordingTest('logged', [step('a', {x: 1}), reply({ok: true}), step('log', {action: 'clock'}), reply({})]));
  writeFileSync(join(f.tests, 'split.test.mjs'), recordingTest('split', same, {start: 'start-1'}));
  writeFileSync(join(f.tests, 'other.test.mjs'), recordingTest('other', [step('a', {x: 2}), reply({ok: true})]));
  writeFileSync(join(f.tests, 'failing.test.mjs'), recordingTest('failing', [step('a', {x: 9})]));
  const report = join(f.root, 'report', 'batch.tsv');
  try {
    const result = run(['--cases', f.cases, '--tests', f.tests, '--report', report, '--jobs', '6'], {PAGE_WIRE_FAIL: 'failing'});
    assert.equal(result.status, 1, result.stderr);
    const rows = readFileSync(report, 'utf8').trim().split('\n').map((line) => line.split('\t'));
    assert.deepEqual(rows[0], ['case', 'file', 'record_exit', 'class', 'note']);
    const byCase = Object.fromEntries(rows.slice(1).map((row) => [row[0], row]));
    assert.equal(byCase.order[3], 'order');
    assert.equal(byCase.logged[3], 'log-added');
    assert.equal(byCase.split[3], 'start-split');
    assert.equal(byCase.other[3], 'other');
    assert.match(byCase.other[4], /first differing step 0/);
    assert.equal(byCase.failing[2], '1');
    assert.equal(byCase.failing[3], 'record-failed');
    // A failed record run restores the committed case: the file holds the steps of HEAD, not the failed run's.
    assert.deepEqual(JSON.parse(readFileSync(join(f.cases, 'failing.json'), 'utf8')).steps, same);
    assert.equal(byCase.order[2], '0');
    // Every case of the folder is listed, none is dropped.
    assert.equal(rows.length - 1, 5);
  } finally {
    rmSync(f.root, {recursive: true, force: true});
  }
});

test('a case that no test file opens is reported as an error and the batch exits non-zero', () => {
  const f = fixture({lonely: {name: 'lonely', description: 'd', replay: true, steps: []}});
  const report = join(f.root, 'batch.tsv');
  try {
    const result = run(['--cases', f.cases, '--tests', f.tests, '--report', report]);
    assert.equal(result.status, 1);
    const [, row] = readFileSync(report, 'utf8').trim().split('\n').map((line) => line.split('\t'));
    assert.equal(row[0], 'lonely');
    assert.equal(row[3], 'error');
    assert.match(row[4], /no test file opens the case/);
  } finally {
    rmSync(f.root, {recursive: true, force: true});
  }
});

test('a report path inside the repository is refused', () => {
  const f = fixture({a: {name: 'a', description: 'd', replay: true, steps: []}});
  try {
    const result = run(['--cases', f.cases, '--tests', f.tests, '--report', join(fileURLToPath(new URL('../..', import.meta.url)), 'batch.tsv')]);
    assert.equal(result.status, 2);
    assert.match(result.stderr, /inside the repository/);
  } finally {
    rmSync(f.root, {recursive: true, force: true});
  }
});
