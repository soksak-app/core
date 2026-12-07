import assert from "node:assert/strict";
import test from "node:test";

import { Soksak } from "../dist/index.js";
import { H, W, three } from "./helpers.mjs";

const HEADER = 34;
const FOOTER = 24;

/** The middle of a card, and a point a fraction of the way toward one of its edges. */
const at = (grid, id, fx, fy) => {
  const r = grid.rect(id);
  const top = r.y + HEADER;
  const bottom = r.y + r.h - FOOTER;
  return [r.x + r.w * fx, top + (bottom - top) * fy];
};
const zone = (grid, id, fx, fy, options = {}) =>
  grid.zoneAt(...at(grid, id, fx, fy), { headerPx: HEADER, footerPx: FOOTER, ...options });

test("the middle of a card is the card itself", () => {
  const grid = three();
  assert.deepEqual(zone(grid, "upper", 0.5, 0.5), { id: "upper", zone: "centre" });
});

test("near an edge is the side nearest the point", () => {
  const grid = three();
  for (const [fx, fy, side] of [
    [0.05, 0.5, "left"],
    [0.95, 0.5, "right"],
    [0.5, 0.05, "top"],
    [0.5, 0.95, "bottom"],
  ]) {
    assert.deepEqual(zone(grid, "upper", fx, fy), { id: "upper", zone: side }, side);
  }
});

test("chrome is never a side — a header is not the top of the body", () => {
  const grid = three();
  const r = grid.rect("upper");
  assert.deepEqual(
    grid.zoneAt(r.x + r.w / 2, r.y + HEADER / 2, { headerPx: HEADER, footerPx: FOOTER }),
    { id: "upper", zone: "centre" },
    "over the header",
  );
  assert.deepEqual(
    grid.zoneAt(r.x + r.w / 2, r.y + r.h - FOOTER / 2, { headerPx: HEADER, footerPx: FOOTER }),
    { id: "upper", zone: "centre" },
    "over the status bar",
  );
});

test("the band is a fraction, so a small card aims like a large one", () => {
  const grid = three();
  grid.split("upper", "x");
  const small = grid.cards.find((c) => c.id.startsWith("card-")).id;
  assert.deepEqual(zone(grid, small, 0.05, 0.5), { id: small, zone: "left" });
  assert.deepEqual(zone(grid, small, 0.5, 0.5), { id: small, zone: "centre" });
});

test("a card dragged onto itself only ever returns centre", () => {
  const grid = three();
  assert.deepEqual(
    zone(grid, "upper", 0.05, 0.5, { centreOnly: "upper" }),
    { id: "upper", zone: "centre" },
    "there is no side of itself to land on",
  );
  assert.deepEqual(zone(grid, "lower", 0.05, 0.5, { centreOnly: "upper" }), {
    id: "lower",
    zone: "left",
  });
});

test("a point outside every card lands nowhere", () => {
  const grid = three();
  assert.equal(grid.zoneAt(-10, -10), null);
  assert.equal(grid.zoneAt(W + 10, H + 10), null);
  // the corridor between two cards is in neither card
  const left = grid.rect("sidebar");
  assert.equal(grid.zoneAt(left.x + left.w + grid.gap / 2, left.y + 40), null);
});

test("every card returns a zone for its own area only", () => {
  const grid = three();
  grid.split("upper", "x");
  grid.split("lower", "y");
  for (const card of grid.cards) {
    const hit = zone(grid, card.id, 0.5, 0.5);
    assert.equal(hit?.id, card.id, `${card.id} answered for its own middle`);
  }
});

test("edge sets how much of the body each side claims, and a value outside the body is refused", () => {
  const grid = new Soksak(undefined, { width: 1000, height: 400 });
  grid.split("card", "x");
  const body = grid.rect("card");
  const middle = { x: body.x + body.w / 2, y: body.y + body.h / 2 };
  const near = { x: body.x + body.w * 0.3, y: middle.y };

  assert.equal(grid.zoneAt(middle.x, middle.y).zone, "centre", "the middle is the card");
  assert.equal(grid.zoneAt(near.x, near.y).zone, "centre", "and 0.3 across is too, by default");
  assert.equal(grid.zoneAt(near.x, near.y, { edge: 0.4 }).zone, "left", "a wider band takes it");
  // The layout specification gives the range as 0..0.5, so 0.5 is a value and not a refusal:
  // at it the two sides claim the whole body. A value past it is refused.
  assert.equal(grid.zoneAt(near.x, near.y, { edge: 0.5 }).zone, "left", "0.5 is the widest band");
  assert.throws(() => grid.zoneAt(near.x, near.y, { edge: 0.5 + 1e-6 }),
    { message: "soksak: edge is 0.500001; use a finite number from 0 to 0.5" }, "and past it is refused");

  for (const bad of [NaN, Infinity, -1, 5, "0.3"]) {
    const text = typeof bad === "number" ? String(bad) : JSON.stringify(bad);
    assert.throws(() => grid.zoneAt(middle.x, middle.y, { edge: bad }),
      { message: `soksak: edge is ${text}; use a finite number from 0 to 0.5` }, `${text} is refused`);
  }

  // The same guard reads the chrome heights. A negative one would start the body
  // outside the card, which moves where the bands begin.
  for (const name of ["headerPx", "footerPx"]) {
    for (const bad of [-40, NaN, Infinity]) {
      assert.throws(() => grid.zoneAt(middle.x, middle.y, { [name]: bad }),
        { message: `soksak: ${name} is ${bad}; use a finite number from 0` }, `a ${name} of ${bad} is refused`);
    }
  }
  // The options are judged before the point, so a point off the plane does not hide a refused option.
  assert.throws(() => grid.zoneAt(NaN, NaN, { edge: 1 }), { message: "soksak: edge is 1; use a finite number from 0 to 0.5" });
});
