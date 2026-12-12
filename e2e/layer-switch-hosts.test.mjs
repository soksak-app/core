// Exercises a layer through real application sessions on all four hosts, then compares the normalized state after each operation.
// Surface ids, tabs and cards are replaced by roles so only host behavior, not generated identifiers, affects the comparison (F2169).
import assert from "node:assert/strict";
import test from "node:test";
import { isDeepStrictEqual } from "node:util";

import { APPS, open, requiresAll } from "@soksak/window-check/app.mjs";
import { fresh } from "./fixture.mjs";

const DEFAULT_FRAME = { x: 80, y: 80, width: 640, height: 420 };
const NEW_FRAME = { x: 130, y: 110, width: 720, height: 460 };

const cardOf = (grid, id) => grid.cards.find((card) => card.id === id);
const tabOf = (grid, id) => grid.cards.flatMap((card) => card.tabs).find((tab) => tab.tab === id)
  ?? grid.layers?.find((tab) => tab.tab === id);

/** Runs the layer round trip in one real application and returns states with generated ids replaced by roles. */
async function layerSwitch(s) {
  const { surface: initialTab } = await fresh(s);
  const initialGrid = await s.get("core.grid");
  const homeCard = initialGrid.cards.find((card) => card.tabs.some((tab) => tab.tab === initialTab))?.id;
  assert.ok(homeCard, `the fresh tab ${initialTab} has no content card`);
  assert.equal(cardOf(initialGrid, homeCard).tabs.length, 1, "the fresh layout card must start with one tab");

  const added = await s.run("core.card.add-tab", { card: homeCard, plugin: "layoutprobe" });
  const layeredTab = added.tab;
  s.cleanup(() => s.run("core.tab.close", { tab: layeredTab }));
  await s.until("core.grid", (grid) => cardOf(grid, homeCard)?.tabs.length === 2,
    `the card ${homeCard} did not contain two tabs`);
  await s.until("core.surfaces", (surfaces) => surfaces.some((item) => item.surface === layeredTab
    && item.visible && item.status?.phase === "ready"), `the layer candidate ${layeredTab} did not become ready`);
  await s.registered(layeredTab, ["status layoutprobe.view", "status layoutprobe.document"]);
  await s.until("layoutprobe.document", (document) => document?.reported === true,
    `the document of ${layeredTab} did not report`, { surface: layeredTab });

  const roles = new Map([[initialTab, "other"], [layeredTab, "layer"], [homeCard, "home"]]);
  const role = (id) => roles.get(id) ?? id;
  const states = [];
  const remember = (name, value) => states.push({ name, value });
  const layerState = async () => (await s.get("core.layers")).map((layer) => ({ tab: role(layer.tab), plugin: layer.plugin,
    frame: layer.frame, shown: layer.shown, home: layer.home === null ? null : role(layer.home) }));
  const cardState = async (id = homeCard) => {
    const card = cardOf(await s.get("core.grid"), id);
    assert.ok(card, `the card ${id} disappeared`);
    return { card: role(card.id), active: role(card.active), tabs: card.tabs.map((tab) => ({ tab: role(tab.tab), active: tab.active,
      layer: tab.layer, visible: tab.visible })) };
  };
  const initialView = await s.get("layoutprobe.view", layeredTab);
  assert.equal(initialView.surface, layeredTab, "the layout probe must report its own surface id");
  const instanceTitle = "layer-switch-view-instance";
  await s.run("layoutprobe.title", { text: instanceTitle }, layeredTab);
  await s.until("layoutprobe.view", (view) => view?.title === instanceTitle,
    `the layout probe of ${layeredTab} did not record its instance marker`, { surface: layeredTab });
  const surfaceState = async () => {
    const view = await s.get("layoutprobe.view", layeredTab);
    return { surface: role(view.surface), title: view.title };
  };

  const beforeSurface = await surfaceState();
  assert.deepEqual(beforeSurface, { surface: "layer", title: instanceTitle });
  assert.equal((await tabOf(await s.get("core.grid"), layeredTab))?.active, true, "the candidate must start active");

  await s.run("core.layer.place", { tab: layeredTab });
  await s.until("core.layers", (layers) => layers.some((layer) => layer.tab === layeredTab && layer.shown),
    "core.layer.place did not show the tab as a layer");
  let grid = await s.get("core.grid");
  let card = cardOf(grid, homeCard);
  let placed = (await s.get("core.layers")).find((layer) => layer.tab === layeredTab);
  assert.deepEqual(placed.frame, DEFAULT_FRAME, "placing without a frame uses the default frame");
  assert.equal(placed.home, homeCard, "the layer keeps its home card");
  assert.deepEqual({ tab: role(card.tabs.find((tab) => tab.tab === layeredTab)?.tab), active: card.tabs.find((tab) => tab.tab === layeredTab)?.active,
    layer: card.tabs.find((tab) => tab.tab === layeredTab)?.layer, visible: card.tabs.find((tab) => tab.tab === layeredTab)?.visible },
    { tab: "layer", active: false, layer: true, visible: true }, "the home card lists the shown layer as inactive and visible");
  assert.equal(card.active, initialTab, "the home card selects its other tab");
  assert.deepEqual(await surfaceState(), beforeSurface, "placing the tab changed or reloaded its surface");
  remember("place", { layers: await layerState(), card: await cardState(), surface: await surfaceState() });

  await s.run("core.layer.hide", { tab: layeredTab });
  await s.until("core.layers", (layers) => layers.find((layer) => layer.tab === layeredTab)?.shown === false,
    "core.layer.hide did not hide the layer");
  await s.until("core.grid", (current) => tabOf(current, layeredTab)?.visible === false,
    "core.grid did not mark the hidden layer invisible");
  remember("hide", { layers: await layerState(), card: await cardState() });

  await s.run("core.layer.show", { tab: layeredTab });
  await s.until("core.layers", (layers) => layers.find((layer) => layer.tab === layeredTab)?.shown === true,
    "core.layer.show did not show the layer");
  await s.until("core.grid", (current) => tabOf(current, layeredTab)?.visible === true,
    "core.grid did not mark the shown layer visible");
  remember("show", { layers: await layerState(), card: await cardState() });

  await s.run("core.layer.place", { tab: layeredTab, frame: NEW_FRAME });
  await s.until("core.layers", (layers) => layers.find((layer) => layer.tab === layeredTab)?.frame?.x === NEW_FRAME.x
    && layers.find((layer) => layer.tab === layeredTab)?.frame?.y === NEW_FRAME.y,
  "core.layer.place did not update the frame");
  assert.deepEqual((await s.get("core.layers")).find((layer) => layer.tab === layeredTab).frame, NEW_FRAME);
  remember("frame", { layers: await layerState() });

  await s.run("core.layout.move", { tab: layeredTab, card: homeCard });
  await s.until("core.grid", (current) => cardOf(current, homeCard)?.active === layeredTab
    && tabOf(current, layeredTab)?.layer === false, "core.layout.move did not return and select the tab in its home card");
  await s.until("core.layers", (layers) => layers.length === 0, "core.layers still lists the returned tab");
  assert.deepEqual(await surfaceState(), beforeSurface, "returning the tab changed or reloaded its surface");
  remember("return", { layers: await layerState(), card: await cardState(), surface: await surfaceState() });

  await s.run("core.layer.place", { tab: layeredTab });
  await s.until("core.layers", (layers) => layers.some((layer) => layer.tab === layeredTab), "the tab was not placed before dragging");
  const split = await s.run("core.card.split", { card: homeCard, side: "right", plugin: "layoutprobe" });
  const targetCardId = split.card;
  roles.set(targetCardId, "drop-target");
  await s.until("core.grid", (current) => cardOf(current, targetCardId)?.tabs.length === 1,
    `the drop target card ${targetCardId} did not appear`);
  const beforeDragGrid = await s.get("core.grid");
  const targetCard = cardOf(beforeDragGrid, targetCardId);
  const dragPoint = { x: Math.round(beforeDragGrid.plane.x + targetCard.x + targetCard.w / 2),
    y: Math.round(beforeDragGrid.plane.y + targetCard.y + targetCard.h / 2) };
  const layerFrame = (await s.get("core.layers")).find((layer) => layer.tab === layeredTab).frame;
  assert.ok(dragPoint.x < layerFrame.x || dragPoint.x > layerFrame.x + layerFrame.width
    || dragPoint.y < layerFrame.y || dragPoint.y > layerFrame.y + layerFrame.height,
  `the drag point ${JSON.stringify(dragPoint)} overlaps the layer frame ${JSON.stringify(layerFrame)}`);
  await s.run("core.layer.drag", { tab: layeredTab, x: NEW_FRAME.x + 20, y: NEW_FRAME.y + 20, phase: "start" });
  await s.run("core.layer.drag", { tab: layeredTab, ...dragPoint, phase: "move" });
  const dragging = await s.until("core.drag", (state) => state?.tab === layeredTab && state.layer === true
    && state.target?.card === targetCardId && state.target.zone === "centre",
  "core.drag did not report the layer over the drop target card");
  remember("drag", { tab: role(dragging.tab), layer: dragging.layer, target: { card: role(dragging.target.card), zone: dragging.target.zone } });
  await s.run("core.layer.drag", { tab: layeredTab, ...dragPoint, phase: "drop" });
  await s.until("core.drag", (state) => state === null, "core.drag remained after the drop");
  await s.until("core.grid", (current) => cardOf(current, targetCardId)?.active === layeredTab
    && tabOf(current, layeredTab)?.layer === false, "dropping the layer did not return it to the target card");
  await s.until("core.layers", (layers) => layers.length === 0, "core.layers still lists the dropped tab");
  assert.deepEqual(await surfaceState(), beforeSurface, "dropping the tab changed or reloaded its surface");
  remember("drop", { layers: await layerState(), home: await cardState(), target: await cardState(targetCardId), surface: await surfaceState() });

  const opened = await s.run("core.layout.open", { plugin: "layoutprobe", presentation: "layer" });
  const openedTab = opened.tab;
  let openedClosed = false;
  s.cleanup(async () => {
    if (!openedClosed) await s.run("core.layer.off", { tab: openedTab });
  });
  roles.set(openedTab, "opened");
  await s.until("core.layers", (layers) => layers.some((layer) => layer.tab === openedTab && layer.home === null),
    "core.layout.open did not open a layer without a home");
  await s.until("core.grid", (current) => current.layers?.some((tab) => tab.tab === openedTab && tab.layer === true
    && tab.active === false && tab.visible === true), "core.grid did not list the opened layer without a home");
  remember("open", { layers: await layerState(), gridLayers: (await s.get("core.grid")).layers.map((tab) => ({ tab: role(tab.tab),
    active: tab.active, layer: tab.layer, visible: tab.visible })) });

  assert.deepEqual(await s.run("core.layer.off", { tab: openedTab }), { closed: true }, "core.layer.off must close the unhomed layer");
  openedClosed = true;
  await s.until("core.layers", (layers) => layers.every((layer) => layer.tab !== openedTab), "core.layers still lists the closed layer");
  await s.until("core.grid", (current) => !current.layers?.some((tab) => tab.tab === openedTab),
    "core.grid still lists the closed layer");
  remember("off", { layers: await layerState(), gridLayers: (await s.get("core.grid")).layers?.map((tab) => role(tab.tab)) ?? [] });
  return states;
}

if (requiresAll(process.env)) test("layer switching behaves the same on all four hosts", { timeout: 600000 }, async (t) => {
  const byHost = {};
  const failures = [];
  for (const app of Object.values(APPS)) {
    try {
      byHost[app.name] = await layerSwitch(await open(t, app));
      t.diagnostic(`${app.name}: ${JSON.stringify(byHost[app.name])}`);
    } catch (error) {
      failures.push(`${app.name}: ${error.stack ?? error.message}`);
    }
  }
  const baseline = byHost[Object.keys(byHost)[0]];
  const differences = Object.entries(byHost).slice(1).flatMap(([host, states]) => isDeepStrictEqual(states, baseline)
    ? [] : [`${host} differs from ${Object.keys(byHost)[0]}: ${JSON.stringify(states)}`]);
  for (const failure of failures) t.diagnostic(failure);
  for (const difference of differences) t.diagnostic(difference);
  assert.deepEqual({ failures, differences }, { failures: [], differences: [] });
});
