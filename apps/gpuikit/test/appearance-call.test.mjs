// The gpuikit runtime answers host.call appearance with the command of the same name, so the page reads the mode of the application
// appearance as the tauriv2 page does (docs/spec/hosts.md#application-appearance).
import assert from "node:assert/strict";
import test from "node:test";

const policyRead = { classes: { lifecycle: "error", input: "error", call: "error", io: "error", frame: "error" } };

test("gpuikit host.call appearance sends the appearance command and returns its answer", async () => {
  const recorded = [];
  globalThis.window = {
    __soksak: {
      call(command, args) {
        if (command === "log" && args.request.action === "policy-read") return Promise.resolve(policyRead);
        if (command === "log" && args.request.action === "clock") return Promise.resolve({ ts_us: 1_791_000_000_000_456, mono_ns: 5_000_000_789 });
        if (command === "log") return Promise.resolve(undefined);
        recorded.push([command, args]);
        return Promise.resolve(command === "appearance" ? { mode: "dark" } : command === "view_source_origins" ? { floor: 0, views: {} } : undefined);
      },
      on: () => Promise.resolve(() => null),
      event: () => {},
      onStream: () => {},
      stream: () => {},
    },
  };
  globalThis.location = { search: "?id=s1" };
  const { host } = await import("../runtime/index.js?test=appearance-call");
  assert.deepEqual(await host.call("appearance"), { mode: "dark" });
  assert.deepEqual(recorded.filter(([command]) => command === "appearance"), [["appearance", {}]]);
});
