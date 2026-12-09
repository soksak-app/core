// The tab title and working directory that a surface reported, and the origin directory of a new tab.
import assert from "node:assert/strict";
import test from "node:test";
import { clearVisibleNotices, forgetTab, onTabReports, recordOrigin, reportDirectory, reportError, reportModified, reportNotice, reportTitle,
  reportTabState, setTargetOfTab, setVisibleTab, tabButtonData, tabError, tabMemoryState, tabLabel, tabModified, tabNotices,
  tabOrigin } from "../tab-reports.js";

// The plane tells the card and the target of a tab; the tabs of these tests are held by the card card-test with the title tab label.
const holder = (id) => (id.startsWith("tab-") ? { card: "card-test", tab: id, plugin: "probe", label: `label ${id}` } : null);
setTargetOfTab(holder);

test("a notice of a tab that no card holds is refused by name and shows nothing", () => {
  assert.throws(() => reportNotice("missing-tab", { kind: "info", title: "x", text: "" }, "probe"), /no tab missing-tab/);
  assert.deepEqual(tabNotices("missing-tab"), []);
});

test("a reported title is the tab label until it is removed, and changes notify once", () => {
  let notified = 0;
  const off = onTabReports(() => notified++);
  reportTitle("tab-a", "vim README.md");
  reportTitle("tab-a", "vim README.md");
  assert.equal(tabLabel("tab-a"), "vim README.md");
  assert.equal(notified, 1);
  reportTitle("tab-a", null);
  assert.equal(tabLabel("tab-a"), null);
  assert.equal(notified, 2);
  off();
});

test("an invalid title throws and leaves the label unchanged", () => {
  reportTitle("tab-b", "kept");
  for (const invalid of ["", "x".repeat(257), "bell\u0007", "c1\u0085", 7, undefined]) {
    assert.throws(() => reportTitle("tab-b", invalid), /a tab title must be 1 to 256 characters/);
  }
  assert.equal(tabLabel("tab-b"), "kept");
  forgetTab("tab-b");
  assert.equal(tabLabel("tab-b"), null);
});

test("a new tab's origin is the directory its source tab recorded at that moment", () => {
  reportDirectory("tab-c", "/tmp/project");
  recordOrigin("tab-d", "tab-c", "test fixture");
  reportDirectory("tab-c", "/tmp/elsewhere");
  assert.deepEqual(tabOrigin("tab-d"), { directory: "/tmp/project" });
  reportDirectory("tab-c", null);
  recordOrigin("tab-e", "tab-c", "test fixture");
  assert.deepEqual(tabOrigin("tab-e"), { directory: null });
  recordOrigin("tab-f", undefined, "test fixture");
  assert.deepEqual(tabOrigin("tab-f"), { directory: null });
  assert.throws(() => tabOrigin("tab-unknown"), /tab tab-unknown has no origin/, "a tab with no record throws, it reads no fallback");
  for (const invalid of ["relative", "", 3]) {
    assert.throws(() => reportDirectory("tab-c", invalid), /a tab directory must be an absolute path/);
  }
});

test("a card notice never marks its tab, whether the tab is in view or not", () => {
  let visible = "tab-shown";
  setVisibleTab((id) => id === visible);
  const off = onTabReports(() => {});
  reportNotice("tab-shown", { kind: "info", title: "build complete", text: "" });
  reportNotice("tab-hidden", { kind: "info", title: "first", text: "" });
  reportNotice("tab-hidden", { kind: "info", title: "build complete", text: "" });
  assert.deepEqual(tabNotices(), [], "a card notice is not a system notice, so no tab keeps it");
  visible = "tab-hidden";
  clearVisibleNotices();
  assert.deepEqual(tabNotices(), []);
  for (const invalid of ["", "x".repeat(121), "line\n", null, 1]) {
    assert.throws(() => reportNotice("tab-hidden", { kind: "info", title: invalid, text: "" }),
      { name: "TypeError", message: "a notice title must be 1 to 120 characters without control characters" });
  }
  off();
});

test("a system notice keeps its text as the body of its notification, and its title when it has no text", () => {
  setVisibleTab(() => false);
  reportNotice("tab-body", { kind: "info", title: "build", text: "the build ended", system: true });
  const kept = tabNotices().filter(([key]) => key === "tab-body");
  forgetTab("tab-body");
  assert.deepEqual(kept, [["tab-body", "the build ended"]], "the host refuses a line break, so the title and the text are not joined");
});

test("a system notification policy hides the tab dot but exposes the notice to the notification center", () => {
  setVisibleTab(() => false);
  reportNotice("tab-system", { kind: "info", title: "system body", text: "", system: true });
  assert.deepEqual(tabNotices(), [["tab-system", "system body"]]);
  assert.throws(() => reportNotice("tab-invalid-policy", { kind: "info", title: "body", text: "", system: "other" }), { message: "a notice system must be true or false" });
  forgetTab("tab-system");
});

test("a surface shows an operation error on its tab and removes it", () => {
  let notified = 0;
  const off = onTabReports(() => notified++);
  assert.equal(tabError("tab-e"), null);
  reportError("tab-e", "write failed");
  reportError("tab-e", "write failed");
  assert.equal(tabError("tab-e"), "write failed");
  assert.equal(notified, 1);
  for (const invalid of ["", "a\nb", "x".repeat(1025), 1, undefined]) {
    assert.throws(() => reportError("tab-e", invalid), /a tab error must be 1 to 1024 characters without control characters, or null/);
  }
  reportError("tab-e", null);
  assert.equal(tabError("tab-e"), null);
  reportError("tab-e", "read failed");
  forgetTab("tab-e");
  assert.equal(tabError("tab-e"), null);
  assert.equal(notified, 4);
  off();
});

test("a surface reports whether its tab holds unsaved changes until the tab is forgotten", () => {
  let notified = 0;
  const off = onTabReports(() => notified++);
  assert.equal(tabModified("tab-m"), false);
  reportModified("tab-m", true);
  reportModified("tab-m", true);
  assert.equal(tabModified("tab-m"), true);
  assert.equal(notified, 1);
  for (const invalid of ["yes", 1, null, undefined]) {
    assert.throws(() => reportModified("tab-m", invalid), /a modified state must be true or false/);
  }
  reportModified("tab-m", false);
  assert.equal(tabModified("tab-m"), false);
  reportModified("tab-m", true);
  forgetTab("tab-m");
  assert.equal(tabModified("tab-m"), false);
  assert.equal(notified, 4);
  off();
});

test("the memory state of a tab is loaded until the memory saver reports another, and changes notify once", () => {
  let notified = 0;
  const off = onTabReports(() => notified++);
  assert.equal(tabMemoryState("tab-m"), "loaded");
  reportTabState("tab-m", "unloaded");
  reportTabState("tab-m", "unloaded");
  assert.equal(tabMemoryState("tab-m"), "unloaded");
  assert.equal(notified, 1);
  assert.throws(() => reportTabState("tab-m", "gone"), /unknown tab state: gone/);
  reportTabState("tab-m", "loaded");
  assert.equal(tabMemoryState("tab-m"), "loaded");
  assert.equal(notified, 2);
  off();
});

test("the data of a tab button carries the memory state and the label that the tab reports or caches, and the mark before the stored name", () => {
  // The plugin of the tab is not registered, so the strip draws the mark "?" before the stored name.
  const tab = { id: "tab-button", plugin: "unregistered", title: "Shell" };
  assert.deepEqual(tabButtonData(tab), { name: "? Shell", tabState: "loaded" });
  reportTitle("tab-button", "vim notes.md");
  reportTabState("tab-button", "unloaded");
  assert.deepEqual(tabButtonData(tab), { name: "vim notes.md", tabState: "unloaded" });
  reportModified("tab-button", true);
  reportTabState("tab-button", "restoring");
  assert.deepEqual(tabButtonData(tab), { name: "● vim notes.md", tabState: "restoring" });
  forgetTab("tab-button");
  assert.deepEqual(tabButtonData(tab), { name: "? Shell", tabState: "loaded" });
});

test("a reported directory is refused unless it is an absolute path of a POSIX system or of Windows", () => {
  for (const invalid of ["//server/share", "/C:/x", "C:x", "\\x", "/a\u0000b", "relative", ""]) {
    assert.throws(() => reportDirectory("tab-g", invalid), TypeError, `${JSON.stringify(invalid)} is refused at report`);
  }
  for (const path of ["/a", "C:\\x", "d:/x", "\\\\server\\share\\x", "\\\\?\\C:\\x"]) {
    assert.doesNotThrow(() => reportDirectory("tab-g", path), `the absolute path ${JSON.stringify(path)} is accepted`);
  }
  reportDirectory("tab-g", null);
});
