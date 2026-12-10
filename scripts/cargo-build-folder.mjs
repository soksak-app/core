// The folder that cargo builds the programs of the repository into, which the tests that run a built program read
// (docs/operations/examples.md#build).
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

/** The root of the repository, whose target folder cargo builds into. */
const ROOT = fileURLToPath(new URL("..", import.meta.url));

/**
 * The build folder of cargo: CARGO_TARGET_DIR of `env` when it is set, read from `cwd` when it is relative as cargo reads it, and the
 * target folder of the repository otherwise. The repository sets no build.target-dir in a cargo configuration.
 */
export function cargoBuildFolder({ env = process.env, cwd = process.cwd() } = {}) {
  const folder = env.CARGO_TARGET_DIR;
  return folder ? resolve(cwd, folder) : join(ROOT, "target");
}

/** The built program `name` of the profile `profile` in the build folder. */
export function builtProgram(name, { profile = "debug", ...options } = {}) {
  return join(cargoBuildFolder(options), profile, name);
}
