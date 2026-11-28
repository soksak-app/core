import assert from 'node:assert/strict';
import {execFileSync, spawnSync} from 'node:child_process';
import {existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
import test from 'node:test';
import {fileURLToPath} from 'node:url';

import {classify} from '../record-page-wire-cases.mjs';

const SCRIPT = fileURLToPath(new URL('../record-page-wire-cases.mjs', import.meta.url));

// A fixture repository: the committed case folder and the test files that record its cases. The runner attributes the cases to the
// files through the list that each run writes, so a test file in the fixture opens its cases through variables, as the workbench helpers do.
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

// A test file of the fixture. Each test opens one case: it lists the open in PAGE_WIRE_RECORD_LIST, writes the case when
// PAGE_WIRE_RECORD names it or names every case ('*'), lists the write, and fails after the write when PAGE_WIRE_FAIL names it.
const recordingFile = (specs) => `
import {appendFileSync, writeFileSync} from 'node:fs';
import {fileURLToPath} from 'node:url';
import test from 'node:test';
const specs = ${JSON.stringify(specs)};
const casePath = (name) => fileURLToPath(new URL('../cases/' + name + '.json', import.meta.url));
const mark = (kind, name) => { if (process.env.PAGE_WIRE_RECORD_LIST) appendFileSync(process.env.PAGE_WIRE_RECORD_LIST, kind + ' ' + casePath(name) + '\\n'); };
function selectPageWire(name) { return name; }
for (const name of Object.keys(specs)) {
  test('opens ' + name, () => {
    selectPageWire(name);
    mark('open', name);
    const target = process.env.PAGE_WIRE_RECORD ?? '';
    if (target !== '*' && target !== name) return;
    if (specs[name].undriven) {
      mark('skip', name);
      return;
    }
    writeFileSync(casePath(name), JSON.stringify({name, description: 'd', replay: true, ...specs[name].members, steps: specs[name].steps}, null, 2) + '\\n');
    mark('write', name);
    if (specs[name].startFile) {
      writeFileSync(casePath(specs[name].startFile.name), JSON.stringify({name: specs[name].startFile.name, description: 'd', replay: true, steps: specs[name].startFile.steps}, null, 2) + '\\n');
      mark('write', specs[name].startFile.name);
    }
    if (process.env.PAGE_WIRE_FAIL === name) throw new Error('the page answered an unknown call');
  });
}
`;

function run(args, env = {}) {
  return spawnSync(process.execPath, [SCRIPT, ...args], {encoding: 'utf8', env: {...process.env, ...env}, stdio: 'pipe'});
}

const rowsOf = (report) => readFileSync(report, 'utf8').trim().split('\n').map((line) => line.split('\t'));

test('a batch records each case through the file that writes it, classifies the change against HEAD, and writes the TSV report', () => {
  const same = [step('a', {x: 1}), reply({ok: true})];
  const f = fixture({
    order: {name: 'order', description: 'd', replay: true, steps: [step('a', {x: 1}), reply({ok: true}), step('b', {}), reply({ok: 2})]},
    logged: {name: 'logged', description: 'd', replay: true, steps: [step('a', {x: 1}), reply({ok: true})]},
    split: {name: 'split', description: 'd', replay: true, steps: same},
    other: {name: 'other', description: 'd', replay: true, steps: same},
    failing: {name: 'failing', description: 'd', replay: true, steps: same},
    'start-1': {name: 'start-1', description: 'd', replay: true, steps: same},
  });
  writeFileSync(join(f.tests, 'helpers.test.mjs'), recordingFile({
    order: {steps: [step('b', {}), reply({ok: 2}), step('a', {x: 1}), reply({ok: true})]},
    logged: {steps: [step('a', {x: 1}), reply({ok: true}), step('log', {action: 'clock'}), reply({})]},
    'start-1': {steps: same},
  }));
  writeFileSync(join(f.tests, 'split.test.mjs'), recordingFile({
    split: {steps: same, members: {start: 'start-1'}},
    other: {steps: [step('a', {x: 2}), reply({ok: true})]},
  }));
  writeFileSync(join(f.tests, 'failing.test.mjs'), recordingFile({failing: {steps: [step('a', {x: 9})]}}));
  const report = join(f.root, 'report', 'batch.tsv');
  try {
    const result = run(['--cases', f.cases, '--tests', f.tests, '--report', report, '--jobs', '6'], {PAGE_WIRE_FAIL: 'failing'});
    assert.equal(result.status, 1, result.stderr);
    const rows = rowsOf(report);
    assert.deepEqual(rows[0], ['case', 'file', 'record_exit', 'class', 'note']);
    const byCase = Object.fromEntries(rows.slice(1).map((row) => [row[0], row]));
    // A swap of two calls that are not the flush stream moves a step of the page, so it is not an order change.
    assert.equal(byCase.order[3], 'other');
    assert.match(byCase.order[4], /first moved step 0 \(b\)/);
    assert.equal(byCase.logged[3], 'log-added');
    assert.equal(byCase['start-1'][3], 'unchanged');
    assert.equal(byCase.split[3], 'start-split');
    assert.equal(byCase.other[3], 'other');
    assert.match(byCase.other[4], /first differing step 0/);
    assert.equal(byCase.failing[1], 'failing.test.mjs');
    assert.equal(byCase.failing[2], '1');
    assert.equal(byCase.failing[3], 'record-failed');
    // A failed record run restores the committed case: the file holds the steps of HEAD, not the failed run's.
    assert.deepEqual(JSON.parse(readFileSync(join(f.cases, 'failing.json'), 'utf8')).steps, same);
    assert.equal(byCase.order[2], '0');
    assert.equal(byCase.order[1], 'helpers.test.mjs');
    // Every case of the folder is listed, none is dropped.
    assert.equal(rows.length - 1, 6);
  } finally {
    rmSync(f.root, {recursive: true, force: true});
  }
});

test('a case that no test file writes is reported as not recorded, and the batch exits non-zero', () => {
  const f = fixture({lonely: {name: 'lonely', description: 'd', replay: true, steps: []}});
  writeFileSync(join(f.tests, 'none.test.mjs'), "import test from 'node:test';\ntest('opens nothing', () => {});\n");
  const report = join(f.root, 'batch.tsv');
  try {
    const result = run(['--cases', f.cases, '--tests', f.tests, '--report', report]);
    assert.equal(result.status, 1);
    const [, row] = rowsOf(report);
    assert.equal(row[0], 'lonely');
    assert.equal(row[1], '-');
    assert.equal(row[3], 'not recorded');
    assert.match(row[4], /no test file writes the case/);
  } finally {
    rmSync(f.root, {recursive: true, force: true});
  }
});

test('two test files that write the same case make a defect row that names both files, and the case keeps its committed text', () => {
  const shared = [step('a', {x: 1}), reply({ok: true})];
  const f = fixture({shared: {name: 'shared', description: 'd', replay: true, steps: shared}});
  writeFileSync(join(f.tests, 'x.test.mjs'), recordingFile({shared: {steps: [step('a', {x: 2}), reply({ok: true})]}}));
  writeFileSync(join(f.tests, 'y.test.mjs'), recordingFile({shared: {steps: [step('a', {x: 3}), reply({ok: true})]}}));
  const report = join(f.root, 'batch.tsv');
  try {
    const result = run(['--cases', f.cases, '--tests', f.tests, '--report', report]);
    assert.equal(result.status, 1, result.stderr);
    const [, row] = rowsOf(report);
    assert.equal(row[0], 'shared');
    assert.equal(row[3], 'defect');
    assert.match(row[4], /x\.test\.mjs/);
    assert.match(row[4], /y\.test\.mjs/);
    assert.deepEqual(JSON.parse(readFileSync(join(f.cases, 'shared.json'), 'utf8')).steps, shared);
  } finally {
    rmSync(f.root, {recursive: true, force: true});
  }
});

test('a test file that fails restores every case it opened, including the cases it wrote before it failed', () => {
  const same = [step('a', {x: 1}), reply({ok: true})];
  const f = fixture({
    first: {name: 'first', description: 'd', replay: true, steps: same},
    bad: {name: 'bad', description: 'd', replay: true, steps: same},
  });
  writeFileSync(join(f.tests, 'pair.test.mjs'), recordingFile({
    first: {steps: [step('a', {x: 2}), reply({ok: true})]},
    bad: {steps: [step('a', {x: 3}), reply({ok: true})]},
  }));
  const report = join(f.root, 'batch.tsv');
  try {
    const result = run(['--cases', f.cases, '--tests', f.tests, '--report', report], {PAGE_WIRE_FAIL: 'bad'});
    assert.equal(result.status, 1);
    const byCase = Object.fromEntries(rowsOf(report).slice(1).map((row) => [row[0], row]));
    assert.equal(byCase.first[3], 'record-failed');
    assert.equal(byCase.bad[3], 'record-failed');
    assert.equal(byCase.bad[1], 'pair.test.mjs');
    assert.deepEqual(JSON.parse(readFileSync(join(f.cases, 'first.json'), 'utf8')).steps, same);
    assert.deepEqual(JSON.parse(readFileSync(join(f.cases, 'bad.json'), 'utf8')).steps, same);
  } finally {
    rmSync(f.root, {recursive: true, force: true});
  }
});

test('a start case that a recording creates is reported as new-start-case, and the case that names it is split', () => {
  const [a, b] = [[step('a', {x: 1}), reply({ok: true})], [step('b', {}), reply({ok: 2})]];
  const f = fixture({withstart: {name: 'withstart', description: 'd', replay: true, steps: [...a, ...b]}});
  writeFileSync(join(f.tests, 'start.test.mjs'), recordingFile({
    'start-9': {steps: a},
    withstart: {steps: [...a, ...b], members: {start: 'start-9'}},
  }));
  const report = join(f.root, 'batch.tsv');
  try {
    const result = run(['--cases', f.cases, '--tests', f.tests, '--report', report]);
    assert.equal(result.status, 0, result.stderr);
    const byCase = Object.fromEntries(rowsOf(report).slice(1).map((row) => [row[0], row]));
    assert.equal(byCase['start-9'][3], 'new-start-case');
    assert.match(byCase['start-9'][4], /written by start\.test\.mjs/);
    assert.equal(byCase.withstart[3], 'start-split');
  } finally {
    rmSync(f.root, {recursive: true, force: true});
  }
});

test('a case with no steps that a test file opens and does not drive is unchanged, and the run succeeds', () => {
  const f = fixture({empty: {name: 'empty', description: 'd', replay: true, steps: []}});
  writeFileSync(join(f.tests, 'quiet.test.mjs'), recordingFile({empty: {steps: [], undriven: true}}));
  const report = join(f.root, 'batch.tsv');
  try {
    const result = run(['--cases', f.cases, '--tests', f.tests, '--report', report]);
    assert.equal(result.status, 0, result.stderr);
    const byCase = Object.fromEntries(rowsOf(report).slice(1).map((row) => [row[0], row]));
    assert.equal(byCase.empty[3], 'unchanged');
    assert.deepEqual(JSON.parse(readFileSync(join(f.cases, 'empty.json'), 'utf8')).steps, []);
  } finally {
    rmSync(f.root, {recursive: true, force: true});
  }
});

test('a case that a test file opens but does not drive is not written, and is reported as not driven', () => {
  const same = [step('a', {x: 1}), reply({ok: true})];
  const f = fixture({
    undriven: {name: 'undriven', description: 'd', replay: true, steps: same},
    driven: {name: 'driven', description: 'd', replay: true, steps: same},
  });
  writeFileSync(join(f.tests, 'mixed.test.mjs'), recordingFile({
    undriven: {steps: [], undriven: true},
    driven: {steps: [step('a', {x: 2}), reply({ok: true})]},
  }));
  const report = join(f.root, 'batch.tsv');
  try {
    const result = run(['--cases', f.cases, '--tests', f.tests, '--report', report]);
    assert.equal(result.status, 1, result.stderr);
    const byCase = Object.fromEntries(rowsOf(report).slice(1).map((row) => [row[0], row]));
    assert.equal(byCase.undriven[3], 'not driven');
    assert.equal(byCase.undriven[1], 'mixed.test.mjs');
    assert.match(byCase.undriven[4], /its wire recorded no call/);
    assert.deepEqual(JSON.parse(readFileSync(join(f.cases, 'undriven.json'), 'utf8')).steps, same);
    assert.equal(byCase.driven[3], 'other');
  } finally {
    rmSync(f.root, {recursive: true, force: true});
  }
});

test('a run list line that names a case outside the cases folder is ignored, and the batch still writes its report', () => {
  const f = fixture({probe: {name: 'probe', description: 'd', replay: true, steps: [step('a', {x: 1}), reply({ok: true})]}});
  writeFileSync(join(f.tests, 'probe.test.mjs'), recordingFile({probe: {steps: [step('a', {x: 2}), reply({ok: true})]}}));
  writeFileSync(join(f.tests, 'elsewhere.test.mjs'), "import {appendFileSync} from 'node:fs';\nimport test from 'node:test';\ntest('opens a case of another folder', () => {\n  if (process.env.PAGE_WIRE_RECORD_LIST) appendFileSync(process.env.PAGE_WIRE_RECORD_LIST, 'open /nonexistent-folder/keep.json\\n');\n});\n");
  const report = join(f.root, 'batch.tsv');
  try {
    const result = run(['--cases', f.cases, '--tests', f.tests, '--report', report]);
    assert.equal(result.status, 0, result.stderr);
    const rows = rowsOf(report);
    assert.equal(rows.length, 2, 'one header and one row for the one case of the folder');
    assert.equal(rows[1][0], 'probe');
    assert.equal(rows[1][3], 'other');
  } finally {
    rmSync(f.root, {recursive: true, force: true});
  }
});

test('a batch whose run list cannot be read returns every case to its text, and still writes its report', () => {
  const same = [step('a', {x: 1}), reply({ok: true})];
  const f = fixture({
    kept: {name: 'kept', description: 'd', replay: true, steps: same},
    other: {name: 'other', description: 'd', replay: true, steps: same},
  });
  writeFileSync(join(f.tests, 'broken.test.mjs'), "import {appendFileSync, writeFileSync} from 'node:fs';\nimport {fileURLToPath} from 'node:url';\nimport test from 'node:test';\ntest('writes a case, then a list line of an unknown form', () => {\n  const list = process.env.PAGE_WIRE_RECORD_LIST;\n  const path = fileURLToPath(new URL('../cases/kept.json', import.meta.url));\n  appendFileSync(list, 'open ' + path + '\\n');\n  writeFileSync(path, JSON.stringify({name: 'kept', description: 'd', replay: true, steps: []}) + '\\n');\n  appendFileSync(list, 'bogus line\\n');\n});\n");
  const report = join(f.root, 'batch.tsv');
  try {
    const result = run(['--cases', f.cases, '--tests', f.tests, '--report', report]);
    assert.equal(result.status, 1, result.stderr);
    assert.deepEqual(JSON.parse(readFileSync(join(f.cases, 'kept.json'), 'utf8')).steps, same, 'the case the run wrote is returned to its text');
    assert.deepEqual(JSON.parse(readFileSync(join(f.cases, 'other.json'), 'utf8')).steps, same);
    const rows = rowsOf(report);
    assert.equal(rows[1][3], 'record-failed');
    assert.match(rows[1][4], /unknown form/);
  } finally {
    rmSync(f.root, {recursive: true, force: true});
  }
});

test('a start case that a failed file wrote is removed when no case that is kept names it', () => {
  const same = [step('a', {x: 1}), reply({ok: true})];
  const f = fixture({dup: {name: 'dup', description: 'd', replay: true, steps: same}});
  const startOf = (letter) => ({name: `start-${letter.repeat(8)}`, steps: [step('s', {letter})]});
  writeFileSync(join(f.tests, 'first.test.mjs'), recordingFile({dup: {steps: [step('a', {x: 2}), reply({ok: true})], members: {start: 'start-aaaaaaaa'}, startFile: startOf('a')}}));
  writeFileSync(join(f.tests, 'second.test.mjs'), recordingFile({dup: {steps: [step('a', {x: 3}), reply({ok: true})], members: {start: 'start-bbbbbbbb'}, startFile: startOf('b')}}));
  const report = join(f.root, 'batch.tsv');
  try {
    const result = run(['--cases', f.cases, '--tests', f.tests, '--report', report]);
    assert.equal(result.status, 1, result.stderr);
    assert.equal(rowsOf(report).slice(1).find((row) => row[0] === 'dup')[3], 'defect');
    assert.equal(existsSync(join(f.cases, 'start-aaaaaaaa.json')), false, 'the start case of the first file is removed');
    assert.equal(existsSync(join(f.cases, 'start-bbbbbbbb.json')), false, 'the start case of the second file is removed');
    assert.deepEqual(JSON.parse(readFileSync(join(f.cases, 'dup.json'), 'utf8')).steps, same);
  } finally {
    rmSync(f.root, {recursive: true, force: true});
  }
});

test('a start case that a kept case names is kept', () => {
  const f = fixture({kept: {name: 'kept', description: 'd', replay: true, steps: [step('a', {x: 1}), reply({ok: true})]}});
  writeFileSync(join(f.tests, 'kept.test.mjs'), recordingFile({kept: {steps: [step('a', {x: 1}), reply({ok: true})], members: {start: 'start-cccccccc'}, startFile: {name: 'start-cccccccc', steps: [step('s', {})]}}}));
  const report = join(f.root, 'batch.tsv');
  try {
    const result = run(['--cases', f.cases, '--tests', f.tests, '--report', report]);
    assert.equal(result.status, 0, result.stderr);
    assert.equal(existsSync(join(f.cases, 'start-cccccccc.json')), true);
  } finally {
    rmSync(f.root, {recursive: true, force: true});
  }
});

test('a run whose list cannot be read removes the start case that it wrote', () => {
  const f = fixture({probe: {name: 'probe', description: 'd', replay: true, steps: []}});
  writeFileSync(join(f.tests, 'broken.test.mjs'), "import {appendFileSync, writeFileSync} from 'node:fs';\nimport {fileURLToPath} from 'node:url';\nimport test from 'node:test';\ntest('writes a start case, then a list line of an unknown form', () => {\n  writeFileSync(fileURLToPath(new URL('../cases/start-dddddddd.json', import.meta.url)), JSON.stringify({name: 'start-dddddddd', description: 'd', replay: true, steps: []}) + '\\n');\n  appendFileSync(process.env.PAGE_WIRE_RECORD_LIST, 'bogus line\\n');\n});\n");
  const report = join(f.root, 'batch.tsv');
  try {
    const result = run(['--cases', f.cases, '--tests', f.tests, '--report', report]);
    assert.equal(result.status, 1, result.stderr);
    assert.equal(existsSync(join(f.cases, 'start-dddddddd.json')), false);
  } finally {
    rmSync(f.root, {recursive: true, force: true});
  }
});

test('a batch that stops after its runs removes the files it created and writes its report with the error', () => {
  const same = [step('a', {x: 1}), reply({ok: true})];
  const f = fixture({kept: {name: 'kept', description: 'd', replay: true, steps: same}});
  writeFileSync(join(f.tests, 'maker.test.mjs'), "import {writeFileSync} from 'node:fs';\nimport {fileURLToPath} from 'node:url';\nimport test from 'node:test';\ntest('creates a case file that is not JSON', () => {\n  writeFileSync(fileURLToPath(new URL('../cases/made.json', import.meta.url)), '{ not json');\n});\n");
  const report = join(f.root, 'batch.tsv');
  try {
    const result = run(['--cases', f.cases, '--tests', f.tests, '--report', report]);
    assert.equal(result.status, 1, result.stderr);
    assert.equal(existsSync(join(f.cases, 'made.json')), false, 'the file the batch created is removed');
    assert.deepEqual(JSON.parse(readFileSync(join(f.cases, 'kept.json'), 'utf8')).steps, same);
    const rows = rowsOf(report);
    assert.equal(rows.length, 2);
    assert.equal(rows[1][3], 'error');
    assert.match(rows[1][4], /the batch stopped/);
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

// The steps of the classification rules: a, b and c are calls of the page, log and clock are the flush stream of the host.
const a = [step('a', {x: 1}), reply({ok: true})];
const b = [step('b', {}), reply({ok: 2})];
const c = [step('c', {}), reply({})];
const log = [step('log', {action: 'clock'}), reply({})];
const clock = [step('clock', {}), reply({})];
const kase = (steps, members = {}) => ({name: 'k', description: 'd', replay: true, ...members, steps});

test('a start split whose own steps equal the committed steps after the start is start-split', () => {
  assert.equal(classify(kase([...a, ...b]), kase([...a, ...b], {start: 's'}), a).class, 'start-split');
});

test('a start split whose own steps add a log call is start-split+log-added', () => {
  assert.equal(classify(kase([...a, ...b]), kase([...a, ...b, ...log], {start: 's'}), a).class, 'start-split+log-added');
});

test('a start split whose own steps differ is start-split+other with the first differing step', () => {
  const result = classify(kase([...a, ...b]), kase([...a, ...c], {start: 's'}), a);
  assert.equal(result.class, 'start-split+other');
  // The note names the first differing step of the own steps, which start after the start steps.
  assert.match(result.note, /its own steps: first differing step 0/);
});

test('a start split whose leading steps differ from the start case is other', () => {
  const result = classify(kase([...a, ...b]), kase([...c, ...b], {start: 's'}), a);
  assert.equal(result.class, 'other');
  assert.match(result.note, /start case s/);
});

test('a start split whose start case is missing is other', () => {
  const result = classify(kase([...a, ...b]), kase([...a, ...b], {start: 's'}), null);
  assert.equal(result.class, 'other');
  assert.match(result.note, /start case s is missing/);
});

test('swapping two calls that are not the flush stream is other, with the first moved step', () => {
  const result = classify(kase([...a, ...b]), kase([...b, ...a]));
  assert.equal(result.class, 'other');
  assert.match(result.note, /first moved step 0 \(b\)/);
});

test('moving a flush call among other calls is order', () => {
  assert.equal(classify(kase([...a, ...log, ...b]), kase([...a, ...b, ...log])).class, 'order');
});

test('reordering the flush stream itself is order', () => {
  assert.equal(classify(kase([...log, ...clock, ...a]), kase([...clock, ...log, ...a])).class, 'order');
});

test('an added log call is log-added', () => {
  assert.equal(classify(kase([...a]), kase([...a, ...log])).class, 'log-added');
});

test('classify-only reports the working tree against HEAD and records nothing', () => {
  const f = fixture({
    order: {name: 'order', description: 'd', replay: true, steps: [...a, ...b]},
    same: {name: 'same', description: 'd', replay: true, steps: [...a]},
  });
  writeFileSync(join(f.cases, 'order.json'), `${JSON.stringify({name: 'order', description: 'd', replay: true, steps: [...b, ...a]}, null, 2)}\n`);
  const before = readFileSync(join(f.cases, 'order.json'), 'utf8');
  const report = join(f.root, 'classify.tsv');
  try {
    const result = run(['--classify-only', '--cases', f.cases, '--report', report]);
    assert.equal(result.status, 0, result.stderr);
    const rows = rowsOf(report);
    const byCase = Object.fromEntries(rows.slice(1).map((row) => [row[0], row]));
    assert.equal(byCase.order[3], 'other');
    assert.match(byCase.order[4], /first moved step 0 \(b\)/);
    assert.equal(byCase.same[3], 'unchanged');
    assert.equal(byCase.same[2], '-');
    // The working tree is read, not written, and no record run writes a log folder.
    assert.equal(readFileSync(join(f.cases, 'order.json'), 'utf8'), before);
    assert.equal(existsSync(`${report}.logs`), false);
  } finally {
    rmSync(f.root, {recursive: true, force: true});
  }
});

test('classify-only names a start case that HEAD does not hold by the case that names it', () => {
  const f = fixture({withstart: {name: 'withstart', description: 'd', replay: true, steps: [...a, ...b]}});
  writeFileSync(join(f.cases, 'withstart.json'), `${JSON.stringify({name: 'withstart', description: 'd', replay: true, start: 'start-2', steps: [...a, ...b]}, null, 2)}\n`);
  writeFileSync(join(f.cases, 'start-2.json'), `${JSON.stringify({name: 'start-2', description: 'd', replay: true, steps: a}, null, 2)}\n`);
  const report = join(f.root, 'classify.tsv');
  try {
    const result = run(['--classify-only', '--cases', f.cases, '--report', report]);
    assert.equal(result.status, 0, result.stderr);
    const byCase = Object.fromEntries(rowsOf(report).slice(1).map((row) => [row[0], row]));
    assert.equal(byCase.withstart[3], 'start-split');
    assert.equal(byCase['start-2'][3], 'new-start-case');
    assert.match(byCase['start-2'][4], /named by withstart/);
  } finally {
    rmSync(f.root, {recursive: true, force: true});
  }
});

test('classify-only reads a committed case larger than the default output buffer whole', () => {
  // A case of 1.5 MB, as tab-session-large-region of the case folder: git show of it exceeds the default buffer of 1 MB.
  const big = [step('a', {text: 'x'.repeat(1500 * 1024)}), reply({ok: true})];
  const f = fixture({big: {name: 'big', description: 'd', replay: true, steps: big}});
  const report = join(f.root, 'classify.tsv');
  try {
    const result = run(['--classify-only', '--cases', f.cases, '--report', report]);
    assert.equal(result.status, 0, result.stderr);
    const [, row] = rowsOf(report);
    assert.equal(row[0], 'big');
    assert.equal(row[3], 'unchanged');
  } finally {
    rmSync(f.root, {recursive: true, force: true});
  }
});
