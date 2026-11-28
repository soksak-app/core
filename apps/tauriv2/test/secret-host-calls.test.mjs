// The tauriv2 runtime sends the secret host calls to the command of the same name with the plugin, key and value of the request, as the
// Wails page does with its Go bindings (docs/spec/host-contract.md#contract-cases, settings.secret.host-calls).
import assert from "node:assert/strict";
import test from "node:test";

// contract: settings.secret.host-calls
test("tauriv2 host.call sends each secret host call to its command with the request", async () => {
  const calls = [];
  globalThis.window = { __TAURI__: {
    core: { invoke: async (command, args) => { calls.push([command, args]); return command === "secret_get" ? { found: true, value: "x" } : null; } },
    event: { listen: async () => () => {} },
    webview: { getCurrentWebview: () => ({ label: "main" }) },
  } };
  globalThis.location = { search: "" };
  try {
    const { host } = await import("../runtime/index.js?test=secret-host-calls");
    const request = { plugin: "probe", key: "token", value: "x" };
    await host.call("secretSet", request);
    await host.call("secretGet", { plugin: "probe", key: "token" });
    await host.call("secretDelete", { plugin: "probe", key: "token" });
    assert.deepEqual(calls.map(([command]) => command), ["secret_set", "secret_get", "secret_delete"]);
    assert.deepEqual(calls[0][1], request);
    assert.deepEqual(calls[1][1], { plugin: "probe", key: "token" });
    assert.deepEqual(calls[2][1], { plugin: "probe", key: "token" });
  } finally {
    delete globalThis.window;
    delete globalThis.location;
  }
});
