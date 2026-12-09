// The look breaks path of the components spec (F1987-8.18, docs/spec/settings.md#page-head): a text of a path breaks its line after a
// space, a hyphen, a slash and a backslash. The page draws a wbr after each of them. mygo and gpuikit insert a zero-width space (U+200B)
// after each of them in the drawn text only, and the text that the binder gets stays the original.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import * as generator from "../generate-components.mjs";
import { readSpec } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));
const writerOf = (target, index = 0) => generator.TARGETS.filter((entry) => entry.target === target)[index].write;
const sourceOf = (relative) => readFileSync(join(REPOSITORY, relative), "utf8");

/** A text of a folder path: its text wraps anywhere and breaks at the separators of a path. */
const pathText = (change = {}) => ({
  name: "samplePath",
  family: "notice",
  summary: "a sample path",
  element: "name",
  role: null,
  params: [{ name: "name", kind: "element" }, { name: "text", kind: "text" }],
  parts: { kind: "text", text: "text" },
  look: { size: "size-caption", line: "line-caption", wrap: "anywhere", color: "fg3", breaks: "path" },
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-path" }, gpuikit: {} },
  ...change,
});

/** A minimal DOM element of the fake document, which records its children as the page builds them. */
class FakeElement {
  constructor(tag) {
    this.tag = tag;
    this.children = [];
    this.dataset = {};
    this.className = "";
  }
  replaceChildren(...nodes) {
    this.children = nodes.map((node) => (typeof node === "string" ? node : node));
  }
  setAttribute() {}
}

/** Runs the page factory of the component on the fake document and returns the element it creates. */
function pageElement(source, factory, args) {
  const body = source.replace(/^export /m, "");
  const create = new Function("FakeElement", `${body}\nreturn ${factory};`)(FakeElement);
  return create({ createElement: (tag) => new FakeElement(tag) }, args);
}

/** The children of an element as the test reads them: a text as it is, and a wbr as the name wbr. */
const summary = (element) => element.children.map((node) => (typeof node === "string" ? node : node.tag));

test("a look breaks path is accepted by the spec and every other breaks value is still refused", () => {
  const [component] = readSpec({ components: [pathText()] }, DECLARATION);
  assert.equal(component.look.breaks, "path");
  assert.throws(() => readSpec({ components: [pathText({ look: { size: "size-caption", breaks: "all" } })] }, DECLARATION), /breaks all is not keep or path/);
});

test("the page draws a wbr after each space, hyphen, slash and backslash of a path and keeps the text as it is", () => {
  const [component] = readSpec({ components: [pathText()] }, DECLARATION);
  const source = writerOf("page", 0)(component);
  const element = pageElement(source, "samplePathElement", { name: "samplePath", text: "Projects/my-app \\ x" });
  assert.deepEqual(summary(element), ["Projects/", "wbr", "my-", "wbr", "app ", "wbr", "\\", "wbr", " ", "wbr", "x"]);
  assert.equal(element.children.filter((node) => typeof node === "string").join(""), "Projects/my-app \\ x", "the text is the original");
});

test("the page path of a text without a separator has no wbr", () => {
  const [component] = readSpec({ components: [pathText()] }, DECLARATION);
  const element = pageElement(writerOf("page", 0)(component), "samplePathElement", { name: "samplePath", text: "plain" });
  assert.deepEqual(summary(element), ["plain"]);
});

test("the page rule of a path wraps the text without the pre-line of a kept break", () => {
  const [component] = readSpec({ components: [pathText()] }, DECLARATION);
  const rule = writerOf("page", 1)(component);
  assert.match(rule, /overflow-wrap:anywhere/);
  assert.doesNotMatch(rule, /pre-line/);
});

test("the mygo text of a path draws the text with the zero-width space, and the helper inserts U+200B after the four separators", () => {
  const [component] = readSpec({ components: [pathText()] }, DECLARATION);
  const go = writerOf("mygo")(component);
  assert.ok(go.includes("ui.Text(s.binder.Name(c, name, \"\"), pathBreaks(text))"), go);
  const helper = sourceOf("packages/workbench-mygo/src/components_text.go");
  assert.ok(helper.includes("func pathBreaks(text string) string {"), "components_text.go has no pathBreaks helper");
  assert.ok(helper.includes('strings.NewReplacer(" ", " \\u200b", "-", "-\\u200b", "/", "/\\u200b", "\\\\", "\\\\\\u200b").Replace(text)'), helper);
});

test("the gpuikit text of a path draws the text with the zero-width space and gives the binder the original text", () => {
  const [component] = readSpec({ components: [pathText()] }, DECLARATION);
  const rust = writerOf("gpuikit")(component);
  assert.ok(rust.includes("text: text.into(),"), rust);
  assert.ok(rust.includes(".child(crate::components::path_breaks(self.text.clone()))"), rust);
  assert.ok(rust.includes(".text(self.text)"), "the binder must keep the original text");
  assert.doesNotMatch(rust, /Bound::new\([^;]*path_breaks/);
  const helper = sourceOf("packages/workbench-gpuikit/src/components.rs");
  assert.ok(helper.includes("pub fn path_breaks(text: SharedString) -> SharedString {"), "components.rs has no path_breaks helper");
  assert.ok(helper.includes("matches!(c, ' ' | '-' | '/' | '\\\\')"), helper);
  assert.ok(helper.includes("'\\u{200b}'"), helper);
});
