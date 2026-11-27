// A drawn window sidebar has no status line: its card article holds the head, the set and no footer
// (docs/spec/external-sidebars.md#sidebar-head-and-edge).
import assert from "node:assert/strict";
import test from "node:test";
import { JSDOM } from "jsdom";

import { cardArticle } from "../components-card.js";

test("a window sidebar card article has no status line footer", () => {
  globalThis.document = new JSDOM("<!doctype html><body></body>").window.document;
  const article = cardArticle("left");
  assert.equal(article.querySelector(":scope > footer.sidebar-status"), null, "the window sidebar draws a status line");
});
