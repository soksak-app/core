// A stall dump records the state of a host and leaves it running (docs/spec/endpoint.md): each host answers
// diagnostics.stall.dump, stores the settle state of its layout transactions as host.stall.settle, and answers the next request.
import assert from "node:assert/strict";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { APPS, open } from "@soksak/window-check/app.mjs";
import { currentEventOffsets, untilEventLine } from "@soksak/window-check/event-log.mjs";
import { fresh, reading } from "./fixture.mjs";

for (const app of Object.values(APPS))
  test(`${app.name}: a stall dump stores the settle state and leaves the host running`, { timeout: 90000 }, async (t) => {
    const s = await open(t, app);
    await fresh(s);
    const folder = mkdtempSync(join(app.configDir, "stall-dump-"));
    s.cleanup(() => rmSync(folder, { recursive: true, force: true }));
    const path = join(folder, "stall.txt");
    writeFileSync(path, "the sample of the check\n");
    // The dump and its settle state pass every gate at warn (docs/spec/logging.md), and this check asks for the dump itself.
    const asked = new RegExp(path.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"));
    s.expectRecords([
      { event: "host.stall.dump", match: asked, reason: "the check asks for the stall dump" },
      { event: "host.stall.settle", match: asked, reason: "the check asks for the stall dump" },
    ]);
    const offsets = currentEventOffsets(app.configDir);
    const reply = await s.request("diagnostics.stall.dump", { path });
    assert.equal(typeof reply.seq, "number", `${app.name} answers the stall dump with the position of its event: ${JSON.stringify(reply)}`);
    // The settle state follows the reply as its own event; a host that reads it off its UI thread ends before it stores the event.
    const settle = await untilEventLine(app.configDir, offsets, (line) => line.includes("host.stall.settle") && line.includes(path),
      { ...reading(app, ["host.stall.settle"]), ended: s.client.ended });
    assert.doesNotMatch(settle, /not implemented/, `${app.name} reads no settle state: ${settle}`);
    const window = await s.get("host.window");
    assert.equal(typeof window.active, "boolean", `${app.name} answers a status after the stall dump: ${JSON.stringify(window)}`);
  });
