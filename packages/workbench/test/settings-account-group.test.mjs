// The account group of a plugin page names the CLI accounts of the plugin with the description of the group of the design
// (docs/spec/settings.md#plugins). The login sentence is not part of the group.
import assert from "node:assert/strict";
import test from "node:test";
import { startSettingsTab, openSettingsTab } from "./support/settings-tab-window.mjs";

const SURFACE = { composition: { kind: "view", page: "ui/page.html", regions: [{ name: "page", kind: "document", input: "native" }], overlays: [] } };
const PATTERN = [{ pattern: "[a-z]+" }, { pattern: "/.+" }];
// The plugin store of the host: the entries of each plugin, with no record yet.
const entries = {};
const { configureData } = await import("../plugin-data.js");
configureData({
  data: {
    get: () => ({}),
    set: async () => { throw new Error("an account record was written as project data"); },
    plugin: {
      get: (plugin) => entries[plugin] ?? {},
      put: async (plugin, key, entry) => { entries[plugin] = { ...entries[plugin], [key]: entry }; return true; },
    },
  },
});

const ctx = await startSettingsTab(null, {
  wireCase: "settings-account-group",
  setup: async () => {
    const { installEnvironment } = await import("../environment.js");
    const refused = installEnvironment({
      runtime: "runtime",
      workspace: { focus: "main", grid: { root: { card: "main", tabs: [{ plugin: "gamma", title: "감마" }] } } },
      sidebars: { sets: [], links: [] },
    }, { plugins: [
      { id: "gamma", package: "@fixture/gamma", version: "1.0.0", folder: "/installed/plugin", manifest: {
        id: "gamma", name: "감마", description: "감마 계정.", maker: "soksak fixtures", mark: "g", icon: "<path/>", surface: SURFACE, categories: ["terminal"],
        data: { accounts: { schema: { type: "array" }, default: [], scope: "plugin" } },
        programs: {
          "account-status": { program: "bin/status", args: PATTERN },
          "account-login": { program: "bin/login", args: PATTERN },
          "account-logout": { program: "bin/logout", args: PATTERN },
        },
        accounts: {
          kinds: [{ value: "claude", label: "Claude Code" }],
          programs: { status: "account-status", login: "account-login", logout: "account-logout" },
        },
      } },
    ] });
    if (refused.length > 0) throw new Error(`fixture refused: ${refused.join(", ")}`);
  },
});

test("the account group of a plugin page reads the description of the design", async () => {
  await openSettingsTab(ctx);
  await ctx.run("core.settings-tab.plugin", { plugin: "gamma" });
  const group = document.querySelector('[data-group="account"]') ?? [...document.querySelectorAll(".set-group")].find((el) => el.querySelector(".set-group__name")?.textContent === "계정");
  assert.ok(group, "the plugin page shows the account group");
  assert.equal(group.querySelector(":scope > .set-group__desc")?.textContent, "에이전트 CLI 계정.");
});

// The text of the account group is declared once, in the rows section of workbench.json, which both workbenches read.
test("the account group description is declared in the rows section of workbench.json", async () => {
  const { default: declaration } = await import("../workbench.json", { with: { type: "json" } });
  assert.equal(declaration.rows.accounts.description, "에이전트 CLI 계정.");
});

// The group holds one wide row without a label, as the design draws the accounts (wide:['accounts'], noLabel): its control is the
// account list over the new account line, and no row of its own names the new account (docs/spec/settings.md#plugin-page).
test("the account group of a plugin page is one wide row whose control holds the list and the new account line", async () => {
  await openSettingsTab(ctx);
  await ctx.run("core.settings-tab.plugin", { plugin: "gamma" });
  const group = [...document.querySelectorAll(".set-group")].find((el) => el.querySelector(".set-group__name")?.textContent === "계정");
  const rows = [...group.querySelectorAll(".set-row")];
  assert.equal(rows.length, 1, "the account group holds more than one row");
  assert.ok(rows[0].classList.contains("set-row--wide"), "the account row is not wide");
  assert.equal(rows[0].querySelector(".set-row__name").textContent, "", "the account row has a label");
  const accounts = rows[0].querySelector(":scope > .set-row__control > .set-accounts");
  assert.ok(accounts, "the control of the row is not the account list");
  assert.ok(accounts.querySelector(":scope > .set-account-add"), "the new account line is not in the account list");
});
