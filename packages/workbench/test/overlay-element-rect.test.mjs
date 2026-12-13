// The element of a native modal stands where the modal document draws the copy of it that the person sees (docs/spec/exposure.md):
// the copy scrolls and redraws apart from the main document, so the main document's own rectangle names a place the person does not
// see. The root of the modal answers the rectangle of the root of the copy, because the main document hides the box of a menu.
import assert from "node:assert/strict";
import { test } from "node:test";
import { JSDOM } from "jsdom";
import { selectPageWire } from "@soksak/runtime";

const dom = new JSDOM(`<div id="plane"></div><div id="menu" data-native-modal="menu" aria-label="Menu" style="border-top-color: rgb(7, 8, 9); background-color: rgb(10, 11, 12); border-top-left-radius: 4px"><button id="one" data-expose="core.picker.item"></button>
  <button id="two" data-expose="core.picker.item"></button><span id="name" data-expose="core.picker.item-name"></span></div>
  <button id="out" data-expose="core.other"></button>`);
globalThis.window = dom.window;
globalThis.document = dom.window.document;
globalThis.getComputedStyle = dom.window.getComputedStyle.bind(dom.window);
globalThis.innerWidth = 800;
globalThis.innerHeight = 600;
const at = (id) => document.getElementById(id);

// The modal documents report their elements through the overlay-pick notices of each case, so each test selects its own case and imports
// its own instance of the host module: the instance registers its listeners on the host of its test.
test("an element of a modal that hides its box, like a menu, answers the same way and the report bounds it", async () => {
  const wire = selectPageWire("overlay-element-rect-menu");
  // The host places the modal at the frame that the page gives it.
  wire.declareReply("overlayShow", { result: { x: 715, y: 142, w: 160, h: 60 } });
  const { overlay, overlayElementRect, orderedCallsAnswered } = await import("../host.js?overlay-element-rect-menu");
  at("menu").hidden = true;
  overlay.show(at("menu"), { x: 715, y: 142, w: 160, h: 60 }, () => {});
  await orderedCallsAnswered();
  assert.throws(() => overlayElementRect(at("menu")), /modal menu has not reported its elements/);
  assert.throws(() => overlayElementRect(at("one")), /modal menu has not reported its elements/);
  wire.deliverNotice({ event: "overlay-pick", payload: { id: "menu", key: "document", value: "{\"rect\":{\"x\":0,\"y\":0,\"width\":160,\"height\":60},\"elements\":[{\"name\":\"core.picker.item\",\"x\":0,\"y\":2,\"width\":160,\"height\":27},{\"name\":\"core.picker.item\",\"x\":0,\"y\":29,\"width\":160,\"height\":27},{\"name\":\"core.picker.item-name\",\"x\":30,\"y\":7,\"width\":87,\"height\":17}]}" } });
  assert.deepEqual(overlayElementRect(at("menu")), { x: 0, y: 0, width: 160, height: 60, document: { x: 715, y: 142 } });
  assert.deepEqual(overlayElementRect(at("two")), { x: 0, y: 29, width: 160, height: 27, document: { x: 715, y: 142 } });
  assert.deepEqual(overlayElementRect(at("name")), { x: 30, y: 7, width: 87, height: 17, document: { x: 715, y: 142 } });
  overlay.place(at("menu"), { x: 700, y: 150, w: 160, h: 60 });
  await orderedCallsAnswered();
  assert.deepEqual(overlayElementRect(at("one")).document, { x: 700, y: 150 });
  assert.equal(overlayElementRect(at("out")), null);
  wire.deliverNotice({ event: "overlay-pick", payload: { id: "menu", key: "document", value: "{\"rect\":{\"x\":0,\"y\":0,\"width\":160,\"height\":60},\"elements\":[{\"name\":\"core.picker.item-name\",\"x\":30,\"y\":7,\"width\":87,\"height\":17}]}" } });
  assert.throws(() => overlayElementRect(at("one")), /modal menu has reported no element core.picker.item at index 0/);
  overlay.hide();
  assert.equal(overlayElementRect(at("one")), null);
  await orderedCallsAnswered();
  await wire.finish();
  at("menu").hidden = false;
});
