// The layout engine as the tests of the cases run it (README.md): the module built for wasm32 in Node and the native crate, each from the
// bytes of an input to the bytes of its answer, and the comparison of an answer with the rects of a case.
//
//   node packages/layout/css/engines.mjs < inputs   prints the answer of the native crate for each line of the standard input
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { cargoCommand } from "@soksak/window-check/cargo.mjs";
import { fileURLToPath } from "node:url";
import { isProgram } from "../../../scripts/program.mjs";

const ROOT = fileURLToPath(new URL("../../../", import.meta.url));

/** The solver of the module of bytes wasm: the text of an answer for the text of an input, which the module reads as its UTF-8 bytes. */
export async function wasmSolver(wasm) {
  const { instance } = await WebAssembly.instantiate(wasm, {});
  const { memory, soksak_layout_alloc: alloc, soksak_layout_solve: solve, soksak_layout_free: free } = instance.exports;
  return (text) => {
    const bytes = new TextEncoder().encode(text);
    const place = alloc(bytes.length);
    new Uint8Array(memory.buffer, place, bytes.length).set(bytes);
    // The answer is packed as (place << 32) | length.
    const packed = solve(place, bytes.length);
    const [at, length] = [Number(packed >> 32n), Number(packed & 0xffffffffn)];
    const answer = new TextDecoder().decode(new Uint8Array(memory.buffer, at, length));
    free(at, length);
    return answer;
  };
}

/** The texts of the answers of the native crate (examples/layout_solve.rs) for the texts of inputs, none of which holds a line break. */
export function nativeAnswers(texts) {
  if (texts.some((text) => text.includes("\n"))) throw new Error("an input holds a line break");
  const out = execFileSync(cargoCommand(), ["run", "--release", "--locked", "-q", "-p", "soksak-layout", "--example", "layout_solve"],
    { cwd: ROOT, encoding: "utf8", input: texts.map((text) => `${text}\n`).join(""), maxBuffer: 1 << 28, stdio: ["pipe", "pipe", "inherit"] });
  return out.split("\n").slice(0, -1);
}

/** The text of the input of a case. */
export const inputText = ({ tree, seat, measure }) => JSON.stringify({ tree, seat, measure });

/** The most that a number of an answer differs from Chrome: a step of the grid of Chrome (README.md). */
export const STEP = 1 / 64;

/** The differences of an answer from the rects of a case, one text each: a missing place, a place of a node of none, a number. */
export function differences({ rects }, text) {
  const answer = JSON.parse(text);
  if (answer.error !== undefined) return [`refused: ${answer.error}`];
  const found = [];
  for (const [id, want] of Object.entries(rects)) {
    const got = answer.rects[id];
    if (want === null || got === undefined) {
      if (want !== null) found.push(`${id} has no rect`);
      else if (got !== undefined) found.push(`${id} has a rect and no box`);
      continue;
    }
    for (const [key, value] of Object.entries(want)) if (!(Math.abs(got[key] - value) <= STEP)) found.push(`${id} ${key} ${got[key]}, Chrome ${value}`);
  }
  for (const id of Object.keys(answer.rects)) if (!(id in rects)) found.push(`${id} is no node of the case`);
  return found;
}

if (isProgram(import.meta.url)) for (const answer of nativeAnswers(readFileSync(0, "utf8").replace(/\n$/, "").split("\n"))) console.log(answer);
