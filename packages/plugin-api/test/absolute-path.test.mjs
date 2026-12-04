// An absolute path of an operating system is judged by one text rule that accepts the absolute form of every system that a host runs
// on, because a page cannot read the system of the host (docs/spec/hosts.md#absolute-paths).
import assert from "node:assert/strict";
import test from "node:test";
import { isAbsolutePath, isSettingFolder, validateInstalledPlugins } from "../index.js";

const ABSOLUTE = ["/", "/home/a/plugins/alpha/1.0.0", "/\\", "C:\\", "C:\\Users\\a\\plugins\\alpha\\1.0.0", "d:/work", "\\\\server\\share\\plugins",
  "\\\\?\\C:\\Users\\a\\plugins"];
const NOT_ABSOLUTE = ["", "plugins/alpha/1.0.0", "plugins\\alpha", "./alpha", "~/alpha", "C:", "C:plugins", "//server/share", "/C:/x",
  "\\\\", "\\\\\\server", "\\alpha", "/a\u0000b", "C:\\a\u0000b"];

test("an absolute path is the absolute form of a POSIX system or of Windows", () => {
  for (const path of ABSOLUTE) assert.equal(isAbsolutePath(path), true, `${JSON.stringify(path)} was refused`);
  for (const path of NOT_ABSOLUTE) assert.equal(isAbsolutePath(path), false, `${JSON.stringify(path)} was accepted`);
  for (const value of [null, undefined, 7, ["/a"]]) assert.equal(isAbsolutePath(value), false, `${JSON.stringify(value)} was accepted`);
});

test("an installed plugin takes the folder of a host on a POSIX system or on Windows", () => {
  const manifest = { id: "alpha", maker: "soksak fixtures", name: "Alpha", description: "검사용.",
    sections: [{ id: "alpha.list", name: "List", composition: { kind: "view", page: "ui/page.html" }, height: "fill" }] };
  const plugin = (folder) => ({ id: "alpha", package: "plugin-alpha", version: "1.0.0", folder, manifest });
  for (const folder of ABSOLUTE) {
    assert.deepEqual(validateInstalledPlugins({ plugins: [plugin(folder)] }), [plugin(folder)], `the folder ${JSON.stringify(folder)} was refused`);
  }
  for (const folder of NOT_ABSOLUTE) {
    assert.throws(() => validateInstalledPlugins({ plugins: [plugin(folder)] }),
      /^Error: installed-plugins\.json: plugin alpha folder must be an absolute path$/, `the folder ${JSON.stringify(folder)} was accepted`);
  }
});

test("a Folder setting value is an absolute path of a POSIX system or of Windows, or a path that starts with ~/", () => {
  for (const value of [...ABSOLUTE, "~/Work"]) assert.equal(isSettingFolder(value), true, `${JSON.stringify(value)} was refused`);
  for (const value of [...NOT_ABSOLUTE.filter((path) => path !== "~/alpha"), "~\\Work", `C:\\${"a".repeat(2046)}`]) {
    assert.equal(isSettingFolder(value), false, `${JSON.stringify(value)} was accepted`);
  }
});
