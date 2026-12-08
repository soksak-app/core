// The Windows implementation of the platform operations of scripts/platform/platform.js. The selector loads this module only when an
// operation runs for the platform `win32`; an operation that this module does not export throws PlatformOperationNotImplemented.
import { tmpdir } from 'node:os';

export { applicationArtifact, applicationExecutables, verifyApplicationArtifact } from './artifacts.mjs';
export { listProcesses, quitApplication, waitForLockRelease } from './end-to-end.mjs';
export { openDisplaySession, removeEndedDisplaySession } from './session.mjs';

/** The folder of the temporary folders of a test run: Windows has no limit of a socket path, so it keeps its temporary folder. */
export function processFolderRoot() {
  return tmpdir();
}

/**
 * The variables of the temporary folder of a process of a test run. No library of Windows reads TMPDIR: Node's os.tmpdir() reads TEMP
 * and then TMP, and GetTempPath2W, which Go's os.TempDir and Rust's std::env::temp_dir call, reads TMP and then TEMP. TMPDIR, which the
 * checks of the repository read, ends with the separator of the system, as it ends with `/` on macOS and Linux.
 */
export function temporaryFolderVariables(folder) {
  return { TMPDIR: `${folder}\\`, TEMP: folder, TMP: folder };
}
