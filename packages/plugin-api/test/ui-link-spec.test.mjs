// The link of the form components comes from the components spec (F1987, docs/spec/host-parity.md#components-from-one-spec): the spec
// file of controls holds the link, whose kit factory formLink the page writes in components-form.js, which ui-shapes.js copies. These
// tests draw the link of the spec in jsdom and hold it to what the hand-written formLink drew: the anchor of the class set-link whose href
// and title are the address, the element name and the command core.url.open {url, target?} that the kit Link binds, and a press that runs
// that command without navigating the document.
import assert from "node:assert/strict";
import test from "node:test";
import { JSDOM } from "jsdom";
import { createBinder } from "../binder.js";
import { createUi } from "../ui.js";
import { ELEMENTS } from "../ui-elements.js";
import { repositoryCoverage } from "../../../scripts/component-coverage.mjs";
import { TARGETS, repositorySpec } from "../../../scripts/generate-components.mjs";

const writer = (target, index = 0) => TARGETS.filter((entry) => entry.target === target)[index].write;
const linkOf = () => repositorySpec().find((component) => component.targets.page.kit === "formLink");

/** The anchor that the hand-written formLink drew before F1987, for text and url. */
function handLink(doc, { text, url }) {
  const el = doc.createElement("a");
  el.className = "set-link";
  el.textContent = text;
  el.href = url;
  el.title = url;
  return el;
}

/** The facts of a drawn link that a person and the exposure read. */
const facts = (el) => ({ tag: el.tagName, className: el.className, href: el.getAttribute("href"), title: el.title, text: el.textContent,
  expose: el.dataset.expose ?? null });

test("the components spec holds the link of controls, a link into the address in the family controls", () => {
  const link = linkOf();
  assert.ok(link !== undefined, "no component of the spec has the kit factory formLink");
  assert.equal(link.family, "controls");
  assert.equal(link.role, "link");
  assert.equal(link.targets.page.tag, "a");
  assert.deepEqual(link.params.find((param) => param.into !== undefined)?.into, ["href", "title"]);
});

test("the kit factory of the spec draws the anchor that the hand-written formLink drew", async () => {
  const link = linkOf();
  assert.ok(link !== undefined, "no component of the spec has the kit factory formLink");
  const { formLink } = await import(`data:text/javascript,${encodeURIComponent(writer("page")(link))}`);
  const { document } = new JSDOM("<!doctype html><body></body>", { url: "https://example.test/" }).window;
  for (const options of [{ text: "문서", url: "https://example.test/docs" }, { text: "a-very-long-address/with/no/space", url: "https://example.test/a?b=c" }]) {
    assert.deepEqual(facts(formLink(document, options)), facts(handLink(document, options)));
  }
});

test("the Link of the kit draws the anchor of the spec, binds core.url.open with the address and does not navigate", () => {
  const { window } = new JSDOM("<!doctype html><html><head></head><body></body></html>", { url: "soksak://probe/", pretendToBeVisual: true });
  const runs = [];
  const binder = createBinder((name, params) => { runs.push({ name, params }); return Promise.resolve(null); }, { check: () => {} });
  const ui = createUi({ root: window.document, binder, report: () => {} });
  const plain = window.document.body.appendChild(ui.Link({ text: "문서", url: "https://example.test/docs", expose: "probe.docs" }));
  assert.deepEqual(facts(plain), { ...facts(handLink(window.document, { text: "문서", url: "https://example.test/docs" })), expose: "probe.docs" });
  const click = new window.MouseEvent("click", { bubbles: true, cancelable: true });
  plain.dispatchEvent(click);
  assert.equal(click.defaultPrevented, true);
  const tabbed = window.document.body.appendChild(ui.Link({ text: "탭", url: "https://example.test/tab", target: "tab", expose: "probe.tab" }));
  tabbed.dispatchEvent(new window.MouseEvent("click", { bubbles: true, cancelable: true }));
  assert.deepEqual(runs, [{ name: "core.url.open", params: { url: "https://example.test/docs" } },
    { name: "core.url.open", params: { url: "https://example.test/tab", target: "tab" } }]);
});

test("the plugin binding has the element of the link of the spec", () => {
  const link = linkOf();
  assert.ok(link !== undefined, "no component of the spec has the kit factory formLink");
  assert.ok(ELEMENTS.has("sok-controls-link"), "ui-elements.js defines no sok-controls-link");
});

test("the inventory names controlsLink as the spec of the part, and every workbench and the kit draw it only inside its generated block", () => {
  const state = repositoryCoverage().find((each) => each.name === "controlsLink");
  assert.ok(state !== undefined, "the inventory has no part controlsLink");
  assert.deepEqual(state.hosts, { page: "spec", mygo: "spec", gpuikit: "spec", plugin: "spec" });
  assert.deepEqual(state.hand, []);
  assert.equal(state.fromSpec, true);
});
