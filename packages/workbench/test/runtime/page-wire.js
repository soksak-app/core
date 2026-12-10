// The reader of a page-wire case. It answers the calls of the workbench page with the replies that a case records, in the order
// of the case, and delivers the notices of the case to the listeners of the page (docs/spec/cases/page-wire/README.md). The runtime
// module of the workbench tests selects it (test/runtime/index.js). The check of the case and the matching of the calls are those of
// @soksak/plugin-api/wire-case, which the view-wire reader shares.
import { isDeepStrictEqual } from "node:util";
import { createHash } from "node:crypto";
import { appendFileSync, existsSync, readFileSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { createWire, readCase } from "@soksak/plugin-api/wire-case";
import { ISSUED_ID } from "@soksak/workbench/ids.js";

/** The directory of the page-wire cases. This module lives in packages/workbench/test/runtime, four levels below the repository root. */
const CASE_DIRECTORY = new URL("../../../../docs/spec/cases/page-wire/", import.meta.url);

// The members that each state of a change step names besides its value (docs/spec/cases/page-wire/README.md).
const CHANGE_MEMBERS = {
  settings: [],
  textSize: [],
  logLevels: [],
  run: [],
  leftOut: [],
  data: ["key"],
  status: ["name"],
  frame: ["view"],
  // The workspace document of the recording: its value replaces the members that it names in the seeded workspace.
  workspace: [],
  // The window state that the host reports beside the stored files: each member replaces the member of the seeded state.
  window: [],
};
// The stored files of the workspace that a workspace change writes before its notice: each member is the stored form of one file.
const WORKSPACE_MEMBERS = ["settings", "projects", "plugin-data", "projectFiles"];
// The window state members that the host reports beside the stored files (geometry, open and settingsError of the seed).
const WINDOW_MEMBERS = ["geometry", "open", "settingsError"];

export const SHAPE = {
  // The reply that a test declares for a call of a recording, by its reply key (declareRecordedReply); undefined when none is declared.
  declaredReply(key) {
    const declared = declaredReplies.get(key);
    if (declared?.sequence === undefined) return declared;
    return declared.sequence.length > 0 ? declared.sequence.shift() : undefined;
  },
  // The calls that the page sends at its start, before a test makes a call: a release without a key never holds their replies.
  pageStartCalls: ["notificationState"],
  subject: "page",
  identity: "name",
  params: "payload",
  noticeData: "payload",
  callLabel: "a host call",
  logName: "log",
  logActions: ["clock", "batch"],
  // The fields that the page measures: a case holds the marker there, and the reader matches any non-negative number.
  measuredFields: ["micros", "us", "lastOpened", "started_at", "ts_us", "mono_ns"],
  measuredEventFields: { "workbench.log.gated": ["count"], "workbench.trace.surface.sync": ["sent", "answered"], "workbench.trace.surface.present": ["sent", "posted", "answered"] },
  timeFields: { at: "notice-at" },
  // The times that the page sends as strings: a recording names the value of the key as a page variable of type string, named by the prefix.
  // The identifiers that the page issues with issueId (packages/workbench/ids.js): the page chooses them, so a recording names them by a page variable.
  issuedId: ISSUED_ID,
  // The calls whose payload the page chooses from the declared theme and the settings: a case holds the payload as a page variable of type
  // object, named by the prefix and a number (theme-1 for setTheme), and the reader refuses a literal payload that names its case file.
  chosenPayloads: { setTheme: "theme" },
  // The values that the page chooses from the settings: a recording names the value of the call as a page variable of type string, named by the prefix.
  chosenValues: { setMenuLanguage: "language" },
  // The values that the host chooses: a case names each by its variable, and a recording declares the variables that its steps use.
  hostVariables: {
    appearance: { type: "object", example: { mode: "light" }, source: "host" },
    "tab-bytes": { type: "number", example: 2, source: "host" },
    "notices-bytes": { type: "number", example: 2, source: "host" },
  },
  // The call whose reply each host variable is: the whole result of that reply is the value that the host chose. A known reply of the
  // recording answers with the variable, so a recording writes the variable there and writes the same value in any other place as recorded.
  hostReplies: { appearance: "appearance", "tab-bytes": "workspace:tabStatePut", "notices-bytes": "workspace:noticesPut" },
  // The replies that a recording (PAGE_WIRE_RECORD=<case name>) answers with for a call that the recorded case holds no reply for.
  get recordReplies() {
    return (process.env.PAGE_WIRE_RECORD ?? "") !== "" ? knownReplies() : {};
  },
  kinds: ["call", "reply", "notice", "listen", "change", "close"],
  header: () => {},
  others: {
    change(change, where, fail, only) {
      if (!Object.hasOwn(CHANGE_MEMBERS, change.state)) fail(`${where} change must name a state of ${Object.keys(CHANGE_MEMBERS).join(", ")}`);
      only(["state", "value", "name", "surface", "key", "view", "plugin"]);
      if (!("value" in change)) fail(`${where} change must have a value`);
      if (change.state === "workspace" && (typeof change.value !== "object" || change.value === null || Array.isArray(change.value) || Object.keys(change.value).some((member) => !WORKSPACE_MEMBERS.includes(member)))) {
        fail(`${where} workspace change must hold the stored files ${WORKSPACE_MEMBERS.join(", ")}`);
      }
      // Each member of a workspace change is the stored form of its file, which the producers write before the next step.
      if (change.state === "workspace") {
        try {
          snapshotOf(change.value);
        } catch (error) {
          fail(`${where} ${error.message}`);
        }
      }
      if (change.state === "window" && (typeof change.value !== "object" || change.value === null || Array.isArray(change.value) || Object.keys(change.value).some((member) => !WINDOW_MEMBERS.includes(member)))) {
        fail(`${where} window change must hold the window state ${WINDOW_MEMBERS.join(", ")}`);
      }
      for (const member of CHANGE_MEMBERS[change.state]) {
        if (typeof change[member] !== "string" || change[member] === "") fail(`${where} change ${change.state} must name its ${member}`);
      }
    },
    close(close, where, fail, only) {
      only([]);
    },
    listen(listen, where, fail, only) {
      if (typeof listen.event !== "string" || listen.event === "") fail(`${where} listen must name an event`);
      only(["event", "error", "held", "unsubscribeError"]);
      if ("unsubscribeError" in listen && (typeof listen.unsubscribeError !== "string" || listen.unsubscribeError === "")) fail(`${where} unsubscribeError must be a non-empty string`);
      if ("unsubscribeError" in listen && "error" in listen) fail(`${where} a refused registration has no unsubscribe function`);
      if ("error" in listen && (typeof listen.error !== "string" || listen.error === "")) fail(`${where} error must be a non-empty string`);
      if ("held" in listen && listen.held !== true) fail(`${where} held must be true when it is present`);
    },
  },
};

/**
 * Opens the case of the name for the page. The returned host answers each call of the page with the reply of the next step of the case.
 *
 * The calls of the host method log are matched in their own order among the log steps of the case, and every other call in its order
 * among the other steps; a call of either stream that deviates fails.
 *
 * calls holds each call that the page sent, in order, as {name, payload} and as {name, payload, cids} when the call carried identifiers; a
 * test compares it with the calls it expects. A call that differs from the next step of the case rejects with the difference and is kept
 * in the failures. A value of a call that names a page variable matches any value of the type of the variable; the first value binds the
 * variable, and each later use must equal it. A held reply settles when the test calls release(key). deliverNotice plays the next step, which
 * must be a notice, and calls each listener that the page registered for its event with its payload. A case without a listen step
 * answers each registration of the page at once; a case with a listen step answers each registration with the next step, which must be
 * the listen step of the event: it resolves with the unsubscribe, or it rejects with the error of the step, and a held step settles when
 * the test calls release(key). unsubscribed lists the events whose listener the page removed. finish throws when a failure
 * happened, when a step of the case was not played or when a held reply was not released.
 */
// The replies of the host calls that a case may filter (the member filter of the case, docs/spec/cases/page-wire/README.md). The reply of
// notificationState is the one recorded by docs/spec/cases/page-wire/plane-placeholder-error.json (steps 2 and 3), and the reply of
// setTheme is the one recorded by docs/spec/cases/page-wire/background-sessions-context.json (steps 14 and 15), and the reply of
// setMenuLanguage is the one recorded by docs/spec/cases/page-wire/home-folders-remove.json.
const FILTERED_REPLIES = {
  notificationState: { authorization: "notDetermined", error: null },
  setTheme: null,
  setMenuLanguage: null,
};

// The cases whose replies a recording may use. Each reply is taken from the first step pair of its call name (or name and discriminator, the
// action or the kind of the payload) and keeps the example values of its variables. A call that none of them answers is refused by the recording.
// background-sessions-context.json is the source of the workspace replies (snapshot and patch): workspace payloads name their discriminator as kind.
const RECORD_SOURCES = ["source-origins-ingress.json", "setup-parts-read.json", "window-sidebar-unset-session.json", "settings-debug-switch.json", "settings-start.json", "keyboard-dialog.json", "folder-probe.json", "background-sessions-context.json"];

// The end of the string that starts at the quote at index start: the index after its closing quote.
function stringEnd(text, start) {
  let index = start + 1;
  while (text[index] !== "\"") index += text[index] === "\\" ? 2 : 1;
  return index + 1;
}

// The end of the JSON value that starts at index start of a case file.
function valueEnd(text, start) {
  if (text[start] === "\"") return stringEnd(text, start);
  if (text[start] !== "{" && text[start] !== "[") {
    let index = start;
    while (index < text.length && !",}]\n".includes(text[index])) index += 1;
    return index;
  }
  let depth = 0;
  for (let index = start; index < text.length; index += 1) {
    if (text[index] === "\"") index = stringEnd(text, index) - 1;
    else if (text[index] === "{" || text[index] === "[") depth += 1;
    else if (text[index] === "}" || text[index] === "]") {
      depth -= 1;
      if (depth === 0) return index + 1;
    }
  }
  throw new Error("a case file holds an unclosed value");
}

// The members of the top-level object of a case file: the key, the line where the member starts, and the span of its value.
function topLevelMembers(text) {
  const members = [];
  let depth = 0;
  let index = 0;
  while (index < text.length) {
    const char = text[index];
    if (char === "\"") {
      const end = stringEnd(text, index);
      if (depth === 1) {
        let colon = end;
        while (/\s/.test(text[colon])) colon += 1;
        if (text[colon] === ":") {
          let start = colon + 1;
          while (/\s/.test(text[start])) start += 1;
          const member = { key: JSON.parse(text.slice(index, end)), lineStart: text.lastIndexOf("\n", index) + 1, start, end: valueEnd(text, start) };
          members.push(member);
          index = member.end;
          continue;
        }
      }
      index = end;
      continue;
    }
    if (char === "{" || char === "[") depth += 1;
    else if (char === "}" || char === "]") depth -= 1;
    index += 1;
  }
  return members;
}

// The text of a case file in which each member of the written case holds its new value and each member that the file lacks is inserted
// before the steps. Every other byte of the file stays as it is, so a recording changes only the members that it writes.
export function rewriteCase(text, written) {
  // Every edit keeps the offsets of the original text: the edits apply from the last offset to the first, so an edit never moves
  // the offset of an edit that is applied after it.
  const members = topLevelMembers(text);
  const indentOf = (member) => /^\s*/.exec(text.slice(member.lineStart))[0];
  const render = (value, indent) => JSON.stringify(value, null, 2).replaceAll("\n", `\n${indent}`);
  const edits = [];
  for (const member of members) {
    if (!Object.hasOwn(written, member.key)) continue;
    edits.push({ from: member.start, to: member.end, text: render(written[member.key], indentOf(member)) });
  }
  const steps = members.find((member) => member.key === "steps");
  const missing = Object.keys(written).filter((key) => !members.some((member) => member.key === key));
  if (missing.length > 0) {
    if (steps === undefined) throw new Error("a case file without a steps member cannot take a recording");
    const indent = indentOf(steps);
    const inserted = missing.map((key) => `${indent}"${key}": ${render(written[key], indent)},\n`).join("");
    edits.push({ from: steps.lineStart, to: steps.lineStart, text: inserted });
  }
  let out = text;
  for (const edit of edits.sort((a, b) => b.from - a.from)) out = out.slice(0, edit.from) + edit.text + out.slice(edit.to);
  return out;
}

function substituteExamples(value, variables) {
  if (typeof value === "string" && /^\$[a-z][a-z0-9-]*$/.test(value)) return structuredClone(variables[value.slice(1)].example);
  if (Array.isArray(value)) return value.map((item) => substituteExamples(item, variables));
  if (value !== null && typeof value === "object") return Object.fromEntries(Object.entries(value).map(([key, item]) => [key, substituteExamples(item, variables)]));
  return value;
}

// The workspace that a recording answers from, seeded by the test that starts the page (startSettingsTab), and the replies that the test declares
// for the calls of the recording. The seed is the first snapshot of the recording; each patch that the recording answers changes it, so a
// later snapshot holds the patch. Both are empty until the recording that a test opens, and only a recording reads them.
let storedWorkspace = null;
const declaredReplies = new Map();
// The snapshots that the next snapshot calls of a recording answer, in the order of the calls (declareNextSnapshotReply).
const declaredSnapshots = [];

/**
 * Declares the reply of each call of a recording whose reply key is `key` (the name, or the name with its discriminator). An array declares
 * a sequence: the calls with the key take its replies in order, and the calls after its last reply are answered by the host.
 */
export function declareRecordedReply(key, reply) {
  // A function is the reply of each call as a function of the call, such as the folder that a folder check asks for.
  declaredReplies.set(key, Array.isArray(reply) ? { sequence: structuredClone(reply) } : typeof reply === "function" ? reply : structuredClone(reply));
}

function knownReplies() {
  // notificationState, pluginsState and sidecarsOutdated have a fixed reply of the page (the reply of the first case, and the plugin list).
  const replies = {
    notificationState: { result: { authorization: "notDetermined", error: null } },
    pluginsState: { result: { registry: null, index: null, installed: { plugins: {}, sidecars: {} } } },
    sidecarsOutdated: { result: [] },
    // The host returns a null window state only when the window is maximized, fullscreen or minimized.
    windowState: { result: null },
  };
  // appearance is the reply of the host variable appearance, whose example is the mode that the host reports.
  replies.appearance = { result: "$appearance" };
  // tabState follows the document of tab-state.json: null before the first put, then the document of the puts of this recording. A put
  // changes one entry (a null entry removes it) and replies with the size of the written file, the host variable tab-bytes.
  let tabDocument = null;
  replies["workspace:tabState"] = () => ({ result: structuredClone(tabDocument) });
  replies["workspace:tabStatePut"] = (sent) => {
    const { tab, entry } = sent.payload;
    const tabs = { ...(tabDocument?.tabs ?? {}) };
    if (entry === undefined || entry === null) delete tabs[tab];
    else tabs[tab] = entry;
    tabDocument = { format: 1, tabs };
    return { result: "$tab-bytes" };
  };
  // A recording holds no sidecar session, so a retained set closes none (sidecarsRetain replies the count of the sessions that it closed).
  replies.sidecarsRetain = () => ({ result: { closed: 0 } });
  // The removal of a project is confirmed by the window and its release has no value (the reply of the page's host calls).
  // The window geometry is the geometry member of the seeded document (null when the test seeds none).
  replies.windowState = () => ({ result: storedWorkspace === null || storedWorkspace.geometry === undefined ? null : structuredClone(storedWorkspace.geometry) });
  // The projects whose ownership projectShown has committed in this recording, until projectRelease releases them.
  const committed = new Set();
  replies.projectRemoveAsk = () => ({ result: true });
  replies.projectRelease = (sent) => {
    committed.delete(sent.payload);
    return { result: null };
  };
  // A folder check of a seeded project answers its root and identity, as the host reads them from the folder; a folder that no seeded
  // project names has no known reply, so the test declares it.
  replies.projectFolder = (sent) => {
    const project = storedWorkspace?.projects.find((item) => item.root === sent.payload);
    return project === undefined ? undefined : { result: { root: project.root, identity: project.identity } };
  };
  // The window of a recording owns every project that it opens, as the host of one window does (projects.go ProjectOpen): an open of a
  // project that projectShown has not committed reserves it and answers staged true, and an open of a committed project answers staged
  // false. A test of another owner declares its reply.
  replies.projectOpen = (sent) => ({ result: { local: true, staged: !committed.has(sent.payload.id) } });
  // A publication of the shown project commits its ownership and answers null, as the host answers it.
  replies.projectShown = (sent) => {
    if (sent.payload?.project) committed.add(sent.payload.project.id);
    return { result: null };
  };
  // A removal of a project takes it out of the seeded workspace; a removal of an unknown project answers null, as workspace.go does.
  replies["workspace:remove"] = (sent) => {
    if (storedWorkspace === null) return { result: true };
    const index = storedWorkspace.projects.findIndex((item) => item.id === sent.payload.id);
    if (index < 0) return { result: null };
    storedWorkspace.projects.splice(index, 1);
    return { result: true };
  };
  // notices follow the document of notices.json (format 2): null before the first put, then the document of the puts of this recording. A put
  // replies with the size of the written file, the host variable notices-bytes (workspace.go putNotices).
  let noticesDocument = null;
  // The host answers the motion call of the page with the override of the window, which is null when the window has none.
  replies.motion = () => ({ result: { reduce: null } });
  replies["workspace:notices"] = () => ({ result: structuredClone(noticesDocument) });
  replies["workspace:noticesPut"] = (sent) => {
    noticesDocument = { format: 2, notices: structuredClone(sent.payload.notices) };
    return { result: "$notices-bytes" };
  };
  for (const file of RECORD_SOURCES) {
    const kase = readCase(CASE_DIRECTORY, file.replace(/\.json$/, ""), SHAPE);
    const variables = kase.variables ?? {};
    kase.steps.forEach((step, index) => {
      if (!("call" in step) || !("reply" in (kase.steps[index + 1] ?? {}))) return;
      // The key is the call name with the discriminator that the wire matches replies by (replyKey in wire-case.js): the action, else the kind.
      const discriminator = step.call[SHAPE.params]?.action ?? step.call[SHAPE.params]?.kind;
      const key = discriminator === undefined ? step.call.name : `${step.call.name}:${discriminator}`;
      if (!Object.hasOwn(replies, key)) replies[key] = substituteExamples(kase.steps[index + 1].reply, variables);
    });
  }
  // The host calls that answer with no result: a call that returns only an error answers null (the host handlers of workspace, bindings and windows).
  // A placement answers the rect of the card, which the window aligns; the page sends the rect of the window, so the answer is that rect.
  // The surface calls of a page (document, image, composition and view calls) that succeed with no result: the host handlers of the surface calls
  // (documents.go, bindings.go) return nothing for them, and the recorded cases answer them with null. A recording declares a value for a call with a result.
  // The tab session query of a view answers null, as the shared case view-calls-composition-calls records it.
  for (const key of ["windowReady", "overlayUpdate", "overlayHide", "compositionDeclare", "compositionPlace", "debugFollow", "viewReply", "viewEvent", "documentAttach", "documentLoad", "documentZoom", "documentPost", "documentDetach", "documentUnsubscribe", "imageAttach", "imageFocus", "imageCaret", "imageText", "imageDetach", "workspace:tabSession"]) replies[key] ??= { result: null };
  // The host stores the session file of a tab and answers the write with null.
  replies["workspace:tabSessionPut"] ??= { result: null };
  // The tab session files follow the puts of this recording, as workspace.go stores them: a put writes the file of its tab, a null
  // regions removes it, tabSession reads it (null when absent), and tabSessions lists the tabs that have a file in name order.
  const tabSessions = new Map();
  const putReply = replies["workspace:tabSessionPut"];
  replies["workspace:tabSessionPut"] = (sent) => {
    const { tab, regions } = sent.payload;
    if (regions === null || regions === undefined) tabSessions.delete(tab);
    else tabSessions.set(tab, structuredClone(regions));
    return typeof putReply === "function" ? putReply(sent) : putReply;
  };
  replies["workspace:tabSession"] = (sent) => ({ result: tabSessions.has(sent.payload.tab) ? structuredClone(tabSessions.get(sent.payload.tab)) : null });
  replies["workspace:tabSessions"] = () => ({ result: [...tabSessions.keys()].sort() });
  // A recording writes no tab file, so its host lists no folder of tab files and answers a removal and a move of a folder with null, as
  // workspace.go answers them (docs/spec/projects.md#persistence).
  replies["workspace:tabFiles"] ??= { result: [] };
  replies["workspace:tabFilesRemove"] ??= { result: null };
  replies["workspace:tabFilesMove"] ??= { result: null };
  replies.overlayPlace ??= (sent) => ({ result: structuredClone(sent.payload.rect) });
  // A modal answers the rect that it is shown at, which the window aligns from the sent rect, as modals.go OverlayShow does.
  replies.overlayShow ??= (sent) => ({ result: structuredClone(sent.payload.rect) });
  // The focus of a surface returns only an error (bindings.go SurfaceFocus), so it answers null.
  replies.surfaceFocus ??= { result: null };
  // The snapshot and the patch of a seeded recording: the seed is the stored workspace, and patch answers true only for a project of it, as
  // workspace.go answers (a patch of an unknown project is false). Without a seed, the reply of the source cases answers.
  // Without a seed the host holds an empty directory: snapshot returns the empty document of workspace.go snapshot, and a patch of any
  // project is false, since no project is stored.
  const emptySnapshot = { result: { projects: [], common: {}, pluginData: {}, open: [] } };
  const sourceSnapshot = replies["workspace:snapshot"] ?? emptySnapshot;
  const sourcePatch = replies["workspace:patch"] ?? { result: false };
  replies["workspace:snapshot"] = () => {
    if (declaredSnapshots.length > 0) return { result: declaredSnapshots.shift() };
    return storedWorkspace === null ? sourceSnapshot : { result: structuredClone(storedWorkspace) };
  };
  replies["workspace:patch"] = (sent) => {
    if (storedWorkspace === null) return sourcePatch;
    const project = storedWorkspace.projects.find((item) => item.id === sent.payload.id);
    if (project === undefined) return { result: false };
    Object.assign(project, structuredClone(sent.payload.patch));
    return { result: true };
  };
  // A settings write has the reply that the test declares (a refusal of the store), else the reply of the source cases.
  const sourceSettings = replies["workspace:settings"];
  // A settings write stores its patch and removes its keys in the scope it names, then answers with the source reply, so the next
  // snapshot shows it: the common scope (no id) in the stored workspace, a project scope (id) in that project's settings. A declared
  // refusal answers instead of the write.
  replies["workspace:settings"] = (sent) => {
    const declared = declaredReplies.get("workspace:settings");
    if (declared !== undefined) return declared;
    // The source reply answers the write, and the write is stored when the reply is a success, so the next snapshot shows the patch.
    const answer = sourceSettings ?? { result: null };
    if ("result" in answer) {
      storedWorkspace ??= { projects: [], common: {}, pluginData: {}, open: [] };
      const target = sent.payload.id ? storedWorkspace.projects.find((item) => item.id === sent.payload.id)?.settings : storedWorkspace.common;
      if (target !== undefined) {
        Object.assign(target, structuredClone(sent.payload.patch ?? {}));
        for (const key of sent.payload.remove ?? []) delete target[key];
      }
    }
    return answer;
  };
  return replies;
}

// The snapshot that the host answers for the stored documents of the workspace (workspace.go snapshot): the common settings without their
// format, the projects of projects.json, the plugin data, and the projects that windows hold open, none before a window opens one. The workspace member of a case and a seed hold the stored forms, each with its
// format (docs/spec/cases/page-wire/README.md#members), and a document of another format is refused.
function snapshotOf(workspace) {
  if (workspace === null || typeof workspace !== "object") throw new Error("seedWorkspace requires the stored documents of the workspace");
  const { settings, projects, "plugin-data": pluginData, projectFiles } = workspace;
  const unknown = Object.keys(workspace).filter((member) => !WORKSPACE_MEMBERS.includes(member));
  if (unknown.length > 0) throw new Error(`seedWorkspace: unknown member ${unknown.join(", ")}`);
  for (const [root, files] of Object.entries(projectFiles ?? {})) {
    for (const [file, text] of Object.entries(files)) {
      if (typeof text !== "string") throw new Error(`seedWorkspace: projectFiles ${root} ${file} must be the stored text of the file`);
    }
  }
  if (settings !== undefined && settings.format !== 1) throw new Error("seedWorkspace: settings format must be 1");
  if (projects !== undefined && (projects.format !== 5 || !Array.isArray(projects.projects))) throw new Error("seedWorkspace: projects format must be 5");
  if (pluginData !== undefined && pluginData.format !== 1) throw new Error("seedWorkspace: plugin-data format must be 1");
  const { format: _settingsFormat, ...common } = settings ?? {};
  return structuredClone({ common, projects: projects?.projects ?? [], pluginData: pluginData?.plugins ?? {}, open: [] });
}

// The members of the snapshot that the stored documents of a workspace change replace: common for settings, projects for projects and
// pluginData for plugin-data.
function snapshotMembers(documents) {
  const snapshot = snapshotOf(documents);
  return Object.fromEntries([["settings", "common"], ["projects", "projects"], ["plugin-data", "pluginData"]]
    .filter(([file]) => documents[file] !== undefined).map(([, member]) => [member, snapshot[member]]));
}

// The start case of a run case (its start member names a case of the same directory with no start member of its own).
function composeStart(own, directory) {
  if (typeof own.start !== "string" || own.start === "") throw new Error(`${own.name}: start must name a start case`);
  const start = readCase(directory, own.start, SHAPE);
  if (start.start !== undefined) throw new Error(`${own.name}: the start case ${own.start} names a start case of its own`);
  // A case holds no start steps of its own: its first steps must not repeat the steps of the start case.
  if (start.steps.length > 0 && isDeepStrictEqual(own.steps.slice(0, start.steps.length), start.steps)) throw new Error(`${own.name}: the case copies the steps of its start case ${own.start}, which the start member plays`);
  // The steps of the start case play in the case, so a case whose start case needs a window needs a window.
  const window = start.window === true ? { window: true } : {};
  return { ...own, ...window, steps: [...start.steps, ...own.steps], variables: { ...start.variables, ...(own.variables ?? {}) }, filter: own.filter ?? start.filter };
}

// Writes a file through a temporary file in the same folder and renames it over the file, so a reader sees the old or the new content, never a part.
function writeFileAtomic(file, text) {
  const path = fileURLToPath(file);
  const temporary = `${path}.${process.pid}.tmp`;
  try {
    writeFileSync(temporary, text);
    renameSync(temporary, path);
  } catch (error) {
    rmSync(temporary, { force: true });
    throw error;
  }
}

// The JSON text of a value with the keys of each object in sorted order, so equal values have equal text.
function canonicalJson(value) {
  if (Array.isArray(value)) return `[${value.map(canonicalJson).join(",")}]`;
  if (value !== null && typeof value === "object") return `{${Object.keys(value).sort().map((key) => `${JSON.stringify(key)}:${canonicalJson(value[key])}`).join(",")}}`;
  return JSON.stringify(value);
}

// The notice that the test gives, without the workspace that its stored change carries.
const withoutWorkspace = (notice) => Object.fromEntries(Object.entries(notice).filter(([key]) => key !== "workspace"));

/**
 * The name of the start case that the recording of the case `caseName` writes for its steps and variables: start-<hash>, where hash is the
 * first eight hex digits of the SHA-256 of the canonical JSON of the case name, the steps and the variables that the steps use. The case
 * name is part of the hash, so two tests with equal start content write two start cases.
 */
export function startCaseName(caseName, steps, variables) {
  const stepText = JSON.stringify(steps);
  const used = Object.fromEntries(Object.entries(variables).filter(([variable]) => stepText.includes(`"$${variable}"`)));
  return `start-${createHash("sha256").update(canonicalJson({ case: caseName, steps, variables: used })).digest("hex").slice(0, 8)}`;
}

// The start case of the steps and the variables that the recording of the case caseName names before the mark. No name depends on the other
// files of the folder, and a start case of other content under the same name is a hash collision. The name is the hash of the canonical
// content, so content is compared in its canonical form: a stored start case of equal content in another key order is kept as it is.
function startCaseOf(directory, caseName, steps, variables, pendingStarts) {
  const stepText = JSON.stringify(steps);
  const used = Object.fromEntries(Object.entries(variables).filter(([variable]) => stepText.includes(`"$${variable}"`)));
  const name = startCaseName(caseName, steps, variables);
  const variableMembers = Object.keys(used).length === 0 ? {} : { variables: used };
  // A producer without windows runs only the calls log and workspace, so a start with any other call needs a window
  // (docs/spec/cases/page-wire/README.md#members).
  const window = steps.some((step) => step.call !== undefined && step.call.name !== "log" && step.call.name !== "workspace") ? { window: true } : {};
  const kase = { name, description: "The page start of the tests that compose it, written by PAGE_WIRE_RECORD.", replay: true, ...window, steps, ...variableMembers };
  const text = `${JSON.stringify(kase, null, 2)}\n`;
  const collision = `${name}: a start case of other content holds the name, which is the hash of its steps and variables; the hash collides`;
  const content = canonicalJson(kase);
  if (pendingStarts.has(name) && canonicalJson(JSON.parse(pendingStarts.get(name))) !== content) throw new Error(collision);
  const file = new URL(`${name}.json`, directory);
  if (existsSync(file)) {
    if (canonicalJson(JSON.parse(readFileSync(file, "utf8"))) !== content) throw new Error(collision);
    return name;
  }
  pendingStarts.set(name, text);
  return name;
}

// The test that records each case file in this run, as the call site of its opening. A case is the record of one test: a second test that
// records the same file fails at its opening and writes nothing.
const recordedBy = new Map();

// The first stack line of the caller of the page wire, outside the runtime: the test that opened the page.
// The call stack outside the runtime, innermost first: the call site of a deliverNotice() and each caller of the function that makes it.
const callerFrames = () => new Error().stack.split("\n").filter((line) => line.trim().startsWith("at ") && !/runtime[\/\\](page-wire|index)\.js/.test(line)).map((line) => line.trim().slice(3));
const openedAt = () => new Error().stack.split("\n").find((line) => line.trim().startsWith("at ") && !/runtime[\/\\](page-wire|index)\.js/.test(line))?.trim().slice(3) ?? "an unknown caller";

// `directory` is the case directory; the tests of the recorder pass a directory of their own, and every other caller uses the committed cases.
// The names of the cases whose wire is open and not finished, in the order of their opening. A recording that starts while another wire is open
// would take the calls of the page work that the earlier test left running (see the finished calls of openPageWire).
const openWires = new Map();
// The number of cases opened so far: a case records its number when it opens, so a test can close the cases that it opened.
let openedCount = 0;

// Closes every wire that is still open, in the order of their opening. The runtime calls it after each test, so a test that fails before
// it finishes its case closes the case: the next recording then starts, and a recording writes the steps of the calls that the page sent.
export function openWireMark() {
  return openedCount;
}

// Closes the open cases that were opened after the mark (openWireMark), in the order of their opening. Cases opened before the mark are left open.
export async function closeOpenWires(mark = 0) {
  for (const open of [...openWires.values()]) {
    if (open.opened > mark) await open.close();
  }
}

// Finishes the open recordings, in the order of their opening, so that a recording which a file opens outside any test is written. The runtime
// calls it when a file ends; a case of a replay is left to the test that holds it.
export async function closeOpenRecordings() {
  for (const open of [...openWires.values()]) {
    if (open.recording) await open.close();
  }
}

// The run list (PAGE_WIRE_RECORD_LIST, a path outside the repository): one line per case file that a test opens (open <path>), that a recording
// writes (write <path>) or leaves unwritten because its wire recorded no call (skip <path>). The batch recorder attributes each case to the
// test files that list its path.
function listCase(kind, caseFile) {
  const list = process.env.PAGE_WIRE_RECORD_LIST;
  if (list) appendFileSync(list, `${kind} ${fileURLToPath(caseFile)}\n`);
}

// Whether this test process runs only the tests that a pattern or the only flag selects: node passes those options to each test file.
function selectedRun() {
  return process.execArgv.some((option) => /^--test-(name-pattern|skip-pattern|only)\b/.test(option));
}

export function openPageWire(name, directory = CASE_DIRECTORY) {
  // A recording (PAGE_WIRE_RECORD=<case name>, or PAGE_WIRE_RECORD=* for every case that the test opens) writes the case. Every other
  // case of the run replays, so a test file that opens several cases records one of them without a refusal from the others.
  const target = process.env.PAGE_WIRE_RECORD ?? "";
  const recording = target === "*" || target === name;
  if (recording && openWires.size > 0) {
    throw new Error(`the recording of ${JSON.stringify(name)} starts while ${[...openWires.keys()].map((open) => JSON.stringify(open)).join(", ")} ${openWires.size === 1 ? "is" : "are"} not finished: each test that opens a case calls its finish()`);
  }
  const caseFile = new URL(`${name}.json`, directory);
  if (recording) {
    storedWorkspace = null;
    declaredReplies.clear();
    declaredSnapshots.length = 0;
  }
  listCase("open", caseFile);
  // A recording starts from the case of the name, or from an empty case when the file does not exist yet.
  const own = recording && !existsSync(caseFile)
    ? { name, description: "Recorded page calls, written by PAGE_WIRE_RECORD.", replay: true, steps: [] }
    : readCase(directory, name, SHAPE);
  // A case with a start member plays the steps of the start case before its own steps; its variables are the start's and its own.
  const kase = own.start === undefined ? own : composeStart(own, directory);
  // A recording writes the calls after the steps of the start case, under the start member of the run case. markStart sets the start member
  // and the start length of a recording that has no start member, or whose start differs from the steps recorded before the mark.
  let start = own.start;
  let startLength = own.start === undefined ? 0 : readCase(directory, own.start, SHAPE).steps.length;
  // The steps that the recording reproduces with the variables of the case: the own steps, aligned with the steps after the start length.
  let oldSteps = own.steps ?? [];
  // The start cases that a recording creates and the text of its case file. Both are written when the recording finishes without a failure.
  const pendingStarts = new Map();
  let pendingCase = null;
  if (recording) {
    const first = recordedBy.get(caseFile.href);
    const here = openedAt();
    if (first !== undefined) throw new Error(`${name}: ${caseFile.pathname} is recorded by a second test of this run; the first recorded it at ${first}, the second at ${here}. A case is the record of one test.`);
    recordedBy.set(caseFile.href, here);
  }
  if (kase.filter !== undefined && !Array.isArray(kase.filter)) throw new Error(`${name}: filter must be a list of call names`);
  for (const callName of kase.filter ?? []) {
    if (!Object.hasOwn(FILTERED_REPLIES, callName)) throw new Error(`${name}: filter names ${callName}, which the reader does not answer`);
  }
  // A filtered call is answered with its reply and is neither matched with a step nor counted in calls.
  const filtered = new Set(kase.filter ?? []);
  // Only the recorded case answers the calls that it holds no reply for. Every other case replays against its own steps.
  const wire = createWire(name, kase, recording ? SHAPE : { ...SHAPE, recordReplies: {}, selectedRun: selectedRun() });
  const calls = [];
  // Computes the case file of a recording: the steps that the recording wrote since the start case, with the variables of the recording.
  const computeRecording = () => {
    // The steps keep the variables of the case that they reproduce; a generated identifier is declared only when a written step uses it.
    const steps = wire.keptSteps(oldSteps, startLength);
    const stepText = JSON.stringify(steps);
    const generated = Object.fromEntries(Object.entries(wire.recordedVariables).filter(([variable]) => stepText.includes(`"$${variable}"`)));
    // The host variables that the steps use are declared with the shape's example, so the case names the value that the host chooses.
    const hosted = Object.fromEntries(Object.entries(SHAPE.hostVariables).filter(([variable]) => stepText.includes(`"$${variable}"`)));
    const used = { ...generated, ...hosted };
    // The case keeps the variables of its earlier recording that the steps still use; a variable of this run replaces the earlier one of its name.
    // The variables of the earlier recording that the steps still use keep their names; each takes the value that its steps hold in this run.
    const kept = Object.fromEntries(Object.entries(own.variables ?? {}).filter(([variable]) => stepText.includes(`"$${variable}"`))
      .map(([variable, spec]) => [variable, wire.keptValues[variable] === undefined ? spec : { ...spec, example: wire.keptValues[variable] }]));
    const merged = { ...kept, ...used };
    for (const [variable, example] of Object.entries(wire.keptValues)) if (merged[variable] !== undefined) merged[variable] = { ...merged[variable], example };
    // The start case declares its own variables, and the case replays both sets by name: a variable of this case that has the name of a start
    // variable with another value is renamed, so one name never binds two values.
    const startFile = start === undefined ? undefined : new URL(`${start}.json`, directory);
    const startText = start === undefined ? undefined : (pendingStarts.get(start) ?? (existsSync(startFile) ? readFileSync(startFile, "utf8") : undefined));
    const startVariables = startText === undefined ? {} : (JSON.parse(startText).variables ?? {});
    const taken = new Set([...Object.keys(merged), ...Object.keys(startVariables)]);
    let writtenSteps = steps;
    for (const name of Object.keys(merged)) {
      if (startVariables[name] === undefined || isDeepStrictEqual(startVariables[name].example, merged[name].example)) continue;
      let index = 1;
      while (taken.has(`${name.replace(/-\d+$/, "")}-${index}`)) index += 1;
      const fresh = `${name.replace(/-\d+$/, "")}-${index}`;
      taken.add(fresh);
      writtenSteps = JSON.parse(JSON.stringify(writtenSteps).replaceAll(`"$${name}"`, `"$${fresh}"`));
      merged[fresh] = merged[name];
      delete merged[name];
    }
    // A file without variables keeps none; a file with variables writes its member, so an earlier variable that the steps no longer use is removed.
    const variables = Object.keys(merged).length === 0 && own.variables === undefined ? {} : { variables: merged };
    // The replay flag and the reason of the case stay as they are; the members keep the order of the committed cases.
    const written = { name, description: kase.description, replay: own.replay, ...(own.reason === undefined ? {} : { reason: own.reason }), ...(start === undefined ? {} : { start }), steps: writtenSteps, ...variables };
    const text = existsSync(caseFile) ? readFileSync(caseFile, "utf8") : "";
    pendingCase = text === "" ? `${JSON.stringify(written, null, 2)}\n` : rewriteCase(text, written);
  };
  // The listeners of the page, by event.
  const listeners = new Map();

  // Set by finish: a call after it belongs to page work that outlived its test, which the next test would otherwise record or answer.
  let finished = false;
  const call = (callName, payload, options) => {
    if (finished) return Promise.reject(new Error(`the page called ${JSON.stringify(callName)} of the case ${JSON.stringify(name)} after its test finished the case: page work of an earlier test is still running`));
    if (filtered.has(callName)) return Promise.resolve(FILTERED_REPLIES[callName]);
    const sent = wire.onTheWire({ name: callName, payload, cids: options?.cids });
    calls.push(sent);
    const outcome = wire.match(sent);
    // A refusal settles on a later turn of the event loop, so a page that asks again after each refusal cannot starve the timers of the test.
    if (outcome.error) return new Promise((resolve, reject) => setImmediate(reject, outcome.error));
    const { reply, index } = outcome;
    const settle = (resolve, reject) => ("error" in reply ? reject(new Error(reply.error)) : resolve(wire.substitute(reply.result)));
    if (reply.held) return new Promise((resolve, reject) => wire.hold(index, callName, () => settle(resolve, reject)));
    return new Promise(settle);
  };

  // A case that records a registration of a listener records every registration of the page.
  const recordsListeners = kase.steps.some((step) => "listen" in step);

  // The events whose listener the page removed, in the order of the removals.
  const unsubscribed = [];

  const on = (event, listener) => {
    wire.trace(`step ${wire.cursor}: listen ${JSON.stringify(event)}`);
    // unsubscribeError is the text of the error that the unsubscribe function of the registration throws after it removed the listener.
    const register = (unsubscribeError) => {
      if (!listeners.has(event)) listeners.set(event, new Set());
      listeners.get(event).add(listener);
      return () => {
        listeners.get(event).delete(listener);
        unsubscribed.push(event);
        if (unsubscribeError !== undefined) throw new Error(unsubscribeError);
      };
    };
    // A recording records the registrations of the page once the test declares a listen key, so a case that is absent is written from them.
    const declaresListens = recording && [...declaredReplies.keys()].some((key) => key.startsWith("listen:"));
    if (!recordsListeners && !declaresListens) return Promise.resolve(register());
    // The answer of a registration by its listen step: a refused step rejects with its error, an accepted one registers the listener, and a
    // held step settles when the test releases it (wire.hold).
    const answer = (listen, index) => {
      const settle = (resolve, reject) => ("error" in listen ? reject(new Error(listen.error)) : resolve(register(listen.unsubscribeError)));
      if (listen.held) return new Promise((resolve, reject) => wire.hold(index, event, () => settle(resolve, reject)));
      return new Promise(settle);
    };
    // A recording answers a registration with the reply that the test declares for its listen key (listen:<event>, declareReply), as the
    // recording answers a call with its declared reply. The declared members are held, error and unsubscribeError; a registration with no
    // declaration is accepted. The case is written from the declaration, and no committed case is read for a listen.
    if (recording) {
      const declared = SHAPE.declaredReply(`listen:${event}`) ?? {};
      const unknown = Object.keys(declared).filter((key) => !["held", "error", "unsubscribeError"].includes(key));
      if (unknown.length > 0) return Promise.reject(wire.fail(`the listen declaration of ${JSON.stringify(event)} has the members ${unknown.join(", ")}, which a listen step does not hold`));
      const listen = { event, ...declared };
      wire.recordListen(listen);
      return answer(listen, -1);
    }
    const index = wire.cursor;
    const step = wire.peek();
    if (!step) return Promise.reject(wire.fail(`the page registered a listener of ${JSON.stringify(event)} after the last step of the case`));
    if (!("listen" in step)) return Promise.reject(wire.fail(`the page registered a listener of ${JSON.stringify(event)} where the case has ${JSON.stringify(step)}`));
    if (step.listen.event !== event) return Promise.reject(wire.fail(`step ${index}: the case expects a listener of ${JSON.stringify(step.listen.event)}, the page registered ${JSON.stringify(event)}`));
    wire.advance();
    return answer(step.listen, index);
  };

  // Finishing waits for the log flush of the page, so a batch that the page sends at its end is matched before the case ends. The
  // flush runs first, while the page still sends through the wire; the case then finishes and writes its recording. A recording writes
  // its start cases and its case only when wire.finish reports no failure, so a refused recording leaves the files as they were.
  const finishWire = async () => {
    const { flushEvents } = await import("@soksak/workbench/page-log.js");
    await flushEvents();
    finished = true;
    openWires.delete(name);
    if (recording) computeRecording();
    const result = await wire.finish();
    // A recording whose wire recorded no call of the case writes neither the case nor its start cases: the test did not drive the case,
    // so the committed case keeps its steps. The run list names the case as skip, and the batch recorder reports it.
    if (recording && wire.recorded.length === 0) {
      listCase("skip", caseFile);
    } else if (recording) {
      for (const [start, text] of pendingStarts) {
        writeFileAtomic(new URL(`${start}.json`, directory), text);
        listCase("write", new URL(`${start}.json`, directory));
      }
      writeFileAtomic(caseFile, pendingCase);
      listCase("write", caseFile);
    }
    return result;
  };
  // The end of the page start, marked once per wire. A replay checks the steps that it played against the start member of the case. A
  // recording with the start steps as its first steps keeps the start member; any other recording names a start case that holds the steps
  // recorded before the mark, and writes the steps after the mark under that start member.
  let marked = false;
  const markStart = () => {
    if (marked) throw new Error(`${name}: markStart is called twice`);
    marked = true;
    if (!recording) {
      // A start case holds the page start as its own steps and names no start case: the start ends after all of them.
      if (own.start === undefined) throw new Error(`${name}: the test starts the page, so the case names its start case in start`);
      if (!wire.reachesStart(startLength)) throw new Error(`${name}: the start ended after ${wire.cursor} steps, and the start case ${own.start} holds ${startLength}`);
      return;
    }
    const recorded = wire.recorded.slice();
    // A mark that follows no recorded call has no start steps: the case then has no start member, and a start member of the case must name
    // a start case without steps, since the mark records none of its steps.
    if (recorded.length === 0) {
      if (start !== undefined && readCase(directory, start, SHAPE).steps.length > 0) throw new Error(`${name}: the mark follows no recorded call, but the start case ${start} holds steps`);
      startLength = 0;
      return;
    }
    // The steps recorded before the mark match the start case when they reproduce its steps, with its variables kept where they match.
    const startSteps = start === undefined ? undefined : readCase(directory, start, SHAPE).steps;
    if (startSteps !== undefined && isDeepStrictEqual(wire.keptSteps(startSteps, 0), startSteps)) {
      startLength = recorded.length;
    } else {
      // The composed case holds the variables of the earlier start case and of the case, so a variable that a kept start step uses is declared.
      start = startCaseOf(directory, name, recorded, { ...(kase.variables ?? {}), ...wire.recordedVariables, ...SHAPE.hostVariables }, pendingStarts);
      startLength = recorded.length;
      // A case without a start member holds all its steps; the steps after the mark are the ones that follow its start length.
      if (own.start === undefined) oldSteps = (own.steps ?? []).slice(startLength);
    }
  };
  openedCount += 1;
  openWires.set(name, { opened: openedCount, recording, close: finishWire });

  return {
    call,
    on,
    calls,
    /** Seeds the stored workspace of a recording with the snapshot that the test starts the page with. */
    seedWorkspace({ geometry, open, settingsError, ...documents }) {
      storedWorkspace = snapshotOf(documents);
      // The window state of the seed (the geometry, the open tabs and a refused settings file) is not a stored document: the host reports it beside them.
      for (const [key, value] of Object.entries({ geometry, open, settingsError })) if (value !== undefined) storedWorkspace[key] = structuredClone(value);
      // Each seeded project root is a seeded value: the page receives the root, and a recording writes it as root-<id>.
      for (const project of storedWorkspace.projects) wire.seedVariable(`root-${project.id}`, { type: "string", example: project.root });
    },
    /**
     * Changes the stored workspace of a recording, as a write of another program to the stored files does: `update` receives the seeded
     * snapshot and changes it in place, and the later snapshots and patches of the recording answer from it. A replay plays the replies of
     * the case, so it ignores the change.
     */
    writeStoredWorkspace(update) {
      if (!recording) return;
      if (storedWorkspace === null) throw wire.fail("writeStoredWorkspace requires a seeded workspace");
      update(storedWorkspace);
    },
    /** Declares the stored snapshot that the next snapshot call of a recording answers, such as the snapshot after the host refused a file. */
    declareNextSnapshotReply(snapshot) {
      declaredSnapshots.push(structuredClone(snapshot));
    },
    /** Declares the reply of every settings write of a recording, such as the refusal of the store. */
    /** Declares the reply of each call of a recording whose reply key is `key`, such as `ping` or `workspace:snapshot`. */
    declareReply(key, reply) {
      declareRecordedReply(key, reply);
    },
    declareSettingsReply(reply) {
      declaredReplies.set("workspace:settings", structuredClone(reply));
    },
    unsubscribed,
    /** Settles the held reply or held registration that the key names (the oldest one without a key). */
    release: wire.release,
    holdNext: wire.holdNext,
    /** Plays the next step, which must be a change, and returns a copy of its object for the test to apply to the state of the window. */
    change(change) {
      if (change === undefined) throw wire.fail("change requires the change that the test makes");
      if (recording) {
        wire.recordChange(change);
        // A change replaces the members it names in the workspace that the recording answers from, so later reads hold the change.
        if (storedWorkspace !== null && change.state === "workspace") Object.assign(storedWorkspace, snapshotMembers(change.value));
        if (storedWorkspace !== null && change.state === "window") Object.assign(storedWorkspace, structuredClone(change.value));
        return structuredClone(change);
      }
      const step = wire.peek();
      if (!step || !("change" in step)) throw wire.fail(`change found ${step ? JSON.stringify(step) : "no further step"} at step ${wire.cursor}`);
      const found = wire.changeDiffers(change);
      if (found) throw wire.fail(found);
      wire.advance();
      return structuredClone(step.change);
    },
    /** Plays the next step, which must be a close step, at the point where the test closes the view. The page sends no call for it. */
    close() {
      if (recording) {
        wire.recordClose();
        return;
      }
      const step = wire.peek();
      if (!step || !("close" in step)) throw wire.fail(`close found ${step ? JSON.stringify(step) : "no further step"} at step ${wire.cursor}`);
      wire.advance();
    },
    /**
     * Delivers a notice to the listeners of its event. A recording writes the notice that the test gives, so it needs the event and
     * payload. A replay plays the next step, which must be a notice, and checks the notice that the test gives against it.
     */
    deliverNotice(notice) {
      if (recording) {
        if (notice === undefined) throw wire.fail("deliverNotice records a notice only when the test gives its event and payload");
        const registered = [...(listeners.get(notice.event) ?? [])];
        if (registered.length === 0) throw wire.fail(`the page has no listener of the notice ${notice.event}`);
        // The stored change of the workspace is written before the notice that it causes (docs/spec/cases/page-wire/README.md#steps).
        if (notice.workspace !== undefined) {
          wire.recordChange({ state: "workspace", value: notice.workspace });
          if (storedWorkspace !== null) Object.assign(storedWorkspace, snapshotMembers(notice.workspace));
        }
        wire.recordNotice(withoutWorkspace(notice));
        for (const listener of registered) listener(structuredClone(notice.payload));
        return;
      }
      // A notice that names a workspace plays the stored change of the workspace before the notice, and the change must be the one given.
      if (notice?.workspace !== undefined) {
        const change = wire.peek();
        if (!change || !("change" in change)) throw wire.fail(`deliverNotice found ${change ? JSON.stringify(change) : "no further step"} at step ${wire.cursor}`);
        const found = wire.changeDiffers({ state: "workspace", value: notice.workspace });
        if (found) throw wire.fail(found);
        wire.advance();
      }
      const step = wire.peek();
      if (!step || !("notice" in step)) throw wire.fail(`deliverNotice found ${step ? JSON.stringify(step) : "no further step"} at step ${wire.cursor}`);
      const { event } = step.notice;
      if (notice !== undefined) {
        const found = wire.noticeDiffers(withoutWorkspace(notice));
        if (found) throw wire.fail(found);
      }
      const registered = [...(listeners.get(event) ?? [])];
      if (registered.length === 0) throw wire.fail(`step ${wire.cursor}: the page has no listener of the notice ${event}`);
      wire.advance();
      // Diagnostic of the test sources (docs/spec/cases/page-wire/README.md): PAGE_WIRE_NOTICE_LOG names a file that receives, for each
      // deliverNotice() without an argument, the call site and the event and payload of the notice that the replay plays.
      if (notice === undefined && process.env.PAGE_WIRE_NOTICE_LOG) appendFileSync(process.env.PAGE_WIRE_NOTICE_LOG, `${JSON.stringify({ frames: callerFrames(), event, payload: wire.substitute(step.notice.payload) })}\n`);
      for (const listener of registered) listener(wire.substitute(step.notice.payload));
    },
    markStart,
    finish: finishWire,
    failed: wire.failed,
  };
}
