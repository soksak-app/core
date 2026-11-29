// The window of the settings tab for the tests: the document of index.html, the settings store in memory, and the core commands of
// core-exposure.js. The tab opens through core.settings.open and is mounted into its container, as the tab strip does in the window.
import { readFileSync } from "node:fs";
import { after } from "node:test";
import { JSDOM } from "jsdom";
import { pageMemorySaver } from "./memory-saver.mjs";
import { registerFinish, registerStart, selectPageWire, startPage } from "@soksak/runtime";
import { HostWorkspaceStore } from "../../host-store.js";

/**
 * The default case of a settings tab start: the case of the test, or, for a start that a module makes with no test context, the case of
 * the test file that calls it, since the window of a module serves each test of its file.
 */
export function settingsStartCase(t) {
  if (t) return `settings-start-${caseSlug(t.name)}`;
  // The first frame of the call stack that names a test file is the test file that starts the window.
  for (const frame of new Error().stack.split("\n")) {
    const match = frame.match(/([^/\\\s(]+)\.test\.mjs:\d+/);
    if (match) return `settings-start-${match[1]}`;
  }
  throw new Error("a settings tab start with no test context must run in a test file");
}

/** The file-name part of a test name: lower case words joined by hyphens, at most 80 characters. */
function caseSlug(name) {
  return name.toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-+|-+$/g, "").slice(0, 80).replace(/-+$/, "");
}

/**
 * Starts the window. setup(settings) runs before the settings store connects, so a test can declare plugin settings.
 * connect false leaves the settings store unconnected, for a test whose page-wire case answers the first host call itself.
 * wireCase names the page-wire case of the start. By default a test has its own case, settings-start-<test name>, so a test records its own
 * seed in its own start case; a window that a module starts with no test context (t null) has the case settings-start-<test file name>.
 * A run case with the member start of its start case holds the calls that its test sends after the start.
 * setup may return {common, projects}, the stored snapshot of the window.
 * Returns {registry, core, settings, memory, run, status, control}.
 */
async function startSettingsTabPage(t, { setup = () => {}, connect = true, project = null, refuse = null, wireCase = null } = {}) {
  const caseName = wireCase ?? settingsStartCase(t);
  // The address names the project of the window, as the window of a project does.
  const url = project === null ? "http://localhost/" : `http://localhost/?project=${encodeURIComponent(project)}`;
  const dom = new JSDOM(readFileSync(new URL("../../index.html", import.meta.url), "utf8"), { url });
  dom.window.matchMedia = (query) => ({ media: query, matches: true, addEventListener: () => {}, removeEventListener: () => {} });
  // The page runs its timers as a browser page does: its timers end with the page. The global timers hold the handles that the window
  // has armed, and closing the window clears them and restores the timers of the test process. jsdom itself schedules with the global
  // timers, so the wrappers call the timers of Node.
  const nodeTimers = { setTimeout: globalThis.setTimeout, clearTimeout: globalThis.clearTimeout, setInterval: globalThis.setInterval, clearInterval: globalThis.clearInterval };
  const live = new Set();
  globalThis.setTimeout = (callback, ms, ...args) => {
    const handle = nodeTimers.setTimeout(() => { live.delete(handle); callback(...args); }, ms);
    live.add(handle);
    return handle;
  };
  globalThis.clearTimeout = (handle) => { live.delete(handle); nodeTimers.clearTimeout(handle); };
  globalThis.setInterval = (callback, ms, ...args) => {
    const handle = nodeTimers.setInterval(() => callback(...args), ms);
    live.add(handle);
    return handle;
  };
  globalThis.clearInterval = (handle) => { live.delete(handle); nodeTimers.clearInterval(handle); };
  const close = () => {
    dom.window.close();
    for (const handle of live) {
      nodeTimers.clearTimeout(handle);
      nodeTimers.clearInterval(handle);
    }
    live.clear();
    Object.assign(globalThis, nodeTimers);
  };
  globalThis.window = dom.window;
  globalThis.document = dom.window.document;
  // jsdom has no layout, so it has no scrollIntoView; the scroll of a picker is drawn in a window check, and this stub only lets the picker open.
  dom.window.Element.prototype.scrollIntoView = function scrollIntoView() {};
  globalThis.location = dom.window.location;
  globalThis.getComputedStyle = dom.window.getComputedStyle.bind(dom.window);
  globalThis.CSS = dom.window.CSS;
  globalThis.Element = dom.window.Element;
  globalThis.addEventListener = dom.window.addEventListener.bind(dom.window);
  globalThis.PointerEvent = dom.window.PointerEvent;
  globalThis.MouseEvent = dom.window.MouseEvent;
  globalThis.ErrorEvent = dom.window.ErrorEvent;
  globalThis.dispatchEvent = dom.window.dispatchEvent.bind(dom.window);

  const memory = { common: {}, projects: [], refusals: 0 };
  // A start with a connected store is a real page start: the page reads the appearance of the system and then applies the theme and the
  // menu language (docs/spec/projects.md#shared-appearance). The host calls of the start are the case settings-start (docs/spec/cases/page-wire/README.md).
  const startWire = connect ? selectPageWire(caseName) : null;
  // The teardown awaits the log events of the page before the window closes and before the start case finishes, so a batch that the page
  // sends at its end is matched inside the test (packages/workbench/page-log.js flushEvents).
  // A start outside a test (t is null) finishes at the end of the file: node:test runs the file-level after hook once every test ran.
  const finishTab = async () => {
    // The page sends its start calls when the tests have finished their last await, so the case ends after one turn of the event loop.
    await new Promise((resolve) => setImmediate(resolve));
    const { flushEvents } = await import("../../page-log.js");
    await flushEvents();
    dom.window.close();
    if (startWire) await startWire.finish();
  };
  if (t) t.after(finishTab);
  else registerFinish(finishTab);
  const settings = await import("../../settings.js");
  // setup may return the stored snapshot {common, projects} that the store holds at the start.
  Object.assign(memory, (await setup(settings)) ?? {});
  // The window starts the project list from the start document, which the project title of the scope reads.
  if (memory.projects.length > 0) {
    const open = project === null ? [] : [project];
    (await import("../../projects.js")).begin({ common: structuredClone(memory.common), projects: structuredClone(memory.projects), open });
  }
  // The settings of the project of the window are the snapshot's project overrides over the common values.
  if (project !== null) settings.beginSettings({ common: structuredClone(memory.common), projects: structuredClone(memory.projects) }, project);
  const { registry } = await import("../../exposure.js");
  registry.declare("core", JSON.parse(readFileSync(new URL("../../exposure.json", import.meta.url), "utf8")).exposes);
  if (connect) {
    // The store is the one of the native host: its calls go to the page wire, and the case holds their replies. The snapshot that the test
    // starts with is the seed of a recording, and a refused write is a declared reply of the case (docs/spec/cases/page-wire/README.md).
    startWire.seedWorkspace({ settings: { format: 1, ...structuredClone(memory.common) }, "plugin-data": { format: 1, plugins: {} }, projects: { format: 4, projects: structuredClone(memory.projects) } });
    if (refuse !== null) startWire.declareSettingsReply({ error: refuse });
    const storage = new HostWorkspaceStore(startWire);
    await startPage(startWire, storage, await import("../../projects.js"), {});
  }
  const core = await import("../../core-exposure.js");
  await core.installCoreExposure({
    memorySaver: await pageMemorySaver(),
    home: { state: () => null }, renames: { state: () => null }, chrome: () => null, drawn: async () => {},
  });
  // The window reads the plugin state of the host at its start (installed-plugins.js, followPluginChanges), the first read and the outdated
  // sidecars; the plugin rows are listed only from that state. The change subscription and its apply are not part of the start here.
  if (connect) {
    const { pluginOperations } = await import("../../installed-plugins.js");
    await pluginOperations.refresh();
    await pluginOperations.refreshOutdated();
  }
  const run = (name, params = {}) => registry.run(name, params);
  /** The status of the core, read as a surface reads it. */
  const status = async (name) => {
    const reply = await registry.handle({ id: 1, method: "status.get", params: { name } });
    if (reply.error) throw new Error(reply.error.message);
    return reply.result;
  };
  /** The control of the tab with the element name, optionally with its key or its index among the matches. */
  const control = (name, index = 0) => document.querySelectorAll(`[data-expose="${name}"]`)[index] ?? null;
  return { registry, core, settings, memory, run, status, control, document };
}

/**
 * Starts the settings tab of a test. The start is registered with the runtime at the call, before its first await, so the file-level after hook
 * of the runtime awaits it before the page-wire cases of the file finish (test/runtime/index.js).
 */
export function startSettingsTab(t, options) {
  const start = startSettingsTabPage(t, options);
  registerStart(start.then(() => {}, () => {}));
  return start;
}

/** Opens the settings tab and mounts its content into the container of the window. */
export async function openSettingsTab(ctx) {
  await ctx.run("core.settings.open");
  ctx.core.mountSettingsTab(document.getElementById("settingsTab"));
}
