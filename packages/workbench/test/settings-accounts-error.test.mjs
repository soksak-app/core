// The account row of the plugin page of the settings tab shows the text of a failed status run as its error in the inline form, which writes
// the record of the error once and shows no toast (docs/spec/plugins.md#accounts, docs/spec/exposure.md#error-presentation).
// The host calls are answered by the page-wire case settings-accounts-status-failed.
import assert from "node:assert/strict";
import test from "node:test";
import { selectPageWire } from "@soksak/runtime";
let startSettingsTab, openSettingsTab, declareAccountReplies;

const PATTERNS = [{ pattern: "[a-z]+" }, { pattern: "/.+" }];
const wire = selectPageWire("settings-accounts-status-failed");
// The support modules below read host, so they are imported after the case is selected (scripts/check-page-wire-imports.mjs).
({ startSettingsTab, openSettingsTab, declareAccountReplies } = await import("./support/settings-tab-window.mjs"));
// The replies of the host calls of the test: the plugin state, the account homes and the two status runs.
declareAccountReplies(wire, [
  { result: { code: 0, stdout: "{\"login\":true,\"source\":null,\"until\":\"2026-12-01T09:00:00+09:00\",\"usage\":[{\"label\":\"5시간\",\"used\":42,\"resets\":\"2026-11-26T15:00:00+09:00\"}]}\n", stderr: "", truncated: { stdout: false, stderr: false } } },
  { result: { code: 1, stdout: "", stderr: "codex: command not found\n", truncated: { stdout: false, stderr: false } } },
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

test("a failed status run shows its text as the error of its account row in the inline form, with no toast", async () => {
  await openSettingsTab(ctx);
  await ctx.run("core.settings-tab.plugin", { plugin: "agents" });
  await settled();
  await settled();
  const text = "account personal: account-status exited with 1: codex: command not found";
  const rows = [...document.querySelectorAll('[data-expose="core.settings-tab.account"]')];
  assert.deepEqual(rows.map((row) => row.dataset.account), ["work", "personal"]);
  // The error line is the generated controlsHelpLine: shown, with an error text part, which no warn tone marks.
  const error = (row) => row.querySelector('.set-help[data-shown="true"] .set-help__text:not(.set-help__text--warn)');
  assert.equal(error(rows[1])?.textContent, text, "the row of the failed account shows no error");
  assert.equal(error(rows[0]), null, "the row of the account that read its state shows an error");
  assert.deepEqual(shown, [], "the row draws the error in the inline form, and no toast is shown for it");
  await wire.finish();
});
