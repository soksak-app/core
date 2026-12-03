// The selected space tab takes the acc-soft token as its background, as the design .ptab.on does (docs/design/settings-projects-plugins.html).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const css = readFileSync(new URL("../app.css", import.meta.url), "utf8");

test("the selected space tab takes the acc-soft token as its background", () => {
  assert.ok(
    /\.tabs--space \.bar-tab\[data-on=true\]\{background:var\(--acc-soft\)\}/.test(css),
    "the selected space tab has no acc-soft background rule in app.css",
  );
});
