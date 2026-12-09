// The status line of the project home (docs/spec/external-sidebars.md#status-bar): the number of projects, the open projects, the enabled
// and installed plugins, and the button back to the work screen, which is shown only while the window has one to return to.
import assert from "node:assert/strict";
import { test } from "node:test";
import { JSDOM } from "jsdom";
import { createHomeStatusBar } from "../statusbar.js";

function fixture(t, { count = 3, open = 1, plugins = { enabled: 2, installed: 3 }, canReturn = true } = {}) {
  const dom = new JSDOM("<body><div id=\"bar\" hidden></div></body>");
  t.after(() => dom.window.close());
  const root = dom.window.document.getElementById("bar");
  const bar = createHomeStatusBar(root, { count: () => count, open: () => open, plugins: () => plugins, canReturn: () => canReturn });
  const text = (name) => root.querySelector(`[data-expose="${name}"]`);
  return { root, bar, text };
}

test("the home status line shows the projects, the open projects and the plugins as Projects n, Open n and Plugins a/b", (t) => {
  const { root, bar, text } = fixture(t);
  bar.draw(true);
  assert.equal(root.hidden, false);
  assert.equal(text("core.home.status.projects").textContent, "프로젝트 3");
  assert.equal(text("core.home.status.open").textContent, "열림 1");
  assert.equal(text("core.home.status.plugins").textContent, "플러그인 2/3");
});

// The · between the projects and the open projects is a text item of the line (statusText of docs/spec/components/status.json), as
// the other texts are, and no element (F1987-7.00).
test("the separator of the home status line is a text item between the projects and the open projects", (t) => {
  const { bar, text } = fixture(t);
  bar.draw(true);
  const separator = text("core.home.status.projects").nextElementSibling;
  assert.equal(separator.className, "statusbar__item", "the separator is no text item of the line");
  assert.equal(separator.textContent, "·");
  assert.equal(separator.dataset.expose, undefined, "the separator is an element");
  assert.equal(separator.nextElementSibling, text("core.home.status.open"));
});

test("the button back to the work screen is shown only while the window has a work screen to return to", (t) => {
  const { bar, text } = fixture(t, { canReturn: false });
  bar.draw(true);
  assert.equal(text("core.home.status.back").hidden, true);
});

test("the home status line is hidden when it is not drawn", (t) => {
  const { root, bar } = fixture(t);
  bar.draw(false);
  assert.equal(root.hidden, true);
});
