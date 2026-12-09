// The set components draw with the rules of the stylesheets of the page (docs/spec/settings.md#sidebar-sets): every class that
// setList emits has a rule in a stylesheet that index.html links, so the set page is drawn as the design shows.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";

const dom = new JSDOM("<!doctype html><body></body>", { url: "https://example.test/" });
globalThis.window = dom.window;
globalThis.document = dom.window.document;
dom.window.Element.prototype.scrollIntoView = function scrollIntoView() {};

const { installExposure } = await import("../exposure.js");
installExposure((await import("../exposure.json", { with: { type: "json" } })).default);
const { setList } = await import("../settings-components.js");

const page = new URL("../index.html", import.meta.url);
const hrefs = [...readFileSync(page, "utf8").matchAll(/<link rel="stylesheet" href="\.\/([^"]+)"/g)].map((m) => m[1]);
assert.ok(hrefs.length > 0, "index.html links stylesheets");
// The selectors of the linked stylesheets, without comments; each class name in a selector is a rule of that class.
const selectors = hrefs.map((href) => readFileSync(new URL(`../${href}`, import.meta.url), "utf8").replace(/\/\*[\s\S]*?\*\//g, ""))
  .map((css) => [...css.matchAll(/([^{}]+)\{/g)].map((m) => m[1]).join("\n"))
  .join("\n");
const hasRule = (name) => new RegExp(`\\.${name}(?![\\w-])`).test(selectors);

const SET = { id: "set-1", title: "", layout: "list", sections: [{ id: "alpha.list", label: "목록", plugin: "alpha", missing: null }, { id: "beta.tree", label: "트리", plugin: "beta", missing: "beta(beta.tree) 플러그인 필요" }] };
const OTHER = { id: "set-2", title: "보조", layout: "tabs", sections: [] };

test("every class that the set list emits has a rule in the linked stylesheets", () => {
  const list = setList({ sets: [SET, OTHER], editingId: "set-1", usedBy: () => ["왼쪽"], remainingOf: () => [{ id: "gamma.x", label: "감마", plugin: "gamma" }], scope: "common" });
  const emitted = new Set();
  for (const el of [list, ...list.querySelectorAll("*")]) for (const name of el.classList) emitted.add(name);
  assert.ok(emitted.size > 0, "the list emits classes");
  const missing = [...emitted].filter((name) => !hasRule(name)).sort();
  assert.deepEqual(missing, [], `classes without a rule: ${missing.join(", ")}`);
});

// The design gives the list of the sets the full width of its column (settings-36 page 3, `.sets{...;width:100%}`), which settings.css reads
// from the declared chrome metric fill (docs/spec/settings.md#sidebar-sets).
test("the list of the sets takes the full width from the declared metric fill", () => {
  const css = readFileSync(new URL("../settings.css", import.meta.url), "utf8").replace(/\/\*[\s\S]*?\*\//g, "");
  const rule = css.match(/(?:^|\})\s*\.sets\s*\{([^}]*)\}/m)?.[1];
  assert.ok(rule, "settings.css has no rule .sets");
  assert.match(rule, /width:\s*var\(--fill\)\s*(;|$)/, "the list of the sets does not take the width of the metric fill");
});
