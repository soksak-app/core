import declaration from "@soksak/workbench/workbench.json" with { type: "json" };

// The common settings that a project setting cannot override, the global setting keys of workbench.json
// (docs/spec/projects.md#persistence).
const GLOBAL_SETTING = declaration.settings.globalSetting;

// IndexedDB transactions handle duplicate projects and simultaneous changes from several windows.
export class WorkspaceStore {
  constructor(database, channel) {
    this.database = database;
    this.channel = channel;
    this.listeners = new Set();
    if (channel) channel.onmessage = () => this.changed();
  }

  static async open({ indexedDB = globalThis.indexedDB, name = "soksak", channel = true } = {}) {
    const database = await new Promise((resolve, reject) => {
      const request = indexedDB.open(name, 1);
      request.onupgradeneeded = () => {
        const projects = request.result.createObjectStore("projects", { keyPath: "id" });
        projects.createIndex("root", "root", { unique: true });
        projects.createIndex("identity", "identity", { unique: true });
        request.result.createObjectStore("settings");
      };
      request.onsuccess = () => resolve(request.result);
      request.onerror = () => reject(request.error);
      request.onblocked = () => reject(new Error("Workspace database is blocked by another window"));
    });
    return new WorkspaceStore(database, channel ? new BroadcastChannel(name) : null);
  }

  onChange(fn) { this.listeners.add(fn); return () => this.listeners.delete(fn); }
  changed() { for (const fn of this.listeners) fn(); }
  close() { this.channel?.close(); this.database.close(); }

  transaction(mode, run) {
    return new Promise((resolve, reject) => {
      const tx = this.database.transaction(["projects", "settings"], mode);
      let result;
      tx.oncomplete = () => {
        if (mode === "readwrite") { this.channel?.postMessage(null); this.changed(); }
        resolve(result);
      };
      // default: A transaction that ended with abort() has a null error, so the abort is turned into an error.
      tx.onabort = () => reject(tx.error ?? new Error("Workspace transaction was aborted"));
      tx.onerror = () => {};
      run(tx.objectStore("projects"), tx.objectStore("settings"), (value) => { result = value; });
    });
  }

  snapshot() {
    return this.transaction("readonly", (projects, settings, done) => {
      const out = { projects: [], common: {} };
      projects.getAll().onsuccess = (e) => { out.projects = e.target.result; };
      // default: IndexedDB get returns undefined for a missing key. A store that never saved common settings has empty common settings.
      settings.get("common").onsuccess = (e) => { out.common = e.target.result ?? {}; };
      settings.get("order").onsuccess = (e) => {
        // default: A store that never added a project has no order record, and its order is an empty list.
        out.order = e.target.result ?? [];
        done(out);
      };
    }).then((out) => ({ ...out, projects: out.order.map((id) => out.projects.find((p) => p.id === id)) }));
  }

  add(project) {
    return this.transaction("readwrite", (projects, settings, done) => {
      projects.index("identity").get(project.identity).onsuccess = (e) => {
        if (e.target.result) { done(e.target.result); return; }
        projects.index("root").get(project.root).onsuccess = (e) => {
          if (e.target.result) { done(e.target.result); return; }
          projects.add(project);
          // default: A store that never added a project has no order record, and its order is an empty list.
          settings.get("order").onsuccess = (e) => settings.put([...(e.target.result ?? []), project.id], "order");
          done(project);
        };
      };
    });
  }

  patch(id, patch) {
    return this.transaction("readwrite", (projects, _, done) => {
      projects.get(id).onsuccess = (e) => {
        if (!e.target.result) { done(false); return; }
        projects.put({ ...e.target.result, ...patch, id });
        done(true);
      };
    });
  }

  remove(id) {
    return this.transaction("readwrite", (projects, settings) => {
      projects.delete(id);
      // default: A store that never added a project has no order record, and its order is an empty list.
      settings.get("order").onsuccess = (e) => settings.put((e.target.result ?? []).filter((key) => key !== id), "order");
    });
  }

  move(id, delta) {
    return this.transaction("readwrite", (_, settings) => {
      settings.get("order").onsuccess = (e) => {
        // default: A store that never added a project has no order record, and its order is an empty list.
        const order = e.target.result ?? [];
        const from = order.indexOf(id), to = from + delta;
        if (from < 0 || to < 0 || to >= order.length) return;
        order.splice(from, 1); order.splice(to, 0, id);
        settings.put(order, "order");
      };
    });
  }

  /** The tab state document of the memory saver, kept under the key "tab-state", or null (docs/spec/native-host.md). */
  tabState() {
    return this.transaction("readonly", (_, settings, done) => {
      // default: IndexedDB get returns undefined for a missing key; a store that never wrote tab state has none.
      settings.get("tab-state").onsuccess = (e) => done(e.target.result ?? null);
    });
  }

  /**
   * Sets the entry of one tab, or removes it for null, and returns the size of the stored document. The write changes
   * no project or setting, so it notifies no window.
   */
  tabStatePut(tab, entry) {
    if (!tab) return Promise.reject(new Error("tab state put requires a tab"));
    return new Promise((resolve, reject) => {
      const tx = this.database.transaction(["settings"], "readwrite");
      const settings = tx.objectStore("settings");
      let bytes;
      settings.get("tab-state").onsuccess = (e) => {
        // default: a store that never wrote tab state starts from an empty document of format 1.
        const document = e.target.result ?? { format: 1, tabs: {} };
        if (document.format !== 1) { tx.abort(); reject(new Error(`tab-state: tab state format ${JSON.stringify(document.format)} is not 1`)); return; }
        if (entry === null) delete document.tabs[tab];
        else document.tabs[tab] = entry;
        bytes = new TextEncoder().encode(JSON.stringify(document)).length;
        settings.put(document, "tab-state");
      };
      tx.oncomplete = () => resolve(bytes);
      // default: A transaction that ended with abort() has a null error, so the abort is turned into an error.
      tx.onabort = () => reject(tx.error ?? new Error("Tab state transaction was aborted"));
    });
  }

  /** The session document of one tab, kept under the key "tab-session:<tab>", or null (docs/spec/native-host.md). */
  tabSession(tab) {
    if (!tab) return Promise.reject(new Error("tab session requires a tab"));
    return this.transaction("readonly", (_, settings, done) => {
      // default: IndexedDB get returns undefined for a missing key; a tab without a stored session has none.
      settings.get(`tab-session:${tab}`).onsuccess = (e) => done(e.target.result ?? null);
    });
  }

  /**
   * Replaces the session document of one tab, or removes it for null; returns its size, or null for a removal. The
   * write changes no project or setting, so it notifies no window.
   */
  tabSessionPut(tab, regions) {
    if (!tab) return Promise.reject(new Error("tab session requires a tab"));
    const document = regions === null ? null : { format: 1, regions };
    return new Promise((resolve, reject) => {
      const tx = this.database.transaction(["settings"], "readwrite");
      const settings = tx.objectStore("settings");
      if (document === null) settings.delete(`tab-session:${tab}`);
      else settings.put(document, `tab-session:${tab}`);
      tx.oncomplete = () => resolve(document === null ? null : new TextEncoder().encode(JSON.stringify(document)).length);
      // default: A transaction that ended with abort() has a null error, so the abort is turned into an error.
      tx.onabort = () => reject(tx.error ?? new Error("Tab session transaction was aborted"));
    });
  }

  /** The tabs that have a stored session, in name order. */
  tabSessions() {
    return this.transaction("readonly", (_, settings, done) => {
      settings.getAllKeys().onsuccess = (e) => done(e.target.result
        .filter((key) => typeof key === "string" && key.startsWith("tab-session:"))
        .map((key) => key.slice("tab-session:".length)).sort());
    });
  }

  settings(id, patch) {
    const globalSetting = id && GLOBAL_SETTING.find((key) => Object.hasOwn(patch, key));
    if (globalSetting) return Promise.reject(new Error(`${globalSetting} is a global setting`));
    return this.transaction("readwrite", (projects, settings) => {
      const store = id ? projects : settings;
      // default: Without an id, the common settings are changed (settings(null, patch)).
      store.get(id ?? "common").onsuccess = (e) => {
        if (id && !e.target.result) return;
        // default: A store that never saved common settings has no common settings record, so the change starts from an empty record. The project record was verified above.
        const record = e.target.result ?? {};
        const values = id ? record.settings : record;
        for (const [key, value] of Object.entries(patch)) {
          if (value === undefined) delete values[key];
          else values[key] = value;
        }
        if (id) projects.put(record);
        else settings.put(values, "common");
      };
    });
  }
}
