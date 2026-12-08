// The program files of macOS and Linux (docs/spec/sidecars.md#executable-file), which the implementations of both systems export.
import { accessSync, constants, statSync } from 'node:fs';

/** The program file of the declared executable `path`: the path itself, as the build tools of a unix system name it. */
export function programFile(path) {
  return path;
}

/** Whether `path` is a regular file that the current user may execute: its execute bit is set for the user. */
export function executableFile(path) {
  try {
    accessSync(path, constants.X_OK);
    return statSync(path).isFile();
  } catch {
    return false;
  }
}
