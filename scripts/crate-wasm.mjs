// Builds a crate of the workspace for wasm32 and returns the path of the module, so a test of the page or of mygo runs on a clean
// checkout: cargo builds the module into its target folder, and builds nothing when it is current.
import { execFileSync } from "node:child_process";
import { join } from "node:path";
import { cargoCommand } from "@soksak/window-check/cargo.mjs";
import { urlPath } from "./url-path.mjs";

const ROOT = urlPath(new URL("../", import.meta.url));

/** The target folder of cargo for the workspace at root: CARGO_TARGET_DIR, the build.target-dir of its configuration or target/. */
function targetFolder(root) {
  const metadata = JSON.parse(execFileSync(cargoCommand(), ["metadata", "--format-version", "1", "--no-deps", "--locked"], { cwd: root, encoding: "utf8", maxBuffer: 1 << 26 }));
  if (typeof metadata.target_directory !== "string" || metadata.target_directory === "") throw new Error("cargo metadata reports no target_directory");
  return metadata.target_directory;
}

/** Builds the library module of the package crate of the workspace at root, and returns its path. */
export function crateWasm(crate, module, root = ROOT) {
  execFileSync(cargoCommand(), ["build", "--release", "--locked", "-q", "-p", crate, "--lib", "--target", "wasm32-unknown-unknown"], { cwd: root, stdio: ["ignore", "ignore", "inherit"] });
  return join(targetFolder(root), "wasm32-unknown-unknown", "release", `${module}.wasm`);
}
