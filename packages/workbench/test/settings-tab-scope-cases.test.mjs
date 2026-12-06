// The shared cases of the scope of the settings tab (docs/spec/cases/settings-tab-scope.json, docs/spec/settings.md#page-head,
// docs/spec/settings.md#scope-of-a-control) run against the settings tab of the page: the window shows the project of the file, whose
// settings hold the overrides of the file, each case begins the settings with the common settings of the file, runs the command of the
// segment of its scope in the scope control, and compares the segments, the folder caption, the rows, the disabled rows, the scope marks
// and the command of each press of the case with the elements and the controls of core.settings-tab.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { openSettingsTab, startSettingsTab } from "./support/settings-tab-window.mjs";

const declaration = JSON.parse(readFileSync(new URL("../workbench.json", import.meta.url), "utf8"));
const file = JSON.parse(readFileSync(new URL("../../../docs/spec/cases/settings-tab-scope.json", import.meta.url), "utf8"));
const PROJECT = "alpha";
const stored = () => ({
  common: structuredClone(file.common),
  projects: [{ id: PROJECT, root: file.project.root, title: file.project.title, spaces: [], settings: structuredClone(file.overrides) }],
});
const ctx = await startSettingsTab(null, { wireCase: "settings-tab-scope-cases", project: PROJECT, setup: async () => stored() });
await openSettingsTab(ctx);

/** The declared item of the look page whose key is key. */
function item(key) {
  return declaration.settingsPages.find((page) => page.id === "look").sections.flatMap((section) => section.items).find((each) => each.key === key);
}

/** The declared value of the row of key whose text is text. */
function declaredValue(key, text) {
  const choice = item(key)?.values?.find((each) => String(each.value) === text);
  if (choice === undefined) throw new Error(`the look page declares no choice ${text} of ${key}`);
  return choice.value;
}

/** The value that the control of each of keys shows, and the keys whose every control is disabled, from the controls of core.settings-tab. */
async function shownRows(keys) {
  const { controls } = await ctx.status("core.settings-tab");
  const rows = {};
  const enabled = new Map();
  for (const control of controls) {
    if (control.name === "core.settings-tab.theme" && control.on) rows.theme = control.key.replace(/^theme:/, "");
    if (!keys.includes(control.key)) continue;
    if (control.name !== "core.settings-tab.set" && control.name !== "core.settings-tab.choice") continue;
    enabled.set(control.key, (enabled.get(control.key) ?? false) || !control.disabled);
    if (control.name === "core.settings-tab.set") rows[control.key] = control.on;
    if (control.name === "core.settings-tab.choice" && control.on !== false) rows[control.key] = declaredValue(control.key, control.value ?? control.label);
  }
  return { rows, disabled: [...enabled].filter(([, on]) => !on).map(([key]) => key) };
}

/** The element names of the scope marks of a row (docs/spec/settings.md#scope-of-a-control). */
const MARKS = ["core.settings-tab.override", "core.settings-tab.reset", "core.settings-tab.badge", "core.settings-tab.applied"];

/** The scope marks of the rows in document order, each with the key of its row, its element name, the text that it shows or the label of
 * an icon-only control, and the command and the params of its press, or null for a mark without a press. */
function shownMarks() {
  return [...document.querySelectorAll(MARKS.map((name) => `[data-expose="${name}"]`).join(", "))].map((el) => ({
    key: el.closest("[data-row]")?.dataset.row ?? null,
    name: el.dataset.expose,
    text: el.getAttribute("aria-label") ?? el.textContent,
    command: el.dataset.command ?? null,
    params: el.dataset.params === undefined ? null : JSON.parse(el.dataset.params),
  }));
}

/** The element that presses the control of key for value: the swatch of a theme, the switch of a setting or the segment of a choice. */
function control(key, value) {
  if (key === "theme") return document.querySelector(`[data-expose="core.settings-tab.theme"][data-key="theme:${value}"]`);
  if (item(key)?.component === "Toggle") return document.querySelector(`[data-expose="core.settings-tab.set"][data-set="${key}"]`);
  return [...document.querySelectorAll(`[data-expose="core.settings-tab.choice"][data-key="${key}"]`)]
    .find((el) => JSON.parse(el.dataset.params).value === value) ?? null;
}

// contract: settings.scope.shows-and-writes-the-shown-scope
test("every case of settings-tab-scope.json shows and writes the shown scope", async () => {
  for (const { name, scope, folder, rows, disabled, marks, presses } of file.cases) {
    ctx.settings.beginSettings(stored(), PROJECT);
    await ctx.run("core.settings-tab.nav", { page: "look" });
    // The project scope first, so that a case of the common scope shows the common scope again after the project scope.
    for (const chosen of ["project", scope]) {
      const segments = [...document.querySelectorAll('[data-expose="core.settings-tab.scope"]')];
      assert.deepEqual(segments.map((el) => el.textContent), file.segments, `${name}: the segments of the scope control`);
      const segment = segments.find((el) => JSON.parse(el.dataset.params).scope === chosen);
      assert.ok(segment, `${name}: no segment of the scope control runs the scope ${chosen}`);
      await ctx.run(segment.dataset.command, JSON.parse(segment.dataset.params));
    }
    const caption = document.querySelector('[data-expose="core.settings-tab.folder"]');
    assert.equal(caption?.textContent ?? null, folder, `${name}: the folder caption`);
    const shown = await shownRows(Object.keys(rows));
    assert.deepEqual(shown.rows, rows, `${name}: the rows`);
    assert.deepEqual(shown.disabled, disabled, `${name}: the disabled rows`);
    assert.deepEqual(shownMarks(), marks, `${name}: the scope marks`);
    for (const { key, value, command, params } of presses) {
      const el = control(key, value);
      assert.ok(el, `${name}: no control of ${key} takes the value ${value}`);
      const pressed = JSON.parse(el.dataset.params);
      assert.deepEqual([el.dataset.command, pressed], [command, params], `${name}: pressing ${key} ${value}`);
      await ctx.run(el.dataset.command, pressed);
    }
  }
});

// contract: settings.scope.project-needs-a-selected-project
test("the refusal of settings-tab-scope.json refuses the project scope while no project is selected", async () => {
  const { params, code, error } = file.refusal;
  ctx.settings.beginSettings(stored(), null);
  await ctx.run("core.settings-tab.nav", { page: "look" });
  await assert.rejects(ctx.run("core.settings-tab.scope", params), (refused) => {
    assert.deepEqual([refused.code, refused.message], [code, error]);
    return true;
  });
  assert.equal((await ctx.status("core.settings-tab")).scope, "common");
});
