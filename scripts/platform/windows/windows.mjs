// The Windows implementation of the platform operations of scripts/platform/platform.js. The selector loads this module only when an
// operation runs for the platform `win32`; an operation that this module does not export throws PlatformOperationNotImplemented.
import { statSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { extname } from 'node:path';

export { applicationArtifact, applicationExecutables, verifyApplicationArtifact } from './artifacts.mjs';
export { listProcesses, quitApplication, waitForLockRelease } from './end-to-end.mjs';
export { openDisplaySession, removeEndedDisplaySession } from './session.mjs';

/** The program file of the declared executable `path`: the path with `.exe`, the name that go build and cargo write for Windows. */
/** The native layer of the main-thread audit: none, since the hosts of Windows call Win32 from their Go and Rust code. */
export function mainThreadLayer() {
  return null;
}

export function programFile(path) {
  return `${path}.exe`;
}

// The program extensions when PATHEXT is not set: the extensions that the command processor runs by default, as
// defaultProgramExtensions of the Go platform of sok.
const DEFAULT_PROGRAM_EXTENSIONS = '.COM;.EXE;.BAT;.CMD';

/**
 * Whether `path` is a regular file whose extension is a program extension of PATHEXT, without regard to letter case: Windows keeps no
 * execute bit, and the command processor and the search of a program run a file by its extension.
 */
export function executableFile(path, { env = process.env } = {}) {
  const extension = extname(path).toUpperCase();
  if (extension === '' || extension === '.') return false;
  const listed = (env.PATHEXT || DEFAULT_PROGRAM_EXTENSIONS).split(';').map((item) => item.toUpperCase());
  if (!listed.includes(extension)) return false;
  try {
    return statSync(path).isFile();
  } catch {
    return false;
  }
}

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
