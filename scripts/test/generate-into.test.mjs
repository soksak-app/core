// The place of a text parameter (F1987, docs/spec/host-parity.md#components-from-one-spec): into names where a text goes besides the label
// of its part, one rule for each place in every host. href is the web address of a link, whose press opens it with core.url.open {url};
// title is the tooltip of the element. The wrap anywhere wraps the lines of a text and breaks a word anywhere where no break fits.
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
const read = (component) => readSpec({ components: [component] }, DECLARATION);

/** A link whose url is its address and its title, as the link of the settings. */
const link = (change = {}) => ({
  name: "sampleLink",
  family: "controls",
  summary: "a sample link",
  element: "name",
  role: "link",
  params: [{ name: "name", kind: "element" }, { name: "label", kind: "text" }, { name: "url", kind: "text", into: ["href", "title"] }],
  parts: { kind: "text", text: "label" },
  look: { color: "rail", underline: true, wrap: "anywhere" },
  states: [],
  behaviors: ["press"],
  targets: { page: { class: "sample-link", tag: "a" } },
  ...change,
});

/** A value whose text is also its title, as the value of a row. */
const value = (change = {}) => ({
  name: "sampleValue",
  family: "controls",
  summary: "a sample value",
  element: "name",
  role: null,
  params: [{ name: "name", kind: "element" }, { name: "text", kind: "text", into: ["title"] }],
  parts: { kind: "text", text: "text" },
  look: { color: "fg", wrap: "ellipsis" },
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-value" } },
  ...change,
});

test("the reader takes a text into href and title once each, a link with its address and a title of a named element", () => {
  assert.doesNotThrow(() => read(link()));
  assert.doesNotThrow(() => read(value()));
  const texts = (...extra) => [{ name: "name", kind: "element" }, { name: "label", kind: "text" }, ...extra];
  for (const [component, refusal] of [
    [link({ params: texts({ name: "url", kind: "text", into: ["src"] }) }), /the parameter url goes into src, which is not href or title/],
    [link({ params: texts({ name: "url", kind: "text", into: [] }) }), /the parameter url goes into no place/],
    [link({ params: texts({ name: "url", kind: "text", into: ["href", "href"] }) }), /the parameter url goes into href twice/],
    [link({ params: texts({ name: "url", kind: "text", into: ["href"], optional: true }) }), /the optional parameter url goes into no place/],
    [link({ params: texts({ name: "url", kind: "text", into: ["href"] }, { name: "tip", kind: "text", into: ["href"] }) }), /the parameters url and tip go into href/],
    [link({ params: texts({ name: "url", kind: "flag", into: ["href"] }) }), /the parameter url has the unknown field into/],
    [link({ role: null, behaviors: [] }), /a link needs a parameter into href, and a parameter into href the role link/],
    [link({ params: texts({ name: "url", kind: "text", into: ["title"] }) }), /a link needs a parameter into href/],
    [link({ targets: { page: { class: "sample-link" } } }), /the page tag a needs a parameter into href, and a parameter into href the page tag a/],
    [value({ targets: { page: { class: "sample-value", tag: "a" } } }), /the page tag a needs a parameter into href/],
    [link({ behaviors: [] }), /a press needs the role button or link, and a button or a link needs press/],
    [value({ element: null, params: [{ name: "text", kind: "text", into: ["title"] }] }), /a parameter into title needs an element name/],
    [value({ params: [{ name: "name", kind: "element", optional: true }, { name: "text", kind: "text", into: ["title"] }] }), /a parameter into title needs an element name/],
    [value({ look: { color: "fg", wrap: "elide-start" } }), /a text cut at its start has its text as its title/],
  ]) {
    assert.throws(() => read(component), refusal);
  }
});

test("the page draws a link as the anchor of its address, and a title as the title of the element", () => {
  const [component] = read(link());
  const factory = writerOf("page")(component);
  assert.ok(factory.includes("export function sampleLinkElement(doc, { name, label, url } = {}) {\n"), factory);
  assert.ok(factory.includes('  const el = doc.createElement("a");\n'), factory);
  assert.ok(factory.includes("  el.href = url;\n  el.title = url;\n"), factory);
  const [kit] = read(link({ targets: { page: { class: "sample-link", tag: "a", kit: "formSampleLink" } } }));
  const shaped = writerOf("page")(kit);
  assert.ok(shaped.includes("export function formSampleLink(doc, { label, url }) {\n"), shaped);
  assert.ok(shaped.includes("  el.href = url;\n  el.title = url;\n"), shaped);
  const [titled] = read(value());
  assert.ok(writerOf("page")(titled).includes("  el.title = text;\n"), writerOf("page")(titled));
});

test("the page wraps a text anywhere with overflow-wrap anywhere", () => {
  const [component] = read(link());
  const rules = writerOf("page", 1)(component);
  assert.ok(rules.includes("overflow-wrap:anywhere"), rules);
  assert.ok(!rules.includes("white-space:nowrap"), rules);
});

test("mygo presses core.url.open with the address of a link and gives the element the tooltip of its title", () => {
  const [component] = read(link());
  const go = writerOf("mygo")(component);
  assert.ok(go.includes("func (s *Shell) sampleLink(c *ui.Context, name, label, url string) {\n"), go);
  assert.ok(go.includes('\tlink := s.binder.Press(c, name, "core.url.open", "", map[string]any{"url": url}).Role(ui.RoleLink).Label(label).Tooltip(url)'), go);
  assert.ok(!/\bcommand\b/.test(go), go);
  // The lines of a text anywhere shrink to any width and break a word that no line holds.
  assert.ok(go.includes(".Wrap().MinWidth(0).Shrink(1)"), go);
  const [titled] = read(value());
  const shown = writerOf("mygo")(titled);
  assert.ok(shown.includes(".Tooltip(text)"), shown);
});

test("gpuikit takes the press of core.url.open with the address of a link and gives the element the tooltip of its title", () => {
  const [component] = read(link());
  const rust = writerOf("gpuikit")(component);
  assert.ok(rust.includes('            .role("link")\n'), rust);
  assert.ok(rust.includes(".tipped(self.url.clone(), self.look.look())"), rust);
  // The press of a link is the press of core.url.open with its address, which the binder keeps for the press (Binder::command_press).
  assert.ok(rust.includes("self.binder.pressed_command(press)"), rust);
  assert.ok(rust.includes('command.as_ref() == "core.url.open" && params["url"] == *self.url'), rust);
  assert.ok(rust.includes(".min_w_0()"), rust);
  const [titled] = read(value());
  const shown = writerOf("gpuikit")(titled);
  assert.ok(shown.includes(".id(ElementId::Name(self.name.clone()))"), shown);
  assert.ok(shown.includes(".tipped(self.text.clone(), self.look.look())"), shown);
});

test("the element of the plugin binding presses a link and declares its press", () => {
  const [component] = read(link());
  const element = writerOf("plugin")(component);
  assert.ok(element.includes("this.pressOn(shapes.sampleLinkElement(doc, { name: this.name, label: this.label, url: this.url }))"), element);
  const types = writerOf("plugin", 1)(component);
  assert.ok(types.includes("press: CustomEvent<null>;"), types);
});

// The look of a link underlines its text, as the link of the settings; a look field that no writer draws would be a field of no host.
test("each host underlines a text whose look underlines it", () => {
  const [component] = read(link());
  assert.ok(writerOf("page", 1)(component).includes("text-decoration:underline"), writerOf("page", 1)(component));
  assert.ok(writerOf("mygo")(component).includes(".Underline()"), writerOf("mygo")(component));
  assert.ok(writerOf("gpuikit")(component).includes(".underline()"), writerOf("gpuikit")(component));
  const [plain] = read(link({ look: { color: "rail", wrap: "anywhere" } }));
  assert.ok(!writerOf("page", 1)(plain).includes("text-decoration:underline"), writerOf("page", 1)(plain));
  assert.ok(!writerOf("mygo")(plain).includes(".Underline()"), writerOf("mygo")(plain));
  assert.ok(!writerOf("gpuikit")(plain).includes(".underline()"), writerOf("gpuikit")(plain));
});
