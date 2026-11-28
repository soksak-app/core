// The tauriv2 runtime answers host.call motion with the command of the same name, so the reduced motion override of the window reaches
// the page as it does on the gpuikit host (docs/spec/host-parity.md).
import assert from "node:assert/strict";
import test from "node:test";

test("tauriv2 host.call motion sends the motion command and returns its answer", async () => {
  const calls = [];
  globalThis.window = { __TAURI__: {
    core: { invoke: async (command, args) => { calls.push([command, args]); return command === "motion" ? { reduce: null } : null; } },
    event: { listen: async () => () => {} },
    webview: { getCurrentWebview: () => ({ label: "main" }) },
  } };
  globalThis.location = { search: "" };
  try {
    const { host } = await import("../runtime/index.js?test=motion-call");
    assert.deepEqual(await host.call("motion"), { reduce: null });
    assert.deepEqual(calls.filter(([command]) => command === "motion"), [["motion", {}]]);
  } finally {
    delete globalThis.window;
    delete globalThis.location;
  }
});
