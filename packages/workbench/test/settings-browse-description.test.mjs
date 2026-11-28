// The page Browse names the categories in its description, which the design states as the text of the page head; the group of the
// page draws no description (docs/spec/settings.md#browse).
import assert from "node:assert/strict";
import test from "node:test";
import { startSettingsTab, openSettingsTab } from "./support/settings-tab-window.mjs";

const ctx = await startSettingsTab(null, { wireCase: "settings-browse-description" });
await openSettingsTab(ctx);
await ctx.run("core.settings-tab.nav", { page: "browse" });

test("the description of Browse names the categories and the choice of a plugin", () => {
  const description = document.querySelector("#settingsTab .set-head__desc")?.textContent;
  assert.match(description ?? "", /^카탈로그 \d+개\. 분류를 고르고, 하나를 누르면 설치 전에 자세히 본다\.$/, `the description is ${description}`);
});

test("the group of Browse draws no description line", () => {
  assert.equal(document.querySelector("#settingsTab .set-group__desc"), null, "the group of Browse draws a description");
});
