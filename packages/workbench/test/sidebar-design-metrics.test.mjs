// The sidebar tab strip of a window sidebar follows the design (docs/design/settings-projects-plugins.html, sbContent and the .sb-tab rules). Each design value is a metric of workbench.json; app.css reads the metric and holds no pixel literal in these rules.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const chrome = JSON.parse(readFileSync(new URL("../workbench.json", import.meta.url), "utf8")).chrome;
const css = readFileSync(new URL("../app.css", import.meta.url), "utf8");

// The design value of each new metric.
const DESIGN = {
  "sidebar-tabs-mb": "6px",
  "sidebar-tab-text": "10.5px",
  "sidebar-tab-pad-y": "1px",
  "sidebar-tab-pad-x": "6px",
  "sidebar-tab-r": "4px",
  "sidebar-tab-miss-opacity": ".5",
};

// The body of the rule whose selector list is exactly the selector (a rule that lists other selectors is not the one).
// The last rule of the selector, which the cascade applies over an earlier rule of it, such as the shared head rule of .set__tab.
function rule(selector) {
  const match = [...css.matchAll(new RegExp(`(^|\\n)${selector.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}\\s*\\{`, "g"))].at(-1);
  assert.ok(match, `${selector} has a rule`);
  const start = match.index + match[0].length;
  return css.slice(start, css.indexOf("}", start));
}

test("each sidebar design value is a declared metric with the design value", () => {
  for (const [name, value] of Object.entries(DESIGN)) assert.equal(chrome[name], value, name);
});

test("the sidebar tab strip is a row of chips with the declared metrics, not an underlined strip", () => {
  const strip = rule(".set__tabs");
  assert.match(strip, /flex-wrap:\s*wrap/);
  assert.match(strip, /var\(--sidebar-tabs-mb\)/);
  assert.doesNotMatch(strip, /box-shadow/);
  const tab = rule("button.set__tab");
  assert.match(tab, /var\(--sidebar-tab-r\)/);
  assert.match(tab, /var\(--sidebar-tab-pad-x\)/);
  assert.match(rule(".set__tab__label"), /var\(--sidebar-tab-text\)/);
  assert.match(tab, /background:\s*var\(--bg4\)/);
  assert.match(tab, /color:\s*var\(--fg2\)/);
  assert.match(rule("button.set__tab[data-missing]"), /var\(--sidebar-tab-miss-opacity\)/);
});

test("the selected sidebar tab takes the design look of the selected segment, and a missing tab keeps its dimmed look", () => {
  // The design selected look is .c-seg-b.on: the accent soft background (--chip-on, the design acc-soft), the foreground colour, weight 600
  // and an inset accent ring (--rail, the design acc).
  // --chip-on is the rail at alpha-3 over transparent, and the ring is the inset line of the width bw (set-tab-ring-w is 1px).
  const selected = rule('button.set__tab[aria-selected="true"]');
  assert.match(selected, /background:\s*color-mix\(in srgb, var\(--rail\) var\(--alpha-3\), transparent\)/);
  assert.match(selected, /color:\s*var\(--fg\)/);
  assert.match(selected, /font-weight:\s*var\(--weight-strong\)/);
  assert.match(selected, /box-shadow:\s*inset 0 0 0 var\(--bw\) color-mix\(in srgb,\s*var\(--rail\) var\(--set-tab-ring-mix\),\s*transparent\)/);
  assert.match(rule("button.set__tab[data-missing]"), /opacity:\s*var\(--sidebar-tab-miss-opacity\);text-decoration:line-through/);
});
