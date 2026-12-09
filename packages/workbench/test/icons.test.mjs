import assert from "node:assert/strict";
import test from "node:test";
import declaration from "../workbench.json" with { type: "json" };
import { ICON_SHAPES, declaredIcon, declaredIcons, icon } from "../icons.js";

test("the icons offered to plugin pages are 24-unit stroke drawings", () => {
  for (const name of ["chevron-down", "chevron-left", "chevron-right", "rotate-cw"]) {
    assert.match(icon(name), /^<svg viewBox="0 0 24 24" aria-hidden="true"><path d="[^"]+"\/>/);
  }
  assert.throws(() => icon("missing"), /unknown icon: missing/);
});

// A declared icon holds its SVG elements, the box of their coordinates and its shape, which belong to the coordinates of the icon and
// not to a place that draws it (F1987-6.9): the Lucide icons of the chrome are on the box 24, the design icons on 16, the arrows of a
// select on 7.5 by 10 and the logo on its own box, and the tool menu of a card head fills its dots.
test("each declared icon names its SVG elements, the box of their coordinates and its shape", () => {
  const sample = {
    "panel-left": { box: "0 0 24 24", shape: "stroke" },
    "settings": { box: "0 0 24 24", shape: "stroke" },
    "settings-look": { box: "0 0 16 16", shape: "stroke" },
    "activity-running": { box: "0 0 16 16", shape: "stroke" },
    "card-more": { box: "0 0 16 16", shape: "fill" },
    "control-select-arrows": { box: "0 0 7.5 10", shape: "stroke" },
    "brand-logo": { box: "0 0 323 80", shape: "image" },
  };
  for (const [name, expected] of Object.entries(sample)) {
    const declared = declaredIcon(name);
    assert.deepEqual({ box: declared.box, shape: declared.shape }, expected, name);
    assert.equal(declared.svg, declaredIcons[name], name);
    assert.match(declared.svg, /^</, name);
  }
  for (const name of Object.keys(declaration.icons)) {
    const { box, shape } = declaredIcon(name);
    assert.match(String(box), /^-?[\d.]+ -?[\d.]+ [\d.]+ [\d.]+$/, `the box of ${name}`);
    assert.ok(ICON_SHAPES.includes(shape), `the shape of ${name} is ${shape}`);
  }
  assert.throws(() => declaredIcon("missing"), /unknown declared icon: missing/);
});
