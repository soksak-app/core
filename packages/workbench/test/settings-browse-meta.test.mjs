// A row of Browse shows the official badge when the maker is soksak, and the meta line of category labels, maker, installs and update
// date of the registry entry, with each part without a value left out (docs/spec/settings.md#browse).
import assert from "node:assert/strict";
import test from "node:test";
import { startSettingsTab, openSettingsTab } from "./support/settings-tab-window.mjs";

// The install and the plugin page commands of the declared BrowseRow item of workbench.json, by position.
const ROW_COMMANDS = ["core.plugins.install", "core.settings-tab.plugin"];

const ctx = await startSettingsTab(null, { wireCase: "settings-browse-meta" });
await openSettingsTab(ctx);
const { browseRow } = await import("../settings-plugins.js");

const entry = { id: "aa", name: "Aa", description: "", package: "@x/aa", installed: null, latest: "1.0.0", sidecars: [], installs: 1234 };

test("a browse row of a soksak plugin shows the badge 공식 after its name", () => {
  const row = browseRow({ ...entry, maker: "soksak", categories: [], updated: null }, ROW_COMMANDS);
  const badges = [...row.querySelectorAll(".set-badge, .badge")].map((el) => el.textContent);
  assert.ok(badges.includes("공식"), `the badges are ${JSON.stringify(badges)}`);
});

test("the meta line of a browse row holds the category label, the maker and the update date", () => {
  const row = browseRow({ ...entry, maker: "soksak", categories: ["terminal"], updated: "2026-03-01" }, ROW_COMMANDS);
  const meta = row.querySelector(".set-caption")?.textContent;
  assert.equal(meta, "터미널 · soksak · 설치 1.2k · 업데이트 3월 1일", `the meta line is ${JSON.stringify(meta)}`);
});

test("a browse row of a community plugin without categories or an update date shows only the maker", () => {
  const row = browseRow({ ...entry, maker: "acme", categories: [], updated: null }, ROW_COMMANDS);
  assert.equal(row.querySelector(".set-caption")?.textContent, "acme · 설치 1.2k");
  assert.ok(![...row.querySelectorAll(".set-badge, .badge")].some((el) => el.textContent === "공식"), "a community plugin shows the badge 공식");
});

test("the installs of a browse row are the plain count below 1000, the thousands with one decimal below 10000, and whole thousands from 10000", () => {
  const meta = (installs) => browseRow({ ...entry, maker: "acme", categories: [], updated: null, installs }, ROW_COMMANDS).querySelector(".set-caption")?.textContent;
  assert.equal(meta(999), "acme · 설치 999", "999 is not shown as the plain count");
  assert.equal(meta(12345), "acme · 설치 12k", "12345 is not shown as 12k");
});
