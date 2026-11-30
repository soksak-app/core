// Checks the native pointer input of the card four-side handles. The recording of each gesture is its evidence.
import assert from "node:assert/strict";
import test from "node:test";
import { APPS, open, recordingSummary } from "@soksak/window-check/app.mjs";
import { fresh, joinedFailure } from "./fixture.mjs";
import { cardMetrics } from "./card-panel-checks.mjs";

const sides = ["top", "bottom", "left", "right"];
const sign = (side) => (side === "top" || side === "left" ? 1 : -1);
function near(actual, expected, label) {
  assert.ok(Math.abs(actual - expected) <= 1, `${label}: actual ${actual}, expected ${expected}`);
}
async function measure(s, id) {
  const metrics = await cardMetrics(s);
  const grid = await s.get("core.grid");
  const card = grid.cards.find((c) => c.id === id);
  const surface = (await s.surfaces()).find((item) => item.surface === card.active);
  assert.ok(surface?.applied, "active native surface is not presented");
  const bands = Object.fromEntries(
    sides.map((side) => [side, card.sidebars[side].collapsed ? metrics.divider : card.sidebars[side].size]),
  );
  const { border, head, foot } = metrics;
  near(surface.applied.x, grid.plane.x + card.x + border + bands.left, "native left");
  near(surface.applied.y, grid.plane.y + card.y + border + head + bands.top, "native top");
  near(surface.applied.w, card.w - 2 * border - bands.left - bands.right, "native width");
  near(surface.applied.h, card.h - 2 * border - head - foot - bands.top - bands.bottom, "native height");
  return { grid, card, surface };
}

for (const app of Object.values(APPS)) {
  test(
    `${app.name}: native pointer drags all four card sidebar borders by their displacement`,
    { timeout: 120000 },
    async (t) => {
      console.info(`START ${app.name}: sidebar gesture`);
      const s = await open(t, app);
      t.diagnostic(`tested endpoint: ${JSON.stringify(s.client.endpoint)}`);
      // The performance trace records the layouts of the page and the surface dispatch of the host, so a missing state names the
      // stage that held it. This check judges which states reach the screen, not how fast, so the trace changes no judged value.
      const { plugin } = await fresh(s, { performanceTrace: true });
      await s.run("core.settings.theme", { name: "midnight", mode: "dark" });
      const card = (await s.get("core.grid")).cards.find((c) => c.tabs.some((tab) => tab.plugin === plugin));
      assert.ok(card, `no ${plugin} card`);
      await s.run("core.tab.select", { tab: card.tabs.find((tab) => tab.plugin === plugin).tab });
      await s.run("core.card.fullscreen", { card: card.id });
      const set = (await s.get("core.settings")).values.sets[0].id;
      for (const side of sides) {
        await s.run("core.card.sidebar.set", { card: card.id, side, set });
        await s.run("core.card.sidebar.size", { card: card.id, side, size: 120 });
      }
      await s.presented();
      const baseline = await measure(s, card.id);
      const audit = await s.collect("core.verify");
      const failures = [];
      async function inactive() {
        const state = await s.get("host.window");
        assert.equal(
          state.active,
          false,
          `synthetic pointer measurement refused: active window, pointer ${JSON.stringify(state.pointer)}`,
        );
      }
      try {
        for (const side of sides) {
          const began = performance.now();
          console.info(`START ${app.name}: ${side} sidebar gesture`);
          await inactive();
          const before = await measure(s, card.id);
          const index = sides.indexOf(side);
          const grip = await s.rect("core.card.sidebar.grip", index);
          assert.ok(grip.width > 0 && grip.height > 0, `${side}: no grip input area`);
          const x = grip.x + grip.width / 2,
            y = grip.y + grip.height / 2;
          const vertical = side === "left" || side === "right";
          const applied = before.surface.applied;
          const initialPresentation = await s.presented();
          const poses = [{ phase: "initial", displayed: initialPresentation.displayed, size: 120, applied }];
          // The session removes the recording when the check passes and keeps it, with its still rows, display link, stop reply
          // and displayed states, when the check fails.
          const recording = await s.record();
          let down = false;
          let stopped;
          const elapsed = [];
          const gestureErrors = [];
          {
            try {
              await s.pointer(x, y, "down");
              down = true;
              for (const distance of [10, 20, 30, 40, 30, 20, 10, 0]) {
                await inactive();
                const began = performance.now();
                await s.pointer(
                  x + (vertical ? sign(side) * distance : 0),
                  y + (vertical ? 0 : sign(side) * distance),
                  "drag",
                );
                await s.until(
                  "core.grid",
                  (grid) => grid.cards.find((c) => c.id === card.id)?.sidebars?.[side]?.size === 120 + distance,
                  `${side}: drag did not save ${120 + distance} points`,
                );
                const { displayed } = await s.presented();
                await inactive();
                const current = await measure(s, card.id);
                poses.push({
                  phase: "drag",
                  distance,
                  displayed,
                  size: current.card.sidebars[side].size,
                  applied: current.surface.applied,
                });
                assert.equal(current.card.sidebars[side].collapsed, false, "drag folded the sidebar");
                assert.deepEqual(
                  [current.card.x, current.card.y, current.card.w, current.card.h],
                  [baseline.card.x, baseline.card.y, baseline.card.w, baseline.card.h],
                  "drag changed card geometry",
                );
                const moved = await s.rect("core.card.sidebar.grip", index);
                near(
                  vertical ? moved.x - grip.x : moved.y - grip.y,
                  sign(side) * distance,
                  `${side} divider displacement`,
                );
                elapsed.push(Math.round(performance.now() - began));
              }
            } catch (error) {
              gestureErrors.push(error);
            } finally {
              try {
                if (down) await s.pointer(x, y, "up");
              } catch (error) {
                gestureErrors.push(error);
              }
              let displayed;
              try {
                ({ displayed } = await s.presented());
              } catch (error) {
                gestureErrors.push(error);
              }
              try {
                const current = await measure(s, card.id);
                poses.push({
                  phase: "release",
                  displayed,
                  size: current.card.sidebars[side].size,
                  applied: current.surface.applied,
                });
              } catch (error) {
                gestureErrors.push(error);
              }
              // The recording is the log of the gesture: a stop that fails is told, and the check does not fail on it.
              stopped = await recording.stop({ after: displayed === undefined ? 0 : displayed + 100 });
              recording.keep("poses", poses);
            }
            if (gestureErrors.length)
              throw joinedFailure(`${side}: pointer input failed`, gestureErrors);
            t.diagnostic(
              `${side}: 120 -> 160 -> 120 points, ${recordingSummary(stopped)}, input/presentation steps ${elapsed.join(",")}ms`,
            );
            console.info(`PASS ${app.name}: ${side} sidebar gesture (${Math.round(performance.now() - began)}ms)`);
          }
          await s.run("core.card.sidebar.size", { card: card.id, side, size: 120 });
          await s.presented();
        }
        await s.run("core.card.fullscreen", { card: card.id });
        await s.presented();
        await measure(s, card.id);
      } catch (error) {
        failures.push(error);
      } finally {
        try {
          const records = await audit.stop();
          for (const value of records)
            assert.ok(value && Array.isArray(value.rows), `invalid verification notification ${JSON.stringify(value)}`);
          const failed = records.flatMap((value) => value.rows).filter((row) => !row.ok);
          if (failed.length)
            failures.push(new Error(`${failed.length} intermediate verification failures: ${JSON.stringify(failed)}`));
        } catch (error) {
          failures.push(error);
        }
      }
      if (failures.length) {
        throw joinedFailure("sidebar gesture measurement failed", failures);
      }
    },
  );
}
