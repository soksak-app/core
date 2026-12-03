// The declared Linux application artifact: the executable that cargo or go writes into the build output (docs/spec/hosts.md#frontend-and-executables).
import { constants } from 'node:fs';
import { access, stat } from 'node:fs/promises';
import { dirname, join } from 'node:path';

/** The executable of application `app` in the build output `folder`, `<folder>/sok-<app>`. */
export function applicationArtifact(folder, app) {
  return join(folder, `sok-${app}`);
}

/** The application is the artifact itself, and the command line `sok` is the executable `sok` of the same build output. */
export function applicationExecutables(artifact) {
  return { application: artifact, sok: join(dirname(artifact), 'sok') };
}

/**
 * Verifies that the executable `artifact` is a regular file that this user can run, and rejects with an error that names the
 * executable and the reason otherwise. A Linux build signs no executable, so no signature tells a complete file from a partial
 * one; cargo links an executable under target/<profile>/deps and places it at target/<profile>/<name> by a hard link only after the
 * link ends, so the declared path names either the previous complete executable or the new one.
 */
export async function verifyApplicationArtifact(artifact) {
  try {
    const status = await stat(artifact);
    if (!status.isFile()) throw new Error('it is not a regular file');
    await access(artifact, constants.X_OK);
  } catch (error) {
    throw new Error(`the executable ${artifact} does not verify: ${error.message}`);
  }
}
