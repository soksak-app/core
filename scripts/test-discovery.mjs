// Finds the tests of Go packages and Rust packages so that each test runs as a process of its own
// (docs/operations/examples.md#test-parity). A package is built first, through the runner, so the build reports its elapsed
// time too; then the test binary lists its tests, and every test becomes one process with the working directory that
// `go test` and `cargo test` give it.
import { execFile } from 'node:child_process';
import { mkdirSync, realpathSync, rmSync } from 'node:fs';
import { dirname, isAbsolute, join, normalize, relative, sep } from 'node:path';
import { promisify } from 'node:util';
import { cargoCommand } from '@soksak/window-check/cargo.mjs';
import { runTests } from './test-runner.mjs';
import { resolveGoNativeInputs } from './go-repeat-inputs.mjs';

const execFileAsync = promisify(execFile);

/**
 * The path of `path` from the folder `root`, with `/` between its folders on every system, and `.` for `root` itself: the form of a
 * path of the repository that the host-contract check compares, such as the owner of a test (posix.dirname of its file). path.relative
 * separates the folders with the separator of the system, which is `\` on Windows.
 */
export function repositoryPath(root, path) {
  return relative(root, path).split(sep).join('/') || '.';
}

/**
 * The check of a Go test package after its tests (docs/operations/examples.md#test-parity). A TestMain that judges what all tests of
 * its package showed, such as the declared names that no test drew, sees one test in a process that runs one test. So every test
 * process of a package gets the folder of the package as `SOKSAK_TEST_RECORDS`, where its TestMain writes what its test showed, and
 * after the tests of the package passed, the runner runs the test binary once without a test, `-test.run=^$`, with the same folder
 * and `SOKSAK_TEST_PACKAGE_CHECK=1`: its TestMain reads the records of every test and judges them. A package without such a TestMain
 * runs no test in the check and passes it.
 */
export const GO_TEST_RECORDS = 'SOKSAK_TEST_RECORDS';
export const GO_PACKAGE_CHECK = 'SOKSAK_TEST_PACKAGE_CHECK';

/**
 * Runs the check of each package of `checks` (`{tests, item}`) whose tests all passed in `results`, through the runner with
 * `concurrency` checks at once; a package with a test that did not pass is written as `SKIP <check>` with that reason, because its
 * records are not those of every test. Resolves with the failures, one text for each check that did not pass.
 */
export async function runGoPackageChecks({ checks, results, concurrency, write }) {
  const ready = [];
  for (const check of checks) {
    const missed = check.tests.filter((name) => results.get(name)?.status !== 'pass');
    if (missed.length === 0) ready.push(check.item);
    else write(`SKIP ${check.item.name}: ${missed.length} of its ${check.tests.length} tests did not pass`);
  }
  if (ready.length === 0) return [];
  const checked = (await runTests({ tests: ready, concurrency, write })).results;
  return ready.filter((item) => checked.get(item.name).status !== 'pass')
    .map((item) => `${item.name} ended ${checked.get(item.name).status}: ${checked.get(item.name).output.trim()}`);
}

/**
 * The runner item named `name` of the check of the Go test package whose test binary is `binary` and whose folder is `dir`, with the
 * records folder `records` of its tests, the environment `env` and the limit `timeoutMs` of one test.
 */
export function goPackageCheck({ name, binary, dir, env, records, timeoutMs }) {
  return { name, command: binary, args: ['-test.run', '^$', '-test.count=1', `-test.timeout=${timeoutMs}ms`], cwd: dir,
    env: { ...env, [GO_TEST_RECORDS]: records, [GO_PACKAGE_CHECK]: '1' }, timeoutMs, stacksAtLimit: true };
}

/**
 * The limit of a build, which compiles a package and its dependencies. It stops a build that hangs; a cold build of the Tauri
 * host with its tests takes more than 300 s on the macOS runner of CI, so the limit is the largest limit of a test command.
 */
export const BUILD_TIMEOUT_MS = 600_000;

const seconds = (ms) => (ms / 1000).toFixed(3);

/**
 * The tests of the Go packages that match `patterns` (relative to `cwd`). `tags` is a build tag list and `ldflags` the link
 * flags; `buildDir` receives the test binaries, and each binary lists the tests whose name matches the pattern `list`. Each test
 * runs with `-test.timeout` of `timeoutMs`, so `t.Deadline` reports its limit, and a test that does not end panics at that limit
 * with the stacks of every goroutine (`stacksAtLimit`). The package list and the test list of each binary run through the runner without a runner limit (see the comment at the listing). Returns
 * `{tests, checks, failures}`: `tests` are runner items with `testName` (the name `go test -json` gives), `checks` hold for each
 * listed package the names of its tests and the runner item of its check after them (goPackageCheck), and `failures` name the patterns
 * whose package list failed, the packages whose build failed and the binaries whose test list failed.
 */
export async function discoverGo({ patterns, cwd, tags, ldflags, buildDir, id, write, concurrency, timeoutMs, list = '.', env = process.env }) {
  const { env: selectedEnv } = resolveGoNativeInputs({ patterns, tags, cwd, env });
  mkdirSync(buildDir, { recursive: true });
  const tagArgs = tags ? ['-tags', tags] : [];
  // The package list and the test list of each binary run as steps of the runner. A listing has no time bound of its own: its step
  // ends when its process exits, and a listing that fails reports its exit status and output. The limit of a test is `-test.timeout`
  // of the test process, so a test that does not end is ended by its own limit, and a listing never is.
  const packageList = { name: `list ${id} packages ${patterns.join(' ')}`, command: 'go', cwd, env: selectedEnv,
    args: ['list', ...tagArgs, '-f', '{{if or .TestGoFiles .XTestGoFiles}}{{.ImportPath}} {{.Dir}}{{end}}', ...patterns] };
  const packageResult = (await runTests({ tests: [packageList], concurrency: 1, write })).results.get(packageList.name);
  if (packageResult.status !== 'pass') {
    return { tests: [], failures: [`${id}: go list of ${patterns.join(' ')} ended ${packageResult.status} after ${seconds(packageResult.elapsedMs)}s: ${packageResult.detail}`] };
  }
  const packages = [];
  for (const line of packageResult.output.split('\n').filter((entry) => entry !== '')) {
    const space = line.indexOf(' ');
    const dir = line.slice(space + 1);
    if (space < 1 || !isAbsolute(dir)) return { tests: [], failures: [`${id}: go list wrote a line that is not a package and its folder: ${line}`] };
    packages.push({ importPath: line.slice(0, space), dir });
  }
  const builds = packages.map((pkg, index) => ({
    name: `build ${id} ${pkg.importPath}`, command: 'go', cwd, env: selectedEnv,
    args: ['test', '-c', '-o', join(buildDir, `${id}-${index}.test`), ...tagArgs, ...(ldflags ? ['-ldflags', ldflags] : []), pkg.importPath],
    timeoutMs: BUILD_TIMEOUT_MS,
  }));
  const built = builds.length === 0 ? { results: new Map() } : await runTests({ tests: builds, concurrency, write });
  const failures = [];
  const lists = [];
  for (const [index, pkg] of packages.entries()) {
    if (built.results.get(builds[index].name).status !== 'pass') {
      failures.push(`${id}: the build of ${pkg.importPath} failed`);
      continue;
    }
    const binary = join(buildDir, `${id}-${index}.test`);
    lists.push({ pkg, binary, item: { name: `list ${id} ${pkg.importPath} (${binary})`, command: binary, args: ['-test.list', list], cwd: pkg.dir, env: selectedEnv } });
  }
  const listed = lists.length === 0 ? { results: new Map() } : await runTests({ tests: lists.map((list) => list.item), concurrency, write });
  const tests = [];
  const checks = [];
  for (const { pkg, binary, item } of lists) {
    const names = listed.results.get(item.name);
    if (names.status !== 'pass') {
      failures.push(`${id}: the list of ${pkg.importPath} (${binary}) ended ${names.status} after ${seconds(names.elapsedMs)}s: ${names.detail}`);
      continue;
    }
    const records = `${binary}.records`;
    mkdirSync(records, { recursive: true });
    const env = { ...selectedEnv, [GO_TEST_RECORDS]: records };
    const own = [];
    for (const testName of names.output.split('\n').filter((line) => /^(Test|Example)/.test(line))) {
      own.push({ name: `${id} ${pkg.importPath}.${testName}`, run: id, testName, owner: repositoryPath(realpathSync(cwd), pkg.dir), command: binary,
        args: ['-test.run', `^${testName}$`, '-test.count=1', '-test.v', `-test.timeout=${timeoutMs}ms`], cwd: pkg.dir, env, timeoutMs, stacksAtLimit: true });
    }
    tests.push(...own);
    checks.push({ tests: own.map((entry) => entry.name),
      item: goPackageCheck({ name: `check ${id} ${pkg.importPath}`, binary, dir: pkg.dir, env: selectedEnv, records, timeoutMs }) });
  }
  return { tests, checks, failures };
}

/**
 * The tests of the Rust package `packageName` built with `features`, of its test target `target` when it names one. `cargo test
 * --no-run` builds the test executables; each executable lists its tests through the runner without a runner limit (see the comment at the listing), and every test runs as
 * `<executable> --exact <name>` in the folder of its manifest. Returns the same `{tests, failures}` as discoverGo; a list that fails
 * is a failure that names the executable, and a test that is `#[ignore]` is listed and its result is `skip`. With `listOnly`, every
 * executable is removed once all of them listed their tests, so a check that only lists the tests of several runs holds the executables
 * of one run on the disk; its tests are not run. Only an executable that cargo named and that lies in the target folder of
 * cargo is removed: the run fails, and removes nothing, when one lies elsewhere.
 */
export async function discoverRust({ packageName, features, target, cwd, env, id, write, timeoutMs, listOnly = false }) {
  const build = await runTests({
    tests: [{ name: `build ${id}`, command: cargoCommand({ ...process.env, ...env }), cwd, env, timeoutMs: BUILD_TIMEOUT_MS,
      args: ['test', '--locked', '-p', packageName, ...(features ? ['--features', features] : []), ...(target ? ['--test', target] : []), '--no-run', '--message-format=json'] }],
    concurrency: 1, write,
  });
  const result = build.results.get(`build ${id}`);
  if (result.status !== 'pass') return { tests: [], failures: [`${id}: the build failed`] };
  const executables = cargoTestExecutables(result.output);
  if (listOnly) {
    const targetDir = await cargoTargetDirectory({ cwd, env });
    const outside = executables.filter(({ executable }) => !isInside(targetDir, executable));
    if (outside.length > 0) {
      return { tests: [], failures: outside.map(({ executable }) => `${id}: the executable ${executable} is not in the target folder ${targetDir}`) };
    }
  }
  // Each executable lists its tests as a step of the runner. A listing has no time bound of its own: its step ends when its process
  // exits, and a listing that fails reports its exit status and output. The limit of a test applies to the test process only.
  const lists = executables.map(({ executable, dir, target }) => ({
    name: `list ${id} ${target} (${executable})`, command: executable, args: ['--list', '--format', 'terse'], cwd: dir,
  }));
  const listed = lists.length === 0 ? { results: new Map() } : await runTests({ tests: lists, concurrency: 1, write });
  const tests = [];
  const failures = [];
  for (const [index, { executable, dir, target, srcPath }] of executables.entries()) {
    const list = listed.results.get(lists[index].name);
    if (list.status !== 'pass') {
      failures.push(`${id}: the list of ${executable} ended ${list.status} after ${seconds(list.elapsedMs)}s: ${list.detail}`);
      continue;
    }
    for (const line of list.output.split('\n')) {
      const match = line.match(/^(.+): test$/);
      if (match) tests.push({ name: `${id} ${target}::${match[1]}`, run: id, testName: match[1], owner: repositoryPath(realpathSync(cwd), dir), target, sourcePath: srcPath, command: executable, args: ['--exact', match[1]], cwd: dir, env, timeoutMs });
    }
  }
  if (listOnly) for (const { executable } of executables) rmSync(executable);
  if (failures.length > 0) return { tests, failures };
  if (tests.length === 0) return { tests, failures: [`${id}: the compiler listed no tests`] };
  return { tests, failures: [] };
}

/** The target folder of cargo for the package in `cwd`, as `cargo metadata` reports it with the environment `env`. */
async function cargoTargetDirectory({ cwd, env }) {
  const environment = env ? { ...process.env, ...env } : process.env;
  const { stdout } = await execFileAsync(cargoCommand(environment), ['metadata', '--format-version', '1', '--no-deps', '--locked'],
    { cwd, env: environment, maxBuffer: 1 << 26 });
  const { target_directory: reported } = JSON.parse(stdout);
  // Fault injection point `cargoTargetDirectory`: SOKSAK_FAULT_TARGET_DIRECTORY replaces the target folder that cargo metadata reports,
  // so a test reaches the failure of an executable outside the target folder through the real discovery.
  const targetDir = environment.SOKSAK_FAULT_TARGET_DIRECTORY ?? reported;
  if (typeof targetDir !== 'string' || !isAbsolute(targetDir)) throw new Error(`cargo metadata has no absolute target directory: ${targetDir}`);
  return targetDir;
}

/** Whether `path` lies in the folder `dir`, after both resolve their links. */
function isInside(dir, path) {
  const inner = relative(realpathSync(dir), realpathSync(path));
  return inner !== '' && !inner.startsWith('..') && !isAbsolute(inner);
}

/**
 * The test executables of the cargo JSON messages. A line that starts with a brace must parse: a line that does not is an
 * error that names the line, because a skipped message would hide a test executable. Each executable is named by its path in the form
 * of the system: cargo on Windows reports one in its build folder with "/" between the package and the hash of the unit
 * (`target\debug\build\<package>/<hash>\out\...`), which `normalize` gives with "\".
 */
export function cargoTestExecutables(output) {
  const executables = [];
  for (const line of output.split('\n')) {
    if (!line.startsWith('{')) continue;
    let message;
    try { message = JSON.parse(line); } catch (error) {
      throw new Error(`cargo message is not JSON (${error.message}): ${line}`, { cause: error });
    }
    if (message.reason === 'compiler-artifact' && message.profile?.test && message.executable) {
      if (typeof message.manifest_path !== 'string' || !isAbsolute(message.manifest_path)
          || typeof message.target?.name !== 'string' || message.target.name.length === 0
          || typeof message.target?.src_path !== 'string' || !isAbsolute(message.target.src_path)) {
        throw new Error(`cargo test artifact is missing or has invalid manifest path, target name or source path: ${line}`);
      }
      executables.push({ executable: normalize(message.executable), dir: dirname(message.manifest_path), target: message.target.name, srcPath: message.target.src_path });
    }
  }
  return executables;
}

/**
 * The status of a finished test for the contract audit: `skip` for a Go test that skipped itself (`--- SKIP`) and for a Rust
 * test that was ignored, else the runner status; a test over its limit is a failure.
 */
export function auditStatus(result) {
  if (result.status === 'pass' && (/^--- SKIP: /m.test(result.output) || /\b0 passed\b.*\b[1-9]\d* ignored\b/.test(result.output))) return 'skip';
  return { pass: 'pass', fail: 'fail', timeout: 'fail' }[result.status];
}
