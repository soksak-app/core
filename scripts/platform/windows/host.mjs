// The processor of a Windows computer for the audit of the build environment (scripts/check-tools.mjs). The module imports only
// modules of Node, so the audit reads it before the install of the dependencies.
import { machine } from 'node:os';

/** The processor of the computer as a value of process.arch: `x64`, the one processor of Windows that the build supports, or null. */
export function hostArchitecture() {
  return machine() === 'x86_64' ? 'x64' : null;
}
