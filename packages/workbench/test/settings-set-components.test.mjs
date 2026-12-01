// The set components of the sidebar sets page (docs/spec/settings.md#set-editor): the editor shows the empty-name line under its name
// field, the button core.settings-tab.create draws the plus icon, and each option of the section select shows the plugin id as its hint.
import assert from "node:assert/strict";
import test from "node:test";
import { JSDOM } from "jsdom";

const dom = new JSDOM("<!doctype html><body></body>", { url: "https://example.test/" });
globalThis.window = dom.window;
globalThis.document = dom.window.document;
// jsdom has no layout; the select scrolls its highlighted option into view, which needs no result in this test.
dom.window.Element.prototype.scrollIntoView = function scrollIntoView() {};

// The core declaration of the page (exposure.json) is installed as the page installs it, so the commands of the components are declared.
const { installExposure } = await import("../exposure.js");
installExposure((await import("../exposure.json", { with: { type: "json" } })).default);
const { setEditor, setNewButton } = await import("../settings-components.js");

const SET = { id: "set-1", title: "", layout: "list", sections: [{ id: "alpha.list", label: "목록", plugin: "alpha", missing: null }] };
const REMAINING = [{ id: "beta.tree", label: "트리", plugin: "beta" }];

test("the set editor shows the empty-name line under its name field, and no line for a name", () => {
  const empty = setEditor({ set: SET, remaining: REMAINING, scope: "common" });
  assert.ok(empty.textContent.includes("이름이 필요하다."), "the empty name shows the line");
  const named = setEditor({ set: { ...SET, title: "작업" }, remaining: REMAINING, scope: "common" });
  assert.ok(!named.textContent.includes("이름이 필요하다."), "a name shows no line");
});

test("the button 새 세트 draws the plus icon", () => {
  const button = setNewButton({ scope: "common" });
  assert.equal(button.textContent, "새 세트");
  assert.ok(button.querySelector("svg") !== null, "the button holds an svg icon");
});

test("each section option of 섹션 추가… shows the plugin id as its hint", () => {
  const editor = setEditor({ set: SET, remaining: REMAINING, scope: "common" });
  editor.querySelector('[data-expose="core.settings-tab.add"]').click();
  const hints = [...editor.querySelectorAll(".set-opt__hint")].map((el) => el.textContent);
  assert.deepEqual(hints, ["beta"], "the option shows the plugin id");
});

test("a set row shows 완료 while the set is edited, and 편집 otherwise", async () => {
  const { setRow } = await import("../settings-components.js");
  const idle = setRow({ set: SET, usedBy: [], editing: false, scope: "common" });
  assert.deepEqual([...idle.querySelectorAll("button")].map((el) => el.textContent), ["편집", "삭제"]);
  const editing = setRow({ set: SET, usedBy: [], editing: true, scope: "common" });
  assert.deepEqual([...editing.querySelectorAll("button")].map((el) => el.textContent), ["완료", "삭제"]);
});

test("the set list draws a row per set, the editor under the edited row, and 새 세트 last", async () => {
  const { setList } = await import("../settings-components.js");
  const sets = [{ ...SET, id: "set-1", title: "작업" }, { ...SET, id: "set-2", title: "보조", sections: [] }];
  const list = setList({ sets, editingId: "set-2", usedBy: () => [], remainingOf: () => REMAINING, scope: "common" });
  // The new set button stands in its own line, the block .sets__new, where it keeps its own width (docs/spec/settings.md#sidebar-sets).
  assert.deepEqual([...list.children].map((el) => el.className.split(" ")[0]), ["set-set", "set-set", "set-edit", "sets__new"]);
  assert.equal(list.lastElementChild.firstElementChild.className.split(" ")[0], "set-btn");
  assert.equal(list.lastElementChild.textContent, "새 세트");
});
