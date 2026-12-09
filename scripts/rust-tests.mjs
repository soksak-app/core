// Runs the tests of a Rust package one at a time, each as a process of its own with its own limit, through the test runner
// (docs/operations/examples.md#test-parity). Cargo names the test executables (`--message-format=json`), each executable names its
// tests (`--list`), and each test runs as `<executable> --exact <name>` in the package folder, as cargo runs it. The documentation
// tests of the library (`cargo test --doc -- --list`) run the same way, each as `cargo test --doc -- <name>`, because cargo has no
// executable for them. A test that does not end is killed at its limit and reported with its name and elapsed time, and the next
// test still runs.
// Usage: node scripts/rust-tests.mjs --manifest <Cargo.toml> --package <package> [--features <list>] [--test-target lib|test:<name>] [--test <name>]
//   [--profile <Cargo profile>] [--count <n>] [--timeout <seconds>]
import { execFileSync } from 'node:child_process';
import { dirname, resolve } from 'node:path';
import { loadavg } from 'node:os';
import { parseArgs } from 'node:util';
import { fileURLToPath } from 'node:url';
import { cargoCommand } from '@soksak/window-check/cargo.mjs';
import { runBuild } from './macos-minimum.mjs';
import { runTests } from './test-runner.mjs';
import { isProgram } from "./program.mjs";

/** The limit of one test when `--timeout` is not given. */
export const TEST_TIMEOUT_MS = 120_000;

/** The names of the tests in the output of `<executable> --list` or `cargo test --doc -- --list`. */
export function testNames(listing) {
  return listing.split('\n').map((line) => /^(.+): test$/.exec(line)?.[1]).filter((name) => name !== undefined);
}

/**
 * The tests of `<executable> --list` without those of `<executable> --list --ignored`: cargo test runs no test that `#[ignore]` marks,
 * and such a test, run alone with --exact, reports no passed test, because the harness skips it.
 */
export function runnableTestNames(listing, ignoredListing) {
  const ignored = new Set(testNames(ignoredListing));
  return testNames(listing).filter((name) => !ignored.has(name));
}

/** The test executables and their target names in the JSON messages of `cargo test --no-run --message-format=json`. */
export function testExecutables(messages) {
  const found = new Map();
  for (const line of messages.split('\n')) {
    if (!line.startsWith('{')) continue;
    const message = JSON.parse(line);
    if (message.reason === 'compiler-artifact' && message.profile?.test === true && message.executable) {
      found.set(message.executable, message.target.name);
    }
  }
  return [...found].map(([path, target]) => ({ path, target }));
}

async function cargo(args, { cwd } = {}) {
  try {
    return await runBuild(cargoCommand(), args, { cwd });
  } catch (error) {
    if (typeof error.stdout === 'string' && error.stdout.length > 0) {
      process.stderr.write(error.stdout);
      if (!error.stdout.endsWith('\n')) process.stderr.write('\n');
    }
    throw error;
  }
}

/** The Cargo selector for an explicitly requested test target. */
export function cargoTargetArgs(target) {
  if (target === undefined) return [];
  if (typeof target !== 'string') {
    throw new Error(`--test-target must be a string, found ${JSON.stringify(target)}`);
  }
  if (target === 'lib') return ['--lib'];
  const integration = /^test:([A-Za-z0-9_-]+)$/.exec(target);
  if (integration) return ['--test', integration[1]];
  throw new Error(`--test-target must be lib or test:<Cargo target name>, found ${JSON.stringify(target)}`);
}

/** The package of the manifest, as `cargo metadata` describes it: its folder and whether its library has documentation tests. */
async function packageOf(manifest, pkg) {
  // Fault injection point `packageOf`: SOKSAK_FAULT_METADATA_MANIFEST names the manifest that `cargo metadata` reads instead of the
  // manifest of the run, so a test reaches the failure of the metadata stage through the real command.
  const metadataManifest = process.env.SOKSAK_FAULT_METADATA_MANIFEST ?? manifest;
  const metadata = JSON.parse(await cargo(['metadata', '--locked', '--no-deps', '--format-version', '1', '--manifest-path', metadataManifest]));
  const found = metadata.packages.find((item) => item.name === pkg);
  if (found === undefined) throw new Error(`${pkg} is not a package of ${manifest}`);
  return {
    folder: dirname(found.manifest_path),
    doctests: (found.targets ?? []).some((target) => target.doctest === true),
  };
}

/**
 * Runs the tests of the package `count` times (`{manifest, package, features?, test?, count, timeoutMs, write}`), each test as
 * `<executable> --exact <name>` or, for a documentation test, as `cargo test --doc -- <name>`. Resolves with the exit status: 0 when
 * every test of every run passed and ran.
 */
export async function runRustTests({ manifest: manifestPath, package: pkg, features, profile, testTarget, test, count, timeoutMs, write }) {
  // Cargo runs in the folder of the package for the documentation tests, so the manifest is resolved before the run.
  const manifest = resolve(manifestPath);
  if (profile !== undefined && (typeof profile !== 'string' || !/^[A-Za-z0-9_-]+$/.test(profile))) {
    throw new Error('--profile must be a nonempty Cargo profile name');
  }
  const targetArgs = cargoTargetArgs(testTarget);
  const cargoArgs = ['test', '--locked', '-q', '--manifest-path', manifest, '-p', pkg,
    ...(features ? ['--features', features] : []), ...(profile === undefined ? [] : ['--profile', profile]), ...targetArgs];
  const executables = testExecutables(await cargo([...cargoArgs, '--no-run', '--message-format=json']));
  const { folder: cwd, doctests } = await packageOf(manifest, pkg);
  if (executables.length === 0 && (!doctests || testTarget !== undefined)) throw new Error(`${pkg} has no test executables`);
  const list = (path, args) => execFileSync(path, args, { cwd, encoding: 'utf8', stdio: ['ignore', 'pipe', 'inherit'] });
  const listed = executables.flatMap(({ path, target }) => runnableTestNames(list(path, ['--list']), list(path, ['--list', '--ignored']))
    .map((name) => ({ path, target, name })));
  // A named test that an executable holds needs no listing of the documentation tests.
  if (doctests && testTarget === undefined && !(test !== undefined && listed.some((item) => item.name === test))) {
    // Cargo builds the documentation tests while it lists them; a library with none lists nothing.
    for (const name of testNames(await cargo([...cargoArgs, '--doc', '--', '--list'], { cwd }))) {
      listed.push({ doc: true, name });
    }
  }
  if (listed.length === 0) throw new Error(`${pkg} has no tests`);
  const chosen = test === undefined ? listed : listed.filter((item) => item.name === test);
  if (chosen.length === 0) throw new Error(`${pkg} has no test named ${test}`);
  // A name that two executables hold is shown with its target, so each test has a name of its own in the runner.
  const occurrences = new Map();
  for (const item of listed) occurrences.set(item.name, (occurrences.get(item.name) ?? 0) + 1);
  const tests = chosen.map((item) => {
    if (item.doc) {
      // A documentation test is filtered by its name as a substring; the runner requires one passed test in its output.
      return { name: item.name, command: cargoCommand(), args: [...cargoArgs, '--doc', '--', item.name], cwd };
    }
    return {
      name: occurrences.get(item.name) > 1 ? `${item.target} ${item.name}` : item.name,
      command: item.path, args: ['--exact', item.name], cwd,
    };
  });
  for (let run = 1; run <= count; run += 1) {
    write(`START ${pkg}: run ${run} of ${count}, ${tests.length} tests, each limited to ${timeoutMs / 1000}s`);
    const { results } = await runTests({ tests: tests.map((item) => ({ ...item, timeoutMs })), concurrency: 1, write });
    const failed = [...results].filter(([, result]) => result.status !== 'pass' || !/\b1 passed\b/.test(result.output));
    for (const [name, result] of failed) {
      if (result.status === 'pass') write(`FAIL ${name} reports no passed test`);
    }
    if (failed.length > 0) {
      write(`FAIL: ${pkg} run ${run} of ${count}; load ${loadavg().map((value) => value.toFixed(2)).join(' ')}`);
      return 1;
    }
  }
  write(`${pkg}${test === undefined ? '' : ` ${test}`}: ${count} of ${count} runs pass`);
  return 0;
}

if (isProgram(import.meta.url)) {
  const { values } = parseArgs({
    args: process.argv.slice(2), strict: true,
    options: {
      manifest: { type: 'string', default: 'Cargo.toml' },
      package: { type: 'string' },
      features: { type: 'string' },
      profile: { type: 'string' },
      'test-target': { type: 'string' },
      test: { type: 'string' },
      count: { type: 'string', default: '1' },
      timeout: { type: 'string' },
    },
  });
  if (values.package === undefined) throw new Error('--package is required');
  const count = Number(values.count);
  if (!Number.isInteger(count) || count < 1) throw new Error(`--count must be a positive integer, found ${JSON.stringify(values.count)}`);
  const timeoutMs = values.timeout === undefined ? TEST_TIMEOUT_MS : Number(values.timeout) * 1000;
  if (!Number.isFinite(timeoutMs) || timeoutMs <= 0 || timeoutMs > 600_000) {
    throw new Error(`--timeout must be seconds from 0 up to 600, found ${JSON.stringify(values.timeout)}`);
  }
  runRustTests({
    manifest: values.manifest, package: values.package, features: values.features, profile: values.profile, testTarget: values['test-target'],
    test: values.test, count, timeoutMs,
    write: (line) => process.stdout.write(`${line}\n`),
  }).then((code) => { process.exitCode = code; }, (error) => {
    process.stderr.write(`${error.message}\n`);
    process.exitCode = 1;
  });
}
