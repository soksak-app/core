import assert from "node:assert/strict";
import test from "node:test";
import { JSDOM } from "jsdom";
import { pickOf, renderTopLayer } from "../top-layer-document.js";

function layer(t) {
  const dom = new JSDOM("<!doctype html><body></body>");
  t.after(() => dom.window.close());
  return dom.window.document;
}

const toast = { id: "toast 0", rect: { x: 10, y: 20, w: 30, h: 40 }, radius: 8, className: "toast", html: "<p><button>x</button></p>" };

// Each part is one copy at its box with its class and markup, and the style sheets text is the style of the document.
test("the layer document draws each part at its box", (t) => {
  const doc = layer(t);
  renderTopLayer(doc, { revision: 1, css: ".toast{color:red}", parts: [toast] });
  const copy = doc.querySelector('[data-part="toast 0"]');
  // The copy is the generated topLayerCopy in the classes of the part; its class stands it absolute in the style sheets of the page.
  assert.equal(copy.className, "top-layer__copy toast");
  assert.equal(copy.innerHTML, "<p><button>x</button></p>");
  assert.equal(copy.style.left, "10px");
  assert.equal(copy.style.top, "20px");
  assert.equal(copy.style.width, "30px");
  assert.equal(copy.style.height, "40px");
  assert.equal(doc.getElementById("top-layer-css").textContent, ".toast{color:red}");
});

// A later draw replaces the parts and keeps the style sheets text that it does not carry.
test("a later draw replaces the parts and keeps the style", (t) => {
  const doc = layer(t);
  renderTopLayer(doc, { revision: 1, css: "a{}", parts: [toast] });
  renderTopLayer(doc, { revision: 2, parts: [{ ...toast, id: "notice-center", className: "notice-center" }] });
  assert.equal(doc.querySelector('[data-part="toast 0"]'), null);
  assert.ok(doc.querySelector('[data-part="notice-center"]'));
  assert.equal(doc.getElementById("top-layer-css").textContent, "a{}");
});

// A click names its part and the path of the element from the root of the copy, the same path as in the real part.
test("a click names the part and the path", (t) => {
  const doc = layer(t);
  renderTopLayer(doc, { revision: 1, css: "", parts: [toast] });
  const button = doc.querySelector('[data-part="toast 0"] button');
  assert.deepEqual(pickOf(doc, button), { part: "toast 0", path: [0, 0] });
  assert.equal(pickOf(doc, doc.body), null);
});
