// Verifies that the temporary folder of a run is removed when a signal ends the run, and that the signal still ends the process, and
// that a removal of a path that a process printed or an application replied with reaches only an entry inside the folder that it names.
import test from 'node:test';
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readdirSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { pathInside, temporaryFolder } from '../temporary-folder.mjs';

const helper = new URL('../temporary-folder.mjs', import.meta.url).href;

// Starts a run that holds a temporary folder, ends it by `signal`, and asserts that the folder is gone and the signal ended it.
async function endBySignal(signal) {
  const child = spawn(process.execPath, ['--input-type=module', '-e', `
    import { temporaryFolder } from ${JSON.stringify(helper)};
    import { writeFileSync } from 'node:fs';
    const folder = temporaryFolder('soksak-temporary-folder-test-');
    try {
      writeFileSync(folder.path + '/binary', 'x');
      process.stdout.write(folder.path + '\\n');
      await new Promise(() => setInterval(() => {}, 1000));
    } finally {
      folder.remove();
    }
  `], { stdio: ['ignore', 'pipe', 'pipe'] });
  const path = await new Promise((resolve, reject) => {
    child.stdout.once('data', (data) => resolve(String(data).trim()));
    child.once('exit', (code) => reject(new Error(`the run exited with ${code} before it named its folder`)));
  });
  assert.ok(existsSync(path), path);
  const ended = new Promise((resolve) => child.once('exit', (code, received) => resolve({ code, received })));
  child.kill(signal);
  assert.deepEqual(await ended, { code: null, received: signal });
  assert.equal(existsSync(path), false, `${path} remains after ${signal}`);
}

test('a run ended by SIGINT removes its temporary folder and ends by SIGINT', { timeout: 20000 }, () => endBySignal('SIGINT'));
test('a run ended by SIGTERM removes its temporary folder and ends by SIGTERM', { timeout: 20000 }, () => endBySignal('SIGTERM'));
test('a run ended by SIGHUP removes its temporary folder and ends by SIGHUP', { timeout: 20000 }, () => endBySignal('SIGHUP'));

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
