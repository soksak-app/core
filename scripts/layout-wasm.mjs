// Builds the module of the pure engines (packages/engine-wasm: the layout engine of docs/spec/spec-layout.md, F2183, and the placement
// rules, F2190) for wasm32 and returns its path, so a test of the page or of mygo runs on a clean checkout: cargo builds the module into its target folder, and builds nothing
// when it is current. make build-layout-wasm stages the same module for the apps.
//
//   node scripts/layout-wasm.mjs   prints the path of the module
import { execFileSync } from "node:child_process";
import { join } from "node:path";
import { cargoCommand } from "@soksak/window-check/cargo.mjs";
import { isProgram } from "./program.mjs";
import { urlPath } from "./url-path.mjs";

const ROOT = urlPath(new URL("../", import.meta.url));

/** The target folder of cargo for the workspace at root: CARGO_TARGET_DIR, the build.target-dir of its configuration or target/. */
function targetFolder(root) {
  const metadata = JSON.parse(execFileSync(cargoCommand(), ["metadata", "--format-version", "1", "--no-deps", "--locked"], { cwd: root, encoding: "utf8", maxBuffer: 1 << 26 }));
  if (typeof metadata.target_directory !== "string" || metadata.target_directory === "") throw new Error("cargo metadata reports no target_directory");
  return metadata.target_directory;
}

/** Builds the module of the layout engine of the workspace at root and returns its path. */
export function layoutWasm(root = ROOT) {
  execFileSync(cargoCommand(), ["build", "--release", "--locked", "-q", "-p", "soksak-engine-wasm", "--lib", "--target", "wasm32-unknown-unknown"], { cwd: root, stdio: ["ignore", "ignore", "inherit"] });
  return join(targetFolder(root), "wasm32-unknown-unknown", "release", "soksak_engine_wasm.wasm");
}

if (isProgram(import.meta.url)) console.log(layoutWasm());
