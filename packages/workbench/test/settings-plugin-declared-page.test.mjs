// The plugin page draws the sections of the settings pages that the plugin declares, each item with its component of the component set,
// through the renderer of declared pages (docs/spec/settings.md#plugin-page). A keyed item stores its value under the plugin id.
import assert from "node:assert/strict";
import test from "node:test";
import { startSettingsTab, openSettingsTab } from "./support/settings-tab-window.mjs";

const SURFACE = { composition: { kind: "view", page: "ui/page.html", regions: [{ name: "page", kind: "document", input: "native" }], overlays: [] } };
const EXPOSES = { status: [], element: [], commands: [{ name: "probe.act", description: "Does nothing.", params: { type: "object", properties: {} }, result: { type: "object" } }] };
const ctx = await startSettingsTab(null, {
  wireCase: "settings-plugin-declared-page",
  setup: async () => {
    const { installEnvironment } = await import("../environment.js");
    const refused = installEnvironment({
      runtime: "runtime",
      workspace: { focus: "main", grid: { root: { card: "main", tabs: [{ plugin: "probe", title: "시험" }] } } },
      sidebars: { sets: [], links: [] },
    }, { plugins: [
      { id: "probe", package: "@fixture/probe", version: "1.0.0", folder: "/installed/plugin", manifest: {
        id: "probe", name: "시험", description: "선언 시험.", maker: "soksak fixtures", mark: "p", icon: "<path/>", surface: SURFACE, exposes: EXPOSES,
        settings: [{ id: "main", label: "기본", description: "시험 페이지.", sections: [
          { id: "basic", label: "기본 값", description: "켜고 끄는 값.", items: [
            { component: "Toggle", key: "on", label: "켜기", default: false },
            { component: "Segmented", key: "mode", label: "방식", dependsOn: "on", values: [{ value: "a", label: "가" }, { value: "b", label: "나" }], default: "a" },
          ] },
          { id: "acts", label: "동작", items: [{ component: "Button", label: "실행", command: "probe.act" }] },
        ] }],
      } },
    ] });
    if (refused.length > 0) throw new Error(`fixture refused: ${refused.join(", ")}`);
  },
});

const groups = () => [...document.querySelectorAll(".set-group")];
const named = (label) => groups().find((el) => el.querySelector(".set-group__name")?.textContent === label);

test("the plugin page draws each declared section with its label and description, and no group 설정", async () => {
  await openSettingsTab(ctx);
  await ctx.run("core.settings-tab.plugin", { plugin: "probe" });
  const basic = named("기본 값");
  assert.ok(basic, `the plugin page has no section 기본 값: ${groups().map((el) => el.querySelector(".set-group__name")?.textContent)}`);
  assert.equal(basic.dataset.group, "basic");
  assert.equal(basic.querySelector(":scope > .set-group__desc")?.textContent, "켜고 끄는 값.");
  assert.ok(named("동작"), "the plugin page has no section 동작");
  assert.equal(named("설정"), undefined, "the plugin page draws the group 설정 of the flat rows");
  const labels = groups().map((el) => el.querySelector(".set-group__name")?.textContent);
  assert.ok(labels.indexOf("기본 값") < labels.indexOf("동작"), `the sections are not in the declared order: ${labels}`);
});

test("each declared item is a row of its component, and a keyed control stores under the plugin id", async () => {
  await openSettingsTab(ctx);
  await ctx.run("core.settings-tab.plugin", { plugin: "probe" });
  const rows = [...named("기본 값").querySelectorAll(".set-row")];
  assert.deepEqual(rows.map((el) => el.dataset.component), ["Toggle", "Segmented"]);
  assert.equal(rows[0].querySelector('[role="switch"]').dataset.set, "probe.on");
  const button = named("동작").querySelector(".set-row");
  assert.equal(button.dataset.component, "Button");
  assert.equal(button.querySelector("button").dataset.command, "probe.act");
});

test("a dependent item follows the plugin key it names: disabled while probe.on is off, enabled once it is on", async () => {
  await openSettingsTab(ctx);
  await ctx.run("core.settings-tab.plugin", { plugin: "probe" });
  const segment = () => named("기본 값").querySelector('[data-component="Segmented"] .set-segmented > button');
  assert.equal(segment().disabled, true, "the dependent item is enabled while probe.on is off");
  await ctx.run("core.settings.change", { key: "probe.on", value: true, scope: "common" });
  assert.equal(segment().disabled, false, "the dependent item stays disabled after probe.on is on");
});
