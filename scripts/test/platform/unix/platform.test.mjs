// The cases of the platform modules of macOS and Linux that need a facility of a unix computer: its /tmp, and the execute bit of a
// file, which a Windows computer does not have. Its folder declares them for macOS and Linux.
import assert from 'node:assert/strict';
import { chmodSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';
import { executableFile, processFolderRoot } from '../../../platform/platform.js';

test('the temporary folders of a test run lie in /tmp on a unix system', { timeout: 10000 }, async () => {
  // The folder of the temporary folders of macOS and Linux is the /tmp of the computer with its links resolved.
  for (const platform of ['darwin', 'linux']) assert.equal(await processFolderRoot({ platform }), realpathSync('/tmp'), platform);
});

test('an executable file is a regular file with an execute bit on unix', { timeout: 10000 }, async (t) => {
  const folder = mkdtempSync(join(tmpdir(), 'platform-executable-'));
  t.after(() => rmSync(folder, { recursive: true, force: true }));
  const program = join(folder, 'worker.exe');
  const plain = join(folder, 'worker');
  writeFileSync(program, '');
  writeFileSync(plain, '');
  chmodSync(plain, 0o755);
  chmodSync(program, 0o644);
  for (const platform of ['darwin', 'linux']) {
    assert.deepEqual(await Promise.all([plain, program, folder].map((path) => executableFile(path, { platform }))), [true, false, false], platform);
  }
});
