// The look of an item of the picker (F1987-6.32, docs/spec/host-parity.md#structure-fields): the active item draws acc-soft of the quick
// pick of the design, the hover and the focus of the keys draw chip-hover over it, and the name ends in an ellipsis.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const css = readFileSync(new URL("../app.css", import.meta.url), "utf8");

/** The declarations of the rule whose selector list is selector exactly, without spaces. */
function rule(selector) {
  const escaped = selector.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  const match = css.match(new RegExp(`(^|\\})\\s*${escaped}\\s*\\{([^}]*)\\}`, "m"));
  assert.ok(match, `app.css has no rule ${selector}`);
  return match[2].replace(/\s+/g, "");
}

test("the active item of the picker draws acc-soft and the hover draws chip-hover after it", () => {
  assert.ok(rule(".picker__item[data-active=true]").includes("background:var(--acc-soft)"), rule(".picker__item[data-active=true]"));
  const active = css.indexOf(".picker__item[data-active=true]");
  const hover = css.indexOf(".picker__item:hover");
  assert.ok(active >= 0 && hover > active, "the hover of an item is drawn after its active state");
  assert.ok(rule(".picker__item:hover,.picker__item:focus-visible").includes("background:var(--chip-hover)"));
});

test("the name of an item of the picker ends in an ellipsis", () => {
  for (const declaration of ["overflow:hidden", "text-overflow:ellipsis", "white-space:nowrap", "min-width:0"]) {
    assert.ok(rule(".picker__name").includes(declaration), `.picker__name lacks ${declaration}`);
  }
});
