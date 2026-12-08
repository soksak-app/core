// Verifies that the Go test runner links the static library that pkg-config names at each run. The case compiles the static library
// of the C fixture with cc and ar and links it through cgo and pkg-config, the toolchain of the native library of macOS and Linux,
// which a plain Windows does not provide. Its folder declares this test for macOS and Linux.
import test from 'node:test';
import assert from 'node:assert/strict';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { spawnSync } from 'node:child_process';

const root = resolve(import.meta.dirname, '../../../..');
const fixture = join(root, 'scripts/test/fixtures/repeat-go');

/** A folder holding a go.work that uses the fixture module, and the path of that go.work. */
function workspaceFor(t) {
  const directory = mkdtempSync(join(tmpdir(), 'soksak-go-repeat-'));
  t.after(() => rmSync(directory, { recursive: true, force: true }));
  // The go command writes the workspace file of the folder: the go version of its toolchain and the use of the fixture module.
  const { GOWORK, ...environment } = process.env;
  const created = spawnSync('go', ['work', 'init', fixture], { cwd: directory, env: environment, encoding: 'utf8' });
  assert.equal(created.status, 0, created.stdout + created.stderr);
  return join(directory, 'go.work');
}

/** Runs the Go test runner script with the arguments, the workspace of the fixture module and the environment `env`. */
function runGoTests(t, args, env = {}) {
  return spawnSync(process.execPath, ['scripts/go-tests.mjs', ...args], {
    cwd: root, env: { ...process.env, GOWORK: workspaceFor(t), ...env }, encoding: 'utf8', timeout: 240000,
  });
}

/** A folder of the test, removed when the test ends. */
function folderFor(t) {
  const directory = mkdtempSync(join(tmpdir(), 'soksak-go-repeat-files-'));
  t.after(() => rmSync(directory, { recursive: true, force: true }));
  return directory;
}

const fixturePackage = (name) => `./scripts/test/fixtures/repeat-go/${name}`;

/** Builds the static library of the pkg-config package soksak-darwin in `directory` from the tracked C fixture with `value` as its result, as the native Makefile does. */
function writeStaticLibrary(directory, value) {
  mkdirSync(directory, { recursive: true });
  const compiled = spawnSync('cc', ['-c', `-DFIXTURE_VALUE=${value}`, join(fixture, 'library/value.c'), '-o', join(directory, 'value.o')], { encoding: 'utf8' });
  assert.equal(compiled.status, 0, compiled.stderr);
  rmSync(join(directory, 'libfixture.a'), { force: true });
  const archived = spawnSync('ar', ['rcs', join(directory, 'libfixture.a'), join(directory, 'value.o')], { encoding: 'utf8' });
  assert.equal(archived.status, 0, archived.stderr);
  writeFileSync(join(directory, 'soksak-darwin.pc'), [
    `static_library=${join(directory, 'libfixture.a')}`, 'Name: soksak-darwin', 'Description: fixture', 'Version: 1',
    `Libs: -L${directory} -lfixture`, ''].join('\n'));
}

test('Go test runner links the static library that pkg-config names now, also when another location held the same content earlier', (t) => {
  // Go does not hash the output of pkg-config into the build id of a cgo package, so a package built against the library of the
  // first location keeps that -L path. The two libraries have the same content when the first run starts; the first location
  // changes afterwards, and the second run selects the second location.
  const base = folderFor(t);
  const first = join(base, 'first');
  const second = join(base, 'second');
  writeStaticLibrary(first, 1);
  writeStaticLibrary(second, 1);
  const cache = join(base, 'gocache');
  const run = (location, want) => runGoTests(t, ['--package', fixturePackage('staticlink'), '--count', '1', '--timeout', '60'],
    { CGO_ENABLED: '1', GOCACHE: cache, PKG_CONFIG_PATH: location, FIXTURE_STATIC_WANT: String(want) });
  const earlier = run(first, 1);
  assert.equal(earlier.status, 0, earlier.stdout + earlier.stderr);
  writeStaticLibrary(first, 3);
  const later = run(second, 1);
  assert.equal(later.status, 0, later.stdout + later.stderr);
  assert.match(later.stdout, /^PASS TestLinked \d+\.\d{3}s$/m, later.stdout + later.stderr);
});
