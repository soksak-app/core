// The shared cases of the close menu of a group card (docs/spec/cases/group-close-menu.json, docs/spec/groups.md#headers). The
// workbenches of mygo and gpuikit run the same file, so a case is one statement of the menu that the three workbenches meet. A case
// without owner is a group of the person (docs/spec/groups.md#owned-groups).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import * as groupCards from "../group-cards.js";

const cases = JSON.parse(readFileSync(new URL("../../../docs/spec/cases/group-close-menu.json", import.meta.url), "utf8")).cases;

for (const kase of cases) {
  // contract: group.close-menu.cases-give-the-menu
  test(`group close menu: ${kase.name}`, { timeout: 5000 }, () => {
    assert.equal(typeof groupCards.groupCloseMenu, "function", "group-cards.js exports groupCloseMenu");
    assert.deepEqual(groupCards.groupCloseMenu(kase.group, kase.fullscreen, kase.owner ?? null), kase.returns);
  });
}
