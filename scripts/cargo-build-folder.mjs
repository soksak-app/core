// The folder that cargo builds the programs of the repository into, which the tests that run a built program read
// (docs/operations/examples.md#build).
import { join } from "node:path";
import { fileURLToPath } from "node:url";

/** The root of the repository, whose target folder cargo builds into. */
const ROOT = fileURLToPath(new URL("..", import.meta.url));

/** The build folder of cargo: the target folder of the repository. */
export function cargoBuildFolder() {
  return join(ROOT, "target");
}

/** The built program `name` of the profile `profile` in the build folder. */
export function builtProgram(name, { profile = "debug", ...options } = {}) {
  return join(cargoBuildFolder(options), profile, name);
}
