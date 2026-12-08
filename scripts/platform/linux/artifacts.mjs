// The declared Linux application artifact: the application folder that the build writes (docs/spec/installation.md#application-forms).
import { constants } from 'node:fs';
import { access, readdir, readFile, stat } from 'node:fs/promises';
// The paths of a macOS or Linux application are POSIX paths on every computer, as the Windows paths of windows/artifacts.mjs are.
import { join } from 'node:path/posix';

/** The shared object of packages/native that the executable of the folder loads through its run path `$ORIGIN`. */
export const NATIVE_LIBRARY = 'libsoksak-linux.so';

/**
 * The web process extension of packages/native, relative to the folder of its shared object, where the library looks for it
 * (packages/native/src/platform/linux/web_process_extension.h).
 */
export const WEB_PROCESS_EXTENSION = 'web-process/libsoksak-linux-web-process.so';

/** The application folder of application `app` in the build output `folder`, `<folder>/<app>/soksak`. */
export function applicationArtifact(folder, app) {
  return join(folder, app, 'soksak');
}

/** The application `sok-<app>` and the command line `sok` of the application folder `artifact`, both in the folder itself. */
export function applicationExecutables(artifact, app) {
  return { application: join(artifact, `sok-${app}`), sok: join(artifact, 'sok') };
}

/** Rejects unless `path` is a regular file, and unless this user can run it when `executable` is set. */
async function requireFile(path, executable) {
  if (!(await stat(path)).isFile()) throw new Error(`${path} is not a regular file`);
  if (executable) await access(path, constants.X_OK);
}

/**
 * Verifies that the application folder `artifact` holds what the application reads at run time: the file `version` with the
 * version and one newline, exactly one executable `sok-<host>`, the executable `sok`, the shared object of packages/native and its
 * web process extension.
 * It rejects with an error that names the folder and the reason otherwise. A Linux build signs no file, so the build writes
 * the folder beside it and replaces it after this check passes (scripts/platform/linux/prepare-app-folder.mjs).
 */
export async function verifyApplicationArtifact(artifact) {
  try {
    const version = join(artifact, 'version');
    const text = await readFile(version, 'utf8');
    if (!/^[^\s]+\n$/u.test(text)) {
      throw new Error(`${version}: the version file must hold the version and one newline, found ${JSON.stringify(text)}`);
    }
    const executables = (await readdir(artifact)).filter((name) => name.startsWith('sok-'));
    if (executables.length !== 1) {
      throw new Error(`the application folder holds ${executables.length} executables sok-<host>, not one`);
    }
    await requireFile(join(artifact, executables[0]), true);
    await requireFile(join(artifact, 'sok'), true);
    await requireFile(join(artifact, NATIVE_LIBRARY), false);
    await requireFile(join(artifact, WEB_PROCESS_EXTENSION), false);
  } catch (error) {
    throw new Error(`the application folder ${artifact} does not verify: ${error.message}`);
  }
}
