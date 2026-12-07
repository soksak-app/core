// A temporary folder of a run that is removed when the run ends: by its owner when the run returns or throws, and here when the
// run is ended by SIGINT, SIGTERM or SIGHUP, which skip the `finally` of the owner. After the removal the signal ends the process
// as it would have, so the caller sees the same exit.
import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { isAbsolute, join, relative, sep } from 'node:path';

const SIGNALS = ['SIGINT', 'SIGTERM', 'SIGHUP'];

/**
 * Creates a folder with the name prefix `prefix` and mode 0700 in `parent`, by default the temporary folder. `remove` removes it and its
 * signal handlers.
 */
export function temporaryFolder(prefix, parent = tmpdir()) {
  const path = mkdtempSync(join(parent, prefix));
  const handlers = new Map();
  const remove = () => {
    for (const [signal, handler] of handlers) process.removeListener(signal, handler);
    handlers.clear();
    rmSync(path, { recursive: true, force: true });
  };
  for (const signal of SIGNALS) {
    const handler = () => {
      remove();
      process.kill(process.pid, signal);
    };
    handlers.set(signal, handler);
    process.once(signal, handler);
  }
  return { path, remove };
}

/**
 * Returns `path` when it and the folder `folder` are absolute paths and `path` names an entry inside `folder`, and throws with both
 * paths otherwise. A process removes a path that another process printed or an application replied with only through this check: a
 * process that ended before it wrote a path prints none, the folder of an empty path is the current folder, and a recursive removal
 * of it removes every file of the folder in which the process runs.
 */
export function pathInside(path, folder) {
  const inside = typeof path === 'string' && isAbsolute(path) && isAbsolute(folder) ? relative(folder, path) : '';
  if (inside === '' || inside === '..' || inside.startsWith(`..${sep}`) || isAbsolute(inside)) {
    throw new Error(`${JSON.stringify(path)} is no absolute path inside ${folder}`);
  }
  return path;
}
