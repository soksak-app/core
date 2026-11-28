// Records again every page-wire case of a folder. Each test file of the workbench runs once with PAGE_WIRE_RECORD=* and a run list
// (PAGE_WIRE_RECORD_LIST), so that every case the file opens is recorded and the file lists each case it opens and each case file it
// writes (packages/workbench/test/runtime/page-wire.js). The runner attributes the cases to the files from these lists. A case that a file
// opens and does not drive is listed as skip, and the report names it as not driven.
//
//   node scripts/record-page-wire-cases.mjs --report FILE [--cases DIR] [--tests DIR] [--jobs N]
//   node scripts/record-page-wire-cases.mjs --classify-only --report FILE [--cases DIR]
//
// The report is a TSV file with the columns case, file, record_exit, class and note, and one row for every case of the folder.
// The report and its logs are written outside the repository. A test file that fails restores every case it opened or wrote to its
// text before the run, and a case that two files write is a defect row that restores the case. A changed case is classified against its
// committed version (git show HEAD of the case folder). --classify-only classifies the working tree against HEAD and runs no record.
// The script exits with 1 when a record run fails, a case has an error or is not recorded, and with 2 when the arguments are refused.
import {execFileSync, spawn} from 'node:child_process';
import {existsSync, mkdirSync, readFileSync, readdirSync, realpathSync, rmSync, statSync, writeFileSync} from 'node:fs';
import {basename, dirname, join, relative, resolve, isAbsolute} from 'node:path';
import {fileURLToPath} from 'node:url';

const ROOT = fileURLToPath(new URL('../', import.meta.url));
const DEFAULT_CASES = join(ROOT, 'docs/spec/cases/page-wire');
const DEFAULT_TESTS = join(ROOT, 'packages/workbench/test');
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

// The file as a report names it: relative to the repository when it lies inside it, otherwise relative to the test folder.
const labelOf = (file, testsDir) => (insideRepository(file) ? relative(ROOT, file) : relative(testsDir, file));

function walk(dir, found = []) {
  for (const entry of readdirSync(dir)) {
    if (entry === 'node_modules' || entry === '.git') continue;
    const path = join(dir, entry);
    if (statSync(path).isDirectory()) walk(path, found);
    else if (/\.(m?js|cjs)$/.test(entry)) found.push(path);
  }
  return found;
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

const clean = (text) => String(text).replace(/[\t\r\n]+/g, ' ');

// Runs one test file with every case recorded (PAGE_WIRE_RECORD=*) and its run list. The list is removed before the run, so it holds
// only the cases of this run. The result names the file, the exit, the log and the list.
function recordFile(file, logsDir, index) {
  return new Promise((resolvePromise) => {
    const stem = `${String(index).padStart(4, '0')}-${basename(file, '.mjs')}`;
    const log = join(logsDir, `${stem}.log`);
    const list = join(logsDir, `${stem}.list`);
    rmSync(list, {force: true});
    const chunks = [];
    // A test runner that starts under NODE_TEST_CONTEXT reports a failing file with exit 0, so the variable is removed from the record run.
    const env = {...process.env, PAGE_WIRE_RECORD: '*', PAGE_WIRE_RECORD_LIST: list};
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
      resolvePromise({file, exit, failed: timedOut || code !== 0, log, list, error: null, opened: new Set(), written: new Set(), skipped: new Set()});
    });
  });
}

// The real path of a directory, or null when the directory does not exist.
function realDirectory(dir) {
  try {
    return realpathSync(dir);
  } catch {
    return null;
  }
}

// The cases that a run opened (open <path>), wrote (write <path>) or left unwritten (skip <path>), from its run list. A line names a case
// file by its path. A case file of another folder is a case that a test opened in a folder of its own, so it is not a case of this batch
// and is ignored. A line of another form is an error.
function readRunList(list, casesDir) {
  const opened = new Set();
  const written = new Set();
  const skipped = new Set();
  if (!existsSync(list)) return {opened, written, skipped};
  for (const line of readFileSync(list, 'utf8').split('\n')) {
    if (line === '') continue;
    const space = line.indexOf(' ');
    const kind = space < 0 ? line : line.slice(0, space);
    const path = space < 0 ? '' : line.slice(space + 1);
    if (!['open', 'write', 'skip'].includes(kind) || !path.endsWith('.json')) throw new Error(`the run list holds a line of an unknown form: ${JSON.stringify(line)}`);
    if (realDirectory(dirname(path)) !== casesDir) continue;
    const name = basename(path, '.json');
    if (kind === 'open') opened.add(name);
    else if (kind === 'write') written.add(name);
    else skipped.add(name);
  }
  return {opened, written, skipped};
}

// Runs the work of each item with at most the number of jobs at a time, and resolves with the results in the order of the items.
async function pool(items, jobs, work) {
  const results = new Array(items.length);
  let next = 0;
  async function worker() {
    while (next < items.length) {
      const index = next;
      next += 1;
      results[index] = await work(items[index], index);
    }
  }
  await Promise.all(Array.from({length: Math.min(jobs, items.length)}, () => worker()));
  return results;
}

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

// Removes each start case that the batch created and that no case of the folder names. A recording writes its start case with its case, so
// a case that is returned to its text, or a run that fails, leaves its start case behind unless a case that stays names it.
function removeUnreferencedStarts(casesDir, before) {
  const files = readdirSync(casesDir).filter((file) => file.endsWith('.json'));
  const named = new Set();
  for (const file of files) {
    const start = JSON.parse(readFileSync(join(casesDir, file), 'utf8')).start;
    if (start !== undefined) named.add(`${start}.json`);
  }
  for (const file of files) {
    const name = basename(file, '.json');
    if (before.has(name) || !name.startsWith('start-') || named.has(file)) continue;
    rmSync(join(casesDir, file));
  }
}

// Records every test file of the batch and attributes each case of the folder to the files that open, write or skip it. Returns the rows
// of the report and the number of test files. A failed run returns its cases to their text before the batch.
async function recordAll(options, before, logsDir) {
  const casesDir = realpathSync(options.cases);
  const testFiles = walk(options.tests).filter((file) => file.endsWith('.test.mjs')).sort();
  const runs = await pool(testFiles, options.jobs, (file, index) => recordFile(file, logsDir, index));
  for (const run of runs) {
    try {
      Object.assign(run, readRunList(run.list, casesDir));
    } catch (error) {
      run.failed = true;
      run.error = error.message;
    }
  }
  const label = (file) => labelOf(file, options.tests);

  const restored = new Set();
  const restore = (name) => {
    if (restored.has(name)) return;
    restored.add(name);
    const path = join(options.cases, `${name}.json`);
    if (before.has(name)) writeFileSync(path, before.get(name));
    else if (existsSync(path)) rmSync(path);
  };
  // A run whose list cannot be read may have written any case, so every case of the batch returns to its text before the batch.
  if (runs.some((run) => run.error !== null)) for (const name of before.keys()) restore(name);
  for (const run of runs) {
    if (run.failed) for (const name of [...run.opened, ...run.written]) restore(name);
  }

  const writers = new Map();
  const openers = new Map();
  const skippers = new Map();
  const add = (map, name, run) => {
    if (!map.has(name)) map.set(name, []);
    map.get(name).push(run);
  };
  for (const run of runs) {
    for (const name of run.written) add(writers, name, run);
    for (const name of run.opened) add(openers, name, run);
    for (const name of run.skipped) add(skippers, name, run);
  }
  const result = (cells, failed) => ({row: cells.map(clean), failed});

  // A case that two files write returns to its text before the batch, whichever file wrote it last.
  for (const [name, writing] of writers) if (writing.length > 1) restore(name);
  removeUnreferencedStarts(options.cases, before);

  const rows = [];
  // A run that failed without a case is one row of its own: its file has no case to name.
  for (const run of runs) {
    if (run.failed && run.opened.size === 0 && run.written.size === 0 && run.skipped.size === 0) {
      const note = run.error ?? `record run exit ${run.exit}; log ${run.log}`;
      rows.push(result(['-', label(run.file), run.exit, 'record-failed', note], true));
    }
  }
  const names = [...new Set([...before.keys(), ...writers.keys(), ...openers.keys(), ...skippers.keys()])].sort();
  for (const name of names) {
    // A start case that the cleanup removed is no case of the folder: the run that wrote it has its own row.
    if (!before.has(name) && !existsSync(join(options.cases, `${name}.json`))) continue;
    const writing = writers.get(name) ?? [];
    const opening = openers.get(name) ?? [];
    const skipping = skippers.get(name) ?? [];
    const failing = opening.filter((run) => run.failed);
    if (failing.length > 0) {
      const first = failing[0];
      const files = failing.map((run) => label(run.file)).join(' and ');
      rows.push(result([name, label(first.file), first.exit, 'record-failed', `record run of ${files} failed; log ${first.log}; the case is restored to its text before the run`], true));
    } else if (writing.length > 1) {
      restore(name);
      const files = writing.map((run) => label(run.file)).join(' and ');
      rows.push(result([name, label(writing[0].file), writing[0].exit, 'defect', `written by ${files}; the case is restored to its text before the run`], true));
    } else if (writing.length === 0) {
      if (!before.has(name)) {
        rows.push(result([name, '-', '-', 'error', 'a test file opens the case, but the folder holds no such case'], true));
      } else if (skipping.length > 0 && JSON.parse(before.get(name)).steps.length === 0) {
        // The committed case holds no call, and the test sends none: nothing is lost and the case stays as it is.
        const files = skipping.map((run) => label(run.file)).join(' and ');
        rows.push(result([name, label(skipping[0].file), skipping[0].exit, 'unchanged', `opened by ${files}; its wire recorded no call and the committed case has no steps`], false));
      } else if (skipping.length > 0) {
        const files = skipping.map((run) => label(run.file)).join(' and ');
        rows.push(result([name, label(skipping[0].file), skipping[0].exit, 'not driven', `opened by ${files}; its wire recorded no call, so the case is not written`], true));
      } else {
        const opened = opening.length > 0 ? `; opened by ${opening.map((run) => label(run.file)).join(' and ')}` : '';
        rows.push(result([name, '-', '-', 'not recorded', `no test file writes the case${opened}`], true));
      }
    } else {
      const run = writing[0];
      const text = readFileSync(join(options.cases, `${name}.json`), 'utf8');
      if (!before.has(name)) {
        rows.push(result([name, label(run.file), run.exit, 'new-start-case', `written by ${label(run.file)}`], false));
      } else if (text === before.get(name)) {
        rows.push(result([name, label(run.file), run.exit, 'unchanged', ''], false));
      } else {
        const committedRaw = committedText(options.cases, `${name}.json`);
        if (committedRaw === null) {
          rows.push(result([name, label(run.file), run.exit, 'error', 'no committed version to compare'], true));
        } else {
          try {
            const recorded = JSON.parse(text);
            const verdict = classify(JSON.parse(committedRaw), recorded, startStepsOf(recorded, options.cases));
            rows.push(result([name, label(run.file), run.exit, verdict.class, verdict.note], false));
          } catch (error) {
            rows.push(result([name, label(run.file), run.exit, 'error', error.message], true));
          }
        }
      }
    }
  }
  return {rows, fileCount: testFiles.length};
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
  const caseFiles = readdirSync(options.cases).filter((file) => file.endsWith('.json')).sort();
  // The text of every case before the run: a failed run, or a case that two files write, returns the case to it.
  const before = new Map(caseFiles.map((file) => [basename(file, '.json'), readFileSync(join(options.cases, file), 'utf8')]));
  let rows;
  let fileCount;
  try {
    ({rows, fileCount} = await recordAll(options, before, logsDir));
  } catch (error) {
    // A batch that cannot finish returns every case to its text before the batch, and its report names the error.
    for (const file of caseFiles) {
      const name = basename(file, '.json');
      if (readFileSync(join(options.cases, file), 'utf8') !== before.get(name)) writeFileSync(join(options.cases, file), before.get(name));
    }
    // The cases and the start cases that the batch created are removed: the folder keeps only the cases it held before.
    for (const file of readdirSync(options.cases)) {
      if (file.endsWith('.json') && !before.has(basename(file, '.json'))) rmSync(join(options.cases, file));
    }
    rows = [{row: ['-', '-', '-', 'error', clean(`the batch stopped: ${error.message}`)], failed: true}];
    fileCount = 0;
  }
  const tsv = [COLUMNS, ...rows.map((entry) => entry.row)].map((row) => row.join('\t')).join('\n') + '\n';
  writeFileSync(options.report, tsv);
  const failed = rows.filter((entry) => entry.failed).length;
  console.log(`recorded ${rows.length} rows from ${fileCount} test files: ${rows.length - failed} without failure, ${failed} failed; report ${options.report}`);
  if (failed > 0) process.exitCode = 1;
}

if (process.argv[1] && fileURLToPath(import.meta.url) === resolve(process.argv[1])) {
  main().catch((error) => {
    console.error(error.message);
    process.exitCode = 2;
  });
}
