// The controls of the settings tab draw each setting form with its one control (docs/spec/settings.md#controls). The status controls
// lists every control with its element name, key, command, value and options, which the tests read.
import assert from "node:assert/strict";
import test from "node:test";
import { readFileSync } from "node:fs";
import { startSettingsTab, openSettingsTab } from "./support/settings-tab-window.mjs";
import { platformKey } from "./support/platform-keys.mjs";

const FIXTURE = {
  id: "fixture", name: "Fixture", description: "Fixture card.", maker: "soksak fixtures", mark: "f", icon: "<path/>",
  surface: { composition: { kind: "view", page: "ui/page.html", regions: [{ name: "page", kind: "document", input: "native" }], overlays: [] } },
  settings: [{ id: "main", label: "Main", description: "Sample page.", sections: [{ id: "s", label: "S", items: [
    { component: "Segmented", label: "모양", key: "shape", values: [{ value: "block", label: "block" }, { value: "underline", label: "underline" }, { value: "beam", label: "beam" }], default: "block" },
    { component: "Number", label: "열", key: "columns", min: 20, max: 400, default: 80 },
    { component: "Text", label: "글꼴", key: "family", kind: "text", maxLength: 40, default: "Menlo" },
    { component: "Text", label: "홈 주소", key: "home", kind: "address", default: "" },
  ] }] }],
};

const ctx = await startSettingsTab(null, {
  wireCase: "settings-controls",
  setup: async (settings) => {
    const { installEnvironment } = await import("../environment.js");
    const surface = FIXTURE.surface;
    const result = installEnvironment({
      runtime: "runtime",
      workspace: { focus: "main", grid: { root: { card: "main", tabs: [{ plugin: "fixture", title: "Fixture" }] } } },
      sidebars: { sets: [{ id: "set-1", title: "탐색기", sections: [], layout: "list" }], links: [] },
    }, { plugins: [{ id: "fixture", package: "@fixture/fixture", version: "1.0.0", folder: "/installed/plugin", manifest: { ...FIXTURE, surface } }] });
    if (result.length > 0) throw new Error(`fixture refused: ${result.join(", ")}`);
  },
});

/** The controls of the status with the element name and the key. The box of a Segmented carries the key of its segments, and the control
 * of the key is its first segment. */
const controls = async () => (await ctx.status("core.settings-tab")).controls;
const controlOf = async (key) => {
  const found = (await controls()).find((item) => item.key === key && item.name !== "core.settings-tab.segmented");
  assert.ok(found, `no control for ${key}`);
  return found;
};

test("every setting form of the common scope is drawn with its one control", async () => {
  const settings = ctx.settings;
  await openSettingsTab(ctx);
  await ctx.run("core.settings-tab.nav", { page: "look" });
  // A choice of two or three values is a segment, and a choice of four or more values is a select box (docs/spec/settings.md#controls).
  // The mode is a select box of its three values as the design draws it, so it is checked on its own below.
  for (const key of ["focusInd", "fullRule"]) {
    const control = await controlOf(key);
    assert.equal(control.name, "core.settings-tab.choice", `${key} is not drawn by the choice control`);
    assert.equal(control.options, null, `${key} is a select box`);
  }
  const font = await controlOf("font");
  assert.equal(font.name, "core.settings-tab.choice");
  assert.equal(font.options.length, settings.FONTS.length, "the font choice has one option per font");
  // The mode is a select box of its three declared choices, dark, light and Follow system (docs/spec/settings.md#pages).
  const mode = await controlOf("mode");
  assert.equal(mode.name, "core.settings-tab.choice", "mode is not drawn by the choice control");
  assert.deepEqual(mode.options, ["dark", "light", "system"], "mode is not a select box of its three values");
  assert.deepEqual(settings.CHOICES.fullRule, ["under", "over", "none"]);
  // The page Behavior has no card auto-arrange setting, because the design shows none: no control of the page names the key.
  await ctx.run("core.settings-tab.nav", { page: "behavior" });
  assert.equal((await controls()).some((item) => item.key === "cardArrange"), false, "the page 동작 draws a cardArrange control");
  assert.equal("cardArrange" in settings.CHOICES, false, "the choices name cardArrange");
});

test("the switches of the workspace are Toggles of the side control", async () => {
  await openSettingsTab(ctx);
  await ctx.run("core.settings-tab.nav", { page: "workspace" });
  for (const key of ["left", "right", "top", "bottom"]) {
    const found = await controlOf(key);
    assert.equal(found.name, "core.settings-tab.side", `${key} is not drawn by the side control`);
    assert.equal(typeof found.on, "boolean", `${key} is not a switch`);
    assert.equal(document.querySelector(`[data-set="${key}"]`).getAttribute("role"), "switch");
  }
});

test("the sidebar order is one row per side with ↑ and ↓ that write the whole order", async () => {
  await openSettingsTab(ctx);
  await ctx.run("core.settings-tab.nav", { page: "workspace" });
  const rows = [...document.querySelectorAll(".set-side-row")];
  assert.equal(rows.length, 4, "the sidebar group has four rows");
  const up = rows[1].querySelector('[aria-label="오른쪽 위로"]');
  assert.equal(up.dataset.command, "core.settings.change");
  assert.deepEqual(JSON.parse(up.dataset.params), { key: "sidebarOrder", value: ["right", "left", "top", "bottom"], scope: "common" });
  assert.equal(rows[0].querySelector('[aria-label="왼쪽 위로"]').disabled, true, "the first row has no ↑");
  assert.equal(rows[3].querySelector('[aria-label="아래 아래로"]').disabled, true, "the last row has no ↓");
  assert.deepEqual([...document.querySelectorAll(".set-side-row__label")].map((el) => el.textContent), ["왼쪽", "오른쪽", "위", "아래"]);
});

test("the sidebar group shows the shortcuts under its box in a fixed order, each key in a key box", async () => {
  await openSettingsTab(ctx);
  await ctx.run("core.settings-tab.nav", { page: "workspace" });
  const group = document.querySelector(".set-side-list").closest(".set-group");
  const keys = group.querySelector(":scope > .set-keys");
  assert.ok(keys, "the sidebar group has no shortcut line under its box");
  assert.equal(keys.previousElementSibling?.className, "set-box", "the shortcut line does not follow the box of the list");
  // The order is fixed and does not follow the rows; each key is the key of core.sidebar.toggle for the side in shortcuts.json, in the key
  // text of the platform (docs/spec/exposure.md#keyboard-shortcuts).
  assert.deepEqual([...keys.children].map((item) => [item.querySelector("kbd")?.textContent, item.textContent.slice(item.querySelector("kbd")?.textContent.length).trim()]),
    [[platformKey("⌘B", "Ctrl+B"), "왼쪽"], [platformKey("⌥⌘B", "Ctrl+Alt+B"), "오른쪽"], [platformKey("⇧⌘J", "Ctrl+Shift+J"), "위"], [platformKey("⌘J", "Ctrl+J"), "아래"]]);
});

test("the sizes are sliders or steppers and the memory delay is bounded in minutes", async () => {
  await openSettingsTab(ctx);
  await ctx.run("core.settings-tab.nav", { page: "look" });
  await ctx.run("core.settings-tab.nav", { page: "behavior" });
  const delay = document.querySelector('[data-set="memorySaverDelay"]');
  assert.ok(delay, "the memory delay has no control");
  assert.deepEqual([delay.type, delay.min, delay.max], ["range", "5", "480"]);
  assert.equal((await controlOf("memorySaverDelay")).name, "core.settings-tab.set");
  // The stepper is one exposed box, core.settings-tab.stepper; its buttons keep core.settings-tab.step (docs/spec/settings.md#controls).
  assert.equal((await controlOf("problemToastDismissSeconds")).name, "core.settings-tab.stepper");
});

test("the stepper of a Number setting is the design box: − value unit +, bounded at its range", async () => {
  await openSettingsTab(ctx);
  await ctx.run("core.settings-tab.nav", { page: "behavior" });
  // The delay is disabled while its switch is off (docs/spec/settings.md#controls), so the test turns the switch on first.
  await ctx.run("core.settings.change", { key: "autoDismissProblemToasts", value: true, scope: "common" });
  const stepperOf = () => document.querySelector('[data-expose="core.settings-tab.stepper"][data-key="problemToastDismissSeconds"]');
  const box = stepperOf();
  assert.ok(box, "the delay has no stepper box");
  // The value field stands in the rules of the stepper (controlsStepRule, F1987-7.82).
  const [down, rule, unit, up] = box.children;
  const input = rule.querySelector("input");
  assert.deepEqual([down.dataset.expose, input.dataset.expose, unit.textContent, up.dataset.expose], ["core.settings-tab.step", "core.settings-tab.number-value", "초", "core.settings-tab.step"]);
  assert.equal(input.value, "5", "the box shows the stored seconds");
  assert.deepEqual([down.disabled, up.disabled], [false, false]);
  assert.deepEqual(JSON.parse(up.dataset.params), { key: "problemToastDismissSeconds", value: 6, scope: "common" }, "+ steps by one");
  await ctx.run("core.settings.change", { key: "problemToastDismissSeconds", value: 1, scope: "common" });
  assert.equal(stepperOf().children[0].disabled, true, "− is disabled at the minimum");
  await ctx.run("core.settings.change", { key: "problemToastDismissSeconds", value: 60, scope: "common" });
  assert.equal(stepperOf().children[3].disabled, true, "+ is disabled at the maximum");
});

test("an entry in the Number box goes to the store as typed, and the store refuses an invalid value", async () => {
  await openSettingsTab(ctx);
  await ctx.run("core.settings-tab.nav", { page: "behavior" });
  await ctx.run("core.settings.change", { key: "autoDismissProblemToasts", value: true, scope: "common" });
  const input = document.querySelector('[data-expose="core.settings-tab.stepper"][data-key="problemToastDismissSeconds"] input');
  const stored = ctx.memory.common.problemToastDismissSeconds;
  input.value = "";
  input.dispatchEvent(new window.Event("change", { bubbles: true }));
  for (let i = 0; i < 20; i++) await ctx.status("core.settings-tab");
  assert.equal(input.value, "", "the empty entry is moved to a value instead of going to the store");
  assert.equal(ctx.memory.common.problemToastDismissSeconds, stored, "the store changed its value for an invalid entry");
  // The refusal goes through the error display path of the tab, which shows its text (docs/spec/notifications.md).
  const errors = (await ctx.status("core.settings-tab")).errors;
  assert.ok(errors.some((item) => /Invalid setting problemToastDismissSeconds/.test(item.text)), `the refusal is not shown: ${JSON.stringify(errors)}`);
});

test("a plugin page shows its declared items with the components that they name", async () => {
  await openSettingsTab(ctx);
  await ctx.run("core.settings-tab.plugin", { plugin: "fixture" });
  assert.equal((await ctx.status("core.settings-tab")).plugin, "fixture");
  assert.equal((await controlOf("fixture.shape")).name, "core.settings-tab.choice");
  // A Segmented has one button per value, in the declared order.
  assert.deepEqual((await controls()).filter((item) => item.key === "fixture.shape" && item.name === "core.settings-tab.choice").map((item) => item.label),
    ["block", "underline", "beam"]);
  // A Number is the stepper of the component set, whatever its range.
  assert.ok(document.querySelector('[data-row="fixture.columns"] [data-expose="core.settings-tab.stepper"]'), "the Number item has no stepper");
  for (const key of ["fixture.family", "fixture.home"]) {
    assert.ok(document.querySelector(`[data-set="${key}"]`).classList.contains("set-input"), `${key} is not the input of the Text component`);
  }
});

test("the sets page draws the set name as a text field that fills its row", async () => {
  await openSettingsTab(ctx);
  await ctx.run("core.settings-tab.nav", { page: "sets" });
  await ctx.run("core.settings-tab.edit", { set: "set-1" });
  const title = document.querySelector('[data-expose="core.settings-tab.set-title"]');
  assert.ok(title, "the set name has no field");
  assert.ok(title.classList.contains("set-input"), "the set name is not the text field of the set");
  assert.equal(title.value, "탐색기");
});

test("the shortcut line and its key boxes take the values of the design's .lay-cap", () => {
  const css = readFileSync(new URL("../settings.css", import.meta.url), "utf8");
  const ruleOf = (selector) => css.match(new RegExp(`(?:^|\\})\\s*${selector.replace(/[.]/g, "\\.")}\\s*\\{([^}]*)\\}`, "m"))?.[1];
  const table = [
    [".set-keys", [/display:\s*flex;/, /flex-wrap:\s*wrap;/, /row-gap:\s*var\(--set-keys-gap-y\);/, /column-gap:\s*var\(--set-keys-gap-x\);/,
      /margin:\s*var\(--u-4\) 0 0 0;/]],
    [".set-keys__key", [/font-family:\s*var\(--ui-mono-font\);/, /font-size:\s*var\(--set-text-kbd\);/, /border:\s*var\(--bw\) solid var\(--edge\);/,
      /border-radius:\s*var\(--set-r-in\);/, /padding:\s*0 var\(--u-2\);/, /color:\s*var\(--fg2\);/]],
  ];
  for (const [selector, values] of table) {
    const rule = ruleOf(selector);
    assert.ok(rule, `settings.css has no rule ${selector}`);
    // The last declaration of a rule may end without a semicolon, as the generated blocks write it.
    for (const value of values) assert.match(`${rule};`, value, `${selector} lacks ${value}`);
  }
  const tokens = JSON.parse(readFileSync(new URL("../workbench.json", import.meta.url), "utf8"));
  const flat = JSON.stringify(tokens);
  assert.match(flat, /"set-keys-gap-y":"6px"/, "the row gap of the shortcut line is not 6");
  assert.match(flat, /"set-keys-gap-x":"14px"/, "the column gap of the shortcut line is not 14");
});
