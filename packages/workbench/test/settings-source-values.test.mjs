// The value that a source gives to a data component of a declared page (docs/spec/settings.md#declarations): a Status row reads the
// parts of core.setup, a Chip with source reads its {value, label} list, and a source that gives null draws the empty state of its
// component without an error.
import assert from "node:assert/strict";
import test from "node:test";
import { readFileSync } from "node:fs";
import { startSettingsTab } from "./support/settings-tab-window.mjs";

// The page class of the generated Status row, read from the components spec.
const STATUS_ROW = JSON.parse(readFileSync(new URL("../../../docs/spec/components/settings.json", import.meta.url), "utf8"))
  .components.find((part) => part.name === "settingsStatusRow").targets.page.class;

await startSettingsTab(null, { wireCase: "settings-source-values" });
const { declaredPage, registerSource } = await import("../settings-declared.js");
const { tabErrors, hideTabError } = await import("../settings-errors.js");

/** A page with one section that holds the items. */
const pageOf = (items) => ({ id: "probe", label: "시험", description: "선언 시험.", sections: [{ id: "s", label: "섹션", items }] });

/** The section element of a page with the items. */
const sectionOf = (items) => declaredPage(pageOf(items))[0];

test("a Status row of core.setup draws each part with its state, its file and its name", () => {
  registerSource("test.values.parts", () => ({
    parts: [
      { part: "path", file: "/usr/local/bin/sok", state: "ok" },
      { part: "skill", file: "~/.claude/skills/soksak", state: "missing", reason: "differs" },
      { part: "mcp", file: "~/.claude/settings.json", state: "missing", reason: "absent" },
    ],
    running: null,
  }));
  const section = sectionOf([{ component: "Status", source: "test.values.parts", label: "연동", commands: ["core.setup.install"] }]);
  // The row is the generated settingsStatusRow (docs/spec/components/settings.json): its label is the title and its tooltip the path.
  const rows = [...section.querySelectorAll(`.${STATUS_ROW}`)];
  assert.deepEqual(rows.map((row) => row.getAttribute("aria-label")), ["명령 경로", "스킬", "MCP 등록"]);
  assert.deepEqual(rows.map((row) => row.querySelector(`.${STATUS_ROW}__badge`).textContent), ["설치됨", "다름", "없음"]);
  assert.deepEqual(rows.map((row) => row.title), [
    "/usr/local/bin/sok", "~/.claude/skills/soksak", "~/.claude/settings.json",
  ]);
  assert.equal(rows[0].querySelector("button"), null, "an ok part has no action");
  assert.equal(rows[1].querySelector("button").textContent, "고치기", "a differing part names its action");
});

test("a Status row of a part with an error shows the error text through the error display path", () => {
  registerSource("test.values.part-error", () => ({
    parts: [{ part: "hook", file: "~/.claude/hooks", state: "error", error: "hook file unreadable" }],
    running: null,
  }));
  sectionOf([{ component: "Status", source: "test.values.part-error", label: "연동", commands: ["core.setup.install"] }]);
  const entry = tabErrors().find((line) => line.key === "setup:hook:~/.claude/hooks");
  assert.deepEqual(entry, { key: "setup:hook:~/.claude/hooks", text: "hook file unreadable" });
  hideTabError("setup:hook:~/.claude/hooks");
});

test("a Chip with source draws one chip for each {value, label} of the source", () => {
  registerSource("test.values.chips", () => [{ value: "dark", label: "어두움" }, { value: "light", label: "밝음" }]);
  const section = sectionOf([{ component: "Chip", source: "test.values.chips", label: "표시" }]);
  const chips = [...section.querySelectorAll(".set-chip")];
  assert.deepEqual(chips.map((chip) => chip.textContent), ["어두움", "밝음"]);
  assert.deepEqual(chips.map((chip) => chip.dataset.key), ["dark", "light"]);
});

test("a source that gives null draws the empty state of each data component without an error", () => {
  registerSource("test.values.null", () => null);
  const errorsBefore = tabErrors().length;
  const section = sectionOf([
    { component: "Badge", source: "test.values.null", label: "상태" },
    { component: "Chip", source: "test.values.null", label: "표시" },
    { component: "Status", source: "test.values.null", label: "연동", commands: ["core.setup.install"] },
  ]);
  assert.equal(section.querySelectorAll(".set-badge").length, 0, "no badges");
  assert.equal(section.querySelectorAll(".set-chip").length, 0, "no chips");
  assert.equal(section.querySelectorAll(`.${STATUS_ROW}`).length, 0, "no status rows");
  assert.equal(tabErrors().length, errorsBefore, "no error line");
});

test("a Status of core.setup before its first read draws no rows", () => {
  const section = sectionOf([{ component: "Status", source: "core.setup", label: "연동", commands: ["core.setup.install"] }]);
  assert.equal(section.querySelectorAll(`.${STATUS_ROW}`).length, 0);
});

test("a Chip with remove true draws the × of each chip, which runs the item command with the value of the chip", () => {
  const section = sectionOf([{ component: "Chip", label: "표시", values: [{ value: "dom", label: "DOM" }, { value: "gpu", label: "GPU" }],
    remove: true, command: "core.settings.open" }]);
  const buttons = [...section.querySelectorAll(".set-chip__x")];
  assert.deepEqual(buttons.map((button) => button.dataset.command), ["core.settings.open", "core.settings.open"]);
  assert.deepEqual(buttons.map((button) => JSON.parse(button.dataset.params)), [{ value: "dom" }, { value: "gpu" }]);
});

test("a Chip with remove false or without remove draws no × on its chips", () => {
  for (const item of [
    { component: "Chip", label: "표시", values: [{ value: "dom", label: "DOM" }], remove: false, command: "core.settings.open" },
    { component: "Chip", label: "표시", values: [{ value: "dom", label: "DOM" }], command: "core.settings.open" },
  ]) {
    const section = sectionOf([item]);
    assert.equal(section.querySelectorAll(".set-chip__x").length, 0);
    assert.equal(section.querySelectorAll(".set-chip").length, 1);
  }
});
