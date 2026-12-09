// The picker reads the frame factor (docs/spec/text-size.md#rendering): each of its lengths and texts is the step, the chrome metric or
// the frame text that the case docs/spec/cases/picker-lengths.json names, times --frame-text, which the layer carries on its own element.
// mygo and gpuikit read the same case.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { scaleOf } from "../scale.js";

const read = (path) => readFileSync(new URL(path, import.meta.url), "utf8");
const CASE = JSON.parse(read("../../../docs/spec/cases/picker-lengths.json"));
const declaration = JSON.parse(read("../workbench.json"));
const css = read("../app.css");

/** The CSS variable of the length name of the case: the step, the chrome metric, or the frame text without its -at-base. */
function variable(name) {
  const length = CASE.lengths[name];
  assert.ok(length, `the case has no length ${name}`);
  return `--${length.step ?? length.metric ?? length.text.replace(/-at-base$/, "")}`;
}

/** The length name of the case at the frame factor, as the page writes it. */
const framed = (name) => `calc(var(${variable(name)}) * var(--frame-text))`;

/** The declarations of the rule whose selector is selector exactly, not a selector that ends a list of selectors. */
function rule(selector) {
  const escaped = selector.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  const match = css.match(new RegExp(`(^|\\})\\s*${escaped}\\s*\\{([^}]*)\\}`, "m"));
  assert.ok(match, `app.css has no rule ${selector}`);
  return match[2].replace(/\s+/g, "");
}

// contract: picker.lengths-are-the-steps-at-the-frame-factor
test("the lengths of the picker case are the steps of the scale at the frame factor", () => {
  for (const { size, radius, frame, lengths } of CASE.cases) {
    const steps = scaleOf({ size, radius });
    for (const [name, length] of Object.entries(CASE.lengths)) {
      const value = length.step !== undefined ? steps[length.step]
        : length.metric !== undefined ? parseFloat(declaration.chrome[length.metric])
        : size * Number(declaration.chrome[length.text]) / Number(declaration.chrome["text-base"]);
      assert.notEqual(value, undefined, `the scale has no step ${length.step} of ${name}`);
      assert.equal(lengths[name], Math.round(value * frame * 1e4) / 1e4, `${name} at size ${size}, radius ${radius}, frame ${frame}`);
    }
  }
});

test("the page draws every length and text of the picker at the frame factor", () => {
  const expected = {
    ".picker": [`min-width:${framed("minW")}`, `max-width:${framed("maxW")}`, `max-height:${framed("maxH")}`, `padding:${framed("outerPad")}`,
      `box-shadow:0${framed("shadowY")}${framed("shadowBlur")}`],
    ".picker__head": [`padding:${framed("headTop")}${framed("headX")}${framed("headBottom")}`, `font-size:${framed("caption")}`],
    ".picker--grouped": [`max-width:${framed("groupedMaxW")}`,
      `max-height:min(${framed("groupedMaxH")},calc(var(--viewport-h)-${framed("groupedMargin")}))`],
    ".picker--grouped .picker__group svg": [`width:${framed("groupedIcon")}`],
    // The heading of a group is the row pickerGroup of the spec, whose page target carries the frame (F1987-6.31): the generated rule
    // multiplies each length once, grows the start side by the indent and takes the text step size-small of the design.
    ".picker__group": [`gap:${framed("gap")}`, `padding:${framed("groupTop")}${framed("pad")}${framed("groupBottom")}${framed("pad")}`,
      `padding-inline-start:calc((var(${variable("pad")})+var(--depth)*var(${variable("indent")}))*var(--frame-text))`,
      "width:var(--fill)", "font-size:calc(var(--size-small)*var(--frame-text))"],
    ".picker__group svg": [`width:${framed("icon")}`, `height:${framed("iconH")}`],
    // An item is the button pickerItem of the spec, whose page target carries the frame (F1987-6.35): its name takes the control text,
    // its mark the caption text after the note gap, and a layer of groups widens its icon slot to the map of a heading.
    "button.picker__item": [`gap:${framed("gap")}`, `padding:${framed("itemPadY")}${framed("pad")}`,
      `padding-inline-start:calc((var(${variable("pad")})+var(--depth)*var(${variable("indent")}))*var(--frame-text))`],
    "button.picker__item > svg": [`width:${framed("icon")}`, `height:${framed("iconH")}`],
    ".picker__item__label": [`font-size:${framed("control")}`],
    ".picker__item__mark": [`padding:0 0 0 ${framed("noteGap")}`, `font-size:${framed("caption")}`],
    "button.picker__item--grouped > svg": [`width:${framed("groupedIcon")}`],
  };
  for (const [selector, declarations] of Object.entries(expected)) {
    const body = rule(selector);
    const missing = declarations.map((text) => text.replace(/\s+/g, "")).filter((text) => !body.includes(text));
    assert.deepEqual(missing, [], `${selector} lacks ${missing.join("; ")}`);
  }
});

test("the layer carries the frame factor on its own element and stands the framed anchor gap below its anchor", () => {
  const plane = read("../plane.js");
  assert.match(plane, /carryFrameText\(pickerEl\)/, "openLayer sets no --frame-text on the layer");
  assert.doesNotMatch(plane, /CHROME\["picker-anchor-gap"\]/, "openLayer reads the chrome metric picker-anchor-gap");
  assert.match(plane, /parseFloat\(scaleProperties\(\)\["u-3"\]\) \* drawnFrameText\(\)/,
    "openLayer stands the layer no framed u-3 below its anchor");
});
