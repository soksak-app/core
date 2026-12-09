// Checks the older stored formats of the main page (docs/spec/plugins.md#older-stored-formats): a read that asks for the stored entry
// answers an entry of a lower format as {format, declared, value}, and runtime.data.migrate stores the migrated value only over the
// entry that the plugin read. Each row of docs/spec/cases/stored-format/entries.json runs through the view call answer of the page.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";

const dom = new JSDOM("<body></body>", { url: "https://example.test/" });
globalThis.window = dom.window;
globalThis.document = dom.window.document;
globalThis.dispatchEvent = (event) => dom.window.dispatchEvent(event);
globalThis.ErrorEvent = dom.window.ErrorEvent;

const CASE = JSON.parse(readFileSync(new URL("../../../docs/spec/cases/stored-format/entries.json", import.meta.url), "utf8"));
const { answerViewCall } = await import("@soksak/plugin-api/view-answer");
const { storedState } = await import("../stored-state.js");
const { configureData, declareProjectData, viewDataOf } = await import("../plugin-data.js");

const PLUGIN = "aged";
const PROJECT = { id: "p1", root: "/work/p1" };
const TAB = "tab-aged";
const OVERLAY = "overlay/tab-aged/aged.gui";

// The project data and the plugin keys that the store holds. The plugin store answers a migration as the hosts do: it stores the entry only
// over an entry of the format from whose value equals base (docs/spec/plugins.md#plugin-data).
const projectData = new Map();
const pluginKeys = new Map();
configureData({
  data: {
    get: (id, plugin) => projectData.get(`${id}/${plugin}`) ?? {},
    set: async (id, plugin, key, entry) => { projectData.set(`${id}/${plugin}`, { ...projectData.get(`${id}/${plugin}`), [key]: entry }); },
    plugin: {
      get: (plugin) => pluginKeys.get(plugin) ?? {},
      put: async (plugin, key, entry, base, fallback, from) => {
        const standing = (pluginKeys.get(plugin) ?? {})[key];
        if (from !== undefined) {
          if (standing?.format !== from || JSON.stringify(standing.value) !== JSON.stringify(base)) return false;
        } else if (base !== undefined && JSON.stringify(standing?.value ?? fallback) !== JSON.stringify(base)) {
          return false;
        }
        pluginKeys.set(plugin, { ...pluginKeys.get(plugin), [key]: entry });
        return true;
      },
    },
  },
});
declareProjectData(PLUGIN, {
  note: { schema: CASE.schema, default: "none", format: CASE.declared },
  shared: { schema: CASE.schema, default: "none", format: CASE.declared, scope: "plugin" },
});

/** Places stored, an entry or null, as the stored entry of the key of the subject. */
function place(subject, stored) {
  const holder = subject === "shared" ? pluginKeys : projectData;
  const id = subject === "shared" ? PLUGIN : `${PROJECT.id}/${PLUGIN}`;
  const keys = { ...holder.get(id) };
  if (stored === null) delete keys[subject];
  else keys[subject] = structuredClone(stored);
  holder.set(id, keys);
}

/** The stored entry of the key of the subject, or null. */
function standing(subject) {
  const keys = subject === "shared" ? pluginKeys.get(PLUGIN) : projectData.get(`${PROJECT.id}/${PLUGIN}`);
  return keys?.[subject] ?? null;
}

/** The view call answer of a view of the plugin on surface, with the tab state, the overlay state and the data of the page. */
function answer(command, params, { surface = TAB, tabEntry = null } = {}) {
  const store = { entry: (id) => (tabEntry !== null && id === surface ? { state: tabEntry } : null), write() {} };
  const declaration = { format: CASE.declared, maxBytes: 4096 };
  const state = (owner) => storedState(store, surface, owner, declaration, () => false);
  return answerViewCall({ id: 1, command, params }, {
    plugin: PLUGIN,
    surface,
    pending: new Map(),
    emitEvent() {},
    startProject: () => PROJECT,
    tab: surface === TAB ? { state: state(`tab ${surface}`) } : {},
    overlay: surface === OVERLAY ? { state: state(`tab overlay ${surface}`) } : {},
    runtime: {
      dependsOn: () => false,
      data: { of: (project, owner) => viewDataOf(project, owner) },
      subscribe: { data: async () => {} },
    },
  });
}

/** The outcome of a call: {answer} when it answered, {error} with the message when it failed, so a row fails by its assertion. */
const outcome = (call) => Promise.resolve().then(call).then((answered) => ({ answer: answered }), (error) => ({ error: error.message }));

/** The read of a row on a subject, and the refusal of that subject for a refused format. */
const reads = {
  tab: { read: (entry, stored) => answer("tab.state.read", entry ? { entry: true } : null, { tabEntry: stored }),
    refusal: (format) => `tab ${TAB} state format ${format} is not ${CASE.declared}` },
  overlay: { read: (entry, stored) => answer("overlay.state.read", entry ? { entry: true } : null, { surface: OVERLAY, tabEntry: stored }),
    refusal: (format) => `tab overlay ${OVERLAY} state format ${format} is not ${CASE.declared}` },
  note: { read: (entry, stored) => { place("note", stored); return answer("runtime.data.get", entry ? { key: "note", entry: true } : { key: "note" }); },
    refusal: (format) => `project ${PROJECT.id} plugin ${PLUGIN} data note: stored format ${format} is not declared format ${CASE.declared}` },
  shared: { read: (entry, stored) => { place("shared", stored); return answer("runtime.data.get", entry ? { key: "shared", entry: true } : { key: "shared" }); },
    refusal: (format) => `plugin ${PLUGIN} data shared: stored format ${format} is not declared format ${CASE.declared}` },
};

// contract: stored-format.passes-lower-entries
test("a read with entry answers the stored entry up to the declared format, and a read without it answers as before", async () => {
  for (const [subject, { read, refusal }] of Object.entries(reads)) {
    for (const row of CASE.reads) {
      const what = `${subject} ${JSON.stringify(row)}`;
      const expected = row.refused === undefined ? { answer: row.answer } : { error: refusal(row.refused) };
      assert.deepEqual(await outcome(() => read(row.entry, row.stored)), expected, what);
    }
  }
});

// contract: stored-format.passes-lower-entries
test("runtime.data.migrate stores the migrated value only over the entry that the plugin read", async () => {
  for (const subject of ["note", "shared"]) {
    for (const row of CASE.migrations) {
      const what = `${subject} ${JSON.stringify(row)}`;
      place(subject, row.standing);
      const params = { key: subject, from: row.from, value: row.value, ...(Object.hasOwn(row, "base") ? { base: row.base } : {}) };
      const expected = row.error === undefined ? { answer: row.answer } : { error: row.error.replace("<plugin>", PLUGIN).replace("<key>", subject) };
      assert.deepEqual(await outcome(() => answer("runtime.data.migrate", params)), expected, what);
      assert.deepEqual(standing(subject), row.stored, what);
    }
  }
});

test("a read with entry of the data of a dependency is refused, since only its plugin migrates it", async () => {
  await assert.rejects(async () => answerViewCall({ id: 1, command: "runtime.data.get", params: { key: "note", plugin: "other", entry: true } }, {
    plugin: PLUGIN, surface: TAB, pending: new Map(), emitEvent() {}, startProject: () => PROJECT,
    runtime: { dependsOn: () => true, data: { of: (project, owner) => viewDataOf(project, owner) }, subscribe: { data: async () => {} } },
  }), { message: "view call runtime.data.get other: only other migrates its data" });
});

test("a read refuses an entry option that is not a boolean", async () => {
  await assert.rejects(async () => answer("tab.state.read", { entry: "yes" }), { message: "view call tab.state.read entry must be a boolean" });
  await assert.rejects(async () => answer("runtime.data.get", { key: "note", entry: 1 }), { message: "view call runtime.data.get entry must be a boolean" });
});
