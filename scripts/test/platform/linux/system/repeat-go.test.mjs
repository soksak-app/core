// Verifies that `make repeat-go` builds and runs a Go test package with cgo on Linux: the C compiler and the external linker
// receive the flags of Linux and no macOS minimum, and the test executable carries the folder of the shared library of the
// pkg-config package soksak-linux as its run path (docs/spec/hosts.md#packagesnative). The package is the tracked fixture
// scripts/test/fixtures/repeat-go/platform/linux/cgorunpath, built and run by the real go toolchain and the system C compiler.
import test from 'node:test';
import assert from 'node:assert/strict';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { spawnSync } from 'node:child_process';

const root = resolve(import.meta.dirname, '../../../../..');
const fixture = join(root, 'scripts/test/fixtures/repeat-go');

/** A folder of the test, removed when the test ends. */
function folderFor(t) {
  const directory = mkdtempSync(join(tmpdir(), 'soksak-go-repeat-linux-'));
  t.after(() => rmSync(directory, { recursive: true, force: true }));
  return directory;
}

test('make repeat-go builds a cgo test package with the flags of Linux and the run path of the soksak-linux library', { timeout: 240000 }, (t) => {
  const directory = folderFor(t);
  // go.work of the repository does not list the fixture module, so the run selects it through a go.work file of its own folder.
  const { GOWORK, ...environment } = process.env;
  const created = spawnSync('go', ['work', 'init', fixture], { cwd: directory, env: environment, encoding: 'utf8' });
  assert.equal(created.status, 0, created.stdout + created.stderr);
  // The pkg-config package soksak-linux of the run names a shared library in a folder of the test; the run reads only its folder.
  const library = join(directory, 'library');
  writeFileSync(join(directory, 'soksak-linux.pc'), [
    `shared_library=${join(library, 'libsoksak-linux.so')}`, 'Name: soksak-linux', 'Description: fixture', 'Version: 1', ''].join('\n'));
  const result = spawnSync('make', ['repeat-go', 'PACKAGE=./scripts/test/fixtures/repeat-go/platform/linux/cgorunpath', 'COUNT=1',
    `PKG_CONFIG_PATH=${directory}`], {
    cwd: root, encoding: 'utf8', timeout: 230000,
    env: { ...environment, GOWORK: join(directory, 'go.work'), CGO_ENABLED: '1', FIXTURE_RUN_PATH: library },
  });
  const output = result.stdout + result.stderr;
  assert.doesNotMatch(output, /-mmacosx-version-min/, output);
  assert.equal(result.status, 0, output);
  assert.match(result.stdout, /^PASS TestRunPath \d+\.\d{3}s$/m, output);
});
