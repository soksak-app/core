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
  const match = declarationsOf(selector).match(new RegExp(`(?:^|[\\s;])${escaped}\\s*:\\s*([^;]+);`));
  assert.ok(match, `${selector} does not declare ${property}`);
  return match[1].trim();
}

test("the search icon is 9 px from the start and 16 px square in the muted color", () => {
  assert.equal(valueOf(".set-search-c > svg", "left"), "var(--set-search-icon-x)");
  assert.equal(valueOf(".set-search-c > svg", "width"), "var(--set-menu-icon)");
  assert.equal(valueOf(".set-search-c > svg", "height"), "var(--set-menu-icon)");
  assert.equal(valueOf(".set-search-c > svg", "color"), "var(--muted)");
});

test("the search field has the 30 px start and 44 px end padding of the design", () => {
  assert.equal(valueOf(".set-search-c > .set-input", "padding-left"), "var(--set-search-pad-start)");
  assert.equal(valueOf(".set-search-c > .set-input", "padding-right"), "var(--set-search-pad-end)");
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

// A focused Slider takes the focus of the settings, not the ring of the browser, so the three hosts draw one ring: the rail line around
// its track and the acc-soft ring set-focus-ring wide outside it (docs/spec/settings.md#controls).
test("the focused slider has the rail line and the acc-soft ring of the settings focus", () => {
  assert.equal(valueOf(".set-range:focus-visible", "outline"), "var(--bw) solid var(--rail)");
  assert.equal(valueOf(".set-range:focus-visible", "box-shadow"), "0 0 0 calc(var(--bw) + var(--set-focus-ring)) var(--acc-soft)");
});

test("the shortcut hint is the 18 px mono key box 6 px from the end, with 4 px side padding and a 4 px corner", () => {
  assert.equal(valueOf(".set-kbd", "right"), "var(--set-kbd-x)");
  assert.equal(valueOf(".set-kbd", "height"), "var(--set-kbd-h)");
  assert.equal(valueOf(".set-kbd", "padding-left"), "var(--u-2)");
  assert.equal(valueOf(".set-kbd", "padding-right"), "var(--u-2)");
  assert.equal(valueOf(".set-kbd", "border"), "var(--bw) solid var(--edge)");
  assert.equal(valueOf(".set-kbd", "border-radius"), "var(--set-r-in)");
  assert.equal(valueOf(".set-kbd", "color"), "var(--muted)");
  assert.equal(valueOf(".set-kbd", "font-size"), "var(--set-text-kbd)");
  assert.equal(valueOf(".set-kbd", "line-height"), "var(--set-kbd-line)");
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
