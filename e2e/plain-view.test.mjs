// The drawing of a view without plugin code, judged from the content frames that the view traces (plugin.probeplain.view.content_frame,
// mapped to the clock of diagnostics.clock), the steps of diagnostics.drag and the layout trace of diagnostics.layout.trace
// (docs/spec/plugin-processes.md, (v) and (viii)): during a drag of the right edge of its card the content frames miss no more than
// single rendering updates of the page, at most one interval in eight and never two in a row (contentCadence), a final size that differs from the last size of the drag is drawn within three rendering periods after the last step
// (contentConvergence), and after the card becomes 80 pt wider the view draws its new size within three rendering periods of the first layout of that
// change that was sent (contentAfterChange of @soksak/window-check/layout-timing.mjs). The drag records nothing.
import assert from "node:assert/strict";
import test from "node:test";

import { APPS, open } from "@soksak/window-check/app.mjs";
import { currentEventOffsets, readEvents } from "@soksak/window-check/event-log.mjs";
import { countPerformanceCpuTime, processes } from "@soksak/window-check/platform/platform.mjs";
import { contentAfterChange, contentCadence, contentConvergence, halfSpeedStates, lateLinks, pageRenderingPeriod, periodAt } from "@soksak/window-check/layout-timing.mjs";
import { fresh, rightSidebar } from "./fixture.mjs";
import { dragAndWiden, openPlainView } from "./benchmark/cases/plain-view.mjs";

const USAGE = { cpuSeconds: true, runnableSeconds: true };

/**
 * The CPU use of the processes of this user over the drag and the card change, from the process table read before and after and the
 * count of the CPU time on the performance cores of the host process over them (docs/spec/verification.md#process-table): the CPU
 * time, the time of waiting for a CPU and the CPU time on the performance cores of the host process, and the processes that used the
 * most CPU time, so a drag whose content frames came late names the processes that the system ran instead of the view.
 */
function usageOver(before, after, hostPid, hostPerformance) {
  const earlier = new Map(before.filter((row) => row.cpuSeconds !== undefined).map((row) => [row.pid, row]));
  const used = [];
  for (const row of after) {
    const was = earlier.get(row.pid);
    if (!was || row.cpuSeconds === undefined) continue;
    // The runnable time holds the CPU time, so the time of waiting for a CPU is the runnable time without the CPU time.
    const cpu = row.cpuSeconds - was.cpuSeconds;
    used.push({ pid: row.pid, name: row.name, cpu, waited: row.runnableSeconds - was.runnableSeconds - cpu });
  }
  const ms = (seconds) => Math.round(seconds * 1000);
  const host = used.find((row) => row.pid === hostPid);
  const top = used.filter((row) => row.pid !== hostPid).sort((a, b) => b.cpu - a.cpu).slice(0, 5);
  return `host process ${hostPid}: ${host ? `CPU ${ms(host.cpu)} ms, ${ms(hostPerformance)} ms of it on the performance cores, ` +
    `waited ${ms(host.waited)} ms for a CPU` : "not readable"}; all readable processes used ${ms(used.reduce((sum, row) => sum + row.cpu, 0))} ms ` +
    `and waited ${ms(used.reduce((sum, row) => sum + row.waited, 0))} ms; most CPU: ` +
    top.map((row) => `${row.name} ${row.pid} ${ms(row.cpu)} ms (waited ${ms(row.waited)} ms)`).join(", ");
}

/**
 * The layout transactions of the drag whose window frame presented: for each, the milliseconds from the step before its beginning to
 * its beginning, and from its beginning to the presentation of the frame of the window, to the resize that the document of the view
 * observed and to the commit, which waits for the view, so a drag whose content frames came late tells which stage of which
 * transaction took the time. The resize of the document is mapped to the clock of the drag at the middle of the interval of its frame.
 */
function transactionStages(ticks, layouts, contentFrames) {
  const ms = (value) => (Number.isFinite(value) ? Math.round(value * 10) / 10 : null);
  const resizes = contentFrames.map(({ timeRange, frameTimeMs, resizeAtMs }) =>
    (timeRange.lowerMs + timeRange.upperMs) / 2 - (frameTimeMs - resizeAtMs));
  return layouts.filter(({ presented }) => presented > 0).map(({ begun, presented, committed }) => {
    const step = ticks.filter((tick) => tick <= begun).at(-1);
    const resized = resizes.find((time) => time >= begun) ?? NaN;
    return [ms(begun - step), ms(presented - begun), ms(resized - begun), ms(committed - begun)];
  });
}

/**
 * For each content interval of the drag longer than 1.5 rendering periods, the events of the drag clock from 1.5 periods before its
 * first frame up to its second frame, relative to the first frame: the steps (`step`), the beginnings, window presentations and
 * commits of the layout transactions (`begun`, `presented`, `committed`), the content frames (`content`, at the middle of their
 * interval) and the resizes that the document of the view observed for them (`resized`), so a missed rendering update tells which stage of the chain left its period without new content.
 */
function missedUpdates(ticks, layouts, contentFrames, { from, to, periods }) {
  const at = ({ timeRange }) => (timeRange.lowerMs + timeRange.upperMs) / 2;
  const during = contentFrames.filter(({ timeRange }) => timeRange.upperMs >= from && timeRange.lowerMs <= to);
  return during.slice(1).flatMap((frame, index) => {
    const period = periodAt(ticks, periods, frame.frameTimeMs);
    if (frame.frameTimeMs - during[index].frameTimeMs <= 1.5 * period) return [];
    const [start, end] = [at(during[index]), at(frame)];
    const events = [
      ...ticks.map((time) => ["step", time]),
      ...layouts.flatMap(({ begun, presented, committed }) => [["begun", begun], ["presented", presented], ["committed", committed]]),
      ...contentFrames.map((content) => ["content", at(content)]),
      ...contentFrames.map((content) => ["resized", at(content) - (content.frameTimeMs - content.resizeAtMs)]),
    ].filter(([, time]) => time > 0 && time >= start - 1.5 * period && time <= end).sort((a, b) => a[1] - b[1]);
    return [events.map(([name, time]) => `${name} ${Math.round((time - start) * 10) / 10}`).join(", ")];
  });
}

for (const app of Object.values(APPS)) {
  test(`${app.name}: a view without plugin code misses no two rendering updates in a row during a drag and draws its new size within three rendering periods of a card change`,
    { timeout: 120000 }, async (t) => {
      const s = await open(t, app);
      const opened = await openPlainView(s,
        () => fresh(s, { log: { frame: "trace", lifecycle: "info" }, reads: ["plugin.probeplain.view.content_frame", "native.main.turn", "host.frame.step",
          "native.window_server.modifications", "native.power.state", "native.window.occlusion"], settings: rightSidebar() }));
      const offsets = currentEventOffsets(app.configDir);
      // The occlusion of the window of the check before the drag; the records of the occlusion after it hold each change.
      const { occluded } = await s.get("host.window");
      assert.equal(typeof occluded, "boolean", "host.window reported no occlusion of the window of the check");
      const hostPid = s.client.endpoint.pid;
      const count = countPerformanceCpuTime([hostPid]);
      s.cleanup(() => count.close());
      const before = processes(USAGE);
      const startedMs = performance.now();
      const traced = await dragAndWiden(t, s, opened);
      t.diagnostic(`${app.name}: over the drag and the card change (${Math.round(performance.now() - startedMs)} ms), ` +
        usageOver(before, processes(USAGE), hostPid, count.read().get(hostPid)));
      const { dragged, began, changed } = traced.action;
      const [from, end] = [dragged.ticks[0], dragged.ticks.at(-1)];
      // Each step carries the refresh rate of the display of the window at that step, so each interval is judged by the rendering
      // period of its moment, also when the window changes display during the drag.
      const periods = dragged.rates.map(pageRenderingPeriod);
      const cadence = contentCadence(traced.contentFrames, { from, to: end, ticks: dragged.ticks, periods });
      // The frames of the card change, from the beginning of its first layout, are not frames of the drag: the view can draw the new
      // size before that layout is sent.
      const converged = contentConvergence(traced.contentFrames.filter(({ timeRange }) => began === null
        || timeRange.upperMs < began), { end, period: periodAt(dragged.ticks, periods, end) });
      t.diagnostic(`${app.name}: the transactions of the drag as [step to beginning, then from the beginning to the window frame, to ` +
        `the resize of the document and to the commit] ms: ${JSON.stringify(transactionStages(dragged.ticks, dragged.layouts, traced.contentFrames))}`);
      for (const missed of missedUpdates(dragged.ticks, dragged.layouts, traced.contentFrames,
        { from, to: end, periods })) {
        t.diagnostic(`${app.name}: a missed rendering update, in ms from the content frame before it: ${missed}`);
      }
      await s.flushLog();
      const turns = readEvents(app.configDir, offsets).events.filter((event) => event.event === "native.main.turn").map(({ fields }) =>
        ({ entry: Number(fields.entry_ns) / 1e6, ret: Number(fields.return_ns) / 1e6, capture: fields.capture }));
      // A host whose framework hands the callbacks of the main thread to a worker records each step; the count of the steps of the
      // drag by kind and callback, with their total time, names the work that the host runs on the main thread for each step.
      const steps = Object.entries(Object.groupBy(readEvents(app.configDir, offsets).events.filter(({ event, fields }) =>
        event === "host.frame.step" && Number(fields.entry_ns) / 1e6 >= from && Number(fields.entry_ns) / 1e6 <= end),
      ({ fields }) => `${fields.kind} ${fields.callback}`)).map(([name, records]) => [name, records.length,
        Number((records.reduce((sum, { fields }) => sum + Number(fields.return_ns) - Number(fields.entry_ns), 0) / 1e6).toFixed(2))])
        .sort((a, b) => b[1] - a[1]);
      if (steps.length > 0) {
        t.diagnostic(`${app.name}: the steps of the main thread over ${dragged.ticks.length} drag steps as [kind callback, count, ms]: ` +
          JSON.stringify(steps));
      }
      // Each late step and content interval names the link of the chain from the display refresh to the content frame that took its
      // time, so a failure tells where to look without another run.
      const resizes = traced.contentFrames.map(({ timeRange, frameTimeMs, resizeAtMs }) =>
        (timeRange.lowerMs + timeRange.upperMs) / 2 - (frameTimeMs - resizeAtMs)).sort((a, b) => a - b);
      // The half-speed inputs of WebKit: the window modification and power states of this boot of the host, which the native library
      // records at its start, at each change and when the policy of the check opened the class lifecycle, and the occlusion of the
      // windows after the read of the window of the check.
      const occlusions = readEvents(app.configDir, offsets).events.filter((event) => event.event === "native.window.occlusion");
      const states = readEvents(app.configDir, {}, s.eventBoot).events.filter((event) =>
        event.event === "native.window_server.modifications" || event.event === "native.power.state");
      const halfSpeed = [{ at: Number.NEGATIVE_INFINITY, input: "the window of the check occluded", on: occluded },
        ...halfSpeedStates([...states, ...occlusions])];
      const links = lateLinks({ ticks: dragged.ticks, periods, refreshes: dragged.refreshes, layouts: dragged.layouts, resizes,
        contentFrames: traced.contentFrames, turns, from, to: end, halfSpeed });
      for (const { late, at, link, detail } of links) t.diagnostic(`${app.name}: late ${late} at ${at} ms, link ${link}: ${detail}`);
      t.diagnostic(`${app.name}: content intervals ${JSON.stringify(cadence.intervals)} ms at ${JSON.stringify([...new Set(dragged.rates)])} Hz; final size ` +
        (converged.applicable ? `${converged.took} ms after the drag` : "equal to the last size of the drag"));
      assert.deepEqual([...cadence.failures, ...converged.failures], [], "the content frames of the drag");
      assert.ok(changed !== null, "the card size change sent no layout");
      // The card change has no steps: its period is that of the refresh rate of the display of the window, read after the change.
      const { refreshRate } = await s.get("host.window");
      const after = contentAfterChange(traced.contentFrames, { began, changedAt: changed, period: pageRenderingPeriod(refreshRate) });
      t.diagnostic(`${app.name}: the new size of the card ${after.took} ms after the first layout of the change at ${refreshRate} Hz`);
      assert.deepEqual(after.failures, [], "the content frames of the card size change");
    });
}
