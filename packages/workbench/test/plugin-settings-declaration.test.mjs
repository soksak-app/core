import test from "node:test";
import assert from "node:assert/strict";
import { setPluginSettings, settingDefinitions, value } from "../settings.js";

// The settings of plugin.json are an array of pages; each item with a key is a plugin setting whose component fixes its value form
// (docs/spec/settings.md#declarations, docs/spec/plugins.md#settings-declarations).
const page = (id, items) => ({ id, label: "Main", description: "Sample page.", sections: [{ id: "s", label: "S", description: "Sample section.", items }] });

test("the settings pages of a plugin register each item with a key under the plugin id", () => {
  setPluginSettings([{ id: "decl", settings: [page("main", [
    { component: "Toggle", label: "Auto", key: "auto", default: false },
    { component: "Segmented", label: "Mode", key: "mode", default: "a", values: [{ value: "a", label: "A" }, { value: "b", label: "B" }] },
    { component: "Slider", label: "Gap", key: "gap", default: 4, min: 0, max: 10, step: 1, unit: "px" },
    { component: "Text", label: "Name", key: "name", kind: "text", default: "x", maxLength: 8 },
    { component: "Badge", label: "State", source: "decl.state" },
  ])] }]);
  assert.equal(value("decl.auto"), false);
  assert.equal(value("decl.mode"), "a");
  assert.equal(value("decl.gap"), 4);
  assert.equal(value("decl.name"), "x");
  const definitions = settingDefinitions();
  assert.deepEqual(Object.keys(definitions).filter((key) => key.startsWith("decl.")), ["decl.auto", "decl.mode", "decl.gap", "decl.name"]);
  assert.equal(definitions["decl.auto"].type, "boolean");
  assert.deepEqual([definitions["decl.mode"].type, definitions["decl.mode"].values], ["enum", ["a", "b"]]);
  assert.deepEqual([definitions["decl.gap"].type, definitions["decl.gap"].minimum, definitions["decl.gap"].maximum], ["integer", 0, 10]);
  assert.deepEqual([definitions["decl.name"].type, definitions["decl.name"].maxLength], ["string", 8]);
});

test("a declared value outside the form of its component is refused", () => {
  const settings = [page("main", [
    { component: "Toggle", label: "Auto", key: "auto", default: false },
    { component: "Segmented", label: "Mode", key: "mode", default: "a", values: [{ value: "a", label: "A" }, { value: "b", label: "B" }] },
    { component: "Number", label: "Count", key: "count", default: 2, min: 1, max: 5 },
  ])];
  assert.throws(() => setPluginSettings([{ id: "bad1", settings }], { bad1: { auto: "yes" } }), /boolean value/);
  assert.throws(() => setPluginSettings([{ id: "bad2", settings }], { bad2: { mode: "c" } }), /Invalid setting bad2.mode/);
  assert.throws(() => setPluginSettings([{ id: "bad3", settings }], { bad3: { count: 9 } }), /Invalid setting bad3.count/);
});

test("the flat form of plugin settings is refused with the file it came from", () => {
  assert.throws(() => setPluginSettings([{ id: "flat", settings: { x: { label: "L", type: "enum", default: "a", values: ["a"] } } }]),
    { message: "plugin flat: plugin.json settings: the flat form is removed; declare settings as an array of pages (docs/spec/settings.md#declarations)" });
});

test("a plugin page that names a core-status component is refused at load, by name", () => {
  for (const component of ["LookPreview", "SetList", "SetupStatus", "PluginHead", "InstalledList", "BrowseHead", "BrowseRow", "PluginRow"]) {
    assert.throws(() => setPluginSettings([{ id: "core-status", settings: [page("main", [{ component, label: "B", source: "core.settings" }])] }]),
      { message: `plugin core-status: plugin.json settings: page main, section s, item 0: component ${component} reads a core status and is not allowed on a plugin page` });
  }
  assert.doesNotThrow(() => setPluginSettings([{ id: "account", settings: [page("main", [{ component: "AccountList", label: "B", source: "decl.accounts" }])] }]));
});
