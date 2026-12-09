// core.settings.change takes a value of the declared type of its setting, or the string of a control, which it converts to that type
// (Values in docs/spec/settings.md). The type comes from the declaration of the setting, so a value of another type is refused by the
// check of the setting instead of being turned into a string.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";
import { pageMemorySaver } from "./support/memory-saver.mjs";
import { selectPageWire } from "@soksak/runtime";
let pageMarkup;

const INVALID_PARAMS = -32602;
const FAILED = -32000;

/** Starts the core commands over a memory store with one plugin of each declared string form. */
async function start(t) {
  // The start reads the appearance of the system through the host, which the page-wire case settings-change-types-start answers (docs/spec/cases/page-wire/README.md).
  const startWire = selectPageWire("settings-change-types-start");
  // The support modules below read host, so they are imported after the case is selected (scripts/check-page-wire-imports.mjs).
  ({ pageMarkup } = await import("./support/page-markup.mjs"));
  const markup = pageMarkup();
  const dom = new JSDOM(markup, { url: "http://localhost/" });
  dom.window.matchMedia = (query) => ({ media: query, matches: true,
    addEventListener: () => {}, removeEventListener: () => {} });
  globalThis.window = dom.window;
  globalThis.document = dom.window.document;
  globalThis.getComputedStyle = dom.window.getComputedStyle.bind(dom.window);
  globalThis.CSS = dom.window.CSS;
  globalThis.PointerEvent = dom.window.PointerEvent;
  globalThis.MouseEvent = dom.window.MouseEvent;
  globalThis.addEventListener = dom.window.addEventListener.bind(dom.window);
  t.after(() => dom.window.close());

  const memory = { common: {}, projects: [], refusals: 0 };
  const settings = await import("../settings.js");
  settings.setPluginSettings([{ id: "fixture", settings: [{ id: "main", label: "Main", description: "Sample page.", sections: [{ id: "s", label: "S", items: [
    { component: "Segmented", label: "모양", key: "shape", values: [{ value: "block", label: "block" }, { value: "beam", label: "beam" }], default: "block" },
    { component: "Number", label: "열", key: "columns", min: 20, max: 400, default: 80 },
    { component: "Text", label: "글꼴", key: "family", kind: "text", maxLength: 40, default: "Menlo" },
    { component: "Text", label: "홈 주소", key: "home", kind: "address", default: "" },
  ] }] }] }]);
  t.after(async () => await startWire.finish());
  await settings.connectSettings({
    snapshot: async () => structuredClone(memory),
    settings: async (id, values) => {
      if (memory.refusals > 0) {
        memory.refusals -= 1;
        throw new Error("the disk is full");
      }
      if (id) Object.assign(memory.projects.find((project) => project.id === id).settings, values);
      else memory.common = { ...memory.common, ...values };
    },
    onChange: () => () => {},
  });
  startWire.markStart();
  const { registry } = await import("../exposure.js");
  registry.declare("core", JSON.parse(readFileSync(new URL("../exposure.json", import.meta.url), "utf8")).exposes);
  const { installCoreExposure } = await import("../core-exposure.js");
  await installCoreExposure({
    memorySaver: await pageMemorySaver(),
    home: { state: () => null }, renames: { state: () => null }, chrome: () => null, drawn: async () => {},
  });
  return { memory, registry, settings, change: (key, value) => registry.run("core.settings.change", { key, value, scope: "common" }) };
}

test("core.settings.change gives each setting a value of its declared type", async (t) => {
  const { memory, registry, settings, change } = await start(t);

  await t.test("an object setting takes the object", async () => {
    await change("diagnostics.log", { call: "debug" });
    assert.deepEqual(memory.common["diagnostics.log"], { call: "debug" });
    await change("diagnostics.log", {});
    assert.deepEqual(memory.common["diagnostics.log"], {});
  });

  await t.test("a string setting takes the string, also one that reads as another type", async () => {
    for (const [key, value] of [["mode", "light"], ["fixture.family", "123"], ["fixture.family", "true"], ["fixture.home", "https://example.com/"], ["fixture.shape", "beam"]]) {
      await change(key, value);
      assert.equal(memory.common[key], value, key);
    }
  });

  await t.test("the string of a control converts to a boolean or a number setting", async () => {
    for (const [key, text, value] of [["dim", "true", true], ["dim", "false", false], ["gap", "12", 12], ["fixture.columns", "100", 100], ["textSize", "1", 1]]) {
      await change(key, text);
      assert.strictEqual(memory.common[key], value, `${key} ${text}`);
    }
  });

  await t.test("the order of the window sidebars takes the whole order, and the top and bottom switches a boolean (docs/spec/settings.md#values)", async () => {
    await change("sidebarOrder", ["top", "left", "right", "bottom"]);
    assert.deepEqual(memory.common.sidebarOrder, ["top", "left", "right", "bottom"]);
    for (const key of ["top", "bottom"]) {
      await change(key, "true");
      assert.strictEqual(memory.common[key], true, key);
    }
  });

  await t.test("a value of the declared type passes without a conversion", async () => {
    for (const [key, value] of [["dim", true], ["gap", 8], ["fixture.columns", 90]]) {
      await change(key, value);
      assert.strictEqual(memory.common[key], value, key);
    }
  });

  await t.test("a value of another type is refused with its cause and changes nothing", async () => {
    for (const [key, value, cause] of [
      ["diagnostics.log", "[object Object]", "Invalid setting diagnostics.log: the policy must be an object"],
      ["diagnostics.log", [], "Invalid setting diagnostics.log: the policy must be an object"],
      ["dim", "maybe", "Invalid setting dim: \"maybe\" is not a boolean"],
      ["dim", 1, "Invalid setting dim: 1 is not a boolean"],
      ["dim", {}, "Invalid setting dim: {} is not a boolean"],
      ["gap", "wide", "Invalid setting gap: \"wide\" is not an integer from 0 to 32"],
      ["gap", "", "Invalid setting gap: \"\" is not an integer from 0 to 32"],
      ["gap", true, "Invalid setting gap: true is not an integer from 0 to 32"],
      ["gap", null, "Invalid setting gap: null is not an integer from 0 to 32"],
      ["mode", {}, "Invalid setting mode: {} is not one of \"dark\", \"light\", \"system\""],
      ["top", "maybe", "Invalid setting top: \"maybe\" is not a boolean"],
      ["sidebarOrder", ["left", "left", "top", "bottom"], "Invalid setting sidebarOrder: [\"left\",\"left\",\"top\",\"bottom\"] is not an order of \"left\", \"right\", \"top\", \"bottom\""],
      ["sidebarOrder", ["left", "right", "top"], "Invalid setting sidebarOrder: [\"left\",\"right\",\"top\"] is not an order of \"left\", \"right\", \"top\", \"bottom\""],
      ["sidebarOrder", ["left", "right", "top", "middle"], "Invalid setting sidebarOrder: [\"left\",\"right\",\"top\",\"middle\"] is not an order of \"left\", \"right\", \"top\", \"bottom\""],
      ["sidebarOrder", "left,right,top,bottom", "Invalid setting sidebarOrder: \"left,right,top,bottom\" is not an order of \"left\", \"right\", \"top\", \"bottom\""],
      ["fixture.family", {}, "Invalid setting fixture.family: string value must be non-empty and at most 40 characters"],
      ["fixture.family", 5, "Invalid setting fixture.family: string value must be non-empty and at most 40 characters"],
    ]) {
      const before = structuredClone(memory.common);
      await assert.rejects(change(key, value), (error) => {
        assert.equal(error.message, cause);
        assert.equal(error.code, INVALID_PARAMS, `${key} ${JSON.stringify(value)}`);
        return true;
      }, `${key} took ${JSON.stringify(value)}`);
      assert.deepEqual(memory.common, before, `${key} changed the stored settings`);
    }
  });

  await t.test("an unknown setting is refused", async () => {
    await assert.rejects(change("noSuchSetting", "x"), (error) => {
      assert.equal(error.message, "Unknown setting: noSuchSetting");
      assert.equal(error.code, INVALID_PARAMS);
      return true;
    });
  });

  await t.test("without a scope the change sets the common value while a project is selected", async () => {
    memory.projects.push({ id: "project-1", root: "/fixture", settings: {} });
    await settings.selectProject("project-1");
    await registry.run("core.settings.change", { key: "gap", value: 3 });
    assert.equal(memory.common.gap, 3);
    assert.deepEqual(memory.projects[0].settings, {});
  });

  // A global key in the project scope is invalid params of the command, and nothing is stored (docs/spec/projects.md#settings).
  await t.test("a global key in the project scope is refused with -32602 by core.settings.change and core.settings.set", async () => {
    for (const run of [
      () => registry.run("core.settings.change", { key: "projectOpening", value: "tabs", scope: "project" }),
      () => registry.run("core.settings.set", { patch: { projectOpening: "tabs" }, scope: "project" }),
    ]) {
      await assert.rejects(run(), (error) => {
        assert.equal(error.message, "projectOpening is global");
        assert.equal(error.code, INVALID_PARAMS);
        return true;
      });
      assert.deepEqual(memory.projects[0].settings, {});
    }
  });

  await t.test("a refused write answers its caller, and the next write reaches the store", async () => {
    memory.refusals = 1;
    await assert.rejects(change("gap", 7), /the disk is full/);
    await change("gap", 9);
    assert.equal(memory.common.gap, 9);
    await settings.flushSettings();
  });

  // A change that passes its checks is a valid request, so a write that the host refuses fails as the handler, -32000, with the
  // error of the host (docs/spec/projects.md#settings).
  await t.test("a write that the host refuses fails as the command, not as invalid params", async () => {
    for (const [name, params] of [
      ["core.settings.change", { key: "gap", value: 5, scope: "common" }],
      ["core.settings.set", { patch: { gap: 6 }, scope: "common" }],
    ]) {
      memory.refusals = 1;
      const reply = await registry.handle({ method: "command.run", params: { name, params, caller: { kind: "outside" } } });
      assert.deepEqual(reply.error, { code: FAILED, message: "the disk is full" }, name);
      await settings.flushSettings();
    }
  });

  await t.test("every setting declares the type of its default", () => {
    for (const [key, value] of Object.entries(settings.defaults)) {
      assert.equal(settings.settingType(key), typeof value, key);
    }
  });

  await t.test("error toast preferences accept and reload saved whole seconds", async (t) => {
    t.mock.timers.enable({ apis: ["setTimeout"] });
    await assert.rejects(change("problemToastDismissSeconds", "2.5"), /Invalid setting problemToastDismissSeconds/);
    assert.equal(Object.hasOwn(memory.common, "problemToastDismissSeconds"), false);
    await change("problemToastDismissSeconds", "7");
    await change("autoDismissProblemToasts", "true");
    assert.equal(memory.common.problemToastDismissSeconds, 7);
    assert.equal(memory.common.autoDismissProblemToasts, true);
    const saved = structuredClone(memory);
    await change("problemToastDismissSeconds", 2);
    await change("autoDismissProblemToasts", false);
    settings.beginSettings(saved, null);
    assert.equal(settings.value("problemToastDismissSeconds"), 7);
    assert.equal(settings.value("autoDismissProblemToasts"), true);
    const { errorToasts } = await import("../shown-errors.js");
    const { notificationStore } = await import("../tab-reports.js");
    const errors = errorToasts(document);
    errors.show("restored preference", "", "settings fixture");
    const shownTitles = () => notificationStore().toasts().map((toast) => toast.title);
    t.mock.timers.tick(6999);
    assert.deepEqual(shownTitles(), ["restored preference"]);
    t.mock.timers.tick(1);
    assert.deepEqual(shownTitles(), [], "the delay of the restored setting closes the problem toast");
  });
});
