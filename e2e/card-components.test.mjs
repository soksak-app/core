// Checks that the cards and group cards of the grid stand at the same places on every host. Each card and each group card is the element
// core.card, drawn by its component (docs/spec/groups.md#drawing), and the chrome metrics of packages/workbench/workbench.json give the
// design geometry that every host draws, so the places of one card are the same on every host within the design tolerance.
import assert from "node:assert/strict";
import test from "node:test";

import { APPS, open } from "@soksak/window-check/app.mjs";
import { DESIGN_TOLERANCE, designDifferences } from "@soksak/window-check/design-rects.mjs";
import { fresh } from "./fixture.mjs";

test("the cards and group cards stand at the same places on every host", { timeout: 300000 }, async (t) => {
  const readings = {};
  for (const app of Object.values(APPS)) {
    console.info(`START ${app.name}: card places`);
    const s = await open(t, app);
    await fresh(s);
    await s.presented();
    const { cards } = await s.get("core.grid");
    assert.ok(cards.length > 0, `${app.name}: the grid shows no card`);
    const places = [];
    for (let index = 0; index < cards.length; index += 1) {
      places.push(await s.rect("core.card", index));
    }
    readings[app.name] = { start: { "core.card": places } };
  }
  const differences = designDifferences(readings, DESIGN_TOLERANCE);
  assert.deepEqual(differences, [], `card places differ between hosts (tolerance ${DESIGN_TOLERANCE} points):\n${differences.join("\n")}`);
});
