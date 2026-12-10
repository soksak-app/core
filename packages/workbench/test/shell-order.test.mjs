// The chrome bar stands first in the document after the background, so the title bar is on top on every screen without a flex order,
// and the chip of the settings tab and the work screen hide by their spec (F1987-60.03).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";

test("the shell puts the chrome bar before the project home and the work area", async () => {
  const dom = new JSDOM("<!doctype html><body></body>");
  globalThis.document = dom.window.document;
  globalThis.window = dom.window;
  const { shell } = await import("../components-shell.js");
  dom.window.document.body.append(shell(dom.window.document));
  const order = [...dom.window.document.body.children].map((each) => each.id || each.className.split(" ")[0]);
  assert.deepEqual(order.slice(0, 4), ["app-background", "chrome-bar", "home", "workarea"]);
});

test("no hand rule orders the chrome bar or hides the settings chip and the work screen", () => {
  const home = readFileSync(new URL("../home.css", import.meta.url), "utf8");
  assert.doesNotMatch(home, /\.chrome-bar\{order/);
  assert.doesNotMatch(home, /\.settings-chip\[hidden\]/);
  const app = readFileSync(new URL("../app.css", import.meta.url), "utf8");
  assert.match(app, /^\.settings-chip\[hidden\]\{display:none\}$/m);
  assert.match(app, /^\.work\[hidden\]\{display:none\}$/m);
});
