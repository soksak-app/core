// Every rule of settings.css takes the colors of the settings design (docs/design/settings-projects-plugins.html) through one mapping,
// which the comment at the head of settings.css states: a design color that a key of the theme takes is that key (bg3 bg, bg2 card,
// line rule, line2 edge, fg3 muted, acc rail, err no, docs/spec/settings.md#theme), and the design colors that no key takes (bg0, bg1,
// bg4, fg2, acc-soft) are the theme tokens of their own names.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const source = readFileSync(new URL("../settings.css", import.meta.url), "utf8");
const css = source.replace(/\/\*[\s\S]*?\*\//g, "");

/** The declarations of every rule whose selector list names exactly selector. */
function declarationsOf(selector) {
  const found = [];
  for (const rule of css.matchAll(/([^{}]+)\{([^{}]*)\}/g)) {
    if (rule[1].split(",").some((part) => part.trim() === selector)) found.push(rule[2]);
  }
  assert.ok(found.length > 0, `no rule for ${selector}`);
  return found.join("\n");
}

/** The declared value of a property in the rules of selector. */
function valueOf(selector, property) {
  const match = declarationsOf(selector).match(new RegExp(`(?:^|[\\s;])${property}\\s*:\\s*([^;]+);`));
  assert.ok(match, `${selector} does not declare ${property}`);
  return match[1].trim();
}

test("the head comment of settings.css states the mapping of the design colors", () => {
  const head = source.slice(0, source.indexOf("{"));
  assert.match(head.replace(/\s+/g, " "), /bg3 bg, bg2 card, line rule, line2 edge, fg3 muted, acc rail, err no/);
  assert.match(head.replace(/\s+/g, " "), /bg0, bg1, bg4, fg2 and acc-soft/);
});

test("no rule of settings.css names a design color that a key of the theme takes, or a workbench fill in place of a design color", () => {
  // chip-on is the accent at the chip mix of the workbench chrome (app.css), which the settings design draws as acc-soft.
  for (const name of ["bg3", "bg2", "line", "line2", "fg3", "acc", "err", "chip-on"]) {
    const uses = [...css.matchAll(new RegExp(`var\\(--${name}\\)`, "g"))].length;
    assert.equal(uses, 0, `settings.css names var(--${name}) ${uses} times`);
  }
});

test("the selection fills of the design are acc-soft", () => {
  // .c-nav-i.on, .c-seg-b.on, .c-opt.hi, and the ring of .c-input:focus, .c-select[aria-expanded=true] and .c-stepper:focus-within.
  assert.equal(valueOf('.set-button--nav[data-on="true"]', "background"), "var(--acc-soft)");
  assert.equal(valueOf('.set-segmented__b[data-on="true"]', "background"), "var(--acc-soft)");
  assert.equal(valueOf(".set-opt--hi", "background"), "var(--acc-soft)");
  assert.equal(valueOf(".set-input:focus", "box-shadow"), "0 0 0 var(--set-focus-ring) var(--acc-soft)");
});

test("the fg2 texts and the bg4 hover of the design are fg2 and bg4", () => {
  // .c-nav-i, .c-nav-i:hover, .c-seg-b, .c-step and .t-neutral.
  assert.equal(valueOf(".set-button--nav", "color"), "var(--fg2)");
  assert.equal(valueOf(".set-button--nav:hover", "background"), "var(--bg4)");
  assert.equal(valueOf(".set-segmented__b", "color"), "var(--fg2)");
  assert.equal(valueOf(".set-step", "color"), "var(--fg2)");
  assert.equal(valueOf('.set-badge[data-tone="neutral"]', "--tone"), "var(--fg2)");
});

test("the box of an Order is the line2 edge on the bg3 surface of the design", () => {
  // .c-order{border:1px solid var(--line2);background:var(--bg3)} (docs/spec/settings.md#order-rows).
  assert.equal(valueOf(".set-order", "border"), "var(--bw) solid var(--edge)");
  assert.equal(valueOf(".set-order", "background"), "var(--bg)");
});
