// The plugin status publishes the plugin ids of the dependencies of the selected registry version in id order, as the mygo host does
// (docs/spec/installation.md#plugin-operations-in-the-application).
import test from "node:test";
import assert from "node:assert/strict";
import { pluginRows } from "../plugin-operations.js";

const state = {
  core: "0.0.24",
  registry: "file:///registry/index.json",
  index: {
    plugins: [{
      id: "demo", package: "plugin-demo", name: "Demo", description: "Demo.", maker: "soksak", categories: [], updated: "2026-11-01", installs: 7,
      versions: [{ version: "1.0.0", engines: { soksak: "*" }, sidecars: {}, plugins: { zeta: "^1.0.0", alpha: "^1.0.0" } }],
    }],
    revoked: { plugins: [], sidecars: [], core: [] },
  },
  installed: { format: 2, plugins: {}, sidecars: {} },
};

test("the plugin status lists the dependencies of the selected version in id order", { timeout: 5000 }, () => {
  const row = pluginRows([], state, new Set()).find((item) => item.id === "demo");
  assert.deepEqual(row.dependencies, ["alpha", "zeta"]);
});

// The plugin status lists in needs the dependencies that no installed entry names, in the order of dependencies, and null without a
// selected version (docs/spec/installation.md#plugin-operations-in-the-application).
test("the plugin status lists the dependencies that no installed plugin names in needs", { timeout: 5000 }, () => {
  const withZeta = { ...state, installed: { format: 2, plugins: { zeta: { version: "1.0.0", enabled: true, sidecars: {} } }, sidecars: {} } };
  const row = pluginRows([], withZeta, new Set()).find((item) => item.id === "demo");
  assert.deepEqual(row.needs, ["alpha"]);
});
