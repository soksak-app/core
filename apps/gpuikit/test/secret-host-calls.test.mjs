// The gpuikit runtime sends the secret host calls to the command of the same name with the plugin, key and value of the request, as the
// Wails page does with its Go bindings and the tauriv2 runtime does (docs/spec/host-contract.md#contract-cases, settings.secret.host-calls).
import assert from "node:assert/strict";
import test from "node:test";

const policyRead = { classes: { lifecycle: "error", input: "error", call: "error", io: "error", frame: "error" } };

// contract: settings.secret.host-calls
test("gpuikit host.call sends each secret host call to its command with the request", async () => {
  const calls = [];
  globalThis.window = {
    __soksak: {
      call(command, args) {
        if (command === "log" && args.request.action === "policy-read") return Promise.resolve(policyRead);
        if (command === "log") return Promise.resolve(undefined);
        calls.push([command, args]);
        return Promise.resolve(command === "secret_get" ? { found: true, value: "x" } : undefined);
      },
      on: () => Promise.resolve(() => null),
      event: () => {},
      onStream: () => {},
      stream: () => {},
    },
  };
  globalThis.location = { search: "?id=s1" };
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
