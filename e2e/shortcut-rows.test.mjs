// Checks that a key press of a cmd row of packages/workbench/shortcuts.json runs the row's command on every host, as a person's keys do:
// cmd+o runs core.home.search.focus on the project home, and cmd+Backspace on the selected row of the project home runs
// core.home.confirm, which asks the person before it removes the project (docs/spec/exposure.md#keyboard-shortcuts).
import assert from "node:assert/strict";
import test from "node:test";

import { APPS, open } from "@soksak/window-check/app.mjs";
import { currentEventOffsets, readEvents, untilEventLine } from "@soksak/window-check/event-log.mjs";
import { EVERY_LEVEL } from "@soksak/window-check/log-policy.mjs";
import { fresh, reading } from "./fixture.mjs";

const REGISTRY_COMMAND = "workbench.command";
// The command records are below error, which the default log policy does not store, so each test declares the policy that stores them
// and reads them (docs/spec/logging.md#policy).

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
    await fresh(s, { log: EVERY_LEVEL, reads: [REGISTRY_COMMAND] });
    await s.run("core.projects.browse");
    await s.until("core.home", (home) => home.rows.length > 0, "the project home shows no row");

    const focused = currentEventOffsets(s.app.configDir);
    await s.press("o", { modifiers: ["command"] });
    assert.ok(await commandRuns(s, focused, "core.home.search.focus") >= 1, `${app.name}: cmd+o did not run core.home.search.focus`);

    await s.press("ArrowDown");
    // core.home names the selected project by its id, and rows are the project ids in the order shown.
    await s.until("core.home", (home) => home.selected !== null && home.rows.includes(home.selected), "no row of the project home is selected");
    const asked = currentEventOffsets(s.app.configDir);
    await s.press("Backspace", { modifiers: ["command"] });
    assert.ok(await commandRuns(s, asked, "core.home.confirm") >= 1, `${app.name}: cmd+Backspace did not run core.home.confirm`);
    // A row in its confirm state draws its cancel and remove buttons, the element core.home.confirm.
    await s.presented();
    const confirm = await s.rect("core.home.confirm", 0);
    assert.ok(confirm.width > 0 && confirm.height > 0, `${app.name}: cmd+Backspace did not ask for the selected row`);
  });
}

// The shortcut table has no row for cmd+shift+o (packages/workbench/shortcuts.json), so a press of it runs no command. The press is ordered
// before a press of cmd+o, whose row runs once, so every command that the press ran is in the log between the two offsets.
for (const app of Object.values(APPS)) {
  test(`${app.name}: cmd+shift+o runs no shortcut row on the project home`, { timeout: 120000 }, async (t) => {
    console.info(`START ${app.name}: cmd+shift+o runs no row`);
    const s = await open(t, app);
    await fresh(s, { log: EVERY_LEVEL, reads: [REGISTRY_COMMAND] });
    const opened = currentEventOffsets(s.app.configDir);
    await s.run("core.projects.browse");
    await s.until("core.home", (home) => home.rows.length > 0, "the project home shows no row");
    // The record of core.projects.browse can be written after its reply, so the offsets of the presses are read after that record.
    await commandRuns(s, opened, "core.projects.browse");

    const from = currentEventOffsets(s.app.configDir);
    await s.press("o", { modifiers: ["command", "shift"] });
    await s.press("o", { modifiers: ["command"] });
    assert.ok(await commandRuns(s, from, "core.home.search.focus") >= 1, `${app.name}: cmd+o did not run core.home.search.focus after cmd+shift+o`);
    const ran = readEvents(s.app.configDir, from).events.filter((event) => event.event === REGISTRY_COMMAND).map((event) => event.fields?.name);
    assert.deepEqual(ran, ["core.home.search.focus"], `${app.name}: cmd+shift+o ran a command that the shortcut table does not state`);
  });
}
