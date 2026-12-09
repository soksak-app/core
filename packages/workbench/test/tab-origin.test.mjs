// The origin of a tab: the recorded origin of a new tab, the origin loaded from the layout, the refusal of a view tab without a
// valid origin, and the stored form (docs/spec/projects.md, docs/spec/native-surfaces.md#view-surfaces).
import assert from "node:assert/strict";
import test from "node:test";
import { forgetTabsLeft, recordOrigin, releasedNonViewOrigin, restoreOrigin, reportDirectory, storedLayoutState, tabOrigin, viewRefusal } from "../tab-reports.js";
import * as tabReports from "../tab-reports.js";
import { layoutTabs } from "../layout-tree.js";
import { recordStoredOrigins } from "../stored-layout.js";

const isView = (plugin) => plugin === "view-plugin";

test("a new tab stores the origin its source tab recorded at that moment", () => {
  reportDirectory("origin-src", "/tmp/project");
  recordOrigin("origin-new", "origin-src", "test fixture");
  reportDirectory("origin-src", "/tmp/elsewhere");
  assert.deepEqual(tabOrigin("origin-new"), { directory: "/tmp/project" });
  recordOrigin("origin-none", null, "test fixture");
  assert.deepEqual(tabOrigin("origin-none"), { directory: null });
});

test("a tab with neither a recorded origin nor a loaded origin throws instead of reading a fallback", () => {
  assert.throws(() => tabOrigin("origin-unknown"), /tab origin-unknown has no origin/);
  assert.throws(() => storedLayoutState({ root: { card: "c", data: { tabs: [{ id: "origin-unknown", plugin: "p" }] } } }),
    /tab origin-unknown has no origin to store/);
});

test("a non-view tab without an origin member reads the released format-1 origin", () => {
  restoreOrigin({ id: "origin-legacy", plugin: "plain" }, isView("plain"));
  assert.deepEqual(releasedNonViewOrigin(), { directory: null });
  assert.deepEqual(tabOrigin("origin-legacy"), { directory: null });
  assert.equal(viewRefusal("origin-legacy"), null);
});

test("a view tab without an origin member is refused with the missing-origin text", () => {
  restoreOrigin({ id: "origin-view-absent", plugin: "view-plugin" }, true);
  assert.equal(viewRefusal("origin-view-absent"), 'surface "origin-view-absent": view start origin is missing');
  assert.throws(() => tabOrigin("origin-view-absent"), /has no origin/);
});

test("a view tab with an invalid origin is refused, and the stored value is kept verbatim", () => {
  restoreOrigin({ id: "origin-view-rel", plugin: "view-plugin", origin: { directory: "relative" } }, true);
  assert.equal(viewRefusal("origin-view-rel"),
    'surface "origin-view-rel": view start origin directory is not an absolute path');
  assert.deepEqual(storedLayoutState({ root: { card: "c", data: { tabs: [{ id: "origin-view-rel", plugin: "view-plugin" }] } } })
    .root.data.tabs[0].origin, { directory: "relative" });
});

test("a view tab with a valid origin starts with it and is not refused", () => {
  restoreOrigin({ id: "origin-view-ok", plugin: "view-plugin", origin: { directory: "/a" } }, true);
  assert.equal(viewRefusal("origin-view-ok"), null);
  assert.deepEqual(tabOrigin("origin-view-ok"), { directory: "/a" });
});

test("a stored layout gets the origin of each tab, writes no member for an absent loaded origin, and drops tabs that left", () => {
  recordOrigin("origin-store", null, "test fixture");
  const state = storedLayoutState({ root: { cut: "x", kids: [
    { share: 0.5, node: { card: "c", data: { activeId: "origin-store", tabs: [{ id: "origin-store", plugin: "p" }] } } },
    { share: 0.5, node: { card: "side", data: null } },
  ] } });
  assert.deepEqual(state.root.kids[0].node.data.tabs[0], { id: "origin-store", plugin: "p", role: null, origin: { directory: null } });
  assert.equal(state.root.kids[1].node.data, null);
  restoreOrigin({ id: "origin-absent", plugin: "view-plugin" }, true);
  const absent = storedLayoutState({ root: { card: "c", data: { tabs: [{ id: "origin-absent", plugin: "view-plugin" }] } } });
  assert.equal(Object.hasOwn(absent.root.data.tabs[0], "origin"), false);
});

test("the layout read refuses each view tab once, returns its text, and never throws", () => {
  const kept = { state: { root: { cut: "x", kids: [
    { share: 0.5, node: { card: "a", data: { activeId: "t-view", tabs: [{ id: "t-view", plugin: "view-plugin" }] } } },
    { share: 0.5, node: { card: "b", data: { activeId: "t-plain", tabs: [{ id: "t-plain", plugin: "plain" }] } } },
  ] } } };
  const refusals = recordStoredOrigins(kept, isView);
  assert.deepEqual(refusals, [{ tabId: "t-view", text: 'surface "t-view": view start origin is missing' }]);
  assert.equal(viewRefusal("t-view"), refusals[0].text);
  assert.equal(viewRefusal("t-plain"), null);
  assert.deepEqual(tabOrigin("t-plain"), { directory: null });
});

test("storing the displayed layout keeps the origin of a tab of a space that is not displayed yet", () => {
  recordOrigin("origin-space-old", null, "test fixture");
  storedLayoutState({ root: { card: "c", data: { tabs: [{ id: "origin-space-old", plugin: "p" }] } } });
  // A new space records the origin of its first tab before the displayed layout is stored, as addSpace does.
  recordOrigin("origin-space-new", null, "test fixture");
  storedLayoutState({ root: { card: "c", data: { tabs: [{ id: "origin-space-old", plugin: "p" }] } } });
  assert.deepEqual(tabOrigin("origin-space-new"), { directory: null }, "the origin of the new space's tab was dropped");
  assert.deepEqual(tabOrigin("origin-space-old"), { directory: null });
});

test("a tab that its own space's previous stored layout held and its next stored layout does not hold leaves the map", () => {
  recordOrigin("origin-left", null, "test fixture");
  const previous = [{ id: "c", data: { tabs: [{ id: "origin-left", plugin: "p" }] } }];
  storedLayoutState({ root: { card: "c", data: previous[0].data } });
  forgetTabsLeft(previous[0].data.tabs, [], "saved layout of space spc-left, project prj-left");
  assert.throws(() => tabOrigin("origin-left"), /has no origin/);
  assert.throws(() => forgetTabsLeft(previous[0].data.tabs, []), /requires the operation that stores the layout/);
});

test("a view tab whose origin is refused and then restored with a valid origin is not refused any more", () => {
  restoreOrigin({ id: "origin-healed", plugin: "view-plugin" }, true);
  assert.notEqual(viewRefusal("origin-healed"), null);
  restoreOrigin({ id: "origin-healed", plugin: "view-plugin", origin: { directory: "/b" } }, true);
  assert.equal(viewRefusal("origin-healed"), null, "the earlier refusal is kept after a valid origin was restored");
  assert.deepEqual(tabOrigin("origin-healed"), { directory: "/b" });
});

test("a view tab whose origin is recorded in this session is not refused when a layout without its member is applied", () => {
  // The first tab of an added space records its origin, and the layout of that space has no origin member until it is stored.
  recordOrigin("origin-in-session", null, "test fixture");
  restoreOrigin({ id: "origin-in-session", plugin: "view-plugin" }, true);
  assert.equal(viewRefusal("origin-in-session"), null, "a tab with a recorded origin was refused by a layout without its member");
  assert.deepEqual(tabOrigin("origin-in-session"), { directory: null });
});

test("a layout write that holds a view tab without an origin member names the tab, its plugin and the writing path", () => {
  restoreOrigin({ id: "origin-missing", plugin: "view-plugin" }, isView("view-plugin"));
  const state = { root: { card: "card-missing", data: { tabs: [{ id: "origin-missing", plugin: "view-plugin" }] } } };
  assert.equal(typeof tabReports.missingOriginRecords, "function", "the layout write has no record of a view tab without an origin member");
  assert.deepEqual(tabReports.missingOriginRecords(state, "saved layout"), ["saved layout stores tab origin-missing of plugin view-plugin without an origin member"]);
  assert.deepEqual(tabReports.missingOriginRecords(state, null), [], "a read that names no writing path records nothing");
  assert.throws(() => tabReports.missingOriginRecords(state, "elsewhere"), /unknown layout writing path: elsewhere/);
});

test("a tab of a space that is not displayed keeps its origin across the display of another space", () => {
  recordOrigin("origin-away", null, "test fixture");
  storedLayoutState({ root: { card: "c-away", data: { tabs: [{ id: "origin-away", plugin: "p" }] } } });
  recordOrigin("origin-other", null, "test fixture");
  storedLayoutState({ root: { card: "c-other", data: { tabs: [{ id: "origin-other", plugin: "p" }] } } });
  assert.deepEqual(tabOrigin("origin-away"), { directory: null }, "the origin of a tab in another space was dropped by the display of this space");
});

test("a tab that leaves its stored layout while its surface is mounted keeps its origin until the surface is disposed", () => {
  recordOrigin("origin-mounted", null, "test fixture");
  const previous = [{ id: "c", data: { tabs: [{ id: "origin-mounted", plugin: "p" }] } }];
  storedLayoutState({ root: { card: "c", data: previous[0].data } });
  const mounted = new Set(["origin-mounted"]);
  assert.equal(typeof tabReports.setMountedTab, "function", "tab-reports takes the mounted check of the page");
  assert.equal(typeof tabReports.settleLeftTabs, "function", "tab-reports settles the left tabs when a mount changes");
  try {
    tabReports.setMountedTab((id) => mounted.has(id));
    forgetTabsLeft(previous[0].data.tabs, [], "saved layout of space spc-mounted, project prj-mounted");
    assert.deepEqual(tabOrigin("origin-mounted"), { directory: null }, "the origin ended while its surface is still mounted");
    // The surface is disposed: the mount change settles the left tab, and its origin ends with the operation that stored the layout.
    mounted.delete("origin-mounted");
    tabReports.settleLeftTabs();
    assert.throws(() => tabOrigin("origin-mounted"), /tab origin-mounted has no origin/);
    assert.match(tabReports.originHistory("origin-mounted"),
      /origin dropped by saved layout of space spc-mounted, project prj-mounted, whose stored layout held no tab/);
  } finally {
    tabReports.setMountedTab(() => false);
  }
});

test("a view tab of a stored layout keeps its origin through the drawn layout of its space while its surface is mounted", () => {
  // The stored layout of the space holds a terminal view tab with its origin, as a reopened project reads it.
  const stored = { state: { root: { card: "c", data: { tabs: [{ id: "origin-stored-view", plugin: "view-plugin", origin: { directory: "/work/project" } }] } } } };
  assert.deepEqual(recordStoredOrigins(stored, isView), [], "the stored origin is valid");
  const mounted = new Set(["origin-stored-view"]);
  try {
    tabReports.setMountedTab((id) => mounted.has(id));
    // The drawn layout of the space is stored without the tab while the plane still shows its mounted surface.
    forgetTabsLeft(layoutTabs(stored), [], "drawn layout of space spc-stored, project prj-stored");
    assert.deepEqual(tabOrigin("origin-stored-view"), { directory: "/work/project" },
      "the stored origin ended while the surface of the tab is still mounted");
    assert.deepEqual(storedLayoutState(stored.state).root.data.tabs[0].origin, { directory: "/work/project" },
      "the drawn plane cannot store the mounted tab with its origin");
    mounted.delete("origin-stored-view");
    tabReports.settleLeftTabs();
    assert.throws(() => tabOrigin("origin-stored-view"), /tab origin-stored-view has no origin/);
    assert.match(tabReports.originHistory("origin-stored-view"),
      /^created by stored layout, held by this session: yes, origin dropped by drawn layout of space spc-stored, project prj-stored, whose stored layout held no tab$/);
  } finally {
    tabReports.setMountedTab(() => false);
  }
});

test("a tab that returns to a stored layout before its surface is disposed keeps its origin", () => {
  recordOrigin("origin-returned", null, "test fixture");
  const previous = [{ id: "c", data: { tabs: [{ id: "origin-returned", plugin: "p" }] } }];
  storedLayoutState({ root: { card: "c", data: previous[0].data } });
  const mounted = new Set(["origin-returned"]);
  try {
    tabReports.setMountedTab((id) => mounted.has(id));
    forgetTabsLeft(previous[0].data.tabs, [], "saved layout of space spc-returned, project prj-returned");
    forgetTabsLeft([], [{ id: "origin-returned", plugin: "p" }], "saved layout of space spc-returned, project prj-returned");
    mounted.delete("origin-returned");
    tabReports.settleLeftTabs();
    assert.deepEqual(tabOrigin("origin-returned"), { directory: null }, "the returned tab lost its origin");
  } finally {
    tabReports.setMountedTab(() => false);
  }
});

