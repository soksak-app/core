// The reader of the plugin UI protocol (docs/spec/plugin-ui.md): it checks the messages ui.state, ui.patch and
// ui.rows.reply of a service and applies them to the surface state that core holds. The Go sok (ui_protocol.go) and
// the Rust sok (ui_protocol.rs) hold the same rules; the three replay docs/spec/cases/plugin-ui-protocol.json.
// A refusal throws an Error whose message is the text of the spec and leaves the surface state as it was.

/** The vocabulary version of core, `vocabulary` of docs/spec/plugin-ui.json. */
export const UI_VOCABULARY = "1.0";

/** The caps of docs/spec/plugin-ui.json. */
export const UI_CAPS = Object.freeze({ nodes: 5000, stateBytes: 4194304, patchOps: 4096, windowRows: 512 });

const MAX_INTEGER = 9007199254740991;
const LIST_NAME = /^[a-z0-9][a-z0-9-]{0,63}$/;
const STATE_PARAMS = "view call ui.state params must be {surface, revision, state, lists?}";
const PATCH_PARAMS = "view call ui.patch params must be {surface, base, revision, ops}";
const ROWS_PARAMS = "view call ui.rows.reply params must be {surface, list, revision, from, rows}";
const OP_MEMBERS = {
  add: ["op", "path", "value"],
  remove: ["op", "path"],
  replace: ["op", "path", "value"],
  move: ["op", "from", "path"],
  "rows.insert": ["op", "list", "at", "rows"],
  "rows.remove": ["op", "list", "at", "count"],
  "rows.set": ["op", "list", "key", "value"],
};

class OpError extends Error {}

/** A refusal of a message: `reason` is the key that core.ui.load counts, `message` the text of the spec. */
export class UiRefusal extends Error {
  constructor(reason, text) {
    super(text);
    this.reason = reason;
  }
}
const refuse = (reason, text) => new UiRefusal(reason, text);

/** A new surface state: revision 0, an empty state, no list, live. */
export function newUiSurface() {
  return { revision: 0, state: {}, lists: {}, inert: false };
}

const isObject = (value) => value !== null && typeof value === "object" && !Array.isArray(value);
const isCount = (value) => Number.isSafeInteger(value) && value >= 0 && value <= MAX_INTEGER;
const hasExactly = (value, required, optional = []) => {
  if (!isObject(value)) return false;
  for (const name of required) if (!Object.hasOwn(value, name)) return false;
  for (const name of Object.keys(value)) if (!required.includes(name) && !optional.includes(name)) return false;
  return true;
};
const isRow = (row) => hasExactly(row, ["key", "value"]) && typeof row.key === "string";
const byCodePoint = (a, b) => {
  const left = [...a];
  const right = [...b];
  for (let i = 0; i < Math.min(left.length, right.length); i++) {
    const difference = left[i].codePointAt(0) - right[i].codePointAt(0);
    if (difference !== 0) return difference;
  }
  return left.length - right.length;
};
const sortedNames = (object) => Object.keys(object).sort(byCodePoint);

/** The number of UTF-8 bytes of a text; a lone surrogate counts 3, as its replacement character. */
function utf8Length(text) {
  let bytes = 0;
  for (const character of text) {
    const point = character.codePointAt(0);
    bytes += point < 0x80 ? 1 : point < 0x800 ? 2 : point < 0x10000 ? 3 : 4;
  }
  return bytes;
}

/** The size of a JSON value by the counting rule of plugin-ui.md "Caps". */
export function uiValueSize(value) {
  if (value === null || value === true) return 4;
  if (value === false) return 5;
  if (typeof value === "number") return 8;
  if (typeof value === "string") return 2 + utf8Length(value);
  if (Array.isArray(value)) {
    let size = 2 + Math.max(0, value.length - 1);
    for (const element of value) size += uiValueSize(element);
    return size;
  }
  const names = Object.keys(value);
  let size = 2 + Math.max(0, names.length - 1);
  for (const name of names) size += 2 + utf8Length(name) + 1 + uiValueSize(value[name]);
  return size;
}

/** The bytes of a surface state: its state and the key and value of each held row. */
export function uiSurfaceBytes(surface) {
  let size = uiValueSize(surface.state);
  for (const name of Object.keys(surface.lists)) {
    for (const row of surface.lists[name].rows) size += 2 + utf8Length(row.key) + uiValueSize(row.value);
  }
  return size;
}

const firstTwice = (rows) => {
  const seen = new Set();
  for (const row of rows) {
    if (seen.has(row.key)) return row.key;
    seen.add(row.key);
  }
  return null;
};

function checkWindow(surface, name, window) {
  if (!LIST_NAME.test(name)) throw refuse("shape", `ui ${surface}: list name ${name} must match ^[a-z0-9][a-z0-9-]{0,63}$`);
  if (!hasExactly(window, ["length", "from", "rows"]) || !isCount(window.length) || !isCount(window.from)
    || !Array.isArray(window.rows) || window.from > window.length) {
    throw refuse("shape", `ui ${surface}: list ${name} window must be {length, from, rows}`);
  }
  window.rows.forEach((row, index) => {
    if (!isRow(row)) throw refuse("shape", `ui ${surface}: list ${name} row ${index} must be {key, value}`);
  });
  const end = window.from + window.rows.length;
  if (end > window.length) {
    throw refuse("shape", `ui ${surface}: list ${name} rows ${window.from}..${end} exceed the length ${window.length}`);
  }
  const twice = firstTwice(window.rows);
  if (twice !== null) throw refuse("shape", `ui ${surface}: list ${name} holds the key ${twice} twice`);
}

function checkBytes(surface, name, maxBytes) {
  const bytes = uiSurfaceBytes(surface);
  if (bytes > maxBytes) throw refuse("stateBytes", `ui ${name}: state of ${bytes} bytes exceeds ${maxBytes}`);
}

function applyState(surface, params, caps, maxBytes, kept) {
  if (!hasExactly(params, ["surface", "revision", "state"], ["lists"]) || typeof params.surface !== "string"
    || params.surface === "" || !isCount(params.revision) || !isObject(params.state)
    || (params.lists !== undefined && !isObject(params.lists))) {
    throw refuse("shape", STATE_PARAMS);
  }
  const name = params.surface;
  // default: a surface mounted without lists holds no list windows (docs/spec/spec-renderer.md).
  const lists = params.lists ?? {};
  const names = sortedNames(lists);
  for (const list of names) checkWindow(name, list, lists[list]);
  if (params.revision <= surface.revision) return { outcome: "unchanged", current: surface.revision };
  for (const list of names) {
    const count = lists[list].rows.length;
    if (count > caps.windowRows) throw refuse("windowRows", `ui ${name}: list ${list} window of ${count} rows exceeds ${caps.windowRows}`);
  }
  const next = { revision: params.revision, state: params.state, lists: {}, inert: false };
  for (const list of names) {
    const window = lists[list];
    next.lists[list] = { length: window.length, from: window.from, rows: window.rows.map((row) => ({ key: row.key, value: row.value })) };
  }
  checkBytes(next, name, maxBytes);
  kept.push({ kind: "surface", saved: { revision: surface.revision, state: surface.state, lists: surface.lists, inert: surface.inert } });
  Object.assign(surface, next);
  return { outcome: "applied", current: surface.revision };
}

// --- JSON pointer ops on the state, with an undo log ---



function pointer(path) {
  if (typeof path !== "string" || !path.startsWith("/")) return null;
  const tokens = [];
  for (const raw of path.slice(1).split("/")) {
    if (/~(?![01])/.test(raw)) return null;
    tokens.push(raw.replace(/~1/g, "/").replace(/~0/g, "~"));
  }
  return tokens;
}

const isIndex = (token) => /^(0|[1-9][0-9]*)$/.test(token);

/** Walks to the parent of the last token; `missing` is the text of a missing step. */
function parentOf(root, tokens, path, missing) {
  let current = root;
  for (const token of tokens.slice(0, -1)) {
    if (Array.isArray(current)) {
      if (!isIndex(token) || Number(token) >= current.length) throw new OpError(`index out of range at ${path}`);
      current = current[Number(token)];
    } else if (isObject(current) && Object.hasOwn(current, token)) {
      current = current[token];
    } else {
      throw new OpError(`${missing} ${path}`);
    }
  }
  return current;
}

function containerAt(root, tokens) {
  let current = root;
  for (const token of tokens) current = Array.isArray(current) ? current[Number(token)] : current[token];
  return current;
}

function readValue(root, tokens, path) {
  const parent = parentOf(root, tokens, path, "no value at");
  const last = tokens[tokens.length - 1];
  if (Array.isArray(parent)) {
    if (!isIndex(last) || Number(last) >= parent.length) throw new OpError(`index out of range at ${path}`);
    return { parent, key: Number(last) };
  }
  if (isObject(parent) && Object.hasOwn(parent, last)) return { parent, key: last };
  throw new OpError(`no value at ${path}`);
}

function removeAt(root, tokens, path, log) {
  const { parent, key } = readValue(root, tokens, path);
  const value = parent[key];
  if (Array.isArray(parent)) parent.splice(key, 1);
  else delete parent[key];
  log.push({ kind: Array.isArray(parent) ? "array-removed" : "object-set", tokens: tokens.slice(0, -1), key, old: { value } });
  return value;
}

function addAt(root, tokens, path, value, log) {
  const parent = parentOf(root, tokens, path, "no container for");
  const last = tokens[tokens.length - 1];
  const container = tokens.slice(0, -1);
  if (Array.isArray(parent)) {
    const index = last === "-" ? parent.length : isIndex(last) ? Number(last) : -1;
    if (index < 0 || index > parent.length) throw new OpError(`index out of range at ${path}`);
    parent.splice(index, 0, value);
    log.push({ kind: "array-inserted", tokens: container, key: index });
  } else if (isObject(parent)) {
    log.push({ kind: "object-set", tokens: container, key: last, old: Object.hasOwn(parent, last) ? { value: parent[last] } : null });
    parent[last] = value;
  } else {
    throw new OpError(`no container for ${path}`);
  }
}

function replaceAt(root, tokens, path, value, log) {
  const { parent, key } = readValue(root, tokens, path);
  log.push({ kind: Array.isArray(parent) ? "array-set" : "object-set", tokens: tokens.slice(0, -1), key, old: { value: parent[key] } });
  parent[key] = value;
}

function undoState(root, entry) {
  const parent = containerAt(root, entry.tokens);
  if (entry.kind === "array-inserted") parent.splice(entry.key, 1);
  else if (entry.kind === "array-removed") parent.splice(entry.key, 0, entry.old.value);
  else if (entry.kind === "array-set") parent[entry.key] = entry.old.value;
  else if (entry.old === null) delete parent[entry.key];
  else parent[entry.key] = entry.old.value;
}

// --- list ops on windows ---

function insertRows(window, list, at, rows, cap) {
  if (at > window.length) throw new OpError(`index ${at} out of range of list ${list}`);
  const end = window.from + window.rows.length;
  window.length += rows.length;
  if (at < window.from) {
    window.from += rows.length;
    return;
  }
  if (at > end) return;
  const held = [...window.rows];
  held.splice(at - window.from, 0, ...rows.map((row) => ({ key: row.key, value: row.value })));
  const twice = firstTwice(held);
  if (twice !== null) throw new OpError(`list ${list} holds the key ${twice} twice`);
  const over = held.length - cap;
  if (over > 0) {
    if (at - window.from >= end - at) {
      held.splice(0, over);
      window.from += over;
    } else {
      held.splice(held.length - over, over);
    }
  }
  window.rows = held;
}

function removeRows(window, list, at, count) {
  if (at + count > window.length) throw new OpError(`index ${at} out of range of list ${list}`);
  const start = Math.max(at, window.from) - window.from;
  const stop = Math.min(at + count, window.from + window.rows.length) - window.from;
  if (stop > start) window.rows = [...window.rows.slice(0, start), ...window.rows.slice(stop)];
  window.from -= Math.max(0, Math.min(at + count, window.from) - at);
  window.length -= count;
}

function checkOp(op, index) {
  const members = isObject(op) ? OP_MEMBERS[op.op] : undefined;
  const fine = members !== undefined && hasExactly(op, members) && (() => {
    switch (op.op) {
      case "add": case "remove": case "replace": return typeof op.path === "string";
      case "move": return typeof op.from === "string" && typeof op.path === "string";
      case "rows.insert": return typeof op.list === "string" && isCount(op.at) && Array.isArray(op.rows) && op.rows.every(isRow);
      case "rows.remove": return typeof op.list === "string" && isCount(op.at) && isCount(op.count) && op.count >= 1;
      default: return typeof op.list === "string" && typeof op.key === "string";
    }
  })();
  if (!fine) {
    throw refuse("shape", `view call ui.patch op ${index} must be one of add, remove, replace, move, rows.insert, rows.remove, rows.set with their members`);
  }
}

function runOp(surface, op, caps, log) {
  const root = surface.state;
  const tokensOf = (path) => {
    const tokens = pointer(path);
    if (tokens === null) throw new OpError(`${path} is not a JSON pointer`);
    return tokens;
  };
  switch (op.op) {
    case "add": return addAt(root, tokensOf(op.path), op.path, op.value, log);
    case "remove": return void removeAt(root, tokensOf(op.path), op.path, log);
    case "replace": return replaceAt(root, tokensOf(op.path), op.path, op.value, log);
    case "move": {
      const from = tokensOf(op.from);
      const to = tokensOf(op.path);
      if (op.path.startsWith(`${op.from}/`)) throw new OpError(`cannot move ${op.from} into itself`);
      readValue(root, from, op.from);
      if (op.path === op.from) return undefined;
      const value = removeAt(root, from, op.from, log);
      return addAt(root, to, op.path, value, log);
    }
    default: {
      const window = Object.hasOwn(surface.lists, op.list) ? surface.lists[op.list] : null;
      if (window === null) throw new OpError(`no list ${op.list}`);
      log.push({ kind: "list", window, saved: { length: window.length, from: window.from, rows: window.rows } });
      if (op.op === "rows.insert") insertRows(window, op.list, op.at, op.rows, caps.windowRows);
      else if (op.op === "rows.remove") removeRows(window, op.list, op.at, op.count);
      else {
        const index = window.rows.findIndex((row) => row.key === op.key);
        if (index >= 0) {
          window.rows = window.rows.map((row, i) => (i === index ? { key: row.key, value: op.value } : row));
        }
      }
      return undefined;
    }
  }
}

function undo(surface, log) {
  for (const entry of log.reverse()) {
    if (entry.kind === "list") Object.assign(entry.window, entry.saved);
    else if (entry.kind === "surface") Object.assign(surface, entry.saved);
    else if (entry.kind === "revision") surface.revision = entry.saved;
    else undoState(surface.state, entry);
  }
}

function applyPatch(surface, params, caps, maxBytes, kept) {
  if (!hasExactly(params, ["surface", "base", "revision", "ops"]) || typeof params.surface !== "string"
    || params.surface === "" || !isCount(params.base) || !isCount(params.revision) || !Array.isArray(params.ops)) {
    throw refuse("shape", PATCH_PARAMS);
  }
  params.ops.forEach(checkOp);
  const name = params.surface;
  if (params.revision <= params.base) {
    throw refuse("revision", `ui ${name}: patch revision ${params.revision} must be above its base ${params.base}`);
  }
  if (surface.inert || params.base !== surface.revision) return { outcome: "need-state", current: surface.revision };
  if (params.ops.length > caps.patchOps) throw refuse("patchOps", `ui ${name}: patch of ${params.ops.length} ops exceeds ${caps.patchOps}`);
  const log = [];
  params.ops.forEach((op, index) => {
    try {
      runOp(surface, op, caps, log);
    } catch (error) {
      undo(surface, log);
      if (error instanceof OpError) throw refuse("op", `ui ${name}: op ${index}: ${error.message}`);
      throw error;
    }
  });
  try {
    checkBytes(surface, name, maxBytes);
  } catch (error) {
    undo(surface, log);
    throw error;
  }
  log.push({ kind: "revision", saved: surface.revision });
  kept.push(...log);
  surface.revision = params.revision;
  return { outcome: "applied", current: surface.revision };
}

function applyRows(surface, params, caps, maxBytes, kept) {
  if (!hasExactly(params, ["surface", "list", "revision", "from", "rows"]) || typeof params.surface !== "string"
    || params.surface === "" || typeof params.list !== "string" || !isCount(params.revision) || !isCount(params.from)
    || !Array.isArray(params.rows)) {
    throw refuse("shape", ROWS_PARAMS);
  }
  const name = params.surface;
  const list = params.list;
  params.rows.forEach((row, index) => {
    if (!isRow(row)) throw refuse("shape", `ui ${name}: list ${list} row ${index} must be {key, value}`);
  });
  if (params.revision < surface.revision) return { outcome: "stale", current: surface.revision };
  if (params.revision > surface.revision) return { outcome: "need-state", current: surface.revision };
  if (!Object.hasOwn(surface.lists, list)) throw refuse("shape", `ui ${name}: no list ${list}`);
  const window = surface.lists[list];
  const end = params.from + params.rows.length;
  if (end > window.length) throw refuse("shape", `ui ${name}: list ${list} rows ${params.from}..${end} exceed the length ${window.length}`);
  const twice = firstTwice(params.rows);
  if (twice !== null) throw refuse("shape", `ui ${name}: list ${list} holds the key ${twice} twice`);
  if (params.rows.length > caps.windowRows) throw refuse("windowRows", `ui ${name}: rows reply of ${params.rows.length} exceeds ${caps.windowRows}`);
  const saved = { length: window.length, from: window.from, rows: window.rows };
  window.from = params.from;
  window.rows = params.rows.map((row) => ({ key: row.key, value: row.value }));
  try {
    checkBytes(surface, name, maxBytes);
  } catch (error) {
    Object.assign(window, saved);
    throw error;
  }
  kept.push({ kind: "list", window, saved });
  return { outcome: "applied", current: surface.revision };
}

/**
 * Applies one message of a service to the surface state `surface` of core and returns {reply, undo}: `reply` is
 * {outcome, current}, and `undo()` restores the surface state of before the message, so a renderer that refuses the
 * tree of a frame (the cap `nodes`) undoes the messages of that frame in reverse order without copying the state.
 * `options.caps` are the caps (default UI_CAPS) and `options.maxBytes` the declared `maxBytes` of the surface.
 * A refusal throws a UiRefusal with the text of the spec and changes nothing.
 */
export function applyUiMessageUndoable(surface, command, params, options = {}) {
  // default: a caller that names no caps checks against the declared UI_CAPS of the protocol.
  const caps = options.caps ?? UI_CAPS;
  // default: without its own limit the state is bounded by the stateBytes cap of the protocol.
  const maxBytes = options.maxBytes ?? caps.stateBytes;
  const kept = [];
  let reply;
  if (command === "ui.state") reply = applyState(surface, params, caps, maxBytes, kept);
  else if (command === "ui.patch") reply = applyPatch(surface, params, caps, maxBytes, kept);
  else if (command === "ui.rows.reply") reply = applyRows(surface, params, caps, maxBytes, kept);
  else throw refuse("shape", `view call ${command} is not a message of the plugin UI protocol`);
  return { reply, undo: () => undo(surface, kept) };
}

/** Applies one message as applyUiMessageUndoable does and returns its reply. */
export function applyUiMessage(surface, command, params, options = {}) {
  return applyUiMessageUndoable(surface, command, params, options).reply;
}

/** Makes the surface inert after the end of its service (plugin-ui.md "Service end"). */
export function makeUiSurfaceInert(surface) {
  surface.inert = true;
}
