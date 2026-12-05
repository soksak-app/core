// The status bar pads its ends by 10px and spaces its items by 14px, as the design status bar does (docs/design/settings-projects-plugins.html, .sbar).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const css = readFileSync(new URL("../app.css", import.meta.url), "utf8");
const declared = JSON.parse(readFileSync(new URL("../workbench.json", import.meta.url), "utf8")).chrome;

test("the status bar pads its ends and spaces its items by the declared design values", () => {
  const rule = css.match(/\.statusbar\{([^}]*)\}/)[1];
  assert.ok(rule.includes("padding:0 var(--statusbar-pad)"), `the status bar padding is not the declared metric: ${rule}`);
  assert.ok(rule.includes("gap:var(--statusbar-gap)"), `the status bar gap is not the declared metric: ${rule}`);
  assert.equal(declared["statusbar-pad"], "10px");
  assert.equal(declared["statusbar-gap"], "14px");
});
