// The value of the form components comes from the components spec (F1987, docs/spec/host-parity.md#components-from-one-spec): the spec
// file of controls holds the value, whose kit factory formValue the page writes in components-form.js, which ui-shapes.js copies. These
// tests draw the value of the spec in jsdom and hold it to what the hand-written formValue drew: a span of the class set-value, with
// set-value--mono while mono is set, whose text and title are the value. The rules of .set-value and .set-value--mono that the kit reads
// are held by the test of Value in ui-kit.test.mjs, which passes before and after the move.
import assert from "node:assert/strict";
import test from "node:test";
import { JSDOM } from "jsdom";
import { ELEMENTS } from "../ui-elements.js";
import { repositoryCoverage } from "../../../scripts/component-coverage.mjs";
import { TARGETS, repositorySpec } from "../../../scripts/generate-components.mjs";

const writer = (target, index = 0) => TARGETS.filter((entry) => entry.target === target)[index].write;
const valueOf = () => repositorySpec().find((component) => component.targets.page.kit === "formValue");

/** The span that the hand-written formValue drew before F1987. */
function handValue(doc, { text, mono = false }) {
  const el = doc.createElement("span");
  el.className = mono ? "set-value set-value--mono" : "set-value";
  el.textContent = text;
  el.title = text;
  return el;
}

const facts = (el) => ({ tag: el.tagName, className: el.className, title: el.title, text: el.textContent });

test("the components spec holds the value of controls, whose text is its title and whose mono is the UI mono font at set-text-sm", () => {
  const value = valueOf();
  assert.ok(value !== undefined, "no component of the spec has the kit factory formValue");
  assert.equal(value.family, "controls");
  assert.deepEqual(value.params.find((param) => param.into !== undefined)?.into, ["title"]);
  assert.deepEqual(value.look, { font: "ui-font", size: "set-text", wrap: "ellipsis", color: "fg" });
  assert.deepEqual(value.modifiers, [{ modifier: "mono", look: { font: "ui-mono-font", size: "set-text-sm" } }]);
});

test("the kit factory of the spec draws the span that the hand-written formValue drew", async () => {
  const value = valueOf();
  assert.ok(value !== undefined, "no component of the spec has the kit factory formValue");
  const { formValue } = await import(`data:text/javascript,${encodeURIComponent(writer("page")(value))}`);
  const { document } = new JSDOM("<!doctype html><body></body>").window;
  for (const options of [{ text: "claude-haiku-5-5" }, { text: "main", mono: true }, { text: "a", mono: false }]) {
    assert.deepEqual(facts(formValue(document, options)), facts(handValue(document, options)));
  }
});

test("the plugin binding has the element of the value of the spec", () => {
  assert.ok(valueOf() !== undefined, "no component of the spec has the kit factory formValue");
  assert.ok(ELEMENTS.has("sok-controls-value"), "ui-elements.js defines no sok-controls-value");
});

test("the inventory names controlsValue as the spec of the part, and every workbench and the kit draw it only inside its generated block", () => {
  const state = repositoryCoverage().find((each) => each.name === "controlsValue");
  assert.ok(state !== undefined, "the inventory has no part controlsValue");
  assert.deepEqual(state.hosts, { page: "spec", mygo: "spec", gpuikit: "spec", plugin: "spec" });
  assert.deepEqual(state.hand, []);
  assert.equal(state.fromSpec, true);
});
