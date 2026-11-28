// The gpuikit runtime answers host.call motion with the command of the same name, so the reduced motion override of the window reaches the
// page as it does on the tauriv2 host (docs/spec/host-parity.md).
import assert from "node:assert/strict";
import test from "node:test";

const policyRead = { classes: { lifecycle: "error", input: "error", call: "error", io: "error", frame: "error" } };

test("gpuikit host.call motion sends the motion command and returns its answer", async () => {
  const recorded = [];
  globalThis.window = {
    __soksak: {
      call(command, args) {
        if (command === "log" && args.request.action === "policy-read") return Promise.resolve(policyRead);
        if (command === "log" && args.request.action === "clock") return Promise.resolve({ ts_us: 1_791_000_000_000_456, mono_ns: 5_000_000_789 });
        if (command === "log") return Promise.resolve(undefined);
        recorded.push([command, args]);
        return Promise.resolve(command === "motion" ? { reduce: null } : command === "view_source_origins" ? { floor: 0, views: {} } : undefined);
      },
      on: () => Promise.resolve(() => null),
      event: () => {},
      onStream: () => {},
      stream: () => {},
    },
  };
  globalThis.location = { search: "?id=s1" };
  const { host } = await import("../runtime/index.js?test=motion-call");
  const answer = await host.call("motion");
  assert.deepEqual(recorded.filter(([command]) => command === "motion"), [["motion", {}]]);
  assert.deepEqual(answer, { reduce: null });
});
