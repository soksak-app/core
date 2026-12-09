// The select of the components spec on the page (F1987-6.21, docs/spec/host-parity.md#components-from-one-spec): the factory that the
// page writer writes draws the box, its list and its options as formSelect of components-form.js did, with its keys, its placement and
// its closing, and reports a now that is no value and an empty list instead of throwing; the rules draw .set-select, .set-pop and
// .set-opt of settings.css from the spec.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { JSDOM } from "jsdom";
import { TARGETS, readSpec } from "../../../scripts/generate-components.mjs";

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
    chevron: { icon: "settings-down", stroke: "select", size: "set-menu-icon", color: "muted" },
    list: { look: { padding: ["u-2"], border: "edge", radius: "set-pop-r", background: "card", maxHeight: "set-pop-max-h", shadow: "set-pop-shadow",
      gap: "set-pop-gap", edge: "set-pop-edge" } },
    item: {
      element: "option",
      look: { height: "field-h", padding: ["u-0", "set-input-pad", "u-0", "set-opt-pad-start"], gap: "set-btn-gap", radius: "set-r-chip", color: "fg" },
      check: { icon: "settings-check", stroke: "select", size: "set-menu-icon", color: "rail" },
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

/** The text that the writer of the page target at index writes for the select, an assertion when it refuses it. */
const written = (index, kit) => {
  let text = "";
  assert.doesNotThrow(() => {
    text = writer("page", index)(readSpec({ components: [spec(kit)] }, DECLARATION)[0]);
  });
  return text;
};

const CHOICES = [{ value: "a", text: "가" }, { value: "b", text: "나", hint: "⌘2" }, { value: "c", text: "다" }];
const CHEVRON = '<svg class="chevron"></svg>';
const CHECK = '<svg class="check"></svg>';

/** A document of jsdom and the page factory of the select. */
async function page(kit) {
  const { window } = new JSDOM("<!doctype html><body></body>", { url: "https://example.test/" });
  const shapes = await import(`data:text/javascript,${encodeURIComponent(written(0, kit))}`);
  return { window, document: window.document, shapes };
}

/** Draws the select in document with options, now and disabled, and returns its parts, the reports, the choices and the completed options. */
function draw(document, shapes, { options = CHOICES, now, disabled = false } = {}) {
  const reports = [];
  const chosen = [];
  const completed = [];
  const { wrap, box, shown } = shapes.formSelect(document, { label: "방식", options, now, disabled, report: (text) => reports.push(text), chevron: CHEVRON,
    check: CHECK, gap: 4, edge: 8, choose: (value, at) => chosen.push([value, at === box]), option: (item, value) => completed.push(value) });
  document.body.replaceChildren(wrap);
  return { wrap, box, shown, reports, chosen, completed, list: () => wrap.querySelector(".set-pop") };
}

const key = (window, el, name) => el.dispatchEvent(new window.KeyboardEvent("keydown", { key: name, bubbles: true, cancelable: true }));

test("the page draws the box of a select with its text, its chevron and its accessible name, and an absent now shows the first choice", async () => {
  const { document, shapes } = await page();
  const { wrap, box, shown, reports } = draw(document, shapes, { now: "b" });
  assert.equal(wrap.className, "set-select-w");
  assert.equal(box.tagName, "BUTTON");
  assert.equal(box.type, "button");
  assert.equal(box.className, "set-select");
  assert.equal(box.getAttribute("role"), "combobox");
  assert.equal(box.getAttribute("aria-haspopup"), "listbox");
  assert.equal(box.getAttribute("aria-expanded"), "false");
  assert.equal(box.getAttribute("aria-label"), "방식");
  assert.equal(shown.className, "set-select__v");
  assert.equal(shown.textContent, "나");
  assert.ok(box.innerHTML.endsWith(CHEVRON), box.innerHTML);
  assert.equal(box.disabled, false);
  assert.deepEqual(reports, []);
  const absent = draw(document, shapes, {});
  assert.equal(absent.shown.textContent, "가");
  absent.box.click();
  assert.deepEqual([...absent.list().children].map((item) => item.getAttribute("aria-selected")), ["false", "false", "false"]);
  assert.equal(absent.list().querySelector(".set-opt__check").innerHTML, "");
  assert.ok(absent.list().children[0].classList.contains("set-opt--hi"), "the list does not highlight the first option");
});

test("a now that is no value and an empty list are reported once, and the box is disabled and shows no text", async () => {
  const { document, shapes } = await page();
  const unknown = draw(document, shapes, { now: "z" });
  assert.deepEqual(unknown.reports, ["controlsSelect: now z is no value of the options"]);
  assert.equal(unknown.box.disabled, true);
  assert.equal(unknown.shown.textContent, "");
  const empty = draw(document, shapes, { options: [], now: "a" });
  assert.deepEqual(empty.reports, ["controlsSelect: the options are empty"]);
  assert.equal(empty.box.disabled, true);
  const off = draw(document, shapes, { now: "a", disabled: true });
  assert.equal(off.box.disabled, true);
  assert.deepEqual(off.reports, []);
});

test("a press opens the list of options with the check on the chosen one and the hint at its end, and a second press closes it", async () => {
  const { document, shapes } = await page();
  const { box, list, completed } = draw(document, shapes, { now: "b" });
  box.click();
  const pop = list();
  assert.ok(pop, "a press does not open the list");
  assert.equal(pop.getAttribute("role"), "listbox");
  assert.equal(box.getAttribute("aria-expanded"), "true");
  const items = [...pop.children];
  assert.deepEqual(items.map((item) => [item.className.split(" ")[0], item.getAttribute("role"), item.getAttribute("aria-selected")]),
    [["set-opt", "option", "false"], ["set-opt", "option", "true"], ["set-opt", "option", "false"]]);
  assert.deepEqual(items.map((item) => item.querySelector(".set-opt__check").innerHTML), ["", CHECK, ""]);
  assert.equal(items[1].querySelector(".set-opt__hint").textContent, "⌘2");
  assert.equal(items[0].querySelector(".set-opt__hint"), null);
  assert.ok(items[1].classList.contains("set-opt--hi"), "the list does not highlight the chosen option");
  assert.deepEqual(completed, ["a", "b", "c"]);
  box.click();
  assert.equal(list(), null, "a second press does not close the list");
  assert.equal(box.getAttribute("aria-expanded"), "false");
});

test("the keys open the list, move the highlight round, choose a new value only, and Escape and Tab close it", async () => {
  const { window, document, shapes } = await page();
  const { box, list, chosen } = draw(document, shapes, { now: "b" });
  box.focus();
  key(window, box, "ArrowDown");
  assert.ok(list(), "Down does not open the list");
  key(window, box, "ArrowDown");
  key(window, box, "ArrowDown");
  assert.ok(list().children[0].classList.contains("set-opt--hi"), "Down does not move the highlight round to the first option");
  key(window, box, "ArrowUp");
  assert.ok(list().children[2].classList.contains("set-opt--hi"), "Up does not move the highlight round to the last option");
  key(window, box, "Enter");
  assert.deepEqual(chosen, [["c", true]]);
  assert.equal(list(), null, "a choice does not close the list");
  assert.equal(document.activeElement, box, "a choice does not give the focus back to the box");
  key(window, box, "ArrowDown");
  key(window, box, " ");
  assert.deepEqual(chosen, [["c", true]], "a choice of the value now presses the command");
  assert.equal(list(), null);
  key(window, box, "ArrowDown");
  const escape = new window.KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true });
  box.dispatchEvent(escape);
  assert.equal(list(), null, "Escape does not close the list");
  assert.equal(escape.defaultPrevented, true);
  key(window, box, "ArrowDown");
  key(window, box, "Tab");
  assert.equal(list(), null, "Tab does not close the list");
});

test("the pointer highlights an option and a press chooses it, and a press outside the box and the list closes it", async () => {
  const { window, document, shapes } = await page();
  const { box, list, chosen } = draw(document, shapes, { now: "a" });
  box.click();
  const item = list().children[2];
  item.dispatchEvent(new window.MouseEvent("mousemove", { bubbles: true }));
  assert.ok(item.classList.contains("set-opt--hi"));
  item.click();
  assert.deepEqual(chosen, [["c", true]]);
  assert.equal(list(), null);
  box.click();
  document.body.dispatchEvent(new window.MouseEvent("mousedown", { bubbles: true }));
  assert.equal(list(), null, "a press outside does not close the list");
});

test("the list opens under the box, at least as wide, and over it while no room of edge is below", async () => {
  const { window, document, shapes } = await page();
  const { box, list } = draw(document, shapes, { now: "a" });
  const rect = (values) => () => ({ left: 0, top: 0, right: 0, bottom: 0, width: 0, height: 0, ...values });
  box.getBoundingClientRect = rect({ left: 10, top: 100, bottom: 130, width: 120, height: 30 });
  box.click();
  assert.deepEqual([list().style.left, list().style.top, list().style.minWidth], ["10px", "134px", "120px"]);
  box.click();
  box.getBoundingClientRect = rect({ left: 10, top: window.innerHeight - 40, bottom: window.innerHeight - 10, width: 120, height: 30 });
  window.HTMLElement.prototype.getBoundingClientRect = function placed() {
    return this.classList.contains("set-pop") ? { left: 10, top: window.innerHeight - 6, bottom: window.innerHeight + 194, width: 120, height: 200 } : rect({})();
  };
  box.click();
  assert.equal(list().style.top, `${window.innerHeight - 40 - 4 - 200}px`);
});

test("the element form exposes the box and each option under their element names", async () => {
  const { document, shapes } = await page(null);
  const { box, wrap } = shapes.controlsSelectElement(document, { name: "core.sample", option: "core.sample.option", label: "방식", options: CHOICES, now: "a",
    report: () => {}, chevron: CHEVRON, check: CHECK, gap: 4, edge: 8, choose: () => {} });
  document.body.replaceChildren(wrap);
  assert.equal(box.dataset.expose, "core.sample");
  box.click();
  assert.deepEqual([...wrap.querySelectorAll(".set-opt")].map((item) => item.dataset.expose), ["core.sample.option", "core.sample.option", "core.sample.option"]);
});

test("the rules draw the box, its states, the list with its shadow, the option, its check, its hint and its highlight from the spec", () => {
  const css = written(1).split("\n");
  for (const rule of [
    ".set-select-w{position:relative;width:var(--fill)}",
    ".set-select{display:flex;align-items:center;gap:var(--u-4);box-sizing:border-box;width:var(--fill);height:var(--field-h);padding-top:0;padding-right:var(--u-4);padding-bottom:0;padding-left:var(--set-input-pad);border:var(--bw) solid var(--edge);border-radius:var(--set-r);background:var(--bg);color:var(--fg);font-family:var(--ui-font);font-size:var(--set-text);text-align:left;cursor:pointer}",
    ".set-select__v{flex:1 1 auto;min-width:0;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}",
    ".set-select > svg{flex:none;width:var(--set-menu-icon);height:var(--set-menu-icon);color:var(--muted)}",
    ".set-select:hover:not(:disabled){border-color:color-mix(in srgb, var(--fg) var(--set-hover-edge-mix), var(--edge))}",
    '.set-select[aria-expanded="true"]{border-color:var(--rail);box-shadow:0 0 0 var(--set-focus-ring) var(--acc-soft)}',
    ".set-select:disabled{opacity:var(--set-input-disabled-opacity);cursor:not-allowed}",
    ".set-pop{position:fixed;z-index:1000;box-sizing:border-box;max-height:var(--set-pop-max-h);overflow:auto;padding:var(--u-2);border:var(--bw) solid var(--edge);border-radius:var(--set-pop-r);background:var(--card);box-shadow:0 var(--set-pop-shadow-y) var(--set-pop-shadow-blur) rgb(0 0 0 / var(--set-pop-shadow-opacity));font-family:var(--ui-font);font-size:var(--set-text)}",
    ".set-opt{display:flex;align-items:center;gap:var(--set-btn-gap);height:var(--field-h);padding-top:0;padding-right:var(--set-input-pad);padding-bottom:0;padding-left:var(--set-opt-pad-start);border-radius:var(--set-r-chip);color:var(--fg);white-space:nowrap;cursor:pointer}",
    ".set-opt--hi{background:var(--acc-soft)}",
    ".set-opt__check{display:grid;place-items:center;flex:none;width:var(--set-menu-icon);color:var(--rail)}",
    ".set-opt__check svg{width:var(--set-menu-icon);height:var(--set-menu-icon)}",
    ".set-opt__hint{margin-left:auto;padding-left:var(--set-opt-hint-gap);color:var(--muted);font-family:var(--ui-mono-font);font-size:var(--set-text-xs)}",
  ]) assert.ok(css.includes(rule), `the rules do not hold ${rule}\n${css.join("\n")}`);
  assert.ok(css.some((rule) => rule.startsWith(".set-select:focus-visible{outline:")), "the box draws no focus of a part");
});
