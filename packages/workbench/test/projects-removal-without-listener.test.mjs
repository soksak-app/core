// Checks that another window removing a project ends it in a window whose project list never registered its switch callbacks: the
// removal reads the project list without a listener, keeps no error, and ends the sidecar sessions of the remaining surfaces.
// The host calls of the page are answered by the page-wire case of this test (docs/spec/cases/page-wire/README.md).
import assert from "node:assert/strict";
import { test } from "node:test";
import { JSDOM } from "jsdom";
import { drained } from "./support/drained.mjs";
import { host, selectPageWire, startPage } from "@soksak/runtime";

const PROJECT = {
  id: "prj-gone", root: "/work/gone", identity: "1:1", title: "gone", color: "#fff", named: 1,
  activeSpaceId: "spc-gone", spaces: [{ id: "spc-gone", title: "SPACE1", layout: { state: { root: { card: "main" }, name: "gone" } } }], settings: {},
};

const wire = selectPageWire("projects-removal-without-listener");

// The window of the page: its address, its history and the error event that the page reports failures through.
const dom = new JSDOM("<!doctype html><html><body></body></html>", { url: "http://soksak.test/index.html" });
globalThis.document = dom.window.document;
globalThis.location = dom.window.location;
globalThis.history = dom.window.history;
globalThis.dispatchEvent = dom.window.dispatchEvent.bind(dom.window);
globalThis.ErrorEvent = dom.window.ErrorEvent;
const reported = [];
dom.window.addEventListener("error", (event) => reported.push(event.message));

const projects = await import("../projects.js");
const { HostWorkspaceStore } = await import("../host-store.js");

test("a project that another window removes ends without a registered listener and reports no error", async () => {
  // The window starts with the project, and no switch callbacks are registered: the window never opens a project.
  wire.seedWorkspace({ projects: { format: 4, projects: [structuredClone(PROJECT)] } });
  await startPage(wire, new HostWorkspaceStore(host), projects, {});
  assert.deepEqual(projects.all().map((project) => project.id), [PROJECT.id]);

  // Another window removes the project, and the host reports the change of the workspace.
  wire.change({ state: "workspace", value: { projects: { format: 4, projects: [] } } });
  wire.deliverNotice({ event: "workspace-changed" });
  await projects.idle();
  // The failure of the read reaches the window after the idle wait resolves, at the end of the microtask queue.
  await drained();
  assert.deepEqual(reported, [], "the removal reports no error");
  await wire.finish();

  assert.deepEqual(projects.all(), [], "the removed project is no longer listed");
});
