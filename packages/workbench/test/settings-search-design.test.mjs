// The search field of the settings is the design .c-search, .c-input and .c-kbd of docs/design/settings-projects-plugins.html (docs/spec/settings.md#controls).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const css = readFileSync(new URL("../settings.css", import.meta.url), "utf8").replace(/\/\*[\s\S]*?\*\//g, "");
const workbench = JSON.parse(readFileSync(new URL("../workbench.json", import.meta.url), "utf8"));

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
  const escaped = property.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  // A generated rule ends its last declaration without a semicolon.
  const match = `${declarationsOf(selector)};`.match(new RegExp(`(?:^|[\\s;])${escaped}\\s*:\\s*([^;]+);`));
  assert.ok(match, `${selector} does not declare ${property}`);
  return match[1].trim();
}

// The box of the search draws the border of the field and holds the icon, the field and the hint in a row (F1987-7.87): the icon is
// bw + u-4 (9) from the start, as the design places it at 9 inside the edge, and the text bw + u-4 + set-menu-icon + u-3 (31), as the
// design pads the input 30 inside its 1 px edge.
test("the search icon is 9 px from the start and 16 px square in the muted color", () => {
  assert.equal(valueOf(".set-search-c", "padding"), "0 var(--u-3) 0 var(--u-4)");
  assert.equal(valueOf(".set-search-icon", "width"), "var(--set-menu-icon)");
  assert.equal(valueOf(".set-search-icon", "height"), "var(--set-menu-icon)");
  assert.equal(valueOf(".set-search-icon", "color"), "var(--muted)");
  assert.deepEqual([workbench.chrome["set-menu-icon"], workbench.chrome["set-search-icon-x"], workbench.chrome["set-search-pad-start"]], ["16px", "9px", "30px"]);
});

test("the search box has the field height, the edge border, the bg surface and the text 6 px after the icon", () => {
  assert.equal(valueOf(".set-search-c", "height"), "var(--field-h)");
  assert.equal(valueOf(".set-search-c", "border"), "var(--bw) solid var(--edge)");
  assert.equal(valueOf(".set-search-c", "border-radius"), "var(--set-r)");
  assert.equal(valueOf(".set-search-c", "background"), "var(--bg)");
  assert.equal(valueOf(".set-search-c", "gap"), "var(--u-3)");
  assert.equal(valueOf(".set-search-c:focus-within", "border-color"), "var(--rail)");
  assert.equal(valueOf("input.set-search-input", "font-size"), "var(--set-text)");
  assert.equal(valueOf("input.set-search-input", "border"), "0");
  assert.equal(valueOf("input.set-search-input::placeholder", "color"), "var(--muted)");
});

test("the input has the field height, the 6 px corner, the 1 px edge border, the bg surface and the fg text at 12.5 px", () => {
  assert.equal(valueOf(".set-input", "height"), "var(--field-h)");
  assert.equal(valueOf(".set-input", "border-radius"), "var(--set-r)");
  assert.equal(valueOf(".set-input", "border"), "var(--bw) solid var(--edge)");
  assert.equal(valueOf(".set-input", "background"), "var(--bg)");
  assert.equal(valueOf(".set-input", "color"), "var(--fg)");
  assert.equal(valueOf(".set-input", "font-size"), "var(--set-text)");
  assert.equal(valueOf(".set-input::placeholder", "color"), "var(--muted)");
});

test("the focused input has the rail border and the 3 px ring of the design focus", () => {
  assert.equal(valueOf(".set-input:focus", "border-color"), "var(--rail)");
  assert.equal(valueOf(".set-input:focus", "box-shadow"), "0 0 0 var(--set-focus-ring) var(--acc-soft)");
});

test("the shortcut hint is the 18 px mono key box at the end, with 4 px side padding and a 4 px corner", () => {
  assert.equal(valueOf(".set-kbd", "height"), "var(--set-kbd-h)");
  assert.equal(valueOf(".set-kbd", "padding"), "0 var(--u-2)");
  assert.equal(valueOf(".set-kbd", "border"), "var(--bw) solid var(--edge)");
  assert.equal(valueOf(".set-kbd", "border-radius"), "var(--set-r-in)");
  assert.equal(valueOf(".set-kbd__text", "color"), "var(--muted)");
  assert.equal(valueOf(".set-kbd__text", "font-family"), "var(--ui-mono-font)");
  assert.equal(valueOf(".set-kbd__text", "font-size"), "var(--set-text-kbd)");
});

test("the midnight dark theme holds the design values of the search colors: fg3 muted, line2 edge, bg3 bg, fg, acc rail", () => {
  const dark = workbench.themes[0].dark;
  assert.equal(workbench.themes[0].name, "midnight");
  assert.equal(dark.muted, "#888a96", "muted is the design fg3");
  assert.equal(dark.edge, "#33364d", "edge is the design line2");
  assert.equal(dark.bg, "#0e0f15", "bg is the design bg3");
  assert.equal(dark.fg, "#ececef", "fg is the design fg");
  assert.equal(dark.rail, "#7b82ff", "rail is the design acc");
});
