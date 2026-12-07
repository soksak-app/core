// Checks the drag of the window by its title bar in the gpuikit application on macOS (docs/spec/native-host.md, `draggable`): a press
// of the primary button on the drag region of the title bar sends the page request of the drag to the host, which writes
// `host.window.drag` with its result, and a press on an element of the title bar, such as the soksak logo, sends none. The press is a
// synthetic press of `sok input`, whose buttons AppKit reports only while the press is delivered, so the host answers the request
// with `not-held` and the window does not move; the move itself is the work of AppKit, which only a press of a person starts.
// The other applications drag the window through their framework, which writes no such record, so for them the check requires that
// neither press sends a drag request.
import assert from "node:assert/strict";
import test from "node:test";

import { APPS, open } from "@soksak/window-check/app.mjs";
import { currentEventOffsets, readEventLines, untilEventLine } from "@soksak/window-check/event-log.mjs";
import { reading } from "@soksak/window-check/start.mjs";
import { fresh } from "./fixture.mjs";

const RECORDS = ["host.window.drag"];
const DRAG = /^info host host\.window\.drag: /;

/** The tools of the title bar after its project tabs; the first of them that the window shows bounds the drag region on the right. */
const TOOLS = ["core.chrome.left", "core.chrome.right", "core.chrome.top", "core.chrome.bottom", "core.chrome.notices"];

/** The point of the drag region: the middle of the title bar, a few points left of its first tool, where no tab or button lies. */
async function dragPoint(s) {
  const bar = await s.rect("core.chrome.bar");
  const lefts = [];
  for (const name of TOOLS) {
    const rect = await s.rect(name).catch(() => null);
    if (rect !== null && rect.width > 0) lefts.push(rect.x);
  }
  assert.ok(lefts.length > 0, `none of ${TOOLS.join(", ")} is shown in the title bar`);
  return { x: Math.min(...lefts) - 4, y: bar.y + bar.height / 2, bar };
}

for (const app of Object.values(APPS)) {
  // Only the page of gpuikit asks its host for the drag; the framework of the other applications drags the window itself.
  const asks = app.name === "gpuikit";
  const subject = asks
    ? "a press on the drag region of the title bar asks the host for a drag, and a press on the logo does not"
    : "a press on the drag region of the title bar and a press on the logo ask the host for no drag";
  test(`${app.name}: ${subject}`, { timeout: 120000 }, async (t) => {
    console.info(`START ${app.name}: window drag request`);
    const s = await open(t, app);
    await fresh(s, { log: { input: "info" }, reads: RECORDS });
    await s.presented();
    const offsets = currentEventOffsets(s.app.configDir);
    const wait = (predicate) => untilEventLine(s.app.configDir, offsets, predicate, { ...reading(app, RECORDS), ended: s.client.ended });

    // The workspace shows every tool of the title bar, so the point left of the first tool lies on the drag region. The press is
    // held until the host wrote its answer, so the request arrives while the press is open.
    assert.equal((await s.get("core.screen")).screen, "workspace", `${app.name}: the check starts on the workspace`);
    const { x, y, bar } = await dragPoint(s);
    await s.pointer(x, y, "move");
    await s.pointer(x, y, "down");
    const line = asks ? await wait((entry) => DRAG.test(entry)) : null;
    await s.pointer(x, y, "up");
    if (asks) {
      const fields = JSON.parse(line.replace(DRAG, ""));
      assert.deepEqual(fields, { webview: "main", result: "not-held" },
        `${app.name}: the drag request of a press at ${x},${y} of the title bar ${JSON.stringify(bar)} wrote ${line}`);
    }

    // A press on the logo, an element of the title bar, runs its command and sends no drag request: the page sends a request when
    // the press goes down, before the command of the logo runs, so the home that the command shows follows any such request, also a
    // request of the press on the drag region of an application whose framework drags the window.
    const logo = await s.rect("core.chrome.projects");
    const lx = logo.x + logo.width / 2;
    const ly = logo.y + logo.height / 2;
    await s.pointer(lx, ly, "move");
    await s.pointer(lx, ly, "down");
    await s.pointer(lx, ly, "up");
    await s.until("core.screen", (value) => value.screen === "home", `${app.name}: a press on core.chrome.projects did not show the project home`);
    const drags = readEventLines(s.app.configDir, offsets).lines.filter((entry) => DRAG.test(entry));
    assert.deepEqual(drags, asks ? [line] : [], `${app.name}: the drag requests after the offsets are ${JSON.stringify(drags)}`);
  });
}
