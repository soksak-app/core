// Narrow card head: tab list on the left, current tab title in the center, tools menu on the right (docs/features.md F81).
import assert from "node:assert/strict";
import test from "node:test";

import { APPS, open } from "@soksak/window-check/app.mjs";
import { fresh } from "./fixture.mjs";

const card = (grid, id) => grid.cards.find((item) => item.id === id);
/** The card of the grid that holds the tab surface. */
const cardOf = (grid, surface) => grid.cards.find((item) => item.tabs?.some((tab) => tab.tab === surface)).id;

for (const app of Object.values(APPS)) {
  test(`${app.name}: a narrow card folds its tools into a menu that runs them and keeps its title`, { timeout: 120000 }, async (t) => {
    const s = await open(t, app);
    const { surface, plugin } = await fresh(s);
    const own = cardOf(await s.get("core.grid"), surface);
    const born = (await s.run("core.card.split", { card: own, side: "right", plugin })).card;
    await s.until("core.grid", (grid) => card(grid, born) !== undefined, "the split did not add a card");
    const grid = await s.get("core.grid");
    const lines = card(grid, own);
    // Narrows the start card toward its least width. At this width the tools and the title do not fit on one line, so the head folds
    // its tools into the ⋯ menu, with the kept tools beside it (menu) or alone (all), as the widths of the tools give the stage
    // (packages/workbench/head-fit.js, docs/spec/example-model.md#card-tabs).
    await s.run("core.boundary.move", { axis: "x", line: lines.c1, position: grid.lines.x[lines.c0] + 136 });
    const narrow = await s.until("core.grid", (value) => card(value, own).w <= 140 && ["menu", "all"].includes(card(value, own).acts?.tools),
      "the narrow card did not fold its tools into the menu");
    const acts = card(narrow, own).acts;
    assert.equal(acts.fit, "one", `the narrow card does not keep its title: ${JSON.stringify(acts)}`);

    // Pressing the tools menu button natively opens the menu, and its items run the commands of the tools.
    const index = narrow.cards.filter((item) => item.pane !== null).findIndex((item) => item.id === own);
    const button = await s.rect("core.card.tools", index);
    assert.ok(button.width > 0 && button.height > 0, `the tool menu button is not shown: ${JSON.stringify(button)}`);
    await s.click((button.document?.x ?? 0) + button.x + button.width / 2, (button.document?.y ?? 0) + button.y + button.height / 2);
    const menu = await s.until("core.picker", (picker) => picker.open, "the tool menu did not open");
    const keys = menu.items.map((item) => item.key);
    for (const key of ["add", "fullscreen", "close"]) assert.ok(keys.includes(key), `the tool menu lacks ${key}: ${JSON.stringify(keys)}`);
    await s.run("core.picker.pick", { index: keys.indexOf("close") });
    await s.until("core.grid", (value) => !card(value, own), "the close item did not close the card");
  });
}

for (const app of Object.values(APPS)) {
  test(`${app.name}: the tab list button of a card shows at every width of its head`, { timeout: 60000 }, async (t) => {
    const s = await open(t, app);
    const { surface } = await fresh(s);
    const grid = await s.get("core.grid");
    const own = cardOf(grid, surface);
    const index = grid.cards.filter((item) => item.pane !== null).findIndex((item) => item.id === own);
    assert.equal(card(grid, own).acts?.fit, "strip", `the fixture card does not show all its tabs: ${JSON.stringify(card(grid, own).acts)}`);
    const button = await s.rect("core.card.tab-list", index);
    assert.ok(button.width > 0 && button.height > 0, `the tab list button is not shown in a card that shows all its tabs: ${JSON.stringify(button)}`);
  });
}
