// Checks that a key press of a cmd row of packages/workbench/shortcuts.json runs the row's command on every host, as a person's keys do:
// cmd+o runs core.home.search.focus on the project home, and cmd+Backspace on the selected row of the project home runs
// core.home.confirm, which asks the person before it removes the project (docs/spec/exposure.md#keyboard-shortcuts).
import assert from "node:assert/strict";
import test from "node:test";

import { APPS, open } from "@soksak/window-check/app.mjs";
import { currentEventOffsets, readEvents, untilEventLine } from "@soksak/window-check/event-log.mjs";
import { fresh, reading } from "./fixture.mjs";

const REGISTRY_COMMAND = "workbench.command";

// Waits until the command is written to the event log after offsets, and counts its records (docs/spec/logging.md#entrances).
async function commandRuns(s, offsets, name) {
  await untilEventLine(s.app.configDir, offsets, (line) => line.includes(` ${REGISTRY_COMMAND}: `)
    && JSON.parse(line.slice(line.indexOf("{"))).name === name, { ...reading(s.app, [REGISTRY_COMMAND]), ended: s.client.ended });
  return readEvents(s.app.configDir, offsets).events
    .filter((event) => event.event === REGISTRY_COMMAND && event.fields?.name === name).length;
}

for (const app of Object.values(APPS)) {
  test(`${app.name}: cmd+o and cmd+Backspace run their shortcut rows on the project home`, { timeout: 120000 }, async (t) => {
    console.info(`START ${app.name}: cmd shortcut rows`);
    const s = await open(t, app);
    await fresh(s);
    await s.run("core.projects.browse");
    await s.until("core.home", (home) => home.rows.length > 0, "the project home shows no row");

    const focused = currentEventOffsets(s.app.configDir);
    await s.press("o", { modifiers: ["command"] });
    assert.ok(await commandRuns(s, focused, "core.home.search.focus") >= 1, `${app.name}: cmd+o did not run core.home.search.focus`);

    await s.press("ArrowDown");
    await s.until("core.home", (home) => home.rows.some((row) => row.selected), "no row of the project home is selected");
    const asked = currentEventOffsets(s.app.configDir);
    await s.press("Backspace", { modifiers: ["command"] });
    assert.ok(await commandRuns(s, asked, "core.home.confirm") >= 1, `${app.name}: cmd+Backspace did not run core.home.confirm`);
    await s.until("core.home", (home) => home.rows.some((row) => row.selected && row.confirming),
      `${app.name}: cmd+Backspace did not ask for the selected row`);
  });
}
