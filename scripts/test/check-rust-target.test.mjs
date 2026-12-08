// Verifies the check of an installed Rust target (scripts/check-rust-target.mjs), which check-windows-rust runs before it checks the
// Rust host library for the Windows target.
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import test from 'node:test';
import { fileURLToPath } from 'node:url';

import { missingTarget } from '../check-rust-target.mjs';

const COMMAND = fileURLToPath(new URL('../check-rust-target.mjs', import.meta.url));

test('an installed target is a line of the listing of rustup, in the line ends of any system', () => {
  assert.equal(missingTarget('aarch64-apple-darwin\nx86_64-pc-windows-msvc\n', 'x86_64-pc-windows-msvc'), undefined);
  assert.equal(missingTarget('aarch64-apple-darwin\r\nx86_64-pc-windows-msvc\r\n', 'x86_64-pc-windows-msvc'), undefined);
});

test('a target that is not a whole line of the listing is missing, and the error names the command that installs it', () => {
  const error = 'the Rust target x86_64-pc-windows-msvc is not installed; run rustup target add x86_64-pc-windows-msvc';
  assert.equal(missingTarget('aarch64-apple-darwin\n', 'x86_64-pc-windows-msvc'), error);
  assert.equal(missingTarget('x86_64-pc-windows-msvc-extra\n', 'x86_64-pc-windows-msvc'), error);
  assert.equal(missingTarget('', 'x86_64-pc-windows-msvc'), error);
});

test('the command refuses other arguments than a rustup and a target', () => {
  const result = spawnSync(process.execPath, [COMMAND, 'rustup'], { encoding: 'utf8' });
  assert.equal(result.status, 2);
  assert.equal(result.stderr, 'usage: node scripts/check-rust-target.mjs <rustup> <target>\n');
});
