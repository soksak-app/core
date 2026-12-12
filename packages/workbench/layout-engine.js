// The layout engine of spec surfaces, the one crate packages/layout built for wasm32 (docs/spec/spec-layout.md, F2183): its plain ABI
// (alloc, solve, free over one byte buffer) for the page and mygo, which call the module the same way.

/**
 * Returns the solver of the module of bytes wasm: solve(input) gives {rects} or {error} of the input {tree, seat, measure}, exactly as the
 * native crate gives them.
 */
export async function layoutEngine(wasm) {
  const { instance } = await WebAssembly.instantiate(wasm, {});
  const { memory, soksak_layout_alloc: alloc, soksak_layout_solve: run, soksak_layout_free: free } = instance.exports;
  const encoder = new TextEncoder();
  const decoder = new TextDecoder();
  return {
    solve(input) {
      const bytes = encoder.encode(JSON.stringify(input));
      const place = alloc(bytes.length);
      new Uint8Array(memory.buffer, place, bytes.length).set(bytes);
      // The answer is packed as (place << 32) | length in a 64-bit integer, a BigInt of the host.
      const packed = run(place, bytes.length);
      const at = Number(packed >> 32n);
      const length = Number(packed & 0xffffffffn);
      const answer = JSON.parse(decoder.decode(new Uint8Array(memory.buffer, at, length)));
      free(at, length);
      return answer;
    },
  };
}
