// The notice center stands below the drawn title bar row, which grows with the frame text factor, so the row never covers it and it never
// covers the bell, and the toasts stand above the status bar, whose height is fixed (docs/spec/notifications.md#notice-center, docs/spec/native-surfaces.md#title-bar-height). The rules of
// app.css are applied to a document, and the placement that reaches each element is read from it.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";

const css = readFileSync(new URL("../app.css", import.meta.url), "utf8");
const dom = new JSDOM(`<style>${css}</style><header class="chrome-bar"></header><div id="toasts" class="toasts"></div><section class="notice-center"></section><section class="notice-center" data-style="drawer"></section>`);
const style = (selector, index = 0) => dom.window.getComputedStyle(dom.window.document.querySelectorAll(selector)[index]);

test("the title bar row height is a value of the root, which every element below the bar reads", () => {
  assert.match(style("html").getPropertyValue("--chrome-row"), /var\(--chrome-row-h\)\s*\*\s*var\(--frame-text\)/,
    "the root does not hold the scaled height of the title bar row");
  assert.equal(style(".chrome-bar").height, "var(--chrome-row)");
});

test("the popover and the drawer start below the drawn title bar row, and the toasts end above the status bar", () => {
  assert.equal(style(".notice-center", 0).top, "var(--chrome-row)", "the popover starts at the unscaled title bar height");
  assert.equal(style(".notice-center", 1).top, "var(--chrome-row)", "the drawer starts at the unscaled title bar height");
  assert.equal(style("#toasts").top, "auto", "the toasts keep no distance from the top of the window");
  // The stack is widened and padded by the blur of the shadow of a toast, so its toasts end toast-bottom above the status bar.
  assert.equal(style("#toasts").bottom, "calc(var(--statusbar-h) + var(--toast-bottom) - var(--toast-shadow-blur))", "the toasts end at a fixed distance above the status bar");
});
