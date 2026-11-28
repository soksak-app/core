// The group Accounts of the plugin page of the settings tab (docs/spec/plugins.md#accounts, docs/spec/settings.md#plugin-page). The host calls
// are answered by the page-wire case settings-accounts-draw.
import assert from "node:assert/strict";
import test from "node:test";
import { selectPageWire } from "@soksak/runtime";
import { startSettingsTab, openSettingsTab } from "./support/settings-tab-window.mjs";

const PATTERNS = [{ pattern: "[a-z]+" }, { pattern: "/.+" }];
const wire = selectPageWire("settings-accounts-draw");

const shown = [];
const ctx = await startSettingsTab(null, {
  connect: false,
  setup: async () => {
    const { installEnvironment } = await import("../environment.js");
    const { configureData } = await import("../plugin-data.js");
    const entries = { agents: { accounts: { format: 1, value: [
      { id: "account-1", name: "업무", kind: "claude" }, { id: "account-2", name: "개인", kind: "codex" },
    ] } } };
    configureData({ data: { get: () => ({}), set: async () => {}, plugin: { get: (plugin) => entries[plugin] ?? {}, put: async () => true } } });
    const refused = installEnvironment({
      runtime: "runtime",
      workspace: { focus: "main", grid: { root: { card: "main", tabs: [] } } },
      sidebars: { sets: [], links: [] },
    }, { plugins: [{ id: "agents", package: "@fixture/agents", version: "1.0.0", folder: "/installed/plugin", manifest: {
      id: "agents", name: "에이전트", maker: "soksak fixtures", description: "에이전트 정의.",
      sections: [{ id: "agents.list", name: "목록", height: "fill", composition: { kind: "view", page: "ui/list.html" } }],
      programs: Object.fromEntries(["account-status", "account-login", "account-logout"].map((name) => [name, { program: "plugin:bin/account.mjs", args: PATTERNS }])),
      data: { accounts: { schema: { type: "array" }, default: [], scope: "plugin" } },
      accounts: {
        kinds: [{ value: "claude", label: "Claude Code" }, { value: "codex", label: "Codex" }],
        programs: { status: "account-status", login: "account-login", logout: "account-logout" },
      },
    } }] });
    if (refused.length > 0) throw new Error(`fixture refused: ${refused.join(", ")}`);
  },
});
// The plugin list of the window comes from the host state, which the page reads when it starts (installed-plugins.js).
await (await import("../installed-plugins.js")).pluginOperations.refresh();
const { installAccountsExposure } = await import("../accounts-exposure.js");
installAccountsExposure({ showError: (plugin, text) => shown.push([plugin, text]), changed: () => ctx.core.redrawSettings() });
const settled = () => new Promise((resolve) => setImmediate(resolve));
const params = (el) => JSON.parse(el.dataset.params);

test("the plugin page draws a row per account in the order of the names, with the buttons of its login", async () => {
  await openSettingsTab(ctx);
  await ctx.run("core.settings-tab.plugin", { plugin: "agents" });
  await settled();
  await settled();
  assert.deepEqual(shown, []);
  const rows = [...document.querySelectorAll('[data-expose="core.settings-tab.account"]')];
  assert.deepEqual(rows.map((row) => row.dataset.account), ["account-2", "account-1"], "the rows are not in the order of the names");
  assert.equal(rows[1].querySelector(".set-account__name").textContent, "업무", "the name of the first row is not the name of its account");
  assert.equal(rows[1].querySelector(".set-account__kind").textContent, "claude", "the kind value of the first row is not the kind value");
  assert.equal(rows[1].querySelector(".set-account__kind").title, "Claude Code", "the kind label is not the tooltip of the kind value");
  assert.equal(rows[1].querySelector(".set-badge").textContent, "로그인됨");
  assert.equal(rows[1].textContent.includes("2026-12-01T09:00:00+09:00까지"), true, "the until caption of 업무 is missing");
  assert.equal(rows[1].textContent.includes("환경 인증"), true, "the source caption of 업무 is missing");
  assert.equal(rows[0].querySelector(".set-badge").textContent, "로그인 안 됨");
  const login = document.querySelector('[data-expose="core.settings-tab.account-login"]');
  assert.deepEqual([login.dataset.command, params(login)], ["core.accounts.login", { plugin: "agents", id: "account-2" }]);
  const logout = document.querySelector('[data-expose="core.settings-tab.account-logout"]');
  assert.deepEqual([logout.dataset.command, params(logout)], ["core.accounts.logout", { plugin: "agents", id: "account-1" }]);
  const removes = [...document.querySelectorAll('[data-expose="core.settings-tab.account-remove"]')].map((el) => params(el).id);
  assert.deepEqual(removes, ["account-2", "account-1"]);
  const add = document.querySelector('[data-expose="core.settings-tab.account-add"]');
  assert.deepEqual([add.dataset.command, params(add)], ["core.accounts.add", { plugin: "agents", name: "", kind: "claude" }]);
});

test("the row shows its login as a badge, its kind value as a caption and its removal as an icon-only button titled with the name", async () => {
  await openSettingsTab(ctx);
  await ctx.run("core.settings-tab.plugin", { plugin: "agents" });
  await settled();
  const rows = new Map([...document.querySelectorAll('[data-expose="core.settings-tab.account"]')].map((row) => [row.dataset.account, row]));
  const first = rows.get("account-1");
  const badge = first.querySelector(".set-badge");
  assert.deepEqual([badge?.textContent, badge?.dataset.tone], ["로그인됨", "ok"], "the login of 업무 is not a badge with tone ok");
  const removeFirst = first.querySelector('[data-expose="core.settings-tab.account-remove"]');
  assert.equal(removeFirst.title, "업무 계정 제거", "the removal of 업무 is not titled with its name");
  assert.equal(removeFirst.textContent, "", "the removal of 업무 draws a text, want an icon only");
  const second = rows.get("account-2");
  const badgeSecond = second.querySelector(".set-badge");
  assert.deepEqual([badgeSecond?.textContent, badgeSecond?.dataset.tone], ["로그인 안 됨", "neutral"], "the login of 개인 is not a badge with tone neutral");
  const loginSecond = second.querySelector('[data-expose="core.settings-tab.account-login"]');
  assert.ok(loginSecond?.classList.contains("set-btn--sm"), "the login button of 개인 is not the small button");
});

test("the new account form draws its field in mono, its kind select and the primary button 추가 with the plus icon", async () => {
  await openSettingsTab(ctx);
  await ctx.run("core.settings-tab.plugin", { plugin: "agents" });
  await settled();
  const field = document.querySelector('[data-expose="core.settings-tab.account-name"]');
  assert.ok(field.classList.contains("text-field--mono"), "the identifier field is not in the mono font");
  const select = document.querySelector('[data-expose="core.settings-tab.account-kind"]');
  assert.ok(select.closest(".set-account__kind"), "the kind select has no set-account__kind wrapper");
  const add = document.querySelector('[data-expose="core.settings-tab.account-add"]');
  assert.ok(add.classList.contains("set-button--primary"), "the button 추가 is not the primary button");
  assert.ok(add.querySelector("svg"), "the button 추가 draws no plus icon");
});

test("the new account name and kind are kept in the state of the tab and refuse an undeclared kind", async () => {
  await openSettingsTab(ctx);
  await ctx.run("core.settings-tab.plugin", { plugin: "agents" });
  await settled();
  await ctx.run("core.settings-tab.account-name", { plugin: "agents", name: "새 업무" });
  await ctx.run("core.settings-tab.account-kind", { plugin: "agents", kind: "codex" });
  const add = document.querySelector('[data-expose="core.settings-tab.account-add"]');
  assert.deepEqual(params(add), { plugin: "agents", name: "새 업무", kind: "codex" });
  await assert.rejects(ctx.run("core.settings-tab.account-kind", { plugin: "agents", kind: "gemini" }), /account kind gemini is not declared$/);
});

test("the rename field edits one account and cancel leaves the row with its buttons", async () => {
  await openSettingsTab(ctx);
  await ctx.run("core.settings-tab.plugin", { plugin: "agents" });
  await settled();
  await ctx.run("core.settings-tab.account-edit", { plugin: "agents", id: "account-1" });
  const field = document.querySelector('[data-expose="core.settings-tab.account-edit-name"]');
  assert.equal(field.value, "업무");
  await ctx.run("core.settings-tab.account-edit-name", { plugin: "agents", name: "회사" });
  const save = document.querySelector('[data-expose="core.settings-tab.account-save"]');
  assert.deepEqual([save.dataset.command, params(save)], ["core.accounts.rename", { plugin: "agents", id: "account-1", name: "회사" }]);
  const cancel = document.querySelector('[data-expose="core.settings-tab.account-edit-cancel"]');
  assert.deepEqual([cancel.dataset.command, params(cancel)], ["core.settings-tab.account-edit", { plugin: "agents", id: null }]);
  assert.equal(document.querySelectorAll('[data-expose="core.settings-tab.account-remove"]').length, 1, "the edited row kept its buttons");
  await ctx.run("core.settings-tab.account-edit", { plugin: "agents", id: null });
  assert.equal(document.querySelectorAll('[data-expose="core.settings-tab.account-save"]').length, 0);
});

test("the account commands are refused outside a page of a plugin with accounts", async () => {
  await openSettingsTab(ctx);
  await ctx.run("core.settings-tab.plugin", { plugin: "agents" });
  await settled();
  await ctx.run("core.settings-tab.nav", { page: "look" });
  await assert.rejects(ctx.run("core.settings-tab.account-name", { plugin: "agents", name: "a" }), /no shown page lists the accounts of agents/);
  wire.finish();
});
