// The native modal view of a menu is as large as the card and its shadow, because a view cuts its document at its bounds
// (docs/spec/native-modals.md). The card takes the pointer, and the rest of the view leaves it to the views below.
import assert from "node:assert/strict";
import { test } from "node:test";

import { menuFrame, shadowReach } from "../menu-view.js";

const SHADOW = "rgba(0, 0, 0, 0.34) 0px 6px 16px 0px";

test("the reach of a shadow is its blur and spread, moved by its offsets, and the largest of several shadows", () => {
  assert.deepEqual(shadowReach(SHADOW), { left: 16, top: 10, right: 16, bottom: 22 });
  assert.deepEqual(shadowReach("none"), { left: 0, top: 0, right: 0, bottom: 0 });
  assert.deepEqual(shadowReach(""), { left: 0, top: 0, right: 0, bottom: 0 });
  assert.deepEqual(shadowReach("rgb(1, 2, 3) 0px 0px 0px 3px, rgb(0, 0, 0) 4px 0px 2.5px 0px"), { left: 3, top: 3, right: 7, bottom: 3 });
  assert.deepEqual(shadowReach("rgb(1, 2, 3) 0px 0px 0px 3px inset"), { left: 0, top: 0, right: 0, bottom: 0 });
});

test("the view of a menu holds the card and its shadow, and the card keeps its place in the window", () => {
  assert.deepEqual(menuFrame({ x: 649.5, y: 111.5, w: 173.5, h: 92 }, SHADOW, { width: 1200, height: 760 }),
    { rect: { x: 633.5, y: 101.5, w: 205.5, h: 124 }, card: { x: 16, y: 10, w: 173.5, h: 92 } });
});

test("the view of a menu near an edge of the window ends in the window, and the card stands at whole points in it", () => {
  assert.deepEqual(menuFrame({ x: 2.5, y: 2, w: 100, h: 50 }, SHADOW, { width: 110, height: 60 }),
    { rect: { x: 0.5, y: 0, w: 109, h: 60 }, card: { x: 2, y: 2, w: 100, h: 50 } });
});
