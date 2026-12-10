// An error that the user sees appears only through one display path (shown-errors.js). The error color (the red token `--no`, which the design
// names `--err`) is used by the data-error element that this path attaches, by the notice elements of the notification path (the bell, toasts,
// status line and center; docs/spec/notifications.md#decisions), and by the controls that the design draws in red (docs/spec/settings.md#controls).
// This test looks for places in the stylesheets that use the error color outside those elements (AGENTS.md).
import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";

const here = new URL("../", import.meta.url);
const files = (extension) => readdirSync(here).filter((name) => name.endsWith(extension));
// The error color in a place that is not an error. The hover of the tab close button only emphasizes the action of closing and shows no error.
// The controls that the design draws in the error color: the danger button and its hover, the error badge, an invalid input and its focus,
// The selectors are written as the stylesheets write them (a button of the class, as settings.css and app.css name it). The member palette of a
// Card stands on the hue `no` (the red error token) for its index 5, as docs/spec/spec-renderer.md states, and the spec badge of the err tone is a
// badge of the design as the set badge is.
// It also reads the help error of a field (the icon and the text of its help line) and the row that confirms a removal (design lines 90,
// 182, 196, 203, 256 and 452).
const NOT_ERRORS = new Set([
  "button.tab__x:hover",
  ".tab__x:hover",
  '.set-btn[data-variant="danger"]',
  'button.set-btn[data-variant="danger"]',
  '.set-btn[data-variant="danger"]:hover:not(:disabled)',
  'button.set-btn[data-variant="danger"]',
  'button.set-btn[data-variant="danger"]:hover:not(:disabled)',
  '.set-badge[data-tone="err"]',
  '.spec-badge[data-tone="err"]',
  '.spec-card[data-color="5"]',
  ".set-input.set-input--invalid",
  ".set-input.set-input--invalid:focus",
  ".set-help__icon",
  ".set-help__text",
  ".home-row-confirm",
]);
// The notice elements of the notification path, which may use the error color: the bell, the toasts, the status line and the center.
const NOTICE_PATH = /#toasts|\.toast|\.notice-/;

test("the error color is used only by the elements of the error display path and the controls that the design draws in it", () => {
  const offending = [];
  for (const name of files(".css")) {
    const text = readFileSync(new URL(name, here), "utf8").replace(/\/\*[\s\S]*?\*\//g, "");
    for (const match of text.matchAll(/([^{}]+)\{([^{}]*)\}/g)) {
      const selector = match[1].trim();
      if (!match[2].includes("var(--no)")) continue;
      if (selector.split(",").every((part) => part.includes("[data-error]") || NOT_ERRORS.has(part.trim()) || NOTICE_PATH.test(part))) continue;
      offending.push(`${name}: ${selector}`);
    }
  }
  assert.deepEqual(offending, [], "these rules color an error outside the error display path and the design controls");
});

test("only the error display path marks an element as an error", () => {
  const offending = [];
  for (const name of [...files(".js"), ...files(".html")]) {
    if (name === "shown-errors.js") continue;
    const text = readFileSync(new URL(name, here), "utf8");
    for (const [index, line] of text.split("\n").entries()) {
      if (/dataset\.error\b|["']data-error["']|\[data-error\]/.test(line)) offending.push(`${name}:${index + 1}: ${line.trim()}`);
    }
  }
  assert.deepEqual(offending, [], "these lines mark an error without the error display path");
});

test("the toast stack floats above the status bar at the bottom right of the window and of a dialog, newest lowest (F1788)", () => {
  const dom = new JSDOM("<head></head>");
  try {
    const sheet = dom.window.document.createElement("style");
    sheet.textContent = readFileSync(new URL("../app.css", import.meta.url), "utf8");
    dom.window.document.head.append(sheet);
    const style = (selector) => [...sheet.sheet.cssRules].find((rule) => rule.selectorText === selector)?.style;
    // The stack is toastStack of docs/spec/components/toast.json: widened and padded by the blur of the shadow of a toast, so its scroll
    // does not clip the shadows (docs/spec/notifications.md#toasts).
    const holder = style(".toasts");
    assert.equal(holder.position, "fixed");
    // The stack keeps toast-bottom from the top of the status bar, whose height is fixed, and grows upward: the first toast of the
    // markup, the newest, is the lowest; it is at most toast-stack-share of the window high and scrolls when taller.
    assert.equal(holder.top, "");
    assert.equal(holder.bottom, "calc(var(--statusbar-h) + var(--toast-bottom) - var(--toast-shadow-blur))");
    assert.equal(holder.right, "calc(var(--toast-right) - var(--toast-shadow-blur))");
    assert.equal(holder.getPropertyValue("flex-direction"), "column-reverse");
    assert.equal(holder.getPropertyValue("max-height"), "calc(var(--viewport-h) * var(--toast-stack-share) + var(--toast-shadow-blur) + var(--toast-shadow-blur))");
    assert.equal(holder.getPropertyValue("overflow-y"), "auto");
    // The line lies at the center right above the status bar, and its open list is toasts of the same stack above it.
    const line = style('.toasts[data-form="line"]');
    assert.equal(line.bottom, "calc(var(--statusbar-h) + var(--toast-line-bottom) - var(--toast-shadow-blur))");
    assert.equal(line.getPropertyValue("align-items"), "center");
    // Each toast of the deck behind the front one rises by toast-deck-lift at the scale toast-deck-scale.
    const behind = style('.toasts[data-form="deck"] > :not(:first-child)');
    assert.equal(behind.getPropertyValue("margin-bottom"), "var(--toast-deck-lift)");
    assert.equal(behind.getPropertyValue("transform"), "scale(var(--toast-deck-scale))");
    assert.equal(holder.getPropertyValue("pointer-events"), "none");
    assert.equal(style('[data-native-modal="dialog"] > .toasts').position, "absolute");
    const card = style(".toast");
    assert.equal(card.background, "var(--card)");
    // The box is toastBox of docs/spec/components/toast.json, of the radius step r-1; the stack gives it the pointer.
    assert.equal(card.getPropertyValue("border-radius"), "var(--r-1)");
    assert.equal(style(".toasts > *").getPropertyValue("pointer-events"), "auto");
    assert.equal(style(".toasts > .toast").getPropertyValue("align-self"), "stretch");
  } finally {
    dom.window.close();
  }
});
