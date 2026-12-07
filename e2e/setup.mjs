// Declares application binaries for window checks from the Cargo build output.
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import { APP_NAMES } from "@soksak/window-check/app.mjs";
import { cargoCommand } from "@soksak/window-check/cargo.mjs";
import { debugBinaries } from "./platform/platform.js";

export { debugBinaries };

/** Build output folder that cargo decides for the current folder. If it is not found, the run fails with that reason. */
export function targetDirectory() {
  // The error text is embedded in the error of this function, so cargo writes it without the terminal colors of CARGO_TERM_COLOR.
  const result = spawnSync(cargoCommand(), ["--color", "never", "metadata", "--format-version", "1", "--no-deps"], { encoding: "utf8" });
  if (result.error) throw new Error(`cargo metadata: ${result.error.message}`);
  if (result.status !== 0) throw new Error(`cargo metadata exited with ${result.status}: ${String(result.stderr).trim()}`);
  const directory = JSON.parse(result.stdout).target_directory;
  if (typeof directory !== "string" || !directory) throw new Error("cargo metadata reported no target_directory");
  return directory;
}

/** The limit of the core window-check setup: the declaration of the binaries. */
export const E2E_SETUP_LIMIT_MS = 300_000;

export async function globalSetup() {
  const { withSetupLimit } = await import("@soksak/window-check/session.mjs");
  await withSetupLimit("e2e setup", E2E_SETUP_LIMIT_MS, async () => {
    const variables = APP_NAMES.map(name => `SOKSAK_BINARY_${name.toUpperCase()}`);
    if (variables.every(variable => process.env[variable])) return;
    const declared = await debugBinaries(targetDirectory());
    for (const [variable, path] of Object.entries(declared)) process.env[variable] ??= path;
  });
}

if (process.argv[1] === fileURLToPath(import.meta.url)) await globalSetup();
