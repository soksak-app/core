// The Wails runtime answers host.call motion with the Go binding Motion, so the reduced motion override of the window reaches the page
// as it does on the gpuikit host (docs/spec/host-parity.md).
import assert from "node:assert/strict";
import test from "node:test";

test("wailsv3 host.call motion sends the Motion binding and returns its answer", async () => {
  const recorded = [];
  globalThis.window = {
    __soksakNative: {
      call(method, args) {
        if (method === "Log") return Promise.resolve({ classes: { lifecycle: "error", input: "error", call: "error", io: "error", frame: "error" } });
        recorded.push([method, args]);
        return Promise.resolve(method === "Motion" ? { reduce: null } : undefined);
      },
      on() { return () => {}; },
    },
  };
  globalThis.location = { search: "?id=s1" };
  const { host } = await import("../runtime/index.js?test=motion-call");
  recorded.length = 0;
  assert.deepEqual(await host.call("motion"), { reduce: null });
  assert.deepEqual(recorded.filter(([method]) => method === "Motion"), [["Motion", []]]);
});
