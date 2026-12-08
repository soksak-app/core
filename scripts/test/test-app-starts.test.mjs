// The start checks of several applications: each runs in a run of its own, every run runs after a failed one, and the failed runs
// are named.
import assert from 'node:assert/strict';
import test from 'node:test';
import { runStartChecks, startArguments } from '../test-app-starts.mjs';

test('every start check runs in order, also after a failed one, and the failed applications are returned and named', () => {
  const ran = [];
  const lines = [];
  const statuses = new Map([['tauriv2', 0], ['wailsv3', 1], ['mygo', 0], ['gpuikit', 3]]);
  const failed = runStartChecks(['tauriv2', 'wailsv3', 'mygo', 'gpuikit'],
    { run: (application) => { ran.push(application); return statuses.get(application); }, write: (line) => lines.push(line) });
  assert.deepEqual(ran, ['tauriv2', 'wailsv3', 'mygo', 'gpuikit']);
  assert.deepEqual(failed, ['wailsv3', 'gpuikit']);
  assert.deepEqual(lines, ['FAIL: start check of wailsv3 (status 1)', 'FAIL: start check of gpuikit (status 3)']);
});

test('the start checks need at least one application', () => {
  assert.throws(() => runStartChecks([], { run: () => 0 }), /^Error: usage: node scripts\/test-app-starts\.mjs --script <script> <application>\.\.\.$/);
});

test('the arguments name the script of the e2e package before the applications', () => {
  assert.deepEqual(startArguments(['--script', 'test-app:start', 'tauriv2', 'wailsv3']), { script: 'test-app:start', applications: ['tauriv2', 'wailsv3'] });
  for (const argv of [[], ['tauriv2'], ['--script', 'test-app:start'], ['--script', '--application', 'tauriv2']]) {
    assert.throws(() => startArguments(argv), /^Error: usage: node scripts\/test-app-starts\.mjs --script <script> <application>\.\.\.$/);
  }
});
