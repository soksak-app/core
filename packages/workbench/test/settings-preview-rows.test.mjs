// The plugin page before installation has the rows categories, maker and update date from the registry entry, before requires, sidecars and contributes
// (docs/spec/settings.md#plugin-page).
import assert from "node:assert/strict";
import test from "node:test";
import { startSettingsTab, openSettingsTab } from "./support/settings-tab-window.mjs";

const ctx = await startSettingsTab(null, { wireCase: "settings-preview-rows" });
await openSettingsTab(ctx);
const { infoCard } = await import("../settings-plugins.js");

const item = { id: "aa", name: "Aa", description: "", package: "@x/aa", installed: null, latest: "1.0.0", sidecars: [], dependencies: [], maker: "soksak", categories: ["terminal"], updated: "2026-03-01" };

test("the page before installation shows the category label, the maker with 공식 and the update date", () => {
  const text = infoCard(item, null).textContent;
  assert.ok(text.includes("분류") && text.includes("터미널"), `the category row is missing in ${JSON.stringify(text)}`);
  assert.ok(text.includes("만든 이") && text.includes("soksak (공식)"), `the maker row is missing in ${JSON.stringify(text)}`);
  assert.ok(text.includes("업데이트") && text.includes("3월 1일"), `the update row is missing in ${JSON.stringify(text)}`);
});

test("the page before installation shows the install count between the maker and the update date, in the browse form", () => {
  const text = infoCard({ ...item, installs: 1234 }, null).textContent;
  const at = (label) => text.indexOf(label);
  assert.ok(text.includes("설치 수") && text.includes("1.2k"), `the install count row is missing in ${JSON.stringify(text)}`);
  assert.ok(at("만든 이") < at("설치 수") && at("설치 수") < at("업데이트"), `the install count row is out of order in ${JSON.stringify(text)}`);
});
