import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";
import { createTopLayer, elementAt, partDrawings, pathOf, splitTopLayer, topLayerParts, topLayerRequest } from "../top-layer.js";

const rect = (left, top, width, height) => () => ({ left, top, width, height });

function page(t) {
  const dom = new JSDOM(`<!doctype html><body>
    <div id="toasts"><div class="toast" style="border-top-left-radius: 8px"><button class="toast__close">x</button></div><div class="toast"></div></div>
    <section class="notice-center"><p>a</p></section></body>`);
  t.after(() => dom.window.close());
  const { document } = dom.window;
  const [first, second] = document.querySelectorAll(".toast");
  first.getBoundingClientRect = rect(10, 20, 30, 40);
  second.getBoundingClientRect = rect(10, 70, 30, 0);
  document.querySelector(".notice-center").getBoundingClientRect = rect(500, 60, 280, 300);
  return dom.window;
}

// The parts are the error toasts and the open notice center, back to front, with ids by their place (docs/spec/native-surfaces.md#top-layer).
test("the parts of the top layer are the toasts and the notice center", (t) => {
  const window = page(t);
  const parts = topLayerParts(window.document);
  assert.deepEqual(parts.map(({ id }) => id), ["toast 0", "toast 1", "notice-center"]);
});

// A shown layer of a spec tab has no view: the page draws its tree in the seat of the layer, which lies under the native views of the
// cards, so the seat is a part of the top layer as the item `spec <surface>`, under the toasts and in the order of the raises, as the
// gpuikit workbench sends it (docs/spec/spec-renderer.md#elements-of-a-spec-surface, docs/spec/native-surfaces.md#top-layer). A hidden
// layer and the layer of a view, which the host raises itself, are no part.
test("the shown spec layers are parts of the top layer under the toasts, lowest raise first", (t) => {
  const dom = new JSDOM(`<!doctype html><body><div class="plane">
    <div class="layer-seat slot" data-native-surface-id="s-high" data-native-raise="3"><div class="spec-surface"></div></div>
    <div class="layer-seat slot" data-native-surface-id="s-low" data-native-raise="1"><div class="spec-surface"></div></div>
    <div class="layer-seat slot" data-native-surface-id="s-hidden" data-native-raise="2" hidden><div class="spec-surface"></div></div>
    <div class="layer-seat slot" data-native-surface-id="v-view" data-native-raise="4"></div>
    </div><div id="toasts"><div class="toast"></div></div></body>`);
  t.after(() => dom.window.close());
  const parts = topLayerParts(dom.window.document);
  assert.deepEqual(parts.map(({ id }) => id), ["spec s-low", "spec s-high", "toast 0"]);
  assert.equal(parts[0].element, dom.window.document.querySelector('[data-native-surface-id="s-low"]'));
});

// The drop target and the chip ghost of a drag of the chip of a layer stand above the spec layers and under the toasts, and are parts
// of no input: the layer draws them, the request carries input false, and no cut stands for them, because a cut takes the pointer of
// the drag (docs/spec/native-surfaces.md#top-layer, docs/spec/plugins.md#layers).
test("the drop target and the chip ghost of a chip drag are parts of no input under the toasts", (t) => {
  const dom = new JSDOM(`<!doctype html><body><div class="plane">
    <div class="layer-seat slot" data-native-surface-id="s-low" data-native-raise="1"><div class="spec-surface"></div></div>
    <div class="layer-drop" data-expose="core.layer.drop"></div><div class="layer-ghost" data-expose="core.layer.ghost"></div>
    <div class="layer-drop" data-expose="core.layer.drop" hidden></div>
    </div><div id="toasts"><div class="toast"></div></div></body>`);
  t.after(() => dom.window.close());
  const parts = topLayerParts(dom.window.document);
  assert.deepEqual(parts.map(({ id, input }) => [id, input]), [["spec s-low", true], ["layer drop", false], ["layer ghost", false], ["toast 0", true]]);
  const drawings = [
    { id: "layer drop", rect: { x: 10, y: 20, w: 300, h: 200 }, radius: 8, input: false, html: "", className: "layer-drop" },
    { id: "toast 0", rect: { x: 500, y: 60, w: 280, h: 40 }, radius: 8, html: "", className: "toast" },
  ];
  assert.deepEqual(splitTopLayer(drawings, new Set(["layer drop"])), {
    items: [{ id: "layer drop", rect: { x: 10, y: 20, w: 300, h: 200 }, radius: 8, input: false }],
    cuts: [{ x: 500, y: 60, w: 280, h: 40, cut: true }],
  });
  assert.deepEqual(splitTopLayer(drawings, new Set()).cuts, [{ x: 500, y: 60, w: 280, h: 40, cut: true }], "a part of no input is no cut");
});

// A part without a box draws nothing, so it has no drawing; a drawing carries its rect, its radius and its copy.
test("a drawing of a part carries its box, its radius and its copy", (t) => {
  const window = page(t);
  window.getComputedStyle = (element) => ({ borderTopLeftRadius: element.style.borderTopLeftRadius || "0px" });
  globalThis.getComputedStyle = window.getComputedStyle;
  const drawings = partDrawings(topLayerParts(window.document));
  assert.deepEqual(drawings.map(({ id, rect, radius }) => ({ id, rect, radius })), [
    { id: "toast 0", rect: { x: 10, y: 20, w: 30, h: 40 }, radius: 8 },
    { id: "notice-center", rect: { x: 500, y: 60, w: 280, h: 300 }, radius: 0 },
  ]);
  assert.match(drawings[0].html, /toast__close/);
  assert.equal(drawings[0].className, "toast");
});

// A drawing that the layer document drew is an item; every other drawing stays a cut, so each part is drawn by one of the two.
test("only a drawn copy becomes an item, every other part stays a cut", () => {
  const drawings = [
    { id: "toast 0", rect: { x: 10, y: 20, w: 30, h: 40 }, radius: 8, html: "", className: "toast" },
    { id: "notice-center", rect: { x: 500, y: 60, w: 280, h: 300 }, radius: 0, html: "", className: "notice-center" },
  ];
  assert.deepEqual(splitTopLayer(drawings, new Set(["toast 0"])), {
    items: [{ id: "toast 0", rect: { x: 10, y: 20, w: 30, h: 40 }, radius: 8 }],
    cuts: [{ x: 500, y: 60, w: 280, h: 300, cut: true }],
  });
});

// The path of an element in a part finds the same element in its copy.
test("a path names the same element in the part and in its copy", (t) => {
  const window = page(t);
  const part = window.document.querySelector(".toast");
  const button = part.querySelector("button");
  assert.deepEqual(pathOf(part, button), [0]);
  assert.equal(elementAt(part, [0]), button);
  assert.equal(elementAt(part, [3]), null);
  assert.equal(pathOf(part, window.document.body), null);
});

// The page sends a drawing only when it changed, items follow the revision that the layer document reported, and a pick of an
// older revision is dropped.
test("the top layer follows the drawn revision", async () => {
  const sent = [];
  const layer = createTopLayer((argument) => { sent.push(argument); return Promise.resolve(); });
  const drawings = [{ id: "toast 0", rect: { x: 0, y: 0, w: 10, h: 10 }, radius: 0, html: "<b></b>", className: "toast" }];
  layer.draw(drawings, "css");
  layer.draw(drawings, "css");
  assert.equal(sent.length, 1);
  assert.deepEqual(sent[0], { revision: 1, css: "css", parts: drawings });
  assert.deepEqual(layer.split(drawings).items, []);
  layer.drawn(1);
  assert.deepEqual(layer.split(drawings).items, [{ id: "toast 0", rect: { x: 0, y: 0, w: 10, h: 10 }, radius: 0 }]);
  layer.draw([{ ...drawings[0], html: "<i></i>" }], "css");
  assert.deepEqual(sent[1], { revision: 2, parts: [{ ...drawings[0], html: "<i></i>" }] });
  assert.equal(layer.pick({ revision: 1, part: "toast 0", path: [0] }), null);
  assert.deepEqual(layer.pick({ revision: 2, part: "toast 0", path: [0] }), { part: "toast 0", path: [0] });
});

// A placement of a host that states no top layer keeps every part a cut and sends no drawing; once the host states it, the page
// sends the drawings and the drawn parts become items; while a modal or a dialog surface holds the window, the layer is sent empty
// and nothing is cut (docs/spec/native-surfaces.md#top-layer).
test("a placement sends the top layer only to a host that draws it", async () => {
  const sent = [];
  const layer = createTopLayer((argument) => { sent.push(argument); return Promise.resolve(); });
  const drawings = [{ id: "toast 0", rect: { x: 0, y: 0, w: 10, h: 10 }, radius: 2, html: "", className: "toast" }];
  const viewport = { w: 800, h: 600 };
  assert.deepEqual(topLayerRequest({ ready: false, held: false, drawings, layer, css: () => "css", viewport }),
    { items: [], cuts: [{ x: 0, y: 0, w: 10, h: 10, cut: true }] });
  assert.equal(sent.length, 0);
  assert.deepEqual(topLayerRequest({ ready: true, held: false, drawings, layer, css: () => "css", viewport }),
    { items: [], cuts: [{ x: 0, y: 0, w: 10, h: 10, cut: true }] });
  assert.deepEqual(sent, [{ revision: 1, css: "css", viewport, parts: drawings }]);
  layer.drawn(1);
  assert.deepEqual(topLayerRequest({ ready: true, held: false, drawings, layer, css: () => "css", viewport }),
    { items: [{ id: "toast 0", rect: { x: 0, y: 0, w: 10, h: 10 }, radius: 2 }], cuts: [] });
  assert.equal(sent.length, 1);
  assert.deepEqual(topLayerRequest({ ready: true, held: true, drawings, layer, css: () => "css", viewport }), { items: [], cuts: [] });
  assert.deepEqual(sent[1], { revision: 2, viewport, parts: [] });
});

// The style sheets text is read only when the parts or the viewport changed, so a placement of every frame of a drag reads no sheet.
test("the style sheets are read only for a changed drawing", () => {
  const layer = createTopLayer(() => Promise.resolve());
  let reads = 0;
  const css = () => { reads += 1; return "css"; };
  const drawings = [{ id: "toast 0", rect: { x: 0, y: 0, w: 10, h: 10 }, radius: 0, html: "", className: "toast" }];
  layer.draw(drawings, css, { w: 1, h: 1 });
  layer.draw(drawings, css, { w: 1, h: 1 });
  assert.equal(reads, 1);
  layer.draw(drawings, css, { w: 2, h: 1 });
  assert.equal(reads, 2);
});

// The page builds the parts of each case of docs/spec/cases/top-layer-parts.json in its document and lifts each above the native
// views: the open picker by its native modal, which the host draws above the surfaces (docs/spec/native-modals.md), and every other
// part by an item of the top layer. The kinds that lie above are the set of the case.
// contract: surfaces.top-layer.parts-above-the-native-views
test("the parts of each shared case lie above the native views of the page", (t) => {
  const file = JSON.parse(readFileSync(new URL("../../../docs/spec/cases/top-layer-parts.json", import.meta.url), "utf8"));
  assert.ok(file.cases.length > 0, "the file holds cases");
  const markup = {
    picker: `<div class="plane"><div id="picker" class="picker" data-native-modal="menu"></div></div>`,
    toast: `<div id="toasts"><div class="toast"></div></div>`,
    notices: `<section class="notice-center"></section>`,
    specLayer: `<div class="layer-seat slot" data-native-surface-id="s-shown" data-native-raise="1"><div class="spec-surface"></div></div>`,
    hiddenSpecLayer: `<div class="layer-seat slot" data-native-surface-id="s-hidden" data-native-raise="2" hidden><div class="spec-surface"></div></div>`,
  };
  const kindOf = (id) => (id.startsWith("spec ") ? "specLayer" : id.startsWith("toast ") ? "toast" : id.startsWith("notice-center") ? "notices" : id);
  for (const { name, open, above } of file.cases) {
    for (const part of open) assert.ok(part in markup, `${name}: the page has no part ${part}`);
    const dom = new JSDOM(`<!doctype html><body><div class="plane"><div id="picker" class="picker" data-native-modal="menu" hidden></div></div>${open.filter((part) => part !== "picker").map((part) => markup[part]).join("")}</body>`);
    t.after(() => dom.window.close());
    const { document } = dom.window;
    if (open.includes("picker")) document.getElementById("picker").hidden = false;
    const lifted = [
      ...topLayerParts(document).map(({ id }) => kindOf(id)),
      ...[...document.querySelectorAll('[data-native-modal="menu"]:not([hidden])')].map(() => "picker"),
    ];
    assert.deepEqual([...new Set(lifted)].sort(), [...above].sort(), name);
  }
});
