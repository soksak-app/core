// A text and a button of a label take the look hidden, as a row and a button of an icon do (F1987-56.03): the page keeps the hidden
// attribute over the display of the part by .<class>[hidden]{display:none}; mygo and gpuikit draw no part that the caller hides, so they
// write nothing for it. The items of a status bar are such parts: the bar hides a slot whose value is not set, and the page hid them by
// the hand rule .statusbar[hidden],.statusbar__item[hidden] of app.css.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { unplacedRules } from "../component-coverage.mjs";
import { readSpec, TARGETS } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const read = (path) => readFileSync(join(REPOSITORY, path), "utf8");
const DECLARATION = JSON.parse(read("packages/workbench/workbench.json"));
const STATUS = JSON.parse(read("docs/spec/components/status.json")).components;
const write = (target, comment) => TARGETS.find((each) => each.target === target && each.comment === comment).write;

// The sample button has the shape of statusButton: an element name that its press binds.
const part = (kind, look) => ({
  name: "sampleItem", family: "status", summary: "a sample item", element: kind === "button" ? "name" : null, role: kind === "button" ? "button" : null,
  params: [...(kind === "button" ? [{ name: "name", kind: "element" }] : []), { name: "label", kind: "text" }], parts: { kind, text: "label" },
  look: { size: "statusbar-text", color: "fg3", ...look },
  states: [], behaviors: kind === "button" ? ["press"] : [], targets: { page: { class: "sample-item" } },
});
const readOne = (component) => readSpec({ components: [component] }, DECLARATION)[0];

test("a text and a button of a label take the look hidden and refuse another value", () => {
  for (const kind of ["text", "button"]) {
    assert.doesNotThrow(() => readOne(part(kind, { hidden: true })), kind);
    assert.throws(() => readOne(part(kind, { hidden: false })), /the look hidden is not true/, kind);
  }
});

test("the page keeps the hidden attribute of the part over its display, and mygo and gpuikit write the same part", () => {
  const css = write("page", "css")(readOne(part("text", { hidden: true }))).split("\n");
  assert.ok(css.includes(".sample-item[hidden]{display:none}"), css.join("\n"));
  const button = write("page", "css")(readOne(part("button", { hidden: true }))).split("\n");
  assert.ok(button.includes("button.sample-item[hidden]{display:none}"), button.join("\n"));
  for (const [target, comment] of [["mygo", "go"], ["gpuikit", "rust"]]) {
    assert.equal(write(target, comment)(readOne(part("text", { hidden: true }))), write(target, comment)(readOne(part("text", {}))), target);
  }
});

test("the status bar and its items hide by the spec, and no hand rule of the page hides them", () => {
  for (const name of ["statusBar", "statusText", "statusButton"]) assert.equal(STATUS.find((each) => each.name === name).look.hidden, true, name);
  const app = read("packages/workbench/app.css");
  assert.match(app, /^\.statusbar\[hidden\]\{display:none\}$/m);
  assert.match(app, /^\.statusbar__item\[hidden\]\{display:none\}$/m);
  const loose = unplacedRules().map((rule) => rule.selector);
  for (const selector of [".statusbar[hidden]", ".statusbar__item[hidden]"]) assert.ok(!loose.includes(selector), `the loose rule ${selector} stays`);
});
