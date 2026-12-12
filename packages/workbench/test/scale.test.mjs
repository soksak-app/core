// The scale of the workbench: the steps of space, radius, text, line, height, mix and alpha that every component takes its values from,
// derived by fixed rules from the person tokens, the text size and the radius (docs/spec/host-parity.md#the-scale).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const declared = () => JSON.parse(readFileSync(new URL("../workbench.json", import.meta.url), "utf8"));
const scaleModule = () => import("../scale.js");

test("the scale gives the steps of space, radius, text, line, mix and alpha at the default text size and radius", async () => {
  const { scaleOf } = await scaleModule();
  assert.deepEqual(scaleOf({ size: 13, radius: 10 }), {
    "u-1": 2, "u-2": 4, "u-3": 6, "u-4": 8, "u-6": 12, "u-8": 16, "u-12": 24, "u-16": 32, "u-24": 48, "u-32": 64,
    "r-0": 10, "r-1": 8, "r-2": 6, "r-3": 4, "r-4": 2,
    "size-caption": 10.5, "size-small": 11, "size-control": 12, "size-base": 13, "size-lead": 14, "size-title": 15, "size-heading": 17.5,
    "line-caption": 16, "line-small": 16, "line-control": 18, "line-base": 20, "line-lead": 22, "line-title": 22, "line-heading": 26,
    "line-loose-caption": 16, "line-loose-small": 17, "line-loose-control": 18, "line-loose-base": 20, "line-loose-lead": 21,
    "line-loose-title": 23, "line-loose-heading": 26,
    "mix-1": 8, "mix-2": 15, "mix-3": 25, "mix-4": 40, "mix-5": 55,
    "alpha-1": 0.08, "alpha-2": 0.15, "alpha-3": 0.25, "alpha-4": 0.45, "alpha-5": 0.5, "alpha-6": 0.7, "alpha-7": 0.35,
    "weight-regular": 400, "weight-medium": 550, "weight-strong": 600,
    "ratio-sidebar-edge": 0.3, "ratio-activity-icon": 1.2, "ratio-activity-gap": 0.5,
    "w-action": 56, "w-control": 264, "w-debug-card": 640, "w-launcher": 664, "w-project-column": 64,
    "w-menu": 208, "w-picker-min": 168, "w-picker": 264, "w-picker-grouped": 304, "w-search": 208, "w-reading": 600, "w-search-min": 200, "w-sort": 152, "w-order-select": 200, "w-account-kind": 112, "w-status-badge": 80, "w-swatch-min": 80, "w-label": 72, "w-side-name": 56, "w-step-number": 40, "w-layer-short": 84, "w-number-box": 76, "w-step": 26,
    "bp-row-narrow": 480, "bp-row-stack": 320, "bp-room-head": 360, "ratio-row-label": 0.45, "ratio-bubble": 0.88,
  });
});

test("the text, line and radius steps follow the text size and the radius, and an inner radius stops at zero", async () => {
  const { scaleOf } = await scaleModule();
  const steps = scaleOf({ size: 16, radius: 4 });
  assert.deepEqual(
    ["caption", "small", "control", "base", "lead", "title", "heading"].map((name) => [steps[`size-${name}`], steps[`line-${name}`]]),
    [[12.5, 20], [13.5, 20], [15, 22], [16, 24], [17.5, 26], [18.5, 28], [22, 32]],
  );
  // The loose line is the text step times 1.5, rounded to the nearest whole pixel with a half up, as every length of the layout is.
  assert.deepEqual(
    ["caption", "small", "control", "base", "lead", "title", "heading"].map((name) => steps[`line-loose-${name}`]),
    [19, 20, 23, 24, 26, 28, 33],
  );
  assert.deepEqual([steps["r-0"], steps["r-1"], steps["r-2"], steps["r-3"], steps["r-4"]], [4, 2, 0, 0, 0]);
  assert.equal(steps["u-4"], 8, "the space steps do not follow the text size");
});

test("a height is the line of a text step and twice a space step", async () => {
  const { scaleOf, heightOf } = await scaleModule();
  const steps = scaleOf({ size: 13, radius: 10 });
  assert.equal(heightOf(steps, "small", "u-2"), 24, "the status bar and a small button");
  assert.equal(heightOf(steps, "base", "u-2"), 28, "a field");
  assert.equal(heightOf(steps, "base", "u-4"), 36, "a settings row");
  assert.throws(() => heightOf(steps, "huge", "u-2"), /huge/);
  assert.throws(() => heightOf(steps, "base", "u-5"), /u-5/);
});

test("workbench.json declares the scale once, and its line ratio is the line height of the chrome metrics", () => {
  const { scale, chrome } = declared();
  assert.deepEqual(Object.keys(scale), ["unit", "space", "inset", "text", "line", "loose", "mix", "alpha", "weight", "ratio", "roleStep", "width", "designWidth", "breakpoint"]);
  assert.equal(Number(chrome["line-height"]), scale.line);
});

test("a value goes to the nearer step of its kind, and a value halfway between two steps goes to the larger", async () => {
  const { scaleOf, nearestStep } = await scaleModule();
  const steps = scaleOf({ size: 13, radius: 10 });
  assert.deepEqual([1, 3, 5, 7, 9, 10, 40].map((value) => nearestStep(steps, "u", value)), ["u-1", "u-2", "u-3", "u-4", "u-4", "u-6", "u-24"]);
  assert.deepEqual([5, 3, 0].map((value) => nearestStep(steps, "r", value)), ["r-2", "r-3", "r-4"]);
  assert.deepEqual([10, 11.5, 12.5, 16].map((value) => nearestStep(steps, "size", value)), ["size-caption", "size-control", "size-base", "size-title"]);
  // The opacity of a disabled control of the design, .5, is a step of its own.
  assert.deepEqual([nearestStep(steps, "mix", 70), nearestStep(steps, "alpha", 0.5), nearestStep(steps, "alpha", 0.6)], ["mix-5", "alpha-5", "alpha-6"]);
  assert.deepEqual([36, 44, 56, 80].map((value) => nearestStep(steps, "u", value)), ["u-16", "u-24", "u-32", "u-32"], "a large space and a height");
  assert.throws(() => nearestStep(steps, "gap", 4), /gap/);
});

test("a height may take no space step, so a line alone is a height", async () => {
  const { scaleOf, heightOf } = await scaleModule();
  const steps = scaleOf({ size: 13, radius: 10 });
  assert.equal(heightOf(steps, "caption", "u-0"), 16, "an order badge");
  assert.equal(heightOf(steps, "caption", "u-1"), 20, "a card button");
  assert.equal(heightOf(steps, "lead", "u-1"), 26, "a space row of the canvas");
});

// The design names three weights: 400 for text, 550 for the labels of a row (.lab, .c-lab of
// docs/design/settings-projects-plugins.html) and 600 for the strong parts.
test("the scale gives three weights and the named ratios, and a weight goes to the nearest of them", async () => {
  const { SCALE, scaleOf, nearestStep } = await scaleModule();
  const steps = scaleOf({ size: 13, radius: 10 }, { ...SCALE, ratio: { "sidebar-edge": 0.3 } });
  assert.deepEqual([steps["weight-regular"], steps["weight-medium"], steps["weight-strong"]], [400, 550, 600]);
  assert.equal(steps["ratio-sidebar-edge"], 0.3);
  assert.deepEqual([400, 500, 600, 650].map((value) => nearestStep(steps, "weight", value)), ["weight-regular", "weight-medium", "weight-strong", "weight-strong"]);
});

test("the page sets each step of the scale on the root as a CSS value computed from the text size and the radius", async () => {
  const { scaleOf, scaleProperties } = await scaleModule();
  const properties = scaleProperties();
  assert.deepEqual(Object.keys(properties), Object.keys(scaleOf({ size: 13, radius: 10 })));
  assert.equal(properties["u-2"], "4px");
  assert.equal(properties["r-1"], "max(0px, calc(var(--r) - 2px))");
  assert.equal(properties["size-base"], "round(nearest, calc(var(--size) * 1), 0.5px)");
  assert.equal(properties["line-small"], "round(up, calc(var(--size-small) * 1.45), 2px)");
  // The loose line lands on the whole pixel, a half up, as round nearest of CSS rounds a tie up.
  assert.equal(properties["line-loose-caption"], "round(nearest, calc(var(--size-caption) * 1.5), 1px)");
  assert.deepEqual([properties["mix-2"], properties["alpha-3"], properties["weight-strong"]], ["15%", "25%", "600"]);
  // An alpha step is a percentage, so a color-mix reads it with no literal factor; 0.15 gives 15%, not 15.000000000000002%.
  assert.deepEqual([1, 2, 3, 4, 5, 6].map((k) => properties[`alpha-${k}`]), ["8%", "15%", "25%", "45%", "50%", "70%"]);
  const { JSDOM } = await import("jsdom");
  const dom = new JSDOM("<!doctype html><html><body></body></html>");
  try {
    const { installChromeMetrics } = await import("../chrome-metrics.js");
    installChromeMetrics(dom.window.document.documentElement);
    const style = dom.window.document.documentElement.style;
    for (const [name, value] of Object.entries(properties)) assert.equal(style.getPropertyValue(`--${name}`), value, `--${name}`);
  } finally { dom.window.close(); }
});

test("an icon box is the size of its text step and twice a space step, not a line", async () => {
  const { scaleOf, iconBoxOf } = await scaleModule();
  const steps = scaleOf({ size: 13, radius: 10 });
  assert.equal(iconBoxOf(steps, "lead", "u-1"), 18, "a fold button");
  assert.equal(iconBoxOf(steps, "lead", "u-2"), 22, "a card button");
  assert.equal(iconBoxOf(steps, "lead", "u-0"), 14);
  // A box of a text size of a half pixel lands on the whole pixel, a half up: 10.5 + 2 x 2 = 14.5 is 15, and 10.5 alone is 11.
  assert.equal(iconBoxOf(steps, "caption", "u-1"), 15);
  assert.equal(iconBoxOf(steps, "caption", "u-0"), 11);
  assert.throws(() => iconBoxOf(steps, "lead", "u-5"), /u-5/);
});

test("the chrome metrics name no space step of the scale again, and no stylesheet reads the old names", async () => {
  const { chrome } = declared();
  assert.deepEqual(Object.keys(chrome).filter((name) => /^space-\d+$/.test(name)), [], "u-2 to u-8 are u-2, u-4, u-6 and u-8 of the scale");
  const { readdirSync } = await import("node:fs");
  const sheets = readdirSync(new URL("..", import.meta.url)).filter((name) => /\.(css|js|html)$/.test(name))
    .filter((name) => /var\(--space-\d|CHROME\["space-\d/.test(readFileSync(new URL(`../${name}`, import.meta.url), "utf8")));
  assert.deepEqual(sheets, []);
});

test("a width and a breakpoint are lengths named by their role, each a multiple of the role step, and others are refused", async () => {
  const { SCALE, scaleOf, scaleProperties } = await scaleModule();
  assert.equal(SCALE.roleStep, 4, "a role length is a multiple of u-4");
  const scale = { ...SCALE, width: { menu: 208, measure: 600 }, breakpoint: { narrow: 320 } };
  const steps = scaleOf({ size: 13, radius: 10 }, scale);
  assert.deepEqual([steps["w-menu"], steps["w-measure"], steps["bp-narrow"]], [208, 600, 320]);
  assert.equal(scaleOf({ size: 16, radius: 4 }, scale)["w-menu"], 208, "a role length does not follow the text size");
  const properties = scaleProperties(scale);
  assert.deepEqual([properties["w-menu"], properties["bp-narrow"]], ["208px", "320px"]);
  assert.throws(() => scaleOf({ size: 13, radius: 10 }, { ...scale, width: { menu: 204 } }), /width menu 204 is no multiple of 8/);
  assert.throws(() => scaleOf({ size: 13, radius: 10 }, { ...scale, breakpoint: { wide: 482 } }), /breakpoint wide 482 is no multiple of 8/);
});

// A design width is a width that the design draws exactly, where a width of the role step would change the drawn control: the step of a
// Stepper is 26 (docs/design/settings-projects-plugins.html:227 .c-step), which the grid of 8 would draw at 24 (F1987-7.83).
test("a design width is a width step outside the role step, and a name of both is refused", async () => {
  const { SCALE, scaleOf, scaleProperties } = await scaleModule();
  assert.equal(SCALE.designWidth.step, 26);
  assert.equal(SCALE.designWidth["number-box"], 76);
  const scale = { ...SCALE, width: { menu: 208 }, designWidth: { step: 26 } };
  assert.equal(scaleOf({ size: 13, radius: 10 }, scale)["w-step"], 26);
  assert.equal(scaleProperties(scale)["w-step"], "26px");
  assert.throws(() => scaleOf({ size: 13, radius: 10 }, { ...scale, width: { step: 24 } }), /design width step is a width of the role step too/);
  assert.throws(() => scaleOf({ size: 13, radius: 10 }, { ...scale, designWidth: { step: 0 } }), /design width step 0 is no length/);
});

// Every opacity that a component spec names resolves: an alpha step of the scale or a chrome number, as gpuikit and mygo read it
// (docs/spec/host-parity.md#the-scale).
test("every opacity of the component specs is an alpha step of the scale or a chrome number", async () => {
  const { scaleOf } = await scaleModule();
  const { readdirSync } = await import("node:fs");
  const steps = scaleOf({ size: 13, radius: 10 });
  const { chrome } = declared();
  const folder = new URL("../../../docs/spec/components/", import.meta.url);
  const names = new Set();
  const walk = (value) => {
    if (Array.isArray(value)) value.forEach(walk);
    else if (value && typeof value === "object") {
      for (const [key, inner] of Object.entries(value)) {
        if (key === "opacity" && typeof inner === "string") names.add(inner);
        walk(inner);
      }
    }
  };
  for (const file of readdirSync(folder)) walk(JSON.parse(readFileSync(new URL(file, folder), "utf8")));
  assert.ok(names.size > 0, "the specs name opacities");
  for (const name of names) {
    const opacity = name.startsWith("alpha-") ? steps[name] : Number(String(chrome[name] ?? "").replace(/px$/, "") || NaN);
    assert.ok(opacity > 0 && opacity <= 1, `the opacity ${name} resolves to ${opacity}`);
  }
});
