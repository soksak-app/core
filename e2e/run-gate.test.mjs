// The end gate of every window check (packages/window-check/run-gate.mjs) on the running applications: a check that leaves an error
// notice, which the workbench also writes as a record of level error (docs/spec/notifications.md#notices), passes only while it
// declares both with the reason. A check that left them undeclared failed the gate with the record and the notice listed.
import test from "node:test";

import { APPS, open } from "@soksak/window-check/app.mjs";
import { START_PLUGIN } from "./fixture.mjs";

for (const app of Object.values(APPS)) {
  test(`${app.name}: the end gate holds a check to the records and the notices that it declares`, { timeout: 300000 }, async (t) => {
    const s = await open(t, app);
    s.expectRecords([{ event: "workbench.record.error", match: /plugin layoutprobe: a notice that the check declares/,
      reason: "the workbench writes the error notice that the probe adds as a record of level error" }]);
    s.expectNotices([{ kind: "error", match: /^error gate probe: a notice that the check declares$/,
      reason: "the probe adds an error notice of the plugin of the start tab" }]);
    s.showsAtEnd("the error toast `gate probe` under the bell");
    const id = await s.run("core.notices.add", { plugin: START_PLUGIN, kind: "error", title: "gate probe", text: "a notice that the check declares" });
    await s.until("core.notices", (value) => value.entries.some((entry) => entry.id === id), "the probe notice is not listed");
  });
}
