// Copies an executable that cargo built from the target folder that cargo metadata reports: CARGO_TARGET_DIR, the build.target-dir
// of the cargo configuration, or target/ of the workspace (docs/operations/examples.md#build). It is cargo-copy of the Makefile for
// the make file of Windows, whose cmd.exe has no command substitution to read that folder (make/platform/windows/windows.mk).
import { execFileSync } from "node:child_process";
import { copyFileSync } from "node:fs";
import { isAbsolute, join } from "node:path";
import { parseArgs } from "node:util";
import { cargoCommand } from "@soksak/window-check/cargo.mjs";

/** The target folder that `cargo metadata` reports for the workspace of `cwd`; a report without an absolute folder is an error. */
export function cargoTargetFolder({ cwd = process.cwd(), env = process.env } = {}) {
  const output = execFileSync(cargoCommand(env), ["metadata", "--format-version", "1", "--no-deps", "--locked"],
    { cwd, env, encoding: "utf8", maxBuffer: 1 << 26 });
  const folder = JSON.parse(output).target_directory;
  if (typeof folder !== "string" || !isAbsolute(folder)) {
    throw new Error(`cargo metadata reports no absolute target_directory: ${JSON.stringify(folder)}`);
  }
  return folder;
}

/** Copies the executable `executable` that cargo built with the profile `profile` to `destination`. */
export function copyCargoExecutable(executable, profile, destination, options = {}) {
  copyFileSync(join(cargoTargetFolder(options), profile, executable), destination);
}

function main(args) {
  const { values, positionals } = parseArgs({
    args,
    options: { executable: { type: "string" }, profile: { type: "string" }, to: { type: "string" } },
    allowPositionals: true,
    strict: true,
  });
  if (positionals.length > 0 || !values.executable || !values.profile || !values.to) {
    throw new Error("usage: copy-cargo-executable.mjs --executable NAME --profile debug|release --to PATH");
  }
  copyCargoExecutable(values.executable, values.profile, values.to);
}

if (import.meta.main) {
  try {
    main(process.argv.slice(2));
  } catch (error) {
    console.error(`error: ${error.message}`);
    process.exitCode = 1;
  }
}
