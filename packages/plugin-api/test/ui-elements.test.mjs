// The custom elements of the plugin binding (ui-elements.js, docs/spec/host-parity.md#targets-of-the-generator) in a document: the
// generator writes each block of the file from the spec, and these tests run the blocks of fixture components with the runtime of the
// file. An element draws the shape of the page factory in an open shadow root that adopts the one stylesheet of the kit, so its role,
// state and element name are those of the page, and the binder of a view finds it through the open shadow roots of the document.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";
import { documentRoots, roleOf } from "../binder.js";
import { defineElements } from "../ui-elements.js";
import { TARGETS, readSpec } from "../../../scripts/generate-components.mjs";

const DECLARATION = JSON.parse(readFileSync(new URL("../workbench-declaration.json", import.meta.url), "utf8"));
const writer = (target, index = 0) => TARGETS.filter((entry) => entry.target === target)[index].write;

const button = {
  name: "sampleButton",
  family: "controls",
  summary: "a sample button",
  element: "name",
  role: "button",
  params: [{ name: "name", kind: "element" }, { name: "label", kind: "text" }],
  parts: { kind: "button", text: "label" },
  look: { size: "size-caption", wrap: "none", color: "fg3" },
  states: [],
  behaviors: ["press"],
  targets: { page: { class: "sample-button" } },
};
const radio = {
  ...button,
  name: "sampleRadio",
  role: "radio",
  params: [{ name: "name", kind: "element", optional: true }, { name: "label", kind: "text" }, { name: "checked", kind: "flag" }],
  states: [{ state: "checked", look: { color: "fg" } }],
  targets: { page: { class: "sample-radio" } },
};
const link = {
  ...button,
  name: "sampleLink",
  role: "link",
  params: [{ name: "name", kind: "element" }, { name: "label", kind: "text" }, { name: "url", kind: "text", into: ["href", "title"] }],
  parts: { kind: "text", text: "label" },
  look: { color: "rail", underline: true, wrap: "anywhere" },
  targets: { page: { class: "sample-link", tag: "a" } },
};

/**
 * A jsdom window whose shadow roots keep the list of adopted stylesheets that WebKit has, and the elements of the fixture components:
 * their page factories as the module shapes and their blocks of ui-elements.js run over a map of their own.
 */
async function fixture() {
  const { window } = new JSDOM("<!doctype html><body></body>", { url: "https://example.test/" });
  const sheets = new WeakMap();
  Object.defineProperty(window.ShadowRoot.prototype, "adoptedStyleSheets", {
    configurable: true,
    get() { return sheets.get(this) ?? []; },
    set(value) { sheets.set(this, [...value]); },
  });
  const components = readSpec({ components: [button, radio, link] }, DECLARATION);
  const shapes = await import(`data:text/javascript,${encodeURIComponent(components.map(writer("page")).join("\n"))}`);
  const elements = new Map();
  for (const component of components) new Function("ELEMENTS", "shapes", "room", writer("plugin")(component))(elements, shapes, {});
  defineElements(window, elements);
  return { window, document: window.document, shapes };
}

/** The role, the checked state, the element name and the text of an element, as the snapshot of the exposure reads them. */
const described = (el) => ({ role: roleOf(el), checked: el.getAttribute("aria-checked"), expose: el.dataset.expose ?? null, text: el.textContent,
  tag: el.tagName, className: el.className });

test("an element draws the shape of its page factory in an open shadow root with the role and the state of the page", async () => {
  const { window, document, shapes } = await fixture();
  const host = document.createElement("sok-sample-radio");
  host.setAttribute("name", "room.filter.all");
  host.setAttribute("label", "전체");
  host.checked = true;
  document.body.append(host);
  assert.equal(host.shadowRoot?.mode, "open");
  const [part] = host.shadowRoot.children;
  assert.deepEqual(described(part), described(shapes.sampleRadioElement(document, { name: "room.filter.all", label: "전체", checked: true })));
  // The binder of a view reads the elements of the open shadow roots, so the element name is exposed as on the page.
  assert.ok(documentRoots(document).includes(host.shadowRoot));
  host.checked = false;
  assert.equal(host.shadowRoot.children[0].getAttribute("aria-checked"), "false");
  assert.equal(host.hasAttribute("checked"), false);
  host.label = "새 글";
  assert.equal(host.shadowRoot.textContent, "새 글");
  assert.ok(window.customElements.get("sok-sample-button") !== undefined);
});

test("the elements of a document share the one adopted stylesheet of the kit", async () => {
  const { document } = await fixture();
  const first = document.createElement("sok-sample-button");
  const second = document.createElement("sok-sample-radio");
  first.setAttribute("name", "sample.open");
  document.body.append(first, second);
  assert.equal(first.shadowRoot.adoptedStyleSheets.length, 1);
  assert.equal(first.shadowRoot.adoptedStyleSheets[0], second.shadowRoot.adoptedStyleSheets[0]);
  assert.ok(first.shadowRoot.adoptedStyleSheets[0].cssRules.length > 0, "the shared sheet holds the rules of the kit");
});

test("a press of the drawn button is the event press of the element, which leaves the shadow root", async () => {
  const { window, document } = await fixture();
  const host = document.createElement("sok-sample-button");
  host.setAttribute("name", "sample.open");
  host.setAttribute("label", "열기");
  document.body.append(host);
  const pressed = [];
  document.body.addEventListener("press", (event) => pressed.push({ target: event.target, custom: event instanceof window.CustomEvent }));
  host.shadowRoot.querySelector("button").click();
  assert.deepEqual(pressed, [{ target: host, custom: true }]);
});

// A link of a plugin opens its address with core.url.open, which the plugin runs on the press; the anchor does not navigate the document.
test("a press of the drawn link is the event press of the element, and the anchor does not navigate", async () => {
  const { document, shapes } = await fixture();
  const host = document.createElement("sok-sample-link");
  host.setAttribute("name", "sample.docs");
  host.setAttribute("label", "문서");
  host.setAttribute("url", "https://example.test/docs");
  document.body.append(host);
  const [part] = host.shadowRoot.children;
  assert.deepEqual(described(part), described(shapes.sampleLinkElement(document, { name: "sample.docs", label: "문서", url: "https://example.test/docs" })));
  assert.equal(part.href, "https://example.test/docs");
  assert.equal(part.title, "https://example.test/docs");
  const pressed = [];
  document.body.addEventListener("press", (event) => pressed.push(event.target));
  const click = new document.defaultView.MouseEvent("click", { bubbles: true, cancelable: true });
  part.dispatchEvent(click);
  assert.deepEqual(pressed, [host]);
  assert.equal(click.defaultPrevented, true);
});

test("an element without its required element name draws nothing, and a second define of the same names is no error", async () => {
  const { window, document, shapes } = await fixture();
  const host = document.createElement("sok-sample-button");
  host.setAttribute("label", "열기");
  document.body.append(host);
  assert.equal(host.shadowRoot.children.length, 0);
  host.setAttribute("name", "sample.open");
  assert.deepEqual(described(host.shadowRoot.children[0]), described(shapes.sampleButtonElement(document, { name: "sample.open", label: "열기" })));
  const elements = new Map();
  new Function("ELEMENTS", "shapes", "room", writer("plugin")(readSpec({ components: [button] }, DECLARATION)[0]))(elements, shapes, {});
  assert.doesNotThrow(() => defineElements(window, elements));
});

// The generator refuses a parameter named as a member of the runtime, so a member that the runtime adds is one that the generator knows.
test("the generator refuses a parameter named as each member of the base class of the elements", async () => {
  const { window } = await fixture();
  const base = Object.getPrototypeOf(window.customElements.get("sok-sample-button"));
  for (const name of Object.getOwnPropertyNames(base.prototype).filter((member) => member !== "constructor")) {
    const [component] = readSpec({ components: [{ ...button, params: [button.params[0], { name, kind: "text" }], parts: { kind: "button", text: name } }] }, DECLARATION);
    assert.throws(() => writer("plugin")(component), new RegExp(`no parameter ${name}: every element has a member of that name`), name);
  }
});

// A shadow root without adopted style sheets holds the rules of the kit in the generated style sheet kitSheet of docs/spec/components/frames.json (F1987-71.44).
test("an element in a shadow root without adopted style sheets holds the rules of the kit in the style sheet kitSheet", async () => {
  const { JSDOM } = await import("jsdom");
  const { defineElements } = await import("../ui-elements.js");
  const { window } = new JSDOM("<!doctype html><body></body>");
  defineElements(window);
  const button = window.document.createElement("sok-controls-button");
  button.setAttribute("name", "probe.press");
  button.setAttribute("label", "누르기");
  window.document.body.append(button);
  const style = button.shadowRoot.querySelector("style");
  assert.ok(style, "the shadow root holds no style element");
  assert.equal(style.className, "set-kit-sheet");
});
