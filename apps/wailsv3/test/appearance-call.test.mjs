// The Wails runtime answers host.call appearance with the Go binding of the same name, so the page reads the mode of the application
// appearance as the tauriv2 page does (docs/spec/hosts.md#application-appearance).
import assert from "node:assert/strict";
import test from "node:test";

const policyRead = { classes: { lifecycle: "error", input: "error", call: "error", io: "error", frame: "error" } };

test("wailsv3 host.call appearance sends the Appearance binding and returns its answer", async () => {
  const recorded = [];
  globalThis.window = {
    __soksakNative: {
      call(method, args) {
        if (method === "Log") return Promise.resolve(policyRead);
        recorded.push([method, args]);
        return Promise.resolve(method === "Appearance" ? { mode: "dark" } : undefined);
      },
      on() { return () => {}; },
    },
  };
  globalThis.location = { search: "?id=s1" };
  const { host } = await import("../runtime/index.js?test=appearance-call");
  recorded.length = 0;
  assert.deepEqual(await host.call("appearance"), { mode: "dark" });
  assert.deepEqual(recorded.filter(([method]) => method === "Appearance"), [["Appearance", []]]);
});
