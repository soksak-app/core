// The page head of the agents page shows the common-only badge in place of the scope control, because the page has a setting that no project
// can override (docs/spec/settings.md#page-head, docs/spec/settings.md#agents).
import assert from "node:assert/strict";
import test from "node:test";
import { startSettingsTab, openSettingsTab } from "./support/settings-tab-window.mjs";

const ctx = await startSettingsTab(null, { start: "settings-agents-head-run",
  project: "prj-a",
  setup: async () => ({ common: {}, projects: [{ id: "prj-a", root: "/work/a", title: "a", spaces: [], settings: {} }] }),
});

test("the page head of the agents page shows the common-only badge and no scope control", async () => {
  await openSettingsTab(ctx);
  await ctx.run("core.settings-tab.nav", { page: "agents" });
  const head = ctx.document.querySelector(".set-head__scope");
  assert.equal(head.textContent, "전역 전용", "the head of 에이전트 연동 shows the badge");
  assert.equal(head.querySelector('[data-expose="core.settings-tab.scope"]'), null, "the head of 에이전트 연동 shows no scope control");
});
