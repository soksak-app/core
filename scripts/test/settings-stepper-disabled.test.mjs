// A disabled Stepper dims its box at .5, .c-stepper.is-disabled of the design, and a step at its bound at .35, .c-step:disabled, which
// draws inside the dimmed box too (docs/design/settings-projects-plugins.html:228-231, docs/spec/settings.md#controls).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const css = readFileSync(new URL("../../packages/workbench/settings.css", import.meta.url), "utf8");

/** The declarations of the rule whose selector is exactly selector. */
function declarationsOf(selector) {
  const escaped = selector.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  const match = css.match(new RegExp(`(?:^|[\\s}])${escaped}\\s*\\{([^}]*)\\}`));
  assert.ok(match, `no rule for ${selector}`);
  return match[1];
}

test("a disabled Stepper dims its box at the alpha step alpha-5", () => {
  assert.match(declarationsOf('.set-stepper[aria-disabled="true"]'), /opacity:var\(--alpha-5\)/);
});

test("a bound step dims at the alpha step alpha-7, .35 of the design, in a disabled box too", () => {
  assert.match(declarationsOf("button.set-step:disabled"), /opacity:var\(--alpha-7\)/);
});

// The number of a Stepper and of the value box of a Slider is bare in its box, which dims once at .5 (.c-stepper.is-disabled, .c-input:disabled
// of the design): the number draws no opacity of its own, so its text shows at .5 and not at .25 on every host (F1987-7.85); the input of
// gpuikit draws no dim of its own either (F1987-7.86).
const go = readFileSync(new URL("../../packages/workbench-mygo/src/components_controls.go", import.meta.url), "utf8");
const rust = readFileSync(new URL("../../packages/workbench-gpuikit/src/components_controls.rs", import.meta.url), "utf8");

/** The generated block of name in source. */
function block(source, name) {
  const match = source.match(new RegExp(`generated:begin ${name} [\\s\\S]*?generated:end ${name}`));
  assert.ok(match, `no block ${name}`);
  return match[0];
}

for (const [name, selector] of [["controlsStepValue", "input.set-num:disabled"], ["controlsSliderValue", "input.set-num-box:disabled"]]) {
  test(`the number ${name} of a disabled box dims once, at the alpha of its box`, () => {
    assert.doesNotMatch(declarationsOf(selector), /opacity/, "page");
    assert.doesNotMatch(block(go, name), /Opacity\(opacity\)|s\.step\("alpha-/, "mygo");
    const own = block(rust, name);
    assert.doesNotMatch(own, /look\.opacity\(/, "gpuikit draws no opacity of its own");
    assert.doesNotMatch(own, /INPUT_DIM/, "gpuikit raises no frame over a dim of its input");
    assert.match(own, /state\.set_disabled_dim\(false, cx\);/, "gpuikit switches the dim of its input off, so the box dims once");
  });
}
