// Builds the one resolver of spec surfaces (packages/resolve, docs/spec/plugin-ui.md#the-resolver, F2190) for wasm32 and returns the path
// of the module.
//
//   node scripts/resolve-wasm.mjs   prints the path of the module
import { crateWasm } from "./crate-wasm.mjs";
import { isProgram } from "./program.mjs";

/** Builds the module of the resolver of the workspace at root and returns its path. */
export const resolveWasm = (root) => crateWasm("soksak-resolve", "spec_resolve", root);

if (isProgram(import.meta.url)) console.log(resolveWasm());
