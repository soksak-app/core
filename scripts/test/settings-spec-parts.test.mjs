// The parts of the settings tab that docs/spec/components/settings.json draws in the mygo and the gpuikit workbench: each is the
// generated block of its component in mygo components_settings.go and gpuikit components_settings.rs, and each host draws it through
// that block (docs/spec/settings.md); packages/workbench/test/settings-spec-parts.test.mjs checks the page. These tests read the files of
// the repository and start nothing.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const read = (path) => readFileSync(new URL(`../../${path}`, import.meta.url), "utf8");
const GO = read("packages/workbench-mygo/src/components_settings.go");
const RUST = read("packages/workbench-gpuikit/src/components_settings.rs");

/** The generated block name of text, or "" when text has none. */
function blockOf(text, name) {
  const start = text.indexOf(`generated:begin ${name} `);
  // The end of the block follows its begin, and a longer name that starts with name ends another block.
  const end = start < 0 ? -1 : text.slice(start).search(new RegExp(`generated:end ${name}\\b`));
  return start < 0 || end < 0 ? "" : text.slice(start, start + end);
}

/** The text outside every generated block of text. */
const handOf = (text) => text.replace(/generated:begin (\w+) [\s\S]*?generated:end \1/g, "");

/** Asserts that name has its generated block in mygo and in gpuikit. */
function hosts(name) {
  for (const [host, text] of [["mygo", GO], ["gpuikit", RUST]]) assert.notEqual(blockOf(text, name), "", `${host} has no block ${name}`);
}

test("the meta line of a plugin row is the paragraph settingsPluginMeta in mygo and gpuikit", () => {
  hosts("settingsPluginMeta");
  assert.match(handOf(GO), /s\.settingsPluginMeta\(c, row\.description\)/);
  assert.match(handOf(RUST), /SettingsPluginMeta::new\(meta, look\.unframed\(\)\)/);
});

test("the list of plugin rows is the column settingsPluginList in mygo and gpuikit", () => {
  hosts("settingsPluginList");
  assert.match(handOf(GO), /s\.settingsPluginList\(c, draw\)/);
  assert.match(handOf(RUST), /SettingsPluginList::new\(look\.unframed\(\)\)/);
});

test("the list of account rows is the column settingsAccountList in gpuikit", () => {
  hosts("settingsAccountList");
  assert.match(handOf(RUST), /SettingsAccountList::new\(look\.unframed\(\)\)/);
});

test("the actions of a plugin row are the line settingsPluginActions in mygo and gpuikit, set-control-w wide", () => {
  hosts("settingsPluginActions");
  assert.match(handOf(GO), /s\.settingsPluginActions\(c, func\(\) \{/);
  assert.match(handOf(RUST), /SettingsPluginActions::new\(look\.unframed\(\)\)/);
});

test("the sets of a page stand in the column settingsSetList, and the button New set in its line settingsSetNew", () => {
  hosts("settingsSetList");
  hosts("settingsSetNew");
  assert.match(handOf(GO), /s\.settingsSetList\(c, func\(\) \{/);
  assert.match(handOf(GO), /s\.settingsSetNew\(c, func\(\) \{/);
  assert.match(handOf(RUST), /SettingsSetList::new\(look\.unframed\(\)\)/);
  assert.match(handOf(RUST), /SettingsSetNew::new\(look\.unframed\(\)\)\.child\(/);
});

test("the row 필요 of a plugin page before installation is the line settingsPluginNeeds of settingsPluginNeed in mygo and gpuikit", () => {
  hosts("settingsPluginNeeds");
  hosts("settingsPluginNeed");
  hosts("settingsPluginNeedName");
  assert.match(handOf(GO), /s\.settingsPluginNeeds\(c, func\(\) \{/);
  assert.match(handOf(GO), /s\.settingsPluginNeed\(c, func\(\) \{/);
  assert.match(handOf(GO), /s\.settingsPluginNeedName\(c, /);
  assert.ok(!/requiredName/.test(handOf(GO)), "mygo keeps the caption kind requiredName");
  assert.ok(!/fn plugin_needs\(|fn plugin_need\(/.test(handOf(RUST)), "gpuikit keeps plugin_needs or plugin_need");
  const view = read("packages/workbench-gpuikit/src/settings_tab_view.rs");
  assert.match(view, /SettingsPluginNeeds::new\(look\.parts\)/);
  assert.match(view, /SettingsPluginNeed::new\(look\.parts\)/);
  assert.match(view, /SettingsPluginNeedName::new\(/);
});

test("the removal control of a plugin page is the line settingsPluginRemoval in mygo and gpuikit", () => {
  hosts("settingsPluginRemoval");
  assert.match(handOf(GO), /s\.settingsPluginRemoval\(c, func\(\) \{/);
  const view = read("packages/workbench-gpuikit/src/settings_tab_view.rs");
  assert.match(view, /SettingsPluginRemoval::new\(look\.parts\)/);
  for (const name of ["core.settings-tab.delete", "core.settings-tab.confirm-no", "core.settings-tab.confirm-yes"]) {
    assert.ok(view.includes(`"${name}"`), `gpuikit draws no ${name} of a plugin`);
  }
});

test("the account rows of a plugin stand in the column settingsAccountList in mygo too", () => {
  assert.match(handOf(GO), /s\.settingsAccountList\(c, func\(\) \{/);
  assert.match(read("packages/workbench-mygo/src/settings_tab_view.go"), /\trows\[at\]\.account = true\n/);
});
