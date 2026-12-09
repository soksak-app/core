// The plugin status publishes the plugin ids of the dependencies of the selected registry version in id order, as the mygo host does
// (docs/spec/installation.md#plugin-operations-in-the-application). The plugins map of a version names each dependency by its package,
// and the status names it by the id of the plugin of the index with that package.
import test from "node:test";
import assert from "node:assert/strict";
import { pluginRows } from "../plugin-operations.js";

// The listing of a plugin of the index without dependencies, whose package is @acme/plugin-<id>.
const listing = (id) => ({
  id, package: `@acme/plugin-${id}`, name: id, description: "Sample.", maker: "acme", categories: [], updated: "2026-11-01", installs: 0,
  versions: [{ version: "1.0.0", engines: { soksak: "*" }, sidecars: {}, plugins: {} }],
});

const state = {
  core: "0.0.24",
  registry: "file:///registry/index.json",
  index: {
    plugins: [listing("alpha"), {
      id: "demo", package: "plugin-demo", name: "Demo", description: "Demo.", maker: "soksak", categories: [], updated: "2026-11-01", installs: 7,
      versions: [{ version: "1.0.0", engines: { soksak: "*" }, sidecars: {}, plugins: { "@acme/plugin-zeta": "^1.0.0", "@acme/plugin-alpha": "^1.0.0" } }],
    }, listing("zeta")],
    revoked: { plugins: [], sidecars: [], core: [] },
  },
  installed: { format: 2, plugins: {}, sidecars: {} },
};

// contract: plugins.status.dependencies-are-the-selected-version-plugins-in-id-order
test("the plugin status lists the dependencies of the selected version in id order", { timeout: 5000 }, () => {
  const row = pluginRows([], state, new Set()).find((item) => item.id === "demo");
  assert.deepEqual(row.dependencies, ["alpha", "zeta"]);
});

// The plugin status lists in needs the dependencies that no installed entry names, in the order of dependencies, and null without a
// selected version (docs/spec/installation.md#plugin-operations-in-the-application).
// contract: plugins.status.needs-are-the-dependencies-no-installed-plugin-names
test("the plugin status lists the dependencies that no installed plugin names in needs", { timeout: 5000 }, () => {
  const withZeta = { ...state, installed: { format: 2, plugins: { zeta: { version: "1.0.0", enabled: true, sidecars: {} } }, sidecars: {} } };
  const row = pluginRows([], withZeta, new Set()).find((item) => item.id === "demo");
  assert.deepEqual(row.needs, ["alpha"]);
});
