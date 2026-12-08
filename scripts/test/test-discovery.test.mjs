import assert from "node:assert/strict";
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve, sep } from "node:path";
import test from "node:test";

import { auditStatus, cargoTestExecutables, discoverGo, discoverRust, repositoryPath, runGoPackageChecks } from "../test-discovery.mjs";
import { runTests } from "../test-runner.mjs";

const folder = () => mkdtempSync(join(tmpdir(), "discovery-"));

/** The text `text` as a pattern of a regular expression that matches only that text. */
const escapeRegExp = (text) => text.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");

/**
 * Gives the Cargo package in the temporary folder `root` the Rust toolchain that the repository declares. rustup selects the toolchain of
 * the rust-toolchain.toml of the folder of a cargo command or of a parent folder, as it does for a build in the repository, and a
 * temporary folder lies outside the repository, where cargo would be the default toolchain of the user.
 */
const declareToolchain = (root) => copyFileSync(join(import.meta.dirname, "..", "..", "rust-toolchain.toml"), join(root, "rust-toolchain.toml"));

// The owner of a discovered test is the path of its package or crate from the root of the repository, which the host-contract check
// compares with the owner of a declaration, a path with "/"; on Windows path.relative separates the folders with "\" (F2008).
test("a path from the root of the repository separates its folders with / on every system", () => {
  const root = folder();
  assert.equal(repositoryPath(root, join(root, "packages", "host", "go", "tests")), "packages/host/go/tests");
  assert.equal(repositoryPath(root, root), ".");
  rmSync(root, { recursive: true, force: true });
});

test("Go discovery preserves the selected CGO0 environment through compilation, binary listing and test execution", async (t) => {
  const root = folder();
  t.after(() => rmSync(root, { recursive: true, force: true }));
  writeFileSync(join(root, "go.mod"), "module selectedenvironment\n\ngo 1.21\n");
  writeFileSync(join(root, "selected_test.go"), [
    '//go:build !cgo', '', 'package selectedenvironment',
    'import ("os"; "testing")',
    'func init() { if os.Getenv("SOKSAK_DISCOVERY_TEST_INPUT") != "selected-profile" { panic("listing lost selected native inputs") } }',
    'func TestSelectedEnvironment(t *testing.T) { if os.Getenv("CGO_ENABLED") != "0" { t.Fatal("execution lost CGO0") } }',
  ].join('\n'));
  writeFileSync(join(root, "wrong_test.go"), '//go:build cgo\n\npackage selectedenvironment\nimport "testing"\nfunc TestWrongProfile(t *testing.T) { t.Fatal("compiled wrong CGO profile") }\n');
  const env = { ...process.env, CGO_ENABLED: '0', GOWORK: 'off', SOKSAK_DISCOVERY_TEST_INPUT: 'selected-profile' };
  const { tests, failures } = await discoverGo({ patterns: ['./...'], cwd: root, env,
    buildDir: join(root, 'bin'), id: 'selected-profile', write() {}, concurrency: 1, timeoutMs: 20000 });
  assert.deepEqual(failures, []);
  assert.deepEqual(tests.map((item) => item.testName), ['TestSelectedEnvironment']);
  assert.equal(tests[0].env.CGO_ENABLED, '0');
  assert.equal(tests[0].env.SOKSAK_DISCOVERY_TEST_INPUT, 'selected-profile');
  const { results } = await runTests({ tests, concurrency: 1, write() {} });
  assert.equal(results.get(tests[0].name).status, 'pass');
});

test("a Go package lists its tests and each test runs in the folder of its package", async (t) => {
  const root = folder();
  t.after(() => rmSync(root, { recursive: true, force: true }));
  writeFileSync(join(root, "go.mod"), "module fixture\n\ngo 1.21\n");
  writeFileSync(join(root, "a_test.go"), [
    "package fixture", "", 'import ("os"; "testing")', "",
    "func TestPasses(t *testing.T) { if _, err := os.Stat(\"a_test.go\"); err != nil { t.Fatal(err) } }",
    'func TestFails(t *testing.T) { t.Fatal("on purpose") }',
    'func TestSkips(t *testing.T) { t.Skip("on purpose") }', "",
  ].join("\n"));
  const lines = [];
  const { tests, failures } = await discoverGo({ patterns: ["./..."], cwd: root, buildDir: join(root, "bin"), id: "go", write: (l) => lines.push(l), concurrency: 2, timeoutMs: 20000 });
  assert.deepEqual(failures, []);
  assert.deepEqual(tests.map((item) => item.testName).sort(), ["TestFails", "TestPasses", "TestSkips"]);
  assert.ok(lines.some((line) => /^PASS build go fixture /.test(line)), `no build line: ${JSON.stringify(lines)}`);
  const { results } = await runTests({ tests, concurrency: 2, write() {} });
  assert.deepEqual(tests.map((item) => [item.testName, auditStatus(results.get(item.name))]).sort(), [["TestFails", "fail"], ["TestPasses", "pass"], ["TestSkips", "skip"]]);
});

test("a discovered Go test has the deadline of its limit", async (t) => {
  const root = folder();
  t.after(() => rmSync(root, { recursive: true, force: true }));
  writeFileSync(join(root, "go.mod"), "module deadline\n\ngo 1.21\n");
  writeFileSync(join(root, "a_test.go"), [
    "package deadline", "", 'import ("testing"; "time")', "",
    "func TestDeadline(t *testing.T) {",
    "\tdeadline, ok := t.Deadline()",
    '\tif !ok { t.Fatal("the test has no deadline") }',
    '\tif left := time.Until(deadline); left > 20*time.Second || left < 15*time.Second { t.Fatalf("the deadline is %s away, not the limit of 20s", left) }',
    "}", "",
  ].join("\n"));
  const { tests, failures } = await discoverGo({ patterns: ["./..."], cwd: root, buildDir: join(root, "bin"), id: "go", write() {}, concurrency: 1, timeoutMs: 20000 });
  assert.deepEqual(failures, []);
  const { results } = await runTests({ tests, concurrency: 1, write() {} });
  const result = results.get(tests[0].name);
  assert.equal(result.status, "pass", result.output);
});

test("a Go test over its limit prints the stacks of its goroutines before its group is ended", async (t) => {
  const root = folder();
  t.after(() => rmSync(root, { recursive: true, force: true }));
  writeFileSync(join(root, "go.mod"), "module hangs\n\ngo 1.21\n");
  writeFileSync(join(root, "a_test.go"), [
    "package hangs", "", 'import ("testing"; "time")', "",
    "func waitInTheFixture() { time.Sleep(time.Hour) }", "",
    "func TestHangs(t *testing.T) { waitInTheFixture() }", "",
  ].join("\n"));
  const { tests, failures } = await discoverGo({ patterns: ["./..."], cwd: root, buildDir: join(root, "bin"), id: "go", write() {}, concurrency: 1, timeoutMs: 2000 });
  assert.deepEqual(failures, []);
  const { results } = await runTests({ tests, concurrency: 1, write() {} });
  const result = results.get(tests[0].name);
  assert.equal(result.status, "timeout", result.detail);
  assert.match(result.output, /^goroutine \d+ .*\[sleep\]:$/m, result.output);
  assert.match(result.output, /hangs\.waitInTheFixture\(/, result.output);
});

test("a Go test binary whose listing ends after the limit of a test is still listed, because its listing ends by its own exit", { timeout: 120_000 }, async (t) => {
  const root = folder();
  t.after(() => rmSync(root, { recursive: true, force: true }));
  writeFileSync(join(root, "go.mod"), "module slowlist\n\ngo 1.21\n");
  writeFileSync(join(root, "a_test.go"), [
    "package slowlist", "", 'import ("os"; "slices"; "testing"; "time")', "",
    '// The listing of this binary ends successfully after 3s, which is longer than the 2s limit of a test.',
    'func TestMain(m *testing.M) { if slices.Contains(os.Args, "-test.list") { time.Sleep(3 * time.Second) }; os.Exit(m.Run()) }', "",
    "func TestSlow(t *testing.T) {}", "",
  ].join("\n"));
  const { tests, failures } = await discoverGo({ patterns: ["./..."], cwd: root, buildDir: join(root, "bin"), id: "slowlist", write() {}, concurrency: 1, timeoutMs: 2000 });
  assert.deepEqual(failures, []);
  assert.deepEqual(tests.map((item) => item.testName), ["TestSlow"]);
});

test("a Go package that does not build is a failure that names the package", async (t) => {
  const root = folder();
  t.after(() => rmSync(root, { recursive: true, force: true }));
  writeFileSync(join(root, "go.mod"), "module broken\n\ngo 1.21\n");
  writeFileSync(join(root, "a_test.go"), "package broken\n\nfunc TestX( {\n");
  const { tests, failures } = await discoverGo({ patterns: ["./..."], cwd: root, buildDir: join(root, "bin"), id: "go", write() {}, concurrency: 1, timeoutMs: 20000 });
  assert.deepEqual(tests, []);
  assert.deepEqual(failures, ["go: the build of broken failed"]);
});

test("a Go package list that fails is a discovery failure that names the patterns, with the start and elapsed time of the step", async (t) => {
  const root = folder();
  t.after(() => rmSync(root, { recursive: true, force: true }));
  writeFileSync(join(root, "go.mod"), "module missing\n\ngo 1.21\n");
  writeFileSync(join(root, "a_test.go"), 'package missing\n\nimport "testing"\n\nfunc TestX(t *testing.T) {}\n');
  const lines = [];
  // The pattern names a folder that does not exist: go list without -e exits with an error that names the folder.
  const { tests, failures } = await discoverGo({ patterns: ["./...", "./absent"], cwd: root, env: { ...process.env, GOWORK: "off" }, buildDir: join(root, "bin"), id: "missing", write: (l) => lines.push(l), concurrency: 1, timeoutMs: 20000 });
  const text = JSON.stringify(lines);
  assert.deepEqual(tests, []);
  assert.equal(failures.length, 1, JSON.stringify(failures));
  assert.match(failures[0], /^missing: go list of \.\/\.\.\. \.\/absent ended fail after \d+\.\d{3}s: exit 1$/);
  assert.ok(lines.some((line) => /^RUN  list missing packages \.\/\.\.\. \.\/absent .*no runner limit/.test(line)), `no list start line: ${text}`);
  assert.ok(lines.some((line) => /^FAIL list missing packages \.\/\.\.\. \.\/absent \d+\.\d{3}s exit 1$/.test(line)), `no list failure line: ${text}`);
  assert.ok(lines.some((line) => /absent: directory not found/.test(line)), `the failure output does not name the folder: ${text}`);
});

test("each Go test list step reports its start and elapsed time, and a binary whose listing exits with a failure fails with its exit status and output", { timeout: 120_000 }, async (t) => {
  const root = folder();
  t.after(() => rmSync(root, { recursive: true, force: true }));
  writeFileSync(join(root, "go.mod"), "module listing\n\ngo 1.21\n");
  mkdirSync(join(root, "answers"));
  mkdirSync(join(root, "refused"));
  writeFileSync(join(root, "answers", "a_test.go"), 'package answers\n\nimport "testing"\n\nfunc TestOne(t *testing.T) {}\n');
  // The test binary of `refused` writes a message and exits with status 3 instead of answering -test.list.
  writeFileSync(join(root, "refused", "a_test.go"), [
    "package refused", "", 'import ("os"; "slices"; "testing")', "",
    'func TestMain(m *testing.M) { if slices.Contains(os.Args, "-test.list") { os.Stderr.WriteString("listing refused\\n"); os.Exit(3) }; os.Exit(m.Run()) }', "",
    "func TestTwo(t *testing.T) {}", "",
  ].join("\n"));
  const lines = [];
  const { tests, failures } = await discoverGo({ patterns: ["./..."], cwd: root, env: { ...process.env, GOWORK: "off" }, buildDir: join(root, "bin"), id: "listing", write: (l) => lines.push(l), concurrency: 2, timeoutMs: 20000 });
  const text = JSON.stringify(lines);
  assert.deepEqual(tests.map((item) => item.testName), ["TestOne"]);
  // A list step names the test binary by its path in the build folder, which separates its folders with "\" on Windows.
  const binary = (index) => escapeRegExp(join(root, "bin", `listing-${index}.test`));
  assert.ok(lines.some((line) => new RegExp(`^RUN  list listing listing/answers \\(${binary(0)}\\) .*no runner limit`).test(line)), `no list start line: ${text}`);
  assert.ok(lines.some((line) => new RegExp(`^PASS list listing listing/answers \\(${binary(0)}\\) \\d+\\.\\d{3}s$`).test(line)), `no list pass line: ${text}`);
  assert.ok(lines.some((line) => new RegExp(`^RUN  list listing listing/refused \\(${binary(1)}\\) .*no runner limit`).test(line)), `no list start line: ${text}`);
  assert.ok(lines.some((line) => new RegExp(`^FAIL list listing listing/refused \\(${binary(1)}\\) \\d+\\.\\d{3}s exit 3$`).test(line)), `no list failure line: ${text}`);
  assert.ok(lines.some((line) => /listing refused/.test(line)), `the failure output of the listing is missing: ${text}`);
  assert.equal(failures.length, 1, JSON.stringify(failures));
  assert.match(failures[0], new RegExp(`^listing: the list of listing/refused \\(${binary(1)}\\) ended fail after \\d+\\.\\d{3}s: exit 3`));
});

test("a Rust package lists its tests, each test runs by itself, and an ignored test is a skip", async (t) => {
  const root = folder();
  t.after(() => rmSync(root, { recursive: true, force: true }));
  mkdirSync(join(root, "src"));
  mkdirSync(join(root, "tests"));
  writeFileSync(join(root, "Cargo.toml"), '[package]\nname = "fixture"\nversion = "0.0.1"\nedition = "2021"\n\n[workspace]\n');
  writeFileSync(join(root, "Cargo.lock"), 'version = 4\n\n[[package]]\nname = "fixture"\nversion = "0.0.1"\n');
  declareToolchain(root);
  writeFileSync(join(root, "src", "lib.rs"), "pub fn one() -> u32 { 1 }\n");
  writeFileSync(join(root, "tests", "a.rs"), [
    "#[test] fn passes() { assert!(std::path::Path::new(\"Cargo.toml\").exists()); }",
    '#[test] fn fails() { panic!("on purpose"); }',
    "#[test] #[ignore] fn skipped() {}", "",
  ].join("\n"));
  const env = { CARGO_TARGET_DIR: join(root, "target"), CARGO_INCREMENTAL: "0" };
  const lines = [];
  const { tests, failures } = await discoverRust({ packageName: "fixture", cwd: root, env, id: "rs", write: (l) => lines.push(l), timeoutMs: 20000 });
  assert.deepEqual(failures, []);
  assert.deepEqual(tests.map((item) => item.testName).sort(), ["fails", "passes", "skipped"]);
  assert.ok(lines.some((line) => /^RUN  build rs /.test(line)), `no build start line: ${JSON.stringify(lines)}`);
  assert.ok(lines.some((line) => /^PASS build rs \d+\.\d{3}s$/.test(line)));
  const { results } = await runTests({ tests, concurrency: 3, write() {} });
  assert.deepEqual(tests.map((item) => [item.testName, auditStatus(results.get(item.name))]).sort(),
    [["fails", "fail"], ["passes", "pass"], ["skipped", "skip"]]);
});

test("a Rust test binary whose listing ends after the limit of a test is still listed, because its listing ends by its own exit", { timeout: 240_000 }, async (t) => {
  const root = folder();
  t.after(() => rmSync(root, { recursive: true, force: true }));
  mkdirSync(join(root, "src"));
  mkdirSync(join(root, "tests"));
  // The executable without the libtest harness lists its one test after 3 s, which is longer than the 2 s limit of a test.
  writeFileSync(join(root, "Cargo.toml"), [
    '[package]', 'name = "slowlist"', 'version = "0.0.1"', 'edition = "2021"', '', '[workspace]', '',
    '[[test]]', 'name = "slow"', 'harness = false', '',
  ].join("\n"));
  writeFileSync(join(root, "Cargo.lock"), 'version = 4\n\n[[package]]\nname = "slowlist"\nversion = "0.0.1"\n');
  declareToolchain(root);
  writeFileSync(join(root, "src", "lib.rs"), "pub fn one() -> u32 { 1 }\n");
  writeFileSync(join(root, "tests", "slow.rs"), 'fn main() { std::thread::sleep(std::time::Duration::from_secs(3)); println!("case: test"); }\n');
  const env = { CARGO_TARGET_DIR: join(root, "target"), CARGO_INCREMENTAL: "0" };
  const { tests, failures } = await discoverRust({ packageName: "slowlist", cwd: root, env, id: "slowlist", write() {}, timeoutMs: 2000 });
  assert.deepEqual(failures, []);
  assert.deepEqual(tests.map((item) => item.testName), ["case"]);
});

test("each Rust list step reports its start and elapsed time, and a list that exits with a failure fails with its exit status and the executable", { timeout: 240_000 }, async (t) => {
  const root = folder();
  t.after(() => rmSync(root, { recursive: true, force: true }));
  mkdirSync(join(root, "src"));
  mkdirSync(join(root, "tests"));
  // Two test executables without the libtest harness: `answers` prints nothing for a second and then lists one test, `refused`
  // writes a message and exits with status 3 instead of listing.
  writeFileSync(join(root, "Cargo.toml"), [
    '[package]', 'name = "listing"', 'version = "0.0.1"', 'edition = "2021"', '', '[workspace]', '',
    '[[test]]', 'name = "answers"', 'harness = false', '',
    '[[test]]', 'name = "refused"', 'harness = false', '',
  ].join("\n"));
  writeFileSync(join(root, "Cargo.lock"), 'version = 4\n\n[[package]]\nname = "listing"\nversion = "0.0.1"\n');
  declareToolchain(root);
  writeFileSync(join(root, "src", "lib.rs"), "pub fn one() -> u32 { 1 }\n");
  writeFileSync(join(root, "tests", "answers.rs"), 'fn main() { std::thread::sleep(std::time::Duration::from_secs(1)); println!("case: test"); }\n');
  writeFileSync(join(root, "tests", "refused.rs"), 'fn main() { eprintln!("listing refused"); std::process::exit(3); }\n');
  const env = { CARGO_TARGET_DIR: join(root, "target"), CARGO_INCREMENTAL: "0" };
  const lines = [];
  const { tests, failures } = await discoverRust({ packageName: "listing", cwd: root, env, id: "listing", write: (l) => lines.push(l), timeoutMs: 20000 });
  const text = JSON.stringify(lines);
  assert.deepEqual(tests.map((item) => item.testName), ["case"]);
  // A list step names the executable by its path in the build folder of the target folder, with the extension .exe on Windows.
  const executable = (name) => `${escapeRegExp(join(root, "target", "debug", "build", "listing"))}${escapeRegExp(sep)}[0-9a-f]{16}${escapeRegExp(join(sep, "out", name))}-[0-9a-f]{16}(?:\\.exe)?`;
  assert.ok(lines.some((line) => new RegExp(`^RUN  list listing answers \\(${executable("answers")}\\) .*no runner limit`).test(line)), `no list start line: ${text}`);
  assert.ok(lines.some((line) => new RegExp(`^PASS list listing answers \\(${executable("answers")}\\) \\d+\\.\\d{3}s$`).test(line)), `no list pass line: ${text}`);
  assert.ok(lines.some((line) => new RegExp(`^RUN  list listing refused \\(${executable("refused")}\\) .*no runner limit`).test(line)), `no list start line: ${text}`);
  assert.ok(lines.some((line) => new RegExp(`^FAIL list listing refused \\(${executable("refused")}\\) \\d+\\.\\d{3}s exit 3$`).test(line)), `no list failure line: ${text}`);
  assert.ok(lines.some((line) => /listing refused/.test(line)), `the failure output of the listing is missing: ${text}`);
  assert.equal(failures.length, 1, JSON.stringify(failures));
  assert.match(failures[0], new RegExp(`^listing: the list of ${executable("refused")} ended fail after \\d+\\.\\d{3}s: exit 3`));
});

const fixtureRust = join(import.meta.dirname, "fixtures", "repeat-rust");

/**
 * The names of the files that cargo wrote for the debug profile of the target, in `debug/build/<package>/<16 hex digits>/out`. A
 * recursive readdirSync separates the folders of each path with the separator of the system, "\" on Windows.
 */
function buildOutputs(target) {
  return readdirSync(join(target, "debug", "build"), { recursive: true })
    .map((path) => path.split(sep))
    .filter((parts) => parts.length === 4 && parts[2] === "out")
    .map((parts) => parts[3]);
}

test("Rust host discovery requires the existing locked dependency graph", { timeout: 240_000 }, async (t) => {
  const target = folder();
  t.after(() => rmSync(target, { recursive: true, force: true }));
  const unlocked = join(import.meta.dirname, "fixtures", "repeat-rust", "unlocked");
  const { tests, failures } = await discoverRust({ packageName: "unlocked", cwd: unlocked, env: { CARGO_TARGET_DIR: target }, id: "locked", write() {}, timeoutMs: 1000 });
  assert.deepEqual(tests, []);
  assert.deepEqual(failures, ["locked: the build failed"]);
  assert.equal(existsSync(join(unlocked, "Cargo.lock")), false, "--locked wrote a lock file");
});

test("a Rust discovery that only lists removes the executables of each run from the target folder", { timeout: 240_000 }, async (t) => {
  const target = folder();
  t.after(() => rmSync(target, { recursive: true, force: true }));
  const lines = [];
  const runs = [];
  for (let run = 0; run < 2; run += 1) {
    runs.push(await discoverRust({ packageName: "fixture", cwd: fixtureRust, env: { CARGO_TARGET_DIR: target }, id: "fixture", write: (line) => lines.push(line), timeoutMs: 20000, listOnly: true }));
  }
  assert.deepEqual(runs.map((run) => run.failures), [[], []], lines.join("\n"));
  for (const run of runs) {
    assert.deepEqual(run.tests.map((item) => item.testName).sort(), ["fixture::alpha", "fixture::beta", "fixture::deployment_target", "fixture::integration_case", "fixture::library_case"]);
  }
  // Each run removed its test executables; the libraries that the builds produced stay in the folder.
  const outputs = buildOutputs(target);
  assert.deepEqual(outputs.filter((name) => /^[a-z]+-[0-9a-f]{16}(?:\.exe)?$/.test(name)), []);
  assert.ok(outputs.some((name) => /^libfixture-[0-9a-f]{16}\.rlib$/.test(name)), JSON.stringify(outputs));
});

test("a Rust discovery that only lists fails and removes nothing when an executable is outside the target folder", { timeout: 240_000 }, async (t) => {
  const target = folder();
  const reported = folder();
  t.after(() => { rmSync(target, { recursive: true, force: true }); rmSync(reported, { recursive: true, force: true }); });
  // The injection point makes cargo metadata report a folder that is not the target folder of the build.
  const { tests, failures } = await discoverRust({ packageName: "fixture", cwd: fixtureRust, env: { CARGO_TARGET_DIR: target, SOKSAK_FAULT_TARGET_DIRECTORY: reported }, id: "outside", write() {}, timeoutMs: 1000, listOnly: true });
  assert.deepEqual(tests, []);
  assert.ok(failures.length > 0, "no failure for the executables outside the target folder");
  for (const failure of failures) assert.match(failure, new RegExp(`^outside: the executable .* is not in the target folder ${escapeRegExp(reported)}$`), failure);
  // Nothing was removed: the executables of the build stay in the folder of the build.
  const outputs = buildOutputs(target);
  assert.ok(outputs.some((name) => /^fixture-[0-9a-f]{16}(?:\.exe)?$/.test(name)), JSON.stringify(outputs));
});

// cargo on Windows reports the executable of a test in its build folder with "/" between the package and the hash of the unit
// (`target\debug\build\listing/<hash>\out\...`); the discovery names each executable by its path in the form of the system.
test("a test executable that cargo reports with mixed separators is named by its path in the form of the system", () => {
  const base = resolve("target-root");
  const reported = `${join(base, "debug", "build", "listing")}/0123456789abcdef${join(sep, "out", "answers-0123456789abcdef")}`;
  const artifact = JSON.stringify({ reason: "compiler-artifact", profile: { test: true }, executable: reported, manifest_path: join(base, "Cargo.toml"), target: { name: "answers", src_path: join(base, "tests", "answers.rs") } });
  assert.deepEqual(cargoTestExecutables(artifact).map(({ executable }) => executable),
    [join(base, "debug", "build", "listing", "0123456789abcdef", "out", "answers-0123456789abcdef")]);
});

test("a cargo line that starts with a brace but is not JSON fails with the line", async () => {  const { cargoTestExecutables } = await import("../test-discovery.mjs");
  // The executable is named in the form of the system, which separates the folders of /t/a with "\" on Windows.
  const executable = join(sep, "t", "a");
  const artifact = JSON.stringify({ reason: "compiler-artifact", profile: { test: true }, executable, manifest_path: "/p/Cargo.toml", target: { name: "a", src_path: "/p/tests/a.rs" } });
  assert.deepEqual(cargoTestExecutables(artifact), [{ executable, dir: "/p", target: "a", srcPath: "/p/tests/a.rs" }]);
  const missingTargetSource = JSON.stringify({ reason: "compiler-artifact", profile: { test: true }, executable: "/t/a", manifest_path: "/p/Cargo.toml", target: { name: "a" } });
  assert.throws(() => cargoTestExecutables(missingTargetSource), /missing or has invalid manifest path, target name or source path/);
  assert.throws(() => cargoTestExecutables(`${artifact}\n{not json\n`), (error) => error.message.includes("{not json"));
});

test("Go discovery gives each package a check after its tests, which fails when the records of its tests do not satisfy it", async (t) => {
  const root = folder();
  t.after(() => rmSync(root, { recursive: true, force: true }));
  // The tracked fixture package checks in its TestMain that every test that FIXTURE_REQUIRED names ran.
  const fixture = resolve(import.meta.dirname, "fixtures/repeat-go");
  const discover = (required) => discoverGo({ patterns: ["./packagecheck"], cwd: fixture, env: { ...process.env, GOWORK: "off", FIXTURE_REQUIRED: required },
    buildDir: join(root, required.replaceAll(",", "-")), id: "go", write() {}, concurrency: 1, timeoutMs: 20000 });
  for (const [required, failed] of [["TestAlpha,TestBeta", []], ["TestAlpha,TestGamma", ["TestGamma"]]]) {
    const { tests, checks, failures } = await discover(required);
    assert.deepEqual(failures, []);
    assert.deepEqual(checks.map((check) => [check.item.name, check.tests.length]), [["check go fixture.soksak/repeatgo/packagecheck", 2]]);
    const { results } = await runTests({ tests, concurrency: 2, write() {} });
    assert.ok(tests.every((item) => results.get(item.name).status === "pass"), `the tests of ${required} did not pass`);
    const lines = [];
    const refused = await runGoPackageChecks({ checks, results, concurrency: 1, write: (line) => lines.push(line) });
    const named = refused.map((text) => failed.every((name) => text.includes(`the required test ${name} did not run`)));
    assert.deepEqual(named, failed.length === 0 ? [] : [true], `the checks of ${required} answered ${JSON.stringify(refused)}: ${lines.join("\n")}`);
  }
});

test("Go package checks skip a package whose tests did not all pass", async () => {
  const lines = [];
  const check = { tests: ["go a.TestOne", "go a.TestTwo"], item: { name: "check go a", command: "false", args: [] } };
  const results = new Map([["go a.TestOne", { status: "pass" }], ["go a.TestTwo", { status: "fail" }]]);
  assert.deepEqual(await runGoPackageChecks({ checks: [check], results, concurrency: 1, write: (line) => lines.push(line) }), []);
  assert.deepEqual(lines, ["SKIP check go a: 1 of its 2 tests did not pass"]);
});
