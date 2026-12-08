import assert from 'node:assert/strict';
import { mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { spawnSync } from 'node:child_process';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { test } from 'node:test';
import { cargoCommand } from '@soksak/window-check/cargo.mjs';
import { currentSystem } from '../platform/platform.js';
import { allEnded, auditDeclarations, auditHostContract, parseContractCases, staticCheck, GO_RUNS, RUST_RUNS, WORKBENCH_HOST_CALL_TESTS, goTestList, groupResults, listedRuns, goBuildPlatforms, goTestSourceFilesForRun, harnessLessTestFiles, parseDeclarations, runRustRuns, rustFilePlatforms, selectRustDeclarations, sourceFiles, uncoveredCases, e2eDeclarationErrors } from '../test-hosts.mjs';

const SPEC = `# Hosts

## Contract cases

| Case | Behavior | Scope |
| --- | --- | --- |
| \`area.shared\` | Both hosts do this. | all |
| \`area.wails-only\` | Only Wails does this. | wailsv3 only: the framework owns it |

## Next
`;

const ONE_CASE = `# Hosts

## Contract cases

| Case | Behavior | Scope |
| --- | --- | --- |
| \`area.shared\` | Both hosts do this. | all |

## Next
`;

const GO = `package tests

// contract: area.shared
func TestShared(t *testing.T) {}

// contract: area.wails-only
func TestWailsOnly(t *testing.T) {}
`;

const RUST = `// contract: area.shared
#[test]
fn shared() {}
`;

const GO_OWNER = 'packages/host/wailsv3/tests';
const MYGO_OWNER = 'packages/host/mygo/tests';
const MYGO = 'package tests\n\n// contract: area.shared\nfunc TestShared(t *testing.T) {}\n';
/** A host of the static audit: the declarations of its test sources, without run results. */
const staticHost = (name, language, parsed) => ({ name, language, tests: parsed.tests, errors: parsed.errors });

/** The run map of one run: owner to the result of each test name of that owner. */
const owners = (owner, entries) => new Map([[owner, new Map(entries)]]);

function hosts({ go = GO, rust = RUST, goRuns, rustRuns } = {}) {
  const wails = parseDeclarations(go, 'go', `${GO_OWNER}/wails_test.go`);
  const tauri = parseDeclarations(rust, 'rust', 'tauri_test.rs');
  return [
    { name: 'wailsv3', language: 'go', ...wails, items: [], runs: goRuns ?? [owners(GO_OWNER, [['TestShared', 'pass'], ['TestWailsOnly', 'pass']])] },
    { name: 'tauriv2', language: 'rust', ...tauri, items: [], runs: rustRuns ?? [owners('.', [['shared', 'pass']])] },
    { name: 'mygo', language: 'go', ...parseDeclarations(MYGO, 'go', `${MYGO_OWNER}/mygo_test.go`), items: [], runs: [owners(MYGO_OWNER, [['TestShared', 'pass']])] },
    { name: 'gpuikit', language: 'rust', ...parseDeclarations(rust, 'rust', 'gpuikit_test.rs'), items: [], runs: rustRuns ?? [owners('.', [['shared', 'pass']])] },
  ];
}

test('the scope all covers every host, and a list of hosts names each host with its reason', { timeout: 1000 }, () => {
  const section = (rows) => `\n## Contract cases\n\n| Case | Behavior | Scope |\n| --- | --- | --- |\n${rows}\n`;
  const cases = parseContractCases(section([
    '| `a.every` | Every host does this. | all |',
    '| `a.one` | One host does this. | wailsv3 only: the framework owns it |',
    '| `a.two` | Two hosts do this. | wailsv3, tauriv2 only: a main web view |',
  ].join('\n')));
  assert.deepEqual([...cases.get('a.every').hosts].sort(), ['gpuikit', 'mygo', 'tauriv2', 'wailsv3']);
  assert.deepEqual(cases.get('a.one').hosts, ['wailsv3']);
  assert.deepEqual([...cases.get('a.two').hosts].sort(), ['tauriv2', 'wailsv3']);
  const goHosts = parseContractCases(section('| `a.go` | Each Go host does this. | wailsv3, mygo only: a reason |'));
  assert.deepEqual([...goHosts.get('a.go').hosts].sort(), ['mygo', 'wailsv3']);
  assert.throws(() => parseContractCases(section('| `a.b` | x | both |')), /scope "both"; use "all" or "<host>\[, <host>\] only: <reason>"/);
  assert.throws(() => parseContractCases(section('| `a.b` | x | wailsv3, tauriv2 only |')), /limits its scope without a reason/);
  assert.throws(() => parseContractCases(section('| `a.b` | x | wailsv3, other only: a reason |')), /unknown host other/);
});

test('a platform part of a scope names the platforms of its case, and a scope without one covers every platform', { timeout: 1000 }, () => {
  const section = (rows) => `\n## Contract cases\n\n| Case | Behavior | Scope |\n| --- | --- | --- |\n${rows}\n`;
  const cases = parseContractCases(section([
    '| `a.every` | Every host does this. | all |',
    '| `a.darwin` | Every host does this on macOS. | all on darwin: the window server records it |',
    '| `a.unix` | Two hosts do this on two platforms. | wailsv3, tauriv2 only on darwin, linux: a socket file |',
  ].join('\n')));
  assert.deepEqual(cases.get('a.every').platforms, ['darwin', 'linux', 'windows']);
  assert.deepEqual(cases.get('a.darwin').platforms, ['darwin']);
  assert.deepEqual([...cases.get('a.darwin').hosts].sort(), ['gpuikit', 'mygo', 'tauriv2', 'wailsv3']);
  assert.deepEqual(cases.get('a.unix').platforms, ['darwin', 'linux']);
  assert.deepEqual([...cases.get('a.unix').hosts].sort(), ['tauriv2', 'wailsv3']);
  assert.throws(() => parseContractCases(section('| `a.b` | x | all on darwin |')), /limits its scope without a reason/);
  assert.throws(() => parseContractCases(section('| `a.b` | x | all on beos: a reason |')), /unknown platform beos/);
  assert.throws(() => parseContractCases(section('| `a.b` | x | all on linux, linux: a reason |')), /names a platform twice/);
});

test('a case of a platform part needs a test only on its platforms, and a platform test declares only cases of its platform', { timeout: 1000 }, () => {
  const cases = parseContractCases(`\n## Contract cases\n\n| Case | Behavior | Scope |\n| --- | --- | --- |\n| \`a.darwin\` | Every host does this on macOS. | all on darwin: a reason |\n`);
  const none = new Map(['wailsv3', 'tauriv2', 'mygo', 'gpuikit'].map((name) => [name, new Set()]));
  assert.deepEqual(uncoveredCases(cases, none, 'linux'), []);
  assert.deepEqual(uncoveredCases(cases, none, 'darwin'), ['wailsv3 declares no test for contract case a.darwin', 'tauriv2 declares no test for contract case a.darwin',
    'mygo declares no test for contract case a.darwin', 'gpuikit declares no test for contract case a.darwin']);
  const linuxTest = parseDeclarations('// contract: a.darwin\n#[test]\nfn shared() {}\n', 'rust', 'packages/host/rust/src/platform/linux/a_test.rs');
  const linuxErrors = auditDeclarations(cases, [staticHost('tauriv2', 'rust', linuxTest)]).errors;
  assert.deepEqual(linuxErrors, ['tauriv2: packages/host/rust/src/platform/linux/a_test.rs:3 shared declares a.darwin, which the specification limits to the platform darwin']);
  const darwinTest = parseDeclarations('// contract: a.darwin\n#[test]\nfn shared() {}\n', 'rust', 'packages/host/rust/src/platform/darwin/a_test.rs');
  assert.deepEqual(auditDeclarations(cases, [staticHost('tauriv2', 'rust', darwinTest)]).errors, []);
  const run = (platform) => auditHostContract(cases, [{ name: 'tauriv2', language: 'rust', ...parseDeclarations('#[test]\nfn other() {}\n// contract: a.darwin\n#[test]\nfn shared() {}\n', 'rust', 'a_test.rs'), items: [], runs: [owners('.', [['other', 'pass']])] }], { selectedHosts: ['tauriv2'], platform }).errors;
  assert.ok(!run('linux').includes('tauriv2 runs no passing test for contract case a.darwin'), run('linux').join('\n'));
  assert.ok(run('darwin').includes('tauriv2 runs no passing test for contract case a.darwin'), run('darwin').join('\n'));
});

test('a module test of another system that runs here declares no case of this platform', { timeout: 1000 }, () => {
  const cases = parseContractCases(`\n## Contract cases\n\n| Case | Behavior | Scope |\n| --- | --- | --- |\n| \`a.windows\` | Every host does this on Windows. | all on windows: a reason |\n`);
  // A Go file of platform/windows without a build constraint compiles on macOS, and go list selects it there.
  const windows = parseDeclarations('// contract: a.windows\nfunc TestWindows(t *testing.T) {}\n', 'go', 'packages/host/go/src/platform/windows/a_test.go');
  const audit = auditDeclarations(cases, [staticHost('mygo', 'go', windows)], 'darwin');
  assert.deepEqual(audit.errors, []);
  assert.deepEqual([...audit.declared.get('mygo')], [], 'a Windows case counts as declared on macOS');
  assert.deepEqual([...auditDeclarations(cases, [staticHost('mygo', 'go', windows)], 'windows').declared.get('mygo')], ['a.windows']);
});

test('a Go test of a platform folder declares a case of every platform only on the platforms of its folder', { timeout: 1000 }, () => {
  const cases = parseContractCases(`\n## Contract cases\n\n| Case | Behavior | Scope |\n| --- | --- | --- |\n| \`a.every\` | Every host does this. | all |\n`);
  // A Go test carries no platforms of its own, so the folder platform/darwin/ of its file states where it runs.
  const darwin = parseDeclarations('// contract: a.every\nfunc TestDarwin(t *testing.T) {}\n', 'go', 'packages/host/go/src/platform/darwin/a_test.go');
  const onWindows = auditDeclarations(cases, [staticHost('mygo', 'go', darwin)], 'windows');
  assert.deepEqual(onWindows.errors, []);
  assert.deepEqual([...onWindows.declared.get('mygo')], [], 'a test of platform/darwin/ counts as declared on Windows');
  assert.deepEqual([...auditDeclarations(cases, [staticHost('mygo', 'go', darwin)], 'darwin').declared.get('mygo')], ['a.every']);
  const unix = parseDeclarations('// contract: a.every\nfunc TestUnix(t *testing.T) {}\n', 'go', 'packages/host/go/tests/platform/unix/a_test.go');
  assert.deepEqual([...auditDeclarations(cases, [staticHost('mygo', 'go', unix)], 'windows').declared.get('mygo')], []);
  assert.deepEqual([...auditDeclarations(cases, [staticHost('mygo', 'go', unix)], 'linux').declared.get('mygo')], ['a.every']);
  const shared = parseDeclarations('// contract: a.every\nfunc TestShared(t *testing.T) {}\n', 'go', 'packages/host/go/tests/a_test.go');
  assert.deepEqual([...auditDeclarations(cases, [staticHost('mygo', 'go', shared)], 'windows').declared.get('mygo')], ['a.every']);
});

// A path of the inventory separates its folders with "/" on every system; the path that Windows gives, with "\", names no folder
// platform/<os>/, so its test would count on every platform (F2008).
test('a test file whose path separates its folders with a backslash fails, because its platform folder is not read', { timeout: 1000 }, () => {
  const cases = parseContractCases(`\n## Contract cases\n\n| Case | Behavior | Scope |\n| --- | --- | --- |\n| \`a.linux\` | Every host does this on Linux. | all on linux: a reason |\n`);
  const file = 'packages/host/go/tests/platform\\linux\\capture_test.go';
  const windowsPath = parseDeclarations('// contract: a.linux\nfunc TestCapture(t *testing.T) {}\n', 'go', file);
  assert.throws(() => auditDeclarations(cases, [staticHost('mygo', 'go', windowsPath)], 'linux'),
    new RegExp(`^Error: ${file.replaceAll('\\', '\\\\')} is no path from the root of the repository: it separates its folders with "\\\\", not "/"$`));
});

test('the inventory of a source folder names each file by its path from the root of the repository with "/" on every system', { timeout: 1000 }, (t) => {
  const root = mkdtempSync(join(tmpdir(), 'host-contract-sources-'));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  mkdirSync(join(root, 'packages', 'host', 'go', 'tests', 'platform', 'linux'), { recursive: true });
  writeFileSync(join(root, 'packages', 'host', 'go', 'tests', 'platform', 'linux', 'capture_test.go'), '');
  writeFileSync(join(root, 'packages', 'host', 'go', 'tests', 'a_test.go'), '');
  writeFileSync(join(root, 'packages', 'host', 'go', 'tests', 'notes.md'), '');
  assert.deepEqual(sourceFiles('packages/host/go/tests', '.go', root),
    ['packages/host/go/tests/a_test.go', 'packages/host/go/tests/platform/linux/capture_test.go']);
});

test('a test outside a platform folder runs on every platform and declares only cases of every platform', { timeout: 1000 }, () => {
  const cases = parseContractCases(`\n## Contract cases\n\n| Case | Behavior | Scope |\n| --- | --- | --- |\n${[
    '| `a.darwin` | Two hosts do this on macOS. | wailsv3, mygo only on darwin: a reason |',
    '| `a.every` | Two hosts do this. | wailsv3, mygo only: a reason |',
  ].join('\n')}\n`);
  const shared = parseDeclarations('// contract: a.darwin\nfunc TestStart(t *testing.T) {}\n\n// contract: a.every\nfunc TestOther(t *testing.T) {}\n', 'go', 'packages/host/mygo/tests/framework_test.go');
  assert.deepEqual(auditDeclarations(cases, [staticHost('mygo', 'go', shared)]).errors,
    ['mygo: packages/host/mygo/tests/framework_test.go:2 TestStart declares a.darwin, which the specification limits to the platform darwin, and the file runs on every platform']);
  const darwin = parseDeclarations('// contract: a.darwin\nfunc TestStart(t *testing.T) {}\n', 'go', 'packages/host/mygo/tests/platform/darwin/framework_test.go');
  assert.deepEqual(auditDeclarations(cases, [staticHost('mygo', 'go', darwin)]).errors, []);
});

test('an escaped pipe of a contract row is a pipe of its behavior, and the scope is the cell after it', { timeout: 1000 }, () => {
  const section = (rows) => `\n## Contract cases\n\n| Case | Behavior | Scope |\n| --- | --- | --- |\n${rows}\n`;
  const cases = parseContractCases(section('| `a.union` | A union `<range> \\|\\| <range>` contains what one part contains. | wailsv3 only: a reason |'));
  assert.equal(cases.get('a.union').behavior, 'A union `<range> || <range>` contains what one part contains.');
  assert.deepEqual(cases.get('a.union').hosts, ['wailsv3']);
});

test('host contract passes when each host runs a passing test for every case in its scope', () => {
  const { errors, covered } = auditHostContract(parseContractCases(SPEC), hosts());
  assert.deepEqual(errors, []);
  assert.deepEqual([...covered.get('wailsv3')].sort(), ['area.shared', 'area.wails-only']);
  assert.deepEqual([...covered.get('tauriv2')], ['area.shared']);
});

test('single-host audit keeps shared cases while limiting required coverage to the selected host', () => {
  const cases = parseContractCases(SPEC);
  assert.deepEqual(cases.get('area.shared').hosts, ['wailsv3', 'tauriv2', 'mygo', 'gpuikit']);
  const { errors, covered } = auditHostContract(cases, [
    { name: 'tauriv2', language: 'rust', ...parseDeclarations(RUST, 'rust', 'tauri_test.rs'), items: [], runs: [owners('.', [['shared', 'pass']])] },
  ], { selectedHosts: ['tauriv2'] });
  assert.deepEqual(errors, []);
  assert.deepEqual([...covered.get('tauriv2')], ['area.shared']);
  assert.throws(() => auditHostContract(cases, [], { selectedHosts: ['unknown'] }), /unknown host/);
});

test('single-host audit refuses an empty or repeated host selection', () => {
  const cases = parseContractCases(SPEC);
  for (const selectedHosts of [[], ['tauriv2', 'tauriv2']]) {
    assert.throws(() => auditHostContract(cases, [], { selectedHosts }), /selectedHosts must contain unique known hosts/);
  }
});

test('a host without a test for a shared case fails', () => {
  const { errors } = auditHostContract(parseContractCases(SPEC), hosts({ rust: '#[test]\nfn other() {}\n', rustRuns: [owners('.', [['other', 'pass']])] }));
  assert.ok(errors.includes('tauriv2 runs no passing test for contract case area.shared'), errors.join('\n'));
  assert.ok(errors.some((error) => error.includes('other declares no contract case')), errors.join('\n'));
});

test('a declared test that did not run, failed, or was skipped does not cover its case', () => {
  for (const [status, text] of [[undefined, 'did not run'], ['fail', 'reported fail'], ['skip', 'reported skip']]) {
    const runs = [owners('.', status ? [['shared', status]] : [['unrelated', 'pass']])];
    const { errors } = auditHostContract(parseContractCases(SPEC), hosts({ rustRuns: runs }));
    assert.ok(errors.some((error) => error.includes(`shared (area.shared) ${text}`)), `${status}: ${errors.join('\n')}`);
    assert.ok(errors.includes('tauriv2 runs no passing test for contract case area.shared'), errors.join('\n'));
  }
});

test('a host whose run reports zero tests fails', () => {
  const { errors } = auditHostContract(parseContractCases(SPEC), hosts({ rustRuns: [new Map(), new Map()] }));
  assert.ok(errors.includes('tauriv2: the test run reported zero tests'), errors.join('\n'));
});

test('a declaration of an undefined case or of a case outside the host scope fails', () => {
  const rust = '// contract: area.shared, area.missing\n#[test]\nfn shared() {}\n\n// contract: area.wails-only\n#[test]\nfn other() {}\n';
  const { errors } = auditHostContract(parseContractCases(SPEC), hosts({ rust, rustRuns: [owners('.', [['shared', 'pass'], ['other', 'pass']])] }));
  assert.ok(errors.some((error) => error.includes('declares undefined contract case area.missing')), errors.join('\n'));
  assert.ok(errors.some((error) => error.includes('declares area.wails-only, which the specification limits to wailsv3')), errors.join('\n'));
});

const SCOPES = `# Hosts

## Contract cases

| Case | Behavior | Scope |
| --- | --- | --- |
| \`area.shared\` | Every host does this. | all |
| \`area.wails\` | Only Wails does this. | wailsv3 only: the framework owns it |
| \`area.pages\` | The hosts with a main page do this. | wailsv3, tauriv2 only: a main page |
| \`area.mygo\` | Only mygo does this. | mygo only: no main page |
| \`area.tauri\` | Only Tauri does this. | tauriv2 only: the framework owns it |

## Next
`;
const goTest = (name, ...ids) => `// contract: ${ids.join(', ')}\nfunc ${name}(t *testing.T) {}\n`;
const libraryTest = (name, ...ids) => parseDeclarations(goTest(name, ...ids), 'go', 'packages/host/go/tests/a_test.go');
const adapterTest = (name, ...ids) => parseDeclarations(goTest(name, ...ids), 'go', 'packages/host/mygo/tests/a_test.go');

test('a host mygo runs the Go language host library, its framework adapter and the Go sok, each tag set with the tag mygo', { timeout: 1000 }, () => {
  const runs = GO_RUNS.mygo({ ldflags: '-flags' });
  const of = (folder) => runs.filter((run) => run.patterns.includes(folder)).map((run) => run.tags).sort();
  assert.deepEqual(of('./packages/host/go/...'), ['diagnostics mygo', 'mygo']);
  assert.deepEqual(of('./packages/host/mygo/...'), ['diagnostics mygo', 'mygo']);
  assert.deepEqual(of('./packages/sok/go/...'), ['diagnostics dev mygo', 'diagnostics mygo', 'mygo']);
  assert.ok(!runs.some((run) => run.patterns.includes('./packages/host/wailsv3/...')), 'the host mygo runs no test of the Wails framework adapter');
  assert.ok(!GO_RUNS.wailsv3({ ldflags: '-flags' }).some((run) => run.patterns.includes('./packages/host/mygo/...')), 'the host wailsv3 runs no test of the mygo framework adapter');
  assert.ok(!GO_RUNS.wailsv3({ ldflags: '-flags' }).some((run) => run.tags?.includes('mygo')), 'the host wailsv3 runs without the tag mygo');
});

// A window of the mygo host and a window of the gpuikit host on Linux call the host through the host-call table of their workbench, so
// the host-call tests of that workbench are contract tests of the host (F1798-432).
test('the host mygo runs the host-call tests of its workbench, and the host gpuikit those of its workbench on Linux, and no other host runs them', { timeout: 1000 }, () => {
  const workbench = GO_RUNS.mygo({ ldflags: '-flags' }).filter((run) => run.patterns.includes('./packages/workbench-mygo/src'));
  assert.deepEqual(workbench.map((run) => [run.id, run.tags, run.workbench]), [['mygo-workbench-tests', 'mygo', 'mygo']]);
  assert.ok(workbench[0].files.test('packages/workbench-mygo/src/host_calls_secret_test.go'));
  assert.ok(!workbench[0].files.test('packages/workbench-mygo/src/host_calls.go'));
  assert.ok(!workbench[0].files.test('packages/workbench-mygo/src/settings_secret_test.go'));
  assert.ok(!GO_RUNS.wailsv3({ ldflags: '-flags' }).some((run) => run.patterns.some((pattern) => pattern.includes('workbench'))));
  assert.deepEqual(RUST_RUNS.filter((run) => run.packageName === 'soksak-workbench-gpuikit').map((run) => [run.id, run.target, run.platforms, run.hosts]),
    [['gpuikit-workbench-tests', 'host_calls_test', ['linux'], ['gpuikit']]]);
  assert.deepEqual(Object.keys(WORKBENCH_HOST_CALL_TESTS).sort(), ['gpuikit', 'mygo']);
});

test('the Go run of a workbench lists only the tests of its host-call tests that declare a case, and another Go run lists every test', { timeout: 60000 }, (t) => {
  const root = mkdtempSync(join(tmpdir(), 'host-contract-static-'));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  writeStaticRepository(root, {
    'packages/workbench-mygo/src/host_calls_table_test.go': 'package workbench\n\nimport "testing"\n\n// contract: area.mygo\nfunc TestB(t *testing.T) {}\n\n// contract: area.shared\nfunc TestA(t *testing.T) {}\n\nfunc TestTable(t *testing.T) {}\n',
    'packages/workbench-mygo/src/layout_test.go': 'package workbench\n\nimport "testing"\n\n// contract: area.layout\nfunc TestLayout(t *testing.T) {}\n',
  });
  assert.equal(goTestList({ workbench: 'mygo' }, root), '^(TestA|TestB)$');
  assert.equal(goTestList({ id: 'mygo-tests' }, root), '.');
});

test('a host wailsv3 runs each tag set with the tags purego and gtk3 on Linux and without them on another system', { timeout: 1000 }, () => {
  const tagged = GO_RUNS.wailsv3({ ldflags: '-flags' }).map((run) => ['purego', 'gtk3'].map((tag) => (run.tags ?? '').split(' ').includes(tag)));
  assert.ok(tagged.length > 0);
  const linux = currentSystem() === 'linux';
  assert.ok(tagged.every((tags) => tags.every((value) => value === linux)), `the runs of wailsv3 carry purego and gtk3: ${JSON.stringify(tagged)}`);
});

test('Go host run profiles preserve shared coverage with CGO0 for every mygo run and separate generic from cgo link flags', () => {
  const flags = { ldflags: '-s -w', cgoLdflags: '-extldflags=-mmacosx-version-min=14.4' };
  const mygo = GO_RUNS.mygo(flags), wails = GO_RUNS.wailsv3(flags);
  assert.equal(mygo.length, 7);
  assert.ok(mygo.some((run) => run.patterns.includes('./packages/watch/go/...')));
  assert.ok(mygo.some((run) => run.patterns.includes('./packages/host/go/...')));
  assert.ok(mygo.some((run) => run.patterns.includes('./packages/host/mygo/...')));
  assert.ok(mygo.some((run) => run.patterns.includes('./packages/watch/go/...')));
  assert.ok(wails.some((run) => run.patterns.includes('./packages/watch/go/...')));
  for (const run of mygo) {
    assert.equal(run.env.CGO_ENABLED, '0', run.id);
    assert.equal(run.ldflags, flags.ldflags, run.id);
  }
  const wailsCgo = currentSystem() === 'linux' ? '0' : '1';
  for (const run of wails) {
    assert.equal(run.env.CGO_ENABLED, wailsCgo, run.id);
    assert.equal(run.ldflags, wailsCgo === '1' ? `${flags.ldflags} ${flags.cgoLdflags}` : flags.ldflags, run.id);
  }
  assert.ok(GO_RUNS.mygo().every((run) => run.env.CGO_ENABLED === '0' && !run.ldflags));
  assert.throws(() => GO_RUNS.mygo('-legacy'), /options.*object/);
  assert.throws(() => GO_RUNS.wailsv3(null), /options.*object/);
});

test('every Rust run of the host tauriv2 builds each test target of its package, with the features that the target requires', { timeout: 60000 }, () => {
  // A cargo test target whose required features a run does not enable is skipped by cargo without a message, so its tests never run.
  const metadata = spawnSync(cargoCommand(), ['metadata', '--locked', '--no-deps', '--format-version', '1'], { cwd: fileURLToPath(new URL('../../', import.meta.url)), encoding: 'utf8' });
  assert.equal(metadata.status, 0, metadata.stderr);
  const packages = new Map(JSON.parse(metadata.stdout).packages.map((item) => [item.name, item]));
  const missing = [];
  for (const run of RUST_RUNS) {
    const enabled = new Set((run.features ?? '').split(',').filter(Boolean));
    const targets = packages.get(run.packageName).targets.filter((target) => run.target === undefined || target.name === run.target);
    if (targets.length === 0) missing.push(`${run.id} names the test target ${run.target}, which ${run.packageName} does not have`);
    for (const target of targets) {
      const absent = (target['required-features'] ?? []).filter((feature) => !enabled.has(feature));
      if (absent.length > 0) missing.push(`${run.id} skips ${target.name} without ${absent.join(', ')}`);
    }
  }
  assert.deepEqual(missing, []);
});

// The fixture package has a binary that prints the features of its build and a test that compares them with its own; the two runs
// build in one target folder, where the build of the second run replaces the binary of the first. The fixture has no dependency, so
// its build runs with a cargo home of its own: a build in the cargo home of the environment waits for its package cache lock, which
// another cargo of the machine holds while it downloads crates, for longer than the limit of this test. The cargo home of the
// environment is a file during the test, so a build that used it would fail.
test('the tests of each Rust run run before the next Rust run builds, so a binary of the package has the features of its run', { timeout: 240000 }, async (t) => {
  const folder = mkdtempSync(join(tmpdir(), 'host-contract-rust-'));
  t.after(() => rmSync(folder, { recursive: true, force: true }));
  // The cargo of the environment, resolved before its cargo home changes.
  const cargo = cargoCommand();
  const home = join(folder, 'cargo-home');
  mkdirSync(home);
  const saved = process.env.CARGO_HOME;
  process.env.CARGO_HOME = join(folder, 'environment-cargo-home');
  writeFileSync(process.env.CARGO_HOME, '');
  t.after(() => {
    if (saved === undefined) delete process.env.CARGO_HOME;
    else process.env.CARGO_HOME = saved;
  });
  const lines = [];
  const { found, results } = await runRustRuns({
    runs: [{ id: 'plain', packageName: 'featurebinary' }, { id: 'other', packageName: 'featurebinary', features: 'other' }],
    cwd: fileURLToPath(new URL('./fixtures/host-contract-rust/', import.meta.url)),
    env: { CARGO: cargo, CARGO_HOME: home, CARGO_TARGET_DIR: join(folder, 'target') },
    write: (line) => lines.push(line), concurrency: 1, timeoutMs: 20000, selected: () => true,
  });
  assert.deepEqual(found.map((run) => run.failures), [[], []], lines.join('\n'));
  const items = found.flatMap((run) => run.tests).filter((item) => item.target === 'binary');
  assert.deepEqual(items.map((item) => [item.run, item.testName, results.get(item.name)?.status]),
    [['plain', 'the_binary_has_the_features_of_the_test', 'pass'], ['other', 'the_binary_has_the_features_of_the_test', 'pass']], lines.join('\n'));
});

// A run of the host-call tests of a workbench builds only their target and keeps only the tests that declare a case (F1798-432).
test('a Rust run that names a test target builds only that target, and a run with contract tests keeps only those tests', { timeout: 240000 }, async (t) => {
  const folder = mkdtempSync(join(tmpdir(), 'host-contract-rust-'));
  t.after(() => rmSync(folder, { recursive: true, force: true }));
  const cargo = cargoCommand();
  const home = join(folder, 'cargo-home');
  mkdirSync(home);
  const lines = [];
  const { found, results } = await runRustRuns({
    runs: [{ id: 'target', packageName: 'featurebinary', target: 'listed', contractTests: new Set(['kept']) }],
    cwd: fileURLToPath(new URL('./fixtures/host-contract-rust/', import.meta.url)),
    env: { CARGO: cargo, CARGO_HOME: home, CARGO_TARGET_DIR: join(folder, 'target') },
    write: (line) => lines.push(line), concurrency: 1, timeoutMs: 20000, selected: () => true,
  });
  assert.deepEqual(found.map((run) => run.failures), [[]], lines.join('\n'));
  assert.deepEqual(found.flatMap((run) => run.tests).map((item) => [item.target, item.testName, results.get(item.name)?.status]),
    [['listed', 'kept', 'pass']], lines.join('\n'));
});

test('the audit of the host mygo counts a case of the scope all that only a test of the Go language host library declares', { timeout: 1000 }, () => {
  const cases = parseContractCases(SCOPES);
  const { errors, declared } = auditDeclarations(cases, [{ name: 'mygo', language: 'go', ...libraryTest('TestShared', 'area.shared') }]);
  assert.deepEqual(errors, []);
  assert.deepEqual([...declared.get('mygo')], ['area.shared']);
});

test('a test of the Go language sources declares a case of either Go host, and its own host counts only the cases of its scope', { timeout: 1000 }, () => {
  const cases = parseContractCases(SCOPES);
  const library = libraryTest('TestBoth', 'area.wails', 'area.pages', 'area.mygo');
  const sok = parseDeclarations(goTest('TestSok', 'area.wails'), 'go', 'packages/sok/go/tests/a_test.go');
  const { errors, declared } = auditDeclarations(cases, [
    { name: 'wailsv3', language: 'go', ...library },
    { name: 'mygo', language: 'go', tests: [...library.tests, ...sok.tests], errors: [] },
  ]);
  assert.deepEqual(errors, []);
  assert.deepEqual([...declared.get('wailsv3')].sort(), ['area.pages', 'area.wails']);
  assert.deepEqual([...declared.get('mygo')], ['area.mygo']);
});

test('a test of the Go language sources does not declare a case that no Go host has, and an adapter test declares only the cases of its host', { timeout: 1000 }, () => {
  const cases = parseContractCases(SCOPES);
  const tauri = auditDeclarations(cases, [{ name: 'mygo', language: 'go', ...libraryTest('TestTauri', 'area.tauri') }]);
  assert.deepEqual(tauri.errors, ['mygo: packages/host/go/tests/a_test.go:2 TestTauri declares area.tauri, which the specification limits to tauriv2']);
  const adapter = auditDeclarations(cases, [{ name: 'mygo', language: 'go', ...adapterTest('TestWails', 'area.wails') }]);
  assert.deepEqual(adapter.errors, ['mygo: packages/host/mygo/tests/a_test.go:2 TestWails declares area.wails, which the specification limits to wailsv3']);
});

test('the audit of the host mygo fails a case of the scope wailsv3, mygo only that no test of its runs passed', { timeout: 1000 }, () => {
  const section = `\n## Contract cases\n\n| Case | Behavior | Scope |\n| --- | --- | --- |\n| \`area.go\` | Each Go host does this. | wailsv3, mygo only: a reason |\n\n## Next\n`;
  const cases = parseContractCases(section);
  const parsed = libraryTest('TestGo', 'area.go');
  const host = (status) => ({ name: 'mygo', language: 'go', ...parsed, items: [], runs: [owners('packages/host/go/tests', [['TestGo', status], ['TestOther', 'pass']])] });
  assert.deepEqual(auditHostContract(cases, [host('pass')], { selectedHosts: ['mygo'] }).errors, []);
  assert.deepEqual(auditHostContract(cases, [host('fail')], { selectedHosts: ['mygo'] }).errors, [
    'mygo: packages/host/go/tests/a_test.go:2 TestGo (area.go) reported fail',
    'mygo runs no passing test for contract case area.go',
  ]);
});

test('a declaration that is not attached to a test function is reported', () => {
  const go = '// contract: area.shared\nvar fixture = 1\n\n// contract: area.shared\nfunc TestShared(t *testing.T) {}\n';
  assert.deepEqual(parseDeclarations(go, 'go', 'a_test.go').errors, ['a_test.go:1 contract declaration is not attached to a test function']);
  const rust = '// contract: area.shared\nfn helper() {}\n';
  assert.deepEqual(parseDeclarations(rust, 'rust', 'a.rs').errors, ['a.rs:1 contract declaration is not attached to a test function']);
  assert.deepEqual(parseDeclarations('// contract:\n#[test]\nfn t() {}\n', 'rust', 'b.rs').errors, ['b.rs:1 contract declaration names no case']);
});

test('rust declarations bind through attributes and match module paths in results', () => {
  const rust = '#[cfg(test)]\nmod tests {\n    // contract: area.shared\n    #[tokio::test]\n    async fn shared() {}\n}\n';
  const parsed = parseDeclarations(rust, 'rust', 'src/a.rs');
  assert.deepEqual(parsed.errors, []);
  assert.deepEqual(parsed.tests.map((item) => [item.name, item.cases]), [['shared', ['area.shared']]]);
  const { errors } = auditHostContract(parseContractCases(SPEC), hosts({ rust, rustRuns: [owners('.', [['a::tests::shared', 'pass']])] }));
  assert.deepEqual(errors, []);
});

test('Rust declarations follow compiler-listed tests and reject ambiguous crate leaves', () => {
  const owner = 'packages/host/rust';
  const root = fileURLToPath(new URL('../../', import.meta.url));
  const activeFile = `${owner}/tests/surfaces_geometry_test.rs`;
  const inactiveFile = `${owner}/tests/project_data_order/project_data_order_test.rs`;
  const otherFile = `${owner}/tests/view_source_origins/view_generation_test.rs`;
  const files = [
    { file: activeFile, owner, source: '// contract: area.shared\n#[test]\nfn active() {}\n' },
    { file: inactiveFile, owner, source: '// contract: area.shared\n#[test]\nfn windows_only() {}\n' },
  ];
  const selected = selectRustDeclarations([
    { run: 'host', target: 'active', testName: 'active', owner, sourcePath: join(root, activeFile) },
  ], files);
  assert.deepEqual(selected.errors, []);
  assert.deepEqual(selected.tests.map(({ file, name }) => [file, name]), [[activeFile, 'active']]);

  const duplicate = [...files, { file: otherFile, owner, source: '// contract: area.wails-only\n#[test]\nfn active() {}\n' }];
  const ambiguous = selectRustDeclarations([
    { run: 'host', target: 'lib', testName: 'module::active', owner, sourcePath: join(root, inactiveFile) },
  ], duplicate);
  assert.deepEqual(ambiguous.tests, []);
  assert.match(ambiguous.errors[0], /has ambiguous source declaration/);

  const exact = selectRustDeclarations([
    { run: 'host', target: 'other', testName: 'module::active', owner, sourcePath: join(root, otherFile) },
  ], duplicate);
  assert.deepEqual(exact.errors, []);
  assert.deepEqual(exact.tests.map(({ file }) => file), [otherFile]);

  // A leaf that a file of another system declares too is the declaration of the file that the build of this system compiles.
  const darwinFile = `${owner}/src/platform/darwin/input_test.rs`;
  const linuxFile = `${owner}/src/platform/linux/input_test.rs`;
  const systems = [
    { file: darwinFile, owner, source: '// contract: area.shared\n#[test]\nfn refusal() {}\n' },
    { file: linuxFile, owner, source: '// contract: area.shared\n#[test]\nfn refusal() {}\n' },
  ];
  const lib = `${owner}/src/host.rs`;
  for (const [platform, file] of [['darwin', darwinFile], ['linux', linuxFile]]) {
    const compiled = selectRustDeclarations([
      { run: 'host', target: 'lib', testName: `platform::${platform}::input_test::refusal`, owner, sourcePath: join(root, lib) },
    ], systems, platform);
    assert.deepEqual(compiled.errors, []);
    assert.deepEqual(compiled.tests.map((item) => item.file), [file]);
  }
  // A module of the Windows folder that the unit tests of every system include through #[path] keeps its one declaration.
  const windowsFile = `${owner}/src/platform/windows/mouse_watch.rs`;
  const included = selectRustDeclarations([
    { run: 'host', target: 'lib', testName: 'platform::mouse_watch::tests::drag', owner, sourcePath: join(root, lib) },
  ], [{ file: windowsFile, owner, source: '// contract: area.shared\n#[test]\nfn drag() {}\n' }], 'darwin');
  assert.deepEqual(included.errors, []);
  assert.deepEqual(included.tests.map((item) => item.file), [windowsFile]);

  const missing = selectRustDeclarations([
    { run: 'host', target: 'active', testName: 'not_declared', owner, sourcePath: join(root, activeFile) },
  ], files);
  assert.deepEqual(missing.tests, []);
  assert.match(missing.errors[0], /has no source declaration/);
});

test('the case table rejects duplicate ids, invalid ids, and a limited scope without a reason', () => {
  const table = (rows) => `## Contract cases\n\n| Case | Behavior | Scope |\n| --- | --- | --- |\n${rows}\n`;
  assert.throws(() => parseContractCases(`\n${table('| `a.b` | x | all |\n| `a.b` | y | all |')}`), /defined twice/);
  assert.throws(() => parseContractCases(`\n${table('| `A.b` | x | all |')}`), /lowercase dotted/);
  assert.throws(() => parseContractCases(`\n${table('| `a.b` | x | tauriv2 only |')}`), /without a reason/);
  assert.throws(() => parseContractCases(`\n${table('| `a.b` | x | everywhere |')}`), /scope/);
  assert.throws(() => parseContractCases('# none\n'), /no "Contract cases" section/);
});


test('the checked-in English and Korean host contract tables contain unique case ids', () => {
  const english = readFileSync(new URL('../../docs/spec/host-contract.md', import.meta.url), 'utf8');
  const korean = readFileSync(new URL('../../docs/spec/host-contract.ko.md', import.meta.url), 'utf8');
  const englishCases = parseContractCases(english);
  const koreanCases = parseContractCases(korean);
  assert.deepEqual([...koreanCases.keys()].sort(), [...englishCases.keys()].sort());
});

test('every Go test function of the tests of the Go language host library and the Wails framework adapter declares a contract case that the specification defines for wailsv3', () => {
  const cases = parseContractCases(readFileSync(new URL('../../docs/spec/host-contract.md', import.meta.url), 'utf8'));
  for (const testRoot of ['packages/host/go/tests', 'packages/host/wailsv3/tests']) {
    const tests = [];
    const errors = [];
    for (const file of readdirSync(fileURLToPath(new URL(`../../${testRoot}/`, import.meta.url)), { recursive: true })) {
      if (!file.endsWith('_test.go')) continue;
      const path = `${testRoot}/${file}`;
      const parsed = parseDeclarations(readFileSync(new URL(`../../${path}`, import.meta.url), 'utf8'), 'go', path);
      tests.push(...parsed.tests);
      errors.push(...parsed.errors);
    }
    const audit = auditDeclarations(cases, [{ name: 'wailsv3', language: 'go', tests, errors }]);
    assert.ok(tests.length > 0, `no Go test function found under ${testRoot}`);
    assert.deepEqual(audit.errors, []);
  }
});

test('every contract case of each host scope has a declaring test in the current sources', () => {
  const cases = parseContractCases(readFileSync(new URL('../../docs/spec/host-contract.md', import.meta.url), 'utf8'));
  const harnessLess = harnessLessTestFiles();
  const root = fileURLToPath(new URL('../../', import.meta.url));
  const declarationsOf = (paths, language) => {
    const files = paths.map((path) => ({ file: path, source: readFileSync(join(root, path), 'utf8') }));
    // A Rust file counts on the platforms that compile it; go list has already selected the Go files of the current target.
    const platforms = language === 'rust' ? rustFilePlatforms(files) : new Map();
    const tests = [];
    const errors = [];
    for (const { file, source } of files) {
      const parsed = parseDeclarations(source, language, file, undefined, { harnessLess: harnessLess.has(file) });
      tests.push(...parsed.tests.map((test) => ({ ...test, platforms: platforms.get(file) })));
      errors.push(...parsed.errors);
    }
    return { tests, errors };
  };
  // The Go files of a host are the files that go list selects for one of its runs on the current target, as the static check reads them.
  // A run of the host-call tests of a workbench reads only those files of its package.
  const goSourcesOf = (runs) => declarationsOf([...new Set(runs.flatMap((run) => goTestSourceFilesForRun({ cwd: root, ...run, write: () => {} })
    .filter((file) => run.files === undefined || run.files.test(file))))].sort(), 'go');
  const rustSourcesOf = (roots) => declarationsOf(roots.flatMap((dir) => readdirSync(join(root, dir), { recursive: true })
    .filter((file) => file.endsWith('.rs'))
    .map((file) => `${dir}/${file}`)), 'rust');
  const wails = goSourcesOf(GO_RUNS.wailsv3());
  const mygo = goSourcesOf(GO_RUNS.mygo());
  const tauri = rustSourcesOf(['packages/host/rust/tests', 'packages/host/rust/src', 'packages/host/tauriv2/tests', 'packages/host/tauriv2/src',
    'packages/sok/rust/tests', 'packages/sok/rust/src', 'packages/watch/rust/tests', 'packages/watch/rust/src']);
  const gpuikit = rustSourcesOf(['packages/host/rust/tests', 'packages/host/rust/src', 'packages/host/gpuikit/tests', 'packages/host/gpuikit/src',
    'packages/sok/rust/tests', 'packages/sok/rust/src', 'packages/watch/rust/tests', 'packages/watch/rust/src']);
  // The host-call tests of the gpuikit workbench count on the platforms of their host.
  const workbench = WORKBENCH_HOST_CALL_TESTS.gpuikit;
  const gpuikitWorkbench = declarationsOf(readdirSync(join(root, workbench.folder)).map((file) => `${workbench.folder}/${file}`).filter((file) => workbench.file.test(file)), 'rust');
  gpuikit.tests.push(...gpuikitWorkbench.tests.map((test) => ({ ...test, platforms: workbench.platforms })));
  const { declared } = auditDeclarations(cases, [
    { name: 'wailsv3', language: 'go', ...wails },
    { name: 'tauriv2', language: 'rust', ...tauri },
    { name: 'mygo', language: 'go', ...mygo },
    { name: 'gpuikit', language: 'rust', ...gpuikit },
  ]);
  assert.deepEqual(uncoveredCases(cases, declared), []);
});

test('results are grouped by run and owner, and a name that one owner shares keeps a failure, then a pass, then a skip', () => {
  const item = (name, run, owner, testName) => ({ name, run, owner, testName });
  const items = [item('r1 p1.A', 'r1', 'p1', 'A'), item('r1 p2.A', 'r1', 'p2', 'A'), item('r1 p1.B', 'r1', 'p1', 'B'),
    item('r1 p1.C', 'r1', 'p1', 'C'), item('r1 p2.C', 'r1', 'p2', 'C'), item('r2 p1.A', 'r2', 'p1', 'A')];
  const result = (status, output = '') => ({ status, output });
  const results = new Map([
    ['r1 p1.A', result('pass')], ['r1 p2.A', result('fail')], ['r1 p1.B', result('timeout')],
    ['r1 p1.C', result('pass', '--- SKIP: C (0.00s)')], ['r1 p2.C', result('pass')], ['r2 p1.A', result('pass')],
  ]);
  const runs = groupResults(items, results);
  assert.deepEqual([...runs.get('r1').get('p1')], [['A', 'pass'], ['B', 'fail'], ['C', 'skip']]);
  assert.deepEqual([...runs.get('r1').get('p2')], [['A', 'fail'], ['C', 'pass']]);
  assert.deepEqual([...runs.get('r2').get('p1')], [['A', 'pass']]);
  const shared = groupResults([item('r3 a.X', 'r3', 'p1', 'X'), item('r3 b.X', 'r3', 'p1', 'X')],
    new Map([['r3 a.X', result('pass')], ['r3 b.X', result('fail')]]));
  assert.deepEqual([...shared.get('r3').get('p1')], [['X', 'fail']]);
});

test('a declaration takes its result only from the items of its own owner', () => {
  const host = 'packages/host/wailsv3/tests';
  const sok = 'packages/sok/go/tests';
  const body = 'package tests\n\n// contract: area.shared\nfunc TestShared(t *testing.T) {}\n';
  const tests = [...parseDeclarations(body, 'go', `${host}/a_test.go`).tests, ...parseDeclarations(body, 'go', `${sok}/a_test.go`).tests];
  const wails = { name: 'wailsv3', language: 'go', tests, errors: [], items: [], runs: [owners(host, [['TestShared', 'pass']])] };
  const [, tauri, mygo, gpuikit] = hosts({ go: body });
  const { errors } = auditHostContract(parseContractCases(ONE_CASE), [wails, tauri, mygo, gpuikit]);
  assert.deepEqual(errors, [`wailsv3: ${sok}/a_test.go:4 TestShared (area.shared) did not run`]);
});

test('owners of one run do not merge: a failing owner reports its own declaration as fail', () => {
  const host = 'packages/host/wailsv3/tests';
  const sok = 'packages/sok/go/tests';
  const body = 'package tests\n\n// contract: area.shared\nfunc TestShared(t *testing.T) {}\n';
  const tests = [...parseDeclarations(body, 'go', `${host}/a_test.go`).tests, ...parseDeclarations(body, 'go', `${sok}/a_test.go`).tests];
  const runs = [new Map([[host, new Map([['TestShared', 'pass']])], [sok, new Map([['TestShared', 'fail']])]])];
  const wails = { name: 'wailsv3', language: 'go', tests, errors: [], items: [], runs };
  const [, tauri, mygo, gpuikit] = hosts({ go: body });
  const { errors } = auditHostContract(parseContractCases(ONE_CASE), [wails, tauri, mygo, gpuikit]);
  assert.deepEqual(errors, [`wailsv3: ${sok}/a_test.go:4 TestShared (area.shared) reported fail`]);
});

test('two Rust tests with one leaf name in one crate and one run fail the audit', () => {
  const [wails, tauri] = hosts();
  const item = (owner, target, testName) => ({ name: `tauriv2-tests ${target}::${testName}`, run: 'tauriv2-tests', owner, target, testName });
  const duplicated = { ...tauri, items: [item('packages/host/tauriv2', 'a', 'shared'), item('packages/host/tauriv2', 'b', 'tests::shared')] };
  const { errors } = auditHostContract(parseContractCases(SPEC), [wails, duplicated]);
  assert.ok(errors.some((error) => error.includes('duplicate leaf shared')), errors.join('\n'));
  const apart = { ...tauri, items: [item('packages/host/tauriv2', 'a', 'shared'), item('packages/sok/rust', 'b', 'shared')] };
  const other = auditHostContract(parseContractCases(SPEC), [wails, apart]);
  assert.deepEqual(other.errors.filter((error) => error.includes('duplicate leaf')), []);
});

test('a contract declaration accepts only test and feature attributes', () => {
  const allowed = '// contract: area.shared\n#[cfg(feature = "diagnostics")]\n#[test]\nfn shared() {}\n\n// contract: area.shared\n#[cfg(not(feature = "diagnostics"))]\n#[test]\nfn other() {}\n';
  const parsed = parseDeclarations(allowed, 'rust', 'a.rs');
  assert.deepEqual(parsed.errors, []);
  assert.deepEqual(parsed.tests.map((item) => item.name), ['shared', 'other']);
  assert.deepEqual(parseDeclarations('#[should_panic]\n#[test]\nfn plain() {}\n', 'rust', 'a.rs').errors, []);
  assert.deepEqual(parseDeclarations('// contract: area.shared\n#[should_panic]\n#[test]\nfn shared() {}\n', 'rust', 'a.rs').errors,
    ['a.rs:2 attribute #[should_panic] is not allowed on a contract test']);
  assert.deepEqual(parseDeclarations('#[ignore]\n// contract: area.shared\n#[test]\nfn shared() {}\n', 'rust', 'a.rs').errors,
    ['a.rs:1 attribute #[ignore] is not allowed on a contract test']);
});

test('the static audit fails a marker that names an undefined case, a case outside its scope, or no case, without running tests', () => {
  const cases = parseContractCases(SPEC);
  const undefinedCase = parseDeclarations('// contract: area.missing\n#[test]\nfn shared() {}\n', 'rust', 'tauri_test.rs');
  const outsideScope = parseDeclarations('// contract: area.wails-only\n#[test]\nfn shared() {}\n', 'rust', 'tauri_test.rs');
  const noCase = parseDeclarations('// contract:\n#[test]\nfn shared() {}\n', 'rust', 'tauri_test.rs');
  const undefinedErrors = auditDeclarations(cases, [staticHost('tauriv2', 'rust', undefinedCase)]).errors;
  assert.ok(undefinedErrors.some((error) => error.includes('declares undefined contract case area.missing')), undefinedErrors.join('\n'));
  const scopeErrors = auditDeclarations(cases, [staticHost('tauriv2', 'rust', outsideScope)]).errors;
  assert.ok(scopeErrors.some((error) => error.includes('declares area.wails-only, which the specification limits to wailsv3')), scopeErrors.join('\n'));
  const emptyErrors = auditDeclarations(cases, [staticHost('tauriv2', 'rust', noCase)]).errors;
  assert.ok(emptyErrors.some((error) => error.includes('declares no contract case')), emptyErrors.join('\n'));
});

test('the static audit reports a Rust leaf name that two listed tests of one crate share in one run, without running tests', () => {
  const cases = parseContractCases(SPEC);
  const tauri = parseDeclarations('// contract: area.shared\n#[test]\nfn shared() {}\n', 'rust', 'tauri_test.rs');
  const item = (target) => ({ name: `tauriv2-tests ${target}::shared`, run: 'tauriv2-tests', owner: 'packages/host/rust', target, testName: 'shared' });
  const { errors } = auditDeclarations(cases, [{ ...staticHost('tauriv2', 'rust', tauri), items: [item('a_test'), item('b_test')] }]);
  assert.deepEqual(errors, ['tauriv2: duplicate leaf shared in packages/host/rust of run tauriv2-tests: a_test::shared, b_test::shared']);
});

test('the static audit reports each case of a host scope that no test declares', () => {
  const cases = parseContractCases(SPEC);
  const wails = parseDeclarations(GO, 'go', `${GO_OWNER}/wails_test.go`);
  const tauri = parseDeclarations('// contract: area.shared\n#[test]\nfn shared() {}\n', 'rust', 'tauri_test.rs');
  const mygo = parseDeclarations(MYGO, 'go', `${MYGO_OWNER}/mygo_test.go`);
  const { declared } = auditDeclarations(cases, [staticHost('wailsv3', 'go', wails), staticHost('tauriv2', 'rust', tauri), staticHost('mygo', 'go', mygo), staticHost('gpuikit', 'rust', tauri)]);
  assert.deepEqual(uncoveredCases(cases, declared), []);
  const missing = parseDeclarations('// contract: area.shared\n#[test]\nfn shared() {}\n', 'rust', 'tauri_test.rs');
  const partial = auditDeclarations(cases, [staticHost('wailsv3', 'go', parseDeclarations('package tests\n', 'go', 'w_test.go')), staticHost('tauriv2', 'rust', missing), staticHost('mygo', 'go', mygo), staticHost('gpuikit', 'rust', missing)]);
  assert.deepEqual(uncoveredCases(cases, partial.declared), ['wailsv3 declares no test for contract case area.shared', 'wailsv3 declares no test for contract case area.wails-only']);
});


test('the macOS static inventory excludes Windows-only Go tests', () => {
  const root = fileURLToPath(new URL('../../', import.meta.url));
  const files = goTestSourceFilesForRun({
    cwd: root,
    patterns: ['./packages/sok/go/...'],
    id: 'macOS Wails sok source inventory',
    // The inventory of the macOS target, whatever system lists it.
    env: { ...process.env, GOOS: 'darwin', GOARCH: 'arm64' },
  });
  assert.ok(files.includes('packages/sok/go/tests/platform/darwin/private_files_test.go'));
  assert.ok(!files.includes('packages/sok/go/tests/platform/linux/process_wait_test.go'));
  assert.ok(!files.includes('packages/sok/go/tests/platform/windows/private_files_test.go'));
  assert.ok(!files.includes('packages/sok/go/tests/platform/windows/process_wait_test.go'));
});

test('Go test source inventory follows target and tag selection and reports list errors', (t) => {
  const root = mkdtempSync(join(tmpdir(), 'host-contract-go-inventory-'));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  writeFileSync(join(root, 'go.mod'), 'module fixture.local/contract\n\ngo 1.23.0\n');
  writeFileSync(join(root, 'fixture.go'), 'package fixture\n');
  writeFileSync(join(root, 'external_test.go'), 'package fixture_test\nimport ("testing"; fixture "fixture.local/contract")\nfunc TestExternal(t *testing.T) { _ = fixture.Exported }\n');
  writeFileSync(join(root, 'fixture.go'), 'package fixture\n\nconst Exported = true\n');
  const files = {
    common_test: 'package fixture\nimport "testing"\nfunc TestCommon(t *testing.T) {}\n',
    darwin_test: '//go:build darwin\n\npackage fixture\nimport "testing"\nfunc TestDarwin(t *testing.T) {}\n',
    linux_test: '//go:build linux\n\npackage fixture\nimport "testing"\nfunc TestLinux(t *testing.T) {}\n',
    windows_test: '//go:build windows\n\npackage fixture\nimport "testing"\nfunc TestWindows(t *testing.T) {}\n',
    diagnostics_test: '//go:build diagnostics\n\npackage fixture\nimport "testing"\nfunc TestDiagnostics(t *testing.T) {}\n',
    dev_test: '//go:build dev\n\npackage fixture\nimport "testing"\nfunc TestDev(t *testing.T) {}\n',
  };
  for (const [name, contents] of Object.entries(files)) writeFileSync(join(root, `${name}.go`), contents);
  const list = (goos, tags, patterns = ['./...']) => goTestSourceFilesForRun({
    cwd: root,
    patterns,
    tags,
    id: `fixture-${goos}-${tags || 'default'}`,
    env: { ...process.env, GOOS: goos, GOARCH: 'amd64', GO111MODULE: 'on', GOWORK: 'off' },
  });
  const common = ['common_test.go', 'external_test.go'];
  assert.deepEqual(list('darwin'), ['common_test.go', 'darwin_test.go', 'external_test.go']);
  assert.deepEqual(list('windows'), ['common_test.go', 'external_test.go', 'windows_test.go']);
  assert.deepEqual(list('linux'), ['common_test.go', 'external_test.go', 'linux_test.go']);
  assert.deepEqual(list('darwin', 'diagnostics'), ['common_test.go', 'darwin_test.go', 'diagnostics_test.go', 'external_test.go']);
  assert.deepEqual(list('windows', 'diagnostics dev'), ['common_test.go', 'dev_test.go', 'diagnostics_test.go', 'external_test.go', 'windows_test.go']);
  assert.throws(() => list('darwin', undefined, ['./missing-package']), /go list test-source inventory failed.*fixture-darwin-default/);
});

test('Go recursive inventory includes nested packages and preserves commas in test filenames', (t) => {
  const root = mkdtempSync(join(tmpdir(), 'host-contract-go-recursive-'));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  writeFileSync(join(root, 'go.mod'), 'module fixture.local/recursive\n\ngo 1.23.0\n');
  writeFileSync(join(root, 'fixture.go'), 'package fixture\n');
  writeFileSync(join(root, 'common_test.go'), 'package fixture\nimport "testing"\nfunc TestCommon(t *testing.T) {}\n');
  writeFileSync(join(root, 'comma,name_test.go'), 'package fixture\nimport "testing"\nfunc TestComma(t *testing.T) {}\n');
  mkdirSync(join(root, 'child'));
  writeFileSync(join(root, 'child', 'child.go'), 'package child\n');
  writeFileSync(join(root, 'child', 'child_test.go'), 'package child\nimport "testing"\nfunc TestChild(t *testing.T) {}\n');
  const files = goTestSourceFilesForRun({
    cwd: root,
    patterns: ['./...'],
    env: { ...process.env, GOOS: 'darwin', GOARCH: 'arm64', GO111MODULE: 'on', GOWORK: 'off' },
  });
  assert.deepEqual(files, ['child/child_test.go', 'comma,name_test.go', 'common_test.go']);
});

test('Go source inventory rejects a successful list command with no packages', (t) => {
  const root = mkdtempSync(join(tmpdir(), 'host-contract-go-empty-'));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  writeFileSync(join(root, 'go.mod'), 'module fixture.local/empty\n\ngo 1.23.0\n');
  mkdirSync(join(root, 'testdata'));
  writeFileSync(join(root, 'testdata', 'ignored.go'), 'package ignored\n');
  assert.throws(() => goTestSourceFilesForRun({
    cwd: root,
    patterns: ['./...'],
    env: { ...process.env, GOOS: 'darwin', GOARCH: 'arm64', GO111MODULE: 'on', GOWORK: 'off' },
  }), /go list test-source inventory failed.*found no packages/);
});

test('Go source inventory reports and bounds a go list process that outlives its limit', () => {
  // The real go command lists the tracked fixture module; one millisecond ends before the process of go can answer.
  const output = [];
  assert.throws(() => goTestSourceFilesForRun({
    cwd: fileURLToPath(new URL('./fixtures/repeat-go/', import.meta.url)),
    patterns: ['./plain'],
    timeoutMs: 1,
    write: (line) => output.push(line),
    env: { ...process.env, GOOS: 'darwin', GOARCH: 'arm64', GOWORK: 'off' },
  }), /go list test-source inventory failed.*timed out/);
  assert.match(output[0], /^RUN  go list test-source inventory/);
  assert.match(output[1], /^FAIL go list test-source inventory.*after \d+\.\d+s:/);
});

test('a run removes its build folder', () => {
  const temporary = mkdtempSync(join(tmpdir(), 'host-contract-folder-'));
  try {
    const script = fileURLToPath(new URL('../test-hosts.mjs', import.meta.url));
    const run = spawnSync(process.execPath, [script, '--host', 'tauriv2', '--run', 'no-run-has-this-id', '--only', 'none'], {
      env: { ...process.env, TMPDIR: temporary },
      encoding: 'utf8',
    });
    assert.match(run.stderr, /no test name contains/);
    assert.deepEqual(readdirSync(temporary), []);
  } finally {
    rmSync(temporary, { recursive: true, force: true });
  }
});

test('a function with a contract declaration is a test of a Rust target without the test harness and of no other target', () => {
  const source = '// contract: area.shared\nfn shared() -> Result<(), String> {\n    Ok(())\n}\n\nfn main() {}\n';
  const harnessLess = parseDeclarations(source, 'rust', 'tests/main_thread_test.rs', '.', { harnessLess: true });
  assert.deepEqual(harnessLess.errors, []);
  assert.deepEqual(harnessLess.tests.map((test) => [test.name, test.cases]), [['shared', ['area.shared']]]);
  assert.deepEqual(parseDeclarations(source, 'rust', 'tests/a_test.rs', '.').errors,
    ['tests/a_test.rs:1 contract declaration is not attached to a test function']);
});

test('the test targets without the test harness are read from the manifests of the Rust crates', () => {
  const root = mkdtempSync(join(tmpdir(), 'harness-less-'));
  try {
    mkdirSync(join(root, 'crate'));
    writeFileSync(join(root, 'crate', 'Cargo.toml'), '[package]\nname = "crate"\n\n[[test]]\nname = "with_harness_test"\n\n[[test]]\nname = "main_thread_test"\nharness = false\n\n[[test]]\nname = "placed"\npath = "checks/placed.rs"\nharness = false\n');
    mkdirSync(join(root, 'crate', 'tests'));
    mkdirSync(join(root, 'crate', 'checks'));
    writeFileSync(join(root, 'crate', 'tests', 'main_thread_test.rs'), 'fn main() {}\n');
    writeFileSync(join(root, 'crate', 'checks', 'placed.rs'), 'fn main() {}\n');
    assert.deepEqual([...harnessLessTestFiles(root, ['crate'])], ['crate/tests/main_thread_test.rs', 'crate/checks/placed.rs']);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
  assert.ok(harnessLessTestFiles().has('packages/host/rust/tests/page_start_main_thread_test.rs'));
});

test('the modules that a target without the test harness names by path are sources of that target', () => {
  const root = mkdtempSync(join(tmpdir(), 'harness-less-'));
  try {
    mkdirSync(join(root, 'crate', 'tests', 'support', 'platform', 'darwin'), { recursive: true });
    writeFileSync(join(root, 'crate', 'Cargo.toml'), '[package]\nname = "crate"\n\n[[test]]\nname = "view_test"\nharness = false\n');
    writeFileSync(join(root, 'crate', 'tests', 'view_test.rs'), '#[path = "support/main_thread.rs"]\nmod main_thread;\n\n#[path = "support/platform/darwin/view.rs"]\nmod system;\n\nfn main() {\n    system::main();\n}\n');
    assert.deepEqual([...harnessLessTestFiles(root, ['crate'])],
      ['crate/tests/view_test.rs', 'crate/tests/support/main_thread.rs', 'crate/tests/support/platform/darwin/view.rs']);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
  assert.ok(harnessLessTestFiles().has('packages/host/rust/tests/support/platform/darwin/view_binary.rs'));
});

test('the modules that a target without the test harness imports from a support crate are sources of that target', () => {
  const root = mkdtempSync(join(tmpdir(), 'harness-less-'));
  try {
    mkdirSync(join(root, 'crate', 'tests'), { recursive: true });
    mkdirSync(join(root, 'support', 'src', 'platform'), { recursive: true });
    writeFileSync(join(root, 'Cargo.toml'), '[workspace]\nmembers = ["crate", "support"]\n\n[workspace.dependencies]\nsoksak-test-support = { path = "support" }\n');
    writeFileSync(join(root, 'crate', 'Cargo.toml'), '[package]\nname = "crate"\n\n[dev-dependencies]\nsoksak-test-support = { workspace = true }\n\n[[test]]\nname = "view_test"\nharness = false\n');
    writeFileSync(join(root, 'crate', 'tests', 'view_test.rs'), 'use soksak_test_support::main_thread;\nuse soksak_test_support::system;\nuse soksak_test_support::endpoint;\n\nfn main() {\n    system::main();\n}\n');
    writeFileSync(join(root, 'support', 'Cargo.toml'), '[package]\nname = "soksak-test-support"\n');
    writeFileSync(join(root, 'support', 'src', 'lib.rs'), 'pub mod main_thread;\n#[path = "platform/view.rs"]\npub mod system;\n#[path = "platform/view.rs"]\npub mod view;\npub use view as endpoint;\n');
    writeFileSync(join(root, 'support', 'src', 'main_thread.rs'), 'pub fn start() {}\n');
    writeFileSync(join(root, 'support', 'src', 'platform', 'view.rs'), 'pub fn main() {}\n');
    assert.deepEqual([...harnessLessTestFiles(root, ['crate'])],
      ['crate/tests/view_test.rs', 'support/src/main_thread.rs', 'support/src/platform/view.rs']);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test('a case with the scope e2e only needs its window check file to declare it', { timeout: 1000 }, () => {
  const section = (rows) => `\n## Contract cases\n\n| Case | Behavior | Scope |\n| --- | --- | --- |\n${rows}\n`;
  const cases = parseContractCases(section('| `a.b` | x | e2e only: e2e/a.test.mjs: the recorder needs a display |'));
  assert.deepEqual(cases.get('a.b').hosts, []);
  assert.equal(cases.get('a.b').e2e, 'e2e/a.test.mjs');
  assert.deepEqual(e2eDeclarationErrors(cases, () => '// contract: c.d, a.b\nimport x'), []);
  assert.deepEqual(e2eDeclarationErrors(cases, () => '// contract: c.d\n'), ['e2e/a.test.mjs declares no contract case a.b']);
  assert.deepEqual(e2eDeclarationErrors(cases, () => null), ['contract case a.b names the window check e2e/a.test.mjs, which does not exist']);
});

// F1136: gpuikit is the fourth host. Like the two Go hosts, the two Rust hosts run the Rust language host library and the Rust sok, so
// a test of those sources declares a case of either Rust host, and each Rust host counts only the cases of its own scope.
const rustTest = (name, ...ids) => `// contract: ${ids.join(', ')}\n#[test]\nfn ${name}() {}\n`;
const rustLibraryTest = (name, ...ids) => parseDeclarations(rustTest(name, ...ids), 'rust', 'packages/host/rust/tests/a_test.rs', 'packages/host/rust');
const gpuikitAdapterTest = (name, ...ids) => parseDeclarations(rustTest(name, ...ids), 'rust', 'packages/host/gpuikit/tests/a_test.rs', 'packages/host/gpuikit');

test('a test of the Rust language sources declares a case of either Rust host, and its own host counts only the cases of its scope (F1136)', { timeout: 1000 }, () => {
  const cases = parseContractCases(SCOPES);
  const { errors, declared } = auditDeclarations(cases, [{ name: 'gpuikit', language: 'rust', ...rustLibraryTest('both', 'area.tauri', 'area.shared') }]);
  assert.deepEqual(errors, []);
  assert.deepEqual([...declared.get('gpuikit')], ['area.shared']);
  const adapter = auditDeclarations(cases, [{ name: 'gpuikit', language: 'rust', ...gpuikitAdapterTest('tauri', 'area.tauri') }]);
  assert.deepEqual(adapter.errors, ['gpuikit: packages/host/gpuikit/tests/a_test.rs:3 tauri declares area.tauri, which the specification limits to tauriv2']);
});

test('the Rust runs name their hosts: the library and sok runs serve tauriv2 and gpuikit, and each adapter run serves its own host (F1136)', { timeout: 1000 }, () => {
  const byHost = (host) => RUST_RUNS.filter((run) => run.hosts.includes(host)).map((run) => run.packageName);
  assert.ok(RUST_RUNS.every((run) => Array.isArray(run.hosts) && run.hosts.length > 0), 'every Rust run names its hosts');
  assert.ok(byHost('gpuikit').includes('soksak-host-gpuikit'));
  assert.ok(!byHost('gpuikit').includes('soksak-host-tauriv2'));
  assert.ok(!byHost('tauriv2').includes('soksak-host-gpuikit'));
  for (const shared of ['soksak-host', 'soksak-sok']) {
    assert.ok(byHost('tauriv2').includes(shared) && byHost('gpuikit').includes(shared), `${shared} serves both Rust hosts`);
  }
});

const STATIC_SPEC = `
## Contract cases

| Case | Behavior | Scope |
| --- | --- | --- |
| \`area.shared\` | Every host does this. | all |
| \`area.wails\` | Only Wails does this. | wailsv3 only: the framework owns it |
| \`area.mygo\` | Only mygo does this. | mygo only: the framework owns it |
| \`area.tauri\` | Only Tauri does this. | tauriv2 only: the framework owns it |
| \`area.gpuikit\` | Only gpuikit does this. | gpuikit only: the framework owns it |
`;

/**
 * Writes a repository of the static check into `root`: a Go module whose library, adapter and sok folders each hold one test, the
 * four Rust crates of the hosts, each with one test in its tests folder, and the host-call tests of the mygo and gpuikit workbenches,
 * each with one test that declares no case. `sources` replaces the source of a test by its path.
 */
function writeStaticRepository(root, sources = {}) {
  const goTest = (name, id) => `package tests\n\nimport "testing"\n\n// contract: ${id}\nfunc ${name}(t *testing.T) {}\n`;
  const rustTest = (name, id) => `// contract: ${id}\n#[test]\nfn ${name}() {}\n`;
  const files = {
    'go.mod': 'module fixture.local/static\n\ngo 1.23.0\n',
    'packages/host/go/tests/library_test.go': goTest('TestLibrary', 'area.shared'),
    'packages/host/wailsv3/tests/wails_test.go': goTest('TestWails', 'area.wails'),
    'packages/host/mygo/tests/mygo_test.go': goTest('TestMygo', 'area.mygo'),
    'packages/sok/go/tests/sok_test.go': goTest('TestSok', 'area.shared'),
    'packages/host/rust/Cargo.toml': '[package]\nname = "soksak-host"\n',
    'packages/host/rust/src/lib.rs': '',
    'packages/host/rust/tests/library_test.rs': rustTest('library', 'area.shared'),
    'packages/host/tauriv2/Cargo.toml': '[package]\nname = "soksak-host-tauriv2"\n',
    'packages/host/tauriv2/src/lib.rs': '',
    'packages/host/tauriv2/tests/tauri_test.rs': rustTest('tauri', 'area.tauri'),
    'packages/host/gpuikit/Cargo.toml': '[package]\nname = "soksak-host-gpuikit"\n',
    'packages/host/gpuikit/src/lib.rs': '',
    'packages/host/gpuikit/tests/gpuikit_test.rs': rustTest('gpuikit', 'area.gpuikit'),
    'packages/sok/rust/Cargo.toml': '[package]\nname = "soksak-sok"\n',
    'packages/watch/rust/Cargo.toml': '[package]\nname = "soksak-watch"\n',
    'packages/watch/rust/src/watch.rs': '',
    // The file watch libraries hold no test, so the counts of the hosts stay those of the other folders.
    'packages/watch/rust/tests/README': '',
    'packages/watch/go/src/watch.go': 'package watch\n',
    'packages/watch/go/tests/watch_test.go': 'package tests\n',
    'packages/sok/rust/src/lib.rs': '',
    'packages/sok/rust/tests/sok_test.rs': rustTest('sok', 'area.shared'),
    // The host-call tests of the workbenches, whose tests without a declaration are no contract tests.
    'packages/workbench-mygo/src/host_calls_table_test.go': 'package workbench\n\nimport "testing"\n\nfunc TestTable(t *testing.T) {}\n',
    'packages/workbench-gpuikit/Cargo.toml': '[package]\nname = "soksak-workbench-gpuikit"\n',
    'packages/workbench-gpuikit/src/lib.rs': '',
    'packages/workbench-gpuikit/tests/host_calls_test.rs': '#[test]\nfn table() {}\n',
    ...sources,
  };
  for (const [path, contents] of Object.entries(files)) {
    mkdirSync(join(root, path, '..'), { recursive: true });
    writeFileSync(join(root, path), contents);
  }
}

/** Runs the static check on the repository `root` with a CARGO that is no executable file, so a start of cargo fails the check. */
function runStaticCheck(root, platform = undefined) {
  const saved = process.env.CARGO;
  process.env.CARGO = join(root, 'no-cargo-for-static-check');
  let output = '';
  let errors = '';
  try {
    const status = staticCheck(parseContractCases(STATIC_SPEC), (line) => { output += line; }, { root, platform, writeError: (text) => { errors += text; } });
    return { status, output, errors };
  } finally {
    if (saved === undefined) delete process.env.CARGO;
    else process.env.CARGO = saved;
  }
}

test('the static check lists the declared contract cases of every host without building a Rust target', { timeout: 60000 }, (t) => {
  const root = mkdtempSync(join(tmpdir(), 'host-contract-static-'));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  writeStaticRepository(root);
  assert.deepEqual(runStaticCheck(root), {
    status: 0,
    output: ['wailsv3: 2 of 2 contract cases declared; 3 tests', 'tauriv2: 2 of 2 contract cases declared; 3 tests',
      'mygo: 2 of 2 contract cases declared; 3 tests', 'gpuikit: 2 of 2 contract cases declared; 3 tests',
      'Host contract declarations passed: 5 contract cases', ''].join('\n'),
    errors: '',
  });
});

test('the static check fails with each test that declares no contract case and each case of a host that no test declares', { timeout: 60000 }, (t) => {
  const root = mkdtempSync(join(tmpdir(), 'host-contract-static-'));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  writeStaticRepository(root, {
    'packages/host/wailsv3/tests/wails_test.go': 'package tests\n\nimport "testing"\n\nfunc TestWails(t *testing.T) {}\n',
    'packages/sok/rust/tests/sok_test.rs': '// contract: area.shared\n#[test]\nfn sok() {}\n\n#[test]\nfn undeclared() {}\n',
  });
  assert.deepEqual(runStaticCheck(root), {
    status: 1,
    output: ['wailsv3: 1 of 2 contract cases declared; 3 tests', 'tauriv2: 2 of 2 contract cases declared; 4 tests',
      'mygo: 2 of 2 contract cases declared; 3 tests', 'gpuikit: 2 of 2 contract cases declared; 4 tests', ''].join('\n'),
    errors: ['Host contract declarations failed: 4 issue(s)',
      '- wailsv3: packages/host/wailsv3/tests/wails_test.go:5 TestWails declares no contract case',
      '- tauriv2: packages/sok/rust/tests/sok_test.rs:6 undeclared declares no contract case',
      '- gpuikit: packages/sok/rust/tests/sok_test.rs:6 undeclared declares no contract case',
      '- wailsv3 declares no test for contract case area.wails', ''].join('\n'),
  });
});

test('the static check counts a Rust test of a folder platform/<os>/ only on <os>, and a module that a test build admits on the platforms of its declaring file', { timeout: 60000 }, (t) => {
  const root = mkdtempSync(join(tmpdir(), 'host-contract-static-'));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  writeStaticRepository(root, {
    'packages/host/tauriv2/tests/tauri_test.rs': '',
    'packages/host/tauriv2/tests/platform/darwin/tauri_test.rs': '// contract: area.tauri\n#[test]\nfn tauri() {}\n',
    'packages/host/gpuikit/tests/gpuikit_test.rs': '',
    'packages/host/gpuikit/src/platform/platform.rs': '#[cfg(any(windows, test))]\n#[path = "windows/pure.rs"]\nmod pure;\n',
    'packages/host/gpuikit/src/platform/windows/pure.rs': '#[cfg(test)]\n#[path = "pure_test.rs"]\nmod tests;\n',
    'packages/host/gpuikit/src/platform/windows/pure_test.rs': '// contract: area.gpuikit\n#[test]\nfn pure() {}\n',
  });
  const counts = (tauri) => ['wailsv3: 2 of 2 contract cases declared; 3 tests', `tauriv2: ${tauri} of 2 contract cases declared; 3 tests`,
    'mygo: 2 of 2 contract cases declared; 3 tests', 'gpuikit: 2 of 2 contract cases declared; 3 tests'];
  assert.deepEqual(runStaticCheck(root, 'darwin'), {
    status: 0, output: [...counts(2), 'Host contract declarations passed: 5 contract cases', ''].join('\n'), errors: '',
  });
  for (const platform of ['linux', 'windows']) {
    assert.deepEqual(runStaticCheck(root, platform), {
      status: 1, output: [...counts(1), ''].join('\n'),
      errors: ['Host contract declarations failed: 1 issue(s)', '- tauriv2 declares no test for contract case area.tauri', ''].join('\n'),
    }, platform);
  }
});

// The mygo and gpuikit workbenches serve the host calls of a window without a main page (F1798-432).
test('the static check counts the declared host-call tests of the mygo workbench, and of the gpuikit workbench on Linux only, and reads no other test of a workbench', { timeout: 60000 }, (t) => {
  const root = mkdtempSync(join(tmpdir(), 'host-contract-static-'));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  writeStaticRepository(root, {
    'packages/host/mygo/tests/mygo_test.go': 'package tests\n',
    'packages/workbench-mygo/src/host_calls_table_test.go': 'package workbench\n\nimport "testing"\n\n// contract: area.mygo\nfunc TestHostCall(t *testing.T) {}\n\nfunc TestTable(t *testing.T) {}\n',
    'packages/workbench-mygo/src/layout_test.go': 'package workbench\n\nimport "testing"\n\n// contract: area.layout\nfunc TestLayout(t *testing.T) {}\n',
    'packages/host/gpuikit/tests/gpuikit_test.rs': '',
    'packages/workbench-gpuikit/tests/host_calls_test.rs': '// contract: area.gpuikit\n#[test]\nfn host_call() {}\n\n#[test]\nfn table() {}\n',
    'packages/workbench-gpuikit/tests/layout_test.rs': '// contract: area.layout\n#[test]\nfn layout() {}\n',
  });
  const counts = (gpuikit) => ['wailsv3: 2 of 2 contract cases declared; 3 tests', 'tauriv2: 2 of 2 contract cases declared; 3 tests',
    'mygo: 2 of 2 contract cases declared; 3 tests', `gpuikit: ${gpuikit} of 2 contract cases declared; 3 tests`];
  assert.deepEqual(runStaticCheck(root, 'linux'), {
    status: 0, output: [...counts(2), 'Host contract declarations passed: 5 contract cases', ''].join('\n'), errors: '',
  });
  assert.deepEqual(runStaticCheck(root, 'darwin'), {
    status: 1, output: [...counts(1), ''].join('\n'),
    errors: ['Host contract declarations failed: 1 issue(s)', '- gpuikit declares no test for contract case area.gpuikit', ''].join('\n'),
  });
});

test('the static check fails a host-call test of a workbench that declares a case of no host contract or of another host', { timeout: 60000 }, (t) => {
  const root = mkdtempSync(join(tmpdir(), 'host-contract-static-'));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  writeStaticRepository(root, {
    'packages/workbench-mygo/src/host_calls_table_test.go': 'package workbench\n\nimport "testing"\n\n// contract: area.layout\nfunc TestHostCall(t *testing.T) {}\n',
    'packages/workbench-gpuikit/tests/host_calls_test.rs': '// contract: area.tauri\n#[test]\nfn host_call() {}\n',
  });
  const { status, errors } = runStaticCheck(root, 'linux');
  assert.equal(status, 1);
  assert.deepEqual(errors.split('\n').filter((line) => line.startsWith('- ')), [
    '- mygo: packages/workbench-mygo/src/host_calls_table_test.go:6 TestHostCall declares undefined contract case area.layout',
    '- gpuikit: packages/workbench-gpuikit/tests/host_calls_test.rs:3 host_call declares area.tauri, which the specification limits to tauriv2',
  ]);
});

test('the platforms of a Rust source follow its folder platform/<os>/ and the cfg of the #[path] module that declares it, and a folder that names no platform fails', { timeout: 1000 }, () => {
  const platforms = rustFilePlatforms([
    { file: 'src/platform/platform.rs', source: '#[cfg(target_os = "linux")]\n#[path = "linux/linux.rs"]\nmod linux;\n\n#[cfg(any(windows, test))]\n#[path = "windows/show.rs"]\npub(crate) mod show;\n' },
    { file: 'src/platform/linux/linux.rs', source: '#[cfg(test)]\n#[path = "linux_test.rs"]\nmod tests;\n' },
    { file: 'src/platform/linux/linux_test.rs', source: '' },
    { file: 'src/platform/windows/show.rs', source: '#[cfg(test)]\n#[path = "show_test.rs"]\nmod tests;\n' },
    { file: 'src/platform/windows/show_test.rs', source: '' },
    { file: 'src/platform/windows/window_test.rs', source: '' },
  ]);
  assert.deepEqual(Object.fromEntries(platforms), {
    'src/platform/platform.rs': ['darwin', 'linux', 'windows'],
    'src/platform/linux/linux.rs': ['linux'],
    'src/platform/linux/linux_test.rs': ['linux'],
    'src/platform/windows/show.rs': ['darwin', 'linux', 'windows'],
    'src/platform/windows/show_test.rs': ['darwin', 'linux', 'windows'],
    'src/platform/windows/window_test.rs': ['windows'],
  });
  // A file that the modules of two platforms both include, as the Windows bindings of the GPUI adapter include those of macOS,
  // compiles on both, whichever includer comes first.
  for (const order of [['darwin', 'windows'], ['windows', 'darwin']]) {
    const shared = rustFilePlatforms([
      ...order.map((os) => ({ file: `src/platform/${os}/${os}.rs`, source: '#[path = "../darwin/bindings.rs"]\nmod bindings;\n' })),
      { file: 'src/platform/darwin/bindings.rs', source: '#[cfg(test)]\n#[path = "../../../tests/platform/darwin/bindings_test.rs"]\nmod bindings_test;\n' },
      { file: 'tests/platform/darwin/bindings_test.rs', source: '' },
    ]);
    assert.deepEqual(shared.get('src/platform/darwin/bindings.rs'), ['darwin', 'windows'], order.join(' then '));
    assert.deepEqual(shared.get('tests/platform/darwin/bindings_test.rs'), ['darwin', 'windows'], order.join(' then '));
  }
  assert.throws(() => rustFilePlatforms([{ file: 'tests/platform/freebsd/a_test.rs', source: '' }]),
    /^Error: tests\/platform\/freebsd\/a_test\.rs is in the folder platform\/freebsd\/, which names no platform of darwin, linux, windows, unix$/);
});

test('the static check lists the Go test sources of the darwin target on any system and counts each on the platforms of its file', { timeout: 60000 }, (t) => {
  const root = mkdtempSync(join(tmpdir(), 'host-contract-go-darwin-target-'));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  writeFileSync(join(root, 'go.mod'), 'module fixture.local/darwin\n\ngo 1.23.0\n');
  writeFileSync(join(root, 'fixture.go'), 'package fixture\n');
  writeFileSync(join(root, 'common_test.go'), 'package fixture\nimport "testing"\n\n// contract: a.common\nfunc TestCommon(t *testing.T) {}\n');
  mkdirSync(join(root, 'platform', 'darwin'), { recursive: true });
  writeFileSync(join(root, 'platform', 'darwin', 'darwin.go'), '// Package darwin is a package of the darwin target.\npackage darwin\n');
  writeFileSync(join(root, 'platform', 'darwin', 'darwin_test.go'), '//go:build darwin\n\npackage darwin\nimport "testing"\n\n// contract: a.darwin\nfunc TestDarwin(t *testing.T) {}\n');
  const cases = parseContractCases([
    '', '## Contract cases', '', '| Case | Behavior | Scope |', '| --- | --- | --- |',
    '| `a.common` | Every host does this. | all |', '| `a.darwin` | Every host does this. | all |', '',
  ].join('\n'));
  const env = { ...process.env, GOARCH: 'amd64', GO111MODULE: 'on', GOWORK: 'off' };
  // The window tests of the Go host library import the darwin test package, so the check of every system lists the darwin target
  // beside its own, and a test of that target counts only on darwin.
  for (const platform of ['darwin', 'linux', 'windows']) {
    const runs = listedRuns('mygo', [{ id: 'fixture', patterns: ['./...'], env }], platform);
    assert.deepEqual(runs.map((run) => run.env.GOOS), platform === 'darwin' ? ['darwin'] : ['darwin', platform], platform);
    const files = [...new Set(runs.flatMap((run) => goTestSourceFilesForRun({ cwd: root, ...run, write: () => {} })))].sort();
    assert.deepEqual(files, ['common_test.go', 'platform/darwin/darwin_test.go'], platform);
    const parsed = files.map((file) => parseDeclarations(readFileSync(join(root, file), 'utf8'), 'go', file));
    const host = { name: 'mygo', language: 'go', tests: parsed.flatMap((item) => item.tests), errors: parsed.flatMap((item) => item.errors) };
    const audit = auditDeclarations(cases, [host], platform);
    assert.deepEqual(audit.errors, [], platform);
    assert.deepEqual([...audit.declared.get('mygo')].sort(), platform === 'darwin' ? ['a.common', 'a.darwin'] : ['a.common'], platform);
  }
});

test('a failed build of a contract run rejects only after every other build of the run ended', async () => {
  const ended = [];
  const slow = new Promise((resolve) => { setImmediate(() => { ended.push('slow'); resolve('slow'); }); });
  await assert.rejects(allEnded([Promise.reject(new Error('the build failed')), slow]), /the build failed/);
  assert.deepEqual(ended, ['slow'], 'the slow build ended before the rejection');
  assert.deepEqual(await allEnded([Promise.resolve(1), Promise.resolve(2)]), [1, 2]);
});

// platform/unix/ and the Go build constraint `unix` name darwin and linux in this repository, never windows (F1998).
test('a test of a folder platform/unix/ or of a Go build constraint unix runs on darwin and linux, and never on windows', { timeout: 1000 }, () => {
  assert.deepEqual(goBuildPlatforms('//go:build unix\n\npackage tests\n'), ['darwin', 'linux']);
  assert.deepEqual(goBuildPlatforms('//go:build windows\n\npackage tests\n'), ['windows']);
  const platforms = rustFilePlatforms([{ file: 'tests/platform/unix/endpoint_socket_test.rs', source: '' }]);
  assert.deepEqual(platforms.get('tests/platform/unix/endpoint_socket_test.rs'), ['darwin', 'linux']);
  const cases = parseContractCases(`\n## Contract cases\n\n| Case | Behavior | Scope |\n| --- | --- | --- |\n${[
    '| `a.unix` | Two hosts do this on macOS and Linux. | wailsv3, mygo only on darwin, linux: a reason |',
    '| `a.darwin` | Two hosts do this on macOS. | wailsv3, mygo only on darwin: a reason |',
  ].join('\n')}\n`);
  const folder = parseDeclarations('// contract: a.unix\nfunc TestPath(t *testing.T) {}\n', 'go', 'packages/sok/go/tests/platform/unix/path_test.go');
  const constraint = parseDeclarations('//go:build unix\n\n// contract: a.unix\nfunc TestGroup(t *testing.T) {}\n', 'go', 'packages/host/mygo/tests/group_test.go');
  for (const declarations of [folder, constraint]) {
    for (const platform of ['darwin', 'linux']) {
      const audit = auditDeclarations(cases, [staticHost('mygo', 'go', declarations)], platform);
      assert.deepEqual(audit.errors, [], platform);
      assert.deepEqual([...audit.declared.get('mygo')], ['a.unix'], platform);
    }
    const windows = auditDeclarations(cases, [staticHost('mygo', 'go', declarations)], 'windows');
    assert.deepEqual([...windows.declared.get('mygo')], [], 'a unix test counts on windows');
  }
  const darwinOnly = parseDeclarations('// contract: a.darwin\nfunc TestPath(t *testing.T) {}\n', 'go', 'packages/sok/go/tests/platform/unix/path_test.go');
  assert.deepEqual(auditDeclarations(cases, [staticHost('mygo', 'go', darwinOnly)], 'darwin').errors,
    ['mygo: packages/sok/go/tests/platform/unix/path_test.go:2 TestPath declares a.darwin, which the specification limits to the platform darwin']);
});

test('the static check counts a Rust test of platform/unix/ on darwin and linux, and fails a path that platform/unix/ and platform/darwin/ both hold', { timeout: 60000 }, (t) => {
  const root = mkdtempSync(join(tmpdir(), 'host-contract-static-'));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  writeStaticRepository(root, {
    'packages/host/tauriv2/tests/tauri_test.rs': '',
    'packages/host/tauriv2/tests/platform/unix/tauri_test.rs': '// contract: area.tauri\n#[test]\nfn tauri() {}\n',
  });
  const counts = (tauri) => ['wailsv3: 2 of 2 contract cases declared; 3 tests', `tauriv2: ${tauri} of 2 contract cases declared; 3 tests`,
    'mygo: 2 of 2 contract cases declared; 3 tests', 'gpuikit: 2 of 2 contract cases declared; 3 tests'];
  for (const platform of ['darwin', 'linux']) {
    assert.deepEqual(runStaticCheck(root, platform), {
      status: 0, output: [...counts(2), 'Host contract declarations passed: 5 contract cases', ''].join('\n'), errors: '',
    }, platform);
  }
  assert.deepEqual(runStaticCheck(root, 'windows'), {
    status: 1, output: [...counts(1), ''].join('\n'),
    errors: ['Host contract declarations failed: 1 issue(s)', '- tauriv2 declares no test for contract case area.tauri', ''].join('\n'),
  });
  mkdirSync(join(root, 'packages/host/tauriv2/tests/platform/darwin'), { recursive: true });
  writeFileSync(join(root, 'packages/host/tauriv2/tests/platform/darwin/tauri_test.rs'), '');
  const { status, errors } = runStaticCheck(root, 'darwin');
  assert.equal(status, 1);
  assert.deepEqual(errors.split('\n').filter((line) => line.startsWith('- ')), [
    '- packages/host/tauriv2/tests/platform/unix/tauri_test.rs and packages/host/tauriv2/tests/platform/darwin/tauri_test.rs have the same path; platform/unix/ already runs on darwin',
  ]);
});
