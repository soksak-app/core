// Builds the one layout engine of spec surfaces (packages/layout, docs/spec/spec-layout.md, F2183) for wasm32 and returns the path of the
// module, so a test of the page or of mygo runs on a clean checkout: cargo builds the module into its target folder, and builds nothing
// when it is current. make build-layout-wasm stages the same module for the apps.
//
//   node scripts/layout-wasm.mjs   prints the path of the module
import { crateWasm } from "./crate-wasm.mjs";
import { isProgram } from "./program.mjs";

/** Builds the module of the layout engine of the workspace at root and returns its path. */
export const layoutWasm = (root) => crateWasm("soksak-layout", "soksak_layout", root);

if (isProgram(import.meta.url)) console.log(layoutWasm());
