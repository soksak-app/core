// Rows of the view component kit lay out by the width of their box, in the WebKit of each host (docs/spec/plugins.md#view-component-kit,
// docs/spec/settings.md#rows). The fixture kitrow draws the same rows in boxes 280, 400 and 760 points wide and reports where their labels
// and values lie (e2e/fixtures/kit-row/kitrow/ui/rows.js): at 760 the value stands in the control column of 260 points at the end of the
// row, as in the settings tab; at 400 the label keeps its width and the value starts after it; at 280 the label stands above its value.
// At every width each label is drawn, no value reaches past its box, and the list of a Select opens under its box over what lies below.
// The Choices of each width keep their text and their Button whole, with the Button under the text below 320 points, and the field of several
// lines never scrolls.
import assert from "node:assert/strict";
import test from "node:test";

import { APPS, open } from "@soksak/window-check/app.mjs";
import { fresh } from "./fixture.mjs";
import { choiceFaults, layoutFaults } from "./kit-row-layout.mjs";

const PLUGIN = "kitrow";
const WINDOW = { width: 1200, height: 900 };

for (const app of Object.values(APPS))
  test(`${app.name}: rows of the kit lay out by the width of their box at 280, 400 and 760`, { timeout: 180000 }, async (t) => {
    const s = await open(t, app);
    await fresh(s);
    await s.run("host.window.resize", WINDOW);
    await s.until("host.window", (w) => w.content.width === WINDOW.width && w.content.height === WINDOW.height,
      `the window did not take ${WINDOW.width} by ${WINDOW.height}`);
    const { tab } = await s.run("core.layout.open", { card: "current", plugin: PLUGIN });
    const layout = await s.until("kitrow.layout", (value) => value !== null, "the kit rows reported no layout", { surface: tab });
    t.diagnostic(JSON.stringify(layout));
    const faults = [
      ...Object.entries(layout.rows).flatMap(([width, rows]) => layoutFaults(Number(width), rows, layout.selects[width])),
      ...Object.entries(layout.choices).flatMap(([width, part]) => choiceFaults(Number(width), part)),
    ];
    assert.deepEqual(faults, [], `${app.name} lays out the rows of the kit wrong`);
  });
