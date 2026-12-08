// The processor of a Linux computer for the audit of the build environment (scripts/check-tools.mjs). The module imports only modules
// of Node, so the audit reads it before the install of the dependencies.
import { machine } from 'node:os';

const ARCHITECTURES = new Map([['aarch64', 'arm64'], ['arm64', 'arm64'], ['x86_64', 'x64']]);

/** The processor of the computer as a value of process.arch, `arm64` or `x64`, or null for another processor. */
export function hostArchitecture() {
  return ARCHITECTURES.get(machine()) ?? null;
}
