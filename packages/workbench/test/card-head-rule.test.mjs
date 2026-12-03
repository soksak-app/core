// The header of a card draws its bottom rule in the line colour in every seam mode, as the design .card-h does (docs/design/settings-projects-plugins.html).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const css = readFileSync(new URL("../app.css", import.meta.url), "utf8");

test("the card header draws its bottom rule in the line colour", () => {
  const rule = css.match(/\n\.chrome\{([^}]*)\}/)?.[1] ?? "";
  assert.ok(rule.includes("border-bottom:var(--bw) solid var(--line)"), `the header rule is not the line colour: ${rule}`);
});

test("no seam mode recolours the header rule", () => {
  assert.doesNotMatch(css, /data-seam=line\] \.chrome\{/, "a seam rule recolours the header rule");
});
