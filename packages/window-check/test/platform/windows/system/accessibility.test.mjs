// The accessibility elements of Windows through accessibility.mjs on the live system (platform/windows/accessibility.mjs). The test
// makes a window of its own process with a button and an edit control outside every display, shown without activation, names this
// process as the application in an endpoint.json, and reads its elements through UI Automation.
import assert from "node:assert/strict";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import koffi from "koffi";
import { readWindowElements, trusted } from "../../../../accessibility.mjs";

const user32 = koffi.load("user32.dll");
const CreateWindowExW = user32.func("intptr_t __stdcall CreateWindowExW(uint32_t exStyle, str16 className, str16 name, uint32_t style, int x, int y, int width, int height, intptr_t parent, intptr_t menu, intptr_t instance, intptr_t parameter)");
const DestroyWindow = user32.func("int __stdcall DestroyWindow(intptr_t window)");

// winuser.h.
const WS_POPUP = 0x80000000;
const WS_CHILD = 0x40000000;
const WS_VISIBLE = 0x10000000;
const WS_EX_NOACTIVATE = 0x08000000;

/** A window of this process outside every display with the child controls of the classes `children`. */
function windowWith(t, children) {
  const window = CreateWindowExW(WS_EX_NOACTIVATE, "STATIC", "probe", WS_POPUP | WS_VISIBLE, -30000, -30000, 300, 200, 0, 0, 0, 0);
  assert.notEqual(window, 0, "CreateWindowExW");
  t.after(() => DestroyWindow(window));
  for (const [index, name] of children.entries()) {
    assert.notEqual(CreateWindowExW(0, name, `${name} ${index}`, WS_CHILD | WS_VISIBLE, 10, 10 + 40 * index, 100, 30, window, 0, 0, 0), 0, name);
  }
  return window;
}

/** An application whose endpoint.json names this process. */
function thisProcess(t) {
  const configDir = mkdtempSync(join(tmpdir(), "soksak-accessibility-"));
  t.after(() => rmSync(configDir, { recursive: true, force: true }));
  writeFileSync(join(configDir, "endpoint.json"), JSON.stringify({ pid: process.pid }));
  return { name: "probe", configDir };
}

test("UI Automation asks for no permission", () => {
  assert.equal(trusted(), true);
});

test("the elements of the windows of a process are the window and every element in it, counted by their control type", (t) => {
  const app = thisProcess(t);
  windowWith(t, ["BUTTON", "EDIT", "BUTTON"]);
  const read = readWindowElements(app);
  assert.equal(read.windows, 1);
  assert.equal(read.roles.Button, 2, JSON.stringify(read.roles));
  assert.equal(read.roles.Edit, 1, JSON.stringify(read.roles));
  assert.equal(read.elements, Object.values(read.roles).reduce((sum, count) => sum + count, 0));
  assert.ok(read.elements >= 4, JSON.stringify(read.roles));
});

test("a process without a window fails with its name", (t) => {
  assert.throws(() => readWindowElements(thisProcess(t)), /^Error: probe has no window that the accessibility API reads$/);
});
