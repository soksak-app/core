// The gpuikit runtime answers host.call projectClone with the project_clone command and its request, so a repository clone reaches the
// dispatch of the window as it does on the tauriv2 host (docs/spec/host-parity.md).
import assert from "node:assert/strict";
import test from "node:test";

const policyRead = { classes: { lifecycle: "error", input: "error", call: "error", io: "error", frame: "error" } };

test("gpuikit host.call projectClone sends the project_clone command with its request and returns its answer", async () => {
  const recorded = [];
  const request = { address: "https://example.test/repo.git", target: "/clones/repo" };
  const folder = { path: "/clones/repo" };
  globalThis.window = {
    __soksak: {
      call(command, args) {
        if (command === "log" && args.request.action === "policy-read") return Promise.resolve(policyRead);
        if (command === "log" && args.request.action === "clock") return Promise.resolve({ ts_us: 1_791_000_000_000_456, mono_ns: 5_000_000_789 });
        if (command === "log") return Promise.resolve(undefined);
        recorded.push([command, args]);
        return Promise.resolve(command === "project_clone" ? folder : command === "view_source_origins" ? { floor: 0, views: {} } : undefined);
      },
      on: () => Promise.resolve(() => null),
      event: () => {},
      onStream: () => {},
      stream: () => {},
    },
  };
  globalThis.location = { search: "?id=s1" };
  const { host } = await import("../runtime/index.js?test=project-clone-call");
  const answer = await host.call("projectClone", request);
  assert.deepEqual(recorded.filter(([command]) => command === "project_clone"), [["project_clone", { request }]]);
  assert.deepEqual(answer, folder);
});
