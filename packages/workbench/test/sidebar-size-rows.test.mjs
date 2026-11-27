// The three sidebar size rows follow the design ranges, step and scope (docs/spec/settings.md#pages).
import test from "node:test";
import assert from "node:assert/strict";
import { COMMON_ONLY, LAYOUT_RANGES, set } from "../settings.js";
import { ALL_ROWS } from "../settings-rows.js";

const SIZE_KEYS = ["sidebarMinWidth", "sidebarMaxWidth", "sidebarWidth"];

test("the sidebar size rows have the design ranges", () => {
  assert.deepEqual(LAYOUT_RANGES, {
    sidebarMinWidth: [80, 400],
    sidebarMaxWidth: [200, 800],
    sidebarWidth: [80, 800],
  });
});

test("the sidebar size rows are common only", () => {
  for (const key of SIZE_KEYS) assert.ok(COMMON_ONLY.includes(key), `${key} is not common only`);
});

test("the sidebar size rows slide in steps of 10 points", () => {
  for (const key of SIZE_KEYS) {
    const row = ALL_ROWS.find((item) => item.key === key);
    assert.equal(row?.step, 10, `${key} has no step of 10`);
  }
});

test("a sidebar size outside its design range is refused", () => {
  assert.throws(() => set({ sidebarMinWidth: 70 }, "common", "test"), /sidebarMinWidth/);
  assert.throws(() => set({ sidebarMinWidth: 410 }, "common", "test"), /sidebarMinWidth/);
  assert.throws(() => set({ sidebarMaxWidth: 190 }, "common", "test"), /sidebarMaxWidth/);
  assert.throws(() => set({ sidebarWidth: 70 }, "common", "test"), /sidebarWidth/);
});
