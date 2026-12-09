// The keys of the footer hint of the project home take the fg2 color, as the design launcher does (docs/design/settings-projects-plugins.html, .ln-foot kbd).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const css = readFileSync(new URL("../home.css", import.meta.url), "utf8");

test("the keys of the footer hint take the fg2 color", () => {
  const rules = [...css.matchAll(/([^{}]*)\{([^{}]*)\}/g)].filter(([, selector]) => selector.includes(".home__hint-key")).map(([, , body]) => body);
  assert.ok(rules.length === 1, "home.css styles the keys of the footer hint");
  assert.ok(rules[0].includes("color:var(--fg2)"), `the key color is fg2: ${rules[0]}`);
});
