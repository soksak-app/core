// The case of the language adapters that needs an end by a signal, which only macOS and Linux have: on Windows a process that is
// killed ends with an exit code and no signal. Its folder declares it for macOS and Linux.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { join } from 'node:path';
import { discoverLanguageCases, runLanguageCases } from '../../../language-test-adapters.mjs';

// The emitter program of the fixtures of the language adapter tests (see fixtures/language-adapters/emit.mjs).
const emit = join(import.meta.dirname, '..', '..', 'fixtures', 'language-adapters', 'emit.mjs');

test('a case that a signal ends fails as crashed with the signal', async () => {
  // A signal ends the case, whichever it is. SIGKILL leaves no crash report on the machine, as SIGABRT does at each run.
  const cases = discoverLanguageCases({ cases: [
    { id: 'crash', language: 'go', command: process.execPath, args: [emit, '--signal', 'SIGKILL'], timeoutMs: 30_000 },
  ] });
  const result = await runLanguageCases(cases);
  assert.equal(result.status, 'fail');
  assert.match(result.cases.find((item) => item.id === 'crash').errors.join(' '), /process crashed with SIGKILL/);
});
