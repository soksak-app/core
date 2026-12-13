// The shadow tree of a spec surface on the page (docs/spec/spec-renderer.md). A spec surface is drawn by the workbench document from the
// tree that its plugin declares as data: the shadow tree resolves that spec against the surface state of the plugin UI protocol
// (docs/spec/plugin-ui.md), applies the messages of the service once per frame with the reader of the protocol (ui-protocol.js of
// @soksak/plugin-api), windows every list, keeps the drafts of the text widgets, and gives the dispatcher the resolved nodes that the
// generated factories of the page draw (spec-kinds.js). The mygo workbench holds the same structure in spec_surface.go.
import { UI_CAPS, UiRefusal, applyUiMessageUndoable, newUiSurface, uiSurfaceBytes } from "@soksak/plugin-api";
import { generatedSpecFields, generatedSpecParts, provideSpecContexts } from "./spec-kinds.js";
import { specBox } from "./spec-place.js";
import { genericCaretMirrorElement, genericCaretMirrorPlace, genericListScrollElement, genericListSpaceElement, genericListSpacePlace, genericSuggestPlace } from "./components-generic.js";

/** The kind of the empty row that stands for a row of the window that core does not hold. */
export const SPEC_EMPTY_ROW = "ListEmptyRow";

/** The members of a node of a surface spec (docs/spec/plugin-ui.md#surface-spec). */
const SPEC_MEMBERS = new Set(["kind", "props", "children", "id", "item", "on", "cases", "default", "when", "expose", "press", "commit", "select",
  "region", "virtual", "stick", "suggest", "keys", "autoFocus"]);

const isObject = (value) => value !== null && typeof value === "object" && !Array.isArray(value);
const sorted = (object) => Object.keys(object).sort();

/** name as a token of a JSON pointer. */
export const specToken = (name) => name.replaceAll("~", "~0").replaceAll("/", "~1");

/** The JSON text of value with the members of each object in sorted order, so two equal JSON values have one text. */
function canonical(value) {
  if (Array.isArray(value)) return `[${value.map(canonical).join(",")}]`;
  if (isObject(value)) return `{${sorted(value).map((name) => `${JSON.stringify(name)}:${canonical(value[name])}`).join(",")}}`;
  // default: a value that JSON has no text for (undefined) reads as null, as a missing value of the state does.
  return JSON.stringify(value) ?? "null";
}

/** Whether a and b are equal JSON values: numbers by value and objects by members. */
export const specEqual = (a, b) => canonical(a) === canonical(b);

/**
 * The text of a value: a text, a number in its JSON form, true or false, and the empty text for null or a missing value; null for an
 * array or an object, which has no text.
 */
export function specWord(value) {
  if (value === null || value === undefined) return "";
  if (typeof value === "string") return value;
  if (typeof value === "number" || typeof value === "boolean") return JSON.stringify(value);
  return null;
}

/** The value at the JSON pointer pointer of value, or null when the pointer reaches nothing. */
export function specPointer(value, pointer) {
  // default: a pointer into a missing value reads null, as JSON pointer misses do.
  if (pointer === "") return value ?? null;
  for (const raw of pointer.slice(1).split("/")) {
    const token = raw.replaceAll("~1", "/").replaceAll("~0", "~");
    if (Array.isArray(value)) {
      if (!/^(0|[1-9][0-9]*)$/.test(token) || Number(token) >= value.length) return null;
      value = value[Number(token)];
    } else if (isObject(value)) {
      if (!Object.hasOwn(value, token)) return null;
      value = value[token];
    } else return null;
  }
  // default: a pointer into a missing value reads null, as JSON pointer misses do.
  return value ?? null;
}

/**
 * The pieces of a format template, {text} and {name}; {{ and }} write one brace. Returns null for a template with a lone brace.
 */
export function specTemplate(template) {
  const pieces = [];
  let text = "";
  for (let i = 0; i < template.length; i++) {
    const ch = template[i];
    if ((ch === "{" || ch === "}") && template[i + 1] === ch) {
      text += ch;
      i++;
    } else if (ch === "{") {
      const end = template.indexOf("}", i + 1);
      if (end < 0 || template.slice(i + 1, end).includes("{")) return null;
      pieces.push({ text }, { name: template.slice(i + 1, end) });
      text = "";
      i = end;
    } else if (ch === "}") return null;
    else text += ch;
  }
  pieces.push({ text });
  return pieces;
}

const isFormat = (value) => isObject(value) && typeof value.format === "string" && isObject(value.values) && Object.keys(value).length === 2;

/** Refuses a format at the pointer at whose template has a lone brace or names no value of its values. */
function checkSpecValue(surface, value, at) {
  if (!isFormat(value)) return;
  const pieces = specTemplate(value.format);
  if (pieces === null) throw new Error(`ui ${surface}: format at ${at} has an unclosed brace`);
  for (const piece of pieces) {
    if (piece.name !== undefined && !Object.hasOwn(value.values, piece.name)) throw new Error(`ui ${surface}: format at ${at} names no value ${piece.name}`);
  }
  for (const name of sorted(value.values)) checkSpecValue(surface, value.values[name], `${at}/values/${specToken(name)}`);
}

/** Refuses a when test of the node at node that is not exactly one of eq, ne, in, empty and not. */
function checkSpecTest(surface, test, node, at) {
  const refused = new Error(`ui ${surface}: when at ${node} must be one of eq, ne, in, empty, not`);
  if (!isObject(test) || Object.keys(test).length !== 1) throw refused;
  const [[op, operand]] = Object.entries(test);
  if (op === "not") return checkSpecTest(surface, operand, node, `${at}/not`);
  if (op === "empty") return checkSpecValue(surface, operand, `${at}/empty`);
  if (op !== "eq" && op !== "ne" && op !== "in") throw refused;
  if (!Array.isArray(operand) || operand.length !== 2) throw refused;
  operand.forEach((value, i) => checkSpecValue(surface, value, `${at}/${op}/${i}`));
}

/**
 * Refuses a node at the pointer at with a member that a node does not have, a when that is not one test, or a format that names no value
 * or has a lone brace, and checks the nodes inside it, in the order of the mygo and gpuikit renderers.
 */
export function checkSpecNode(surface, node, at = "") {
  const object = isObject(node) ? node : {};
  for (const name of sorted(object)) if (!SPEC_MEMBERS.has(name)) throw new Error(`ui ${surface}: node at ${at} has no member ${name}`);
  if (Object.hasOwn(object, "when")) checkSpecTest(surface, object.when, at, `${at}/when`);
  const values = {};
  for (const [name, value] of Object.entries(isObject(object.props) ? object.props : {})) values[`${at}/props/${specToken(name)}`] = value;
  if (Object.hasOwn(object, "on")) values[`${at}/on`] = object.on;
  for (const slot of ["press", "select", "commit"]) {
    const params = isObject(object[slot]) && isObject(object[slot].params) ? object[slot].params : {};
    for (const [name, value] of Object.entries(params)) values[`${at}/${slot}/params/${specToken(name)}`] = value;
  }
  for (const pointer of sorted(values)) checkSpecValue(surface, values[pointer], pointer);
  const nested = {};
  (Array.isArray(object.children) ? object.children : []).forEach((child, i) => { nested[`${at}/children/${i}`] = child; });
  if (Object.hasOwn(object, "item")) nested[`${at}/item`] = object.item;
  for (const [name, each] of Object.entries(isObject(object.cases) ? object.cases : {})) nested[`${at}/cases/${specToken(name)}`] = each;
  if (Object.hasOwn(object, "default")) nested[`${at}/default`] = object.default;
  for (const pointer of sorted(nested)) checkSpecNode(surface, nested[pointer], pointer);
}

/** Whether value is the form {draft}: the typed text of the named field of the same row. */
const isDraft = (value) => isObject(value) && typeof value.draft === "string" && Object.keys(value).length === 1;

/** Refuses a press or a select of the spec whose param reads the draft of an element that the spec does not declare. */
function checkSpecDrafts(surface, spec) {
  const names = new Set();
  const drafts = [];
  const walk = (node, at) => {
    if (!isObject(node)) return;
    if (typeof node.expose === "string") names.add(node.expose);
    for (const slot of ["press", "select"]) {
      const params = isObject(node[slot]) && isObject(node[slot].params) ? node[slot].params : {};
      for (const name of sorted(params)) if (isDraft(params[name])) drafts.push([`${at}/${slot}/params/${specToken(name)}`, params[name].draft]);
    }
    (Array.isArray(node.children) ? node.children : []).forEach((child, i) => walk(child, `${at}/children/${i}`));
    walk(node.item, `${at}/item`);
    const cases = isObject(node.cases) ? node.cases : {};
    for (const name of sorted(cases)) walk(cases[name], `${at}/cases/${specToken(name)}`);
    walk(node.default, `${at}/default`);
  };
  walk(spec, "");
  for (const [at, name] of drafts) if (!names.has(name)) throw new Error(`ui ${surface}: draft at ${at} names no element ${name}`);
}

const draftKey = (expose, item) => `${expose}\u0000${item}`;

/**
 * The shadow tree of one mounted spec surface. events receives emit(level, event, fields) for workbench.ui.applied, workbench.ui.presented
 * and workbench.ui.inert; maxBytes is the declared maxBytes of the surface.
 */
export class SpecSurface {
  constructor(plugin, surface, spec, { caps = UI_CAPS, maxBytes, events = null, clock = () => performance.now() } = {}) {
    checkSpecNode(surface, spec, "");
    checkSpecDrafts(surface, spec);
    this.plugin = plugin;
    this.surface = surface;
    this.spec = spec;
    this.caps = caps;
    this.maxBytes = maxBytes;
    this.events = events;
    this.state = newUiSurface();
    // drawnRevision is the revision of the built tree and presentedRevision the last one whose frame was presented.
    this.drawnRevision = 0;
    this.presentedRevision = 0;
    this.pending = [];
    this.built = [];
    this.nodes = 0;
    this.dirty = false;
    this.builds = 0;
    this.views = new Map();
    // scrolled holds the last ui.scrolled of each list, and scrolls the ui.scroll of each list that its drawer has not taken.
    this.scrolled = new Map();
    this.scrolls = new Map();
    this.asked = new Map();
    this.inFlight = new Set();
    this.drafts = new Map();
    // suggests holds the suggestion list of each text widget by its draft key: {word, keys, mark, closed}.
    this.suggests = new Map();
    this.updates = 0;
    this.applied = 0;
    this.refused = {};
    // clock reads the time in milliseconds; received and appliedAt hold the times of the messages received and applied in the last
    // second, applies and layouts the start and the duration of the last 256 applies and builds (docs/spec/plugin-ui.md#load).
    this.clock = clock;
    this.received = [];
    this.appliedAt = [];
    this.applies = [];
    this.layouts = [];
    // texts holds the last text of each format by drawn path and spec pointer, which a format of a value that is no text keeps.
    this.texts = new Map();
    this.problemList = [];
  }

  emit(level, event, fields) {
    // events: workbench.ui.applied, workbench.ui.presented, workbench.ui.inert
    this.events?.emit(level, event, fields);
  }

  /** Records that the frame which draws the tree was presented: workbench.ui.presented once per drawn revision. */
  presented() {
    if (this.drawnRevision > this.presentedRevision) {
      this.presentedRevision = this.drawnRevision;
      this.emit("debug", "workbench.ui.presented", { surface: this.surface, revision: this.drawnRevision });
    }
  }

  /** Records a press, a key or a commit that reached the surface while its service is not running. */
  inertInput() {
    this.emit("info", "workbench.ui.inert", { surface: this.surface, plugin: this.plugin });
  }

  /** Reads the clock of the load of the surface, in milliseconds. */
  now() { return this.clock(); }

  /** The revision of the applied state. */
  get revision() { return this.state.revision; }

  /** Whether the service of the surface is not running. */
  get inert() { return this.state.inert; }

  /** Holds a message of the service until the next frame; answer(reply, error) receives its reply then. */
  offer(call, params, answer) {
    this.pending.push({ call, params, answer });
    const now = this.now();
    this.received.push(now);
    this.received = this.received.filter((at) => at > now - 1000);
  }

  /**
   * Applies the messages held since the last frame in their order, builds the tree once when one of them applied, refuses the frame when
   * its tree holds more nodes than the cap, answers each message and asks for the windows that the held rows do not cover. Returns
   * {applied, needState, rows, refused}.
   */
  frame() {
    const frame = { applied: false, needState: false, rows: [], refused: [] };
    if (this.pending.length > 0) {
      // undos holds the undo of each applied message of the frame; a tree over the cap nodes runs them in reverse order.
      const undos = [];
      const inFlight = new Set(this.inFlight);
      let appliedNow = 0;
      const answers = [];
      for (const message of this.pending) {
        this.updates++;
        if (message.call === "ui.rows.reply" && !this.requested(message.params)) {
          answers.push({ message, reply: { outcome: "stale", current: this.state.revision }, error: null });
          continue;
        }
        let result;
        const started = this.now();
        try {
          result = applyUiMessageUndoable(this.state, message.call, message.params, { caps: this.caps, maxBytes: this.maxBytes });
        } catch (error) {
          // default: an error that is no refusal of the reader is counted as a refusal of the shape.
          const reason = error instanceof UiRefusal ? error.reason : "shape";
          // default: a reason not refused before counts from 0.
          this.refused[reason] = (this.refused[reason] ?? 0) + 1;
          frame.refused.push(error.message);
          answers.push({ message, reply: null, error });
          continue;
        }
        const { reply, undo } = result;
        if (reply.outcome === "applied") specLast256(this.applies, [started, this.now() - started]);
        if (reply.outcome === "need-state") frame.needState = true;
        if (reply.outcome === "applied") {
          undos.push(undo);
          appliedNow++;
          if (message.call === "ui.state") this.inFlight = new Set();
          else if (message.call === "ui.rows.reply") this.inFlight.delete(message.params.list);
        }
        answers.push({ message, reply: { outcome: reply.outcome, current: reply.current }, error: null });
      }
      this.pending = [];
      if (appliedNow > 0) {
        const { tree, nodes } = this.build();
        if (nodes > this.caps.nodes) {
          for (const undo of undos.reverse()) undo();
          this.inFlight = inFlight;
          const text = `ui ${this.surface}: ${nodes} nodes exceed the cap ${this.caps.nodes}`;
          // default: no node refused before counts from 0.
          this.refused.nodes = (this.refused.nodes ?? 0) + 1;
          frame.refused.push(text);
          for (const answer of answers) answer.error = new UiRefusal("nodes", text);
        } else {
          this.built = tree;
          this.nodes = nodes;
          this.dirty = false;
          this.applied += appliedNow;
          const now = this.now();
          for (let i = 0; i < appliedNow; i++) this.appliedAt.push(now);
          this.appliedAt = this.appliedAt.filter((at) => at > now - 1000);
          frame.applied = true;
          this.drawnRevision = this.state.revision;
          for (const answer of answers) {
            if (answer.error === null && answer.reply.outcome === "applied") {
              this.emit("debug", "workbench.ui.applied", { surface: this.surface, revision: answer.reply.current });
            }
          }
        }
      }
      // silent: a message sent without an answer callback wants no answer.
      for (const answer of answers) answer.message.answer?.(answer.error === null ? answer.reply : null, answer.error);
    }
    frame.rows = this.ask();
    frame.scrolled = this.scrolledViews();
    return frame;
  }

  /** The window of list that core holds, empty when the state has no such list. */
  held(list) {
    // default: a list that the state does not name holds no row.
    return this.state.lists[list] ?? { length: 0, from: 0, rows: [] };
  }

  /** Whether a rows reply has the range of the latest request of its list, or the shorter tail of that range at the end of the list. */
  requested(params) {
    if (!isObject(params) || typeof params.list !== "string" || !Number.isSafeInteger(params.from) || !Array.isArray(params.rows)) return true;
    const request = this.asked.get(params.list);
    if (request === undefined || params.from !== request.from) return false;
    const count = params.rows.length;
    return count === request.count || (count < request.count && params.from + count === this.held(params.list).length);
  }

  /** Records the visible rows of list that the host draws: first is the index of the first visible row and visible their number. */
  view(list, first, visible) {
    const now = this.views.get(list);
    if (now?.first !== first || now?.visible !== visible) {
      this.views.set(list, { first, visible });
      this.dirty = true;
    }
  }

  /** The ui.scrolled of each drawn list whose view or length changed since its last ui.scrolled, by list name. */
  scrolledViews() {
    const changed = [];
    for (const list of [...this.views.keys()].sort()) {
      const view = this.views.get(list);
      const length = this.held(list).length;
      const now = { surface: this.surface, list, first: view.first, visible: view.visible, length, atEnd: view.first + view.visible >= length };
      const last = this.scrolled.get(list);
      if (last === undefined || Object.keys(now).some((key) => last[key] !== now[key])) {
        this.scrolled.set(list, now);
        changed.push(now);
      }
    }
    return changed;
  }

  /** Forgets the view of list, which the host no longer draws; its next view is reported again. */
  unview(list) {
    this.views.delete(list);
    this.scrolled.delete(list);
    this.scrolls.delete(list);
  }

  /** Keeps the ui.scroll of the service to the start or the end of the drawn list for its drawer, which takes it with scrollRequest. */
  scroll(list, to) {
    if (to !== "start" && to !== "end") throw new Error("view call ui.scroll params must be {surface, list, to} with to start or end");
    if (!this.views.has(list)) throw new Error(`ui ${this.surface}: list ${list} is not drawn`);
    this.scrolls.set(list, to);
    this.dirty = true;
  }

  /** Takes the scroll that the service asked for list, "start" or "end", and "" when it asked none. */
  scrollRequest(list) {
    // default: a list that the service asked no scroll of has none.
    const to = this.scrolls.get(list) ?? "";
    this.scrolls.delete(list);
    return to;
  }

  /** The range [from, end) of list that the renderer draws: the window around the visible rows when reported, else the held window. */
  window(list) {
    const held = this.held(list);
    const view = this.views.get(list);
    if (view === undefined) return [held.from, held.from + Math.min(held.rows.length, this.caps.windowRows)];
    const first = Math.min(Math.max(view.first, 0), Math.max(held.length - view.visible, 0));
    const from = Math.max(first - view.visible, 0);
    const end = Math.min(first + 2 * view.visible, held.length, from + this.caps.windowRows);
    return [from, Math.max(end, from)];
  }

  /** The requests of the windows that the held rows do not cover and that are not in flight, by list name. */
  ask() {
    const requests = [];
    for (const list of [...this.views.keys()].sort()) {
      if (this.inFlight.has(list) || this.state.revision === 0) continue;
      const [from, end] = this.window(list);
      const held = this.held(list);
      if (end <= from || (held.from <= from && end <= held.from + held.rows.length)) continue;
      const request = { surface: this.surface, list, from, count: end - from, revision: this.state.revision };
      this.asked.set(list, request);
      this.inFlight.add(list);
      requests.push(request);
    }
    return requests;
  }

  /** The drawn tree, built again when a view, a draft or the inert state changed it since the last build. */
  tree() {
    if (this.dirty && this.state.revision > 0) {
      ({ tree: this.built, nodes: this.nodes } = this.build());
      this.dirty = false;
    }
    return this.built;
  }

  /** Resolves the spec against the surface state and the local state: the tree and the number of its nodes. */
  build() {
    const started = this.now();
    this.builds++;
    const count = { nodes: 0 };
    const tree = this.resolve(this.spec, null, "", "0", "", count);
    specLast256(this.layouts, [started, this.now() - started]);
    provideSpecContexts(tree);
    return { tree, nodes: count.nodes };
  }

  /**
   * The drawn nodes of node: none when its when test fails or a Switch has no case, else one. path is the drawn path and at the JSON
   * pointer of the node in the spec.
   */
  resolve(node, row, item, path, at, count) {
    if (node.when !== undefined && !this.test(node.when, row, `${at}/when`, path)) return [];
    if (node.kind === "Switch") {
      const value = this.value(node.on, row, `${at}/on`, path);
      const on = specWord(value);
      const cases = isObject(node.cases) ? node.cases : {};
      if (on !== null && value !== null && Object.hasOwn(cases, on)) {
        return this.resolve(cases[on], row, item, `${path}/${on}`, `${at}/cases/${specToken(on)}`, count);
      }
      if (node.default !== undefined) return this.resolve(node.default, row, item, `${path}/default`, `${at}/default`, count);
      return [];
    }
    if (node.kind === "Each") {
      // Each draws its item once per element of its array, with the element as the row item: (docs/spec/spec-renderer.md#generic-kinds).
      const items = this.value(isObject(node.props) ? node.props.items : undefined, row, `${at}/props/items`, path);
      if (!Array.isArray(items) || !isObject(node.item)) return [];
      // The prop key is the row key of the nodes under an element; without it they keep the row key of the holder.
      const key = node.props.key;
      return items.flatMap((element, i) => {
        // default: a key of no text is the empty row key.
        const own = key === undefined ? item : specWord(this.value(key, element, `${at}/props/key`, path)) ?? "";
        return this.resolve(node.item, element, own, `${path}/${i}`, `${at}/item`, count);
      });
    }
    count.nodes++;
    // default: a node without expose has the empty element name.
    const drawn = { kind: node.kind, path, props: {}, expose: node.expose ?? "", item, events: {}, children: [], empty: false,
      inert: this.state.inert, draft: "", commit: null, context: [] };
    for (const [name, value] of Object.entries(isObject(node.props) ? node.props : {})) {
      drawn.props[name] = this.value(value, row, `${at}/props/${specToken(name)}`, path);
    }
    for (const name of ["press", "select"]) {
      if (isObject(node[name])) {
        const params = isObject(node[name].params) ? node[name].params : {};
        const values = Object.entries(params).filter(([, value]) => !isDraft(value));
        drawn.events[name] = { command: node[name].command, params: this.params(Object.fromEntries(values), row, `${at}/${name}/params`, path),
          revision: this.state.revision };
        // The tree names the fields whose drafts the event reads and never holds their text, which can be a secret.
        const drafts = Object.entries(params).filter(([, value]) => isDraft(value)).map(([param, value]) => [param, value.draft]);
        if (drafts.length > 0) drawn.drafts = { ...drawn.drafts, [name]: Object.fromEntries(drafts) };
        // default: a select names its chosen value value, as a commit names its draft.
        if (name === "select") drawn.valueName = node.select.valueName ?? "value";
      }
    }
    const field = generatedSpecFields[node.kind];
    if (isObject(node.commit) || field !== undefined) {
      drawn.draft = this.fieldText(drawn.expose, item, drawn.props[field]);
      if (isObject(node.commit)) {
        // The protocol defaults: the draft goes in params.value, and the field commits on Enter and on blur.
        // default: a commit names its value value and commits on enter unless the spec says otherwise.
        drawn.commit = { command: node.commit.command, valueName: node.commit.valueName ?? "value", on: node.commit.on ?? ["enter", "blur"],
          params: this.params(node.commit.params, row, `${at}/commit/params`, path) };
      }
      // A suggestion list names the list of its rows and the command that a chosen row runs (docs/spec/spec-renderer.md#generic-kinds).
      if (isObject(node.suggest) && typeof node.suggest.list === "string" && typeof node.suggest.command === "string") {
        drawn.suggest = { list: node.suggest.list, command: node.suggest.command, item: isObject(node.suggest.item) ? node.suggest.item : null,
          path: `${path}/suggest`, at: `${at}/suggest/item` };
      }
    }
    (Array.isArray(node.children) ? node.children : []).forEach((child, i) => {
      drawn.children.push(...this.resolve(child, row, item, `${path}/${i}`, `${at}/children/${i}`, count));
    });
    if (node.kind === "List" && typeof node.id === "string" && node.id !== "" && isObject(node.item)) {
      const [from, end] = this.window(node.id);
      const held = this.held(node.id);
      drawn.props.length = held.length;
      drawn.props.from = from;
      // The drawer of the list reports its view and takes its scroll by the surface and the name of the list.
      drawn.list = { surface: this.surface, id: node.id, stick: node.stick === "end" ? "end" : "" };
      for (let index = from; index < end; index++) {
        const rowPath = `${path}/${index}`;
        if (index < held.from || index >= held.from + held.rows.length) {
          count.nodes++;
          drawn.children.push({ kind: SPEC_EMPTY_ROW, path: rowPath, props: {}, expose: "", item: "", events: {}, children: [], empty: true,
            inert: this.state.inert, draft: "", commit: null, context: [] });
          continue;
        }
        const each = held.rows[index - held.from];
        drawn.children.push(...this.resolve(node.item, each.value, each.key, rowPath, `${at}/item`, count));
      }
    }
    return [drawn];
  }

  /**
   * A resolved value (docs/spec/plugin-ui.md#surface-spec): a pointer into the state, a pointer into the value of the row (item: alone
   * reads the whole row), a literal text, a format, or a literal. at is its JSON pointer in the spec.
   */
  value(value, row, at, path) {
    if (typeof value === "string") {
      if (value === "item:") return row;
      if (value.startsWith("item:/")) return specPointer(row, value.slice("item:".length));
      if (value.startsWith("/")) return specPointer(this.state.state, value);
    }
    if (isObject(value)) {
      if (typeof value.text === "string" && Object.keys(value).length === 1) return value.text;
      if (isFormat(value)) return this.format(value.format, value.values, row, at, path);
    }
    // default: a missing value reads null, as a pointer to nothing does.
    return value ?? null;
  }

  /** Each value of the params of an event, resolved. */
  params(params, row, at, path) {
    const resolved = {};
    for (const [name, value] of Object.entries(isObject(params) ? params : {})) resolved[name] = this.value(value, row, `${at}/${specToken(name)}`, path);
    return resolved;
  }

  /** The template with each {name} replaced by the text of its value; a value with no text is reported once and keeps the last text. */
  format(template, values, row, at, path) {
    const key = `${path}\u0000${at}`;
    // default: checkSpecNode refused a template with a lone brace when the surface mounted.
    const pieces = specTemplate(template) ?? [];
    let text = "";
    for (const piece of pieces) {
      if (piece.name === undefined) {
        text += piece.text;
        continue;
      }
      const word = specWord(this.value(values[piece.name], row, `${at}/values/${specToken(piece.name)}`, path));
      if (word === null) {
        this.problem(`ui ${this.surface}: format at ${at} value ${piece.name} is not a text, number, boolean or null`);
        // default: a format that never had a text keeps the empty text.
        return this.texts.get(key) ?? "";
      }
      text += word;
    }
    this.texts.set(key, text);
    return text;
  }

  /** Records an error of drawing once. */
  problem(text) {
    if (!this.problemList.includes(text)) this.problemList.push(text);
  }

  /** The errors of drawing so far, each once, in their order. */
  problems() { return [...this.problemList]; }

  /** A when test: eq and ne compare JSON values, in looks for a value in an array, empty holds for null, "", [] and {}, not negates. */
  test(test, row, at, path) {
    const [[op, operand]] = Object.entries(test);
    if (op === "not") return !this.test(operand, row, `${at}/not`, path);
    if (op === "empty") {
      const value = this.value(operand, row, `${at}/empty`, path);
      return value === null || value === "" || (Array.isArray(value) && value.length === 0) || (isObject(value) && Object.keys(value).length === 0);
    }
    const a = this.value(operand[0], row, `${at}/${op}/0`, path);
    const b = this.value(operand[1], row, `${at}/${op}/1`, path);
    if (op === "in") return Array.isArray(b) && b.some((choice) => specEqual(a, choice));
    return specEqual(a, b) === (op === "eq");
  }

  /** Sets the draft of the text widget expose in the row item, as the widget and core.ui.field.set set it. */
  setDraft(expose, item, value) {
    this.fieldOf(expose, item).text = value;
    this.dirty = true;
  }

  /**
   * The text widget expose in the row item: text, the text that it shows; clean, the text that it last took from its prop or sent by a
   * commit, so a person typed while text differs from it; and base, the last value of its prop, null for a widget of none.
   */
  fieldOf(expose, item) {
    const key = draftKey(expose, item);
    if (!this.drafts.has(key)) this.drafts.set(key, { text: "", clean: "", base: null });
    return this.drafts.get(key);
  }

  /** The text of the text widget expose in the row item, whose prop is now: a new prop replaces the text unless a person typed since. */
  fieldText(expose, item, now) {
    const field = this.fieldOf(expose, item);
    if (typeof now !== "string") return field.text;
    if (now !== field.base) {
      field.base = now;
      if (field.text === field.clean) field.text = field.clean = now;
    }
    return field.text;
  }

  /** Sets the draft of the drawn text field expose in the row item to value, as core.ui.field.set does; throws for a name that is no
   * drawn field of the surface (docs/spec/spec-renderer.md#local-input). */
  setField(expose, item, value) {
    const node = this.drawnOf(expose, item);
    if (node === null || generatedSpecFields[node.kind] === undefined) {
      throw new Error(`ui ${this.surface}: ${item === "" ? expose : `${expose} of row ${item}`} is no drawn text field`);
    }
    this.setDraft(expose, item, value);
  }

  /** The draft of the text widget expose in the row item. */
  draft(expose, item) {
    // default: a widget that no person typed into yet has an empty draft.
    return this.drafts.get(draftKey(expose, item))?.text ?? "";
  }

  /** The drawn node of the element expose in the row item, or null. */
  drawnOf(expose, item) {
    const find = (nodes) => {
      for (const node of nodes) {
        if (node.expose === expose && node.item === item) return node;
        const found = find(node.children);
        if (found !== null) return found;
      }
      return null;
    };
    return find(this.tree());
  }

  /**
   * The command {command, params, revision} that the text widget expose in the row item commits on trigger, enter, blur or input: none
   * while the surface is inert, for an Enter during a composition, for a trigger that its commit does not name, or for the blur of a
   * widget that shows its prop as it is. The draft stays.
   */
  commit(expose, item, trigger, composing = false) {
    const drawn = this.drawnOf(expose, item);
    if (this.state.inert && drawn?.commit) this.inertInput();
    if (this.state.inert || drawn?.commit == null || (composing && trigger === "enter") || !drawn.commit.on.includes(trigger)) return null;
    const field = this.fieldOf(expose, item);
    if (trigger === "blur" && field.base !== null && field.text === field.clean) return null;
    field.clean = field.text;
    return { command: drawn.commit.command, params: { ...drawn.commit.params, [drawn.commit.valueName]: this.draft(expose, item) },
      revision: this.state.revision };
  }

  /**
   * The command that the key key of the text widget expose in the row item commits: an Enter of no modifier ("Shift+Enter" breaks the
   * line), not during a composition and not while its suggestion list is open, as commit gives it for the trigger enter; null otherwise.
   */
  commitKey(expose, item, key, composing = false, suggesting = false) {
    if (key !== "Enter" || suggesting) return null;
    return this.commit(expose, item, "enter", composing);
  }

  /** Marks the row key of the open suggestion list of the text widget expose in the row item at caret; tells whether the mark moved. */
  suggestMark(expose, item, key, caret) {
    const { rows, mark } = this.suggestions(expose, item, caret);
    if (mark === key || !rows.some((row) => row.key === key)) return false;
    this.suggests.get(draftKey(expose, item)).mark = key;
    return true;
  }

  /** Clears the draft of the text widget expose in the row item after its commit by Enter ran; a widget of a prop now follows its prop instead. */
  committed(expose, item) {
    if (this.fieldOf(expose, item).base === null) this.setDraft(expose, item, "");
  }

  /** Clears the drafts that the event event of the drawn node read, after its command ran, as a commit clears its own. */
  eventRan(drawn, event) {
    // default: an event that reads no draft names none.
    for (const field of Object.values(drawn.drafts?.[event] ?? {})) this.committed(field, drawn.item);
  }

  /**
   * The suggestion list {rows, mark} of the text widget expose in the row item at caret: while the word before the caret starts with @, the
   * rows of its list whose value name starts with the rest of the word, case-insensitive, and the key of the marked row, the first one
   * unless the arrows moved it; no rows while the word starts with no @ and after Escape or a choice until the choices change.
   */
  suggestions(expose, item, caret) {
    const key = draftKey(expose, item);
    const suggest = this.drawnOf(expose, item)?.suggest;
    const word = suggest == null || this.state.inert ? null : specSuggestWord(this.draft(expose, item), caret);
    if (word === null) {
      this.suggests.delete(key);
      return { rows: [], mark: null };
    }
    const prefix = word.toLowerCase();
    // default: a row whose name is no text matches as the empty name.
    const rows = this.held(suggest.list).rows.filter((row) => (specWord(row.value?.name) ?? "").toLowerCase().startsWith(prefix));
    const keys = rows.map((row) => row.key).join("\u0000");
    let state = this.suggests.get(key);
    if (state === undefined || state.keys !== keys) {
      // default: no suggested row leaves no mark, null.
      state = { keys, mark: rows[0]?.key ?? null, closed: false };
      this.suggests.set(key, state);
    }
    if (state.closed || rows.length === 0) return { rows: [], mark: null };
    if (!rows.some((row) => row.key === state.mark)) state.mark = rows[0].key;
    // Each row is drawn by the item of the suggest, resolved with the row as item:, as a row of a List.
    const drawn = rows.map((row, i) => ({ ...row, nodes: suggest.item === null ? []
      : this.resolve(suggest.item, row.value, row.key, `${suggest.path}/${i}`, suggest.at, { nodes: 0 }) }));
    return { rows: drawn, mark: state.mark };
  }

  /** The command of a press of the row key of the open suggestion list of the text widget expose in the row item at caret, as Enter on it. */
  suggestPick(expose, item, key, caret) {
    const { rows } = this.suggestions(expose, item, caret);
    if (!rows.some((row) => row.key === key)) return null;
    this.suggests.get(draftKey(expose, item)).mark = key;
    return this.suggestKey(expose, item, "Enter", caret);
  }

  /**
   * Applies the answer {text, caret} of the command of a suggestion: the text becomes the draft of the text widget expose in the row item,
   * and the caret, in code points, is returned for the host to place; null for an answer of no text, which changes nothing.
   */
  suggested(expose, item, answer) {
    if (!isObject(answer) || typeof answer.text !== "string") return null;
    this.setDraft(expose, item, answer.text);
    const length = [...answer.text].length;
    return Number.isInteger(answer.caret) ? Math.max(0, Math.min(answer.caret, length)) : length;
  }

  /**
   * Handles the key key of the open suggestion list of the text widget expose in the row item at caret: the arrows move the mark and wrap,
   * Escape closes the list until its choices change, and Enter or Tab run its command with {name, text: draft, caret} and close it.
   * Returns the command {command, params, revision}, or null for a key that runs none.
   */
  suggestKey(expose, item, key, caret) {
    const { rows, mark } = this.suggestions(expose, item, caret);
    if (rows.length === 0) return null;
    const state = this.suggests.get(draftKey(expose, item));
    const at = rows.findIndex((row) => row.key === mark);
    if (key === "ArrowDown" || key === "ArrowUp") {
      state.mark = rows[(at + (key === "ArrowDown" ? 1 : rows.length - 1)) % rows.length].key;
      return null;
    }
    if (key === "Escape") {
      state.closed = true;
      return null;
    }
    if (key !== "Enter" && key !== "Tab") return null;
    state.closed = true;
    const suggest = this.drawnOf(expose, item).suggest;
    // default: a row whose name is no text suggests the empty name.
    return { command: suggest.command, params: { name: specWord(rows[at].value?.name) ?? "", text: this.draft(expose, item), caret },
      revision: this.state.revision };
  }

  /** The command that the event event of the element expose in the row item runs: none while the surface is inert. */
  press(expose, item, event, chosen) {
    return this.pressDrawn(this.drawnOf(expose, item), event, chosen);
  }

  /**
   * The command that the event event of the drawn node runs: none while the surface is inert. The params of the form {draft} read the
   * typed text of their field now, and chosen, the value of a select, goes under its valueName.
   */
  pressDrawn(drawn, event, chosen) {
    const call = drawn?.events?.[event];
    if (call === undefined) return null;
    if (this.state.inert) {
      this.inertInput();
      return null;
    }
    const params = { ...call.params };
    // default: an event that reads no draft names none.
    for (const [param, field] of Object.entries(drawn.drafts?.[event] ?? {})) {
      const text = this.draft(field, drawn.item);
      if (text !== "") params[param] = text;
    }
    if (event === "select" && chosen !== undefined) params[drawn.valueName] = chosen;
    return { command: call.command, params, revision: call.revision };
  }

  /** Makes the tree inert, drawn as it is, and returns the place and the text of the error display. */
  serviceEnded() {
    this.state.inert = true;
    this.dirty = true;
    return { place: `ui ${this.plugin}`, text: `the service of ${this.plugin} ended; its screens wait for it to start again` };
  }

  /** The element names that the spec declares, sorted, which core registers for the surface. */
  elements() {
    const names = new Set();
    const walk = (node) => {
      if (!isObject(node)) return;
      if (typeof node.expose === "string" && node.expose !== "") {
        names.add(node.expose);
        for (const suffix of generatedSpecParts[node.kind] ?? []) { // default: kinds without named generated parts add no derived names.
          if (suffix === "suggest" && node.suggest === undefined) continue;
          names.add(`${node.expose}.${suffix}`);
        }
      }
      // The rows of the suggestion list of a text widget are its element <expose>.suggest, the item of each row key.
      if (typeof node.expose === "string" && node.expose !== "" && isObject(node.suggest)) names.add(specSuggestName({ expose: node.expose }));
      for (const child of Array.isArray(node.children) ? node.children : []) walk(child);
      for (const each of Object.values(isObject(node.cases) ? node.cases : {})) walk(each);
      walk(node.item);
      walk(node.default);
    };
    walk(this.spec);
    return [...names].sort();
  }
}

/** The number of applies and layouts that the times of core.ui.load are measured over. */
const SPEC_SAMPLES = 256;

/** Adds sample to samples and keeps the last 256. */
function specLast256(samples, sample) {
  samples.push(sample);
  // The samples are an array of [start, ms], not text.
  const extra = samples.length - SPEC_SAMPLES;
  if (extra > 0) samples.splice(0, extra);
}

/** The times of the last 256 of samples in their order: the nearest-rank p50 and p95 and the max; zero without one. */
export function specTimesOf(samples) {
  const sorted = samples.slice(-SPEC_SAMPLES).sort((a, b) => a - b);
  if (sorted.length === 0) return { p50: 0, p95: 0, max: 0 };
  const rank = (p) => sorted[Math.max(1, Math.ceil(p * sorted.length)) - 1];
  return { p50: rank(0.5), p95: rank(0.95), max: sorted.at(-1) };
}

/** The durations of samples [start, ms] in the order of their starts. */
function specMergedMs(samples) {
  return samples.slice().sort((a, b) => a[0] - b[0]).map(([, ms]) => ms);
}

/**
 * The load of the plugins of surfaces at now, ordered by plugin: the entry of each plugin in the status core.ui.load
 * (docs/spec/plugin-ui.md#load), with the processes of each plugin by processOf(surface), ordered by their key.
 */
export function specLoadOf(surfaces, processOf, now) {
  const byPlugin = new Map();
  const since = (times) => times.filter((at) => at > now - 1000).length;
  for (const surface of surfaces) {
    if (!byPlugin.has(surface.plugin)) {
      byPlugin.set(surface.plugin, {
        load: { plugin: surface.plugin, processes: [], surfaces: 0, updatesPerSecond: 0, appliedPerSecond: 0, refused: {}, nodes: 0, stateBytes: 0, applyMs: null, layoutMs: null },
        processes: new Map(),
        applies: [],
        layouts: [],
      });
    }
    const entry = byPlugin.get(surface.plugin);
    const { load } = entry;
    const updates = since(surface.received);
    const applied = since(surface.appliedAt);
    load.surfaces++;
    load.updatesPerSecond += updates;
    load.appliedPerSecond += applied;
    load.nodes += surface.nodes;
    load.stateBytes += uiSurfaceBytes(surface.state);
    // default: a reason not counted before in the load counts from 0.
    for (const [reason, count] of Object.entries(surface.refused)) load.refused[reason] = (load.refused[reason] ?? 0) + count;
    const key = processOf(surface);
    if (!entry.processes.has(key)) entry.processes.set(key, { surfaces: [], updatesPerSecond: 0, appliedPerSecond: 0 });
    const process = entry.processes.get(key);
    process.surfaces.push(surface.surface);
    process.updatesPerSecond += updates;
    process.appliedPerSecond += applied;
    entry.applies.push(...surface.applies);
    entry.layouts.push(...surface.layouts);
  }
  return [...byPlugin.keys()].sort().map((plugin) => {
    const { load, processes, applies, layouts } = byPlugin.get(plugin);
    load.processes = [...processes.keys()].sort().map((key) => {
      const process = processes.get(key);
      process.surfaces.sort();
      return process;
    });
    load.applyMs = specTimesOf(specMergedMs(applies));
    const { p50, p95 } = specTimesOf(specMergedMs(layouts));
    load.layoutMs = { p50, p95 };
    return load;
  });
}

/**
 * The dispatcher of the page: it draws each resolved node by its kind with the drawer of a source, the generated factories of the page
 * (spec-kinds.js) and, for a plugin installed at run time, the plan interpreter. A kind of no source is a gap, reported once, and draws
 * nothing.
 */
export class SpecDispatcher {
  constructor(host, report, ...sources) {
    this.host = host;
    this.report = report;
    this.kinds = Object.assign({}, ...sources);
    this.gapSet = new Set();
  }

  /** The kinds that no source drew, sorted. */
  gaps() { return [...this.gapSet].sort(); }

  /**
   * The elements of nodes of surface in the document doc, each by the drawer of its kind with the elements of its children inside it.
   * ctx is the context of the renderer: report, press(node), select(node, value), draft(node, value), key(node, key, composing), which
   * tells whether it took the key, and commit(node, trigger, composing).
   */
  draw(doc, surface, nodes, ctx) {
    const elements = [];
    for (const node of nodes) {
      const drawer = this.kinds[node.kind];
      if (drawer === undefined) {
        if (!this.gapSet.has(node.kind)) {
          this.gapSet.add(node.kind);
          // silent: a surface built without a reporter writes no report.
          this.report?.(`ui ${surface}: kind ${node.kind} has no component in ${this.host}`);
        }
        continue;
      }
      const children = this.draw(doc, surface, node.children, ctx);
      const el = drawer(doc, node, children, ctx);
      // The box of each drawn node, which the layout engine places at its rect (spec-place.js).
      specBox(ctx.boxes, node.path, node.kind, el);
      specMarks(el, node, ctx);
      elements.push(el);
    }
    return elements;
  }
}

/**
 * Marks the element of a drawn node: its element name and its row key when the factory did not set them, its inert state, its press
 * and, for a text widget with a commit, its draft and its commit on Enter and on blur.
 */
function specMarks(el, node, ctx) {
  // A factory that names a part inside el, as a Select names its box inside its wrap, draws the element of the node there, so el takes no
  // name of its own and the name stays one element, as on mygo and gpuikit.
  const namedInside = node.expose !== "" && el.querySelector(`[data-expose="${node.expose}"]`) != null;
  if (node.expose !== "" && el.dataset.expose === undefined && !namedInside) el.dataset.expose = node.expose;
  if (node.item !== "" && el.dataset.key === undefined) el.dataset.key = node.item;
  if (node.inert) el.dataset.inert = "true";
  if (node.events.press !== undefined) el.addEventListener("click", () => ctx.press(node));
  if ((node.commit !== null || generatedSpecFields[node.kind] !== undefined) && "value" in el) {
    el.value = node.draft;
    el.addEventListener("input", () => {
      ctx.draft(node, el.value);
      ctx.commit(node, "input", false);
    });
    // A key carries its modifiers, as Shift+Enter, which breaks the line; a key that the context takes types nothing.
    el.addEventListener("keydown", (event) => {
      const key = [event.ctrlKey && "Ctrl", event.altKey && "Alt", event.metaKey && "Meta", event.shiftKey && "Shift", event.key].filter(Boolean).join("+");
      if (ctx.key(node, key, event.isComposing === true)) event.preventDefault();
    });
    el.addEventListener("blur", () => ctx.commit(node, "blur", false));
  }
  // The element of an event names its command where the context attaches it. The params hold no typed text, which can be a secret.
  const event = node.events.press ?? node.events.select ?? node.commit;
  if (event != null && node.expose !== "") {
    const named = el.dataset.expose === node.expose ? el : el.querySelector(`[data-expose="${node.expose}"]`);
    if (named !== null) ctx.attach?.(named, event.command, event.params);
  }
}

/** The caret of the text field el in code points, as a caret counts on every host. */
// default: a field without a selection holds its caret at the end.
const specCaret = (el) => [...el.value.slice(0, el.selectionStart ?? el.value.length)].length;

/** The UTF-16 offset of the caret caret, in code points, of text, for setSelectionRange. */
const specCaretUnits = (text, caret) => [...text].slice(0, caret).join("").length;

/**
 * Shows the suggestions of the surface for the text field el of the node n in the list that list(rows, mark, pick, hover) creates, a
 * generated suggestion list (docs/spec/spec-renderer.md#generic-kinds), and returns el. The list follows the draft and the caret: it shows
 * while the surface gives rows, each drawn by the item of the suggest, and sits above the field when it fits between the field and the
 * start edge of the window, else below when below has more room, else above, at no distance from the window edge. While it shows, the
 * arrows, Escape, Enter and Tab are its keys and type nothing; a chosen row runs the command of the suggest through ctx, whose answer
 * {text, caret} sets the draft and the caret. A node of no suggest draws no list.
 */
/**
 * The rectangle {left, top, bottom} of the caret, in code points, of the text field el in the viewport: a mirror of the field, a box of its
 * width, font, padding, border and wrap at its place, holds the text before the caret and a marker after it, whose place is the caret,
 * less the scroll of the field. A field the layout does not draw gives its own rectangle.
 */
export function specCaretRect(el, caret) {
  const doc = el.ownerDocument;
  const field = el.getBoundingClientRect();
  // The mirror is the generated genericCaretMirror in the box and the font of the field, whose mark stands at the caret.
  const mirror = genericCaretMirrorPlace(genericCaretMirrorElement(doc, { text: el.value.slice(0, specCaretUnits(el.value, caret)), mark: "\u200b" }),
    { left: field.left, top: field.top, anchor: el });
  const marker = mirror.querySelector(".spec-caret-mirror__mark");
  doc.body.append(mirror);
  const at = marker.getBoundingClientRect();
  mirror.remove();
  if (at.height === 0 && at.top === 0) return { left: field.left, top: field.top, bottom: field.bottom };
  return { left: at.left - el.scrollLeft, top: at.top - el.scrollTop, bottom: at.bottom - el.scrollTop };
}

/** The element name of the rows of the suggestion list of the text widget n, <expose>.suggest; none for a node of no name. */
export const specSuggestName = (n) => (n.expose === "" || n.expose == null ? "" : `${n.expose}.suggest`);

export function specSuggest(ctx, n, el, list) {
  if (n.suggest == null || ctx.suggestions === undefined) return el;
  let shown = null;
  let open = false;
  const close = () => {
    shown?.remove();
    shown = null;
    open = false;
  };
  // An answer of the command sets the draft, the text and the caret of the field.
  const answered = (caret) => {
    if (caret === null) return;
    el.value = ctx.draftOf(n);
    const at = specCaretUnits(el.value, caret);
    el.setSelectionRange(at, at);
    refresh();
  };
  const refresh = () => {
    const { rows, mark } = ctx.suggestions(n, specCaret(el));
    close();
    if (rows.length === 0) return;
    const doc = el.ownerDocument;
    shown = list(rows.map((row) => ({ key: row.key, children: ctx.drawRows(row.nodes) })), mark,
      (key) => ctx.suggestPick(n, key, specCaret(el))?.then(answered),
      // The pointer over a row marks it, as the arrows do.
      (key) => {
        if (ctx.suggestMark(n, key, specCaret(el))) refresh();
      });
    el.after(shown);
    open = true;
    // The list stands at the caret: its start at the caret, above the line of the caret where it fits, else below it.
    const field = el.getBoundingClientRect();
    const caret = specCaretRect(el, specCaret(el));
    // default: a theme without --set-pop-gap places the pop at no gap.
    const gap = parseFloat(doc.defaultView.getComputedStyle(shown).getPropertyValue("--set-pop-gap")) || 0;
    const height = shown.getBoundingClientRect().height + gap;
    const side = specSuggestSide({ top: caret.top, bottom: caret.bottom }, height, doc.defaultView.innerHeight);
    genericSuggestPlace(shown, { left: caret.left, top: side === "above" ? Math.max(0, caret.top - height) : caret.bottom + gap,
      minWidth: Math.max(0, field.right - caret.left) });
  };
  el.addEventListener("input", () => {
    ctx.draft(n, el.value);
    refresh();
  });
  for (const name of ["click", "keyup"]) el.addEventListener(name, (event) => {
    if (name === "keyup" && ["ArrowDown", "ArrowUp", "Escape", "Enter", "Tab"].includes(event.key)) return;
    refresh();
  });
  el.addEventListener("blur", close);
  // The keys of the open list go to it before the commit of the field sees them.
  el.addEventListener("keydown", (event) => {
    if (!open || event.isComposing || !["ArrowDown", "ArrowUp", "Escape", "Enter", "Tab"].includes(event.key)) return;
    event.preventDefault();
    event.stopImmediatePropagation();
    const ran = ctx.suggestKey(n, event.key, specCaret(el));
    if (ran === null) refresh();
    else {
      close();
      ran.then(answered);
    }
  });
  return el;
}

// The readings of a resolved node for the generated drawers (spec-kinds.js): each reads one prop of the node. A prop that is missing or
// of another shape reads as the default of its factory param, as a param that the caller leaves out.

/** The text prop of n: a text, or the JSON text of a number or a boolean; the empty text otherwise. */
// default: a missing text prop is the empty text.
export const specText = (n, prop) => specWord(n.props[prop]) ?? "";

/** The text prop of n, or fallback, the default of its spec param, when the prop is missing or null. */
// default: a missing or null prop reads the default of its spec param.
export const specTextOr = (n, prop, fallback) => specNow(n, prop) ?? fallback;

/** The text prop of n, null when the prop is missing or null. */
export function specNow(n, prop) {
  const value = n.props[prop];
  if (value === undefined || value === null) return null;
  // default: a value of no text reads as the empty text.
  return specWord(value) ?? "";
}

/** The markup that draw(name) gives for the icon that prop of n names, null for a node of no icon. */
export function specIcon(n, prop, draw) {
  const name = specNow(n, prop);
  return name === null || name === "" ? null : draw(name);
}

/** The chosen value prop of n, undefined when the prop is missing or null, as a factory reads a now that the caller leaves out. */
// default: a missing or null prop chooses nothing, undefined.
export const specChosen = (n, prop) => specNow(n, prop) ?? undefined;

/** The boolean prop of n. */
export const specFlag = (n, prop) => n.props[prop] === true;

/** Whether a holder of the drawn node n provides the context name, as accent under a card of the tone end (F1987-6.97). */
export const specContext = (n, name) => Array.isArray(n.context) && n.context.includes(name);

/** The list of the prop of n, as the blocks of a text of runs, and an empty list for any other value (F1987-6.96). */
export const specBlocks = (n, prop) => (Array.isArray(n.props[prop]) ? n.props[prop] : []);

/** The depth prop of n, a count of levels; a missing or negative one is 0. */
export function specDepth(n, prop) {
  const depth = n.props[prop];
  return typeof depth === "number" ? Math.max(Math.trunc(depth), 0) : 0;
}

/** The whole number prop of n, null while the prop is missing or no whole number of 0 or more. */
export const specCount = (n, prop) => (Number.isInteger(n.props[prop]) && n.props[prop] >= 0 ? n.props[prop] : null);

/** The fraction prop of n, null when it is no number. */
export const specFraction = (n, prop) => (typeof n.props[prop] === "number" ? n.props[prop] : null);

/** The options prop of n: each option an object {value, text, icon?, hint?}, or a word that is its value and its text. */
export function specChoices(n, prop) {
  const options = Array.isArray(n.props[prop]) ? n.props[prop] : [];
  return options.map((option) => {
    if (!isObject(option)) {
      // default: an option word of no text is the empty value.
      const word = specWord(option) ?? "";
      return { value: word, text: word };
    }
    // A Select names the text of an option its label (docs/spec/spec-renderer.md#generic-kinds).
    // default: an option without value or text has the empty value and text.
    const choice = { value: specWord(option.value) ?? "", text: specWord(option.text ?? option.label) ?? "" };
    // default: an icon of no text shows no icon, the empty name.
    if (option.icon !== undefined) choice.icon = specWord(option.icon) ?? "";
    // default: a hint of no text shows no hint, the empty text.
    if (option.hint !== undefined) choice.hint = specWord(option.hint) ?? "";
    return choice;
  });
}

/** The element name of n, null when n has none, for a factory whose element name is optional. */
export const specOwn = (n) => (n.expose === "" ? null : n.expose);

/** The element name of the part prop of n: the name of n, a dot and prop; the empty text when n has no name. */
export const specName = (n, prop) => (n.expose === "" ? "" : `${n.expose}.${prop}`);


/** root with the elements of the children of its node appended. */
/** The children of a node as one fragment of the document doc for a slot of a factory, or null while the node has none. */
export function specSlot(doc, children) {
  if (children.length === 0) return null;
  const slot = doc.createDocumentFragment();
  slot.append(...children);
  return slot;
}

export function specParent(root, children) {
  root.append(...children);
  return root;
}

/**
 * The box of radios {box, segments} for n: each radio carries the element name of the part element and its value as its key, and its
 * press runs the select of n with its value.
 */
export function specRadios(ctx, n, element, { box, segments }) {
  for (const { value, el } of segments) {
    if (n.expose !== "") el.dataset.expose = specName(n, element);
    // A radio is keyed by the item of its node and its value, as mygo keys it and gpuikit records the item (F2117).
    el.dataset.key = `${n.item}:${value}`;
    el.addEventListener("click", () => ctx.select(n, value));
  }
  return box;
}

/** The wrap of a select {wrap, box, shown} for n: the box carries the element name of n and the shown value the part element. */
export function specSelectBox(n, element, { wrap, box, shown }) {
  if (n.expose !== "") {
    box.dataset.expose = n.expose;
    shown.dataset.expose = specName(n, element);
  }
  // The box and its shown value are keyed by the item of the node, as mygo keys them and gpuikit records the item (F2117).
  box.dataset.key = n.item;
  shown.dataset.key = n.item;
  // A reader of the box knows the values that its list offers.
  box.dataset.options = JSON.stringify(specChoices(n, "options").map(({ value }) => value));
  return wrap;
}

/** The marks of an option of a select of n: the element name of the part element and its value as its key. */
export const specOption = (n, element) => (item, value) => {
  if (n.expose !== "") item.dataset.expose = specName(n, element);
  item.dataset.key = String(value);
};

/** The label of the time ms since a start: 5s, 1m 5s, 1h 2m (docs/spec/spec-renderer.md#generic-kinds). */
export function specElapsed(ms) {
  const seconds = Math.max(0, Math.floor(ms / 1000));
  if (seconds < 60) return `${seconds}s`;
  if (seconds < 3600) return `${Math.floor(seconds / 60)}m ${seconds % 60}s`;
  return `${Math.floor(seconds / 3600)}h ${Math.floor(seconds / 60) % 60}m`;
}

/** The offset of the local time of the system at the clock ms, minutes east of UTC. */
export const specLocalOffset = (ms) => -new Date(ms).getTimezoneOffset();

const DAY = 86400000;
const HOUR = 3600000;
const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/**
 * The label of a clock time at, in the local time of the offset off, against the clock now (C199 of the room): HH:mm on the day of now,
 * the date before it on another day of its year (Dec 7 23:59, month 12 day 7 23:59) and with the year on another year (Jan 2, 2025 08:00,
 * year 2025 month 1 day 2 08:00), in Korean for a lang of ko; and next, the clock of the next change of the label, null for none.
 */
function specTimeLabel(at, now, lang, offset) {
  const local = new Date(at + offset(at) * 60000);
  const today = new Date(now + offset(now) * 60000);
  const pad = (value) => String(value).padStart(2, "0");
  const clock = `${pad(local.getUTCHours())}:${pad(local.getUTCMinutes())}`;
  const [year, month, day] = [local.getUTCFullYear(), local.getUTCMonth(), local.getUTCDate()];
  const korean = lang.startsWith("ko");
  if (year === today.getUTCFullYear() && month === today.getUTCMonth() && day === today.getUTCDate()) {
    // The label changes at the next local midnight, where the day of now ends.
    return { text: clock, next: Math.floor((now + offset(now) * 60000) / DAY) * DAY + DAY - offset(now) * 60000 };
  }
  if (year === today.getUTCFullYear()) {
    const newYear = Date.UTC(year + 1, 0, 1);
    return { text: korean ? `${month + 1}월 ${day}일 ${clock}` : `${MONTHS[month]} ${day} ${clock}`, next: newYear - offset(newYear) * 60000 };
  }
  return { text: korean ? `${year}년 ${month + 1}월 ${day}일 ${clock}` : `${MONTHS[month]} ${day}, ${year} ${clock}`, next: null };
}

/**
 * The text of the ElapsedText node n at the frame clock now, its prefix and the label of the time since its start, and next, the clock
 * of the next change of the label, at which the host draws its next frame; null for a node of no start, which draws only its prefix. A
 * node of the form time draws the time since its start for an hour and then the clock time of its start (specTimeLabel) in the local
 * time of offset, the zone of the system unless a replay gives one (docs/spec/spec-renderer.md#generic-kinds).
 */
export function specElapsedLabel(n, now, offset = specLocalOffset) {
  const prefix = specText(n, "prefix");
  const start = n.props.start;
  if (typeof start !== "number" || !Number.isFinite(start)) return { text: prefix, next: null };
  if (specText(n, "form") === "time" && now - start >= HOUR) {
    const { text, next } = specTimeLabel(start, now, specText(n, "lang"), offset);
    return { text: `${prefix}${text}`, next };
  }
  const seconds = Math.max(0, Math.floor((now - start) / 1000));
  const step = seconds < 3600 ? 1000 : 60000;
  return { text: `${prefix}${specElapsed(now - start)}`, next: start + (Math.floor((seconds * 1000) / step) + 1) * step };
}

/** The rest of the word before caret in draft while that word starts with @, else null: the prefix that the suggestion list filters by. */
export function specSuggestWord(draft, caret) {
  // The caret counts code points, as on every host: a text of the page counts UTF-16 units.
  const before = [...draft].slice(0, caret).join("");
  const word = before.slice(before.search(/\S*$/));
  return word.startsWith("@") ? word.slice(1) : null;
}

/**
 * The side of the suggestion list of a text area: above the caret {top, bottom} when the list of the height list fits between the caret
 * and the start edge of the window, else below when the window of the height window has more room below than above, else above. The
 * margin to the window is 0.
 */
export function specSuggestSide(caret, list, window) {
  if (list <= caret.top) return "above";
  return window - caret.bottom > caret.top ? "below" : "above";
}

/**
 * The view of a drawn list from its scroll (docs/spec/spec-renderer.md#windowed-lists): from and count are the first drawn row and the
 * number of drawn rows, length the length of the list, top the scroll offset, viewport the visible height and content the scrolled
 * height, which holds the space before and after the drawn rows. The height of a row is the drawn height over the drawn rows, 0 while
 * none is known; with it, the first visible row is the row at the offset and the visible rows the rows that fill the viewport, else the
 * drawn rows. The list is at its end when the viewport reaches the end of the content, and before and after are the space of the rows
 * before and after the drawn rows at the height of a row.
 */
export function specListMeasure({ from, count, length, top, viewport, content, before, after }) {
  const drawn = content - before - after;
  const row = count > 0 && drawn > 0 ? drawn / count : 0;
  const first = row > 0 ? Math.min(Math.max(Math.floor(top / row), 0), Math.max(length - 1, 0)) : from;
  const visible = row > 0 ? Math.min(Math.max(Math.ceil(viewport / row), 1), length - first) : count;
  return { row, first, visible, atEnd: top + viewport >= content - 0.5, before: from * row, after: Math.max(length - from - count, 0) * row };
}

/**
 * The places of the rows of a drawn list of rows of their own heights (docs/spec/spec-renderer.md#windowed-lists): heights holds the
 * measured height of each row of the list, 0 for a row not measured yet, from and count are the drawn rows, top the scroll offset and
 * viewport the visible height. An unmeasured row takes the estimate, the mean of the measured rows, 0 while none is measured. before and
 * after are the heights of the rows before and after the drawn rows, content the sum of all, first the row at the offset and visible the
 * rows that start inside the viewport; while no row is measured they are the drawn rows. endTop is the offset that shows the end row whole.
 */
export function specListRows({ heights, from, count, top, viewport }) {
  const length = heights.length;
  const measured = heights.filter((height) => height > 0);
  const estimate = measured.length > 0 ? measured.reduce((sum, height) => sum + height, 0) / measured.length : 0;
  let content = 0, before = 0, after = 0, first = 0, visible = 0;
  for (let index = 0; index < length; index++) {
    const height = heights[index] > 0 ? heights[index] : estimate;
    if (index < from) before += height;
    else if (index >= from + count) after += height;
    if (content <= top) first = index;
    if (content < top + viewport && content + height > top) visible++;
    content += height;
  }
  if (estimate === 0) [first, visible] = [from, count];
  return { estimate, content, before, after, first, visible, atEnd: top + viewport >= content - 0.5, endTop: Math.max(content - viewport, 0) };
}

/** Whether the drawn list n keeps its view at its end: a list of stick end whose view was at its end. */
export const specStickEnd = (n, atEnd) => n.list?.stick === "end" && atEnd;

/**
 * Draws the rows of the drawn list n, the elements children, each in a row box of row(), in box, the generated list box, and returns
 * the scroller of the list, a generated column that scrolls on y and fills its room (docs/spec/spec-renderer.md#windowed-lists). The
 * space of the rows before and after the window is a margin of box at the sum of the heights of those rows (specListRows): each row
 * box is measured by its key once the host placed the tree, and an unmeasured row takes the mean. Then the scroller takes the ui.scroll
 * of the service, else keeps the end of a list of stick end that was at its end, else its last offset, and reports its view; each scroll
 * reports the view again. A node of no list, or a context of no host, draws box.
 */
export function specList(ctx, n, box, children, row) {
  const boxes = children.map((child) => specParent(row(), [child]));
  for (const each of boxes) box.append(each);
  // The list and the row of each child are boxes of the layout engine, at the paths of its parts (spec-place.js).
  specBox(ctx.boxes, n.path, n.kind, box);
  boxes.forEach((each, i) => specBox(ctx.boxes, `${n.path}/row/${i}`, "genericListRow", each));
  if (n.list == null || ctx.listDrawn === undefined) return box;
  const doc = box.ownerDocument;
  const kept = ctx.listKept(n);
  const from = Number.isSafeInteger(n.props.from) ? n.props.from : 0;
  const length = Number.isSafeInteger(n.props.length) ? n.props.length : 0;
  const count = children.length;
  // The key of each drawn row that core holds; an empty row has none and is not measured.
  children.forEach((child, i) => { if (!child.empty && child.item !== "") kept.keys.set(from + i, child.item); });
  // default: a row not measured yet has the height 0 until it draws.
  const heights = () => Array.from({ length }, (_, index) => kept.heights.get(kept.keys.get(index)) ?? 0);
  // The space of the rows before and after the window is a generated space of their height on each side of box.
  const before = genericListSpaceElement(doc);
  const after = genericListSpaceElement(doc);
  // The spaces are leaves of the layout engine of the height of their rows.
  const place = (top, viewport) => {
    const rows = specListRows({ heights: heights(), from, count, top, viewport });
    genericListSpacePlace(before, { height: rows.before });
    genericListSpacePlace(after, { height: rows.after });
    return rows;
  };
  place(kept.top, 0);
  // The rows scroll in the generated scroll box of the list.
  const scroller = genericListScrollElement(doc);
  scroller.append(before, box, after);
  specBox(ctx.boxes, `${n.path}/scroll`, "genericListScroll", scroller);
  specBox(ctx.boxes, `${n.path}/before`, "genericListSpace", before);
  specBox(ctx.boxes, `${n.path}/after`, "genericListSpace", after);
  const report = () => {
    const rows = specListRows({ heights: heights(), from, count, top: scroller.scrollTop, viewport: scroller.clientHeight });
    ctx.listView(n, { row: rows.estimate, first: rows.first, visible: rows.visible, atEnd: rows.atEnd }, scroller.scrollTop);
  };
  scroller.addEventListener("scroll", report, { passive: true });
  ctx.listDrawn(n, () => {
    // Each drawn row is measured once the host placed the tree, then the space before and after takes the measured heights.
    boxes.forEach((each, i) => {
      const key = kept.keys.get(from + i);
      if (!children[i].empty && key !== undefined && each.offsetHeight > 0) kept.heights.set(key, each.offsetHeight);
    });
    const rows = place(kept.top, scroller.clientHeight);
    // The spaces took the measured rows, so the engine places the tree again before the scroll is set.
    // silent: a context of no layout engine, as a test draws it, places nothing again.
    ctx.place?.();
    const to = ctx.scrollRequest(n);
    if (to === "start") scroller.scrollTop = 0;
    else if (to === "end" || specStickEnd(n, kept.atEnd)) scroller.scrollTop = Math.max(scroller.scrollHeight - scroller.clientHeight, rows.endTop);
    else scroller.scrollTop = kept.top;
    report();
  });
  return scroller;
}
