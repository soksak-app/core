// The shared case of the one focus of a field of the settings (docs/spec/cases/settings-focus.json, docs/spec/settings.md#controls).
// FieldFocus of packages/workbench-mygo and field_focus of packages/workbench-gpuikit run the same file, so the three hosts read one
// edge, one ring and one width.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const focus = JSON.parse(readFileSync(new URL("../../../docs/spec/cases/settings-focus.json", import.meta.url), "utf8"));
const css = readFileSync(new URL("../settings.css", import.meta.url), "utf8").replace(/\/\*[\s\S]*?\*\//g, "");

/** The declarations of the rules of settings.css whose selector list holds selector, joined. */
function declarationsOf(selector) {
  const found = [];
  for (const rule of css.matchAll(/([^{}]+)\{([^{}]*)\}/g)) {
    if (rule[1].split(",").map((item) => item.trim()).includes(selector)) found.push(rule[2]);
  }
  assert.ok(found.length > 0, `settings.css has no rule of ${selector}`);
  return Object.fromEntries(found.join(";").split(";").map((item) => item.trim()).filter(Boolean).map((item) => {
    const at = item.indexOf(":");
    return [item.slice(0, at).trim(), item.slice(at + 1).trim()];
  }));
}

for (const part of focus.parts) {
  // contract: settings-focus.every-case
  test(`${part.name} takes the focus of the settings`, () => {
    const rule = declarationsOf(part.page);
    if (part.form === "border") {
      assert.equal(rule["border-color"], `var(--${focus.edge})`);
      assert.equal(rule["box-shadow"], `0 0 0 var(--${focus.width}) var(--${focus.ring})`);
    } else {
      assert.equal(rule.outline, `var(--bw) solid var(--${focus.edge})`);
      assert.equal(rule["box-shadow"], `0 0 0 calc(var(--bw) + var(--${focus.width})) var(--${focus.ring})`);
    }
  });
}
