// The look of an item of the picker (F1987-6.32, F1987-6.35, docs/spec/host-parity.md#structure-fields): the generated block pickerItem
// draws the active item in acc-soft of the quick pick of the design after the hover and the focus of the keys, which draw bg4, as the
// design writes .br-row.sel after .br-row:hover, and the name ends in an ellipsis.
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

test("the active item of the picker draws acc-soft after the hover and the focus of the keys, which draw bg4", () => {
  assert.ok(rule("button.picker__item[data-active]").includes("background:var(--acc-soft)"), rule("button.picker__item[data-active]"));
  assert.ok(rule("button.picker__item:hover").includes("background:var(--bg4)"), rule("button.picker__item:hover"));
  const keys = rule("button.picker__item[data-highlighted],button.picker__item:focus-visible");
  assert.ok(keys.includes("outline:0") && keys.includes("background:var(--bg4)"), keys);
  const hover = css.indexOf("button.picker__item:hover");
  const active = css.indexOf("button.picker__item[data-active]");
  assert.ok(hover >= 0 && active > hover, "the active state of an item is drawn after its hover");
});

test("the name of an item of the picker ends in an ellipsis", () => {
  for (const declaration of ["overflow:hidden", "text-overflow:ellipsis", "white-space:nowrap", "min-width:0"]) {
    assert.ok(rule(".picker__item__label").includes(declaration), `.picker__item__label lacks ${declaration}`);
  }
});
