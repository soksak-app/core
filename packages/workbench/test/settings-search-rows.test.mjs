// The core rows that a search matches are the same on both hosts: the Go host reads the same cases file (settings_search_test.go).
import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { ALL_ROWS, PAGES } from "../settings-rows.js";
import { matchSettings } from "../settings-match.js";
import { pluginRows } from "../plugin-operations.js";
import { settingDeclarations } from "@soksak/plugin-api";

const cases = JSON.parse(readFileSync(new URL("./settings-search-cases.json", import.meta.url), "utf8")).cases;
// The host answer of the fixture is read by the production web reader of the plugin rows (pluginRows), so the plugin inputs of the
// matcher are the rows and units that a window builds from the answer.
const answer = JSON.parse(readFileSync(new URL("./fixtures/plugin-host-answer.json", import.meta.url), "utf8"));
const pluginUnits = answer.installed.plugins.map((item) => ({ id: item.id, name: item.manifest.name, description: item.manifest.description, version: item.version, categories: item.manifest.categories ?? [] }));
const settingDefs = Object.assign({}, ...answer.installed.plugins.map((item) => settingDeclarations({ ...item.manifest, id: item.id })));
const plugins = pluginRows(pluginUnits, answer.pluginsState, new Set());

test("a query matches the settings, the installed plugins and the catalog of the host answer in the declared order", () => {
  for (const { query, settings, plugins: pluginIds, catalog } of cases) {
    const got = matchSettings({ query, rows: ALL_ROWS, pluginUnits, settingDefs, plugins });
    assert.deepEqual(got.settings, settings, `settings of ${query}`);
    assert.deepEqual(got.pluginIds, pluginIds, `plugins of ${query}`);
    assert.equal(got.catalogCount, catalog, `catalog of ${query}`);
  }
});

test("the table is read from the sections of settingsPages of the workbench declaration", () => {
  assert.equal(PAGES.length, 6);
  // The group Notifications has five rows, which replace the two problem toast rows of the earlier declaration, and the group Project folder has the folder row.
  // The page Behavior has no group Cards and no card arrange row, as the design shows none (F1314-1), so the declaration has 27 rows.
  assert.equal(ALL_ROWS.length, 27);
});
