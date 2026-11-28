// Records again every page-wire case of a folder: each case runs the test file that opens it, with PAGE_WIRE_RECORD set to the
// case name, so that the test writes the recorded steps into the case file (packages/workbench/test/runtime/page-wire.js).
//
//   node scripts/record-page-wire-cases.mjs --report FILE [--cases DIR] [--tests DIR] [--jobs N]
//   node scripts/record-page-wire-cases.mjs --classify-only --report FILE [--cases DIR]
//
// The report is a TSV file with the columns case, file, record_exit, class and note, and one row for every case of the folder.
// The report and its logs are written outside the repository. A case whose record run fails keeps its committed file: the
// script restores the content that the case had before the run. A changed case is classified against its committed version
// (git show HEAD of the case folder). --classify-only classifies the working tree against HEAD and runs no record. The script
// exits with 1 when a record run fails or a case has an error, and with 2 when the arguments are refused.
import {execFileSync, spawn} from 'node:child_process';
import {existsSync, mkdirSync, readFileSync, readdirSync, statSync, writeFileSync} from 'node:fs';
import {basename, dirname, join, relative, resolve, isAbsolute} from 'node:path';
import {fileURLToPath} from 'node:url';

const ROOT = fileURLToPath(new URL('../', import.meta.url));
const DEFAULT_CASES = join(ROOT, 'docs/spec/cases/page-wire');
const DEFAULT_TESTS = join(ROOT, 'packages');
const TEST_TIMEOUT_MS = 60000;
// A record run that does not end by this time is stopped with SIGKILL and counts as failed.
const RUN_KILL_MS = 600000;
const COLUMNS = ['case', 'file', 'record_exit', 'class', 'note'];

function parseArguments(argv) {
  const options = {cases: DEFAULT_CASES, tests: DEFAULT_TESTS, report: '', jobs: 6, classifyOnly: false};
  for (let i = 0; i < argv.length; i += 1) {
    const flag = argv[i];
    if (flag === '--classify-only') {
      options.classifyOnly = true;
      continue;
    }
    const value = argv[i + 1];
    if (!['--cases', '--tests', '--report', '--jobs'].includes(flag)) throw new Error(`unknown argument ${flag}`);
    if (value === undefined || value.startsWith('--')) throw new Error(`${flag} takes a value`);
    i += 1;
    if (flag === '--cases') options.cases = resolve(value);
    else if (flag === '--tests') options.tests = resolve(value);
    else if (flag === '--report') options.report = resolve(value);
    else options.jobs = Number(value);
  }
  if (!options.report) throw new Error('--report FILE is required');
  if (!Number.isInteger(options.jobs) || options.jobs < 1) throw new Error(`--jobs takes a positive integer, not ${options.jobs}`);
  return options;
}

// The path is inside the repository when its relative path from the root does not climb out of it.
function insideRepository(path) {
  const rel = relative(ROOT, path);
  return rel === '' || (!rel.startsWith('..') && !isAbsolute(rel));
}

function walk(dir, found = []) {
  for (const entry of readdirSync(dir)) {
    if (entry === 'node_modules' || entry === '.git') continue;
    const path = join(dir, entry);
    if (statSync(path).isDirectory()) walk(path, found);
    else if (/\.(m?js|cjs)$/.test(entry)) found.push(path);
  }
  return found;
}

const escapeRegExp = (text) => text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');

// The test files that open a case: a call of selectPageWire or openPageWire with the name of the case as its literal argument.
function opening(testFiles, name) {
  const pattern = new RegExp(`(?:selectPageWire|openPageWire)\\(\\s*["'\`]${escapeRegExp(name)}["'\`]`);
  return testFiles.filter((file) => pattern.test(readFileSync(file, 'utf8')));
}

function canonical(value) {
  if (Array.isArray(value)) return `[${value.map(canonical).join(',')}]`;
  if (value && typeof value === 'object') return `{${Object.keys(value).sort().map((key) => `${JSON.stringify(key)}:${canonical(value[key])}`).join(',')}}`;
  return JSON.stringify(value);
}

// A log call and its reply are the log steps of the wire: the page writes them to the log and they do not change the calls of a case.
function withoutLogSteps(steps) {
  const kept = [];
  for (let i = 0; i < steps.length; i += 1) {
    if (steps[i].call?.name === 'log') {
      if (steps[i + 1]?.reply !== undefined) i += 1;
      continue;
    }
    kept.push(steps[i]);
  }
  return kept;
}

// The calls of the flush stream: the host matches each of them in its own order, and its place among the other calls is not fixed
// (docs/spec/cases/page-wire/README.md, Reader semantics).
const FLUSH_CALLS = ['log', 'clock', 'batch'];

// The steps of the page without the flush stream: a flush call and its reply are one step of that stream.
function pageSteps(steps) {
  const kept = [];
  for (let i = 0; i < steps.length; i += 1) {
    if (FLUSH_CALLS.includes(steps[i].call?.name)) {
      if (steps[i + 1]?.reply !== undefined) i += 1;
      continue;
    }
    kept.push(steps[i]);
  }
  return kept;
}

// The index of the first step at which two step lists differ, or the length of the shorter list when one is a prefix of the other.
function firstDifference(left, right) {
  const length = Math.min(left.length, right.length);
  for (let i = 0; i < length; i += 1) {
    if (canonical(left[i]) !== canonical(right[i])) return i;
  }
  return length;
}

const describeStep = (step) => step.call?.name ?? (step.reply !== undefined ? 'reply' : Object.keys(step)[0]);

// Classifies the steps of a case: unchanged, log-added, order (only flush calls changed their place), or other.
function classifySteps(committedSteps, recordedSteps) {
  if (canonical(committedSteps) === canonical(recordedSteps)) return {class: 'unchanged', note: ''};
  const logless = withoutLogSteps(recordedSteps);
  if (logless.length < recordedSteps.length && canonical(logless) === canonical(committedSteps)) {
    return {class: 'log-added', note: `${recordedSteps.length - logless.length} steps of log`};
  }
  const sameSteps = canonical([...recordedSteps].map(canonical).sort()) === canonical([...committedSteps].map(canonical).sort());
  if (sameSteps) {
    const recordedPage = pageSteps(recordedSteps);
    const committedPage = pageSteps(committedSteps);
    if (canonical(recordedPage) === canonical(committedPage)) return {class: 'order', note: 'only flush calls changed their place'};
    // The same steps with a page step at another place: the first step that stands at another index is the moved one.
    const index = firstDifference(recordedPage, committedPage);
    return {class: 'other', note: `first moved step ${index} (${describeStep(recordedPage[index])})`};
  }
  const first = firstDifference(recordedSteps, committedSteps);
  return {class: 'other', note: `first differing step ${first} (${recordedSteps.length} recorded, ${committedSteps.length} committed)`};
}

// A case that gains a start member has the steps of its start case before the mark. The steps after the mark are the own steps,
// which are classified like the steps of any case; the note of the class names both parts.
function classifyStartSplit(committed, recorded, startSteps) {
  const name = recorded.start;
  if (startSteps === null) return {class: 'other', note: `start case ${name} is missing`};
  const count = startSteps.length;
  const recordedSteps = recorded.steps ?? [];
  const committedSteps = committed.steps ?? [];
  const recordedHead = recordedSteps.slice(0, count);
  if (recordedHead.length < count || canonical(recordedHead) !== canonical(startSteps)) {
    return {class: 'other', note: `the steps before the start mark differ from start case ${name} at step ${firstDifference(recordedHead, startSteps)}`};
  }
  const committedHead = committedSteps.slice(0, count);
  if (committedHead.length < count || canonical(committedHead) !== canonical(startSteps)) {
    return {class: 'other', note: `the committed steps before the start mark differ from start case ${name} at step ${firstDifference(committedHead, startSteps)}`};
  }
  const own = classifySteps(committedSteps.slice(count), recordedSteps.slice(count));
  if (own.class === 'unchanged') return {class: 'start-split', note: `the case names start ${name}`};
  return {class: `start-split+${own.class}`, note: `the case names start ${name}; its own steps: ${own.note}`};
}

// The members of a case other than its steps and its start member, which the page or the recording does not change.
const STEP_MEMBERS = ['steps', 'start'];
function changedMembers(committed, recorded) {
  const keys = new Set([...Object.keys(committed), ...Object.keys(recorded)].filter((key) => !STEP_MEMBERS.includes(key)));
  return [...keys].filter((key) => canonical(committed[key]) !== canonical(recorded[key])).sort();
}

// The start steps of a case that names a start case, read from the working tree; null when the start case is not in the folder.
function startStepsOf(recorded, casesDir) {
  if (recorded.start === undefined) return null;
  const path = join(casesDir, `${recorded.start}.json`);
  if (!existsSync(path)) return null;
  return JSON.parse(readFileSync(path, 'utf8')).steps ?? [];
}

// Classifies the change of a case against its committed version. The steps are classified first; a change of another member is
// reported as other, or appended to the class when the steps changed too. A changed variable is noted without a class of its own.
export function classify(committed, recorded, startSteps = null) {
  if (canonical(committed) === canonical(recorded)) return {class: 'unchanged', note: ''};
  const verdict = recorded.start !== undefined && committed.start === undefined
    ? classifyStartSplit(committed, recorded, startSteps)
    : classifySteps(committed.steps ?? [], recorded.steps ?? []);
  const members = changedMembers(committed, recorded);
  if (verdict.class === 'unchanged') return members.length === 0 ? verdict : {class: 'other', note: `members ${members.join(', ')} differ`};
  const others = members.filter((key) => key !== 'variables');
  const variables = members.includes('variables') ? '; variables differ' : '';
  if (others.length > 0) return {class: `${verdict.class}+other`, note: `${verdict.note}; members ${others.join(', ')} differ${variables}`};
  return {class: verdict.class, note: `${verdict.note}${variables}`};
}

// The text of the case in HEAD, or null when HEAD holds no such file. The output buffer holds a case of any size: a case of 1.5 MB
// exceeds the default buffer of execFileSync, which would otherwise report the case as missing.
function committedText(casesDir, file) {
  const object = `HEAD:./${file}`;
  try {
    execFileSync('git', ['-C', casesDir, 'cat-file', '-e', object], {stdio: ['ignore', 'pipe', 'pipe']});
  } catch {
    return null;
  }
  return execFileSync('git', ['-C', casesDir, 'show', object], {encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'], maxBuffer: 1024 * 1024 * 1024});
}

function recordCase(name, file, casesDir, logsDir) {
  return new Promise((resolvePromise) => {
    const log = join(logsDir, `${name}.log`);
    const chunks = [];
    // A test runner that starts under NODE_TEST_CONTEXT reports a failing file with exit 0, so the variable is removed from the record run.
    const env = {...process.env, PAGE_WIRE_RECORD: name};
    delete env.NODE_TEST_CONTEXT;
    const child = spawn(process.execPath, ['--test', `--test-timeout=${TEST_TIMEOUT_MS}`, file], {
      cwd: ROOT,
      env,
      stdio: ['ignore', 'pipe', 'pipe'],
    });
    child.stdout.on('data', (chunk) => chunks.push(chunk));
    child.stderr.on('data', (chunk) => chunks.push(chunk));
    let timedOut = false;
    const killer = setTimeout(() => {
      timedOut = true;
      child.kill('SIGKILL');
    }, RUN_KILL_MS);
    child.on('close', (code, signal) => {
      clearTimeout(killer);
      writeFileSync(log, Buffer.concat(chunks));
      const exit = timedOut ? 'timeout' : code !== null ? String(code) : `signal ${signal}`;
      resolvePromise({exit, failed: timedOut || code !== 0, log});
    });
  });
}

const clean = (text) => String(text).replace(/[\t\r\n]+/g, ' ');

// Classifies the working tree of the case folder against HEAD and runs no record. A case that HEAD does not hold is a start case
// when a case names it, and an error otherwise.
function classifyWorkingTree(options) {
  const files = readdirSync(options.cases).filter((file) => file.endsWith('.json')).sort();
  const texts = new Map(files.map((file) => [file, readFileSync(join(options.cases, file), 'utf8')]));
  const namedBy = new Map();
  for (const [file, text] of texts) {
    const start = JSON.parse(text).start;
    if (start !== undefined) namedBy.set(`${start}.json`, basename(file, '.json'));
  }
  const rows = files.map((file) => {
    const name = basename(file, '.json');
    const text = texts.get(file);
    const committedRaw = committedText(options.cases, file);
    if (committedRaw === null) {
      if (namedBy.has(file)) return {row: [name, '-', '-', 'new-start-case', clean(`named by ${namedBy.get(file)}`)], failed: false};
      return {row: [name, '-', '-', 'error', 'no committed version to compare'], failed: true};
    }
    if (committedRaw === text) return {row: [name, '-', '-', 'unchanged', ''], failed: false};
    try {
      const recorded = JSON.parse(text);
      const verdict = classify(JSON.parse(committedRaw), recorded, startStepsOf(recorded, options.cases));
      return {row: [name, '-', '-', verdict.class, clean(verdict.note)], failed: false};
    } catch (error) {
      return {row: [name, '-', '-', 'error', clean(error.message)], failed: true};
    }
  });
  mkdirSync(dirname(options.report), {recursive: true});
  const tsv = [COLUMNS, ...rows.map((result) => result.row)].map((row) => row.join('\t')).join('\n') + '\n';
  writeFileSync(options.report, tsv);
  const failed = rows.filter((result) => result.failed).length;
  console.log(`classified ${rows.length} cases against HEAD: ${failed} with an error; report ${options.report}`);
  if (failed > 0) process.exitCode = 1;
}

async function main() {
  const options = parseArguments(process.argv.slice(2));
  if (insideRepository(options.report) || insideRepository(join(dirname(options.report), `${basename(options.report)}.logs`))) {
    console.error(`the report ${options.report} is inside the repository; write it outside`);
    process.exitCode = 2;
    return;
  }
  if (options.classifyOnly) {
    classifyWorkingTree(options);
    return;
  }
  const logsDir = `${options.report}.logs`;
  mkdirSync(dirname(options.report), {recursive: true});
  mkdirSync(logsDir, {recursive: true});
  const files = readdirSync(options.cases).filter((file) => file.endsWith('.json')).sort();
  const testFiles = walk(options.tests);
  const rows = [];
  const queue = files.map((file) => ({file, name: basename(file, '.json')}));

  async function handle({file, name}) {
    const casePath = join(options.cases, file);
    const openers = opening(testFiles, name);
    if (openers.length === 0) return {row: [name, '-', '-', 'error', 'no test file opens the case'], failed: true};
    if (openers.length > 1) {
      const names = openers.map((path) => relative(ROOT, path)).join(' ');
      return {row: [name, '-', '-', 'error', `${openers.length} test files open the case: ${names}`], failed: true};
    }
    const testFile = openers[0];
    const before = readFileSync(casePath, 'utf8');
    const run = await recordCase(name, testFile, options.cases, logsDir);
    const after = readFileSync(casePath, 'utf8');
    const relFile = relative(ROOT, testFile);
    if (run.failed) {
      let note = `record run exit ${run.exit}; log ${run.log}`;
      if (after !== before) {
        writeFileSync(casePath, before);
        note += '; the case file changed by the failed run is restored from its content before the run';
      }
      return {row: [name, relFile, run.exit, 'record-failed', clean(note)], failed: true};
    }
    if (after === before) return {row: [name, relFile, run.exit, 'unchanged', ''], failed: false};
    const committedRaw = committedText(options.cases, file);
    if (committedRaw === null) return {row: [name, relFile, run.exit, 'error', 'no committed version to compare'], failed: true};
    let committed;
    try {
      committed = JSON.parse(committedRaw);
    } catch (error) {
      return {row: [name, relFile, run.exit, 'error', clean(`no committed version to compare: ${error.message.split('\n')[0]}`)], failed: true};
    }
    const recorded = JSON.parse(after);
    const verdict = classify(committed, recorded, startStepsOf(recorded, options.cases));
    return {row: [name, relFile, run.exit, verdict.class, clean(verdict.note)], failed: false};
  }

  const results = new Array(queue.length);
  let next = 0;
  async function worker() {
    while (next < queue.length) {
      const index = next;
      next += 1;
      try {
        results[index] = await handle(queue[index]);
      } catch (error) {
        results[index] = {row: [queue[index].name, '-', '-', 'error', clean(error.message)], failed: true};
      }
    }
  }
  await Promise.all(Array.from({length: Math.min(options.jobs, queue.length)}, () => worker()));
  for (const result of results) rows.push(result);

  const tsv = [COLUMNS, ...rows.map((result) => result.row)].map((row) => row.join('\t')).join('\n') + '\n';
  writeFileSync(options.report, tsv);
  const failed = rows.filter((result) => result.failed).length;
  console.log(`recorded ${rows.length} cases: ${rows.length - failed} without failure, ${failed} failed; report ${options.report}`);
  if (failed > 0) process.exitCode = 1;
}

if (process.argv[1] && fileURLToPath(import.meta.url) === resolve(process.argv[1])) {
  main().catch((error) => {
    console.error(error.message);
    process.exitCode = 2;
  });
}
