// The side switches of the title bar are the design .tb-tg of .c-btn.ghost: fg2 at rest and when on, and fg when hovered
// (docs/design/settings-projects-plugins.html, lines 87, 180 and 181). The global .act[data-on=true] keeps the focus colour of the full-screen toggle.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const css = readFileSync(new URL("../app.css", import.meta.url), "utf8");
const html = readFileSync(new URL("../index.html", import.meta.url), "utf8");

/** The declarations of the first rule whose selector is selector exactly, or the empty text when no rule has it. */
function rule(selector) {
  const escaped = selector.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  const match = css.match(new RegExp(`(^|[\\s}])${escaped}\\s*\\{([^}]*)\\}`, "m"));
  return match ? match[2] : "";
}

test("the side switch of the title bar is fg2 at rest and when on, and fg when hovered", () => {
  assert.equal(rule(".act.tb-tg"), "color:var(--fg2)");
  assert.equal(rule(".act.tb-tg[data-on=true]"), "color:var(--fg2)");
  assert.equal(rule(".act.tb-tg:hover"), "color:var(--fg)");
  assert.ok(css.indexOf(".act.tb-tg:hover") > css.indexOf(".act.tb-tg[data-on=true]"), "the hover rule must come after the on rule, as the design cascade does");
});

test("the global act on state keeps the focus colour for the other switches", () => {
  assert.equal(rule(".act[data-on=true]"), "color:var(--focus)");
});

test("the side switches are created with the tb-tg class", () => {
  assert.ok(html.includes('button.classList.add("tb-tg");'), "index.html must add the tb-tg class to each side switch");
});
