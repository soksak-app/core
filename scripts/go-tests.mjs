// Runs the tests of the Go packages of a pattern one at a time, each as a process of its own with its own limit, through the test
// runner (docs/operations/examples.md#test-parity). Each package with test files is compiled once with `go test -c`; each test runs
// as the test binary with `-test.run ^<name>$` and `-test.timeout` of its limit in the package folder, as go test runs it, so
// `t.Deadline` reports the limit. A test that does not end panics at its limit with the stacks of its goroutines and is reported
// with its name and elapsed time, and the next test still runs. A package of the pattern with no test files does
// not decide the run; the run fails when no package has test files or no test matches. After the tests of a run without --test
// passed, the check of each package runs once as a step of its own (runGoPackageChecks of test-discovery.mjs); a run of chosen tests
// shows only what they show, so it writes that the checks did not run. The build reads the environment of the
// caller (MACOSX_DEPLOYMENT_TARGET, CGO_CFLAGS), and a build whose link reports an object newer than the link fails the run
// (macos-minimum.mjs).
// Usage: node scripts/go-tests.mjs --package <pattern> [--tags <tags>] [--test <regexp>] [--count <n>] [--timeout <seconds>]
//   [--ldflags <flags>] [--cgo-ldflags <flags>] [--native-packages <declaration.json>]
import { execFileSync } from 'node:child_process';
import { mkdirSync, rmSync } from 'node:fs';
import { loadavg } from 'node:os';
import { join, resolve } from 'node:path';
import { parseArgs } from 'node:util';
import { fileURLToPath } from 'node:url';
import { runBuild } from './macos-minimum.mjs';
import { runTests } from './test-runner.mjs';
import { GO_TEST_RECORDS, goPackageCheck, runGoPackageChecks } from './test-discovery.mjs';
import { temporaryFolder } from './temporary-folder.mjs';
import { readNativePackages, resolveGoNativeInputs } from './go-repeat-inputs.mjs';
import { isProgram } from "./program.mjs";

/** The limit of one test when `--timeout` is not given. */
export const TEST_TIMEOUT_MS = 120_000;

/** The names of the tests in the output of `<binary> -test.list`; benchmarks and examples are not tests. */
export function testNames(listing) {
  return listing.split('\n').filter((line) => /^Test[A-Za-z0-9_]*$/.test(line));
}

/** Whether the verbose output of the test binary reports the test as passed. */
export function passedTest(output, name) {
  return output.split('\n').some((line) => line.startsWith(`--- PASS: ${name} `));
}

/**
 * Runs `go test` of the packages of `pattern` `count` times (`{pattern, tags?, test?, count, timeoutMs, cwd?, write}`), each run as one
 * process of the test runner, so the process gets the home folder of the runner and the check of its leftovers. Each run passes
 * `-timeout` of the limit to go test; the runner's limit of the process is the limit with a margin of 30 seconds. Resolves with the exit
 * status: 0 when every run passed.
 */
export async function runGoPackageRuns({ pattern, tags = '', test, count, timeoutMs, cwd = process.cwd(), write, writeError = write }) {
  const tagArgs = tags ? ['-tags', tags] : [];
  const testArgs = test === undefined ? [] : ['-run', test];
  // The native artifacts that the test executables load are resolved from the same import graph as runGoTests does, so the environment
  // of each go test names them (SOKSAK_NATIVE_TEST_LIBRARY among them) as the test binary of the package needs.
  const { env } = resolveGoNativeInputs({ patterns: [pattern], tags, cwd });
  let failed = 0;
  for (let run = 1; run <= count; run += 1) {
    const name = `${pattern} run ${run}`;
    const command = ['go', 'test', '-count=1', '-timeout', `${timeoutMs / 1000}s`, ...tagArgs, ...testArgs, pattern];
    const { results } = await runTests({ tests: [{ name, command: command[0], args: command.slice(1), cwd, env, timeoutMs: timeoutMs + 30_000 }], concurrency: 1, write });
    const result = results.get(name);
    if (result.status === 'pass') {
      write(`PASS run ${run} of ${count}`);
    } else {
      write(result.output);
      write(`FAIL run ${run} of ${count}`);
      failed += 1;
    }
  }
  if (failed > 0) {
    // The summary of a failed target is an error, so it goes to the standard error, which make shows after the run lines.
    writeError(`FAIL: repeat-go-package: ${failed} of ${count} runs failed; load ${loadavg().map((value) => value.toFixed(2)).join(' ')}`);
    return 1;
  }
  write(`${pattern}: ${count} of ${count} runs pass`);
  return 0;
}

function go(args, options = {}) {
  return execFileSync('go', args, { encoding: 'utf8', stdio: ['ignore', 'pipe', 'inherit'], ...options });
}

/**
 * Runs the tests of the packages of `pattern` `count` times (`{pattern, tags?, test?, count, timeoutMs, ldflags?, write}`), each test
 * as the test binary of its package with `-test.run ^<name>$`. Resolves with the exit status: 0 when every test of every run passed
 * and ran.
 */
export async function runGoTests({ pattern, tags = '', test, count, timeoutMs, ldflags = '', cgoLdflags = '', cwd = process.cwd(), env = process.env, native, write }) {
  const inputs = resolveGoNativeInputs({ patterns: [pattern], tags, cwd, env, native });
  const selectedEnv = inputs.env;
  const linkerFlags = [ldflags, ...(inputs.cgoEnabled ? [cgoLdflags] : [])].filter(Boolean).join(' ');
  const tagArgs = tags ? ['-tags', tags] : [];
  const packages = go(['list', ...tagArgs, '-f', '{{.ImportPath}}\t{{.Dir}}\t{{len .TestGoFiles}}\t{{len .XTestGoFiles}}', pattern], { cwd, env: selectedEnv })
    .trim().split('\n').map((line) => {
      const [importPath, dir, sources, external] = line.split('\t');
      return { importPath, dir, files: Number(sources) + Number(external) };
    });
  const testable = packages.filter((item) => item.files > 0);
  if (testable.length === 0) throw new Error(`${pattern} has no test files built with tags '${tags}'`);
  const run = temporaryFolder('soksak-go-tests-');
  const folder = run.path;
  try {
    const listed = [];
    const checks = [];
    for (const [index, item] of testable.entries()) {
      const binary = join(folder, `test-${index}.binary`);
      await runBuild('go', ['test', '-c', '-o', binary, ...tagArgs, ...(linkerFlags ? ['-ldflags', linkerFlags] : []), item.importPath], { cwd, env: selectedEnv });
      const names = testNames(execFileSync(binary, ['-test.list', '.*'], { cwd: item.dir, env: selectedEnv, encoding: 'utf8', stdio: ['ignore', 'pipe', 'inherit'] }));
      const records = join(folder, `test-${index}.records`);
      for (const name of test === undefined ? names : names.filter((candidate) => new RegExp(test).test(candidate))) {
        listed.push({ importPath: item.importPath, name, binary, cwd: item.dir, records });
      }
      checks.push({ importPath: item.importPath, records,
        item: goPackageCheck({ name: `check ${item.importPath}`, binary, dir: item.dir, env: selectedEnv, records, timeoutMs }) });
    }
    if (listed.length === 0) throw new Error(test === undefined ? `${pattern} has no tests` : `${pattern} has no test matching ${test}`);
    // A name that two packages hold is shown with its package, so each test has a name of its own in the runner.
    const occurrences = new Map();
    for (const item of listed) occurrences.set(item.name, (occurrences.get(item.name) ?? 0) + 1);
    const tests = listed.map((item) => ({
      name: occurrences.get(item.name) > 1 ? `${item.importPath} ${item.name}` : item.name,
      command: item.binary, args: ['-test.run', `^${item.name}$`, '-test.v', '-test.count=1', `-test.timeout=${timeoutMs}ms`], cwd: item.cwd,
      passedAs: item.name, timeoutMs, stacksAtLimit: true, env: { ...selectedEnv, [GO_TEST_RECORDS]: item.records },
    }));
    for (let run = 1; run <= count; run += 1) {
      write(`START ${pattern}: run ${run} of ${count}, ${tests.length} tests, each limited to ${timeoutMs / 1000}s`);
      // Each run starts with empty records, so the check of a run judges the tests of that run.
      for (const check of checks) {
        rmSync(check.records, { recursive: true, force: true });
        mkdirSync(check.records);
      }
      const { results } = await runTests({ tests, concurrency: 1, write });
      const failed = tests.filter((item) => {
        const result = results.get(item.name);
        return result.status !== 'pass' || !passedTest(result.output, item.passedAs);
      });
      for (const item of failed) {
        if (results.get(item.name).status === 'pass') write(`FAIL ${item.name} reports no passed test`);
      }
      if (failed.length > 0) {
        write(`FAIL: ${pattern} run ${run} of ${count}; load ${loadavg().map((value) => value.toFixed(2)).join(' ')}`);
        return 1;
      }
      if (test !== undefined) {
        write(`SKIP the checks of the packages after their tests: a run of the tests matching ${test} does not run every test`);
        continue;
      }
      const owned = checks.map((check) => ({ item: check.item, tests: tests.filter((entry) => entry.command === check.item.command).map((entry) => entry.name) }));
      const refused = await runGoPackageChecks({ checks: owned, results, concurrency: 1, write });
      for (const text of refused) write(`FAIL ${text}`);
      if (refused.length > 0) {
        write(`FAIL: ${pattern} run ${run} of ${count}: ${refused.length} package checks failed`);
        return 1;
      }
    }
    write(`${pattern}${test === undefined ? '' : ` ${test}`}: ${count} of ${count} runs pass`);
    return 0;
  } finally {
    run.remove();
  }
}

if (isProgram(import.meta.url)) {
  const { values } = parseArgs({
    args: process.argv.slice(2), strict: true,
    options: {
      package: { type: 'string' },
      tags: { type: 'string' },
      test: { type: 'string' },
      count: { type: 'string', default: '1' },
      timeout: { type: 'string' },
      ldflags: { type: 'string' },
      'cgo-ldflags': { type: 'string' },
      'native-packages': { type: 'string' },
      'package-run': { type: 'boolean', default: false },
    },
  });
  if (values.package === undefined) throw new Error('--package is required');
  const count = Number(values.count);
  if (!Number.isInteger(count) || count < 1) throw new Error(`--count must be a positive integer, found ${JSON.stringify(values.count)}`);
  const timeoutMs = values.timeout === undefined ? TEST_TIMEOUT_MS : Number(values.timeout) * 1000;
  if (!Number.isFinite(timeoutMs) || timeoutMs <= 0 || timeoutMs > 600_000) {
    throw new Error(`--timeout must be seconds from 0 up to 600, found ${JSON.stringify(values.timeout)}`);
  }
  if (values['package-run']) {
    runGoPackageRuns({ pattern: values.package, tags: values.tags, test: values.test, count, timeoutMs, write: (line) => process.stdout.write(`${line}\n`), writeError: (line) => process.stderr.write(`${line}\n`) }).then((code) => { process.exitCode = code; }, (error) => {
      process.stderr.write(`${error.message}\n`);
      process.exitCode = 1;
    });
  } else runGoTests({
    pattern: values.package, tags: values.tags, test: values.test, count, timeoutMs, ldflags: values.ldflags, cgoLdflags: values['cgo-ldflags'],
    native: values['native-packages'] === undefined ? undefined : readNativePackages(resolve(values['native-packages'])),
    write: (line) => process.stdout.write(`${line}\n`),
  }).then((code) => { process.exitCode = code; }, (error) => {
    process.stderr.write(`${error.message}\n`);
    process.exitCode = 1;
  });
}
