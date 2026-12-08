// The cargo that the scripts and the checks of the repository start. The Makefile exports CARGO, the cargo that it resolved, and
// cargo sets CARGO for the processes that it starts, so CARGO comes first. Without it the order is the order of the Makefile: the
// cargo folder of rustup, $CARGO_HOME/bin or ~/.cargo/bin when CARGO_HOME is not set, before PATH, so the rustup proxy, which
// selects the toolchain of rust-toolchain.toml, runs instead of another cargo of PATH. A shell that did not read the profile of
// rustup has no cargo folder in its PATH (docs/operations/examples.md). A folder holds cargo as the system finds a program in it
// (programInFolder): on Windows rustup installs cargo.exe. Each variable is read as the system reads it (environmentValue): on Windows
// a copy of process.env names the search path Path.
import { accessSync, constants, statSync } from "node:fs";
import { homedir } from "node:os";
import { delimiter, join } from "node:path";
import { environmentValue, programInFolder } from "./platform/platform.mjs";

function executable(file) {
  try {
    accessSync(file, constants.X_OK);
    return statSync(file).isFile();
  } catch {
    return false;
  }
}

/** The path of cargo for the environment `env`. A CARGO that is no executable file and no cargo at all are errors. */
export function cargoCommand(env = process.env) {
  const cargo = environmentValue(env, "CARGO");
  if (cargo) {
    if (!executable(cargo)) throw new Error(`CARGO names ${cargo}, which is no executable file`);
    return cargo;
  }
  const toolchain = join(environmentValue(env, "CARGO_HOME") || join(environmentValue(env, "HOME") || homedir(), ".cargo"), "bin");
  // default: an environment without PATH names no folder of PATH, and no cargo there is reported below.
  for (const folder of [toolchain, ...(environmentValue(env, "PATH") ?? "").split(delimiter).filter(Boolean)]) {
    const file = programInFolder(folder, "cargo", env);
    if (file !== null) return file;
  }
  throw new Error(`cargo is in neither ${toolchain} nor PATH; rustup installs it in $CARGO_HOME/bin`);
}
