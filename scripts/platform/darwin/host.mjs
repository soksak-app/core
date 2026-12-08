// The processor of a Mac for the audit of the build environment (scripts/check-tools.mjs). The module imports only modules of Node,
// so the audit reads it before the install of the dependencies.
import { execFileSync } from 'node:child_process';
import { machine } from 'node:os';

/**
 * The processor of the computer as a value of process.arch, `arm64` or `x64`, or null for another processor. A Node for x64 runs on
 * an Apple processor translated by Rosetta, where the machine is x86_64 and the value hw.optional.arm64 of sysctl is 1, so the
 * processor is arm64. An Intel Mac has no value hw.optional.arm64, for which sysctl fails, so its processor is x64.
 */
export function hostArchitecture() {
  const name = machine();
  if (name === 'arm64') return 'arm64';
  if (name !== 'x86_64') return null;
  let arm64;
  try {
    arm64 = execFileSync('sysctl', ['-n', 'hw.optional.arm64'], { encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] }).trim();
  } catch {
    return 'x64';
  }
  return arm64 === '1' ? 'arm64' : 'x64';
}
