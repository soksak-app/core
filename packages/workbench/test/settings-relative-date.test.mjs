// The update date of a registry entry shows as a relative day counted from the current day, in the forms of the project list:
// Today, Yesterday, <n> days ago within the last week, and <M>/<D> for older days (docs/spec/settings.md#browse).
import assert from "node:assert/strict";
import test from "node:test";
import { startSettingsTab, openSettingsTab } from "./support/settings-tab-window.mjs";

// The install and the plugin page commands of the declared BrowseRow item of workbench.json, by position.
const ROW_COMMANDS = ["core.plugins.install", "core.settings-tab.plugin"];

const ctx = await startSettingsTab(null, { wireCase: "settings-relative-date" });
await openSettingsTab(ctx);
const { browseRow } = await import("../settings-plugins.js");

const entry = { id: "aa", name: "Aa", description: "", package: "@x/aa", installed: null, latest: "1.0.0", sidecars: [], maker: "acme", categories: [] };

// dateDaysAgo returns the calendar day n days before today as YYYY-MM-DD, in the local time zone.
function dateDaysAgo(n) {
  const day = new Date();
  const past = new Date(day.getFullYear(), day.getMonth(), day.getDate() - n);
  const pad = (value) => String(value).padStart(2, "0");
  return `${past.getFullYear()}-${pad(past.getMonth() + 1)}-${pad(past.getDate())}`;
}

function metaOf(updated) {
  return browseRow({ ...entry, updated }, ROW_COMMANDS).querySelector(".set-caption")?.textContent;
}

test("an update date of today shows 업데이트 오늘", () => {
  assert.equal(metaOf(dateDaysAgo(0)), "acme · 업데이트 오늘");
});

test("an update date of yesterday shows 업데이트 어제", () => {
  assert.equal(metaOf(dateDaysAgo(1)), "acme · 업데이트 어제");
});

test("an update date within the last week shows 업데이트 <n>일 전", () => {
  assert.equal(metaOf(dateDaysAgo(3)), "acme · 업데이트 3일 전");
});

test("an update date older than a week shows 업데이트 <M>월 <D>일", () => {
  assert.equal(metaOf("2026-03-01"), "acme · 업데이트 3월 1일");
});
