// A control of the settings tab shows the applied value and the scope that the value comes from, and writes to that scope. The common
// scope shows a project value with its chip, and the project scope removes it with the reset control (docs/spec/settings.md#scope-of-a-control).
import assert from "node:assert/strict";
import test from "node:test";
import { startSettingsTab, openSettingsTab } from "./support/settings-tab-window.mjs";
import { platformKey } from "./support/platform-keys.mjs";

const ctx = await startSettingsTab(null, {
  wireCase: "settings-control-scope",
  project: "prj-a",
  setup: async (settings) => {
    const { installEnvironment } = await import("../environment.js");
    const surface = { composition: { kind: "view", page: "ui/page.html", regions: [{ name: "page", kind: "document", input: "native" }], overlays: [] } };
    const refused = installEnvironment({
      runtime: "runtime",
      workspace: { focus: "main", grid: { root: { card: "main", tabs: [{ plugin: "alpha", title: "알파" }] } } },
      sidebars: { sets: [], links: [] },
    }, { plugins: [{ id: "alpha", package: "@fixture/alpha", version: "1.0.0", folder: "/installed/plugin", manifest: { id: "alpha", name: "알파", description: "알파 표면.", maker: "soksak fixtures", mark: "a", icon: "<path/>", surface } }] });
    if (refused.length > 0) throw new Error(`fixture refused: ${refused.join(", ")}`);
    const snapshot = {
      common: { top: false, mode: "dark", sets: [{ id: "set-1", title: "탐색기", sections: [], layout: "list" }] },
      projects: [{ id: "prj-a", root: "/work/a", title: "a", spaces: [], settings: { top: true, mode: "light", links: [{ place: "left", plugin: null, set: "set-1" }] } }],
    };
    return snapshot;
  },
});

test("the sources of a setting are the project scope for a project value and the common scope otherwise", () => {
  assert.equal(ctx.settings.sourceScope("top"), "project");
  assert.equal(ctx.settings.sourceScope("left"), "common");
});

test("the common scope shows the common value with the project chip, and writes the common scope", async () => {
  await openSettingsTab(ctx);
  await ctx.run("core.settings-tab.nav", { page: "workspace" });
  const top = document.querySelector('[data-expose="core.settings-tab.side"][data-set="top"]');
  assert.equal(top.getAttribute("aria-checked"), "false", "the switch shows the common value");
  // A switch writes the other state, so its params carry the key, the scope and the value it changes to.
  assert.deepEqual(JSON.parse(top.dataset.params), { key: "top", scope: "common", value: true });
  const chip = document.querySelector('[data-expose="core.settings-tab.applied"][data-key="applied:top"]');
  assert.ok(chip, "the project value has no chip");
  assert.match(chip.textContent, /: 켬$/, "the chip does not show the project value");
  assert.equal(chip.dataset.command, "core.settings-tab.scope");
  assert.deepEqual(JSON.parse(chip.dataset.params), { scope: "project" });
  await ctx.run("core.settings-tab.nav", { page: "look" });
  // The mode is a select box of the design, which shows the common value as its label.
  const mode = document.querySelector('[data-expose="core.settings-tab.choice"][data-set="mode"]');
  assert.equal(mode.querySelector('[data-expose="core.settings-tab.select-value"]')?.textContent, "어두움", "the select box does not show the common value");
});

test("a setting without a project value shows and writes the common scope, and the common scope has no reset control", async () => {
  await openSettingsTab(ctx);
  await ctx.run("core.settings-tab.nav", { page: "workspace" });
  const left = document.querySelector('[data-expose="core.settings-tab.side"][data-set="left"]');
  assert.deepEqual(JSON.parse(left.dataset.params).scope, "common");
  assert.equal(document.querySelectorAll('[data-expose="core.settings-tab.reset"]').length, 0, "the common scope shows a reset control");
});

test("the project scope marks an override with its badge and a reset control, and the reset removes the project value", async () => {
  await openSettingsTab(ctx);
  await ctx.run("core.settings-tab.nav", { page: "look" });
  await ctx.run("core.settings-tab.scope", { scope: "project" });
  const reset = document.querySelector('[data-expose="core.settings-tab.reset"][data-key="mode"]');
  assert.ok(reset, "the overridden mode has no reset control");
  assert.deepEqual([reset.dataset.command, JSON.parse(reset.dataset.params)], ["core.settings.reset", { keys: ["mode"], scope: "project" }]);
  // The badge names the project: "<project> value", here the title "a" of the project.
  assert.ok([...document.querySelectorAll('[data-expose="core.settings-tab.override"]')].some((el) => el.textContent === "a 값"),
    "the overridden mode has no badge of its project");
  // core.settings.reset takes keys and scope and no other form: a call without scope is refused, and the reset with scope project removes the value.
  await assert.rejects(ctx.run("core.settings.reset", { keys: ["mode"] }), /parameter scope is required/);
  assert.equal(ctx.settings.sourceScope("mode"), "project", "a refused reset removed the project value");
  await ctx.run("core.settings.reset", { keys: ["mode"], scope: "project" });
  assert.equal(ctx.settings.sourceScope("mode"), "common", "the reset kept the project value");
});

// core.settings.reset takes a list of one or more keys. An empty list, an undeclared key, a global key and a repeated key are refused by name, and the refusal writes nothing.
test("the reset refuses an empty list, an undeclared key, a global key and a repeated key by name", async () => {
  await assert.rejects(ctx.run("core.settings.reset", { keys: [], scope: "project" }), /at least one key/);
  await assert.rejects(ctx.run("core.settings.reset", { keys: ["noSuchSetting"], scope: "project" }), /noSuchSetting/);
  await assert.rejects(ctx.run("core.settings.reset", { keys: ["memorySaver"], scope: "project" }), /memorySaver/);
  await assert.rejects(ctx.run("core.settings.reset", { keys: ["mode", "mode"], scope: "project" }), /mode/);
  assert.equal(ctx.settings.overridden("top"), true, "a refused reset removed the project value");
});

test("the project scope badges each row whose switch or link the project overrides, and the reset controls name each overridden key", async () => {
  await openSettingsTab(ctx);
  await ctx.run("core.settings-tab.nav", { page: "workspace" });
  await ctx.run("core.settings-tab.scope", { scope: "project" });
  const badges = (side) => [...document.querySelector(`.set-side-row[data-key$=":${side}"]`).querySelectorAll('[data-expose="core.settings-tab.override"]')].map((el) => el.textContent);
  assert.deepEqual(badges("top"), ["a 값"], "the overridden switch has no value badge");
  assert.deepEqual(badges("left"), ["a 값"], "the overridden link has no value badge");
  assert.deepEqual(badges("right"), [], "a row without an override has a badge");
  // The list has one caption button under its card, which resets every key of the list that the project overrides in one press.
  const resets = [...document.querySelectorAll('[data-expose="core.settings-tab.reset"]')].map((el) => [el.textContent, JSON.parse(el.dataset.params)]);
  assert.deepEqual(resets, [["a 값 지우기", { keys: ["top", "links"], scope: "project" }]], "the list has one reset caption for its overridden keys");
  assert.equal(document.querySelectorAll(".set-side-row [data-expose=\"core.settings-tab.reset\"]").length, 0, "a row has no reset button");
});

test("the project scope badges every row when the project overrides the order, and the order has its reset", async () => {
  await openSettingsTab(ctx);
  await ctx.run("core.settings-tab.nav", { page: "workspace" });
  await ctx.run("core.settings-tab.scope", { scope: "project" });
  await ctx.run("core.settings.change", { key: "sidebarOrder", value: ["top", "left", "right", "bottom"], scope: "project" });
  await ctx.run("core.settings-tab.nav", { page: "workspace" });
  const badges = [...document.querySelectorAll('[data-expose="core.settings-tab.override"]')].map((el) => el.textContent);
  assert.deepEqual(badges, ["a 값", "a 값", "a 값", "a 값"], "the order override does not badge each row with the value");
  const resets = [...document.querySelectorAll('[data-expose="core.settings-tab.reset"]')].map((el) => JSON.parse(el.dataset.params));
  assert.deepEqual(resets, [{ keys: ["top", "links", "sidebarOrder"], scope: "project" }]);
});

test("the plugin page badges a window row whose link or order the project overrides, and resets the link and the order", async () => {
  await openSettingsTab(ctx);
  await ctx.run("core.settings-tab.scope", { scope: "project" });
  await ctx.run("core.settings.link", { place: "window-left", plugin: "alpha", set: "set-1", scope: "project" });
  await ctx.run("core.settings-tab.plugin", { plugin: "alpha" });
  const windows = () => [...document.querySelectorAll(".set-group")].find((group) => group.querySelector(".set-group__name")?.textContent === "창 사이드바");
  const badges = (side) => [...windows().querySelector(`.set-side-row[data-key$=":${side}"]`).querySelectorAll('[data-expose="core.settings-tab.override"]')].map((el) => el.textContent);
  assert.deepEqual(badges("left"), ["a 값"], "the overridden link of the window row has no value badge");
  assert.deepEqual(badges("right"), [], "a window row without an override has a badge");
  // The window list resets its order only, so a link override has no caption.
  const resets = () => [...windows().querySelectorAll('[data-expose="core.settings-tab.reset"]')].map((el) => JSON.parse(el.dataset.params));
  assert.deepEqual(resets(), [], "a window list without an order override shows no reset caption");
  await ctx.run("core.settings.change", { key: "alpha.win.order", value: ["top", "left", "right", "bottom"], scope: "project" });
  await ctx.run("core.settings-tab.plugin", { plugin: "alpha" });
  assert.deepEqual([...windows().querySelectorAll(".set-side-row [data-expose=\"core.settings-tab.override\"]")].map((el) => el.textContent), ["a 값", "a 값", "a 값", "a 값"], "the overridden order of the window rows has no value badge");
  // The badge and the reset stand in the line after the box, as the design's .lay-cap under the .c-card (docs/spec/settings.md#order-rows).
  const caption = windows().querySelector(":scope > .set-box + .set-keys");
  assert.ok(caption, "the order caption does not follow the box of the window list");
  assert.deepEqual([...caption.children].map((el) => el.dataset.expose), ["core.settings-tab.override", "core.settings-tab.reset"], "the line after the box is not the badge and the reset");
  assert.equal(caption.querySelector(".set-badge")?.textContent ?? caption.children[0].textContent, "a 순서", "the order caption has no badge of its project");
  assert.equal(windows().querySelector(".set-box [data-expose=\"core.settings-tab.override\"]:not(.set-side-row *), .set-box [data-expose=\"core.settings-tab.reset\"]"), null, "a caption part stays inside the box");
  assert.deepEqual(resets(), [{ keys: ["alpha.win.order"], scope: "project" }], "the order caption resets the order only");
});

// The scope segment of the page head is the one Segmented: the box core.settings-tab.segmented with one .set-segmented__b segment
// core.settings-tab.scope per scope, the chosen scope pressed (docs/spec/settings.md#page-head).
test("the scope segment of the page head is the Segmented", async () => {
  await openSettingsTab(ctx);
  await ctx.run("core.settings-tab.nav", { page: "look" });
  const segments = [...document.querySelectorAll('[data-expose="core.settings-tab.scope"]')];
  assert.equal(segments.length, 2, "the page head has no scope segment of two scopes");
  const box = segments[0].parentElement;
  assert.equal(box.className, "set-segmented", `the scope segments stand in ${box.className}, not in the Segmented box`);
  assert.equal(box.dataset.expose, "core.settings-tab.segmented");
  assert.ok(segments.every((b) => b.className === "set-segmented__b"), `the scope segments are ${segments.map((b) => b.className).join(", ")}`);
  assert.equal(segments.filter((b) => b.getAttribute("aria-checked") === "true").length, 1, "not exactly one scope is chosen");
});

// The reset of the workspace list stands after the four shortcuts, in the one line after the box, and a change of an overridden key draws
// that line again (docs/spec/settings.md#order-rows).
test("the workspace reset follows the shortcuts in the line after the box, and a reset draws the line again", async () => {
  await openSettingsTab(ctx);
  await ctx.run("core.settings-tab.nav", { page: "workspace" });
  await ctx.run("core.settings-tab.scope", { scope: "project" });
  const group = () => [...document.querySelectorAll(".set-group")].find((section) => section.querySelector(":scope > .set-group__name")?.textContent === "사이드바");
  const line = () => group().querySelector(":scope > .set-box + .set-keys");
  const parts = () => [...line().children].map((el) => el.dataset.expose ?? el.querySelector("kbd")?.textContent);
  // The keys are in the key text of the platform (docs/spec/exposure.md#keyboard-shortcuts).
  const sideKeys = [platformKey("⌘B", "Ctrl+B"), platformKey("⌥⌘B", "Ctrl+Alt+B"), platformKey("⇧⌘J", "Ctrl+Shift+J"), platformKey("⌘J", "Ctrl+J")];
  assert.deepEqual(parts(), [...sideKeys, "core.settings-tab.reset"], "the line after the box is not the shortcuts and the reset");
  assert.equal(group().querySelector('.set-box [data-expose="core.settings-tab.reset"]'), null, "the reset stays inside the box");
  const keys = JSON.parse(line().lastElementChild.dataset.params).keys;
  await ctx.run("core.settings.reset", { keys, scope: "project" });
  assert.deepEqual(parts(), sideKeys, "the reset of the overrides did not draw the line again");
});
