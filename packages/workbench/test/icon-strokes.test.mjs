// Each place that draws an icon names a stroke of iconStrokes, and the box and the shape come from the declared icon (F1987-6.9), so the drawn
// width of the lines, the stroke times the drawn size over the width of the box, stays the width that the place drew with the chrome metrics
// act-stroke, icon-stroke, activity-stroke and home-icon-stroke before. One icon is drawn at two widths: panel-left at the act stroke in the
// title bar and at the icon stroke in the side fold of a card.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";
import declaration from "../workbench.json" with { type: "json" };
import { CHROME, installChromeMetrics } from "../chrome-metrics.js";
import { designIcon, homeIcon, icon, iconMarkup, iconStroke } from "../icons.js";
import { formIcon } from "../components-form.js";
import { toastMarkElement } from "../components-notice.js";
import { cardHeadButtonElement } from "../components-card.js";
import { sidebarFoldElement } from "../components-sidebar.js";
import { activityIconElement, chromeSwitchElement } from "../components-shell.js";

const css = ["../app.css", "../home.css", "../settings.css"].map((file) => readFileSync(new URL(file, import.meta.url), "utf8")).join("\n");

/** The custom properties that the workbench sets on its root: every chrome metric, every step of the scale and every named stroke. */
function rootProperties() {
  const properties = new Map();
  installChromeMetrics({ style: { setProperty: (name, value) => properties.set(name, value) } });
  return properties;
}

/** The number of a value of a style, a custom property of the root resolved. */
function resolved(value, properties) {
  const name = /^var\((--[\w-]+)\)$/.exec(value.trim())?.[1];
  return parseFloat(name === undefined ? value : properties.get(name));
}

/**
 * The drawn width of the lines of the first svg of the markup of a place: the stroke width that its rules or its attribute give, times its
 * drawn size, over the width of its view box. size gives the drawn size of a place whose size is a share of its text, in points of that text.
 */
function lineWidth(markup, size) {
  const dom = new JSDOM(`<head><style>${css}</style></head><body></body>`);
  try {
    Object.assign(globalThis, { window: dom.window, document: dom.window.document });
    const holder = dom.window.document.body;
    if (typeof markup === "function") holder.append(markup(dom.window.document));
    else holder.innerHTML = markup;
    const svg = holder.querySelector("svg");
    assert.ok(svg, `the place draws no svg: ${holder.innerHTML}`);
    const properties = rootProperties();
    // The value that the last rule matching the svg declares, since jsdom gives the initial value of a property that no rule sets.
    const rules = [...dom.window.document.styleSheets].flatMap((sheet) => [...sheet.cssRules]).filter((rule) => {
      try {
        return rule.selectorText !== undefined && svg.matches(rule.selectorText);
      } catch {
        // silent: a selector that jsdom cannot match, such as one of a pseudo-element, matches no svg of a place.
        return false;
      }
    });
    const ruled = (property) => rules.map((rule) => rule.style.getPropertyValue(property)).filter((value) => value !== "").at(-1);
    const style = { strokeWidth: ruled("stroke-width"), width: ruled("width") };
    // A rule of the place wins over the attribute of the markup; without a rule, the attribute holds the value.
    const value = (ruled, attribute) => {
      const number = resolved(ruled ?? "", properties);
      return Number.isNaN(number) ? resolved(svg.getAttribute(attribute) ?? "", properties) : number;
    };
    const stroke = value(style.strokeWidth, "stroke-width");
    const drawn = size ?? value(style.width, "width");
    const box = Number(String(svg.getAttribute("viewBox")).split(" ")[2]);
    return (stroke * drawn) / box;
  } finally {
    dom.window.close();
  }
}

const places = [
  // A side switch of the title bar is chromeSwitch of the spec, which draws the declared icon at the stroke act (F1987-6.9).
  { place: "a switch of the title bar", markup: (doc) => chromeSwitchElement(doc, { name: "core.chrome.side", label: "", icon: "panel-left" }), width: (1.5 * 16) / 24 },
  { place: "the gear of the settings chip", markup: `<button class="settings-chip__open">${designIcon("settings", "act")}</button>`, width: (1.5 * 16) / 24 },
  { place: "the side fold of a card", markup: (doc) => cardHeadButtonElement(doc, { name: "core.card.sidebar.fold", label: "", icon: "panel-left" }), width: (1.3 * 14) / 24 },
  { place: "a tool of a card head", markup: (doc) => cardHeadButtonElement(doc, { name: "core.card.split", label: "", icon: "card-split-x" }), width: (1.3 * 14) / 16 },
  { place: "the hide button of a sidebar head", markup: (doc) => sidebarFoldElement(doc, { name: "core.sidebar.fold", label: "hide", icon: "card-close", item: "left" }), width: (1.3 * 14) / 16 },
  { place: "an activity, per em of its name", markup: (doc) => activityIconElement(doc, { name: "core.activity", activity: "running", label: "running", iconOf: designIcon }), size: 1.2, width: (1.6 * 1.2) / 16 },
  // The mark of a toast is toastMark of the spec, which draws the declared icon at the stroke icon (F1987-6.33).
  { place: "the mark of a notice", markup: () => `<span class="toast__mark">${designIcon("notice-info", "icon")}</span>`, size: 12, width: (1.3 * 12) / 24 },
  { place: "the bell of the notices", markup: `<button class="notice-bell">${designIcon("bell", "act")}</button>`, width: (1.5 * 16) / 24 },
  { place: "a row of the project home", markup: `<div class="home-row"><button class="home-row__pin">${homeIcon("pin")}</button></div>`, width: (1.6 * 16) / 16 },
  { place: "a design icon of the settings", markup: `<span>${designIcon("settings-look")}</span>`, width: (1.6 * 16) / 16 },
  // A standalone icon of the view kit (.set-icon) gives a context icon, which carries no stroke of its own, the stroke icon, and keeps the
  // declared stroke design of a design icon, as designIcon draws it in the settings of the page and as mygo and gpuikit draw it.
  { place: "a standalone design icon (DesignIcon, .set-icon)", markup: (doc) => formIcon(doc, designIcon("settings-look")), width: (1.6 * 16) / 16 },
  { place: "a standalone context icon (Icon, .set-icon)", markup: (doc) => formIcon(doc, icon("star")), width: (1.3 * 16) / 24 },
  { place: "an item of the picker, per point of its size", markup: () => `<button class="picker__item">${iconMarkup("card-split-x")}</button>`, size: 1, width: 1.3 / 16 },
];

for (const { place, markup, size, width } of places) {
  test(`${place} draws its icon at the line width of its named stroke`, () => {
    const got = lineWidth(typeof markup === "function" ? (doc) => {
      const made = markup(doc);
      if (typeof made !== "string") return made;
      const holder = doc.createElement("div");
      holder.innerHTML = made;
      return holder;
    } : markup, size);
    assert.ok(Math.abs(got - width) < 1e-6, `${place} draws at the line width ${got}, not ${width}`);
  });
}

test("the named strokes of iconStrokes replace the chrome metrics of the strokes and of the box of the logo", () => {
  for (const [name, value] of Object.entries({ act: "1.5", icon: "1.3", activity: "1.6", home: "1.6", design: "1.6" })) {
    assert.equal(iconStroke(name), value, name);
  }
  for (const name of ["act-stroke", "icon-stroke", "activity-stroke", "home-icon-stroke", "brand-logo-box"]) {
    assert.equal(Object.hasOwn(CHROME, name), false, `the chrome metric ${name} is still declared`);
  }
  const properties = rootProperties();
  for (const name of Object.keys(declaration.iconStrokes ?? {})) {
    assert.equal(properties.get(`--icon-stroke-${name}`), iconStroke(name), `the root carries the named stroke ${name}`);
  }
  assert.ok(properties.has("--icon-stroke-act"), "the root carries the named strokes");
});

test("every icon that the page draws is declared, with its box, so no place names a box of its own", () => {
  for (const name of ["star", "chevron-down", "chevron-up", "chevron-left", "chevron-right", "section-plus", "ellipsis", "rotate-cw"]) {
    assert.equal(declaration.icons[name]?.box, "0 0 24 24", `the context icon ${name} is declared on the box 24`);
  }
  assert.equal(iconMarkup("card-more"), `<svg viewBox="0 0 16 16" aria-hidden="true">${declaration.icons["card-more"].svg}</svg>`);
  assert.equal(iconMarkup("panel-left"), `<svg viewBox="0 0 24 24" aria-hidden="true">${declaration.icons["panel-left"].svg}</svg>`);
  assert.match(designIcon("settings-look"), /viewBox="0 0 16 16"/);
});
