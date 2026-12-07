// The shared cases of the settings that plugins declare (docs/spec/cases/settings-plugin-values.json,
// docs/spec/plugins.md#settings-declarations) run against the settings of the page: the plugins of the file with the values of the
// environment declaration of each case of loads are refused with the error of the case, those of each case of missing mark its key
// missing with its load error, settings that loaded the plugins of the file with
// the values of its environment declaration and store nothing apply the default of each case of defaults, and each change of cases is
// refused with the error of the case and stores nothing, or is stored.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { connectSettingsWithAppearance } from "./support/settings-connect.mjs";

const file = JSON.parse(readFileSync(new URL("../../../docs/spec/cases/settings-plugin-values.json", import.meta.url), "utf8"));

/** The loaded plugins of each plugin category of the file, {category: [{id, name}]} in the order of their ids. */
function categoryPlugins(manifests) {
  const categories = {};
  for (const manifest of [...manifests].sort((one, other) => one.id.localeCompare(other.id))) {
    // default: categories is an optional member of plugin.json; a plugin without it serves no category.
    for (const category of manifest.categories ?? []) {
      (categories[category] ??= []).push({ id: manifest.id, name: manifest.name });
    }
  }
  return categories;
}

// contract: settings.plugin-values.declared-by-the-loaded-plugins
test("every case of loads of settings-plugin-values.json is refused at load", async () => {
  for (const [index, { name, environment, error }] of file.loads.entries()) {
    // Each load registers the plugin settings in a settings module of its own, which no earlier load has filled.
    const settings = await import(`../settings.js?test=settings-plugin-values-load-${index}`);
    assert.throws(() => settings.setPluginSettings(file.plugins, environment, categoryPlugins(file.plugins)), { message: error }, name);
  }
});

// contract: settings.plugin-values.declared-by-the-loaded-plugins
test("every case of missing of settings-plugin-values.json marks its key missing at load", async () => {
  for (const [index, { name, environment, key, error }] of file.missing.entries()) {
    // Each load registers the plugin settings in a settings module of its own, which no earlier load has filled.
    const settings = await import(`../settings.js?test=settings-plugin-values-missing-${index}`);
    settings.setPluginSettings(file.plugins, environment, categoryPlugins(file.plugins));
    settings.beginSettings({ common: {}, projects: [] }, null);
    assert.deepEqual(settings.missingPluginKeys(), [key], name);
    assert.equal(settings.value(key), undefined, `${name}: the missing setting has a value`);
    assert.deepEqual(settings.missingPluginErrors(), [{ key, text: error }], name);
  }
});

// contract: settings.plugin-values.declared-by-the-loaded-plugins
test("every case of settings-plugin-values.json applies its default, refuses its change or stores it", async (t) => {
  // A stored change applies the values to the document root, which this test gives as a minimal root.
  const realDocument = globalThis.document;
  globalThis.document = { documentElement: { dataset: {}, style: { setProperty() {} } } };
  t.after(() => { globalThis.document = realDocument; });
  const memory = { common: {}, projects: [] };
  const settings = await import("../settings.js?test=settings-plugin-values-cases");
  settings.setPluginSettings(file.plugins, file.environment, categoryPlugins(file.plugins));
  await connectSettingsWithAppearance(t, settings.connectSettings, {
    snapshot: async () => structuredClone(memory),
    settings: async (id, values) => {
      assert.equal(id, null, "a change of the common scope carries no project id");
      memory.common = { ...memory.common, ...values };
    },
    onChange: () => () => {},
  });
  settings.beginSettings({ common: {}, projects: [] }, null);
  for (const { name, key, value } of file.defaults) {
    assert.deepEqual(settings.value(key), value, name);
  }
  for (const { name, key, value, error } of file.cases) {
    memory.common = {};
    settings.beginSettings({ common: {}, projects: [] }, null);
    const before = settings.value(key);
    if (error !== null) {
      assert.throws(() => settings.set({ [key]: value }, "common", "settings-plugin-values"), { message: error }, name);
      assert.deepEqual(settings.value(key), before, `${name}: a refused change changed ${key}`);
      assert.deepEqual(memory.common, {}, `${name}: a refused change was stored`);
      continue;
    }
    await settings.set({ [key]: value }, "common", "settings-plugin-values");
    assert.deepEqual(settings.value(key), value, `${name}: the change was not taken`);
    assert.deepEqual(memory.common, { [key]: value }, `${name}: the change was not stored`);
  }
});
