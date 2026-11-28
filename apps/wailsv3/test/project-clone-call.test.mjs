// The Wails runtime answers host.call projectClone with the ProjectClone binding and its request, so a repository clone reaches the
// dispatch of the window as it does on the gpuikit host (docs/spec/host-parity.md).
import assert from "node:assert/strict";
import test from "node:test";

test("wailsv3 host.call projectClone sends the ProjectClone binding with its request and returns its answer", async () => {
  const recorded = [];
  const request = { address: "https://example.test/repo.git", target: "/clones/repo" };
  const folder = { path: "/clones/repo" };
  globalThis.window = {
    __soksakNative: {
      call(method, args) {
        if (method === "Log") return Promise.resolve({ classes: { lifecycle: "error", input: "error", call: "error", io: "error", frame: "error" } });
        recorded.push([method, args]);
        return Promise.resolve(method === "ProjectClone" ? folder : undefined);
      },
      on() { return () => {}; },
    },
  };
  globalThis.location = { search: "?id=s1" };
  const { host } = await import("../runtime/index.js?test=project-clone-call");
  recorded.length = 0;
  assert.deepEqual(await host.call("projectClone", request), folder);
  assert.deepEqual(recorded.filter(([method]) => method === "ProjectClone"), [["ProjectClone", [request]]]);
});
