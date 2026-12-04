import assert from "node:assert/strict";
import { registerHooks } from "node:module";
import test from "node:test";

/** Imports the start module of system and returns the start document with the addresses that the module requested. */
async function importStart(system, address) {
  const requested = [];
  const hooks = registerHooks({
    resolve(specifier, context, nextResolve) {
      if (specifier === address) {
        requested.push(specifier);
        return { url: new URL("./fixtures/start.json", import.meta.url).href, shortCircuit: true };
      }
      return nextResolve(specifier, context);
    },
  });
  try {
    const { default: start } = await import(`../runtime/platform/${system}/start.js?test=${Date.now()}`);
    return { start, requested };
  } finally {
    hooks.deregister();
  }
}

for (const system of ["darwin", "linux"]) {
  test(`gpuikit start module of ${system} imports the core start document from the canonical scheme`, { timeout: 5_000 }, async () => {
    const { start, requested } = await importStart(system, "soksak://core/start.json");
    assert.deepEqual(start, { window: "main" });
    assert.deepEqual(requested, ["soksak://core/start.json"]);
  });
}

// WebView2 refuses a cross-origin request of the soksak scheme, so the page reaches soksak://core/start.json at the address of a
// custom protocol on Windows (docs/spec/native-host.md#application-addresses).
test("gpuikit start module of windows imports the core start document from the http address of the scheme", { timeout: 5_000 }, async () => {
  const { start, requested } = await importStart("windows", "http://soksak.core.localhost/start.json");
  assert.deepEqual(start, { window: "main" });
  assert.deepEqual(requested, ["http://soksak.core.localhost/start.json"]);
});
