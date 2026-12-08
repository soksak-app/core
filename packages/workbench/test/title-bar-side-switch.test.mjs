// The icon switches of the title bar (the side switches, the settings button and the bell) are the design .c-btn.ghost.sm.icon
// (docs/design/settings-projects-plugins.html, lines 87, 180, 181, 184 and 185) with the intent of .tb-tg: fg3 at rest, fg when on,
// and the fill bg4 with fg when hovered, in a square of 24 with the radius 6 of the design (set-r).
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

test("an icon switch of the title bar is fg3 at rest, fg when on, and fg on bg4 when hovered", () => {
  const act = rule(".act");
  assert.match(act, /width:var\(--act-w\)/);
  assert.match(act, /height:var\(--act-h\)/);
  assert.match(act, /border-radius:var\(--set-r\)/);
  assert.match(act, /color:var\(--fg3\)/);
  assert.equal(rule(".act[data-on=true]"), "color:var(--fg)");
  assert.equal(rule(".act:hover"), "color:var(--fg);background:var(--bg4)");
  assert.equal(rule(".act.tb-tg"), "", "the side switches draw the look of every icon switch");
  const { chrome } = JSON.parse(readFileSync(new URL("../workbench.json", import.meta.url), "utf8"));
  assert.deepEqual([chrome["act-w"], chrome["act-h"]], ["24px", "24px"], "the switch is the square 24 of .c-btn.sm.icon");
});

test("the side switches are created with the tb-tg class", () => {
  assert.ok(html.includes('button.classList.add("tb-tg");'), "index.html must add the tb-tg class to each side switch");
});
