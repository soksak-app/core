import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { validateManifest } from "../../plugin-api/index.js";

// The core settings pages pass the same reader as a plugin's settings (docs/spec/settings.md#declarations).
const core = JSON.parse(readFileSync(new URL("../workbench.json", import.meta.url), "utf8"));

const probe = {
  id: "probe", name: "Probe", description: "Core settings declaration.", mark: "c", icon: "<path/>",
  surface: { composition: { kind: "view", page: "ui/page.html", regions: [{ name: "page", kind: "document", input: "native" }], overlays: [] } },
};

test("core settingsPages pass the plugin settings reader", () => {
  assert.ok(Array.isArray(core.settingsPages) && core.settingsPages.length > 0, "workbench.json holds settingsPages");
  assert.doesNotThrow(() => validateManifest({ ...probe, settings: core.settingsPages }));
});

test("settingsMenu names every declared page once, in declared order", () => {
  const declared = core.settingsPages.map((page) => page.id);
  const listed = core.settingsMenu.flatMap((group) => group.pages);
  assert.deepEqual(listed, declared);
});
