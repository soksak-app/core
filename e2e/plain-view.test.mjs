// The drawing of a view without plugin code, judged from the content frames that the view traces (plugin.probeplain.view.content_frame,
// mapped to the clock of diagnostics.clock), the steps of diagnostics.drag and the layout trace of diagnostics.layout.trace
// (docs/spec/plugin-processes.md, (v) and (viii)): during a drag of the right edge of its card the content frames follow one another
// within 40 ms (contentCadence), a final size that differs from the last size of the drag is drawn within 40 ms after the last step
// (contentConvergence), and after the card becomes 80 pt wider the view draws its new size within 100 ms of the first layout of that
// change that was sent (contentAfterChange of @soksak/window-check/layout-timing.mjs). The drag records nothing.
import assert from "node:assert/strict";
import test from "node:test";

import { APPS, open } from "@soksak/window-check/app.mjs";
import { processes } from "@soksak/window-check/platform/platform.mjs";
import { contentAfterChange, contentCadence, contentConvergence } from "@soksak/window-check/layout-timing.mjs";
import { fresh, rightSidebar } from "./fixture.mjs";
import { dragAndWiden, openPlainView } from "./benchmark/cases/plain-view.mjs";

const USAGE = { cpuSeconds: true, runnableSeconds: true, performanceCpuSeconds: true };

/**
 * The CPU use of the processes of this user over the drag and the card change, from the process table read before and after
 * (docs/spec/verification.md#process-table): the CPU time, the time of waiting for a CPU and the CPU time on the performance cores of
 * the host process, and the processes that used the most CPU time, so a drag whose content frames came late names the processes that
 * the system ran instead of the view.
 */
function usageOver(before, after, hostPid) {
  const earlier = new Map(before.filter((row) => row.cpuSeconds !== undefined).map((row) => [row.pid, row]));
  const used = [];
  for (const row of after) {
    const was = earlier.get(row.pid);
    if (!was || row.cpuSeconds === undefined) continue;
    // The runnable time holds the CPU time, so the time of waiting for a CPU is the runnable time without the CPU time.
    const cpu = row.cpuSeconds - was.cpuSeconds;
    used.push({ pid: row.pid, name: row.name, cpu, waited: row.runnableSeconds - was.runnableSeconds - cpu,
      performance: row.performanceCpuSeconds - was.performanceCpuSeconds });
  }
  const ms = (seconds) => Math.round(seconds * 1000);
  const host = used.find((row) => row.pid === hostPid);
  const top = used.filter((row) => row.pid !== hostPid).sort((a, b) => b.cpu - a.cpu).slice(0, 5);
  return `host process ${hostPid}: ${host ? `CPU ${ms(host.cpu)} ms, ${ms(host.performance)} ms of it on the performance cores, ` +
    `waited ${ms(host.waited)} ms for a CPU` : "not readable"}; all readable processes used ${ms(used.reduce((sum, row) => sum + row.cpu, 0))} ms ` +
    `and waited ${ms(used.reduce((sum, row) => sum + row.waited, 0))} ms; most CPU: ` +
    top.map((row) => `${row.name} ${row.pid} ${ms(row.cpu)} ms (waited ${ms(row.waited)} ms)`).join(", ");
}

for (const app of Object.values(APPS)) {
  test(`${app.name}: a view without plugin code draws within 40 ms during a drag and its new size within 100 ms of a card change`,
    { timeout: 120000 }, async (t) => {
      const s = await open(t, app);
      const opened = await openPlainView(s,
        () => fresh(s, { log: { frame: "trace" }, reads: ["plugin.probeplain.view.content_frame"], settings: rightSidebar() }));
      const before = processes(USAGE);
      const startedMs = performance.now();
      const traced = await dragAndWiden(t, s, opened);
      t.diagnostic(`${app.name}: over the drag and the card change (${Math.round(performance.now() - startedMs)} ms), ` +
        usageOver(before, processes(USAGE), s.client.endpoint.pid));
      const { dragged, began, changed } = traced.action;
      const [from, end] = [dragged.ticks[0], dragged.ticks.at(-1)];
      const cadence = contentCadence(traced.contentFrames, { from, to: end });
      // The frames of the card change, from the beginning of its first layout, are not frames of the drag: the view can draw the new
      // size before that layout is sent.
      const converged = contentConvergence(traced.contentFrames.filter(({ timeRange }) => began === null
        || timeRange.upperMs < began), { end });
      t.diagnostic(`${app.name}: content intervals ${JSON.stringify(cadence.intervals)} ms; final size ` +
        (converged.applicable ? `${converged.took} ms after the drag` : "equal to the last size of the drag"));
      assert.deepEqual([...cadence.failures, ...converged.failures], [], "the content frames of the drag");
      assert.ok(changed !== null, "the card size change sent no layout");
      const after = contentAfterChange(traced.contentFrames, { began, changedAt: changed });
      t.diagnostic(`${app.name}: the new size of the card ${after.took} ms after the first layout of the change`);
      assert.deepEqual(after.failures, [], "the content frames of the card size change");
    });
}
