// A host of the one resolver (packages/resolve) over its wasm32 module: mount gives a surface, and update runs its requests.
const encoder = new TextEncoder();
const decoder = new TextDecoder();

/** Instantiates the module bytes and returns mount(text), which throws the refusal of a spec, for the JSON text of a mount. */
export async function resolverOf(bytes) {
  const { instance: { exports } } = await WebAssembly.instantiate(bytes, {});
  const call = (run, text) => {
    const input = encoder.encode(text);
    const place = exports.spec_resolve_alloc(input.length);
    new Uint8Array(exports.memory.buffer, place, input.length).set(input);
    // The answer is packed as (place << 32) | length.
    const packed = BigInt.asUintN(64, run(place, input.length));
    const [at, length] = [Number(packed >> 32n), Number(packed & 0xffffffffn)];
    const answer = decoder.decode(new Uint8Array(exports.memory.buffer, at, length));
    exports.spec_resolve_free(at, length);
    return answer;
  };
  return (text) => {
    const { handle, error } = JSON.parse(call(exports.spec_resolve_mount, text));
    if (error !== undefined) throw new Error(error);
    return {
      /** The JSON text of the answer of the requests of the JSON text of an array. */
      updateText: (requests) => call((place, length) => exports.spec_resolve_update(handle, place, length), requests),
      update: (requests) => JSON.parse(call((place, length) => exports.spec_resolve_update(handle, place, length), JSON.stringify(requests))),
      drop: () => exports.spec_resolve_drop(handle),
    };
  };
}
