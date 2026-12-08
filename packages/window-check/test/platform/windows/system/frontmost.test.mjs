// The active application and the window list of Windows through frontmost.mjs on the live system (platform/windows/frontmost.mjs).
// The test makes windows of its own process outside every display and shows them without activating them, so it takes neither the
// screen nor the keyboard of the person, and it judges where they stand in the list and that the active application did not change.
import assert from "node:assert/strict";
import test from "node:test";
import koffi from "koffi";
import { frontmostApp, windowPlace, windowsBehind } from "../../../../frontmost.mjs";

const user32 = koffi.load("user32.dll");
const CreateWindowExW = user32.func("intptr_t __stdcall CreateWindowExW(uint32_t exStyle, str16 className, str16 name, uint32_t style, int x, int y, int width, int height, intptr_t parent, intptr_t menu, intptr_t instance, intptr_t parameter)");
const DestroyWindow = user32.func("int __stdcall DestroyWindow(intptr_t window)");
const SetWindowPos = user32.func("int __stdcall SetWindowPos(intptr_t window, intptr_t after, int x, int y, int width, int height, uint32_t flags)");
const GetForegroundWindow = user32.func("intptr_t __stdcall GetForegroundWindow()");
const GetWindowThreadProcessId = user32.func("uint32_t __stdcall GetWindowThreadProcessId(intptr_t window, _Out_ uint32_t *pid)");

// winuser.h.
const WS_POPUP = 0x80000000;
const WS_EX_NOACTIVATE = 0x08000000;
const WS_EX_TOOLWINDOW = 0x80;
const WS_EX_TOPMOST = 0x8;
const HWND_TOP = 0;
const SWP_NOSIZE = 0x1;
const SWP_NOMOVE = 0x2;
const SWP_NOACTIVATE = 0x10;
const SWP_SHOWWINDOW = 0x40;
const SWP_HIDEWINDOW = 0x80;

/** A popup window of this process outside every display, shown at the front of the ordinary windows without activation. */
function offscreenWindow(t, exStyle = 0) {
  const window = CreateWindowExW(WS_EX_NOACTIVATE | exStyle, "STATIC", null, WS_POPUP, -30000, -30000, 120, 80, 0, 0, 0, 0);
  assert.notEqual(window, 0, "CreateWindowExW");
  t.after(() => DestroyWindow(window));
  assert.notEqual(SetWindowPos(window, HWND_TOP, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW), 0, "SetWindowPos");
  return window;
}

/** The process of the foreground window, or null without one. */
function foregroundProcess() {
  const window = GetForegroundWindow();
  if (window === 0) return null;
  const pid = [0];
  GetWindowThreadProcessId(window, pid);
  return pid[0];
}

test("the active application is the process of the foreground window, and a window shown without activation does not change it", (t) => {
  const before = frontmostApp();
  assert.equal(before, foregroundProcess());
  offscreenWindow(t);
  assert.equal(frontmostApp(), before);
});

test("a window shown at the front of the ordinary windows is first in the list, with its process and its frame", async (t) => {
  const { windowList } = await import("../../../../platform/windows/frontmost.mjs");
  offscreenWindow(t);
  assert.equal(windowPlace(process.pid), 0);
  const [first] = windowList();
  assert.equal(first.pid, process.pid);
  assert.equal(first.owner, "node.exe");
  assert.ok(first.frame.x < -10000 && first.frame.y < -10000 && first.frame.width > 0 && first.frame.height > 0, JSON.stringify(first.frame));
  assert.ok(windowsBehind(process.pid) > 0, "the windows of other processes stand behind the window");
});

test("a hidden window, a tool window and a topmost window are not in the list of the ordinary windows", async (t) => {
  const { windowList } = await import("../../../../platform/windows/frontmost.mjs");
  const own = () => windowList().filter((item) => item.pid === process.pid).length;
  const shown = own();
  offscreenWindow(t, WS_EX_TOOLWINDOW);
  offscreenWindow(t, WS_EX_TOPMOST);
  assert.equal(own(), shown);
  const window = offscreenWindow(t);
  assert.equal(own(), shown + 1);
  SetWindowPos(window, 0, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_HIDEWINDOW);
  assert.equal(own(), shown);
});
