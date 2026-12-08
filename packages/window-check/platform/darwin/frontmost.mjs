// The active application and the window list of macOS for frontmost.mjs: the JavaScript of osascript reads the frontmost application
// of NSWorkspace and the windows of the ordinary layer of CGWindowListCopyWindowInfo. frontmost.mjs loads this module on macOS.
import { execFileSync } from "node:child_process";
import { systemCommand } from "../platform.mjs";

// Runs a script with the JavaScript of osascript and returns the JSON result.
function jxa(body) {
  const script = `ObjC.import("AppKit");
function run(argv) { const input = JSON.parse(argv[0]); ${body} }`;
  return (input = {}) => {
    const output = execFileSync(...systemCommand("automationScript", [script, input]), { encoding: "utf8" });
    return output.trim() === "" ? null : JSON.parse(output);
  };
}

const frontmost = jxa(`
const app = $.NSWorkspace.sharedWorkspace.frontmostApplication;
return JSON.stringify(app.isNil() ? null : {
  pid: app.processIdentifier,
  name: ObjC.unwrap(app.localizedName) ?? null,
  bundle: ObjC.unwrap(app.bundleIdentifier) ?? null
});`);

/** The process number of the application that is active now, or null when no application is. */
export function frontmostProcess() {
  return frontmost()?.pid ?? null;
}

// The windows of the ordinary layer on the screen, front to back.
const windows = jxa(`
ObjC.import("CoreGraphics");
const list = ObjC.deepUnwrap(ObjC.castRefToObject($.CGWindowListCopyWindowInfo(1 | 16, 0))).filter((item) => item.kCGWindowLayer === 0);
return JSON.stringify(list.map((item) => ({ owner: item.kCGWindowOwnerName, pid: item.kCGWindowOwnerPID,
  frame: { x: item.kCGWindowBounds.X, y: item.kCGWindowBounds.Y, width: item.kCGWindowBounds.Width, height: item.kCGWindowBounds.Height } })));`);

/** The windows of the ordinary layer on the screen, front to back: `{owner, pid, frame}`. */
export function windowList() {
  return windows();
}
