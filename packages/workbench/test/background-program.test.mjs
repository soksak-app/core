// A background session runs the program of a hidden tab without a page, so no surface reports the program of the tab and nothing of its
// plugin answers for it (docs/spec/plugins.md#background-sessions). The sidecar reports the program state value of the session with the
// event program.state, which the workbench gives to core.grid until the surface of the tab mounts, core.tab.read reads the screen of the
// session through screen.read, and a request of the plugin on the surface of the tab names the background session in its refusal (F1869).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";
import { selectPageWire } from "@soksak/runtime";
let pageMarkup;

const owner = "fixture-session";
const other = "fixture-document";
const sidecar = "@scope/fixture-sidecar";
const COMMON = { "diagnostics.log": { lifecycle: "info" } };
// One card with a shown tab and a hidden tab of the plugin that declares the background session.
const STORED_LAYOUT = {
  state: { root: { card: "main", data: {
    tabs: [{ id: "tab-aaaaaa", plugin: owner, title: "shown", origin: { directory: "/work/session" }, role: null },
    { id: "tab-bbbbbb", plugin: owner, title: "hidden", origin: { directory: "/work/session" }, role: null,
      params: { program: "claude", args: ["--verbose"] } },
    { id: "tab-cccccc", plugin: owner, title: "member", origin: { directory: "/work/session" }, role: null,
      params: { session: "owned-1" } }], activeId: "tab-aaaaaa" } } },
  leader: "main", lastCard: 1, focusedId: "main", windowSidebars: {}, named: 0, sidebars: {},
};
const settled = () => new Promise((resolve) => setImmediate(resolve));
// A cell of the screen message (docs/spec/persistent-services.md#screen-message).
const cell = (grapheme, width = 1) => ({ grapheme, width, fg: null, bg: null, attributes: 0 });
const row = (text, cols) => {
  const cells = [];
  for (const grapheme of text) {
    if (grapheme === "한") cells.push(cell(grapheme, 2), cell("", 0));
    else cells.push(cell(grapheme === " " ? "" : grapheme));
  }
  while (cells.length < cols) cells.push(cell(""));
  return cells;
};
// The full form of the screen of a question of the program, which the sidecar answers to screen.read.
// The last row is the input line of the program: a prompt, a dim suggestion and a cell of the other attributes with a link.
const input = [cell(">"), cell(""), ...[..."hint"].map((grapheme) => ({ ...cell(grapheme), fg: "#808080", attributes: 0x02 })), cell(""),
  { ...cell("L"), attributes: 0x01 | 0x04 | 0x08 | 0x20, link: "https://example.com/" }];
while (input.length < 12) input.push(cell(""));
const SCREEN = { event: "screen", sequence: 7, segment: "boot-1", number: 3, base: true, rows: 3, cols: 12,
  cursor: { visible: true, row: 2, col: 2 }, cells: [...row("Do it? 한글", 12), ...row(" > 1. Yes", 12), ...input] };
// The cells of core.tab.read for SCREEN, in the form of the rows of terminal.screen.rows: a blank cell has no ch, the continuation cell of
// a wide character has width 0, a row ends at its last cell that is not a blank of the default colors without attribute, and the
// attributes are booleans (docs/spec/plugins.md#background-sessions).
const readCell = (ch, width = 1, ...flags) => ({ ...(ch === "" ? {} : { ch }), width, bold: false, italic: false, underline: false,
  inverse: false, dim: false, ...Object.fromEntries(flags.map((flag) => [flag, true])) });
const readRow = (text) => [...text].flatMap((ch) => (ch === "한" ? [readCell(ch, 2), readCell("", 0)] : [readCell(ch === " " ? "" : ch)]));
const READ_CELLS = [readRow("Do it? 한글"), readRow(" > 1. Yes"), [readCell(">"), readCell(""),
  ...[..."hint"].map((ch) => readCell(ch, 1, "dim")), readCell(""),
  { ...readCell("L", 1, "bold", "italic", "underline", "inverse"), link: "https://example.com/" }]];
const BLOCKED = { state: "blocked", pid: 4242, app: "claude-code" };

test("a background session gives the program and the screen of a hidden tab, and its surface refuses the requests of its plugin", { timeout: 5000 }, async () => {
  const wire = selectPageWire("background-program-context");
  // The support modules below read host, so they are imported after the case is selected (scripts/check-page-wire-imports.mjs).
  ({ pageMarkup } = await import("./support/page-markup.mjs"));
  const markup = pageMarkup();
  const dom = new JSDOM(markup, { url: "http://localhost/?project=prj-session", pretendToBeVisual: true });
  // matchMedia, which JSDOM does not have. The view uses it only to subscribe to resolution changes.
  dom.window.matchMedia = (query) => ({ media: query, matches: true,
    addEventListener: () => {}, removeEventListener: () => {} });
  globalThis.window = dom.window;
  globalThis.document = dom.window.document;
  globalThis.location = dom.window.location;
  globalThis.history = dom.window.history;
  globalThis.dispatchEvent = dom.window.dispatchEvent.bind(dom.window);
  globalThis.ErrorEvent = dom.window.ErrorEvent;
  // The plane aligns itself to the device pixel grid of this scale on every draw (device-grid.js).
  globalThis.devicePixelRatio = dom.window.devicePixelRatio;
  globalThis.getComputedStyle = dom.window.getComputedStyle.bind(dom.window);
  globalThis.CSS = dom.window.CSS;
  globalThis.PointerEvent = dom.window.PointerEvent;
  globalThis.MouseEvent = dom.window.MouseEvent;
  const planeEl = document.getElementById("plane");
  Object.defineProperty(planeEl, "clientWidth", { value: 800 });
  Object.defineProperty(planeEl, "clientHeight", { value: 600 });
  const style = document.createElement("style");
  style.textContent = ".card { --bw: 1px; --divider: 1px; }";
  document.head.appendChild(style);

  // One card with two tabs of the plugin that declares the background session; the first is shown.
  const { installEnvironment } = await import("../environment.js");
  const surface = { composition: { kind: "view", page: "ui/index.html" } };
  assert.deepEqual(installEnvironment({
    runtime: "runtime",
    workspace: { focus: "main", grid: {
      root: { card: "main", tabs: [
        { plugin: owner, title: "shown" }, { plugin: owner, title: "hidden" }] },
    } },
    sidebars: { sets: [], links: [] },
  }, { plugins: [
    { id: owner, package: "@scope/fixture-session", version: "0.0.1", folder: "/installed/plugin", manifest: {
      id: owner, name: "Session", description: "검사용 세션 표면.", maker: "soksak fixtures", mark: "s", icon: "<path/>",
      // The tab parameters program and args, which the background request maps into its fields.
      surface: { ...surface, params: { type: "object", properties: { program: { type: "string" }, args: { type: "array", items: { type: "string" } } } } },
      dependencies: { [sidecar]: "0.0.1" }, background: { sidecar, operation: "open", directory: "directory",
        params: { program: "program", args: "args", directory: "directory" } } } },
    { id: other, package: "@scope/fixture-document", version: "0.0.1", folder: "/installed/plugin", manifest: {
      id: other, name: "Document", description: "검사용 문서 표면.", maker: "soksak fixtures", mark: "d", icon: "<path/>", surface } },
  ] }), [], "the fixture environment refused a plugin");
  const { registry } = await import("../exposure.js");
  registry.declare("core", JSON.parse(readFileSync(new URL("../exposure.json", import.meta.url), "utf8")).exposes);
  const { flushEvents, recordWorkbenchStart } = await import("../page-log.js");
  const projects = await import("../projects.js");
  const { HostWorkspaceStore } = await import("../host-store.js");
  const { connectSettings } = await import("../settings.js");
  const { host } = await import("@soksak/runtime");
  const compositor = await import("../compositor.js");
  const modules = await import("../surface-modules.js");
  const { createPageLayout } = await import("../page-layout.js");
  const { errorToasts } = await import("../shown-errors.js");

  const { checkStoredLayout } = await import("../stored-layout.js");
  const { value } = await import("../settings.js");
  const { log, surfaces } = await import("../host.js");
  const plane = await import("../plane.js");
  // The page layout and the project switch are connected as index.html connects them.
  let presented = Promise.resolve();
  plane.onRender(() => { presented = Promise.resolve(compositor.publish()); });
  const pageLayout = createPageLayout({
    document, showError: errorToasts(document).show, withdrawError: errorToasts(document).withdraw,
    setVerify: () => {}, log, surfaces,
    plane: { currentGrid: plane.currentGrid, settle: plane.settle, clear: plane.clear },
    compositor: { publishAhead: compositor.publishAhead, publish: compositor.publish, cancelPrepared: compositor.cancelPrepared },
    textSize: () => value("textSize"), rendered: () => presented,
    waitSurfaceCompositionAnswered: modules.waitSurfaceCompositionAnswered, surfaceUnloaded: () => false,
  });
  plane.onLayout((made, draw, seated, titlebar, held) => { draw(); });
  const connect = (target) => projects.onSwitch({ check: checkStoredLayout, save: target.capture, load: target.adopt, update: target.settle,
    retain: (surfaceIds) => modules.disposeSurfacesExcept(surfaceIds), presented: pageLayout.presented, empty: pageLayout.empty,
    settleTabs: target.settleModifiedTabsToClose });
  connect(plane);
  // The receiver of the program state of the background sessions, which core-exposure.js connects to core.grid.
  const programs = [];
  plane.setBackgroundProgramReceiver({ set: (...args) => programs.push(["set", ...args]), activity: (...args) => programs.push(["activity", ...args]),
    end: (tab) => programs.push(["end", tab]) });
  /** The background decisions of a tab that the page wrote in its log batches, as `<action>:<surface>`. */
  const decisions = async (tab) => {
    await flushEvents();
    return wire.calls.filter(({ name, payload }) => name === "log" && payload?.action === "batch")
      .flatMap(({ payload }) => payload.events)
      .filter((event) => event.event === "workbench.background.session" && event.fields.tab === tab)
      .map((event) => `${event.fields.action}:${event.fields.surface}`);
  };
  const opens = (tab) => wire.calls.filter(({ name, payload }) => name === "sidecarSend" && payload.surface === tab && payload.body.operation === "open");
  const errors = async () => {
    await flushEvents();
    return wire.calls.filter(({ name, payload }) => name === "log" && payload?.action === "batch")
      .flatMap(({ payload }) => payload.events).filter(({ level }) => level === "warn" || level === "error");
  };
  const layoutOf = (id) => ({ id, title: "session", root: "/work/session", identity: "id", color: "#fff", named: 1, activeSpaceId: "spc-aaaaaa",
    spaces: [{ id: "spc-aaaaaa", title: "SPACE1", layout: STORED_LAYOUT }], settings: {} });
  // The start of the document is the first event that leaves the log; its flush anchors the clock of the page with the host, so the later
  // calls of the page follow it in a fixed order.
  recordWorkbenchStart(location, performance.timeOrigin);
  await flushEvents();
  try {
    projects.begin({ common: COMMON, projects: [layoutOf("prj-session")], open: [] });
    const [shown, hidden] = ["tab-aaaaaa", "tab-bbbbbb"];
    await settled();
    wire.seedWorkspace({ settings: { format: 1, "diagnostics.log": { lifecycle: "info" } }, projects: { format: 5, projects: [layoutOf("prj-session")] }, open: [], geometry: { x: 1, y: 2, width: 300, height: 200 } });
    wire.declareReply("projectFolder", { result: { root: "/work/session", identity: "id" } });
    wire.declareReply("projectOpen", { result: { local: true, staged: true } });
    wire.declareReply("workspace:tabSessions", { result: [] });
    wire.declareReply("surfaceFocus", { result: null });
    wire.declareReply("log:batch", { result: null });
    wire.declareReply("projectShown", { result: null });
    wire.declareReply("windowReady", { result: null });
    wire.declareReply("sidecarListen", { result: null });
    wire.declareReply("waitPresented", { result: "$presented-ms" });
    // The open of the background session, then the screen of the read.
    wire.declareReply("sidecarSend", [{ result: null }, { result: SCREEN }]);
    wire.declareReply("workspace:tabState", { result: null });
    const store = new HostWorkspaceStore(host);
    await connectSettings(store);
    await projects.initialise(store, () => false);
    wire.markStart();
    await settled();
    assert.ok(!modules.mountedSurface(hidden), "the hidden tab mounted its surface");
    assert.equal(plane.holdsBackgroundSession(hidden), true, "the hidden tab holds no background session");

    // The sidecar reports the program of the session: the receiver of core.grid keeps it for the tab.
    wire.deliverNotice({ event: "sidecar-message", payload: { sidecar, surface: hidden, body: { event: "program.state", program: BLOCKED } } });
    assert.deepEqual(programs, [["set", hidden, sidecar, BLOCKED]], "the program state of the background session did not reach core.grid");
    // The sidecar reports the activity of the session: the receiver of core.activity keeps it for the tab.
    wire.deliverNotice({ event: "sidecar-message", payload: { sidecar, surface: hidden, body: { event: "activity", activity: "attention" } } });
    assert.deepEqual(programs.at(-1), ["activity", hidden, sidecar, "attention"], "the activity of the background session did not reach core.activity");

    // core.tab.read reads the screen of the session through screen.read and answers its rows as text and as cells.
    const read = await plane.readBackgroundTab(hidden);
    const sends = wire.calls.filter(({ name, payload }) => name === "sidecarSend" && payload.surface === hidden);
    assert.deepEqual(sends.at(-1).payload.body, { operation: "screen.read" });
    assert.equal(sends.at(-1).payload.answer, true, "the read does not wait for its reply");
    assert.deepEqual(read, { rows: ["Do it? 한글", " > 1. Yes", "> hint L"], cells: READ_CELLS, cursor: { row: 2, column: 2 } });
    await assert.rejects(plane.readBackgroundTab(shown), { message: `core.tab.read: tab ${shown} has no background session` });
    await assert.rejects(plane.readBackgroundTab("tab-zzzzzz"), { message: "core.tab.read: tab tab-zzzzzz is not open" });

    // A command of the plugin on the surface of the hidden tab names the background session.
    registry.declare(owner, { commands: [{ name: "fixture-session.ping", description: "Answers the surface.", params: { type: "object" }, result: { type: "null" } }] });
    // core-exposure.js configures the registry with the background sessions of the plane, as this test does.
    registry.configure({ background: plane.holdsBackgroundSession });
    await assert.rejects(registry.run("fixture-session.ping", {}, hidden),
      { message: `tab ${hidden} holds a background session and has no mounted surface: show the tab to use command fixture-session.ping` });

    // The tab is shown: its surface mounts and reports the program again, so the program of the background session ends.
    plane.selectTab(hidden);
    await settled();
    assert.ok(modules.mountedSurface(hidden), "selecting the tab did not mount its surface");
    assert.deepEqual(programs.at(-1), ["end", hidden], "the program state of the background session outlived it");
    assert.equal(plane.holdsBackgroundSession(hidden), false);
  } finally {
    plane.clear();
  }
  await settled();
  await flushEvents();
  await wire.finish();
});
