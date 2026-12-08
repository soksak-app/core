// Checks that the temporary-folder audit names the soksak- entries that a command leaves and passes a command that leaves none.
import assert from 'node:assert/strict';
import { existsSync, mkdtempSync, readdirSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { audit, leftovers } from '../check-temp-files.mjs';

// The command under the audit: the tracked fixture program that creates, removes or leaves folders in the temporary folder of the
// system as Node reads it, or ends with a status.
const ENTRIES = fileURLToPath(new URL('./fixtures/check-temp-files/temp-entries.mjs', import.meta.url));
const node = process.execPath;

function parent(t) {
  const folder = mkdtempSync(join(tmpdir(), 'temp-check-test-'));
  t.after(() => rmSync(folder, { recursive: true }));
  return folder;
}

test('the leftovers are the soksak- entries except the window-check configuration folders', () => {
  assert.deepEqual(leftovers(['soksak-b-1', 'soksak-check-tauriv2', 'other', 'soksak-check-x', 'soksak-a-1']),
    ['soksak-a-1', 'soksak-b-1']);
});

test('a command that leaves a soksak- folder fails the audit and the folder is named', { timeout: 10000 }, async (t) => {
  const lines = [];
  const where = parent(t);
  const status = await audit(node, [ENTRIES, 'leave', 'soksak-left-1', 'soksak-check-kept'], { write: (line) => lines.push(line), parent: where });
  assert.equal(status, 1);
  assert.equal(lines.filter((line) => line.startsWith('TEMP LEFT ')).length, 1);
  assert.match(lines[0], new RegExp(`^TEMP LEFT ${RegExp.escape(join(where, 'temp-check-'))}[^/\\\\]+${RegExp.escape(join('/', 'soksak-left-1'))}$`));
  assert.match(lines.at(-1), new RegExp(`^TEMP FAIL ${RegExp.escape(node)} .* left 1 soksak- entries`));
});

test('a command that removes its folders passes and the audit removes its own folder', { timeout: 10000 }, async (t) => {
  const lines = [];
  const where = parent(t);
  const status = await audit(node, [ENTRIES, 'remove', 'soksak-done-1'], { write: (line) => lines.push(line), parent: where });
  assert.equal(status, 0);
  assert.match(lines.at(-1), /^TEMP PASS /);
  assert.deepEqual(readdirSync(where), []);
});

test('a command that fails fails the audit with its status', { timeout: 10000 }, async (t) => {
  const lines = [];
  assert.equal(await audit(node, [ENTRIES, 'exit', '3'], { write: (line) => lines.push(line), parent: parent(t) }), 1);
  assert.equal(lines.at(-1), `TEMP ${node} ${ENTRIES} exit 3 exited with 3`);
});

test('a command that cannot start is an error that names it', { timeout: 10000 }, async (t) => {
  const where = parent(t);
  await assert.rejects(() => audit(join(where, 'missing'), [], { write: () => {}, parent: where }), /^Error: check-temp-files: .*missing could not start: /);
  assert.equal(existsSync(join(where, 'missing')), false);
});
