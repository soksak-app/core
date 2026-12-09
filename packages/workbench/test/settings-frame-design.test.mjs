// Checks the rules of the frame components of the settings tab against the values of the settings design (settings-36, mode 6, the tab of the main window).
// A rule value is resolved through its custom properties down to the chrome metrics of workbench.json and the steps of its scale at the
// default size of 13 points.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { scaleProperties } from "../scale.js";

const css = readFileSync(new URL("../settings.css", import.meta.url), "utf8");
const app = readFileSync(new URL("../app.css", import.meta.url), "utf8");
const chrome = JSON.parse(readFileSync(new URL("../workbench.json", import.meta.url), "utf8")).chrome;

const tokens = new Map(Object.entries(chrome));
for (const [, name, value] of app.matchAll(/--([\w-]+):([^;]+);/g)) if (!tokens.has(name)) tokens.set(name, value.trim());
// The steps of the scale, which chrome-metrics.js sets on the root of the page as custom properties (scale.js).
for (const [name, value] of Object.entries(scaleProperties())) if (!tokens.has(name)) tokens.set(name, value);

function variable(name) {
  if (name === "size") return "13px";
  if (!tokens.has(name)) throw new Error(`undefined custom property --${name}`);
  return tokens.get(name);
}

// Replaces every var() with its value, then evaluates the arithmetic of calc() in points.
function points(value) {
  let text = value.trim();
  for (let i = 0; i < 8 && text.includes("var("); i += 1) {
    text = text.replace(/var\(--([\w-]+)\)/g, (_, name) => `(${variable(name)})`);
  }
  text = text.replace(/calc\(/g, "(").replace(/px/g, "");
  assert.match(text, /^[\d.+\-*/() \s]+$/, `not a length: ${value}`);
  return Function(`return (${text});`)();
}

// The body of the first rule whose selector list names selector.
function rule(selector) {
  for (const [, list, body] of css.matchAll(/(?:^|\n)([^{}]+)\{([^}]*)\}/g)) {
    const selectors = list.replace(/\/\*[\s\S]*?\*\//g, "").split(",").map((part) => part.trim());
    if (selectors.includes(selector)) return body;
  }
  assert.fail(`no rule ${selector} in settings.css`);
}

function declaration(body, property) {
  const matches = [...body.matchAll(new RegExp(`(?:^|;|\\s)${property}:\\s*([^;]+);`, "g"))];
  assert.ok(matches.length, `no ${property}`);
  return matches.at(-1)[1].trim();
}

// The four sides of a box of a shorthand or of longhands: top, right, bottom, left.
function sides(body, property) {
  const short = [...body.matchAll(new RegExp(`(?:^|;|\\s)${property}:\\s*([^;]+);`, "g"))].at(-1);
  if (short) {
    const parts = short[1].trim().split(/\s+/);
    const [top, right = top, bottom = top, left = right] = parts;
    return [top, right, bottom, left].map(points);
  }
  return ["top", "right", "bottom", "left"].map((side) => points(declaration(body, `${property}-${side}`)));
}

const DESIGN = "settings-36 · 본창 탭 (mode 6)";

test(`the settings tab draws its text at 12.5 points (${DESIGN}, .set-root)`, () => {
  assert.equal(points(declaration(rule(".settings-tab"), "font-size")), 12.5);
});

test("a menu item draws its text at 12.5 points and has a radius of 6 points", () => {
  const body = rule("button.set-menu-item");
  assert.equal(points(declaration(rule(".set-menu-item__label"), "font-size")), 12.5);
  assert.equal(points(declaration(body, "border-radius")), 6);
});

test("the page head has padding 16, 24, 14 and 24 points and a gap of 16 points, aligned at the start", () => {
  const body = rule(".set-head");
  assert.deepEqual(sides(body, "padding"), [16, 24, 14, 24]);
  assert.equal(points(declaration(body, "gap")), 16);
  assert.equal(declaration(body, "align-items"), "flex-start");
});

test("the page head title draws 16 points at weight 650", () => {
  const body = rule(".set-head__title");
  assert.equal(points(declaration(body, "font-size")), 16);
  assert.equal(points(declaration(body, "font-weight")), 650);
});

test("the page head description draws in fg2, the color of the design head", () => {
  const body = rule(".set-head__desc");
  assert.match(body, /color:\s*var\(--fg2\)/);
});

// The 2 points above the description are its top padding, settingsPageDescription of docs/spec/components/settings.json.
test("the page head description draws 12 points and stands 2 points below the title", () => {
  const body = rule(".set-head__desc");
  assert.equal(points(declaration(body, "font-size")), 12);
  assert.deepEqual(sides(body, "padding"), [2, 0, 0, 0]);
  assert.equal(points(declaration(body, "margin")), 0);
});

// The description of the page head is only .set-head__desc: a second class such as .set-caption comes later in settings.css and would
// replace its size, color and top margin with the caption's (docs/design/settings-projects-plugins.html, .c-head p).
test("the page head description carries no class whose rule replaces the design head description", () => {
  const source = readFileSync(new URL("../settings-components.js", import.meta.url), "utf8");
  const block = source.match(/export function settingsPageDescriptionElement[\s\S]*?\n}\n/);
  assert.ok(block, "settingsPageDescription draws the description of pageHead");
  assert.match(block[0], /createElement\("p"\)/, "the description is a p element");
  assert.deepEqual([...block[0].matchAll(/className = "([^"]*)"/g)].map((match) => match[1]), ["set-head__desc"]);
  assert.match(source, /settingsPageDescriptionElement\(document, \{ name: descriptionExpose, text: description \}\)/);
  assert.match(rule(".set-head__desc"), /overflow-wrap:\s*anywhere/, "the description breaks a long word inside the head");
});

test("the pane pads 16, 24, 56 and 24 points", () => {
  assert.deepEqual(sides(rule(".set-pane"), "padding"), [16, 24, 56, 24]);
});

test("the foot is 34 points high, pads 0 and 16 points and draws 11.5 points", () => {
  const body = rule(".set-foot");
  assert.equal(points(declaration(body, "height")), 34);
  assert.deepEqual(sides(body, "padding"), [0, 16, 0, 16]);
  assert.equal(points(declaration(body, "font-size")), 11.5);
});

test("the dot of an enabled plugin is 6 points across", () => {
  const body = rule(".set-dot");
  assert.equal(points(declaration(body, "width")), 6);
  assert.equal(points(declaration(body, "height")), 6);
});

test("the undo toast is 26 points high with padding 0, 4 and 0, 10 points", () => {
  const body = rule(".set-toast");
  assert.equal(points(declaration(body, "height")), 26);
  assert.deepEqual(sides(body, "padding"), [0, 4, 0, 10]);
});
