// The page 동작 of the settings declares the groups, the rows and their descriptions that docs/spec/settings.md states, so a
// description that the spec does not state is not declared (docs/spec/settings.md#behavior).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const declared = () => JSON.parse(readFileSync(new URL("../workbench.json", import.meta.url), "utf8"));

test("the card group of the page 동작 declares no group description, because the spec states none for it", () => {
  const groups = declared().rows.groups.behavior;
  const card = groups.find((group) => group.id === "card");
  assert.ok(card, "the page 동작 has the group 카드");
  assert.equal(card.description, undefined, "the group 카드 has no description in the spec");
});
