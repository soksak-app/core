// The close of a view tab whose view has a native document region writes no error and no warning record other than the specified end
// record of the closed view (checklist F1896). Each round opens a layout probe tab (e2e/fixtures/layout-probe/layoutprobe), whose view
// attaches the document region `page`, waits until the document reports, and closes the tab. The check passes only when the application
// writes no error and no warning record other than one host.view.killed of each closed view and core.notices lists no entry, and it
// keeps a still of the window with the open tab and after its close.
import assert from "node:assert/strict";
import { copyFileSync, mkdirSync } from "node:fs";
import { isAbsolute, join } from "node:path";
import test from "node:test";

import { APPS, open } from "@soksak/window-check/app.mjs";
import { currentEventOffsets, eventLine, readEvents } from "@soksak/window-check/event-log.mjs";
import { fresh, START_ENTRIES, START_PLUGIN } from "./fixture.mjs";
import { readStillCapture } from "./still-capture.mjs";

// The rounds of each application: the end of the listeners of a closed view races the last events of its surface, so one close may
// pass by chance where several do not.
const ROUNDS = 6;

/** Keeps the still of the window for the state under SOKSAK_RUN_FOLDER, out of the cleanup of the session, and returns its path. */
async function keepStill(s, t, state) {
  const { path: source } = await readStillCapture(s, t);
  const runFolder = process.env.SOKSAK_RUN_FOLDER;
  if (typeof runFolder !== "string" || !isAbsolute(runFolder)) throw new Error("SOKSAK_RUN_FOLDER must name an absolute folder for the stills");
  const folder = join(runFolder, "view-tab-close", s.app.name);
  mkdirSync(folder, { recursive: true });
  const path = join(folder, `${state}.png`);
  copyFileSync(source, path);
  t.diagnostic(`view tab close ${s.app.name} ${state}: ${path}`);
  return path;
}

/** Fails when core.notices lists an entry: the check runs without a notice. */
async function noNotices(s) {
  assert.deepEqual((await s.get("core.notices")).entries, [], "core.notices lists an entry during the check");
}

for (const app of Object.values(APPS)) {
  test(`${app.name}: the close of a view tab with a native document region writes no error and no warning other than the end of its view`, { timeout: 300000 }, async (t) => {
    const s = await open(t, app);
    await fresh(s);
    const offsets = currentEventOffsets(app.configDir);
    await noNotices(s);
    const card = (await s.get("core.grid")).cards.find((item) => item.pane !== null);
    const closed = [];
    for (let round = 1; round <= ROUNDS; round++) {
      s.step(`round ${round}: open a layout probe tab and close it`);
      const { tab } = await s.run("core.card.add-tab", { card: card.id, plugin: START_PLUGIN });
      let shown = true;
      s.cleanup(() => (shown ? s.run("core.tab.close", { tab }) : undefined));
      await s.until("core.surfaces", (list) => list.some((x) => x.surface === tab && START_ENTRIES.every((entry) => x.exposes.includes(entry))),
        `layout probe surface ${tab} did not register`);
      await s.until("layoutprobe.document", (value) => value?.reported === true, `the document region of ${tab} did not report`, { surface: tab });
      if (round === 1) await keepStill(s, t, "1-open");
      await s.run("core.tab.close", { tab });
      shown = false;
      closed.push(tab);
      await s.until("core.surfaces", (list) => !list.some((x) => x.surface === tab), `layout probe surface ${tab} did not end`);
    }
    await keepStill(s, t, "2-closed");

    s.step("judge the records and the notices of the check");
    // The page writes its console records in batches; the flush writes the records of the closes before they are read.
    await s.flushLog();
    const { events } = readEvents(app.configDir, offsets);
    // The close of a view tab writes host.view.killed at warn for its view, as the logging specification states (docs/spec/logging.md,
    // host-contract case host.view.killed.is-written-on-every-end); one such record of each closed tab is the only warning that the
    // check expects.
    const ended = (event) => event.event === "host.view.killed" && closed.includes(event.fields?.surface) && event.fields?.caller === "surface-removed";
    for (const tab of closed) {
      assert.equal(events.filter((event) => ended(event) && event.fields.surface === tab).length, 1, `the close of ${tab} did not write its one host.view.killed`);
    }
    const problems = events.filter((event) => (event.level === "error" || event.level === "warn") && !ended(event)).map(eventLine);
    t.diagnostic(`view tab close ${app.name} records: ${JSON.stringify(problems)}`);
    assert.deepEqual(problems, [], "the application wrote an error or a warning record during the check");
    await noNotices(s);
  });
}
