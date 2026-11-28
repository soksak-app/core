// The three sidebar size rows follow the design ranges, step and scope (docs/spec/settings.md#layout-values).
import test from "node:test";
import assert from "node:assert/strict";
import { GLOBAL, LAYOUT_RANGES, set } from "../settings.js";
import { DECLARED_PAGES } from "../settings-rows.js";

const SIZE_KEYS = ["sidebarMinWidth", "sidebarMaxWidth", "sidebarWidth"];

function declaredItem(key) {
  for (const page of DECLARED_PAGES) {
    for (const section of page.sections) {
      const item = (section.items ?? []).find((candidate) => candidate.key === key);
      if (item) return item;
    }
  }
  return undefined;
}

test("the sidebar size rows have the design ranges", () => {
  assert.deepEqual(LAYOUT_RANGES, {
    sidebarMinWidth: [80, 400],
    sidebarMaxWidth: [200, 800],
    sidebarWidth: [80, 800],
  });
});

test("the sidebar size rows are common only", () => {
  for (const key of SIZE_KEYS) {
    assert.ok(GLOBAL.includes(key), `${key} is not in the global settings of the declaration`);
    assert.equal(declaredItem(key)?.scope, "global", `${key} has no global scope in its declared row`);
  }
});

test("the sidebar size rows slide in steps of 10 points", () => {
  for (const key of SIZE_KEYS) assert.equal(declaredItem(key)?.step, 10, `${key} has no step of 10`);
});

test("a sidebar size outside its design range is refused", () => {
  assert.throws(() => set({ sidebarMinWidth: 70 }, "common", "test"), /sidebarMinWidth/);
  assert.throws(() => set({ sidebarMinWidth: 410 }, "common", "test"), /sidebarMinWidth/);
  assert.throws(() => set({ sidebarMaxWidth: 190 }, "common", "test"), /sidebarMaxWidth/);
  assert.throws(() => set({ sidebarWidth: 70 }, "common", "test"), /sidebarWidth/);
});
