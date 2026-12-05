// The shared cases of the check of the settings sets and links (docs/spec/cases/settings-sidebars.json,
// docs/spec/settings.md#stored-sets-and-links) run against the settings of the page: each case changes its key in the common scope of
// settings that loaded the plugins of the file, start at its sidebars and store nothing, and the change is refused with the error of the
// case and stores nothing, or is stored.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { connectSettingsWithAppearance } from "./support/settings-connect.mjs";

const file = JSON.parse(readFileSync(new URL("../../../docs/spec/cases/settings-sidebars.json", import.meta.url), "utf8"));

// contract: settings.sidebars.checked-against-the-loaded-plugins
test("every case of settings-sidebars.json refuses its change or stores it", async (t) => {
  // A stored change applies the values to the document root, which this test gives as a minimal root.
  const realDocument = globalThis.document;
  globalThis.document = { documentElement: { dataset: {}, style: { setProperty() {} } } };
  t.after(() => { globalThis.document = realDocument; });
  const memory = { common: {}, projects: [] };
  const settings = await import("../settings.js?test=settings-sidebars-cases");
  settings.setPluginSettings(file.plugins);
  settings.setSidebarDefaults(file.sidebars);
  await connectSettingsWithAppearance(t, settings.connectSettings, {
    snapshot: async () => structuredClone(memory),
    settings: async (id, values) => {
      assert.equal(id, null, "a change of the common scope carries no project id");
      memory.common = { ...memory.common, ...values };
    },
    onChange: () => () => {},
  });
  for (const { name, key, value, error } of file.cases) {
    memory.common = {};
    settings.beginSettings({ common: {}, projects: [] }, null);
    if (error !== null) {
      assert.throws(() => settings.set({ [key]: value }, "common", "settings-sidebars"), { message: error }, name);
      assert.deepEqual(settings.value(key), file.sidebars[key], `${name}: a refused change changed ${key}`);
      assert.deepEqual(memory.common, {}, `${name}: a refused change was stored`);
      continue;
    }
    await settings.set({ [key]: value }, "common", "settings-sidebars");
    assert.deepEqual(settings.value(key), value, `${name}: the change was not taken`);
    assert.deepEqual(memory.common, { [key]: value }, `${name}: the change was not stored`);
  }
});
