// The parts of the families card and sidebar in the inventory of the components spec (F1987, docs/spec/host-parity.md#components-from-one-spec):
// each part names the design that draws it, so its component takes the values of that design.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { fileURLToPath } from "node:url";

const inventory = JSON.parse(readFileSync(fileURLToPath(new URL("../../docs/spec/component-inventory.json", import.meta.url)), "utf8"));
const part = (name) => inventory.parts.find((item) => item.name === name);

test("the badge that the owner puts on a card head is a part of the card family drawn by the head of the canvas", () => {
  const badge = part("cardHeadBadge");
  assert.ok(badge, "the inventory names the part cardHeadBadge");
  assert.equal(badge.family, "card");
  assert.deepEqual(badge.design, [{ file: "canvas/Terminals.dc.html", line: 1091, selector: ".chead .set-badge" }]);
});

test("the status lines of a card and a card sidebar take no design from the status bar of the window of the canvas", () => {
  // The canvas .status is the one status bar at the bottom of each window; the cards of the canvas draw no foot, so the page is the
  // reference of both lines.
  for (const name of ["cardStatus", "sidebarStatus"]) {
    assert.deepEqual(part(name).design.filter((place) => place.file.startsWith("canvas/")), [], `${name} names no canvas design`);
  }
});
