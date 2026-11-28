// The tauriv2 runtime answers host.call projectClone with the project_clone command and its request, so a repository clone reaches the
// dispatch of the window as it does on the gpuikit host (docs/spec/host-parity.md).
import assert from "node:assert/strict";
import test from "node:test";

test("tauriv2 host.call projectClone sends the project_clone command with its request and returns its answer", async () => {
  const calls = [];
  const request = { address: "https://example.test/repo.git", target: "/clones/repo" };
  const folder = { path: "/clones/repo" };
  globalThis.window = { __TAURI__: {
    core: { invoke: async (command, args) => { calls.push([command, args]); return command === "project_clone" ? folder : null; } },
    event: { listen: async () => () => {} },
    webview: { getCurrentWebview: () => ({ label: "main" }) },
  } };
  globalThis.location = { search: "" };
  try {
    const { host } = await import("../runtime/index.js?test=project-clone-call");
    assert.deepEqual(await host.call("projectClone", request), folder);
    assert.deepEqual(calls.filter(([command]) => command === "project_clone"), [["project_clone", { request }]]);
  } finally {
    delete globalThis.window;
    delete globalThis.location;
  }
});
