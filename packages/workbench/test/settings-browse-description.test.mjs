// The page Browse names the categories in its description, which the design states as the text of the page
// (docs/spec/settings.md#browse).
import assert from "node:assert/strict";
import test from "node:test";
import { startSettingsTab, openSettingsTab } from "./support/settings-tab-window.mjs";

const ctx = await startSettingsTab(null, { start: "settings-start", });
await openSettingsTab(ctx);
await ctx.run("core.settings-tab.nav", { page: "browse" });

test("the description of Browse names the categories and the choice of a plugin", () => {
  const description = document.querySelector(".set-group__desc")?.textContent;
  assert.match(description ?? "", /^카탈로그 \d+개\. 분류를 고르고, 하나를 누르면 설치 전에 자세히 본다\.$/, `the description is ${description}`);
});
