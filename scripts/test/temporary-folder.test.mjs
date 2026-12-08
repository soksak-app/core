// Verifies that the temporary folder of a run is removed when the run returns, and that a removal of a path that a process printed or
// an application replied with reaches only an entry inside the folder that it names.
import test from 'node:test';
import assert from 'node:assert/strict';
import { existsSync, mkdirSync, mkdtempSync, readdirSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { pathInside, temporaryFolder } from '../temporary-folder.mjs';

// The end of a run by a signal is a case of platform/unix/temporary-folder.test.mjs, which runs on macOS and Linux.

test('a run that returns removes its temporary folder and leaves no signal handler', () => {
  const before = process.listenerCount('SIGTERM');
  const folder = temporaryFolder('soksak-temporary-folder-test-');
  assert.equal(process.listenerCount('SIGTERM'), before + 1);
  folder.remove();
  assert.equal(existsSync(folder.path), false);
  assert.equal(process.listenerCount('SIGTERM'), before);
});

test('the Go test runner and the host contract run take their build folder from temporaryFolder', async () => {
  const { readFileSync } = await import('node:fs');
  for (const file of ['scripts/go-tests.mjs', 'scripts/test-hosts.mjs']) {
    const source = readFileSync(new URL(`../../${file}`, import.meta.url), 'utf8');
    assert.doesNotMatch(source, /mkdtempSync\(/, `${file} creates a folder that a signal leaves behind`);
    assert.match(source, /temporaryFolder\('(soksak-go-tests|host-contract)-'\)/, file);
  }
});

// A test removes the folder of a path that a process printed or an application replied with, such as dirname(path) of the reply of
// diagnostics.capture.still. A process that ended before it wrote a path prints none, the folder of an empty path is the current
// folder, and a recursive removal of it removed every file of the folder in which the tests ran, the repository for the window checks.
test('a removal refuses a path outside the folder that the test made and removes no file of its working folder', (t) => {
  const root = realpathSync(mkdtempSync(join(tmpdir(), 'soksak-path-inside-test-')));
  const working = join(root, 'working');
  const made = join(root, 'made');
  mkdirSync(working);
  mkdirSync(join(made, 'still-main-1'), { recursive: true });
  writeFileSync(join(working, 'kept'), 'kept\n');
  const previous = process.cwd();
  process.chdir(working);
  t.after(() => {
    process.chdir(previous);
    rmSync(root, { recursive: true, force: true });
  });
  const refused = [dirname(''), dirname(dirname('')), '', '.', 'kept', dirname('window.png'), made, join(made, '..', 'working'),
    `${made}/still-main-1/../../working`, working, root, '/'];
  for (const path of refused) {
    let error;
    try {
      rmSync(pathInside(path, made), { recursive: true, force: true });
    } catch (caught) {
      error = caught;
    }
    assert.deepEqual(readdirSync(working), ['kept'], `the removal of ${JSON.stringify(path)} removed files of ${working}`);
    assert.equal(error?.message, `${JSON.stringify(path)} is no absolute path inside ${made}`, JSON.stringify(path));
  }
  const folder = join(made, 'still-main-1');
  assert.throws(() => pathInside(folder, 'made'), { message: `${JSON.stringify(folder)} is no absolute path inside made` });
  assert.equal(pathInside(dirname(join(folder, 'window.png')), made), folder);
  assert.equal(pathInside(`${folder}/`, made), `${folder}/`);
  rmSync(pathInside(folder, made), { recursive: true });
  assert.deepEqual(readdirSync(made), []);
});
