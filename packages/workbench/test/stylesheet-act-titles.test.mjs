// A stylesheet rule that selects an act by its title applies only while an act has that title: every title selector of an act in the
// stylesheets that index.html links names the title of a declared act, the side switches of chromeSwitches or a literal act of index.html
// (docs/spec/external-sidebars.md#window-tools).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { chromeSwitches } from "../window-sidebars.js";

const page = readFileSync(new URL("../index.html", import.meta.url), "utf8");
const hrefs = [...page.matchAll(/<link rel="stylesheet" href="\.\/([^"]+)"/g)].map((m) => m[1]);
assert.ok(hrefs.length > 0, "index.html links stylesheets");

// The titles of the declared acts: the side switches and each act that index.html creates with a literal title.
// chromeActElement of docs/spec/components/menu.json names the title of an act as its label (F1987-6.9).
const literal = [...page.matchAll(/\bchromeActElement\(document, \{[^}]*label: "([^"]+)"/g)].map((m) => m[1]);
assert.ok(literal.length > 0, "index.html creates an act with a literal title");
const titles = new Set([...chromeSwitches().map(({ title }) => title), ...literal]);

test("every title selector of an act in the linked stylesheets names the title of a declared act", () => {
  const unmatched = [];
  for (const href of hrefs) {
    const css = readFileSync(new URL(`../${href}`, import.meta.url), "utf8").replace(/\/\*[\s\S]*?\*\//g, "");
    for (const [, title] of css.matchAll(/\.act\[title="([^"]*)"\]/g)) if (!titles.has(title)) unmatched.push(`${href}: ${title}`);
  }
  assert.deepEqual(unmatched, [], `title selectors that match no act: ${unmatched.join(", ")}`);
});
