import assert from "node:assert/strict";
import test from "node:test";

// The Wails page sends the secret host calls to the Go binding of the same name (docs/spec/host-contract.md#contract-cases,
// settings.secret.host-calls). Each call carries its plugin, key and value in one request object, as the Go Host methods take it.
// contract: settings.secret.host-calls
test("the Wails page sends each secret host call to its binding", async () => {
  const recorded = [];
  globalThis.window = {
    __soksakNative: {
      call(method, args) {
        if (method === "Log") return Promise.resolve({ classes: { lifecycle: "error", input: "error", call: "error", io: "error", frame: "error" } });
        recorded.push([method, args]);
        return Promise.resolve(method === "SecretGet" ? { found: true, value: "x" } : undefined);
      },
      on() { return () => {}; },
    },
  };
  globalThis.location = { search: "?id=s1" };
  const { host } = await import("../runtime/index.js");
  recorded.length = 0;

  const request = { plugin: "probe", key: "token", value: "x" };
  await host.call("secretSet", request);
  await host.call("secretGet", { plugin: "probe", key: "token" });
  await host.call("secretDelete", { plugin: "probe", key: "token" });

  assert.deepEqual(recorded.map(([method]) => method), ["SecretSet", "SecretGet", "SecretDelete"]);
  assert.deepEqual(recorded[0][1], [request]);
});
