// The text of an inactive card tab takes the fg2 token of the design card header (docs/design/settings-projects-plugins.html, .card-h color fg2), in the web
// workbench and in workbench-mygo (cards.go). The active tab keeps fg.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const css = readFileSync(new URL("../app.css", import.meta.url), "utf8");

/** The declarations of the rule whose selector is selector exactly, or the empty text when no rule has it. */
function rule(selector) {
  const escaped = selector.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  const match = css.match(new RegExp(`(^|[\\s}])${escaped}\\s*\\{([^}]*)\\}`, "m"));
  return match ? match[2] : "";
}

test("an inactive card tab draws its text in the fg2 token of the design card header", () => {
  assert.match(rule(".tab"), /color:var\(--fg2\)/, ".tab lacks color:var(--fg2)");
});
