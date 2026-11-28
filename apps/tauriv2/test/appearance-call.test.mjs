// The tauriv2 runtime answers host.call appearance with the command of the same name, so the page reads the mode of the application
// appearance (docs/spec/hosts.md#application-appearance).
import assert from "node:assert/strict";
import test from "node:test";

test("tauriv2 host.call appearance sends the appearance command and returns its answer", async () => {
  const calls = [];
  globalThis.window = { __TAURI__: {
    core: { invoke: async (command, args) => { calls.push([command, args]); return command === "appearance" ? { mode: "dark" } : null; } },
    event: { listen: async () => () => {} },
    webview: { getCurrentWebview: () => ({ label: "main" }) },
  } };
  globalThis.location = { search: "" };
  try {
    const { host } = await import("../runtime/index.js?test=appearance-call");
    assert.deepEqual(await host.call("appearance"), { mode: "dark" });
    assert.deepEqual(calls.filter(([command]) => command === "appearance"), [["appearance", {}]]);
  } finally {
    delete globalThis.window;
    delete globalThis.location;
  }
});
