// The select of the components spec in the plugin binding (F1987-6.29, docs/spec/host-parity.md#targets-of-the-generator): the element
// sok-<name> of a select draws the page factory in its shadow root with the declared design icons of its chevron and its check and the
// chrome metrics of its gap and its edge, exposes the box and each option under their element names, sends choose with the value of a
// chosen option and part-error with the words of a report, and its declarations type the options with their hint and the two events.
// The plugin writer reads the members of HTMLElement from the TypeScript of the repository (elementMembers), so these tests start it.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { JSDOM } from "jsdom";
import { TARGETS, readSpec } from "../../../scripts/generate-components.mjs";
import { DESIGN_ICONS, ICON_STROKES } from "../ui-icons.js";
import { SELECT_METRICS } from "../ui-style.js";

const REPOSITORY = fileURLToPath(new URL("../../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/plugin-api/workbench-declaration.json"), "utf8"));
const writer = (target, index = 0) => TARGETS.filter((entry) => entry.target === target)[index].write;

/** A select of the values of the Select of the settings, in the kit form formSelect unless kit is null. */
const spec = (kit = "formSelect") => ({
  name: "controlsSelect",
  family: "controls",
  summary: "the select of a choice",
  element: "name",
  role: "combobox",
  params: [{ name: "name", kind: "element" }, { name: "option", kind: "element" }, { name: "label", kind: "text", optional: true },
    { name: "options", kind: "options" }, { name: "now", kind: "value", optional: true }, { name: "disabled", kind: "flag" }],
  parts: {
    kind: "select",
    options: "options",
    now: "now",
    chevron: { icon: "settings-down", stroke: "design", size: "set-menu-icon", color: "muted" },
    list: { look: { padding: ["u-2"], border: "edge", radius: "set-pop-r", background: "card", maxHeight: "set-pop-max-h", shadow: "set-pop-shadow",
      gap: "set-pop-gap", edge: "set-pop-edge" } },
    item: {
      element: "option",
      look: { height: "field-h", padding: ["u-0", "set-input-pad", "u-0", "set-opt-pad-start"], gap: "set-btn-gap", radius: "set-r-chip", color: "fg" },
      check: { icon: "settings-check", stroke: "design", size: "set-menu-icon", color: "rail" },
      hint: { font: "ui-mono-font", size: "set-text-xs", color: "muted", gap: "set-opt-hint-gap" },
      states: [{ state: "highlighted", look: { background: "acc-soft" } }],
    },
  },
  look: { height: "field-h", padding: ["u-0", "u-4", "u-0", "set-input-pad"], gap: "u-4", radius: "set-r", border: "edge", background: "bg",
    color: "fg", font: "ui-font", size: "set-text" },
  states: [
    { state: "hover", look: { border: { mix: "set-hover-edge-mix", of: "fg", with: "edge" } } },
    { state: "expanded", look: { border: "rail", ring: { color: "acc-soft", width: "set-focus-ring" } } },
    { state: "disabled", look: { opacity: "set-input-disabled-opacity", cursor: "not-allowed" } },
  ],
  behaviors: ["press"],
  targets: { page: { class: "set-select", list: "set-pop", item: "set-opt", ...(kit === null ? {} : { kit }) } },
});

const read = (kit) => readSpec({ components: [spec(kit)] }, DECLARATION)[0];
const CHOICES = [{ value: "a", text: "가" }, { value: "b", text: "나", hint: "⌘2" }, { value: "c", text: "다" }];

/** A window of jsdom whose elements are the plugin element of the select drawn by the page factory of the same spec. */
async function elements(kit) {
  const { window } = new JSDOM("<!doctype html><body></body>", { url: "https://example.test/" });
  const shapes = await import(`data:text/javascript,${encodeURIComponent(writer("page")(read(kit)))}`);
  const { defineElements } = await import("../ui-elements.js");
  const map = new Map();
  new Function("ELEMENTS", "shapes", "room", writer("plugin")(read(kit)))(map, shapes, {});
  defineElements(window, map);
  return { window, document: window.document };
}

/** A connected sok-controls-select of attributes and options, and the events choose and part-error that it sent. */
function select(document, { options = CHOICES, now = "a", attributes = { name: "probe.mode", option: "probe.mode.option", label: "방식" } } = {}) {
  const host = document.createElement("sok-controls-select");
  const events = [];
  for (const name of ["choose", "part-error"]) host.addEventListener(name, (event) => events.push([name, event.detail]));
  for (const [name, value] of Object.entries(attributes)) host.setAttribute(name, value);
  host.options = options;
  if (now !== null) host.setAttribute("now", now);
  document.body.replaceChildren(host);
  const box = () => host.shadowRoot.querySelector('[role="combobox"]');
  return { host, events, box, list: () => host.shadowRoot.querySelector('[role="listbox"]') };
}

/** The stroke width of the first svg of markup. */
const strokeOf = (el) => el.querySelector("svg")?.getAttribute("stroke-width");

for (const kit of ["formSelect", null]) {
  const form = kit === null ? "the element form" : "the kit form";

  test(`the element of a select draws the box of ${form} with the declared chevron and exposes the box and each option`, async () => {
    const { document } = await elements(kit);
    const { box, list, events } = select(document, { now: "b" });
    assert.equal(box().dataset.expose, "probe.mode");
    assert.equal(box().getAttribute("aria-label"), "방식");
    assert.equal(box().querySelector(".set-select__v").textContent, "나");
    assert.ok(DESIGN_ICONS["settings-down"].svg.length > 0);
    assert.equal(strokeOf(box()), ICON_STROKES.design, box().innerHTML);
    box().click();
    assert.deepEqual([...list().children].map((item) => item.dataset.expose), ["probe.mode.option", "probe.mode.option", "probe.mode.option"]);
    assert.equal(strokeOf(list().children[1]), ICON_STROKES.design, list().innerHTML);
    assert.deepEqual(events, []);
  });

  test(`the element of a select of ${form} sends choose with a new value only and part-error with the reported words`, async () => {
    const { document } = await elements(kit);
    const unknown = select(document, { now: "z" });
    assert.deepEqual(unknown.events, [["part-error", "controlsSelect: now z is no value of the options"]]);
    assert.equal(unknown.box().disabled, true);
    const { box, list, events } = select(document, { now: "a" });
    box().click();
    list().children[0].click();
    assert.deepEqual(events, []);
    box().click();
    list().children[2].click();
    assert.deepEqual(events, [["choose", "c"]]);
  });
}

test("the element of a select places its list by the declared gap of the chrome metrics", async () => {
  const { document } = await elements();
  const { box, list } = select(document);
  box().getBoundingClientRect = () => ({ left: 10, top: 20, bottom: 40, width: 120, height: 20, right: 130 });
  box().click();
  assert.equal(list().style.top, `${40 + SELECT_METRICS["set-pop-gap"]}px`);
});

// The value of a choice may be a number, while an attribute is a string: the element chooses the choice whose value reads as the
// attribute, and choose carries the value of the choice.
test("the element of a select takes now of a number choice and sends choose with the number", async () => {
  const { document } = await elements();
  const { box, list, events } = select(document, { options: [{ value: 12, text: "12" }, { value: 14, text: "14" }], now: "14" });
  assert.deepEqual(events, []);
  assert.equal(box().querySelector(".set-select__v").textContent, "14");
  box().click();
  list().children[0].click();
  assert.deepEqual(events, [["choose", 12]]);
});

test("the declarations of a select type the options with their hint and the events choose and part-error", () => {
  const types = writer("plugin", 1)(read());
  for (const part of [
    "export interface SokControlsSelectElement extends HTMLElement {",
    "  options: { value: string | number; text: string; hint?: string }[];",
    "  now: string | null;",
    "export interface SokControlsSelectEventMap extends HTMLElementEventMap {",
    "  choose: CustomEvent<string | number>;",
    '  "part-error": CustomEvent<string>;',
  ]) assert.ok(types.includes(part), `the declarations do not hold ${part}\n${types}`);
});

// The runtime of the elements reports an undeclared icon or metric through the error path of the element and draws nothing of it.
test("the runtime reports an undeclared design icon, stroke or chrome metric as part-error", async () => {
  const { window } = new JSDOM("<!doctype html><body></body>", { url: "https://example.test/" });
  const { defineElements } = await import("../ui-elements.js");
  const drawn = [];
  const map = new Map([["sok-probe-runtime", (Base) => class extends Base {
    draw(doc) {
      drawn.push(this.iconOf("no-such-icon", "design"), this.iconOf("settings-down", "no-such-stroke"), this.metricOf("no-such-metric"),
        this.iconOf("settings-down", "design"), this.metricOf("set-pop-edge"));
      return doc.createElement("div");
    }
  }]]);
  defineElements(window, map);
  const host = window.document.createElement("sok-probe-runtime");
  const events = [];
  host.addEventListener("part-error", (event) => events.push(event.detail));
  window.document.body.append(host);
  assert.deepEqual(events, ["the design icon no-such-icon is not declared", "the icon stroke no-such-stroke is not declared",
    "the chrome metric no-such-metric is not declared"]);
  assert.deepEqual(drawn.slice(0, 3), ["", "", 0]);
  assert.match(drawn[3], /^<svg/);
  assert.equal(drawn[4], SELECT_METRICS["set-pop-edge"]);
});
