// The data components of a plugin page read the statuses that the plugin declares (docs/spec/settings.md#controls): a Badge the state
// badges, a Chip with a source its chips and a Status its rows. A status that the plugin has not registered gives null and draws
// nothing; a value that the plugin sends draws the component again.
import assert from "node:assert/strict";
import test from "node:test";
import { startSettingsTab, openSettingsTab } from "./support/settings-tab-window.mjs";

const SURFACE = { composition: { kind: "view", page: "ui/page.html", regions: [{ name: "page", kind: "document", input: "native" }], overlays: [] } };
const list = (properties) => ({ type: "array", items: { type: "object", properties: Object.fromEntries(properties.map((name) => [name, { type: "string" }])) } });
const command = (name) => ({ name, description: "Does nothing.", params: { type: "object", properties: { id: { type: "string" }, value: { type: "string" } } }, result: { type: "object" } });
const EXPOSES = {
  status: [
    { name: "probe.badges", description: "The badges.", schema: list(["label", "tone"]) },
    { name: "probe.chips", description: "The chips.", schema: list(["value", "label"]) },
    { name: "probe.rows", description: "The rows.", schema: list(["id", "label", "path", "state"]) },
  ],
  element: [],
  commands: [command("probe.chip"), command("probe.fix")],
};
const ctx = await startSettingsTab(null, {
  wireCase: "settings-plugin-data-sources",
  setup: async () => {
    const { installEnvironment } = await import("../environment.js");
    const refused = installEnvironment({
      runtime: "runtime",
      workspace: { focus: "main", grid: { root: { card: "main", tabs: [{ plugin: "probe", title: "시험" }] } } },
      sidebars: { sets: [], links: [] },
    }, { plugins: [
      { id: "probe", package: "@fixture/probe", version: "1.0.0", folder: "/installed/plugin", manifest: {
        id: "probe", name: "시험", description: "데이터 시험.", maker: "soksak fixtures", mark: "p", icon: "<path/>", surface: SURFACE, exposes: EXPOSES,
        settings: [{ id: "main", label: "기본", description: "시험 페이지.", sections: [{ id: "data", label: "데이터", items: [
          { component: "Badge", label: "상태 배지", source: "probe.badges" },
          { component: "Chip", label: "칩", source: "probe.chips", command: "probe.chip" },
          { component: "Status", label: "연동", source: "probe.rows", commands: ["probe.fix"] },
        ] }] }],
      } },
    ] });
    if (refused.length > 0) throw new Error(`fixture refused: ${refused.join(", ")}`);
  },
});

// The settings tab opens once for the file, so each test runs alone as well as after the others.
await openSettingsTab(ctx);

const rowOf = (component) => document.querySelector(`.set-row[data-component="${component}"]`);
// The state module of the plugin registers each status at its first value and sends each later value to its subscribers.
const table = ctx.registry.plugin("probe");
const values = new Map();
const listeners = new Map();
const send = async (name, value) => {
  const registered = values.has(name);
  values.set(name, value);
  if (!registered) {
    listeners.set(name, new Set());
    table.status(name, () => values.get(name), (fn) => {
      listeners.get(name).add(fn);
      return () => listeners.get(name).delete(fn);
    });
  } else for (const fn of listeners.get(name)) fn(value);
  await ctx.registry.idle();
};

test("a plugin data component draws nothing while no surface of the plugin sends its status", async () => {
  await ctx.run("core.settings-tab.plugin", { plugin: "probe" });
  for (const component of ["Badge", "Chip", "Status"]) assert.ok(rowOf(component), `the plugin page has no ${component} row`);
  assert.equal(rowOf("Badge").querySelectorAll(".set-badge").length, 0);
  assert.equal(rowOf("Chip").querySelectorAll('[data-expose="core.settings-tab.chip-item"], .set-chip').length, 0);
  assert.equal(rowOf("Status").querySelectorAll(".set-status__row").length, 0);
  // A Status without rows draws no list: the bordered box of the design holds rows, and an empty box is a line the design does not show.
  assert.equal(rowOf("Status").querySelector(".set-status"), null, "a Status without rows draws its empty list box");
});

test("the values that a surface of the plugin sends draw the badges, the chips and the status rows", async () => {
  await ctx.run("core.settings-tab.plugin", { plugin: "probe" });
  // A Badge takes the five tones of every Badge, err among them (docs/spec/settings.md#special-components).
  await send("probe.badges", [{ label: "설치됨", tone: "ok" }, { label: "다름", tone: "warn" }, { label: "오류", tone: "err" }]);
  await send("probe.chips", [{ value: "dom", label: "DOM" }]);
  await send("probe.rows", [{ id: "mcp", label: "MCP 등록", path: "~/.claude.json", state: "diff" }, { id: "hook", label: "훅", path: "~/h.json", state: "ok" }]);
  assert.deepEqual([...rowOf("Badge").querySelectorAll(".set-badge")].map((el) => el.textContent.trim()), ["설치됨", "다름", "오류"]);
  assert.deepEqual([...rowOf("Chip").querySelectorAll(".set-chip")].map((el) => el.textContent.trim()), ["DOM"]);
  const rows = [...rowOf("Status").querySelectorAll(".set-status__row")];
  assert.deepEqual(rows.map((el) => el.dataset.key), ["probe.rows:mcp", "probe.rows:hook"]);
  assert.deepEqual(rows.map((el) => el.dataset.expose), ["core.settings-tab.status-row", "core.settings-tab.status-row"]);
  assert.deepEqual(rows.map((el) => el.querySelector(".set-badge").textContent.trim()), ["다름", "설치됨"]);
  const fix = rows[0].querySelector("button");
  assert.equal(fix?.textContent.trim(), "고치기", "a row that is not ok has no action 고치기");
  assert.equal(fix.dataset.command, "probe.fix");
  assert.equal(rows[1].querySelector("button"), null, "a row that is ok has an action");
});

test("a status value outside the form of its component shows its error and no rows, until a value of the form withdraws it", async () => {
  await ctx.run("core.settings-tab.plugin", { plugin: "probe" });
  await send("probe.rows", [{ id: "mcp", label: "MCP 등록", path: "~/.claude.json", state: "busy" }]);
  const { tabErrors } = await import("../settings-errors.js");
  const error = tabErrors().find((entry) => entry.key === "settings-source:probe.rows");
  assert.match(error?.text ?? "", /^plugin probe status probe\.rows: the Status reads \[\{id, label, path, state\}\] .*"state":"busy"/);
  assert.equal(rowOf("Status").querySelectorAll(".set-status__row").length, 0, "an invalid value draws rows");
  await send("probe.rows", [{ id: "mcp", label: "MCP 등록", path: "~/.claude.json", state: "missing" }]);
  assert.equal(tabErrors().some((entry) => entry.key === "settings-source:probe.rows"), false, "a valid value keeps the error");
  assert.equal(rowOf("Status").querySelector(".set-status__row .set-badge").textContent.trim(), "없음");
});

// contract: settings.source-refusals-by-the-shared-cases
test("a status value outside the form writes the value of each case of the shared source refusals", async () => {
  const { readFileSync } = await import("node:fs");
  const { tabErrors } = await import("../settings-errors.js");
  const { cases } = JSON.parse(readFileSync(new URL("../../../docs/spec/cases/source-refusals.json", import.meta.url), "utf8"));
  assert.ok(cases.length >= 3, `source-refusals.json holds ${cases.length} cases, fewer than three`);
  const sources = { Badge: "probe.badges", Chip: "probe.chips", Status: "probe.rows" };
  await ctx.run("core.settings-tab.plugin", { plugin: "probe" });
  const shown = [];
  for (const each of cases) {
    const source = sources[each.component];
    assert.ok(source, `no item of the page is a ${each.component}`);
    // The surface sends the parsed value of the case, as the state module of a plugin sends a value.
    await send(source, JSON.parse(each.sent));
    const error = tabErrors().find((entry) => entry.key === `settings-source:${source}`);
    shown.push({ name: each.name, error: error?.text ?? null });
    await send(source, []);
  }
  assert.deepEqual(shown, cases.map((each) => ({ name: each.name, error: `plugin probe status ${sources[each.component]}: ${each.error}` })));
});

// contract: settings.number-texts-are-the-javascript-texts
test("a chip of a number value is keyed by the text of each case of the number texts", async () => {
  const { readFileSync } = await import("node:fs");
  const { cases } = JSON.parse(readFileSync(new URL("../../../docs/spec/cases/number-texts.json", import.meta.url), "utf8"));
  assert.ok(cases.length >= 8, `number-texts.json holds ${cases.length} cases, fewer than eight`);
  await ctx.run("core.settings-tab.plugin", { plugin: "probe" });
  await send("probe.chips", cases.map((each, index) => ({ value: JSON.parse(each.sent), label: `수 ${index}` })));
  const keys = [...rowOf("Chip").querySelectorAll('[data-expose="core.settings-tab.value-chip"]')].map((el) => el.dataset.key);
  assert.deepEqual(keys, cases.map((each) => each.text));
});
