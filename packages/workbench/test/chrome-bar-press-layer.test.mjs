// The drag area of the title bar covers the whole bar, and each other element of the bar stands above it, so a press on an element runs
// its command rather than dragging the window (docs/spec/external-sidebars.md#window-tools). A positioned drag area with z-index 0 is
// painted over every child of the bar that is not positioned, whatever their document order.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { pageMarkup } from "./support/page-markup.mjs";

const html = pageMarkup();
const css = readFileSync(new URL("../app.css", import.meta.url), "utf8").replace(/\/\*[\s\S]*?\*\//g, "");

/** The first class of each direct child element of the header .chrome-bar, in document order. */
function barChildren() {
  const start = html.indexOf('<header class="chrome-bar"');
  const end = html.indexOf("</header>", start);
  assert.ok(start >= 0 && end > start, "the page has the header .chrome-bar");
  const body = html.slice(html.indexOf(">", start) + 1, end).replace(/<!--[\s\S]*?-->/g, "");
  const children = [];
  let depth = 0;
  for (const [, closing, name, attributes, selfClosing] of body.matchAll(/<(\/)?([a-z]+)([^>]*?)(\/)?>/g)) {
    if (closing) {
      depth--;
      continue;
    }
    if (depth === 0) children.push(/class="([^"]*)"/.exec(attributes)?.[1].split(/\s+/)[0] ?? name);
    if (!selfClosing) depth++;
  }
  return children;
}

/** The selectors of the rules that declare position:relative and z-index:1. */
function raised() {
  return [...css.matchAll(/([^{}]*)\{([^{}]*)\}/g)]
    .filter(([, , body]) => body.replace(/\s+/g, "").includes("position:relative") && /z-index:1(;|$)/.test(body.replace(/\s+/g, "")))
    .flatMap(([, list]) => list.split(",").map((selector) => selector.trim()));
}

test("each element of the title bar other than the drag area stands above the drag area", () => {
  const children = barChildren();
  // The brand stands in the lead of the generated chromeBar, which keeps u-1 after it.
  assert.ok(children.includes("chrome-bar__drag") && children.includes("settings-chip") && children.includes("chrome-bar__lead"), `the bar children are ${children}`);
  const selectors = raised();
  for (const child of children.filter((name) => name !== "chrome-bar__drag")) {
    const covered = selectors.some((selector) => selector === `.${child}` || selector === `.chrome-bar .${child}` || selector === ".chrome-bar > :not(.chrome-bar__drag)");
    assert.ok(covered, `.${child} is a child of the title bar that the drag area covers; the raised selectors are ${selectors.join(", ")}`);
  }
});
