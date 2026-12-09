// A disabled control dims at its own disabled opacity, and the row and the control wrapper of a disabled control set no opacity of
// their own (docs/spec/settings.md#controls).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const css = readFileSync(new URL("../settings.css", import.meta.url), "utf8");

/** The declarations of every rule whose selector list names selector exactly, joined; an empty string when no rule names it. */
function declarationsOf(selector) {
  const found = [];
  for (const rule of css.matchAll(/([^{}]+)\{([^}]*)\}/g)) {
    const names = rule[1].split(",").map((name) => name.replace(/\/\*[\s\S]*?\*\//g, "").trim());
    if (names.includes(selector)) found.push(rule[2]);
  }
  return found.join("\n");
}

test("a disabled Button and a disabled Toggle dim at the disabled settings opacity", () => {
  // The rules of the generated parts controlsButton and controlsToggle, written on one line without a last semicolon.
  assert.match(declarationsOf("button.set-btn:disabled"), /opacity:\s*var\(--set-disabled-opacity\)\s*(;|$)/);
  assert.match(declarationsOf("button.set-toggle:disabled"), /opacity:\s*var\(--set-disabled-opacity\)\s*(;|$)/);
});

test("a disabled Select dims at the disabled input opacity", () => {
  assert.match(declarationsOf(".set-select:disabled"), /opacity:\s*var\(--set-input-disabled-opacity\)\s*;/);
});

test("a row and its control wrapper set no opacity, so a disabled control is not dimmed twice", () => {
  for (const selector of [".set-row", ".set-box > .set-row--indent", ".set-row--wide", ".set-row__control", ".set-row__label", ".set-row__name", ".set-row__lead"]) {
    assert.doesNotMatch(declarationsOf(selector), /opacity\s*:/, `the rule ${selector} must not set an opacity`);
  }
});
