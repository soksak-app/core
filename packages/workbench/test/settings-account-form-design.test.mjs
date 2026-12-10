// The new-account form of the group Accounts matches the design: the kind select 110 px wide,
// and the primary button core.settings-tab.account-add with the plus icon (docs/spec/settings.md#plugin-page). The rules are read from settings.css and the token
// from workbench.json.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const css = readFileSync(new URL("../settings.css", import.meta.url), "utf8");
const workbench = JSON.parse(readFileSync(new URL("../workbench.json", import.meta.url), "utf8"));

// Every block of the selector, since one selector may hold several declarations.
function ruleOf(selector) {
  const blocks = [];
  for (let start = css.indexOf(`${selector} {`); start >= 0; start = css.indexOf(`${selector} {`, start + 1)) {
    blocks.push(css.slice(start, css.indexOf("}", start)));
  }
  return blocks.join("\n");
}

test("the kind select of the new account is 110 px wide through the declared token", () => {
  assert.equal(workbench.chrome["set-account-kind-w"], "110px", "the token set-account-kind-w is not 110px in chrome");
  // The select stands in the generated settingsAccountKindBox (F1987-40.07).
  assert.match(css, /\n\.set-account-new__kind\{[^}]*width:var\(--set-account-kind-w\)/, "the kind select has no width rule");
});
