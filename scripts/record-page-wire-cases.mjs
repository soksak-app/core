// Records again every page-wire case of a folder: each case runs the test file that opens it, with PAGE_WIRE_RECORD set to the
// case name, so that the test writes the recorded steps into the case file (packages/workbench/test/runtime/page-wire.js).
//
//   node scripts/record-page-wire-cases.mjs --report FILE [--cases DIR] [--tests DIR] [--jobs N]
//
// The report is a TSV file with the columns case, file, record_exit, class and note, and one row for every case of the folder.
// The report and its logs are written outside the repository. A case whose record run fails keeps its committed file: the
// script restores the content that the case had before the run. A changed case is classified against its committed version
// (git show HEAD of the case folder): start-split, log-added, order, or other with the first differing step. The script exits
// with 1 when a record run fails or a case has an error, and with 2 when the arguments are refused.
import {execFileSync, spawn} from 'node:child_process';
import {mkdirSync, readFileSync, readdirSync, statSync, writeFileSync} from 'node:fs';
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
  const options = {cases: DEFAULT_CASES, tests: DEFAULT_TESTS, report: '', jobs: 6};
  for (let i = 0; i < argv.length; i += 1) {
    const flag = argv[i];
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

// Classifies the change of a case against its committed version. The first matching class wins.
export function classify(committed, recorded) {
  if (canonical(committed) === canonical(recorded)) return {class: 'unchanged', note: ''};
  if (recorded.start !== undefined && committed.start === undefined) return {class: 'start-split', note: `the case names start ${recorded.start}`};
  const recordedSteps = recorded.steps ?? [];
  const committedSteps = committed.steps ?? [];
  const logless = withoutLogSteps(recordedSteps);
  if (logless.length < recordedSteps.length && canonical(logless) === canonical(committedSteps)) {
    return {class: 'log-added', note: `${recordedSteps.length - logless.length} steps of log`};
  }
  if (canonical([...recordedSteps].map(canonical).sort()) === canonical([...committedSteps].map(canonical).sort())) {
    return {class: 'order', note: 'the same steps in another order'};
  }
  const length = Math.min(recordedSteps.length, committedSteps.length);
  let first = length;
  for (let i = 0; i < length; i += 1) {
    if (canonical(recordedSteps[i]) !== canonical(committedSteps[i])) {
      first = i;
      break;
    }
  }
  return {class: 'other', note: `first differing step ${first} (${recordedSteps.length} recorded, ${committedSteps.length} committed)`};
}

function committedText(casesDir, file) {
  return execFileSync('git', ['-C', casesDir, 'show', `HEAD:./${file}`], {encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe']});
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

async function main() {
  const options = parseArguments(process.argv.slice(2));
  if (insideRepository(options.report) || insideRepository(join(dirname(options.report), `${basename(options.report)}.logs`))) {
    console.error(`the report ${options.report} is inside the repository; write it outside`);
    process.exitCode = 2;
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
    let committed;
    try {
      committed = JSON.parse(committedText(options.cases, file));
    } catch (error) {
      return {row: [name, relFile, run.exit, 'error', clean(`no committed version to compare: ${error.message.split('\n')[0]}`)], failed: true};
    }
    const verdict = classify(committed, JSON.parse(after));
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
