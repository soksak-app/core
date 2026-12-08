// The declared Windows application artifact: the application folder that the build writes (docs/spec/installation.md#application-forms).
import { existsSync, readFileSync, readdirSync, statSync } from 'node:fs';
import { join } from 'node:path';
import { join as windowsJoin } from 'node:path/win32';

/** The application folder of application `app` in the build output `folder`, `<folder>\<app>\soksak`. */
export function applicationArtifact(folder, app) {
  return windowsJoin(folder, app, 'soksak');
}

/** The application `sok-<app>.exe` and the command line `sok.exe` of the application folder `artifact`, both in the folder itself. */
export function applicationExecutables(artifact, app) {
  return { application: windowsJoin(artifact, `sok-${app}.exe`), sok: windowsJoin(artifact, 'sok.exe') };
}

/** Throws unless `path` is a regular file. */
function requireFile(path) {
  if (!existsSync(path) || !statSync(path).isFile()) throw new Error(`${path} is not a regular file`);
}

/**
 * Verifies that the application folder `artifact` holds what a start reads: the file `version` with the version and one newline,
 * exactly one executable `sok-<host>.exe`,
 * the only entry whose name begins with `sok-`, and the command line `sok.exe`. It throws with an error that names the folder and the
 * reason otherwise. A debug build signs no file, so the build writes the folder beside it and replaces it after this check passes
 * (scripts/platform/windows/prepare-app-folder.mjs).
 */
export function verifyApplicationArtifact(artifact) {
  try {
    const version = join(artifact, 'version');
    requireFile(version);
    const text = readFileSync(version, 'utf8');
    if (!/^[^\s]+\n$/u.test(text)) {
      throw new Error(`${version}: the version file must hold the version and one newline, found ${JSON.stringify(text)}`);
    }
    const executables = readdirSync(artifact).filter((name) => name.startsWith('sok-'));
    if (executables.length !== 1 || !executables[0].endsWith('.exe')) {
      throw new Error(`the application folder holds ${JSON.stringify(executables)}, not one executable sok-<host>.exe`);
    }
    requireFile(join(artifact, executables[0]));
    requireFile(join(artifact, 'sok.exe'));
  } catch (error) {
    throw new Error(`the application folder ${artifact} does not verify: ${error.message}`);
  }
}
