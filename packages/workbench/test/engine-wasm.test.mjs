// The one wasm32 module of the pure engines (packages/engine-wasm, F2190): the names that it exports, and the placement rules in it against
// the native crate over the shared cases, byte for byte. The test builds the module and the native example with cargo.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { cargoCommand } from "@soksak/window-check/cargo.mjs";
import { layoutWasm } from "../../../scripts/layout-wasm.mjs";

const ROOT = fileURLToPath(new URL("../../../", import.meta.url));
const wasm = readFileSync(layoutWasm());
const { instance } = await WebAssembly.instantiate(wasm, {});

/** The answer of the module to the request text. */
function answer(text) {
  const { memory, soksak_placement_alloc: alloc, soksak_placement_answer: run, soksak_placement_free: free } = instance.exports;
  const bytes = new TextEncoder().encode(text);
  const place = alloc(bytes.length);
  new Uint8Array(memory.buffer, place, bytes.length).set(bytes);
  const packed = BigInt.asUintN(64, run(place, bytes.length));
  const [at, length] = [Number(packed >> 32n), Number(packed & 0xffffffffn)];
  const given = new TextDecoder().decode(new Uint8Array(memory.buffer, at, length));
  free(at, length);
  return given;
}

test("the module exports the functions of both engines and nothing else", () => {
  const functions = WebAssembly.Module.exports(new WebAssembly.Module(wasm)).filter(({ kind }) => kind === "function").map(({ name }) => name).sort();
  assert.deepEqual(functions, ["soksak_engine_abi", "soksak_layout_alloc", "soksak_layout_free", "soksak_layout_kinds", "soksak_layout_solve",
    "soksak_placement_alloc", "soksak_placement_answer", "soksak_placement_free"]);
  assert.equal(instance.exports.soksak_engine_abi(), 1);
});

test("the placement rules of the module give the bytes of the native crate", () => {
  const requests = ["card-grid", "card-grid-chrome"].flatMap((name) => JSON.parse(readFileSync(`${ROOT}docs/spec/cases/placement/${name}.json`, "utf8")).cases)
    .map(({ input }) => JSON.stringify({ run: "sizes", ...input }));
  requests.push("{}");
  const native = execFileSync(cargoCommand(), ["run", "--release", "--locked", "-q", "-p", "soksak-placement", "--example", "placement_answer"],
    { cwd: ROOT, input: `${requests.join("\n")}\n`, encoding: "utf8", maxBuffer: 1 << 26 }).trimEnd().split("\n");
  assert.equal(native.length, requests.length);
  for (const [index, request] of requests.entries()) assert.equal(answer(request), native[index]);
  assert.match(native.at(-1), /^\{"error":"placement: /);
});
