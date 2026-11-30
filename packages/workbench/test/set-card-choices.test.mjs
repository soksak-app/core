// A set that a card chose is a use of the set: the uses line of the set names the spaces whose cards chose it, and a created set takes
// no id that a card chose, so a deleted set does not come back on the cards that chose it (docs/spec/settings.md#stored-sets-and-links).
import assert from "node:assert/strict";
import test from "node:test";
import { cardChoices, createSet } from "../sidebar-sets.js";

const card = (id, sidebars) => ({ card: id, data: { tabs: [], sidebars } });
const space = (id, title, ...cards) => ({ id, title, layout: { state: { root: cards.length === 1 ? cards[0]
  : { cut: "x", kids: cards.map((node) => ({ node, size: 1 })) } } } });
const projects = [
  { id: "prj-one", title: "one", settings: {}, spaces: [
    space("spc-a", "스페이스 1", card("c1", { left: { set: "set-2" } }), card("c2", { right: { set: "set-2" }, top: { set: "set-3" } })),
    space("spc-b", "스페이스 2", card("c3", { left: { size: 200 } })),
  ] },
  { id: "prj-two", title: "two", settings: { sets: [] }, spaces: [space("spc-c", "스페이스 1", card("c4", { left: { set: "set-2" } }))] },
];

test("the cards that chose a set are counted per space of each project", () => {
  assert.deepEqual(cardChoices(projects, "set-2"), [
    { project: "prj-one", projectTitle: "one", space: "spc-a", spaceTitle: "스페이스 1", cards: 2 },
    { project: "prj-two", projectTitle: "two", space: "spc-c", spaceTitle: "스페이스 1", cards: 1 },
  ]);
  assert.deepEqual(cardChoices(projects, "set-9"), []);
});

test("a created set takes the smallest number that no set and no card choice uses", () => {
  const next = createSet([{ id: "set-1", title: "a", sections: [], layout: "list" }], projects);
  assert.equal(next.at(-1).id, "set-4");
});
