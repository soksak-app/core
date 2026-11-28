// The declarations that the web host reads from plugin.json (settingDeclarations) accept only the form of an array of pages: a flat map
// of setting names is refused with the error that names the plugin and states that the flat form is removed (docs/spec/settings.md#declarations).
import assert from "node:assert/strict";
import { test } from "node:test";
import { settingDeclarations } from "../index.js";

test("settingDeclarations refuses the flat map of a plugin, naming the plugin and the removed form", () => {
  assert.throws(
    () => settingDeclarations({ id: "terminal", settings: { "cursor.shape": { label: "Cursor", type: "enum", default: "block", values: ["block"] } } }),
    { message: "plugin terminal: plugin.json settings: the flat form is removed; declare settings as an array of pages (docs/spec/settings.md#declarations)" },
  );
});

test("settingDeclarations refuses settings that are neither an array nor a map, naming the plugin", () => {
  assert.throws(
    () => settingDeclarations({ id: "terminal", settings: "cursor" }),
    { message: "plugin terminal: plugin.json settings: settings must be an array of pages" },
  );
});
