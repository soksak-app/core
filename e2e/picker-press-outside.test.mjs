// Checks that a press on the plane of the key window closes the open picker, as a person's press does. A press of a key window
// passes the application, so the host that closes the picker from a local monitor sees it; a press of the virtual key window passes
// -[NSApplication sendEvent:] as well (docs/spec/exposure.md#virtual-key-window), so the check presses the plane of a covered window
// of an application that is not active. A press on a view surface is outside the picker too: the view receives it, and the host
// passes it to the workbench as surface-pressed, which closes the picker.
import test from "node:test";

import { APPS, open } from "@soksak/window-check/app.mjs";
import { fresh } from "./fixture.mjs";
import { inputProbeTab } from "./input-probe.mjs";

for (const app of Object.values(APPS)) {
  test(`${app.name}: a press on the plane of the key window closes the add picker`, async (t) => {
    const s = await open(t, app);
    await fresh(s);
    const grid = await s.get("core.grid");
    const card = grid.cards.find((item) => item.pane === 0);
    await s.run("core.card.menu", { card: card.id, menu: "add" });
    await s.until("core.picker", (picker) => picker.open, "the add picker did not open");
    // The picker hangs from the head of the card, so the bottom of the card is outside it.
    const x = grid.plane.x + card.x + card.w / 2;
    const y = grid.plane.y + card.y + card.h - 24;
    await s.pointer(x, y, "move", { activate: true });
    await s.until("host.window", (state) => state.virtualKey, "the window did not become the virtual key window");
    await s.pointer(x, y, "down");
    await s.pointer(x, y, "up");
    await s.until("core.picker", (picker) => !picker.open, "a press on the plane did not close the add picker");
  });

  test(`${app.name}: a press on a view surface closes the add picker`, async (t) => {
    const s = await open(t, app);
    await fresh(s);
    const { card } = await inputProbeTab(s);
    await s.presented();
    // The picker hangs from the end of the head of the card, so the start of the bottom of the body, where the view stands, is outside it.
    const grid = await s.get("core.grid");
    const held = grid.cards.find((item) => item.id === card);
    const point = { x: grid.plane.x + held.x + 48, y: grid.plane.y + held.y + held.h - 96 };
    await s.run("core.card.menu", { card, menu: "add" });
    await s.until("core.picker", (picker) => picker.open, "the add picker did not open");
    // The point belongs to the view, not to the workbench, so the press reaches the view and not the plane.
    const owner = await s.run("host.hit", point);
    t.diagnostic(`the point ${point.x},${point.y} belongs to ${JSON.stringify(owner)}`);
    if (owner.kind === "workbench") throw new Error(`the point ${point.x},${point.y} of the view belongs to the workbench`);
    await s.pointer(point.x, point.y, "down");
    await s.pointer(point.x, point.y, "up");
    await s.until("core.picker", (picker) => !picker.open, "a press on the view surface did not close the add picker");
  });

  // A view of a window that is not the key window takes a press without the keyboard leaving the picker, so only the press that the
  // host passes as surface-pressed can close the picker there. A second window takes the key from the first, whose view is pressed.
  test(`${app.name}: a press on a view surface of a window that is not the key window closes the add picker`, { timeout: 90000 }, async (t) => {
    const s = await open(t, app);
    await fresh(s);
    const { card } = await inputProbeTab(s);
    await s.presented();
    await s.run("core.window.new");
    const two = await s.windows(2, "the second window was not created");
    const other = s.on(two.find((item) => item.window !== s.window).window);
    await s.until("host.window", (state) => !state.key && !state.virtualKey, "the first window stayed the key window");
    const grid = await s.get("core.grid");
    const held = grid.cards.find((item) => item.id === card);
    const point = { x: grid.plane.x + held.x + 48, y: grid.plane.y + held.y + held.h - 96 };
    await s.run("core.card.menu", { card, menu: "add" });
    await s.until("core.picker", (picker) => picker.open, "the add picker did not open");
    const owner = await s.run("host.hit", point);
    if (owner.kind === "workbench") throw new Error(`the point ${point.x},${point.y} of the view belongs to the workbench`);
    await s.pointer(point.x, point.y, "down");
    await s.pointer(point.x, point.y, "up");
    await s.until("host.window", (state) => !state.key, "the press made the first window the key window");
    await s.until("core.picker", (picker) => !picker.open, "a press on the view surface of a window that is not the key window did not close the add picker");
    await other.close();
    await s.windows(1, "the second window did not close");
  });
}
