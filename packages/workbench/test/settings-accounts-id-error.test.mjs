// The identifier field of the row New account of the plugin page of the settings tab shows the error of an identifier outside the form and of an
// identifier that an account holds under the field, with the warn icon, through the error display path, which writes the record of each error
// once (docs/spec/plugins.md#accounts, docs/spec/settings.md#controls). The host calls are answered by the page-wire case settings-accounts-id-error.
import assert from "node:assert/strict";
import test from "node:test";
import { selectPageWire } from "@soksak/runtime";
let startSettingsTab, openSettingsTab, declareAccountReplies;

const PATTERNS = [{ pattern: "[a-z]+" }, { pattern: "/.+" }];
const wire = selectPageWire("settings-accounts-id-error");
// The support modules below read host, so they are imported after the case is selected (scripts/check-page-wire-imports.mjs).
({ startSettingsTab, openSettingsTab, declareAccountReplies } = await import("./support/settings-tab-window.mjs"));
// The replies of the host calls of the test: the plugin state, the account homes and the two status runs.
declareAccountReplies(wire, [
  { result: { code: 0, stdout: "{\"login\":true,\"source\":\"환경 인증\",\"until\":\"2026-12-01T09:00:00+09:00\",\"usage\":[{\"label\":\"5시간\",\"used\":42,\"resets\":\"2026-11-26T15:00:00+09:00\"}]}\n", stderr: "", truncated: { stdout: false, stderr: false } } },
  { result: { code: 0, stdout: "{\"login\":false,\"source\":null,\"until\":null,\"usage\":[]}\n", stderr: "", truncated: { stdout: false, stderr: false } } },
]);

const shown = [];
const ctx = await startSettingsTab(null, {
  connect: false,
  setup: async () => {
    const { installEnvironment } = await import("../environment.js");
    const { configureData } = await import("../plugin-data.js");
    const entries = { agents: { accounts: { format: 1, value: [
      { id: "work", kind: "claude" }, { id: "personal", kind: "codex" },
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

test("the identifier field is the Text of the component set, and an identifier outside the form or held by an account shows its error with the warn icon, keeps the typed text and disables 추가", async () => {
  await openSettingsTab(ctx);
  await ctx.run("core.settings-tab.plugin", { plugin: "agents" });
  await settled();
  await settled();
  // The field is the one-line field of the Text component in monospace, as every other text field of the tab (docs/spec/settings.md#controls).
  const field = document.querySelector('[data-expose="core.settings-tab.account-id"]');
  assert.ok(field?.matches("input.set-input.set-input--mono"), `the identifier field is not the Text of the component set: ${field?.className}`);
  // The search box of the tab is a component of the spec (components-form.js, input.set-search-input), so it is not an input drawn by hand.
  assert.deepEqual([...document.querySelectorAll("#settingsTab input:not(.set-input):not(.set-search-input)")].map((el) => el.className), [], "the tab draws an input outside the Text");
  const error = () => document.querySelector('[data-expose="core.settings-tab.text-error"][data-key="account-id:agents"]');
  const add = () => document.querySelector('[data-expose="core.settings-tab.account-add"]');
  for (const [id, text] of [["Bad", "소문자, 숫자, _ - 만 쓸 수 있다."], ["work", "이미 있는 식별자다."]]) {
    await ctx.run("core.settings-tab.account-id", { plugin: "agents", id });
    assert.equal(add().disabled, true, `추가 is enabled for the identifier ${id}`);
    assert.equal(error()?.textContent, text, `the identifier ${id} does not show its error`);
    assert.ok(error().querySelector("svg"), `the error of the identifier ${id} draws no warn icon`);
    assert.equal(document.querySelector('[data-expose="core.settings-tab.account-id"]').value, id, "the field does not keep the typed identifier");
  }
  await ctx.run("core.settings-tab.account-id", { plugin: "agents", id: "" });
  assert.equal(error()?.textContent, "", "the empty identifier shows an error");
  assert.deepEqual(shown, [], "the error of the identifier showed a toast");
  await wire.finish();
});
