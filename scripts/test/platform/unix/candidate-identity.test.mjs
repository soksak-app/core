// The cases of the candidate tree identity that need the executable mode of a file, which macOS and Linux keep and Windows does
// not have: Windows reports no execute permission in the mode of a file, so a change of it is no change of the tree there.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { chmod, mkdir, mkdtemp, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { hashTree } from '../../../candidate-identity.mjs';

test('candidate tree identity binds the executable mode of a file', { timeout: 10000 }, async (t) => {
  const root = await mkdtemp(join(tmpdir(), 'soksak-candidate-mode-'));
  t.after(() => rm(root, { recursive: true, force: true }));
  await mkdir(join(root, 'Contents'));
  const file = join(root, 'Contents', 'program');
  await writeFile(file, 'candidate');
  await chmod(file, 0o644);
  const plain = await hashTree(root);
  await chmod(file, 0o755);
  assert.notEqual(await hashTree(root), plain);
});
