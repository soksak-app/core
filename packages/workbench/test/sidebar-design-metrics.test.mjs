// The sidebar tab strip and the missing-plugin note of a window sidebar follow the design (settings-36 11, sbContent and the .sb-tab and
// .miss-note.sb rules). Each design value is a metric of workbench.json; app.css reads the metric and holds no pixel literal in these rules.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";
import { missingLine } from "../components-sidebar.js";
import { designIcon } from "../icons.js";

const chrome = JSON.parse(readFileSync(new URL("../workbench.json", import.meta.url), "utf8")).chrome;
const css = readFileSync(new URL("../app.css", import.meta.url), "utf8");

// The design value of each new metric. The gap (4px) and the margin of the note (8px) reuse space-1 and space-2.
const DESIGN = {
  "sidebar-tabs-mb": "6px",
  "sidebar-tab-text": "10.5px",
  "sidebar-tab-pad-y": "1px",
  "sidebar-tab-pad-x": "6px",
  "sidebar-tab-r": "4px",
  "sidebar-tab-miss-opacity": ".5",
  "sidebar-miss-col": "16px",
  "sidebar-miss-lh": "1.35",
  "font-sans": "-apple-system, BlinkMacSystemFont, \"Pretendard\", \"Apple SD Gothic Neo\", \"Segoe UI\", \"Noto Sans KR\", system-ui, sans-serif",
};

// The body of the rule whose selector list is exactly the selector (a rule that lists other selectors is not the one).
function rule(selector) {
  const match = new RegExp(`(^|\\n)${selector.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}\\s*\\{`).exec(css);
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
  const tab = rule(".set__tab");
  assert.match(tab, /var\(--sidebar-tab-r\)/);
  assert.match(tab, /var\(--sidebar-tab-pad-x\)/);
  assert.match(tab, /var\(--sidebar-tab-text\)/);
  assert.match(tab, /background:\s*var\(--bg4\)/);
  assert.match(tab, /color:\s*var\(--fg2\)/);
  assert.match(rule(".set__tab--missing"), /var\(--sidebar-tab-miss-opacity\)/);
});

test("the selected sidebar tab takes the design look of the selected segment, and a missing tab keeps its dimmed look", () => {
  // The design selected look is .c-seg-b.on: the accent soft background (--chip-on, the design acc-soft), the foreground colour, weight 600
  // and an inset accent ring (--rail, the design acc).
  const selected = rule(".set__tab[aria-selected=true]");
  assert.match(selected, /background:\s*var\(--chip-on\)/);
  assert.match(selected, /color:\s*var\(--fg\)/);
  assert.match(selected, /font-weight:\s*600/);
  assert.match(selected, /box-shadow:\s*inset 0 0 0 var\(--set-tab-ring-w\) color-mix\(in srgb,\s*var\(--rail\) var\(--set-tab-ring-mix\),\s*transparent\)/);
  assert.match(rule(".set__tab--missing"), /opacity:\s*var\(--sidebar-tab-miss-opacity\)/);
});

test("the sidebar missing note is a grid of the warn icon and the text, with the button in the second column", () => {
  const note = rule(".missing-line--sidebar");
  assert.match(note, /display:\s*grid/);
  assert.match(note, /grid-template-columns:\s*var\(--sidebar-miss-col\) minmax\(0,\s*1fr\)/);
  assert.match(note, /line-height:\s*var\(--sidebar-miss-lh\)/);
  assert.match(note, /font-size:\s*var\(--miss-text\)/);
  // The design .miss-note.sb has no gap of its own, so the gap 6px of .miss-note holds for its grid (docs/spec/plugins.md#missing-plugins).
  assert.doesNotMatch(note, /\bgap:\s*0/);
  assert.match(note, /font-family:\s*var\(--font-sans\)/);
  assert.match(rule(".missing-line--sidebar > .set-btn"), /grid-column:\s*2/);
});

test("the sidebar missing line draws the design warn icon before its text", () => {
  const dom = new JSDOM("<body></body>");
  const line = missingLine(dom.window.document, { plugin: "p", title: "T", text: "x", button: null }, { sidebar: true });
  assert.ok(line.classList.contains("missing-line--sidebar"));
  const icon = line.firstElementChild;
  assert.equal(icon.className, "missing-line__icon");
  assert.equal(icon.querySelector("svg path").getAttribute("d"), "M8 2.2l6.2 11H1.8z");
  assert.equal(icon.querySelector("svg").getAttribute("width"), "16");
  assert.equal(designIcon("badge-warn").includes('d="M8 2.2l6.2 11H1.8z"'), true);
  assert.equal(line.children[1].className, "missing-line__text");
});
