// The parts of the settings tab that docs/spec/components/settings.json draws in every workbench: each is the generated block of its
// component in settings.css and settings-components.js, mygo components_settings.go and gpuikit components_settings.rs, each host draws
// it through that block, and no hand function or hand rule draws it any more (docs/spec/settings.md).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";

const dom = new JSDOM("<body></body>", { url: "http://localhost/" });
globalThis.window = dom.window;
globalThis.document = dom.window.document;

const parts = await import("../settings-components.js");
const read = (path) => readFileSync(new URL(`../../../${path}`, import.meta.url), "utf8");
const CSS = read("packages/workbench/settings.css");
const GO = read("packages/workbench-mygo/src/components_settings.go");
const RUST = read("packages/workbench-gpuikit/src/components_settings.rs");

/** The generated block name of text, or "" when text has none. */
function blockOf(text, name) {
  const start = text.indexOf(`generated:begin ${name} `);
  const end = text.indexOf(`generated:end ${name}`);
  return start < 0 || end < start ? "" : text.slice(start, end);
}

/** The text outside every generated block of text. */
const handOf = (text) => text.replace(/generated:begin (\w+) [\s\S]*?generated:end \1/g, "");

/** Asserts that name has its generated block in every workbench and that the class selector has no hand rule. */
function generated(name, selector) {
  for (const [host, text] of [["settings.css", CSS], ["mygo", GO], ["gpuikit", RUST]]) assert.notEqual(blockOf(text, name), "", `${host} has no block ${name}`);
  assert.ok(blockOf(CSS, name).includes(`${selector}{`), `the block ${name} holds the rule ${selector}`);
  assert.ok(!new RegExp(`^${selector.replace(/[.]/g, "\\.")}\\s*\\{`, "m").test(handOf(CSS)), `a hand rule draws ${selector}`);
}

test("the meta line of a plugin row is the paragraph settingsPluginMeta in every workbench", () => {
  generated("settingsPluginMeta", ".set-plugin-meta");
  const meta = parts.settingsPluginMetaElement(document, { text: "터미널 · alpha · v1.0.0" });
  assert.equal(meta.outerHTML, '<p class="set-plugin-meta">터미널 · alpha · v1.0.0</p>');
  assert.match(blockOf(CSS, "settingsPluginMeta"), /font-family:var\(--ui-mono-font\);font-size:var\(--set-text-xs\)/);
  assert.match(blockOf(CSS, "settingsPluginMeta"), /padding:var\(--set-plugin-meta-gap\) 0 0 0/);
  assert.ok(!read("packages/workbench/components-plugins.js").includes("function plugMeta("), "the page keeps plugMeta");
  assert.equal(read("packages/workbench/settings-plugins.js").match(/settingsPluginMetaElement\(document, \{ text: /g)?.length, 3);
  assert.match(handOf(GO), /s\.settingsPluginMeta\(c, row\.description\)/);
  assert.match(handOf(RUST), /SettingsPluginMeta::new\(meta, look\.unframed\(\)\)/);
});

test("the list of plugin rows is the column settingsPluginList in every workbench", () => {
  generated("settingsPluginList", ".set-plugin-list");
  assert.equal(parts.settingsPluginListElement(document.createElement("div")).outerHTML, '<div class="set-plugin-list"></div>');
  assert.ok(!read("packages/workbench/settings-components.js").includes("export function pluginList("), "the page keeps pluginList");
  assert.match(read("packages/workbench/settings-search.js"), /settingsPluginListElement\(document\.createElement\("div"\)\)/);
  assert.match(handOf(GO), /s\.settingsPluginList\(c, draw\)/);
  assert.match(handOf(RUST), /SettingsPluginList::new\(look\.unframed\(\)\)/);
});

test("the list of account rows is the column settingsAccountList on the page and in gpuikit", () => {
  generated("settingsAccountList", ".set-accounts-list");
  assert.equal(parts.settingsAccountListElement(document.createElement("div")).outerHTML, '<div class="set-accounts-list"></div>');
  assert.ok(!read("packages/workbench/settings-components.js").includes("export function accountsList("), "the page keeps accountsList");
  assert.match(read("packages/workbench/settings-declared.js"), /set\.settingsAccountListElement\(document\.createElement\("div"\)\)/);
  assert.match(handOf(RUST), /SettingsAccountList::new\(look\.unframed\(\)\)/);
});

test("the actions of a plugin row are the line settingsPluginActions in every workbench, set-control-w wide", () => {
  generated("settingsPluginActions", ".set-plugin-row__actions");
  assert.match(blockOf(CSS, "settingsPluginActions"), /gap:var\(--u-4\);flex:0 0 auto;width:var\(--set-control-w\)/);
  assert.ok(!read("packages/workbench/components-plugins.js").includes("function plugActions("), "the page keeps plugActions");
  assert.match(read("packages/workbench/settings-plugins.js"), /settingsPluginActionsElement\(document\.createElement\("div"\)\)/);
  assert.match(handOf(GO), /s\.settingsPluginActions\(c, func\(\) \{/);
  assert.match(handOf(RUST), /SettingsPluginActions::new\(look\.unframed\(\)\)/);
});

test("the sets of a page stand in the column settingsSetList, and the button New set in its line settingsSetNew", () => {
  generated("settingsSetList", ".sets");
  generated("settingsSetNew", ".sets__new");
  assert.match(blockOf(CSS, "settingsSetList"), /\.sets\{display:flex;flex-direction:column;gap:var\(--u-4\);width:var\(--fill\)\}/);
  const page = read("packages/workbench/settings-components.js");
  assert.match(page, /const list = settingsSetListElement\(document\.createElement\("div"\)\);/);
  assert.match(page, /const line = settingsSetNewElement\(document\.createElement\("div"\)\);/);
  assert.match(handOf(GO), /s\.settingsSetList\(c, func\(\) \{/);
  assert.match(handOf(GO), /s\.settingsSetNew\(c, func\(\) \{/);
  assert.match(handOf(RUST), /SettingsSetList::new\(look\.unframed\(\)\)/);
  assert.match(handOf(RUST), /SettingsSetNew::new\(look\.unframed\(\)\)\.child\(/);
});

test("the row 필요 of a plugin page before installation is the line settingsPluginNeeds of settingsPluginNeed in every workbench", () => {
  generated("settingsPluginNeeds", ".set-needs");
  generated("settingsPluginNeed", ".set-need");
  generated("settingsPluginNeedName", ".set-need__name");
  assert.match(blockOf(CSS, "settingsPluginNeeds"), /\.set-needs\{display:flex;flex-wrap:wrap;align-items:center;gap:var\(--u-4\)\}/);
  assert.match(blockOf(CSS, "settingsPluginNeed"), /\.set-need\{display:flex;align-items:center;gap:var\(--u-2\)\}/);
  assert.match(blockOf(CSS, "settingsPluginNeedName"), /font-size:var\(--set-text-sm\);margin:0;color:var\(--fg2\)/);
  const plugins = read("packages/workbench/components-plugins.js");
  assert.ok(!plugins.includes("function plugNeeds(") && !plugins.includes("function plugNeed("), "the page keeps plugNeeds or plugNeed");
  const page = read("packages/workbench/settings-plugins.js");
  assert.match(page, /settingsPluginNeedsElement\(document\.createElement\("div"\)\)/);
  assert.match(page, /settingsPluginNeedElement\(document\.createElement\("div"\)\)/);
  assert.match(page, /settingsPluginNeedNameElement\(document, \{ text: "없음" \}\)/);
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
