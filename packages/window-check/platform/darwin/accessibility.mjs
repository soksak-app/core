// The accessibility elements of the windows of a process on macOS for accessibility.mjs: the JavaScript of osascript reads the
// Accessibility permission of this process and, through System Events, the role of each window of the process and of each element in
// it. accessibility.mjs loads this module on macOS.
import { execFileSync } from "node:child_process";
import { systemCommand } from "../platform.mjs";

// Runs a script as osascript JavaScript and returns the JSON result.
function jxa(body) {
  const script = `ObjC.import("ApplicationServices");
function run(argv) { const input = JSON.parse(argv[0]); ${body} }`;
  return (input = {}) => {
    const output = execFileSync(...systemCommand("automationScript", [script, input]), { encoding: "utf8" });
    return output.trim() === "" ? null : JSON.parse(output);
  };
}

const permission = jxa(`return JSON.stringify($.AXIsProcessTrusted());`);

/** Whether the process that runs this script has the Accessibility permission; it reads the permission and asks for nothing. */
export function trusted() {
  return permission();
}

const roles = jxa(`
const found = Application("System Events").processes.whose({ unixId: input.pid });
if (found.length === 0) return JSON.stringify(null);
const windows = found[0].windows();
const roles = [];
for (const window of windows) {
  roles.push(window.role());
  for (const element of window.entireContents()) roles.push(element.role());
}
return JSON.stringify({ windows: windows.length, roles });`);

/** The number of the windows of the process `pid` and the role of each window and of each element in it, or null without the process. */
export function windowRoles({ pid }) {
  return roles({ pid });
}
