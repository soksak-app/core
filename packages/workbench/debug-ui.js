// The debug view (docs/spec/debug.md).
//
// A [data-native-modal] dialog: the host draws a copy of this element, so listeners on its
// controls do not run there. A button, the box of a select and its options have data-key, and answer() presses the element of
// that key in this card, whose listeners run: a button runs its command (data-command), the box opens its list and an option
// chooses. A text field has data-set, and answer() runs its command with the value that the copy answered.
import { standIn } from "./compositor.js";
import { debug, native, overlay } from "./host.js";
import { CHROME } from "./chrome-metrics.js";
import { bind, commandOf, delegate, mark, run } from "./commands.js";
import { formField, formSelect } from "./components-form.js";
import { MODAL_KEY } from "./card.js";
import { designIcon } from "./icons.js";
import { registry } from "./exposure.js";
import { hideError, showError } from "./shown-errors.js";
import { debugButton, debugCard, debugLineElement, debugProgressBarElement, debugProgressTextElement, debugNoteElement, debugRow, debugPathElement, debugFileActionsElement, debugFileSpaceElement, debugScrim, debugTimelineRowElement } from "./components-debug.js";
import { newestFirst } from "./debug-order.js";
import { viewingOf } from "./debug-viewing.js";
import { CHANNELS, CLEAR_FILTER, CONTEXT_ROWS, HOLD_LIMIT, PAGE_ROWS, compareRows, eventLine, isEventFile, keyOf, LAYERS, LEVELS, mergeRows, queryOf, rowId } from "./debug-timeline.js";
import { compareStates, parseState, stateFiles, stateLines } from "./debug-state.js";
import { restoreScroll, scrollPositions } from "./scroll-keep.js";

/** The name of the view: its visible title and the name the host gives its window. */
const NAME = "디버그";

// Optional diagnostic input for this document lifetime. Ordinary file reads,
// saves and state recording still use the real host; only the list source varies.
let fixtureEntries = null;
export function setDebugFixtureEntries(entries) {
  closeDebug();
  fixtureEntries = entries === null ? null : structuredClone(entries);
}
const debugListing = async () => fixtureEntries === null ? debug.files() : structuredClone(fixtureEntries);

/* The elements exist only while the view is open. */
let scrim = null;
let card = null;
let list = null;
let view = null;
let text = null;
let image = null;
let timelineView = null;
let timelineRows = null;
let stateBox = null;
let stateTree = null;
let stateDiffs = null;
/** The selects of the card by key, each with the choices and now that it shows (choice). */
let selects = new Map();

/** The path of the state file that opening wrote, or null. */
let recorded = null;
/** The exact still paths returned by the current opening's host recording. */
let captures = [];
/** The listed files of logs/. */
let entries = [];
/** The file that the view shows, {path, size, truncated}, or null while the list is shown. */
let viewing = null;
/**
 * The timeline of the event files {filter, rows, ids, older, tail, following, appended, omitted, selected, token}, or null while the list
 * or a file is shown. `rows` are the rows of the pages that the host answered, in key order, and `ids` holds their identities; `older`
 * says that a row before the first one may exist; `tail` is the greatest `seq` of each process when the newest page was read;
 * `omitted` counts the oldest rows that following left out; `selected` maps the identity of each selected row to the row. `token`
 * identifies the timeline to a read that finishes after the timeline was replaced.
 */
let timeline = null;
/** The state file that the view shows {path, state, lines, with, differences}, or null while another content is shown. */
let stateShown = null;
/** The running or last operation {action, path, state}, with {written, total} for a save of the logs folder, or null. */
let operation = null;
/** The error of the last failed step or operation, or null. */
let failure = null;
/** The errors of the event files that the last page of the query left out (docs/spec/logging.md#query). */
let rejected = [];
/** The scroll position of the shown content in points that the native modal reported; negative while it is pulled past its start. */
let paneScroll = 0;

/* Called when the view draws or closes. The exposure module registers it. */
let drawn = () => {};

/** Registers the function called when the view draws or closes. */
export function onDebugDrawn(fn) {
  drawn = fn;
}

/** Whether the page last told the host that the view follows the event files; a new document starts not following. */
let toldFollowing = false;

/**
 * Tells the host with `debugFollow` whether the view follows the event files when that changed since the last call: the view follows
 * while it is open, its timeline is shown and following is on, and only a window that follows receives `debug-log-changed`
 * (docs/spec/debug.md#files). A failed call is shown by the error display.
 */
function tellFollowing() {
  const following = card !== null && timeline !== null && timeline.following;
  if (debug === null || following === toldFollowing) return;
  toldFollowing = following;
  debug.follow(following).catch((reason) => {
    fail("follow", reason);
    draw();
  });
}

/** The warning beside the save of the selected rows (docs/spec/logging.md#privacy). */
const SELECTION_WARNING = "저장한 파일에는 입력한 글자가 들어 있을 수 있다.";

/** The timeline part of the status core.debug. */
function timelineState() {
  if (timeline === null) return null;
  return {
    following: timeline.following, appended: timeline.appended, held: timeline.rows.length, older: timeline.older, omitted: timeline.omitted,
    context: timeline.context.size, selected: timeline.selected.size, warning: SELECTION_WARNING, start: timeline.start, tail: timeline.tail,
    ...timeline.filter,
  };
}

/** The state part of the status core.debug. */
function stateStatus() {
  if (stateShown === null) return null;
  return { path: stateShown.path, lines: stateShown.lines.length, with: stateShown.with, differences: stateShown.differences.length };
}

/** The status core.debug. */
export function debugState() {
  return { open: card !== null, recorded, captures: [...captures], entries, viewing, timeline: timelineState(), state: stateStatus(), scroll: debugScroll(), operation, error: failure };
}

/** A size in bytes as text. */
function sizeText(size) {
  if (size < 1024) return `${size} B`;
  if (size < 1024 * 1024) return `${(size / 1024).toFixed(1)} KB`;
  return `${(size / 1024 / 1024).toFixed(1)} MB`;
}

/**
 * A modification time in milliseconds since the epoch as text in the local time zone, in the Korean form of the text of the view:
 * `year/month/day <Korean morning or afternoon mark> hour:minute:second` with a 12-hour clock. The view composes the text from the fields of the date because
 * the ko-KR form of Intl.DateTimeFormat changes with the ICU data of the runtime (ICU 78 writes `1970. 1. 1.`, ICU 79 `1970/1/1`).
 */
function timeText(modified) {
  const date = new Date(modified);
  const two = (value) => String(value).padStart(2, "0");
  const hours = date.getHours();
  return `${date.getFullYear()}/${date.getMonth() + 1}/${date.getDate()} ${hours < 12 ? "오전" : "오후"} ${hours % 12 || 12}:` +
    `${two(date.getMinutes())}:${two(date.getSeconds())}`;
}

/** Draws the list and, while the view is open, updates the view of the host. */
function draw() {
  if (!card) return;
  queueMicrotask(() => {
    drawn();
    tellFollowing();
  });
  // The same content keeps its scroll position; another content starts at the top, and the text of a file at its end.
  const positions = scrollPositions(card);
  const pane = card.querySelector(".dbg-card__pane");
  pane.dataset.scrollKey = viewing !== null ? `view:${viewing.path}` : timeline !== null ? "timeline" : stateShown !== null ? `state:${stateShown.path}` : "list";
  if (viewing === null && timeline === null) delete pane.dataset.scrollEnd;
  else pane.dataset.scrollEnd = "";
  list.textContent = "";
  for (const file of entries) {
    const row = debugRow();
    const path = debugPathElement(document, { text: file.path });
    const facts = debugNoteElement(document, { text: `${sizeText(file.size)} · ${timeText(file.modified)}` });
    const acts = debugFileActionsElement(document.createElement("span"));
    const isState = stateFiles([file]).length === 1;
    const fill = { fill: true };
    acts.append(isState ? debugButton(`state:${file.path}`, "core.debug.state", "상태", "core.debug.state", { path: file.path }, fill) : debugFileSpaceElement(document));
    acts.append(debugButton(`view:${file.path}`, "core.debug.view", "보기", "core.debug.view", { path: file.path }, fill));
    acts.append(debugButton(`save:${file.path}`, "core.debug.save", "저장", "core.debug.save", { path: file.path }, fill));
    row.append(path, facts, acts);
    list.appendChild(row);
  }
  list.hidden = viewing !== null || timeline !== null || stateShown !== null;
  view.hidden = viewing === null;
  timelineView.hidden = timeline === null;
  stateBox.hidden = stateShown === null;
  if (timeline !== null) drawTimeline();
  if (stateShown !== null) drawState();
  if (viewing !== null) {
    view.querySelector(".dbg-path").textContent = `${viewing.path} · ${sizeText(viewing.size)}`;
    view.querySelector(".dbg-card__bar .dbg-note").hidden = !viewing.truncated;
  }
  const problems = [...(failure === null ? [] : [failure]), ...(timeline === null ? [] : rejected.map((text) => `rejected: ${text}`))];
  if (problems.length === 0) hideError(document, "debug");
  else showError(document, "debug", problems.join("\n"));
  // A save of the logs folder shows its progress and keeps its button disabled while the host writes.
  const writing = operation?.action === "save-all" && operation.state === "running" && operation.total !== undefined;
  const progress = card.querySelector(".dbg-card__progress");
  progress.hidden = !writing;
  card.querySelector('[data-key="save-all"]').disabled = operation?.action === "save-all" && operation.state === "running";
  if (writing) {
    const bar = debugProgressBarElement(document, operation.written / Math.max(1, operation.total));
    bar.dataset.expose = "core.debug.progress";
    progress.replaceChildren(bar, debugProgressTextElement(document, { text: `${megabytes(operation.written)} / ${megabytes(operation.total)} MB` }));
  }
  overlay.update(card);
  const rect = cardRect();
  if (native) overlay.place(card, rect);
  else standIn(true, rect);
  restoreScroll(card, positions);
}

/** Draws the filters and the rows of the timeline. Attributes carry the values because the host draws a copy of the element. */
function drawTimeline() {
  for (const [member, expose, label, values] of FILTER_SELECTS) filterSelect(member, expose, label, values, timeline.filter[member]);
  for (const field of timelineView.querySelectorAll("input[data-set]")) field.setAttribute("value", timeline.filter[field.dataset.set]);
  const follow = timelineView.querySelector('[data-key="timeline-follow"]');
  mark(follow, "core.debug.timeline.follow", { on: !timeline.following });
  // The label of the workbench button is its span, so the button keeps the look of its label.
  follow.querySelector(".ui-button__label").textContent = timeline.following ? "따라가기 멈춤" : "따라가기 다시 시작";
  timelineView.querySelector('[data-key="timeline-older"]').hidden = !timeline.older;
  timelineRows.textContent = "";
  const omittedLabel = timelineView.querySelector('[data-expose="core.debug.timeline.omitted"]');
  omittedLabel.hidden = timeline.omitted === 0;
  omittedLabel.textContent = `앞쪽 ${timeline.omitted}행은 보관하지 않음`;
  timeline.rows.forEach((row, index) => {
    const selected = timeline.selected.has(rowId(row));
    const pick = debugTimelineRowElement(document.createElement("div"));
    pick.dataset.selected = String(selected);
    const choose = debugButton(`select:${index}`, "core.debug.timeline.select", selected ? "●" : "○", "core.debug.timeline.select", { row: index, selected: !selected });
    choose.setAttribute("aria-label", selected ? "행 선택 해제" : "행 선택");
    const around = debugButton(`context:${index}`, "core.debug.timeline.context", "주변", "core.debug.timeline.context", { row: index });
    around.setAttribute("aria-label", "행 주변 보기");
    // A row is keyed by its number, as core.debug.timeline.select names it, mygo keys it and gpuikit records the item (F2117).
    // A row that is only context is indented by two spaces, as `sok debug query` prints it.
    const isContext = timeline.context.has(rowId(row));
    const el = debugLineElement(document, { name: "core.debug.timeline.row", text: (isContext ? "  " : "") + eventLine(row.event), context: isContext, selected });
    el.dataset.key = String(index);
    pick.append(choose, around, el);
    timelineRows.appendChild(pick);
  });
}

/** Draws the tree of the shown state file, the choice of the file to compare with, and the differences. */
function drawState() {
  stateBox.querySelector(".dbg-path").textContent = stateShown.path;
  const files = stateFiles(entries).filter((path) => path !== stateShown.path).map((path) => ({ value: path, text: path }));
  // default: a state view that compares with no other file chooses the no-compare choice (its no-compare text), the empty value.
  const compare = choice("state-with", "core.debug.state.with", "비교할 상태 파일", [{ value: "", text: "비교 안 함" }, ...files], stateShown.with ?? "",
    "core.debug.state.compare", "with");
  const place = stateBox.querySelector(".dbg-card__choice");
  if (compare.parentElement !== place) place.replaceChildren(compare);
  stateDiffs.textContent = "";
  for (const [index, { path, a, b }] of stateShown.differences.entries()) {
    // default: a path that exists in only one of the compared files has no value in the other, shown as the Korean text for "none" in parentheses.
    const el = debugLineElement(document, { name: "core.debug.state.difference", text: `${path}: ${a ?? "(없음)"} -> ${b ?? "(없음)"}` });
    el.dataset.key = String(index);
    stateDiffs.appendChild(el);
  }
  stateTree.textContent = "";
  for (const [index, { depth, key, value, size }] of stateShown.lines.entries()) {
    const el = debugLineElement(document, { name: "core.debug.state.line", text: `${"  ".repeat(depth)}${key}${value === null ? ` ${size}` : `: ${value}`}` });
    el.dataset.key = String(index);
    stateTree.appendChild(el);
  }
}

/** A filter control of the timeline: its key is the filter member that it sets. */
function filterControl(el, name, expose, label) {
  el.dataset.set = name;
  el.dataset.expose = expose;
  el.setAttribute("aria-label", label);
  mark(el, "core.debug.timeline.filter", {}, name);
  return el;
}

/** A text field for a filter member of the timeline, the field of controlsTextInput (docs/spec/components/controls.json). */
function filterField(name, expose, label) {
  return filterControl(formField(document, { placeholder: label, label }), name, expose, label);
}

/** The selects of the timeline filter: the member that each sets, its element name, its label and its values. */
const FILTER_SELECTS = [
  ["channel", "core.debug.timeline.channel", "channel", CHANNELS],
  ["level", "core.debug.timeline.level", "가장 낮은 level", LEVELS],
  ["layer", "core.debug.timeline.layer", "layer", ["all", ...LAYERS]],
];

/** The select of a filter member of the timeline, which shows now; its box carries the member as data-set, as a field of the filter does. */
function filterSelect(name, expose, label, values, now) {
  const wrap = choice(`filter:${name}`, expose, label, values.map((value) => ({ value, text: value })), now, "core.debug.timeline.filter", name);
  wrap.querySelector(".set-select").dataset.set = name;
  return wrap;
}

/**
 * The select of the view of key (controlsSelect of docs/spec/components/controls.json): the box of the element name expose, labelled label,
 * that shows the choice of now among choices [{value, text}], and its list of the options core.debug.option. A choice of a new value runs
 * command with the value as the parameter valueName. key names the box, and key/index each option, for the card copy that the host draws:
 * answer presses the element of the key in this card.
 */
function debugChoice(key, expose, label, choices, now, command, valueName) {
  const { wrap, box, shown } = formSelect(document, { label, options: choices, now, report: (text) => showError(document, "debug", text),
    chevron: designIcon("settings-down"), check: designIcon("settings-check"), gap: parseFloat(CHROME["set-pop-gap"]), edge: parseFloat(CHROME["set-pop-edge"]),
    choose: (value, el) => el.dispatchEvent(new (el.ownerDocument.defaultView.CustomEvent)("debug-choose", { detail: value })),
    option: (item, value) => {
      item.dataset.key = `${key}/${choices.findIndex((each) => each.value === value)}`;
      item.dataset.expose = "core.debug.option";
    } });
  box.dataset.key = key;
  box.dataset.expose = expose;
  bind(box, command, (e) => ({ [valueName]: e.detail }), { event: "debug-choose" });
  box.dataset.value = valueName;
  shown.dataset.expose = "core.settings-tab.select-value";
  return wrap;
}

/**
 * The select of key with its choices and now (debugChoice). It is drawn again only when its choices or now changed, in the place of the one
 * drawn before, so a list that the person opened stays open across the draws of the view.
 */
function choice(key, expose, label, choices, now, command, valueName) {
  const drawn = JSON.stringify([choices, now]);
  const before = selects.get(key);
  if (before?.drawn === drawn) return before.wrap;
  const wrap = debugChoice(key, expose, label, choices, now, command, valueName);
  selects.set(key, { wrap, drawn });
  before?.wrap.replaceWith(wrap);
  return wrap;
}

/** Records a failed step or operation and shows it. */
function fail(step, reason) {
  failure = `${step}: ${reason instanceof Error ? reason.message : String(reason)}`;
}

/** The value of every status that the registry serves, core and surface, by name and surface. */
async function pageStatuses() {
  const reads = [];
  for (const entry of registry.list().status.filter((declared) => declared.registered)) {
    const owners = registry.registrants("status", entry.name);
    for (const surface of owners.length ? owners : [null]) {
      const params = surface === null ? { name: entry.name } : { name: entry.name, surface };
      reads.push(registry.handle({ method: "status.get", params }).then((reply) => ({ name: entry.name, surface, ...reply })));
    }
  }
  return Promise.all(reads);
}

function cardRect() {
  const plane = document.getElementById("plane").getBoundingClientRect();
  const r = card.getBoundingClientRect();
  return { x: r.left - plane.left, y: r.top - plane.top, w: r.width, h: r.height };
}

function makeCard() {
  const el = debugCard(NAME);
  el.querySelector(".dbg-card__actions").append(
    debugButton("save-all", "core.debug.save-all", "모두 저장", "core.debug.save-all", {}),
    debugButton("timeline", "core.debug.timeline", "타임라인", "core.debug.timeline", {}));
  el.querySelector(".dbg-card__view .dbg-card__bar").prepend(debugButton("list", "core.debug.list", "목록", "core.debug.list", {}));
  el.querySelector(".dbg-card__state .dbg-card__bar").prepend(debugButton("state-list", "core.debug.state.list", "목록", "core.debug.list", {}));
  el.querySelector(".dbg-card__save").prepend(debugButton("timeline-save", "core.debug.timeline.save", "선택한 행 저장", "core.debug.timeline.save", {}));
  el.querySelector('[data-expose="core.debug.timeline.warning"]').textContent = SELECTION_WARNING;
  el.querySelector(".dbg-card__timeline .dbg-card__bar").prepend(
    debugButton("timeline-list", "core.debug.timeline.list", "목록", "core.debug.list", {}),
    debugButton("timeline-follow", "core.debug.timeline.follow", "따라가기 멈춤", "core.debug.timeline.follow", { on: false }),
    debugButton("timeline-older", "core.debug.timeline.older", "이전 행", "core.debug.timeline.older", {}));
  // The text field of the rows sits in the bar after its buttons and fills the rest of the bar (docs/spec/debug.md).
  const text = filterField("text", "core.debug.timeline.text", "찾을 글자");
  el.querySelector(".dbg-card__timeline .dbg-card__bar").append(text);
  el.querySelector(".dbg-card__filters").append(
    // default: a select drawn before the timeline shows the first value; drawTimeline shows the value of the filter.
    ...FILTER_SELECTS.map(([member, expose, label, values]) => filterSelect(member, expose, label, values, undefined)),
    filterField("class", "core.debug.timeline.class", "class"),
    filterField("event", "core.debug.timeline.event", "event 이름"),
    filterField("event_prefix", "core.debug.timeline.event-prefix", "event 이름의 앞부분"),
    filterField("surface", "core.debug.timeline.surface", "surface"),
    filterField("session", "core.debug.timeline.session", "session"),
    filterField("cid", "core.debug.timeline.cid", "correlation identifier"),
    filterField("run", "core.debug.timeline.run", "run 식별자"),
    filterField("from", "core.debug.timeline.from", "시작 시각 (UTC)"),
    filterField("to", "core.debug.timeline.to", "끝 시각 (UTC)"));
  // Without a host this document's card receives input; a control runs the command that it points to.
  delegate(el);
  return el;
}

/**
 * Handles one answer of the card copy that the host draws: key is the control and value its value. The native modal
 * also reports the scroll position of the shown content, which is state and not a command.
 */
function answer(key, val) {
  if (!card || key === "") return;
  if (key === "scroll") {
    // A position is a measurement of the native modal: it is negative while the content is pulled past its start, so it is
    // kept as reported. Only a value that is not a finite number is refused.
    const top = typeof val === "string" && val.trim() === "" ? NaN : Number(val);
    if (!Number.isFinite(top)) throw new Error(`debug scroll position is not a number: ${val}`);
    paneScroll = top;
    drawn();
    return;
  }
  // The copy runs no listener of its own, so a press in it is the press of the same element of this card: a button runs its command
  // (delegate), the box of a select opens or closes its list and an option chooses its value. The copy then shows what the press changed.
  // A key answer is the key of the box in the copy, which the box of this card hears as its own key.
  const pressed = card.querySelector(`[data-key="${CSS.escape(key)}"]`);
  if (pressed) {
    if (typeof val === "string" && val.startsWith(MODAL_KEY)) pressed.dispatchEvent(new KeyboardEvent("keydown", { key: val.slice(MODAL_KEY.length), bubbles: true, cancelable: true }));
    else pressed.click();
    if (card) overlay.update(card);
    return;
  }
  const field = card.querySelector(`input[data-set="${CSS.escape(key)}"]`);
  if (!field) throw new Error(`debug control ${key} is not in the card`);
  const found = commandOf(field, val);
  return run(found.name, found.params);
}

/** The scroll position of the shown content in points. */
export const debugScroll = () => (native ? paneScroll : card ? card.querySelector(".dbg-card__pane").scrollTop : 0);

/**
 * Opens the view: records the state into logs/, then lists the files of logs/. A failed step is shown in the view and
 * the next step still runs.
 */
export async function openDebug() {
  if (!debug) throw new Error("the debug view needs the application host");
  if (card) return;
  scrim = debugScrim(NAME);
  selects = new Map();
  card = makeCard();
  scrim.appendChild(card);
  document.body.appendChild(scrim);
  list = card.querySelector(".dbg-card__list");
  view = card.querySelector(".dbg-card__view");
  text = view.querySelector(".dbg-card__text");
  image = view.querySelector(".dbg-card__image");
  // An image has no height before it loads, so the card measured at the first draw is too low for the native modal. The load of
  // the image places the modal again with the height of the card that holds it; an image that the list replaced is not drawn.
  // The status reports the load, so a reader of the status waits for the image instead of measuring the card without it.
  image.addEventListener("load", () => {
    if (viewing?.kind !== "image") return;
    viewing = { ...viewing, loaded: true };
    draw();
  });
  timelineView = card.querySelector(".dbg-card__timeline");
  timelineRows = timelineView.querySelector(".dbg-card__rows");
  stateBox = card.querySelector(".dbg-card__state");
  [stateDiffs, stateTree] = stateBox.querySelectorAll(".dbg-card__rows");
  viewing = null;
  timeline = null;
  stateShown = null;
  recorded = null;
  captures = [];
  entries = [];
  operation = null;
  failure = null;
  paneScroll = 0;
  const opened = card;
  const rect = cardRect();
  if (native) {
    card.style.visibility = "hidden";
    overlay.show(card, rect, answer, () => closeDebug());
  } else {
    standIn(true, rect);
  }
  draw();
  try {
    const record = await debug.record(await pageStatuses());
    recorded = record.path;
    // Non-diagnostic hosts emit no captures field. An actual returned array is
    // copied without discovering files or inferring a path from the state file.
    captures = record.captures === undefined ? [] : [...record.captures];
  } catch (reason) {
    fail("record", reason);
  }
  try {
    entries = newestFirst(await debugListing());
  } catch (reason) {
    fail("list", reason);
  }
  if (card === opened) draw();
}

/** Closes the view. */
export function closeDebug() {
  if (!card) return;
  queueMicrotask(() => {
    drawn();
    tellFollowing();
  });
  if (native) overlay.hide(card);
  else standIn(false);
  hideError(document, "debug");
  scrim.remove();
  scrim = null;
  card = null;
  list = null;
  view = null;
  text = null;
  image = null;
  timelineView = null;
  timelineRows = null;
  stateBox = null;
  stateTree = null;
  stateDiffs = null;
  viewing = null;
  timeline = null;
  stateShown = null;
}

/** Shows the content of one text file of logs/ in the view. */
export async function viewDebugFile(path) {
  if (!card) throw new Error("the debug view is not open");
  failure = null;
  timeline = null;
  stateShown = null;
  try {
    const read = await debug.read({ path });
    text.textContent = read.kind === "text" ? read.text : "";
    text.hidden = read.kind !== "text";
    image.hidden = read.kind !== "image";
    image.alt = read.kind === "image" ? read.path : "";
    if (read.kind === "image") image.src = read.image;
    else image.removeAttribute("src");
    // A text is shown when it is assigned; an image is shown when its load event comes.
    viewing = viewingOf(read);
  } catch (reason) {
    fail("view", reason);
    throw reason;
  } finally {
    draw();
  }
}

/** Shows the list of files again. */
export function listDebugFiles() {
  if (!card) throw new Error("the debug view is not open");
  viewing = null;
  timeline = null;
  stateShown = null;
  text.textContent = "";
  image.removeAttribute("src");
  draw();
}

/* The reads and changes of the timeline, one after another: a notice that arrives during a read waits, so a row is read once. */
let reading = Promise.resolve();

/** Runs `task` after the earlier tasks of the timeline; the task's own result or failure is the answer. */
function exclusive(task) {
  const run = reading.then(task);
  // The next task starts when this one ended, whatever its outcome; the outcome itself is the answer that the caller receives.
  reading = Promise.allSettled([run]);
  return run;
}

/** Asks the host for a page of the query. */
async function pageOf(request) {
  const page = await debug.query(request);
  if (page === null || typeof page !== "object" || !Array.isArray(page.rows) || typeof page.tail !== "object" || !Array.isArray(page.rejected)) {
    throw new Error(`the host answered a page without rows, a tail and the rejected files: ${JSON.stringify(page)}`);
  }
  rejected = page.rejected;
  return page;
}

/** A timeline of the newest page of a query (in descending order) with the selection and the following that it keeps. */
function freshTimeline(filter, page, selected, following) {
  const rows = page.rows.toReversed();
  // start is the tail of the page that showed the timeline, so the appended rows are the rows after it up to the tail of the last read.
  return { filter, rows, ids: new Set(rows.map(rowId)), context: new Set(), older: page.next !== null, start: page.tail, tail: page.tail, following, appended: 0, omitted: 0, selected, token: {} };
}

/** Shows the newest rows of the event files of the logs folder, one page of the query of the host. */
export function showDebugTimeline() {
  if (!card) throw new Error("the debug view is not open");
  failure = null;
  return exclusive(async () => {
    try {
      const filter = { ...CLEAR_FILTER };
      const page = await pageOf({ ...queryOf(filter), order: "desc", limit: PAGE_ROWS });
      timeline = freshTimeline(filter, page, new Map(), true);
      viewing = null;
      stateShown = null;
      text.textContent = "";
      image.removeAttribute("src");
    } catch (reason) {
      timeline = null;
      fail("timeline", reason);
      throw reason;
    } finally {
      draw();
    }
  });
}

/**
 * Adds the rows that the pages bring to the held rows in key order, once each. When the held rows would pass HOLD_LIMIT, the oldest
 * rows leave the view and are counted in `omitted`. The rows of the context of a row (`asContext`) that were not held are held as
 * context; a row that a page of the filter brings and that was held as context is a row of the filter from then on. Returns the
 * timeline with the rows and the number of rows that were new.
 */
function withPage(current, rows, asContext = false) {
  const fresh = rows.filter((row) => !current.ids.has(rowId(row)));
  let merged = mergeRows(current.rows, fresh);
  const shed = Math.max(0, merged.length - HOLD_LIMIT);
  merged = merged.slice(shed);
  const ids = new Set(merged.map(rowId));
  const brought = new Set(rows.map(rowId));
  const context = new Set([...current.context].filter((id) => ids.has(id) && (asContext || !brought.has(id))));
  if (asContext) for (const row of fresh) if (ids.has(rowId(row))) context.add(rowId(row));
  return { timeline: { ...current, rows: merged, ids, context, omitted: current.omitted + shed, older: current.older || shed > 0 }, fresh: fresh.length };
}

/**
 * Asks for the rows that the files gained after the `tail` of the shown timeline and adds them in key order. The rows keep their
 * identity, so the selection stays; the filter stays. A read that fails stops following and shows the error; the answer is that
 * error, or null. A read that finishes after the timeline was replaced or stopped is discarded and leaves the tail, so the next read
 * starts there.
 */
function followGrowth() {
  return exclusive(async () => {
    const current = timeline;
    if (card === null || current === null || !current.following) return null;
    try {
      const request = { ...queryOf(current.filter), order: "asc", limit: PAGE_ROWS, since: current.tail };
      let next = { ...current };
      let tail = null;
      let appended = 0;
      for (let after; ;) {
        const page = await pageOf(after === undefined ? request : { ...request, after });
        // The tail of the first page is the tail of the whole read: a row that the later pages hold and that arrived after it is read again.
        // default: the first page of a read sets the tail of the whole read; later pages keep it.
        tail ??= page.tail;
        const added = withPage(next, page.rows);
        next = added.timeline;
        appended += added.fresh;
        if (page.next === null) break;
        after = page.next;
      }
      if (timeline === null || timeline.token !== current.token || !timeline.following) return null;
      const unmarked = next.context.size !== timeline.context.size;
      timeline = { ...timeline, rows: next.rows, ids: next.ids, context: next.context, omitted: next.omitted, older: next.older, tail, appended: timeline.appended + appended };
      // A notice that adds nothing and ends no context draws nothing: the host calls of a draw are recorded events, and each of them is written.
      if (appended > 0 || unmarked) draw();
      return null;
    } catch (reason) {
      if (timeline !== null && timeline.token === current.token) timeline = { ...timeline, following: false };
      fail("follow", reason);
      draw();
      return reason;
    }
  });
}

/* The host events of a save of the logs folder (docs/spec/debug.md): the host writes one save at a time, so a page that was
   reloaded while a save writes takes the save of the events as its operation. */
if (debug) {
  debug.onSaveProgress(({ saved, written, total }) => {
    operation = { action: "save-all", path: saved, state: "running", written, total };
    draw();
  });
  debug.onSaveDone(({ saved, error: reason }) => {
    // default: a page that did not see the start of the save knows no total and shows the save as ended.
    const total = operation?.path === saved ? operation.total ?? 0 : 0;
    // default: a failed write keeps the bytes that the last progress reported.
    const written = reason === null ? total : operation?.path === saved ? operation.written ?? 0 : 0;
    operation = { action: "save-all", path: saved, state: reason === null ? "done" : "failed", written, total };
    if (reason !== null) fail("save-all", reason);
    draw();
  });
}

/* The host event `debug-log-changed {path, size, notices, coalesced}` (docs/spec/debug.md#following): asks for what grew while the timeline follows. The host bounds the rate of the notices. */
if (debug) {
  debug.onChanged(({ path }) => {
    if (timeline === null || !timeline.following || !isEventFile(path)) return;
    // A failed read is shown by the error display and stops following; the notice has no caller to throw to.
    return followGrowth();
  });
}

/** Stops or resumes following the files; resuming first reads what grew while stopped. The same call again changes nothing. */
export async function followDebugTimeline(on) {
  if (!card) throw new Error("the debug view is not open");
  if (timeline === null) throw new Error("the debug timeline is not shown");
  if (typeof on !== "boolean") throw new Error(`timeline follow must be a boolean, found ${JSON.stringify(on)}`);
  failure = null;
  timeline = { ...timeline, following: on };
  draw();
  if (on) {
    const failed = await followGrowth();
    if (failed !== null) throw failed;
  }
}

/** Asks for the page of rows before the oldest held row and puts it in front of them. */
export function olderDebugTimeline() {
  if (!card) throw new Error("the debug view is not open");
  if (timeline === null) throw new Error("the debug timeline is not shown");
  failure = null;
  return exclusive(async () => {
    const current = timeline;
    if (current === null || !current.older || current.rows.length === 0) return;
    try {
      // counts items: the rows of the timeline.
      if (current.rows.length >= HOLD_LIMIT) throw new Error(`the timeline holds ${HOLD_LIMIT} rows; narrow the filter or the time`);
      const limit = Math.min(PAGE_ROWS, HOLD_LIMIT - current.rows.length);
      const page = await pageOf({ ...queryOf(current.filter), order: "desc", limit, after: keyOf(current.rows[0]) });
      if (timeline === null || timeline.token !== current.token) return;
      const added = withPage(timeline, page.rows);
      timeline = { ...added.timeline, older: page.next !== null || added.timeline.omitted > timeline.omitted };
    } catch (reason) {
      fail("older", reason);
      throw reason;
    } finally {
      draw();
    }
  });
}

/** Reads and parses one listed state file. */
async function readState(path) {
  if (!stateFiles(entries).includes(path)) throw new Error(`${path} is not a state file of the list`);
  const read = await debug.read({ path });
  if (read.kind !== "text") throw new Error(`${path}: a state file must be text, found ${read.kind}`);
  return parseState(path, read.text, read.truncated);
}

/** Shows one state file of logs/ as a tree. */
export async function showDebugState(path) {
  if (!card) throw new Error("the debug view is not open");
  failure = null;
  try {
    const state = await readState(path);
    stateShown = { path, state, lines: stateLines(state), with: null, differences: [] };
    viewing = null;
    timeline = null;
    text.textContent = "";
    image.removeAttribute("src");
  } catch (reason) {
    fail("state", reason);
    throw reason;
  } finally {
    draw();
  }
}

/** Compares the shown state file with another state file of the list; an empty path ends the comparison. */
export async function compareDebugState(path) {
  if (!card) throw new Error("the debug view is not open");
  if (stateShown === null) throw new Error("the debug state is not shown");
  failure = null;
  try {
    if (path === "") {
      stateShown = { ...stateShown, with: null, differences: [] };
      return;
    }
    if (path === stateShown.path) throw new Error(`${path} is the shown state file`);
    const other = await readState(path);
    stateShown = { ...stateShown, with: path, differences: compareStates(stateShown.state, other) };
  } catch (reason) {
    fail("compare", reason);
    throw reason;
  } finally {
    draw();
  }
}

/** Sets the filter members of the shown timeline and asks for its newest page again; the members that are not given keep their value. */
export function filterDebugTimeline(change) {
  if (!card) throw new Error("the debug view is not open");
  if (timeline === null) throw new Error("the debug timeline is not shown");
  const unknown = Object.keys(change).filter((name) => !Object.hasOwn(CLEAR_FILTER, name));
  if (unknown.length > 0) throw new Error(`timeline filter has no member ${unknown.join(", ")}`);
  if (Object.keys(change).length === 0) throw new Error(`timeline filter needs ${Object.keys(CLEAR_FILTER).join(", ")}`);
  failure = null;
  return exclusive(async () => {
    try {
      const filter = { ...timeline.filter, ...change };
      const page = await pageOf({ ...queryOf(filter), order: "desc", limit: PAGE_ROWS });
      timeline = freshTimeline(filter, page, timeline.selected, timeline.following);
    } catch (reason) {
      fail("filter", reason);
      throw reason;
    } finally {
      draw();
    }
  });
}

/** Selects or unselects the row at `row` (its position among the held rows, from 0); the same call again changes nothing. */
export function selectDebugRow(row, selected) {
  if (!card) throw new Error("the debug view is not open");
  if (timeline === null) throw new Error("the debug timeline is not shown");
  if (typeof selected !== "boolean") throw new Error(`timeline selected must be a boolean, found ${JSON.stringify(selected)}`);
  if (!Number.isInteger(row) || row < 0 || row >= timeline.rows.length) throw new Error(`timeline row ${JSON.stringify(row)} is not one of the ${timeline.rows.length} rows`);
  const chosen = timeline.rows[row];
  if (selected) timeline.selected.set(rowId(chosen), chosen);
  else timeline.selected.delete(rowId(chosen));
  draw();
}

/**
 * Brings the rows around the row at `row` (its position among the held rows, from 0) into the held rows: the `CONTEXT_ROWS` rows
 * before it and the `CONTEXT_ROWS` rows after it in the channel of the filter, whatever the other members of the filter are. The rows
 * that were not held are shown as context. A new filter or a new timeline shows its own rows only.
 */
export async function contextDebugRow(row) {
  if (!card) throw new Error("the debug view is not open");
  if (timeline === null) throw new Error("the debug timeline is not shown");
  if (!Number.isInteger(row) || row < 0 || row >= timeline.rows.length) throw new Error(`timeline row ${JSON.stringify(row)} is not one of the ${timeline.rows.length} rows`);
  failure = null;
  const chosen = timeline.rows[row];
  return exclusive(async () => {
    const current = timeline;
    if (current === null) return;
    try {
      const page = await pageOf({ channel: current.filter.channel, around: keyOf(chosen), earlier: CONTEXT_ROWS, later: CONTEXT_ROWS });
      if (timeline === null || timeline.token !== current.token) return;
      timeline = withPage(timeline, page.rows, true).timeline;
    } catch (reason) {
      fail("context", reason);
      throw reason;
    } finally {
      draw();
    }
  });
}

/** Runs one save operation of the open view and answers the host's {saved}. */
async function saving(action, path, save) {
  if (!card) throw new Error("the debug view is not open");
  operation = { action, path, state: "running" };
  failure = null;
  draw();
  try {
    const saved = await save();
    operation = { action, path, state: "done" };
    return saved;
  } catch (reason) {
    operation = { action, path, state: "failed" };
    fail(action, reason);
    throw reason;
  } finally {
    draw();
  }
}

/** Saves one file of logs/ where the person chooses. */
export const saveDebugFile = (path) => saving("save", path, () => debug.save({ path }));

/** The number of bytes in MB with one decimal. */
const megabytes = (bytes) => (bytes / (1024 * 1024)).toFixed(1);

/**
 * Saves logs/ as one gzip-compressed tar file where the person chooses. The host answers {saved, total} when the place is
 * chosen and writes on its own thread; the events debug-save-progress and debug-save-done end the operation.
 */
export async function saveDebugFiles() {
  if (!card) throw new Error("the debug view is not open");
  if (operation?.action === "save-all" && operation.state === "running") {
    // default: before the person chose a place the save has no path, and the save panel is what runs.
    const refused = new Error(`debug: a save of the logs folder is running: ${operation.path ?? "the save panel is open"}`);
    fail("save-all", refused);
    draw();
    throw refused;
  }
  operation = { action: "save-all", path: null, state: "running" };
  failure = null;
  draw();
  let started;
  try {
    started = await debug.saveAll();
  } catch (reason) {
    operation = { action: "save-all", path: null, state: "failed" };
    fail("save-all", reason);
    draw();
    throw reason;
  }
  operation = started.saved === null
    ? { action: "save-all", path: null, state: "done" }
    : { action: "save-all", path: started.saved, state: "running", written: 0, total: started.total };
  draw();
  return started;
}

/** Saves the text lines of the selected timeline rows, in timeline order, where the person chooses; the person may cancel. */
export async function saveDebugRows() {
  if (card && timeline === null) throw new Error("the debug timeline is not shown");
  const stamp = new Date().toISOString().replace(/[-:]|\.\d+/g, "");
  const name = `soksak-timeline-${stamp}.txt`;
  return saving("save-rows", name, () => {
    const lines = [...timeline.selected.values()].toSorted(compareRows).map((row) => eventLine(row.event));
    if (lines.length === 0) throw new Error("no timeline row is selected");
    return debug.saveText({ name, text: `${lines.join("\n")}\n` });
  });
}
