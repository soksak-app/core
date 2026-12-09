// The shared cases of the effective default sidebar sets and links (docs/spec/cases/sidebar-defaults.json,
// docs/spec/plugins.md#default-sidebar-sets) run against normalizeSidebarDefaults of @soksak/plugin-api, which the page applies to the
// environment declaration and the manifests of its loaded plugins: the sidebars of the environment stand beside the plugin defaults.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { normalizeSidebarDefaults } from "@soksak/plugin-api";

const file = JSON.parse(readFileSync(new URL("../../../docs/spec/cases/sidebar-defaults.json", import.meta.url), "utf8"));

for (const kase of file.cases) {
  // contract: sidebar.defaults.cases-give-the-effective-lists
  test(`sidebar defaults: ${kase.name}`, () => {
    const environment = Object.hasOwn(kase, "sidebars") ? { sidebars: structuredClone(kase.sidebars) } : {};
    assert.deepEqual(normalizeSidebarDefaults(environment, structuredClone(file.plugins)), { sets: kase.sets, links: kase.links });
  });
}
