// The diagnostic check V1 of verify.js compares the edges of the cards on one line only within the cards whose sides there stand in
// the same number of frames of group cards (docs/spec/groups.md#drawn-rectangles, docs/spec/surface-composition.md#failure-behavior).
import assert from "node:assert/strict";
import test from "node:test";
import { box, content, PLAIN, plane, row, view } from "./support/group-page.mjs";

const { verify } = await import("../verify.js");
const v1 = () => verify().find((entry) => entry.name.startsWith("V1 "));

// The group card card-4 of card-1 and card-2 stands beside card-3 above card-5: the bottoms of card-1 and card-2 end on the line above
// card-5 inside the frame of card-4, and the bottom of card-3 ends on it outside any frame, one gap lower.
// contract: verify.shared-boundary-parts-by-frames-and-heads
test("V1 passes the cards that end on one line inside and outside the frame of a group card", { timeout: 5000 }, () => {
  plane.adopt({ focusedId: "card-1", named: 0, windowSidebars: {}, sidebars: {}, lastCard: 5, leader: "card-4",
    state: { root: { cut: "y", kids: [
      { share: 0.5, node: row([
        [0.5, box("card-4", "그룹 1", "card-1", [[0.5, content("card-1", [view("tab-aaaaa1", PLAIN)])], [0.5, content("card-2", [view("tab-aaaaa2", PLAIN)])]])],
        [0.5, content("card-3", [view("tab-aaaaa3", PLAIN)])],
      ]) },
      { share: 0.5, node: content("card-5", [view("tab-aaaaa5", PLAIN)]) },
    ] } } }, "spc-aaaaaa");
  const found = v1();
  assert.equal(found?.skipped, undefined, found?.note);
  assert.equal(found?.ok, true, found?.note);
});
