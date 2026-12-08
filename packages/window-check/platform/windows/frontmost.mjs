// The active application and the window list of Windows for frontmost.mjs, read through user32, dwmapi and kernel32 with koffi. The
// active application is the process of the foreground window (GetForegroundWindow, GetWindowThreadProcessId). The window list is the
// top-level windows in their Z order from the front (GetTopWindow, GetWindow with GW_HWNDNEXT) that macOS would hold in its ordinary
// layer on the screen: visible, not minimized and not cloaked by the desktop window manager, neither topmost nor a tool window, not
// the desktop, and with an area. The frame of a window is the visible frame that the desktop window manager draws
// (DWMWA_EXTENDED_FRAME_BOUNDS), in the pixels of the screen. frontmost.mjs loads this module on Windows.
import { basename } from "node:path";
import koffi from "koffi";

const user32 = koffi.load("user32.dll");
const dwmapi = koffi.load("dwmapi.dll");
const kernel32 = koffi.load("kernel32.dll");
const GetForegroundWindow = user32.func("intptr_t __stdcall GetForegroundWindow()");
const GetWindowThreadProcessId = user32.func("uint32_t __stdcall GetWindowThreadProcessId(intptr_t window, _Out_ uint32_t *pid)");
const GetTopWindow = user32.func("intptr_t __stdcall GetTopWindow(intptr_t window)");
const GetWindow = user32.func("intptr_t __stdcall GetWindow(intptr_t window, uint32_t command)");
const IsWindowVisible = user32.func("int __stdcall IsWindowVisible(intptr_t window)");
const IsIconic = user32.func("int __stdcall IsIconic(intptr_t window)");
const GetWindowLongPtrW = user32.func("intptr_t __stdcall GetWindowLongPtrW(intptr_t window, int index)");
const GetShellWindow = user32.func("intptr_t __stdcall GetShellWindow()");
const GetClassNameW = user32.func("int __stdcall GetClassNameW(intptr_t window, _Out_ uint8_t *name, int size)");
const DwmGetWindowAttribute = dwmapi.func("int32_t __stdcall DwmGetWindowAttribute(intptr_t window, uint32_t attribute, _Out_ uint8_t *value, uint32_t size)");
const OpenProcess = kernel32.func("intptr_t __stdcall OpenProcess(uint32_t access, int inherit, uint32_t pid)");
const QueryFullProcessImageNameW = kernel32.func("int __stdcall QueryFullProcessImageNameW(intptr_t process, uint32_t flags, _Out_ uint8_t *name, _Inout_ uint32_t *size)");
const CloseHandle = kernel32.func("int __stdcall CloseHandle(intptr_t handle)");

// winuser.h, dwmapi.h and winnt.h.
const GW_HWNDNEXT = 2;
const GWL_EXSTYLE = -20;
const WS_EX_TOPMOST = 0x8;
const WS_EX_TOOLWINDOW = 0x80;
const DWMWA_EXTENDED_FRAME_BOUNDS = 9;
const DWMWA_CLOAKED = 14;
const PROCESS_QUERY_LIMITED_INFORMATION = 0x1000;
// The windows of the desktop under the other windows, which macOS leaves out as desktop elements.
const DESKTOP_CLASSES = new Set(["Progman", "WorkerW"]);

/** The process of the window `window`. */
function processOf(window) {
  const pid = [0];
  GetWindowThreadProcessId(window, pid);
  return pid[0];
}

/** The process number of the application of the foreground window, or null when no window is in the foreground. */
export function frontmostProcess() {
  const window = GetForegroundWindow();
  return window === 0 ? null : processOf(window);
}

/** The class name of the window `window`. */
function className(window) {
  const name = Buffer.alloc(512);
  const length = GetClassNameW(window, name, name.length / 2);
  return name.subarray(0, length * 2).toString("utf16le");
}

/** The file name of the executable of the process `pid`, or null when this process may not read it. */
function executableName(pid, names) {
  if (names.has(pid)) return names.get(pid);
  let name = null;
  const process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
  if (process !== 0) {
    const path = Buffer.alloc(65536);
    const size = [path.length / 2];
    if (QueryFullProcessImageNameW(process, 0, path, size) !== 0) name = basename(path.subarray(0, size[0] * 2).toString("utf16le"));
    CloseHandle(process);
  }
  names.set(pid, name);
  return name;
}

/** The visible frame of the window `window`, or null when the desktop window manager gives none. */
function frame(window) {
  const rect = Buffer.alloc(16);
  if (DwmGetWindowAttribute(window, DWMWA_EXTENDED_FRAME_BOUNDS, rect, rect.length) !== 0) return null;
  const [left, top, right, bottom] = [0, 4, 8, 12].map((offset) => rect.readInt32LE(offset));
  return { x: left, y: top, width: right - left, height: bottom - top };
}

/** Whether the desktop window manager cloaks the window `window`, as a window of another virtual desktop. */
function cloaked(window) {
  const value = Buffer.alloc(4);
  return DwmGetWindowAttribute(window, DWMWA_CLOAKED, value, value.length) === 0 && value.readUInt32LE(0) !== 0;
}

/** The windows of the ordinary layer on the screen, front to back: `{owner, pid, frame}`. */
export function windowList() {
  const list = [];
  const names = new Map();
  const shell = GetShellWindow();
  for (let window = GetTopWindow(0); window !== 0; window = GetWindow(window, GW_HWNDNEXT)) {
    if (window === shell || IsWindowVisible(window) === 0 || IsIconic(window) !== 0) continue;
    const style = Number(BigInt.asUintN(32, BigInt(GetWindowLongPtrW(window, GWL_EXSTYLE))));
    if ((style & (WS_EX_TOPMOST | WS_EX_TOOLWINDOW)) !== 0 || cloaked(window) || DESKTOP_CLASSES.has(className(window))) continue;
    const bounds = frame(window);
    if (bounds === null || bounds.width <= 0 || bounds.height <= 0) continue;
    const pid = processOf(window);
    list.push({ owner: executableName(pid, names), pid, frame: bounds });
  }
  return list;
}
