// A plugin view watches files through runtime.files.watch (checklist F1871-6, docs/spec/native-surfaces.md#file-watches). The view of
// the fixture plugin (e2e/fixtures/files-probe/probe) watches a file of the project and a path that does not exist yet; a write of the
// file and the creation of the missing path each give the view the event files.changed of its watch, which the view counts and shows;
// the stop of a watch ends its events, and the close of the tab ends the watch that it still holds. The check passes only when the
// application writes no error and no warning record other than the specified end record of the closed view and core.notices lists no entry while it runs, and it keeps a still of the window
// at each state of the view.
import assert from "node:assert/strict";
import { copyFileSync, mkdirSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { isAbsolute, join } from "node:path";
import test from "node:test";

import { APPS, open } from "@soksak/window-check/app.mjs";
import { currentEventOffsets, eventLine, readEvents } from "@soksak/window-check/event-log.mjs";
import { fresh } from "./fixture.mjs";
import { readStillCapture } from "./still-capture.mjs";

const PROBE = "probefiles";
const READY = "probefiles.ready";
const CHANGES = "probefiles.changes";

/** Keeps the still of the window for the state under SOKSAK_RUN_FOLDER, out of the cleanup of the session, and returns its path. */
async function keepStill(s, t, state) {
  const { path: source } = await readStillCapture(s, t);
  const runFolder = process.env.SOKSAK_RUN_FOLDER;
  if (typeof runFolder !== "string" || !isAbsolute(runFolder)) throw new Error("SOKSAK_RUN_FOLDER must name an absolute folder for the stills");
  const folder = join(runFolder, "files-watch", s.app.name);
  mkdirSync(folder, { recursive: true });
  const path = join(folder, `${state}.png`);
  copyFileSync(source, path);
  t.diagnostic(`files watch ${s.app.name} ${state}: ${path}`);
  return path;
}

/**
 * Reports the error and warning records that the application wrote since `from` and the entries of core.notices at the end of a
 * step, and returns the new positions of the logs, so the report of the check names what each step wrote.
 */
async function stepRecords(s, t, step, from) {
  const { events, offsets } = readEvents(s.app.configDir, from);
  const lines = events.filter((event) => event.level === "error" || event.level === "warn").map(eventLine);
  t.diagnostic(`files watch ${s.app.name} ${step} records: ${JSON.stringify(lines)}`);
  t.diagnostic(`files watch ${s.app.name} ${step} notices: ${JSON.stringify((await s.get("core.notices")).entries)}`);
  return offsets;
}

/** Fails when core.notices lists an entry: the check runs without a notice. */
async function noNotices(s) {
  assert.deepEqual((await s.get("core.notices")).entries, [], "core.notices lists an entry during the check");
}

for (const app of Object.values(APPS)) {
  test(`${app.name}: a plugin view watches a project file and a missing path, receives files.changed of each watch, and a stop and the close of the tab end the watches`, { timeout: 300000 }, async (t) => {
    const s = await open(t, app);
    await fresh(s);
    const offsets = currentEventOffsets(app.configDir);
    let step = offsets;
    await noNotices(s);
    const root = realpathSync((await s.get("core.project")).root);
    const folder = join(root, `files-watch-check-${process.pid}`);
    mkdirSync(folder);
    s.cleanup(() => rmSync(folder, { recursive: true, force: true }));
    const file = join(folder, "notes.md");
    writeFileSync(file, "a");
    const missing = join(folder, "later", "notes.md");

    const card = (await s.get("core.grid")).cards.find((item) => item.pane !== null);
    const { tab } = await s.run("core.card.add-tab", { card: card.id, plugin: PROBE });
    let shown = true;
    s.cleanup(() => (shown ? s.run("core.tab.close", { tab }) : undefined));
    await s.until("core.surfaces", (list) => list.some((x) => x.surface === tab), `probe surface ${tab} did not register`);
    await s.until(READY, (value) => value === true, "the probe view did not register its commands", { surface: tab });

    s.step("watch a project file and a missing path");
    const fileWatch = await s.run("probefiles.watch", { paths: [file] }, tab);
    const missingWatch = await s.run("probefiles.watch", { paths: [missing] }, tab);
    assert.ok(Number.isInteger(fileWatch.watch) && fileWatch.watch > 0, `the watch of the file answered ${JSON.stringify(fileWatch)}`);
    assert.ok(Number.isInteger(missingWatch.watch) && missingWatch.watch > 0, `the watch of the missing path answered ${JSON.stringify(missingWatch)}`);
    assert.notEqual(fileWatch.watch, missingWatch.watch, "two watches of other paths answered one watch");
    const a = String(fileWatch.watch);
    const b = String(missingWatch.watch);
    assert.deepEqual(await s.get(CHANGES, tab), { [a]: 0, [b]: 0 });
    await noNotices(s);
    await keepStill(s, t, "1-watching");
    step = await stepRecords(s, t, "1-watching", step);

    s.step("change the file and create the missing path");
    writeFileSync(file, "b");
    await s.until(CHANGES, (value) => value?.[a] >= 1, "the view received no files.changed of the watch of the file", { surface: tab });
    mkdirSync(join(folder, "later"));
    writeFileSync(missing, "a");
    await s.until(CHANGES, (value) => value?.[b] >= 1, "the view received no files.changed of the watch of the missing path", { surface: tab });
    await noNotices(s);
    await keepStill(s, t, "2-changed");
    step = await stepRecords(s, t, "2-changed", step);

    s.step("stop the watch of the file");
    assert.deepEqual(await s.run("probefiles.stop", { watch: fileWatch.watch }, tab), { stopped: 1 });
    const kept = (await s.get(CHANGES, tab))[b];
    // The stop released the watch of the file in the host; a write of that file and of the missing path then counts only for the watch
    // of the missing path, and the judgment of the records below holds any error of an event of the released watch.
    writeFileSync(file, "c");
    writeFileSync(missing, "b");
    await s.until(CHANGES, (value) => value?.[b] > kept, "the watch of the missing path stopped with the other watch", { surface: tab });
    assert.deepEqual(Object.keys(await s.get(CHANGES, tab)), [b], "the view holds a watch other than the watch of the missing path");
    await noNotices(s);
    await keepStill(s, t, "3-stopped");
    step = await stepRecords(s, t, "3-stopped", step);

    s.step("close the tab that holds a watch");
    await s.run("core.tab.close", { tab });
    shown = false;
    await s.until("core.surfaces", (list) => !list.some((x) => x.surface === tab), `probe surface ${tab} did not end`);
    // A change after the close names a watch of an ended view, which the host has closed: the judgment of the records below holds
    // any error of a post to it.
    writeFileSync(missing, "c");
    await keepStill(s, t, "4-closed");
    step = await stepRecords(s, t, "4-closed", step);

    s.step("judge the records and the notices of the check");
    const { events } = readEvents(app.configDir, offsets);
    // The close of a view tab writes host.view.killed at warn for its view, as the logging specification states
    // (docs/spec/logging.md, host-contract case host.view.killed.is-written-on-every-end); that one record of the closed probe is the
    // only warning that the check expects.
    const closed = (event) => event.event === "host.view.killed" && event.fields?.surface === tab && event.fields?.caller === "surface-removed";
    assert.equal(events.filter(closed).length, 1, "the close of the probe tab did not write its one host.view.killed");
    const problems = events.filter((event) => (event.level === "error" || event.level === "warn") && !closed(event)).map(eventLine);
    assert.deepEqual(problems, [], "the application wrote an error or a warning record during the check");
    await noNotices(s);
  });
}
