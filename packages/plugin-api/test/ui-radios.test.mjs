// The radios of the components spec (docs/spec/host-parity.md): a part of the kind radios draws a box of the role radiogroup and a radio
// per choice {value, text, icon?} of its options, the one of now checked, with one tab stop. The arrows move the focus round the ends,
// Home and End to the first and the last radio, and the moved focus chooses its radio. A now that is no value of the options and an
// empty list are reported through the error path of the host with the same words, and the group is then drawn disabled with no radio
// checked; the reader refuses a list that is empty in the spec. These tests run the writers on controlsSegmented of controls.json.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { JSDOM } from "jsdom";
import { TARGETS, readSpec } from "../../../scripts/generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/plugin-api/workbench-declaration.json"), "utf8"));
const CONTROLS = JSON.parse(readFileSync(join(REPOSITORY, "docs/spec/components/controls.json"), "utf8"));
const SPEC = CONTROLS.components.find((component) => component.name === "controlsSegmented");
const writer = (target, index = 0) => TARGETS.filter((entry) => entry.target === target)[index].write;
/** The radios of the spec read with change; a spec without controlsSegmented fails the test by its assertion. */
const read = (change = {}) => {
  assert.ok(SPEC, "docs/spec/components/controls.json has no controlsSegmented");
  return readSpec({ components: [{ ...SPEC, ...change }] }, DECLARATION)[0];
};
const CHOICES = [{ value: "a", text: "가" }, { value: "b", text: "나" }, { value: "c", text: "다" }];

/** A document of jsdom and the page factory of the radios that the writer of the page target gives. */
async function page() {
  const { window } = new JSDOM("<!doctype html><body></body>", { url: "https://example.test/" });
  const shapes = await import(`data:text/javascript,${encodeURIComponent(writer("page")(read()))}`);
  return { window, document: window.document, shapes };
}

/** Draws the radios in document with options, now and disabled, and returns the box, the radios, the reports and the chosen values. */
function draw(document, shapes, { options = CHOICES, now, disabled = false } = {}) {
  const reports = [];
  const chosen = [];
  const { box, segments } = shapes.formSegmented(document, { label: "방식", options, now, disabled, report: (text) => reports.push(text) });
  for (const { value, el } of segments) el.addEventListener("click", () => chosen.push(value));
  document.body.replaceChildren(box);
  return { box, radios: segments.map(({ el }) => el), reports, chosen };
}

const state = (radios) => radios.map((el) => [el.getAttribute("role"), el.getAttribute("aria-checked"), el.tabIndex, el.disabled]);
const key = (window, el, name) => el.dispatchEvent(new window.KeyboardEvent("keydown", { key: name, bubbles: true, cancelable: true }));

test("the radios are a radiogroup with one radio per choice, the one of now checked and the only tab stop", async () => {
  const { document, shapes } = await page();
  const { box, radios, reports } = draw(document, shapes, { now: "b" });
  assert.equal(box.getAttribute("role"), "radiogroup");
  assert.equal(box.getAttribute("aria-label"), "방식");
  assert.deepEqual(state(radios), [["radio", "false", -1, false], ["radio", "true", 0, false], ["radio", "false", -1, false]]);
  assert.deepEqual(radios.map((el) => el.textContent), ["가", "나", "다"]);
  assert.deepEqual(reports, []);
});

test("radios without now check none and stop the tab at the first radio", async () => {
  const { document, shapes } = await page();
  const { radios, reports } = draw(document, shapes, {});
  assert.deepEqual(state(radios), [["radio", "false", 0, false], ["radio", "false", -1, false], ["radio", "false", -1, false]]);
  assert.deepEqual(reports, []);
});

test("the arrows move the focus round the ends and Home and End to the first and the last radio, and the moved focus chooses", async () => {
  const { window, document, shapes } = await page();
  const { radios, chosen } = draw(document, shapes, { now: "a" });
  radios[0].focus();
  for (const [name, at] of [["ArrowRight", 1], ["ArrowDown", 2], ["ArrowRight", 0], ["ArrowLeft", 2], ["ArrowUp", 1], ["Home", 0], ["End", 2]]) {
    const from = document.activeElement;
    assert.equal(key(window, from, name), false, `${name} is not taken by the radios`);
    assert.equal(document.activeElement, radios[at], `${name} does not move the focus to the radio ${at}`);
    assert.deepEqual(radios.map((el) => el.tabIndex), radios.map((_, index) => (index === at ? 0 : -1)), `${name} does not move the tab stop`);
  }
  // The caller draws the chosen value again; until then the radio of now stays checked, and the focus on it chooses nothing.
  assert.deepEqual(chosen, ["b", "c", "c", "b", "c"]);
});

test("a key with a modifier and a key outside the arrows, Home and End stay with the page", async () => {
  const { window, document, shapes } = await page();
  const { radios, chosen } = draw(document, shapes, { now: "a" });
  radios[0].focus();
  assert.equal(radios[0].dispatchEvent(new window.KeyboardEvent("keydown", { key: "ArrowRight", shiftKey: true, bubbles: true, cancelable: true })), true);
  assert.equal(key(window, radios[0], "Enter"), true);
  assert.equal(document.activeElement, radios[0]);
  assert.deepEqual(chosen, []);
});

test("a now that is no value and an empty list are reported once, and the group is disabled with no radio checked", async () => {
  const { document, shapes } = await page();
  const missing = draw(document, shapes, { now: "z" });
  assert.deepEqual(missing.reports, ["controlsSegmented: now z is no value of the options"]);
  assert.deepEqual(state(missing.radios), [["radio", "false", 0, true], ["radio", "false", -1, true], ["radio", "false", -1, true]]);
  const empty = draw(document, shapes, { options: [], now: "a" });
  assert.deepEqual(empty.reports, ["controlsSegmented: the options are empty"]);
  assert.deepEqual(empty.radios, []);
  assert.equal(empty.box.getAttribute("role"), "radiogroup");
});

test("a disabled group reports nothing and keeps its radio checked", async () => {
  const { document, shapes } = await page();
  const { radios, reports } = draw(document, shapes, { now: "c", disabled: true });
  assert.deepEqual(state(radios), [["radio", "false", -1, true], ["radio", "false", -1, true], ["radio", "true", 0, true]]);
  assert.deepEqual(reports, []);
});

test("the page rules draw the box, the radio and its states hover, checked, disabled and focus from the spec", () => {
  assert.equal(writer("page", 1)(read()), [
    ".set-segmented{display:inline-flex;flex:none;gap:var(--set-seg-pad);box-sizing:border-box;height:var(--field-h);padding-top:var(--set-seg-pad);padding-right:var(--set-seg-pad);padding-bottom:var(--set-seg-pad);padding-left:var(--set-seg-pad);border:var(--bw) solid var(--edge);border-radius:var(--set-r);background:var(--bg)}",
    ".set-segmented__b{font:inherit;letter-spacing:inherit;display:inline-flex;align-items:center;gap:var(--set-seg-b-gap);padding-top:0;padding-right:var(--set-seg-b-pad);padding-bottom:0;padding-left:var(--set-seg-b-pad);border:0;border-radius:var(--set-r-in);background:transparent;color:var(--fg2);font-family:var(--ui-font);font-size:var(--set-text-sm);white-space:nowrap;cursor:pointer}",
    ".set-segmented__b:hover:not(:disabled){color:var(--fg)}",
    '.set-segmented__b[aria-checked="true"]{background:var(--acc-soft);box-shadow:inset 0 0 0 var(--bw) color-mix(in srgb, var(--rail) var(--set-seg-on-mix), transparent);color:var(--fg);font-weight:var(--weight-strong)}',
    ".set-segmented__b:disabled{opacity:var(--set-input-disabled-opacity)}",
    // The focus of a radio is the ring of the design inside its edge (F1987-55.02).
    ".set-segmented__b:focus-visible{outline:var(--focus-outline) solid var(--rail);outline-offset:calc(0px - var(--focus-outline))}",
    // The icon of a choice keeps the side of the item look icon (F1987-51.01).
    ".set-segmented__b svg{flex:none;width:var(--set-menu-icon);height:var(--set-menu-icon)}",
  ].join("\n"));
});

test("mygo draws a RadioGroup whose radios press their value, and reports an error through partError with the words of the page", () => {
  const go = writer("mygo")(read());
  for (const part of [
    "func (s *Shell) controlsSegmented(c *ui.Context, name, choice, label, item string, options []RadioChoice, now *string, disabled bool, command string, press func(value string) map[string]any)",
    'ui.RadioGroup(s.binder.Name(c, name, item), func() {',
    ".Role(ui.RoleRadio).Checked(on).Label(option.Text)",
    's.partError("controlsSegmented: the options are empty")',
    's.partError("controlsSegmented: now " + *now + " is no value of the options")',
    'faded(s.palette.Rail, s.chromePercent("set-seg-on-mix"))',
  ]) assert.ok(go.includes(part), `the mygo writer does not write ${part}`);
  assert.doesNotMatch(go, /panic\(/);
});

test("gpuikit draws the RadioGroup of gpui-base with Home and End, and reports an error through Binder::fail with the words of the page", () => {
  const rust = writer("gpuikit")(read());
  for (const part of [
    "pub struct ControlsSegmented",
    '"home" =>',
    '"end" =>',
    'Some("controlsSegmented: the options are empty".to_string())',
    'format!("controlsSegmented: now {now} is no value of the options")',
    'self.binder.fail("workbench", error',
    "crate::components::mix(",
  ]) assert.ok(rust.includes(part), `the gpuikit writer does not write ${part}`);
  assert.doesNotMatch(rust, /panic!|unwrap\(\)|expect\(/);
});

// Each radio is a press part: it shows the pointer in each host, as the page draws cursor:pointer, and the Radio of gpui-base sets no
// cursor of its own (F1987-6.17).
test("each radio shows the pointer in each host", () => {
  assert.match(writer("page", 1)(read()), /cursor:pointer/);
  assert.ok(writer("mygo")(read()).includes(".Role(ui.RoleRadio).Checked(on).Label(option.Text).Cursor(ui.CursorPointer)"), writer("mygo")(read()));
  const rust = writer("gpuikit")(read()).split("\n");
  assert.equal(rust[rust.indexOf("                .track_focus(&handles[index])") + 1], "                .cursor_pointer()", rust.join("\n"));
});

// The label of a radio that is not checked is fg2 and the checked one fg, and the checked radio fills with acc-soft, in mygo and gpuikit
// as on the page (.set-segmented__b and its [aria-checked="true"], .c-seg-b and .c-seg-b.on of the design).
test("the label of a radio is fg2 and fg while checked, and the checked radio fills with acc-soft in mygo and gpuikit", () => {
  const go = writer("mygo")(read());
  // The ring of the checked radio and its focus are one paint, since the focus takes the place of the ring of the theme (F1987-55.02).
  for (const part of ["color := s.palette.Fg2", "color = s.palette.Fg", "button.Background(s.palette.AccSoft)\n", "button.FocusRing(false).DrawOver("]) {
    assert.ok(go.includes(part), `the mygo writer does not write ${part}`);
  }
  const rust = writer("gpuikit")(read());
  for (const part of ["let ink = if on { p.fg } else { p.fg2 };", ".bg(p.acc_soft)"]) assert.ok(rust.includes(part), `the gpuikit writer does not write ${part}`);
});

test("the plugin element draws the radios, sends choose with the value of a pressed radio and part-error with the reported words", async () => {
  const { window, document, shapes } = await page();
  const { defineElements } = await import("../ui-elements.js");
  const elements = new Map();
  new Function("ELEMENTS", "shapes", "room", writer("plugin")(read()))(elements, shapes, {});
  defineElements(window, elements);
  const host = document.createElement("sok-controls-segmented");
  const events = [];
  for (const name of ["choose", "part-error"]) host.addEventListener(name, (event) => events.push([name, event.detail]));
  host.setAttribute("name", "probe.mode");
  host.setAttribute("choice", "probe.mode.choice");
  host.options = CHOICES;
  host.setAttribute("now", "z");
  document.body.append(host);
  assert.deepEqual(events, [["part-error", "controlsSegmented: now z is no value of the options"]]);
  host.setAttribute("now", "a");
  const radios = [...host.shadowRoot.querySelectorAll('[role="radio"]')];
  assert.deepEqual(state(radios).map(([, checked, , disabled]) => [checked, disabled]), [["true", false], ["false", false], ["false", false]]);
  radios[2].click();
  assert.deepEqual(events.at(-1), ["choose", "c"]);
});

test("the reader refuses radios whose options are empty in the spec and a now that is no optional value", () => {
  const params = (change) => read().params.map((param) => (param.name in change ? { ...param, ...change[param.name] } : param));
  assert.throws(() => read({ params: params({ options: { default: [] } }) }), /the options are empty/);
  assert.throws(() => read({ params: params({ now: { optional: false } }) }), /now/);
});

// An attribute is a string while the value of a choice may be a number: the element takes now as the choice whose value reads as the
// attribute and sends choose with the number (F1987-6.29).
test("the plugin element of radios takes now of a number choice and sends choose with the number", async () => {
  const { window, document, shapes } = await page();
  const { defineElements } = await import("../ui-elements.js");
  const elements = new Map();
  new Function("ELEMENTS", "shapes", "room", writer("plugin")(read()))(elements, shapes, {});
  defineElements(window, elements);
  const host = document.createElement("sok-controls-segmented");
  const events = [];
  for (const name of ["choose", "part-error"]) host.addEventListener(name, (event) => events.push([name, event.detail]));
  host.setAttribute("name", "probe.size");
  host.setAttribute("choice", "probe.size.choice");
  host.options = [{ value: 12, text: "12" }, { value: 14, text: "14" }];
  host.setAttribute("now", "14");
  document.body.append(host);
  assert.deepEqual(events, []);
  const radios = [...host.shadowRoot.querySelectorAll('[role="radio"]')];
  assert.deepEqual(radios.map((el) => el.getAttribute("aria-checked")), ["false", "true"]);
  radios[0].click();
  assert.deepEqual(events, [["choose", 12]]);
});
