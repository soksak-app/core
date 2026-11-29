// Loads a new copy of the page modules of the workbench for each window that a test simulates. The modules of the page and of
// the plugin API keep their state for the life of the process, and a page that starts in a new window starts with that state
// empty. Each call copies the sources of packages/workbench (without test/ and node_modules) and of packages/plugin-api into a
// folder of this process, and imports the modules from the copy. The @soksak/plugin-api of the copy resolves to the copy, and
// the other packages resolve to the installed packages, so @soksak/runtime stays the one runtime of the process that selects the
// page-wire case of each window.
import { cpSync, existsSync, lstatSync, mkdirSync, mkdtempSync, readdirSync, rmSync, symlinkSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { pathToFileURL, fileURLToPath } from "node:url";

const workbench = fileURLToPath(new URL("../..", import.meta.url));
// The sources of the plugin API are the installed package of the workbench, resolved by its declared name.
const pluginApi = dirname(fileURLToPath(import.meta.resolve("@soksak/plugin-api/package.json")));
const testFolder = join(workbench, "test");
const folders = [];

process.on("exit", () => {
  for (const folder of folders) rmSync(folder, { recursive: true, force: true });
});

/** Links each installed entry of `from` into `to`, except the names in `copied`, which the copy provides itself. */
function linkInstalled(from, to, copied) {
  mkdirSync(to, { recursive: true });
  for (const name of readdirSync(from)) {
    if (copied(name)) continue;
    symlinkSync(join(from, name), join(to, name));
  }
}

/**
 * Returns the namespaces of the page modules named in `names`, loaded from a new copy of the sources. Each call is one window.
 * @param {string[]} names module file names relative to packages/workbench, such as "projects.js".
 */
export async function loadWindowModules(names) {
  const folder = mkdtempSync(join(tmpdir(), "soksak-window-"));
  folders.push(folder);
  const copyWorkbench = join(folder, "workbench");
  const copyPluginApi = join(folder, "plugin-api");
  cpSync(workbench, copyWorkbench, { recursive: true, filter: (path) => path !== join(workbench, "node_modules") && path !== testFolder });
  cpSync(pluginApi, copyPluginApi, { recursive: true, filter: (path) => path !== join(pluginApi, "node_modules") });
  // The installed packages of the workbench, linked as they are, except the copied plugin API.
  const installed = join(workbench, "node_modules");
  const scoped = join(installed, "@soksak");
  linkInstalled(installed, join(copyWorkbench, "node_modules"), (name) => name === "@soksak");
  mkdirSync(join(copyWorkbench, "node_modules", "@soksak"), { recursive: true });
  for (const name of readdirSync(scoped)) {
    const target = name === "plugin-api" ? copyPluginApi : join(scoped, name);
    symlinkSync(target, join(copyWorkbench, "node_modules", "@soksak", name));
  }
  // The copied plugin API reads the installed packages of the repository the same way.
  const pluginInstalled = join(pluginApi, "node_modules");
  if (existsSync(pluginInstalled) && lstatSync(pluginInstalled).isDirectory()) linkInstalled(pluginInstalled, join(copyPluginApi, "node_modules"), () => false);
  const modules = {};
  for (const name of names) modules[name] = await import(pathToFileURL(join(copyWorkbench, name)).href);
  return modules;
}
