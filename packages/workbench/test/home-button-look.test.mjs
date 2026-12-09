// The buttons of the home action row centre their icon and their label vertically, `home-acts-gap` apart, and the primary button is
// filled with the accent and its label drawn in acc-fg, as the primary look of the design (.c-btn.primary) and the mygo host draw it
// (docs/spec/projects.md#project-home).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const css = readFileSync(new URL("../home.css", import.meta.url), "utf8").replace(/\/\*[\s\S]*?\*\//g, "");

/** The declarations of the rule with exactly the selector, as a map of property to value. */
function rule(selector) {
  const found = [...css.matchAll(/([^{}]+)\{([^{}]*)\}/g)].filter(([, list]) => list.split(",").some((item) => item.trim() === selector));
  assert.ok(found.length > 0, `home.css has no rule for ${selector}`);
  return Object.fromEntries(found.flatMap(([, , body]) => body.split(";").map((item) => item.trim()).filter(Boolean)
    .map((item) => [item.slice(0, item.indexOf(":")).trim(), item.slice(item.indexOf(":") + 1).trim()])));
}

test("a button of the home action row centres its icon and its label vertically", () => {
  // The button is the generated homeActionButton of docs/spec/components/home.json (F1987-34.12).
  const button = rule("button.home-action");
  assert.equal(button.display, "flex");
  assert.equal(button["align-items"], "center");
  assert.equal(button.gap, "var(--u-3)");
  assert.equal(button.height, "var(--home-acts-h)");
  const icon = rule("button.home-action > svg");
  assert.equal(icon.width, "var(--act-icon)");
  assert.equal(icon.height, "var(--act-icon)");
  assert.equal(icon.flex, "none");
});

test("the primary button of the home action row is filled with the accent and draws its label in acc-fg", () => {
  const primary = rule("button.home-action.home-action--primary");
  assert.equal(primary["border-color"], "var(--rail)");
  assert.equal(primary.background, "var(--rail)");
  assert.equal(primary.color, "var(--acc-fg)");
});
