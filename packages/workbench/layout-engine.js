// The layout engine of spec surfaces, the one crate packages/layout built for wasm32 (docs/spec/spec-layout.md, F2183): its plain ABI
// (alloc, solve, free over one byte buffer) for the page and mygo, which call the module the same way.

/**
 * Returns the solver of the module of bytes wasm: solve(input) gives {rects} or {error} of the input {tree, seat, measure} or
 * {drawn, seat, lengths, measure}, exactly as the native crate gives them, and kinds and tokens are the kinds table of the engine.
 */
export async function layoutEngine(wasm) {
  const { instance } = await WebAssembly.instantiate(wasm, {});
  const { memory, soksak_layout_alloc: alloc, soksak_layout_solve: run, soksak_layout_free: free, soksak_layout_kinds: table } = instance.exports;
  const encoder = new TextEncoder();
  const decoder = new TextDecoder();
  /** The JSON value of the bytes at the packed (place << 32) | length, which it frees. */
  const answerOf = (packed) => {
    const at = Number(packed >> 32n);
    const length = Number(packed & 0xffffffffn);
    const answer = JSON.parse(decoder.decode(new Uint8Array(memory.buffer, at, length)));
    free(at, length);
    return answer;
  };
  const { kinds, tokens } = answerOf(table());
  return {
    /** The kinds table that the engine embeds (packages/layout/kinds.json): the look of each kind, whether it holds children. */
    kinds,
    /** The names of the lengths that the looks of the kinds table read, whose values the page gives with each drawn tree. */
    tokens,
    solve(input) {
      const bytes = encoder.encode(JSON.stringify(input));
      const place = alloc(bytes.length);
      new Uint8Array(memory.buffer, place, bytes.length).set(bytes);
      // The answer is packed as (place << 32) | length in a 64-bit integer, a BigInt of the host.
      return answerOf(run(place, bytes.length));
    },
  };
}
