// The group Notifications of the page Behavior (docs/spec/notifications.md#settings): five global rows in the declared order, the delay indented
// and disabled while its switch is off, and its stepper bounded to 1 to 60 seconds with the default 5.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { JSDOM } from "jsdom";
import { installExposure } from "../exposure.js";
import { beginSettings } from "../settings.js";
import { declaredPageOf } from "../settings-declared.js";
import { rangeOf, rowsOf, sectionsOf } from "../settings-rows.js";

installExposure(JSON.parse(readFileSync(new URL("../exposure.json", import.meta.url), "utf8")));

// The group is the declared section notices of the page behavior in settingsPages (docs/spec/settings.md#behavior).
const notices = () => sectionsOf("behavior").find((section) => section.id === "notices");

function drawn(t, values = {}) {
  const dom = new JSDOM("<body></body>");
  t.after(() => dom.window.close());
  Object.assign(globalThis, { window: dom.window, document: dom.window.document });
  beginSettings({ common: values, projects: [] }, null);
  const root = dom.window.document.createElement("div");
  root.append(...declaredPageOf("behavior"));
  return root;
}

test("the group Notifications declares its five global rows in order, with the delay depending on its switch", () => {
  assert.equal(notices().label, "알림");
  const items = notices().items;
  const rows = rowsOf("behavior").filter((row) => row.section === "notices");
  assert.deepEqual(rows.map((row) => row.key), ["toastStyle", "noticeCenterStyle", "quietToasts", "autoDismissProblemToasts", "problemToastDismissSeconds"]);
  for (const item of items) assert.equal(item.scope, "global", `${item.key} is global only`);
  assert.equal(rows.at(-1).depends, "autoDismissProblemToasts");
  assert.deepEqual(rows.map((row) => row.form), ["choice", "choice", "switch", "switch", "stepper"]);
});

test("the delay stepper is bounded to 1 to 60 seconds", () => {
  assert.deepEqual(rangeOf("problemToastDismissSeconds"), [1, 60]);
});

test("the group draws its rows with their labels, and the delay is indented and disabled while the switch is off", (t) => {
  const root = drawn(t, { autoDismissProblemToasts: false });
  const group = [...root.querySelectorAll(".set-group[role=group]")].find((el) => el.querySelector(".set-group__name").textContent === "알림");
  assert.ok(group, "the group 알림 is drawn");
  // A sub row stands in the line of its branch (settingsRowBranch).
  const rows = [...group.querySelectorAll(":scope > .set-box > .set-row, :scope > .set-box > .set-row-branch > .set-row")];
  assert.deepEqual(rows.map((row) => row.dataset.row), ["toastStyle", "noticeCenterStyle", "quietToasts", "autoDismissProblemToasts", "problemToastDismissSeconds"]);
  assert.deepEqual(rows.map((row) => row.querySelector(".set-row__name").textContent), ["토스트 모양", "알림 센터", "조용히", "오류·경고 자동 닫힘", "닫힐 때까지"]);
  const delay = rows.at(-1);
  assert.equal(delay.parentElement.classList.contains("set-row-branch"), true, "the delay row is indented");
  const controls = [...delay.querySelectorAll("input, button")];
  assert.ok(controls.length > 0 && controls.every((el) => el.disabled), "the delay is disabled while the switch is off");
});

test("the delay is enabled while the switch is on", (t) => {
  const root = drawn(t, { autoDismissProblemToasts: true });
  const group = [...root.querySelectorAll(".set-group[role=group]")].find((el) => el.querySelector(".set-group__name").textContent === "알림");
  // A row carries its own padding (settingsRow, F1987-31.16), and the delay is a sub row in the line of its branch (settingsRowBranch).
  const delay = [...group.querySelectorAll(":scope > .set-box > :is(.set-row, .set-row-wide), :scope > .set-box > .set-row-branch > :is(.set-row, .set-row-wide)")].at(-1);
  assert.equal(delay.dataset.row, "problemToastDismissSeconds");
  const controls = [...delay.querySelectorAll("input, button")];
  assert.ok(controls.length > 0 && controls.every((el) => !el.disabled), "the delay is enabled while the switch is on");
});

test("the group Project folder on the page Workspace draws the folder row with its button that chooses the folder", async (t) => {
  // The folder row shows projectsFolder and its Browse button runs core.settings.choose-folder for that key (docs/spec/settings.md#controls).
  const { declaredPageOf: pageOf } = await import("../settings-declared.js");
  const dom = new JSDOM("<body></body>");
  t.after(() => dom.window.close());
  Object.assign(globalThis, { window: dom.window, document: dom.window.document });
  beginSettings({ common: { projectsFolder: "~/Work" }, projects: [] }, null);
  const root = dom.window.document.createElement("div");
  root.append(...pageOf("workspace"));
  const group = [...root.querySelectorAll(".set-group[role=group]")].find((el) => el.querySelector(".set-group__name").textContent === "프로젝트 폴더");
  assert.ok(group, "the group 프로젝트 폴더 is drawn");
  const row = group.querySelector(':scope > .set-box > .set-row[data-row="projectsFolder"]');
  assert.ok(row, "the folder row is drawn");
  assert.ok(row.textContent.includes("~/Work"), "the row shows the value of projectsFolder");
  const button = row.querySelector('button[data-command="core.settings.choose-folder"]');
  assert.ok(button, "the folder row has the button that chooses the folder");
  assert.equal(JSON.parse(button.dataset.params ?? "{}").key, "projectsFolder");
});
