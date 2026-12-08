// Checks that rustup has a Rust target installed, without installing it: a check of make does not change the toolchain. It runs
// on every system without sh, because the make of Windows runs a recipe line without sh (docs/spec/verification.md#node-programs).
// Usage: node scripts/check-rust-target.mjs <rustup> <target>
import { execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

/** The error of a missing `target` in the output of `rustup target list --installed`, or undefined when it is installed. */
export function missingTarget(listing, target) {
  return listing.split(/\r?\n/).includes(target) ? undefined : `the Rust target ${target} is not installed; run rustup target add ${target}`;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const args = process.argv.slice(2);
  if (args.length !== 2) {
    process.stderr.write('usage: node scripts/check-rust-target.mjs <rustup> <target>\n');
    process.exit(2);
  }
  const [rustup, target] = args;
  const error = missingTarget(execFileSync(rustup, ['target', 'list', '--installed'], { encoding: 'utf8' }), target);
  if (error !== undefined) {
    process.stderr.write(`${error}\n`);
    process.exit(1);
  }
}
