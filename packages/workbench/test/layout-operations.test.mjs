// The layout operations core.layout.open, core.layout.select and core.layout.close of the main page and the tree of the layout of the
// window description (docs/spec/cli.md#acting-on-a-layout, docs/spec/exposure.md#window-snapshot). The workbench of the mygo host runs
// the same cases (docs/spec/host-contract.md#workbench-cases). Each case applies its operation twice through the registry of the page and
// compares the layout of the description and the result of both applications. The page runs without a host, as in the browser runtime.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";
import { Soksak } from "soksak";
import { pageMemorySaver } from "./support/memory-saver.mjs";
import { pageMarkup } from "./support/page-markup.mjs";
import { CHROME } from "../chrome-metrics.js";

const markup = pageMarkup();
const dom = new JSDOM(markup, { url: "http://localhost/", pretendToBeVisual: true });
dom.window.matchMedia = (query) => ({ media: query, matches: true, addEventListener: () => {}, removeEventListener: () => {} });
for (const [name, value] of Object.entries({ window: dom.window, document: dom.window.document, location: dom.window.location,
  getComputedStyle: dom.window.getComputedStyle.bind(dom.window), CSS: dom.window.CSS, PointerEvent: dom.window.PointerEvent,
  MouseEvent: dom.window.MouseEvent, ErrorEvent: dom.window.ErrorEvent,
  addEventListener: dom.window.addEventListener.bind(dom.window), dispatchEvent: dom.window.dispatchEvent.bind(dom.window),
  // The plane aligns itself to the device pixel grid of this scale on every draw (device-grid.js).
  devicePixelRatio: dom.window.devicePixelRatio })) {
  Object.defineProperty(globalThis, name, { value, configurable: true, writable: true });
}
// JSDOM has no layout engine and does not load the application stylesheet: the plane gets a size with room to split.
const planeElement = document.getElementById("plane");
Object.defineProperty(planeElement, "clientWidth", { value: 1600 });
Object.defineProperty(planeElement, "clientHeight", { value: 1200 });
const style = document.createElement("style");
style.textContent = ".card { --bw: 1px; --divider: 1px; }";
document.head.appendChild(style);
Object.defineProperty(document, "adoptedStyleSheets", { value: [] });

const SESSION = "fixture-session";
const EDITOR = "fixture-editor";
const PLAIN = "fixture-plain";
const WINDOW = "main";
const SIDEBAR_SET = "fixture-set";
const PARTS = "fixture-parts";
const SECTIONS = ["fixture-parts.marks", "fixture-parts.notes"];
const manifest = (id, surface) => ({ id, name: id, description: "검사용 표면.", maker: "soksak fixtures", mark: "f", icon: "<path/>",
  surface: { composition: { kind: "view", page: "ui/index.html" }, ...surface } });

const { installEnvironment } = await import("../environment.js");
assert.deepEqual(installEnvironment({
  runtime: "runtime",
  workspace: { focus: "main", grid: { root: { card: "main", tabs: [{ plugin: PLAIN, title: "t" }] } } },
  // The set that a card sidebar of a case shows (docs/spec/example-model.md#example-model).
  sidebars: { sets: [{ id: SIDEBAR_SET, title: "Fixture", layout: "list", sections: [] },
    // The sets of the section cases (docs/spec/plugins.md#sections).
    { id: "fixture-list", title: "Fixture list", layout: "list", sections: SECTIONS },
    { id: "fixture-tabs", title: "Fixture tabs", layout: "tabs", sections: SECTIONS }], links: [] },
}, { plugins: [
  { id: SESSION, package: "@fixture/session", version: "0.0.1", folder: "/installed/plugin", manifest: manifest(SESSION, {
    params: { type: "object", properties: { name: { type: "string" }, size: { type: "number" }, flags: { type: "object" } } } }) },
  { id: EDITOR, package: "@fixture/editor", version: "0.0.1", folder: "/installed/plugin", manifest: manifest(EDITOR, {
    params: { type: "object", properties: { path: { type: "string" } } }, opens: { extensions: ["html"] } }) },
  // The plain plugin also runs a service, which asks for the ownership of a group for a tab of its plugin (docs/spec/groups.md#owned-groups).
  { id: PLAIN, package: "@fixture/plain", version: "0.0.1", folder: "/installed/plugin", manifest: { ...manifest(PLAIN, {}), service: { page: "ui/service.html" } } },
  // The plugin of the sections of the section cases, which has no surface.
  { id: PARTS, package: "@fixture/parts", version: "0.0.1", folder: "/installed/plugin", manifest: { id: PARTS, name: PARTS,
    description: "검사용 section.", maker: "soksak fixtures", sections: [
      { id: SECTIONS[0], name: "표시", height: "fill", caption: true, composition: { kind: "view", page: "ui/marks.html" } },
      { id: SECTIONS[1], name: "메모", height: 80, composition: { kind: "view", page: "ui/notes.html" } },
    ] } },
] }), [], "the fixture environment refused a plugin");
const { registry } = await import("../exposure.js");
registry.declare("core", JSON.parse(readFileSync(new URL("../exposure.json", import.meta.url), "utf8")).exposes);
const { begin } = await import("../projects.js");
const reports = await import("../tab-reports.js");
const plane = await import("../plane.js");
const { coreChanged, installCoreExposure } = await import("../core-exposure.js");
await installCoreExposure({ home: { state: () => null }, renames: { state: () => null }, chrome: () => null, drawn: async () => {},
  memorySaver: await pageMemorySaver() });
// The window of the page has the name that its start document carries (docs/spec/native-host.md#page-start).
plane.nameWindow(WINDOW);

// The project of the window has the shown space and a space that is not active, which holds the card other and the tab tab-ooooo1.
const view = (id, plugin, params) => ({ id, plugin, title: id, origin: { directory: null }, role: null, ...(params === undefined ? {} : { params }) });
const OTHER_SPACE = { id: "spc-bbbbbb", title: "SPACE2", layout: { focusedId: "other", named: 0, windowSidebars: {}, sidebars: {}, leader: "other", lastCard: 1, state: {
  root: { card: "other", data: { tabs: [view("tab-ooooo1", PLAIN)], activeId: "tab-ooooo1" } } } } };
begin({ common: {}, open: [], projects: [{ id: "prj-aaaaaa", root: "/work/project", spaces: [
  { id: "spc-aaaaaa", title: "SPACE1", layout: { focusedId: "main", named: 0, windowSidebars: {}, sidebars: {}, leader: "main", lastCard: 1, state: {
    root: { card: "main", data: { tabs: [view("tab-aaaaa1", PLAIN)], activeId: "tab-aaaaa1" } } } } },
  OTHER_SPACE,
], activeSpaceId: "spc-aaaaaa", named: 2 }] });

/** The members of a stored layout without groups over state: the first card in reading order leads, and lastCard is the largest card number or 1. */
const emptyTree = (state) => {
  const cards = new Soksak(state).cards;
  return {
    leader: [...cards].sort((a, b) => (a.r0 - b.r0) || (a.c0 - b.c0))[0].id,
    lastCard: Math.max(1, ...cards.map(({ id }) => Number(/^card-(\d+)$/.exec(id)?.[1] ?? 0))),
  };
};

/** The tree root with each card node {card, tabs, active} given the card data of its tabs. */
const withData = (node) => {
  if (node.cut !== undefined) return { ...node, kids: node.kids.map((kid) => ({ ...kid, node: withData(kid.node) })) };
  const { tabs, active, ...card } = node;
  return { ...card, data: { tabs, activeId: active ?? tabs[0].id } };
};

/** Shows the layout of the tree root, whose card nodes are {card, tabs, active}, with the card focused in the shown space. */
function arrange(root, focused) {
  plane.closePicker("fixture reset");
  if (plane.currentGrid()) for (const card of plane.currentGrid().cards) for (const tab of plane.tabsOf(card)) reports.forgetTab(tab.id);
  const state = { root: withData(root) };
  plane.adopt({ focusedId: focused, named: 0, windowSidebars: {}, sidebars: {}, ...emptyTree(state), state }, "spc-aaaaaa");
}
const single = (tabs) => arrange({ card: "main", tabs }, "main");
const run = (name, params) => registry.run(name, params);
const layout = () => plane.layoutDescription();
/** Applies the operation twice and returns the result of the first after it checks that the second answers and leaves the same. */
async function twice(name, params) {
  const first = await run(name, params);
  const after = layout();
  const second = await run(name, params);
  assert.deepEqual(second, first, `the second ${name} answered another result`);
  assert.deepEqual(layout(), after, `the second ${name} changed the layout`);
  return first;
}
const cardNode = (root, id) => {
  if (root.card === id) return root;
  for (const child of root.children ?? []) {
    const found = cardNode(child, id);
    if (found) return found;
  }
  return null;
};
const cardIds = (root) => (root.card ? [root.card] : root.children.flatMap(cardIds));
const refuses = (promise, text) => assert.rejects(promise, (error) => error.message === text, `does not fail with ${text}`);

// contract: layout.open.adds-a-tab-once
test("core.layout.open applied twice adds one tab with its params, selected in its focused card", { timeout: 5000 }, async () => {
  single([view("tab-aaaaa1", PLAIN)]);
  const result = await twice("core.layout.open", { card: "main", plugin: SESSION, params: { name: "server" } });
  assert.equal(result.card, "main");
  const { focused, root } = layout();
  assert.equal(focused, "main");
  assert.deepEqual(root.tabs.map(({ tab, plugin, active, params }) => ({ tab, plugin, active, params })), [
    { tab: "tab-aaaaa1", plugin: PLAIN, active: false, params: null },
    { tab: result.tab, plugin: SESSION, active: true, params: { name: "server" } },
  ]);
});

// contract: layout.open.selects-the-first-equal-tab
test("core.layout.open selects the first tab whose params equal the given ones as JSON values", { timeout: 5000 }, async () => {
  single([view("tab-aaaaa1", SESSION, { name: "a", size: 1, flags: { x: 1, y: 2 } }), view("tab-aaaaa2", SESSION, { flags: { y: 2, x: 1 }, size: 1.0, name: "a" }),
    view("tab-aaaaa3", SESSION), view("tab-aaaaa4", PLAIN)]);
  plane.selectTab("tab-aaaaa4");
  assert.deepEqual(await twice("core.layout.open", { card: "main", plugin: SESSION, params: { size: 1, flags: { y: 2, x: 1 }, name: "a" } }),
    { card: "main", tab: "tab-aaaaa1" });
  assert.equal(layout().root.tabs.length, 4);
  assert.equal(layout().root.tabs.find(({ active }) => active).tab, "tab-aaaaa1");
  // An omitted params equals null, the params of a tab stored without them.
  assert.deepEqual(await twice("core.layout.open", { card: "main", plugin: SESSION }), { card: "main", tab: "tab-aaaaa3" });
  // params that differ in a value add a tab.
  const added = await twice("core.layout.open", { card: "main", plugin: SESSION, params: { name: "a", size: 2, flags: { x: 1, y: 2 } } });
  assert.equal(added.card, "main");
  assert.deepEqual(layout().root.tabs.map(({ tab }) => tab), ["tab-aaaaa1", "tab-aaaaa2", "tab-aaaaa3", "tab-aaaaa4", added.tab]);
});

const SIDES = { left: { direction: "row", first: true }, right: { direction: "row", first: false },
  top: { direction: "column", first: true }, bottom: { direction: "column", first: false } };

// contract: layout.open.splits-once
test("core.layout.open with a side applied twice splits the card once toward the side", { timeout: 5000 }, async () => {
  for (const [side, { direction, first }] of Object.entries(SIDES)) {
    single([view("tab-aaaaa1", PLAIN)]);
    const result = await twice("core.layout.open", { card: "main", side, plugin: SESSION });
    assert.notEqual(result.card, "main", side);
    const { root, focused } = layout();
    assert.equal(focused, result.card, side);
    assert.equal(root.direction, direction, side);
    assert.deepEqual(root.children.map(({ card, size }) => ({ card, size })),
      first ? [{ card: result.card, size: 0.5 }, { card: "main", size: 0.5 }] : [{ card: "main", size: 0.5 }, { card: result.card, size: 0.5 }], side);
    assert.deepEqual(cardNode(root, result.card).tabs.map(({ tab, plugin, active }) => ({ tab, plugin, active })),
      [{ tab: result.tab, plugin: SESSION, active: true }], side);
  }
  // A card whose parent split has the other direction: the right card of a row splits toward the bottom.
  arrange({ cut: "x", kids: [
    { share: 0.5, node: { card: "a", tabs: [view("tab-aaaaa1", PLAIN)] } },
    { share: 0.5, node: { card: "b", tabs: [view("tab-aaaaa2", PLAIN)] } },
  ] }, "a");
  const below = await twice("core.layout.open", { card: "b", side: "bottom", plugin: SESSION });
  assert.deepEqual(layout().root.children.map((node) => node.card ?? node.children.map(({ card, size }) => ({ card, size }))),
    ["a", [{ card: "b", size: 0.5 }, { card: below.card, size: 0.5 }]]);
  // A split adds the new card beside the card in the cut that holds it, so the tree keeps its column of a row and a card, and the card
  // becomes a row of itself and the new card, also where the new line stands on the line of the row above it.
  arrange({ cut: "y", kids: [
    { share: 0.5, node: { cut: "x", kids: [
      { share: 0.5, node: { card: "a", tabs: [view("tab-aaaaa1", PLAIN)] } },
      { share: 0.5, node: { card: "b", tabs: [view("tab-aaaaa2", PLAIN)] } },
    ] } },
    { share: 0.5, node: { card: "c", tabs: [view("tab-aaaaa3", PLAIN)] } },
  ] }, "c");
  assert.equal(layout().root.direction, "column");
  const crossing = await twice("core.layout.open", { card: "c", side: "right", plugin: SESSION });
  const { root } = layout();
  assert.equal(root.direction, "column");
  assert.deepEqual(root.children.map((node) => [node.direction, node.children.map(({ card }) => card)]),
    [["row", ["a", "b"]], ["row", ["c", crossing.card]]]);
});

// contract: layout.open.split-beside-another-neighbour
test("core.layout.open splits beside a neighbour without the tab, and the new card becomes the neighbour", { timeout: 5000 }, async () => {
  arrange({ cut: "x", kids: [
    { share: 0.5, node: { card: "a", tabs: [view("tab-aaaaa1", PLAIN)] } },
    { share: 0.5, node: { card: "b", tabs: [view("tab-aaaaa2", PLAIN)] } },
  ] }, "a");
  const made = await twice("core.layout.open", { card: "a", side: "right", plugin: SESSION });
  assert.ok(!["a", "b"].includes(made.card));
  assert.deepEqual(layout().root.children.map(({ card }) => card), ["a", made.card, "b"]);
  // A card on that side that does not span the same two lines is no neighbour: b spans only the top row of a.
  arrange({ cut: "x", kids: [
    { share: 0.5, node: { card: "a", tabs: [view("tab-aaaaa1", PLAIN)] } },
    { share: 0.5, node: { cut: "y", kids: [
      { share: 0.5, node: { card: "b", tabs: [view("tab-aaaaa2", SESSION)] } },
      { share: 0.5, node: { card: "c", tabs: [view("tab-aaaaa3", PLAIN)] } },
    ] } },
  ] }, "a");
  const split = await twice("core.layout.open", { card: "a", side: "right", plugin: SESSION });
  assert.ok(!["a", "b", "c"].includes(split.card));
  assert.deepEqual(cardIds(layout().root), ["a", split.card, "b", "c"]);
});

// contract: layout.open.rule-of-sizes
test("core.layout.open adds a card by the rule of sizes: one more equal child of an even split, half of the card of an uneven one", { timeout: 5000 }, async () => {
  arrange({ cut: "x", kids: [
    { share: 0.5, node: { card: "a", tabs: [view("tab-aaaaa1", PLAIN)] } },
    { share: 0.5, node: { card: "b", tabs: [view("tab-aaaaa2", PLAIN)] } },
  ] }, "a");
  const even = await twice("core.layout.open", { card: "a", side: "right", plugin: SESSION });
  const sizes = () => layout().root.children.map(({ card, size }) => [card, Math.round(size * 1e6) / 1e6]);
  assert.deepEqual(sizes(), [["a", 0.333333], [even.card, 0.333333], ["b", 0.333333]]);
  arrange({ cut: "x", kids: [
    { share: 0.7, node: { card: "a", tabs: [view("tab-aaaaa1", PLAIN)] } },
    { share: 0.3, node: { card: "b", tabs: [view("tab-aaaaa2", PLAIN)] } },
  ] }, "a");
  const uneven = await twice("core.layout.open", { card: "a", side: "right", plugin: SESSION });
  assert.deepEqual(sizes(), [["a", 0.35], [uneven.card, 0.35], ["b", 0.3]]);
});

// contract: layout.open.path-chooses-the-plugin
test("core.layout.open with a path opens the plugin of its extension with the path in normal form", { timeout: 5000 }, async () => {
  single([view("tab-aaaaa1", PLAIN)]);
  const opened = await twice("core.layout.open", { card: "main", path: "docs/aaa.html" });
  assert.deepEqual(layout().root.tabs.find(({ tab }) => tab === opened.tab), { tab: opened.tab, plugin: EDITOR, title: layout().root.tabs[1].title,
    active: true, params: { path: "docs/aaa.html" } });
  for (const path of ["./docs/aaa.html", "docs//aaa.html", "docs/./aaa.html", "docs/aaa.html/"]) {
    assert.deepEqual(await run("core.layout.open", { card: "main", path }), opened, path);
  }
  // The name in the decomposed Unicode form names the tab of the composed form.
  const composed = await run("core.layout.open", { card: "main", path: "문서.html" });
  assert.deepEqual(await run("core.layout.open", { card: "main", path: "문서.html".normalize("NFD") }), composed);
  assert.deepEqual(layout().root.tabs.find(({ tab }) => tab === composed.tab).params, { path: "문서.html".normalize("NFC") });
  const before = layout();
  await refuses(run("core.layout.open", { card: "main", path: "docs/aaa.rs" }), "no plugin opens docs/aaa.rs");
  assert.deepEqual(layout(), before);
});

// contract: layout.open.concurrent-applications-add-one-tab
test("two applications of core.layout.open sent at once add one tab and answer the same", { timeout: 5000 }, async () => {
  single([view("tab-aaaaa1", PLAIN)]);
  const params = { card: "main", plugin: SESSION, params: { name: "server" } };
  const [first, second] = await Promise.all([run("core.layout.open", params), run("core.layout.open", params)]);
  assert.deepEqual(second, first);
  assert.equal(layout().root.tabs.length, 2);
  const [left, right] = await Promise.all([run("core.layout.open", { card: "main", side: "right", plugin: SESSION }),
    run("core.layout.open", { card: "main", side: "right", plugin: SESSION })]);
  assert.deepEqual(right, left);
  assert.deepEqual(cardIds(layout().root), ["main", left.card]);
});

// contract: layout.open.refusal-changes-nothing
test("a refused core.layout.open fails with its error and leaves the layout", { timeout: 5000 }, async () => {
  arrange({ cut: "x", kids: [
    { share: 0.5, node: { card: "a", tabs: [view("tab-aaaaa1", PLAIN)] } },
    { share: 0.5, node: { card: "b", tabs: [view("tab-aaaaa2", PLAIN)] } },
  ] }, "a");
  const before = layout();
  const refusals = [
    [{ card: "nothing", plugin: SESSION }, `card nothing is not in the layout of window ${WINDOW}`],
    [{ card: "other", plugin: SESSION }, "card other is in space spc-bbbbbb, which is not active"],
    [{ card: "a", plugin: "fixture-missing" }, "unknown plugin fixture-missing"],
    [{ card: "a", plugin: SESSION, params: { name: 5 } }, `params do not match ${SESSION} surface.params`],
    [{ card: "a", plugin: PLAIN, params: { name: "x" } }, `plugin ${PLAIN} declares no tab params`],
    [{ card: "a", plugin: EDITOR, path: "aaa.html" }, "core.layout.open takes plugin or path, not both"],
    [{ card: "a" }, "core.layout.open needs plugin or path"],
    [{ card: "a", path: "aaa.html", params: { path: "aaa.html" } }, "core.layout.open takes params only with plugin"],
    [{ card: "a", path: "../aaa.html" }, "path must be relative to the project root: ../aaa.html"],
  ];
  for (const [params, text] of refusals) {
    await refuses(run("core.layout.open", params), text);
    assert.deepEqual(layout(), before, text);
  }
  await refuses(run("core.layout.open", { card: "a", side: "middle", plugin: SESSION }), "invalid params for core.layout.open");
  assert.deepEqual(layout(), before);
  // The registry names an unknown member and a missing member of the declaration (docs/spec/exposure.md#command-parameters).
  await refuses(run("core.layout.open", { card: "a", plugin: SESSION, zone: "left" }), "command core.layout.open: unknown parameter zone");
  await refuses(run("core.layout.move", { card: "a" }), "command core.layout.move: parameter tab is required");
  // A request with members that the declaration does not list is refused, also by a command whose members are all optional.
  await refuses(run("core.settings.set", { key: "font", value: 12 }), "command core.settings.set: unknown parameter key");
  await refuses(run("core.settings.set", { bogus: 1 }), "command core.settings.set: unknown parameter bogus");
  await refuses(run("core.layout.balance", { bogus: 1 }), "command core.layout.balance: unknown parameter bogus");
  // The role commands of a tab run through the host store (docs/spec/agent-roles.md#tab-role-state); this page runs without a
  // host, so the store refusal names the missing initialisation.
  await refuses(run("core.tab.role", { tab: "tab-aaaaaa", role: "a" }), "projects.rolePut: the projects are not initialised");
  await refuses(run("core.tab.role.confirm", { fingerprint: "0123456789abcdef" }), "core.tab.role.confirm requires the surface of its caller");
  // A caller without a surface makes a malformed confirmation, which is refused as invalid params (docs/spec/agent-roles.md#confirmation).
  const confirmed = await registry.handle({ id: 2, method: "command.run",
    params: { name: "core.tab.role.confirm", params: { fingerprint: "0123456789abcdef" }, caller: { kind: "core" } } });
  assert.deepEqual([confirmed.error?.code, confirmed.error?.message], [-32602, "core.tab.role.confirm requires the surface of its caller"]);
  // The role status of a tab is read with the surface of its request (docs/spec/agent-roles.md#tab-role-state).
  const statusOf = (params) => registry.handle({ id: 1, method: "status.get", params }).then((reply) => {
    if (reply.error) throw new Error(reply.error.message);
    return reply.result;
  });
  await refuses(statusOf({ name: "core.tab.role" }), "status.get for core.tab.role requires a surface");
  await refuses(statusOf({ name: "core.tab.role", surface: "tab-aaaaaa" }), "projects.roleOf: the projects are not initialised");
  assert.deepEqual(layout(), before);
  // A card narrower than two cards of the minimum size cannot split across, and the refusal names the size that a half would get.
  arrange({ cut: "x", kids: [
    { share: 0.97, node: { card: "a", tabs: [view("tab-aaaaa1", PLAIN)] } },
    { share: 0.03, node: { card: "b", tabs: [view("tab-aaaaa2", PLAIN)] } },
  ] }, "a");
  const narrow = layout();
  await refuses(run("core.layout.open", { card: "b", side: "right", plugin: SESSION }), "card b cannot split toward right: card b would be 24x1200, below its minimum 126x96");
  assert.deepEqual(layout(), narrow);
  // A card of a fullscreen arrangement does not change the layout.
  plane.toggleCardFullscreen("a");
  await refuses(run("core.layout.open", { card: "a", plugin: SESSION }),
    "card a: the layout does not change while card a is fullscreen; restore the arrangement first");
  plane.toggleCardFullscreen("a");
  assert.deepEqual(layout(), narrow);
});

// contract: layout.current.resolves-at-each-application
test("current names the focused card and the active tab of the focused card at each application", { timeout: 5000 }, async () => {
  single([view("tab-aaaaa1", PLAIN)]);
  const first = await run("core.layout.open", { card: "current", side: "right", plugin: SESSION });
  const second = await run("core.layout.open", { card: "current", side: "right", plugin: SESSION });
  assert.notEqual(second.card, first.card);
  assert.deepEqual(cardIds(layout().root), ["main", first.card, second.card]);
  assert.equal(layout().focused, second.card);
  assert.deepEqual(await run("core.layout.select", { tab: "current" }), second);
  assert.deepEqual(await run("core.layout.close", { tab: "current" }), { closed: true });
  assert.deepEqual(cardIds(layout().root), ["main", first.card]);
});

// contract: layout.select.twice-is-the-same
test("core.layout.select applied twice makes the tab active in its focused card and answers the same", { timeout: 5000 }, async () => {
  arrange({ cut: "x", kids: [
    { share: 0.5, node: { card: "a", tabs: [view("tab-aaaaa1", PLAIN)] } },
    { share: 0.5, node: { card: "b", tabs: [view("tab-aaaaa2", PLAIN), view("tab-aaaaa3", SESSION)] } },
  ] }, "a");
  assert.deepEqual(await twice("core.layout.select", { tab: "tab-aaaaa3" }), { card: "b", tab: "tab-aaaaa3" });
  assert.equal(layout().focused, "b");
  assert.deepEqual(cardNode(layout().root, "b").tabs.map(({ active }) => active), [false, true]);
  await refuses(run("core.layout.select", { tab: "tab-ooooo1" }), "tab tab-ooooo1 is in space spc-bbbbbb, which is not active");
  await refuses(run("core.layout.select", { tab: "tab-zzzzzz" }), `tab tab-zzzzzz is not in the layout of window ${WINDOW}`);
});

// contract: layout.move.into-a-card-once
test("core.layout.move applied twice moves a tab into a card once, active in its focused card, with its identifier", { timeout: 5000 }, async () => {
  arrange({ cut: "x", kids: [
    { share: 0.5, node: { card: "a", tabs: [view("tab-aaaaa1", PLAIN), view("tab-aaaaa2", SESSION, { name: "s" })] } },
    { share: 0.5, node: { card: "b", tabs: [view("tab-aaaaa3", PLAIN)] } },
  ] }, "a");
  assert.deepEqual(await twice("core.layout.move", { tab: "tab-aaaaa2", card: "b" }), { card: "b", tab: "tab-aaaaa2" });
  const { root, focused } = layout();
  assert.equal(focused, "b");
  assert.deepEqual(cardNode(root, "a").tabs.map(({ tab }) => tab), ["tab-aaaaa1"]);
  assert.deepEqual(cardNode(root, "b").tabs.map(({ tab, active, params }) => ({ tab, active, params })),
    [{ tab: "tab-aaaaa3", active: false, params: null }, { tab: "tab-aaaaa2", active: true, params: { name: "s" } }]);
  // A tab that its card already holds is selected and moves nowhere.
  assert.deepEqual(await twice("core.layout.move", { tab: "tab-aaaaa3", card: "b" }), { card: "b", tab: "tab-aaaaa3" });
  assert.deepEqual(cardNode(layout().root, "b").tabs.map(({ tab, active }) => [tab, active]), [["tab-aaaaa3", true], ["tab-aaaaa2", false]]);
});

// contract: layout.move.beside-a-card-once
test("core.layout.move with a side applied twice puts the tab once into the neighbour toward the side, and the only tab moves its card", { timeout: 5000 }, async () => {
  single([view("tab-aaaaa1", PLAIN), view("tab-aaaaa2", SESSION)]);
  const moved = await twice("core.layout.move", { tab: "tab-aaaaa2", card: "main", side: "right" });
  assert.equal(moved.tab, "tab-aaaaa2");
  assert.notEqual(moved.card, "main");
  assert.deepEqual(layout().root.children.map(({ card, tabs }) => [card, tabs.map(({ tab }) => tab)]),
    [["main", ["tab-aaaaa1"]], [moved.card, ["tab-aaaaa2"]]]);
  assert.equal(layout().focused, moved.card);
  // The only tab of a card moves the card: its identifier stays, and the card stands toward the side.
  const below = await twice("core.layout.move", { tab: "tab-aaaaa1", card: moved.card, side: "bottom" });
  assert.deepEqual(below, { card: "main", tab: "tab-aaaaa1" });
  const { root } = layout();
  assert.equal(root.direction, "column");
  assert.deepEqual(root.children.map(({ card }) => card), [moved.card, "main"]);
});

// contract: layout.move.refusal-changes-nothing
test("a refused core.layout.move fails with its error and leaves the layout", { timeout: 5000 }, async () => {
  arrange({ cut: "x", kids: [
    { share: 0.5, node: { card: "a", tabs: [view("tab-aaaaa1", PLAIN)] } },
    { share: 0.5, node: { card: "b", tabs: [view("tab-aaaaa2", PLAIN)] } },
  ] }, "a");
  const before = layout();
  for (const [params, text] of [
    [{ tab: "tab-zzzzzz", card: "b" }, `tab tab-zzzzzz is not in the layout of window ${WINDOW}`],
    [{ tab: "tab-ooooo1", card: "b" }, "tab tab-ooooo1 is in space spc-bbbbbb, which is not active"],
    [{ tab: "tab-aaaaa1", card: "nothing" }, `card nothing is not in the layout of window ${WINDOW}`],
  ]) {
    await refuses(run("core.layout.move", params), text);
    assert.deepEqual(layout(), before, text);
  }
  // The only tab of a card toward a side of its card names the vacated slot of the card and changes nothing (docs/spec/cli.md).
  assert.deepEqual(await run("core.layout.move", { tab: "tab-aaaaa1", card: "a", side: "right" }), { card: "a", tab: "tab-aaaaa1" });
  assert.deepEqual(layout(), before, "the move of the only tab of a toward its right side changed the layout");
});

// contract: layout.close.repeated-close-answers-closed
test("core.layout.close closes the tab once, answers closed again, and no new tab takes its identifier", { timeout: 5000 }, async () => {
  arrange({ cut: "x", kids: [
    { share: 0.5, node: { card: "a", tabs: [view("tab-aaaaaa", PLAIN)] } },
    { share: 0.5, node: { card: "b", tabs: [view("tab-aaaaa2", PLAIN), view("tab-aaaaa3", PLAIN)] } },
  ] }, "b");
  assert.deepEqual(await twice("core.layout.close", { tab: "tab-aaaaa3" }), { closed: true });
  assert.deepEqual(cardNode(layout().root, "b").tabs.map(({ tab }) => tab), ["tab-aaaaa2"]);
  // A card that loses its last tab closes.
  assert.deepEqual(await twice("core.layout.close", { tab: "tab-aaaaaa" }), { closed: true });
  assert.deepEqual(cardIds(layout().root), ["b"]);
  // The identifier of the closed tab is taken: a source that draws its bytes first gives the next tab another identifier.
  let draws = 0;
  const made = plane.fresh((bytes) => bytes.fill(draws++ === 0 ? 0 : 1));
  assert.deepEqual(made.state.root.data.tabs.map(({ id }) => id), ["tab-bbbbbb"]);
  await refuses(run("core.layout.close", { tab: "tab-zzzzzz" }), `tab tab-zzzzzz is not in the layout of window ${WINDOW}`);
});

// contract: tab.close.repeated-close-answers-closed
test("core.tab.close sent again before the first one ends, as a second press on the × of a tab, answers closed and closes the tab once", { timeout: 5000 }, async () => {
  arrange({ cut: "x", kids: [
    { share: 0.5, node: { card: "a", tabs: [view("tab-aaaaaa", PLAIN)] } },
    { share: 0.5, node: { card: "b", tabs: [view("tab-aaaaa2", PLAIN), view("tab-aaaaa3", PLAIN)] } },
  ] }, "b");
  // The close leaves the grid at once, and the plane draws the strip after the preparation of the layout, so a second press is on the
  // × of the tab that the first press closed (F2004).
  assert.deepEqual(await Promise.all([run("core.tab.close", { tab: "tab-aaaaa3" }), run("core.tab.close", { tab: "tab-aaaaa3" })]),
    [{ closed: true }, { closed: true }]);
  assert.deepEqual(cardNode(layout().root, "b").tabs.map(({ tab }) => tab), ["tab-aaaaa2"]);
  assert.deepEqual(await twice("core.tab.close", { tab: "tab-aaaaa3" }), { closed: true });
  assert.deepEqual(cardIds(layout().root), ["a", "b"]);
  await refuses(run("core.tab.close", { tab: "tab-zzzzzz" }), "no tab tab-zzzzzz");
});

// contract: layout.close.keeps-other-cuts
test("a closed card gives its share to its split, and the cards of other splits keep their frames", { timeout: 5000 }, async () => {
  arrange({ cut: "y", kids: [
    { share: 0.5, node: { cut: "x", kids: [
      { share: 0.3, node: { card: "a", tabs: [view("tab-aaaaa1", PLAIN)] } },
      { share: 0.7, node: { card: "b", tabs: [view("tab-aaaaa2", PLAIN)] } },
    ] } },
    { share: 0.5, node: { cut: "x", kids: [
      { share: 0.6, node: { card: "c", tabs: [view("tab-aaaaa3", PLAIN)] } },
      { share: 0.4, node: { card: "d", tabs: [view("tab-aaaaa4", PLAIN)] } },
    ] } },
  ] }, "a");
  const before = layout().root;
  const top = before.children[0].frame;
  assert.deepEqual(await run("core.card.close", { card: "a" }), { closed: true });
  const after = layout().root;
  assert.deepEqual(cardNode(after, "b").frame, top);
  assert.deepEqual(["c", "d"].map((id) => cardNode(after, id).frame), ["c", "d"].map((id) => cardNode(before, id).frame));
});

// contract: layout.close.unsaved-tab-answers-at-once
test("core.layout.close of a modified tab opens one question and answers closed false at once", { timeout: 5000 }, async () => {
  single([view("tab-aaaaa1", PLAIN), view("tab-aaaaa2", SESSION)]);
  reports.reportModified("tab-aaaaa2", true);
  let changes = 0;
  plane.onPicker(() => { changes++; });
  try {
    assert.deepEqual(await run("core.layout.close", { tab: "tab-aaaaa2" }), { closed: false });
    const question = plane.pickerState();
    assert.equal(question.open, true);
    assert.match(question.title, /저장하지 않은 변경/);
    const opened = changes;
    assert.deepEqual(await run("core.layout.close", { tab: "tab-aaaaa2" }), { closed: false });
    assert.equal(changes, opened, "the second close opened another question");
    assert.deepEqual(plane.pickerState(), question);
    assert.deepEqual(layout().root.tabs.map(({ tab }) => tab), ["tab-aaaaa1", "tab-aaaaa2"]);
    // The person answers: the tab closes without saving.
    plane.pickItem(question.items.findIndex(({ name }) => name === "저장하지 않고 닫기"));
    await new Promise((resolve) => setImmediate(resolve));
    assert.deepEqual(layout().root.tabs.map(({ tab }) => tab), ["tab-aaaaa1"]);
    assert.deepEqual(await run("core.layout.close", { tab: "tab-aaaaa2" }), { closed: true });
  } finally {
    reports.forgetTab("tab-aaaaa2");
    // The core statuses follow the picker again, as the core exposure installed them.
    plane.onPicker(coreChanged);
  }
});

// A split that the layout refuses leaves the layout and the tab-name counter as they were: the tab of the new card is made only for a
// split that the layout takes.
test("a refused split of a card leaves the number of the next tab name unchanged", { timeout: 5000 }, async () => {
  arrange({ cut: "x", kids: [
    { share: 0.97, node: { card: "a", tabs: [view("tab-aaaaa1", PLAIN)] } },
    { share: 0.03, node: { card: "b", tabs: [view("tab-aaaaa2", PLAIN)] } },
  ] }, "a");
  const before = layout();
  assert.throws(() => plane.splitCard("b", "right", SESSION), { message: "card b cannot split toward right: card b would be 24x1200, below its minimum 126x96" });
  assert.deepEqual(layout(), before);
  const { tab } = await run("core.layout.open", { card: "a", plugin: SESSION });
  assert.equal(cardNode(layout().root, "a").tabs.find((item) => item.tab === tab).title, "탭 1");
});

// The layout stores the name of a new tab without the mark of its plugin, which the strip draws before the name
// (docs/spec/example-model.md#card-tabs), so core.grid reports the name alone as the title of the tab.
test("a new tab stores its name without the mark of its plugin, and the strip draws the mark before the name", { timeout: 5000 }, async () => {
  arrange({ card: "a", tabs: [view("tab-aaaaa1", PLAIN)] }, "a");
  const { tab } = await run("core.layout.open", { card: "a", plugin: SESSION });
  const stored = cardNode(layout().root, "a").tabs.find((item) => item.tab === tab);
  assert.match(stored.title, /^탭 \d+$/, "the stored title is the name alone");
  assert.equal(reports.tabButtonData({ id: tab, plugin: SESSION, title: stored.title }).name, `f ${stored.title}`, "the strip draws the mark before the name");
});

// The close of a modified tab of a fullscreen card closes the card with its last tab after the answer, so the answer restores the
// arrangement before the tab closes: a fullscreen presentation of a card that left the layout fails the next draw.
test("the answer to the question about a modified tab of a fullscreen card restores the arrangement before the tab closes", { timeout: 5000 }, async () => {
  arrange({ cut: "x", kids: [
    { share: 0.5, node: { card: "a", tabs: [view("tab-aaaaa1", PLAIN)] } },
    { share: 0.5, node: { card: "b", tabs: [view("tab-aaaaa2", SESSION)] } },
  ] }, "b");
  reports.reportModified("tab-aaaaa2", true);
  try {
    plane.toggleCardFullscreen("b");
    assert.equal(plane.fullscreenCard(), "b");
    assert.deepEqual(await run("core.layout.close", { tab: "tab-aaaaa2" }), { closed: false });
    const question = plane.pickerState();
    plane.pickItem(question.items.findIndex(({ name }) => name === "저장하지 않고 닫기"));
    await new Promise((resolve) => setImmediate(resolve));
    assert.deepEqual(cardIds(layout().root), ["a"]);
    assert.equal(plane.fullscreenCard(), null);
    // The next draw presents the arrangement of the cards that remain.
    plane.settle();
    assert.equal(plane.fullscreenCard(), null);
  } finally {
    reports.forgetTab("tab-aaaaa2");
  }
});

// The arrangements with a place card of a window sidebar run in layout-tree-sidebar.test.mjs, whose window declares that sidebar.
// contract: layout.tree.one-tree-per-arrangement
test("the lines and cards of each arrangement of tree.json without a window sidebar give its root", { timeout: 5000 }, () => {
  const { cases } = JSON.parse(readFileSync(new URL("../../../docs/spec/cases/layout/tree.json", import.meta.url), "utf8"));
  const close = (actual, expected, where) => {
    if (typeof expected === "number") {
      assert.ok(Math.abs(actual - expected) <= 1e-9 * Math.max(1, Math.abs(expected)), `${where}: ${actual} is not ${expected}`);
      return;
    }
    if (typeof expected !== "object") {
      assert.equal(actual, expected, where);
      return;
    }
    assert.deepEqual(Object.keys(actual).sort(), Object.keys(expected).sort(), where);
    for (const key of Object.keys(expected)) {
      if (key === "children") expected.children.forEach((child, i) => close(actual.children[i], child, `${where}/${i}`));
      else close(actual[key], expected[key], `${where}.${key}`);
    }
  };
  const sidebar = (id) => ["left", "right", "top", "bottom"].includes(id);
  const ids = (node) => (node.cut !== undefined ? node.kids.flatMap((kid) => ids(kid.node)) : [node.card]);
  const plain = cases.filter(({ layout }) => !ids(layout.root).some(sidebar));
  assert.ok(plain.length >= 3, "tree.json holds fewer than three arrangements without a window sidebar");
  for (const { name, layout: stored, root } of plain) {
    let i = 0;
    const tabbed = (node) => (node.cut !== undefined ? { ...node, kids: node.kids.map((kid) => ({ ...kid, node: tabbed(kid.node) })) }
      : { ...node, tabs: [view(`tab-tree${String(i++).padStart(2, "0")}`, PLAIN)] });
    arrange(tabbed(stored.root), ids(stored.root)[0]);
    assert.deepEqual(plane.currentGrid().cards.map(({ id }) => id).sort(), ids(stored.root).sort(), `${name}: the plane did not keep the cards of the case`);
    const strip = (node) => (node.card ? { card: node.card, size: node.size }
      : { direction: node.direction, size: node.size, children: node.children.map(strip) });
    close(strip(layout().root), root, name);
    // Each card of the tree has its frame and its tabs.
    const leaves = (node) => (node.card ? [node] : node.children.flatMap(leaves));
    for (const leaf of leaves(layout().root)) {
      assert.deepEqual(Object.keys(leaf.frame), ["x", "y", "width", "height"], name);
      assert.equal(leaf.tabs.length, 1, name);
    }
  }
});

// contract: layout.tree.splits-carry-frames
test("each split of the description carries the frame in window points that holds the frames of its children", { timeout: 5000 }, () => {
  arrange({ cut: "x", kids: [
    { share: 0.5, node: { card: "a", tabs: [view("tab-aaaaa1", PLAIN)] } },
    { share: 0.5, node: { cut: "y", kids: [
      { share: 0.5, node: { card: "b", tabs: [view("tab-aaaaa2", PLAIN)] } },
      { share: 0.5, node: { card: "c", tabs: [view("tab-aaaaa3", PLAIN)] } },
    ] } },
  ] }, "a");
  const check = (node, where) => {
    if (node.card) return;
    assert.deepEqual(Object.keys(node), ["direction", "size", "frame", "children"], `${where}: the split has no frame`);
    const frames = node.children.map((child) => child.frame);
    const left = Math.min(...frames.map(({ x }) => x));
    const top = Math.min(...frames.map(({ y }) => y));
    assert.deepEqual(node.frame, { x: left, y: top, width: Math.max(...frames.map(({ x, width }) => x + width)) - left,
      height: Math.max(...frames.map(({ y, height }) => y + height)) - top }, where);
    node.children.forEach((child, i) => check(child, `${where}/${i}`));
  };
  const { root } = layout();
  assert.equal(root.direction, "row");
  assert.equal(root.children[1].direction, "column");
  check(root, "root");
});

// contract: layout.surface-window.answers-the-space
test("surface.window answers the space whose layout holds the tab, null for a tab of no space and refuses a missing surface", { timeout: 5000 }, async () => {
  single([view("tab-aaaaa1", PLAIN)]);
  const ask = (params) => registry.handle({ id: 1, method: "surface.window", params });
  assert.deepEqual(await ask({ surface: "tab-aaaaa1" }), { result: { space: "spc-aaaaaa" } });
  assert.deepEqual(await ask({ surface: "tab-ooooo1" }), { result: { space: "spc-bbbbbb" } });
  assert.deepEqual(await ask({ surface: "tab-zzzzz9" }), { result: null });
  for (const params of [{}, { surface: "" }, { surface: 7 }]) {
    assert.deepEqual(await ask(params), { error: { code: -32602, message: "surface must be a non-empty string" } }, JSON.stringify(params));
  }
});

// contract: layout.surface-window.answers-the-space
test("surface.window answers the space null for a section surface that a sidebar of the window draws, and null once it is released", { timeout: 5000 }, async () => {
  const { registerPlugin, registerSection } = await import("../registry.js");
  const { clearSet, drawSet } = await import("../sidebar-sections.js");
  const composition = { kind: "view", page: "ui/tree.html" };
  registerPlugin({ id: "probe", name: "Probe", mark: "p", svg: "<path/>", ink: null, background: null, drop: null, surface: () => null });
  registerSection({ actions: [], id: "probe.tree", name: "Tree", plugin: "probe", composition, height: "fill",
    surface: (surfaceId, start) => ({ composition, surfaceId, pluginId: "probe", declarations: {}, sidecars: [], diagnostics: null, unload: false,
      params: null, section: start }) });
  single([view("tab-aaaaa1", PLAIN)]);
  const ask = (params) => registry.handle({ id: 1, method: "surface.window", params });
  const surface = "spc-aaaaaa/main:left/probe.tree";
  const container = document.createElement("div");
  document.getElementById("plane").append(container);
  try {
    drawSet(container, "main:left", { id: "probe.list", title: "List", layout: "list", sections: ["probe.tree"] },
      { space: "spc-aaaaaa", card: "main", surface: "tab-aaaaa1", orientation: "vertical" });
    assert.deepEqual(await ask({ surface }), { result: { space: null } });
  } finally {
    clearSet(container);
    container.remove();
  }
  assert.deepEqual(await ask({ surface }), { result: null });
});

// The part of the main page in a window snapshot takes its layout and its plugins from the window (snapshotParts of core-exposure.js).
// contract: endpoint.exposure-snapshot.groups-the-window
test("exposure.snapshot holds the layout of the description as a tree of splits and cards and the plugins with their surface params and opens", { timeout: 5000 }, async () => {
  arrange({ cut: "x", kids: [
    { share: 0.5, node: { card: "a", tabs: [view("tab-aaaaa1", PLAIN)] } },
    { share: 0.5, node: { card: "b", tabs: [view("tab-aaaaa2", EDITOR, { path: "a.html" })] } },
  ] }, "b");
  const { result } = await registry.handle({ id: 1, method: "exposure.snapshot", params: {} });
  assert.deepEqual(result.layout, layout());
  const { space, focused, root } = result.layout;
  assert.deepEqual({ space, focused, direction: root.direction, cards: cardIds(root) }, { space: "spc-aaaaaa", focused: "b", direction: "row", cards: ["a", "b"] });
  for (const card of ["a", "b"]) assert.deepEqual(Object.keys(cardNode(root, card).frame), ["x", "y", "width", "height"], card);
  assert.deepEqual(cardNode(root, "b").tabs.map(({ tab, plugin, active, params }) => ({ tab, plugin, active, params })),
    [{ tab: "tab-aaaaa2", plugin: EDITOR, active: true, params: { path: "a.html" } }]);
  const description = "검사용 표면.";
  assert.deepEqual(result.plugins, [
    { plugin: SESSION, name: SESSION, description, surface: { params: { type: "object", properties: { name: { type: "string" }, size: { type: "number" },
      flags: { type: "object" } } }, opens: [] } },
    { plugin: EDITOR, name: EDITOR, description, surface: { params: { type: "object", properties: { path: { type: "string" } } }, opens: ["html"] } },
    { plugin: PLAIN, name: PLAIN, description, surface: { params: null, opens: [] } },
    { plugin: PARTS, name: PARTS, description: "검사용 section.", surface: null },
  ]);
});


/** The cards of a plan as [card, tab identifiers] in reading order. */
const planned = (cards) => cards.map(({ card, tabs }) => [card, tabs.map(({ tab }) => tab)]);
/** The number of cards of each row of planned cards, by their top edge. */
const rowSizes = (cards) => Object.values(Object.groupBy(cards, ({ frame }) => Math.round(frame.y))).map((row) => row.length);
const terminals = (count) => Array.from({ length: count }, () => ({ tabs: [{ plugin: SESSION }] }));

// contract: layout.plan.count-grid
test("core.layout.plan of a count answers the most even grid of feasible cards and changes nothing", { timeout: 5000 }, async () => {
  single([view("tab-aaaaa1", PLAIN)]);
  const before = layout();
  const plan = await run("core.layout.plan", { count: 10, plugin: SESSION });
  assert.deepEqual(layout(), before);
  assert.deepEqual([plan.feasible, plan.reason, plan.needed, plan.proposal], [true, null, null, null]);
  assert.deepEqual([plan.plane, plan.minimum], [{ width: 1600, height: 1200 }, { width: 126, height: 96 }]);
  // Of the grids of 1 to 10 rows, three rows of 4, 3 and 3 cards are nearest to a square in a plane of 1600 × 1200.
  assert.deepEqual(rowSizes(plan.cards), [4, 3, 3]);
  assert.deepEqual(planned(plan.cards), [["main", [null, "tab-aaaaa1"]], ...Array.from({ length: 9 }, () => [null, [null]])]);
  assert.deepEqual([plan.kept, plan.closed], [["tab-aaaaa1"], []]);
  // The tree is the tree of an apply: the kept tab is an entry {tab} of the first card.
  assert.deepEqual(plan.tree.children[0].children[0], { tabs: [{ plugin: SESSION, params: null }, { tab: "tab-aaaaa1" }], active: 0 });
  // The cards of a row share its height, and the cards of one row have one width.
  assert.deepEqual([...new Set(plan.cards.slice(0, 4).map(({ frame }) => Math.round(frame.width)))], [391]);
});

// contract: layout.apply.builds-once
test("core.layout.apply applied twice builds the plan once, keeps the tab of the plane and answers the same", { timeout: 5000 }, async () => {
  single([view("tab-aaaaa1", PLAIN)]);
  const plan = await run("core.layout.plan", { count: 10, plugin: SESSION });
  const applied = await twice("core.layout.apply", { tree: plan.tree });
  assert.deepEqual(applied.cards.map(({ frame }) => frame), plan.cards.map(({ frame }) => frame));
  assert.equal(applied.cards[0].card, "main");
  assert.ok(applied.cards.every(({ card, tabs }) => card !== null && tabs.every(({ tab }) => tab !== null)));
  const { root, focused } = layout();
  assert.equal(focused, "main");
  assert.equal(root.direction, "column");
  assert.deepEqual(root.children.map((row) => row.children.length), [4, 3, 3]);
  // The cards of a row are drawn at one width, and the rows at one height.
  for (const row of root.children) {
    assert.ok(row.children.every(({ frame }) => Math.abs(frame.width - row.children[0].frame.width) < 1e-6), JSON.stringify(row.children.map(({ frame }) => frame)));
    assert.ok(Math.abs(row.children[0].frame.height - root.children[0].children[0].frame.height) < 1e-6);
  }
  assert.deepEqual(cardNode(root, "main").tabs.map(({ tab, active }) => [tab === "tab-aaaaa1", active]), [[false, true], [true, false]]);
  // A repeated plan of the count takes the tabs that the apply made and keeps every card.
  const again = await run("core.layout.plan", { count: 10, plugin: SESSION });
  assert.deepEqual(planned(again.cards), planned(applied.cards));
  assert.deepEqual([again.kept, again.closed], [["tab-aaaaa1"], []]);
});

// contract: layout.plan.below-the-minimum
test("a plan below the minimum states the card, the plane it needs and the nearest grid, and its apply changes nothing", { timeout: 5000 }, async () => {
  single([view("tab-aaaaa1", PLAIN)]);
  const before = layout();
  const tree = { direction: "row", children: terminals(30) };
  const plan = await run("core.layout.plan", { tree });
  assert.equal(plan.feasible, false);
  // 30 cards of 126 points and 29 corridors of 12 points need 4128 points across.
  assert.equal(plan.reason, "card 1 of the tree would be 42 × 1200 points, below the minimum 126 × 96 points; " +
    "the tree needs a plane of 4128 × 96 points and the plane is 1600 × 1200 points");
  assert.deepEqual(plan.needed, { width: 4128, height: 96 });
  assert.deepEqual(rowSizes(plan.proposal.cards), [6, 6, 6, 6, 6]);
  assert.deepEqual(planned(plan.proposal.cards), planned(plan.cards));
  await refuses(run("core.layout.apply", { tree }), plan.reason);
  assert.deepEqual(layout(), before);
  // Of more cards than any grid fits, the proposal is the most even grid of the largest count that fits, whose last card takes the rest:
  // with cards of at least 400 points, a plane of 1600 × 1200 holds three cards across and two down.
  const grid = plane.currentGrid();
  grid.minWidth = 400; grid.minHeight = 400;
  try {
    const many = await run("core.layout.plan", { count: 8, plugin: SESSION });
    assert.equal(many.feasible, false);
    // The plan is of the grid nearest to a square, three rows of 3, 3 and 2 cards, whose rows are 392 points high.
    assert.equal(many.reason, "card 1 of the tree would be 525 × 392 points, below the minimum 400 × 400 points; " +
      "the tree needs a plane of 1224 × 1224 points and the plane is 1600 × 1200 points");
    assert.deepEqual(rowSizes(many.proposal.cards), [3, 3]);
    assert.deepEqual(many.proposal.cards.map(({ tabs }) => tabs.length), [2, 1, 1, 1, 1, 3]);
  } finally {
    grid.minWidth = 96; grid.minHeight = 96;
  }
  // A tree whose corridors of 500 points leave its cards no extent states the plane. The proposal is the most even grid of the five
  // cards: three across are (1600 - 2 × 500) / 3 = 200 points wide and two down (1200 - 500) / 2 = 350 points high, both above 96.
  grid.gap = 500;
  try {
    const wide = await run("core.layout.plan", { tree: { direction: "row", children: terminals(5) } });
    assert.deepEqual([wide.feasible, wide.reason, wide.needed, wide.cards], [false, "the cards of the tree have no extent in the plane of 1600 × 1200 points", null, []]);
    assert.deepEqual(rowSizes(wide.proposal.cards), [3, 2]);
    assert.deepEqual(wide.proposal.cards.map(({ tabs }) => tabs.length), [2, 1, 1, 1, 1]);
    assert.ok(wide.proposal.cards.every(({ frame }) => frame.width >= 96 && frame.height >= 96));
  } finally {
    grid.gap = 12;
  }
  assert.deepEqual(layout(), before);
});

// contract: layout.apply.moves-existing-tabs
test("core.layout.apply moves each existing tab with its identifier into its card and closes only what close names", { timeout: 5000 }, async () => {
  arrange({ cut: "x", kids: [
    { share: 0.5, node: { card: "a", tabs: [view("tab-aaaaa1", PLAIN), view("tab-aaaaa2", SESSION, { name: "s" })] } },
    { share: 0.5, node: { card: "b", tabs: [view("tab-aaaaa3", PLAIN)] } },
  ] }, "a");
  // The text size of a card is part of its data, which a kept card keeps.
  plane.currentGrid().card("a").data.textSize = 1.25;
  const tree = { direction: "column", children: [{ tabs: [{ tab: "tab-aaaaa3" }] }, { tabs: [{ plugin: SESSION, params: { name: "s" } }, { tab: "tab-aaaaa1" }], active: 1 }] };
  const applied = await twice("core.layout.apply", { tree });
  assert.equal(plane.currentGrid().card("a").data.textSize, 1.25);
  assert.deepEqual(planned(applied.cards), [["b", ["tab-aaaaa3"]], ["a", ["tab-aaaaa2", "tab-aaaaa1"]]]);
  const { root } = layout();
  assert.equal(root.direction, "column");
  assert.deepEqual(root.children.map(({ card, size }) => [card, size]), [["b", 0.5], ["a", 0.5]]);
  assert.deepEqual(cardNode(root, "a").tabs.map(({ tab, active }) => [tab, active]), [["tab-aaaaa2", false], ["tab-aaaaa1", true]]);
  // A tab that the tree does not hold closes with close true; a modified one refuses the apply.
  const one = { tabs: [{ tab: "tab-aaaaa2" }] };
  reports.reportModified("tab-aaaaa3", true);
  try {
    const before = layout();
    await refuses(run("core.layout.apply", { tree: one, close: true }), "tab tab-aaaaa3 has unsaved changes; core.layout.close asks the person");
    assert.deepEqual(layout(), before);
  } finally {
    reports.reportModified("tab-aaaaa3", false);
  }
  const closed = await run("core.layout.apply", { tree: one, close: true });
  assert.deepEqual([planned(closed.cards), closed.kept, closed.closed], [[["a", ["tab-aaaaa2"]]], [], ["tab-aaaaa3", "tab-aaaaa1"]]);
  assert.deepEqual(cardIds(layout().root), ["a"]);
});

// contract: layout.plan.refusals
test("a plan that cannot resolve its tree states the reason and changes nothing", { timeout: 5000 }, async () => {
  arrange({ cut: "x", kids: [
    { share: 0.5, node: { card: "a", tabs: [view("tab-aaaaa1", PLAIN)] } },
    { share: 0.5, node: { card: "b", tabs: [view("tab-aaaaa2", PLAIN)] } },
  ] }, "a");
  const before = layout();
  for (const [tree, reason] of [
    [{ tabs: [{ tab: "tab-zzzzzz" }] }, "tab tab-zzzzzz is not a tab of the active space"],
    [{ tabs: [{ tab: "tab-ooooo1" }] }, "tab tab-ooooo1 is not a tab of the active space"],
    [{ direction: "row", children: [{ tabs: [{ tab: "tab-aaaaa1" }] }, { tabs: [{ tab: "tab-aaaaa1" }] }] }, "tab tab-aaaaa1 stands twice in the tree"],
    [{ tabs: [{ plugin: "nothing" }] }, "unknown plugin nothing"],
    [{ tabs: [{ plugin: PLAIN, params: { name: "x" } }] }, `plugin ${PLAIN} declares no tab params`],
    [{ direction: "row", children: [{ tabs: [{ tab: "tab-aaaaa1" }] }] }, "tree.children must hold at least two nodes"],
  ]) {
    const plan = await run("core.layout.plan", { tree });
    assert.deepEqual([plan.feasible, plan.reason], [false, reason]);
    await refuses(run("core.layout.apply", { tree }), reason);
    assert.deepEqual(layout(), before, reason);
  }
  await refuses(run("core.layout.plan", { tree: { tabs: [{ tab: "tab-aaaaa1" }] }, count: 2 }), "core.layout.plan takes tree or count with plugin, not both");
  await refuses(run("core.layout.plan", { count: 2 }), "core.layout.plan needs tree, or count with plugin");
  await refuses(run("core.layout.plan", { count: 0, plugin: SESSION }), "count must be a whole number of at least 1");
  plane.toggleCardFullscreen("a");
  const shown = await run("core.layout.plan", { count: 2, plugin: SESSION });
  assert.equal(shown.reason, "the layout does not change while card a is fullscreen; restore the arrangement first");
  plane.toggleCardFullscreen("a");
  await run("core.group.create", { card: "b", side: "right", plugin: SESSION });
  const grouped = await run("core.layout.plan", { count: 2, plugin: SESSION });
  assert.equal(grouped.feasible, true, grouped.reason);
  // A flat plan keeps no group card of the space, so its apply ends the group card.
  await twice("core.layout.apply", { tree: grouped.tree });
  assert.deepEqual(layout().groups, []);
});

// contract: layout.apply.groups
test("a group of five cards in a row plans and applies one group card, and a repeated apply changes nothing", { timeout: 5000 }, async () => {
  single([view("tab-aaaaa1", PLAIN)]);
  const tree = { group: { name: "Row" }, tree: { direction: "row", children: terminals(5) } };
  const plan = await run("core.layout.plan", { tree });
  assert.deepEqual([plan.feasible, plan.reason], [true, null]);
  assert.equal(plan.tree.group.name, "Row");
  // A new group card has no identifier in the plan.
  assert.deepEqual(plan.cards.map(({ group }) => group), [null, null, null, null, null]);
  const applied = await twice("core.layout.apply", { tree: plan.tree });
  const { groups, focused } = layout();
  assert.deepEqual(groups.map(({ name, members }) => [name, members.length]), [["Row", 5]]);
  assert.ok(applied.cards.every(({ group }) => group === groups[0].card));
  // The focus goes to the first content card in workbench order.
  assert.equal(focused, applied.cards[0].card);
  // The second apply keeps the group card by its identifier.
  assert.deepEqual(layout().groups.map(({ card }) => card), [groups[0].card]);
  // A plan of the applied tree keeps the group card and its name, and a request name is not applied to a kept group card.
  const renamed = { group: { name: "Other" }, tree: applied.tree.tree };
  const again = await run("core.layout.plan", { tree: renamed });
  assert.equal(again.tree.group.name, "Row");
  assert.ok(again.cards.every(({ group }) => group === groups[0].card));
  await twice("core.layout.apply", { tree: renamed });
  assert.deepEqual(layout().groups.map(({ card, name }) => [card, name]), [[groups[0].card, "Row"]]);
});

// contract: layout.apply.groups
test("two group cards built by one apply keep their identifiers and names when card b moves into the second group", { timeout: 5000 }, async () => {
  single([view("tab-aaaaa1", PLAIN)]);
  const pair = (name) => ({ group: { name }, tree: { direction: "row", children: terminals(2) } });
  const plan = await run("core.layout.plan", { tree: { direction: "row", children: [pair("G1"), pair("G2")] } });
  assert.deepEqual([plan.feasible, plan.reason], [true, null]);
  const first = await twice("core.layout.apply", { tree: plan.tree });
  const ids = Object.fromEntries(layout().groups.map(({ card, name }) => [name, card]));
  assert.deepEqual(Object.keys(ids).sort(), ["G1", "G2"]);
  const [a, b, c, d] = first.cards;
  assert.deepEqual(first.cards.map(({ group }) => group), [ids.G1, ids.G1, ids.G2, ids.G2]);
  const tabOf = (card) => card.tabs[0].tab;
  // Card a and card b stay in G1 and G2 with their tabs; the second group takes card b, and G1 takes a new card with a new tab.
  const moved = { direction: "row", children: [
    { group: { name: "other" }, tree: { direction: "row", children: [{ tabs: [{ tab: tabOf(a) }] }, { tabs: [{ plugin: SESSION, params: { name: "new" } }] }] } },
    { group: { name: "other2" }, tree: { direction: "row", children: [{ tabs: [{ tab: tabOf(c) }] }, { tabs: [{ tab: tabOf(d) }] }, { tabs: [{ tab: tabOf(b) }] }] } },
  ] };
  const movedPlan = await run("core.layout.plan", { tree: moved });
  assert.deepEqual([movedPlan.feasible, movedPlan.reason], [true, null]);
  const second = await twice("core.layout.apply", { tree: movedPlan.tree });
  assert.deepEqual(second.cards.map(({ group }) => group), [ids.G1, ids.G1, ids.G2, ids.G2, ids.G2]);
  assert.equal(second.cards[0].card, a.card, "card a is not kept");
  assert.equal(second.cards[2].card, c.card, "card c is not kept");
  assert.equal(second.cards[3].card, d.card, "card d is not kept");
  assert.equal(second.cards[4].card, b.card, "card b is not kept");
  assert.ok(![a, b, c, d].some(({ card }) => card === second.cards[1].card), "the new card of G1 keeps an existing card");
  assert.deepEqual(second.cards.map((card) => card.tabs[0].tab), [tabOf(a), second.cards[1].tabs[0].tab, tabOf(c), tabOf(d), tabOf(b)]);
  assert.equal(tabOf(b), tabOf(first.cards[1]), "tab b changed its identifier");
  // G1 and G2 keep their identifiers and their names; the names of the second request are not applied to them.
  const after = layout().groups.map(({ card, name, members }) => [name, card, members.length]);
  assert.deepEqual(after.sort(), [["G1", ids.G1, 2], ["G2", ids.G2, 3]]);
});

// contract: layout.plan.group-refusals
test("a group whose tree is one card or whose name is not 1 to 40 characters is refused and changes nothing", { timeout: 5000 }, async () => {
  arrange({ cut: "x", kids: [
    { share: 0.5, node: { card: "a", tabs: [view("tab-aaaaa1", PLAIN)] } },
    { share: 0.5, node: { card: "b", tabs: [view("tab-aaaaa2", PLAIN)] } },
  ] }, "a");
  const before = layout();
  const two = { direction: "row", children: terminals(2) };
  for (const [tree, reason] of [
    [{ group: {}, tree: { tabs: [{ plugin: SESSION }] } }, "a group of the tree holds at least two cards"],
    [{ group: { name: "   " }, tree: two }, "group name must be 1 to 40 characters: "],
    [{ group: { name: "x".repeat(41) }, tree: two }, `group name must be 1 to 40 characters: ${"x".repeat(41)}`],
  ]) {
    const plan = await run("core.layout.plan", { tree });
    assert.deepEqual([plan.feasible, plan.reason], [false, reason]);
    await refuses(run("core.layout.apply", { tree }), reason);
    assert.deepEqual(layout(), before, reason);
  }
});

/** The frame of the content card or group card id in the layout of the description. */
const frameOf = (id) => {
  const { root, groups } = layout();
  const group = groups.find(({ card }) => card === id);
  if (group) return group.frame;
  const walk = (node) => {
    if (node.card === id && node.tabs) return node.frame;
    for (const child of [...(node.children ?? []), ...(node.group ? [node.group.root] : [])]) {
      const found = walk(child);
      if (found) return found;
    }
    return null;
  };
  return walk(root);
};

// contract: layout.apply.group-scope
test("core.layout.apply with a group replaces only the members of that group card and keeps the rest of the plane", { timeout: 5000 }, async () => {
  arrange({ cut: "x", kids: [
    { share: 0.3, node: { card: "a", tabs: [view("tab-aaaaa1", PLAIN)] } },
    { share: 0.7, node: { card: "b", tabs: [view("tab-aaaaa2", PLAIN)] } },
  ] }, "a");
  await run("core.group.create", { card: "b", side: "right", plugin: SESSION });
  const [{ card: group, name }] = layout().groups;
  const outside = frameOf("a");
  const box = frameOf(group);
  const tree = { direction: "row", children: [{ tabs: [{ tab: "tab-aaaaa2" }] }, ...terminals(2)] };
  const before = layout();
  const plan = await run("core.layout.plan", { group, tree });
  assert.deepEqual(layout(), before, "the plan changed the layout");
  assert.deepEqual([plan.feasible, plan.reason, plan.group], [true, null, group]);
  // The plane of a group is the rectangle of its group card, and its cards are those of the group, kept or new.
  assert.deepEqual(plan.plane, { width: box.width, height: box.height });
  assert.equal(plan.cards.length, 3);
  assert.equal(plan.cards[0].card, "b");
  assert.ok(plan.cards.every((card) => card.group === group), JSON.stringify(plan.cards.map((card) => card.group)));
  // The tab that core.group.create opened is taken by the first entry {plugin}; the tab of card a is no tab of the group.
  assert.deepEqual([plan.kept, plan.closed], [[], []]);
  assert.equal(plan.cards.filter(({ tabs }) => tabs[0].tab !== null).length, 2);
  const applied = await twice("core.layout.apply", { group, tree });
  assert.equal(applied.group, group);
  assert.deepEqual(applied.cards.map(({ frame }) => frame), plan.cards.map(({ frame }) => frame));
  // Card a and the group card keep their frames; the group keeps its identifier and name and holds the three cards in one row.
  assert.deepEqual(frameOf("a"), outside);
  assert.deepEqual(frameOf(group), box);
  const after = layout();
  assert.deepEqual(after.groups.map(({ card, name: n, members }) => [card, n, members.length]), [[group, name, 3]]);
  const widths = applied.cards.map(({ frame }) => frame.width);
  assert.ok(widths.every((width) => Math.abs(width - widths[0]) < 1e-6), JSON.stringify(widths));
  assert.equal(after.focused, "b");
  // An apply of the answered tree changes nothing.
  await twice("core.layout.apply", { group, tree: applied.tree });
  assert.deepEqual(layout(), after);
  // A tab outside the group card and a tree of one card are reasons of the plan, and the apply changes nothing.
  for (const [asked, reason] of [
    [{ direction: "row", children: [{ tabs: [{ tab: "tab-aaaaa1" }] }, ...terminals(1)] }, `tab tab-aaaaa1 is not a tab of the group ${group}`],
    [{ tabs: [{ tab: "tab-aaaaa2" }] }, "a group of the tree holds at least two cards"],
  ]) {
    const refused = await run("core.layout.plan", { group, tree: asked });
    assert.deepEqual([refused.feasible, refused.reason], [false, reason]);
    await refuses(run("core.layout.apply", { group, tree: asked }), reason);
    assert.deepEqual(layout(), after, reason);
  }
  // A group that names no group card of the active space, and a group of another form, fail the request.
  for (const [asked, error] of [
    ["card-zzz", "group card-zzz is not a group card of the active space"],
    ["a", "group a is not a group card of the active space"],
    [{ card: "a" }, "group must be a group card identifier or {name, card}"],
    [{ name: "Room", card: "a", owner: true }, "group has the unknown member owner"],
    [{ name: "Room", card: group }, `card ${group} is a group card; a new group card takes the place of a content card`],
  ]) {
    await refuses(run("core.layout.plan", { group: asked, tree }), error);
    await refuses(run("core.layout.apply", { group: asked, tree }), error);
  }
  await refuses(run("core.layout.plan", { group, count: 2, plugin: SESSION }), "core.layout.plan takes group with tree, not count");
  assert.deepEqual(layout(), after);
});

// contract: layout.apply.group-create
test("core.layout.apply with a new group {name, card} makes a group card in the place of the card and keeps the rest", { timeout: 5000 }, async () => {
  const two = () => arrange({ cut: "x", kids: [
    { share: 0.3, node: { card: "a", tabs: [view("tab-aaaaa1", PLAIN)] } },
    { share: 0.7, node: { card: "b", tabs: [view("tab-aaaaa2", PLAIN), view("tab-aaaaa3", PLAIN)] } },
  ] }, "a");
  // A group card drawn in the place of card a or card b has the frame of the group card that core.group.create makes there, and the
  // other card the frame that it has beside that group card: a group card draws its own frame, and the shares stay.
  const groupFrames = async (cards, other) => {
    two();
    for (const card of cards) await run("core.group.create", { card, side: "bottom", plugin: SESSION });
    return [...cards.map((card) => layout().groups.find(({ members }) => members.includes(card)).frame), frameOf(other)];
  };
  const [placeB, outside] = await groupFrames(["b"], "a");
  const [bothA, bothB] = await groupFrames(["a", "b"], "a");
  two();
  const place = frameOf("b");
  const tree = { direction: "column", children: [{ tabs: [{ tab: "tab-aaaaa2" }] }, ...terminals(1)] };
  const request = { group: { name: "Room", card: "b" }, tree };
  const plan = await run("core.layout.plan", request);
  assert.deepEqual([plan.feasible, plan.reason, plan.group], [true, null, null]);
  assert.deepEqual(plan.plane, { width: place.width, height: place.height });
  // The tab of card b that the tree does not name stays at the end of the first card; a new group card has no identifier in the plan.
  assert.deepEqual(planned(plan.cards), [["b", ["tab-aaaaa2", "tab-aaaaa3"]], [null, [null]]]);
  assert.deepEqual(plan.kept, ["tab-aaaaa3"]);
  assert.deepEqual(plan.cards.map(({ group }) => group), [null, null]);
  const applied = await twice("core.layout.apply", request);
  const { groups } = layout();
  assert.deepEqual(groups.map(({ name, members }) => [name, members.length]), [["Room", 2]]);
  assert.equal(applied.group, groups[0].card);
  assert.ok(applied.cards.every(({ group }) => group === groups[0].card));
  // The group card takes the place of card b, and card a keeps its frame.
  assert.deepEqual(frameOf(groups[0].card), placeB);
  assert.deepEqual(frameOf("a"), outside);
  // The request of the group by its identifier with the answered tree, which names the kept tab, answers the same group and cards.
  const again = await run("core.layout.apply", { group: groups[0].card, tree: applied.tree });
  assert.deepEqual(again, { ...applied, kept: [] });
  // A tab outside the card is a reason of the plan, and a card that is not in the layout fails the request.
  const foreign = { direction: "row", children: [{ tabs: [{ tab: "tab-aaaaa1" }] }, ...terminals(1)] };
  const refused = await run("core.layout.plan", { group: { name: "Other", card: "a" }, tree: { direction: "row", children: [{ tabs: [{ tab: "tab-aaaaa2" }] }, ...terminals(1)] } });
  assert.deepEqual([refused.feasible, refused.reason], [false, "tab tab-aaaaa2 is not a tab of card a"]);
  await refuses(run("core.layout.plan", { group: { name: "Other", card: "card-zzz" }, tree: foreign }), `card card-zzz is not in the layout of window ${WINDOW}`);
  // A new group card in the place of the leader of the root level leads that level.
  const leading = await run("core.layout.apply", { group: { name: "Left", card: "a" }, tree: foreign });
  const left = layout().groups.find(({ name }) => name === "Left");
  assert.deepEqual([left.card, left.leading, left.members.length], [leading.group, true, 2]);
  assert.deepEqual(frameOf(left.card), bothA);
  assert.deepEqual(frameOf(groups[0].card), bothB);
});

/** Runs a command whose caller is the view of the tab surface, as a view call of that tab does (docs/spec/exposure.md#the-caller-of-a-command). */
async function asTab(surface, name, params) {
  const answer = await registry.handle({ method: "command.run", params: { name, params, caller: { kind: "surface", surface } } });
  if (answer.error) throw new Error(answer.error.message);
  return answer.result;
}
/** The data of the box of the group card id in the stored tree of the shown space, or undefined when no box has that identifier. */
const boxData = (id) => {
  const find = (node) => {
    if (node.box === id) return node.data;
    if (node.box !== undefined) return find(node.inner);
    return node.cut ? node.kids.map((kid) => find(kid.node)).find((data) => data !== undefined) : undefined;
  };
  return find(plane.currentGrid().toJSON().root);
};
/** Shows card a with the owner tab tab-aaaaa1 beside card b with tab-aaaaa2, and arranges card b as the group Room owned by tab-aaaaa1. */
async function ownedRoom() {
  arrange({ cut: "x", kids: [
    { share: 0.3, node: { card: "a", tabs: [view("tab-aaaaa1", PLAIN)] } },
    { share: 0.7, node: { card: "b", tabs: [view("tab-aaaaa2", PLAIN)] } },
  ] }, "a");
  const tree = { direction: "column", children: [{ tabs: [{ tab: "tab-aaaaa2" }] }, ...terminals(1)] };
  return { tree, applied: await asTab("tab-aaaaa1", "core.layout.apply", { group: { name: "Room", card: "b" }, tree, owner: true }) };
}

// contract: layout.apply.group-owner
test("core.layout.apply with owner true records the calling tab as the owner of the group card, and only that caller may", { timeout: 5000 }, async () => {
  const { tree, applied } = await ownedRoom();
  const room = applied.group;
  assert.deepEqual(boxData(room), { name: "Room", leader: boxData(room).leader, owner: "tab-aaaaa1" });
  // The owner applies again, with or without owner, and keeps its record; the plan takes the member and changes nothing.
  const again = await asTab("tab-aaaaa1", "core.layout.apply", { group: room, tree: applied.tree, owner: true });
  assert.equal(again.group, room);
  await asTab("tab-aaaaa1", "core.layout.apply", { group: room, tree: applied.tree });
  assert.equal(boxData(room).owner, "tab-aaaaa1");
  const before = plane.currentGrid().toJSON();
  const plan = await asTab("tab-aaaaa1", "core.layout.plan", { group: room, tree: applied.tree, owner: true });
  assert.equal(plan.feasible, true);
  assert.deepEqual(plane.currentGrid().toJSON(), before);
  // The refusals of owned groups (docs/spec/groups.md#owned-groups), the same for the plan and the apply.
  for (const [command, params, caller, error] of [
    ["core.layout.plan", { group: room, tree: applied.tree, owner: "yes" }, "tab-aaaaa1", "owner yes is not a tab"],
    ["core.layout.apply", { group: room, tree: applied.tree, owner: false }, "tab-aaaaa1", "owner must be true or a tab identifier"],
    ["core.layout.apply", { group: room, tree: applied.tree, owner: "" }, "tab-aaaaa1", "owner must be true or a tab identifier"],
    ["core.layout.apply", { tree, owner: true }, "tab-aaaaa1", "owner needs group"],
    ["core.layout.plan", { tree, owner: true }, "tab-aaaaa1", "owner needs group"],
    ["core.layout.apply", { group: room, tree: applied.tree, owner: true }, "tab-zzzzz9", "owner needs a caller tab; tab-zzzzz9 is not a tab"],
    ["core.layout.apply", { group: room, tree: applied.tree, owner: true }, "tab-aaaaa2", "group " + room + " is owned by tab-aaaaa1"],
    ["core.layout.plan", { group: room, tree: applied.tree, owner: true }, "tab-aaaaa2", "group " + room + " is owned by tab-aaaaa1"],
  ]) {
    await refuses(asTab(caller, command, params), error);
    assert.deepEqual(plane.currentGrid().toJSON(), before, error);
  }
  // A caller that is no surface names its kind.
  await refuses(run("core.layout.apply", { group: room, tree: applied.tree, owner: true }), "owner needs a caller tab; core is not a tab");
  assert.equal(boxData(room).owner, "tab-aaaaa1");
});

/** The service surface of the plain plugin in the window of the page (docs/spec/plugins.md#services). */
const PLAIN_SERVICE = `service/${WINDOW}/${PLAIN}`;

// contract: layout.apply.group-owner-for-tab
test("core.layout.apply with owner naming a tab records that tab as the owner when the caller is a surface of its plugin", { timeout: 5000 }, async () => {
  arrange({ cut: "x", kids: [
    { share: 0.3, node: { card: "a", tabs: [view("tab-aaaaa1", PLAIN)] } },
    { share: 0.4, node: { card: "b", tabs: [view("tab-aaaaa2", PLAIN)] } },
    { share: 0.3, node: { card: "c", tabs: [view("tab-ccccc1", EDITOR, { path: "a.html" })] } },
  ] }, "a");
  const tree = { direction: "column", children: [{ tabs: [{ tab: "tab-aaaaa2" }] }, ...terminals(1)] };
  const group = { name: "Room", card: "b" };
  const before = plane.currentGrid().toJSON();
  // The refusals of a named owner, the same for the plan and the apply; none changes the layout.
  for (const [command, owner, caller, error] of [
    ["core.layout.apply", "tab-zzzzz9", PLAIN_SERVICE, "owner tab-zzzzz9 is not a tab"],
    ["core.layout.plan", "tab-zzzzz9", PLAIN_SERVICE, "owner tab-zzzzz9 is not a tab"],
    ["core.layout.apply", "tab-ccccc1", PLAIN_SERVICE, `owner tab-ccccc1 is a tab of plugin ${EDITOR}, not of the caller plugin ${PLAIN}`],
    ["core.layout.plan", "tab-aaaaa1", "tab-ccccc1", `owner tab-aaaaa1 is a tab of plugin ${PLAIN}, not of the caller plugin ${EDITOR}`],
    ["core.layout.apply", true, PLAIN_SERVICE, `owner needs a caller tab; ${PLAIN_SERVICE} is not a tab`],
  ]) {
    await refuses(asTab(caller, command, { group, tree, owner }), error);
    assert.deepEqual(plane.currentGrid().toJSON(), before, error);
  }
  // A caller that is no surface of a plugin cannot ask for a tab.
  await refuses(run("core.layout.apply", { group, tree, owner: "tab-aaaaa1" }), "owner tab-aaaaa1 needs a caller surface of its plugin");
  assert.deepEqual(plane.currentGrid().toJSON(), before);
  // The plan of the service takes the named owner and changes nothing; the apply records the named tab.
  const plan = await asTab(PLAIN_SERVICE, "core.layout.plan", { group, tree, owner: "tab-aaaaa1" });
  assert.equal(plan.feasible, true);
  assert.deepEqual(plane.currentGrid().toJSON(), before);
  const applied = await asTab(PLAIN_SERVICE, "core.layout.apply", { group, tree, owner: "tab-aaaaa1" });
  const room = applied.group;
  assert.deepEqual(boxData(room), { name: "Room", leader: boxData(room).leader, owner: "tab-aaaaa1" });
  assert.equal(plane.groupOwner(room), "tab-aaaaa1");
  // The service applies again for its owner tab, and a tab may name itself; another tab of the plugin is refused as another owner.
  await asTab(PLAIN_SERVICE, "core.layout.apply", { group: room, tree: applied.tree, owner: "tab-aaaaa1" });
  await asTab("tab-aaaaa1", "core.layout.apply", { group: room, tree: applied.tree, owner: "tab-aaaaa1" });
  assert.equal(boxData(room).owner, "tab-aaaaa1");
  const owned = plane.currentGrid().toJSON();
  await refuses(asTab(PLAIN_SERVICE, "core.layout.apply", { group: room, tree: applied.tree, owner: "tab-aaaaa2" }), `group ${room} is owned by tab-aaaaa1`);
  assert.deepEqual(plane.currentGrid().toJSON(), owned);
  // The named owner ends with its tab as any owner does.
  await run("core.tab.close", { tab: "tab-aaaaa1" });
  assert.equal(plane.groupOwner(room), null);
});

// contract: layout.group-owner.service
test("the service of the plugin of the owner tab acts for that tab: it stores the choices and the badge and receives the choice of a person", { timeout: 5000 }, async () => {
  arrange({ cut: "x", kids: [
    { share: 0.3, node: { card: "a", tabs: [view("tab-aaaaa1", PLAIN)] } },
    { share: 0.4, node: { card: "b", tabs: [view("tab-aaaaa2", PLAIN)] } },
    { share: 0.3, node: { card: "c", tabs: [view("tab-ccccc1", EDITOR, { path: "a.html" })] } },
  ] }, "a");
  const tree = { direction: "column", children: [{ tabs: [{ tab: "tab-aaaaa2" }] }, ...terminals(1)] };
  const applied = await asTab(PLAIN_SERVICE, "core.layout.apply", { group: { name: "Room", card: "b" }, tree, owner: "tab-aaaaa1" });
  const room = applied.group;
  const [member] = applied.cards.map(({ card }) => card);
  const choices = ["탭으로", "펼치기"];
  await assert.doesNotReject(asTab(PLAIN_SERVICE, "core.group.choices", { group: room, choices, choice: "탭으로" }));
  await assert.doesNotReject(asTab(PLAIN_SERVICE, "core.card.badge", { card: member, text: "2/4" }));
  const stored = boxData(room);
  assert.deepEqual([stored.choices, stored.choice], [choices, "탭으로"]);
  assert.deepEqual(await badgeOf(member), { text: "2/4", tone: "acc" });
  // Every other surface stays refused: another tab of the plugin, the service of another plugin, and a service of another window.
  for (const caller of ["tab-aaaaa2", "tab-ccccc1", `service/${WINDOW}/${EDITOR}`, `service/other/${PLAIN}`]) {
    await refuses(asTab(caller, "core.group.choices", { group: room, choices: null }), `group ${room} belongs to tab-aaaaa1; only its owner changes it`);
    await refuses(asTab(caller, "core.card.badge", { card: member, text: null }), `card ${member} belongs to the group ${room} of tab-aaaaa1; only its owner changes it`);
  }
  assert.deepEqual(boxData(room), stored);
  assert.deepEqual(await badgeOf(member), { text: "2/4", tone: "acc" });
  // The press of a person reaches the service that subscribed, as it reaches the owner tab.
  const asked = [];
  const ends = [PLAIN_SERVICE, "tab-aaaaa1", "tab-aaaaa2"].map((surface) => plane.onGroupChoice(surface, (data) => asked.push([surface, data])));
  await run("core.group.choice", { group: room, choice: "펼치기" });
  for (const end of ends) end();
  const data = { group: room, choice: "펼치기" };
  assert.deepEqual(asked, [["tab-aaaaa1", data], [PLAIN_SERVICE, data]]);
});

// contract: layout.group-owner.release
test("a group is released when its owner tab closes or a stored layout does not hold its owner, and keeps its name and leader", { timeout: 5000 }, async () => {
  // The close of the owner tab releases the group: the box keeps name and leader and loses owner, tools, choices and choice.
  const { applied } = await ownedRoom();
  const room = applied.group;
  const { leader } = boxData(room);
  await run("core.tab.close", { tab: "tab-aaaaa1" });
  assert.deepEqual(boxData(room), { name: "Room", leader });
  // A stored layout whose owner is no tab of the layout opens with the group released (owner-absent), and so does a stored layout
  // whose owner tab is of a plugin that the window has not loaded.
  const stored = (owner, plugin) => {
    const state = { root: { box: "grp-aaaaaa", data: { name: "Room", leader: "c", owner, tools: ["fullscreen"], choices: ["a", "b"], choice: "a" },
      inner: { cut: "y", kids: [
        { share: 0.5, node: { card: "c", data: { tabs: [view("tab-ccccc1", PLAIN)], activeId: "tab-ccccc1" } } },
        { share: 0.5, node: { card: "d", data: { tabs: [view("tab-ddddd1", plugin)], activeId: "tab-ddddd1" } } },
      ] } } };
    plane.adopt({ focusedId: "c", named: 0, windowSidebars: {}, sidebars: {}, leader: "grp-aaaaaa", lastCard: 1, state }, "spc-aaaaaa");
    return boxData("grp-aaaaaa");
  };
  assert.deepEqual(stored("tab-ddddd1", PLAIN), { name: "Room", leader: "c", owner: "tab-ddddd1", tools: ["fullscreen"], choices: ["a", "b"], choice: "a" });
  assert.deepEqual(stored("tab-gone01", PLAIN), { name: "Room", leader: "c" });
  assert.deepEqual(stored("tab-ddddd1", "fixture-gone"), { name: "Room", leader: "c" });
  // The close menu of a released group lists the release-group item again.
  const { applied: again } = await ownedRoom();
  assert.equal(plane.groupOwner(again.group), "tab-aaaaa1");
  await run("core.tab.close", { tab: "tab-aaaaa1" });
  assert.equal(plane.groupOwner(again.group), null);
});

/** The badge that core.grid reports on the content card id. */
async function badgeOf(id) {
  const grid = (await registry.handle({ id: 1, method: "status.get", params: { name: "core.grid" } })).result;
  return grid.cards.find((card) => card.id === id).badge;
}

// contract: layout.card-badge.owner
test("the owner puts a badge on a member card, core.grid reports it, and only the owner may", { timeout: 5000 }, async () => {
  const { applied } = await ownedRoom();
  const [member] = applied.cards.map(({ card }) => card);
  assert.equal(await badgeOf(member), null);
  await asTab("tab-aaaaa1", "core.card.badge", { card: member, text: " 2/4 " });
  assert.deepEqual(await badgeOf(member), { text: "2/4", tone: "acc" });
  await asTab("tab-aaaaa1", "core.card.badge", { card: member, text: "확인 필요", tone: "warn" });
  assert.deepEqual(await badgeOf(member), { text: "확인 필요", tone: "warn" });
  // The refusals of owned groups, in their order (docs/spec/groups.md#owned-groups); none changes the badge.
  for (const [caller, params, error] of [
    ["tab-aaaaa1", { card: "card-zzz", text: "x" }, "no card card-zzz"],
    ["tab-aaaaa1", { card: "a", text: "x" }, "card a is in no owned group"],
    ["tab-aaaaa2", { card: member, text: "x" }, `card ${member} belongs to the group ${applied.group} of tab-aaaaa1; only its owner changes it`],
    ["tab-aaaaa1", { card: member, text: "   " }, "badge text must be 1 to 12 characters"],
    ["tab-aaaaa1", { card: member, text: "1234567890123" }, "badge text must be 1 to 12 characters"],
    ["tab-aaaaa1", { card: member, text: 3 }, "badge text must be 1 to 12 characters"],
    ["tab-aaaaa1", { card: member, text: "x", tone: "blue" }, "badge tone must be ok, warn, err, acc or neutral"],
  ]) {
    await refuses(asTab(caller, "core.card.badge", params), error);
    assert.deepEqual(await badgeOf(member), { text: "확인 필요", tone: "warn" }, error);
  }
  // The head draws the badge at its end, after the tabs and before the tools.
  const head = plane.currentGrid() && document.querySelector(`.card[data-card-id="${member}"] .chrome`);
  const badge = head.querySelector(".chrome__badge");
  assert.equal(badge?.textContent, "확인 필요");
  assert.ok(badge.compareDocumentPosition(head.querySelector(".chrome__acts")) & 4, "the badge stands before the tools");
  // null removes it, and the release of the group drops a badge that stands.
  await asTab("tab-aaaaa1", "core.card.badge", { card: member, text: null });
  assert.equal(await badgeOf(member), null);
  await asTab("tab-aaaaa1", "core.card.badge", { card: member, text: "1/3" });
  await run("core.tab.close", { tab: "tab-aaaaa1" });
  assert.equal(await badgeOf(member), null);
});

/** The texts of the segments of the header of the group card id and the text of the pressed one, or null when the header draws none. */
function headerChoices(id) {
  const head = document.querySelector(`.group[data-group-card="${id}"] > .group__head`);
  const box = head.querySelector(':scope > [data-expose="core.group.choices"]');
  if (box === null) return null;
  assert.ok(box.compareDocumentPosition(head.querySelector(":scope > .chrome__acts")) & 4, "the choices stand before the head buttons");
  const segments = [...box.querySelectorAll('[data-expose="core.group.choice"]')];
  return { texts: segments.map((el) => el.textContent), pressed: segments.find((el) => el.getAttribute("aria-checked") === "true")?.textContent ?? null };
}

// contract: layout.group-choice.owner
test("the owner offers the choices of its group in the header, a press asks the owner, and only the owner stores them", { timeout: 5000 }, async () => {
  const { applied } = await ownedRoom();
  const room = applied.group;
  const leader = boxData(room).leader;
  const choices = ["탭으로", "펼치기", "레이어로"];
  await assert.doesNotReject(asTab("tab-aaaaa1", "core.group.choices", { group: room, choices, choice: "탭으로" }));
  const stored = { name: "Room", leader, owner: "tab-aaaaa1", choices, choice: "탭으로" };
  assert.deepEqual(boxData(room), stored);
  assert.deepEqual(headerChoices(room), { texts: choices, pressed: "탭으로" });
  // The refusals of owned groups, in their order (docs/spec/groups.md#owned-groups); none changes the stored choices.
  const choicesRefusal = "choices must be two or more different names of 1 to 40 characters";
  for (const [caller, params, error] of [
    ["tab-aaaaa1", { group: "a", choices, choice: "탭으로" }, "card a is not a group"],
    ["tab-aaaaa2", { group: room, choices, choice: "탭으로" }, `group ${room} belongs to tab-aaaaa1; only its owner changes it`],
    ["tab-aaaaa1", { group: room, choices: ["a"], choice: "a" }, choicesRefusal],
    ["tab-aaaaa1", { group: room, choices: ["a", "a"], choice: "a" }, choicesRefusal],
    ["tab-aaaaa1", { group: room, choices: ["a", " b"], choice: "a" }, choicesRefusal],
    ["tab-aaaaa1", { group: room, choices: "a", choice: "a" }, choicesRefusal],
    ["tab-aaaaa1", { group: room, choices, choice: "x" }, 'choice "x" is not one of the choices'],
    ["tab-aaaaa1", { group: room, choices: null, choice: "x" }, 'choice "x" is not one of the choices'],
  ]) {
    await refuses(asTab(caller, "core.group.choices", params), error);
    assert.deepEqual(boxData(room), stored, error);
  }
  // A press asks the owner and stores nothing: the owner view that subscribed to group-choice receives it.
  const asked = [];
  await run("core.group.choice", { group: room, choice: "펼치기" });
  assert.deepEqual(asked, [], "a view that does not subscribe receives nothing");
  const off = plane.onGroupChoice("tab-aaaaa1", (data) => asked.push(data));
  const segment = (text) => [...document.querySelectorAll(`.group[data-group-card="${room}"] [data-expose="core.group.choice"]`)].find((el) => el.textContent === text);
  segment("펼치기").click();
  await new Promise((resolve) => setTimeout(resolve, 0));
  assert.deepEqual(asked, [{ group: room, choice: "펼치기" }]);
  assert.deepEqual(boxData(room), stored);
  // A press on the pressed segment sends nothing, and the owner stores the arrangement that it made.
  await run("core.group.choice", { group: room, choice: "탭으로" });
  assert.deepEqual(asked, [{ group: room, choice: "펼치기" }]);
  await asTab("tab-aaaaa1", "core.group.choices", { group: room, choices, choice: "펼치기" });
  assert.deepEqual(headerChoices(room), { texts: choices, pressed: "펼치기" });
  for (const [params, error] of [
    [{ group: "a", choice: "탭으로" }, "card a is not a group"],
    [{ group: room, choice: "x" }, 'choice "x" is not one of the choices'],
  ]) await refuses(run("core.group.choice", params), error);
  // null removes the choices, and the header draws none.
  await asTab("tab-aaaaa1", "core.group.choices", { group: room, choices: null });
  assert.deepEqual(boxData(room), { name: "Room", leader, owner: "tab-aaaaa1" });
  assert.equal(headerChoices(room), null);
  await refuses(run("core.group.choice", { group: room, choice: "탭으로" }), `group ${room} offers no choices`);
  // The release of the group removes the owner with the choices.
  await asTab("tab-aaaaa1", "core.group.choices", { group: room, choices, choice: "탭으로" });
  await run("core.tab.close", { tab: "tab-aaaaa1" });
  assert.equal(headerChoices(room), null);
  await refuses(asTab("tab-aaaaa2", "core.group.choices", { group: room, choices, choice: "탭으로" }), `group ${room} has no owner`);
  await refuses(run("core.group.choice", { group: room, choice: "탭으로" }), `group ${room} has no owner`);
  off();
  assert.deepEqual(asked, [{ group: room, choice: "펼치기" }]);
});

// contract: layout.group-choice.fold
test("the header fit of an owned group counts its choices with the elements that lead the name", { timeout: 5000 }, async () => {
  const room = (await ownedRoom()).applied.group;
  await asTab("tab-aaaaa1", "core.group.choices", { group: room, choices: ["탭으로", "펼치기", "레이어로"], choice: "탭으로" });
  const head = document.querySelector(`.group[data-group-card="${room}"] > .group__head`);
  // JSDOM has no layout engine: the header is 400 wide, its name 40, its tool row 200 and its choices 150. The name and the tool row fit
  // in one row, and the choices, the head gap after them and the tool row do not fit beside the name.
  const rect = (width) => () => ({ x: 0, y: 0, width, height: 24, top: 0, left: 0, right: width, bottom: 24 });
  Object.defineProperty(head, "clientWidth", { value: 400, configurable: true });
  head.querySelector(".group__name").getBoundingClientRect = rect(40);
  head.querySelector(":scope > .chrome__acts").getBoundingClientRect = rect(200);
  head.querySelector(':scope > [data-expose="core.group.choices"]').getBoundingClientRect = rect(150);
  plane.settle();
  assert.deepEqual([head.dataset.fit, head.dataset.tools], ["one", "menu"], "the header keeps its head buttons in one row beside its choices");
  // Without the choices the same header holds its name and its head buttons in one row.
  await asTab("tab-aaaaa1", "core.group.choices", { group: room, choices: null });
  plane.settle();
  assert.deepEqual([head.dataset.fit, head.dataset.tools], ["strip", "bar"], "the header without choices folds its head buttons");
});

// contract: layout.group-choice.fold
test("the owned header fit covers every width from the choices and the head buttons up to the bound of the contract", { timeout: 5000 }, async () => {
  const room = (await ownedRoom()).applied.group;
  await asTab("tab-aaaaa1", "core.group.choices", { group: room, choices: ["탭으로", "펼치기", "레이어로"], choice: "탭으로" });
  const head = document.querySelector(`.group[data-group-card="${room}"] > .group__head`);
  // host-contract.md:2557 (layout.group-choice.fold) promises the fold only for a header that holds the name and the head buttons in one
  // row but not the choices beside them. The overlap is checked by the layout of the page, which JSDOM has none of, so the sweep checks the
  // fold stages at each width while the header is at least as wide as the choices with the head gap that leads the name, the head gap
  // before ⋯, the ⋯ button and the two paddings, as the fit counts them (docs/spec/groups.md#owned-groups); below that the loop stops.
  const choices = 150, name = 40, tools = 200;
  const gap = parseFloat(CHROME["card-head-gap"]), more = parseFloat(CHROME["card-button"]), pad = parseFloat(CHROME["card-head-pad"]);
  const bound = choices + 2 * gap + more + 2 * pad;
  const rect = (width) => () => ({ x: 0, y: 0, width, height: 24, top: 0, left: 0, right: width, bottom: 24 });
  const stages = new Set();
  for (let width = 1400; width >= 300; width -= 10) {
    Object.defineProperty(head, "clientWidth", { value: width, configurable: true });
    head.querySelector(".group__name").getBoundingClientRect = rect(name);
    head.querySelector(":scope > .chrome__acts").getBoundingClientRect = rect(tools);
    head.querySelector(':scope > [data-expose="core.group.choices"]').getBoundingClientRect = rect(choices);
    plane.settle();
    if (width < bound) break;
    assert.ok(["strip", "one", "ham"].includes(head.dataset.fit), `at ${width} the fit is ${head.dataset.fit}`);
    assert.ok(["bar", "menu", "all"].includes(head.dataset.tools), `at ${width} the tools are ${head.dataset.tools}`);
    stages.add(head.dataset.tools);
  }
  assert.ok(stages.has("bar") && (stages.has("menu") || stages.has("all")), `the widths reach the stages ${[...stages]}`);
});

/** The group card that holds the content card that shows the tab id, as core.grid reports it, or null in the root level. */
async function parentOfTab(id) {
  const grid = (await registry.handle({ id: 1, method: "status.get", params: { name: "core.grid" } })).result;
  return grid.cards.find((card) => card.tabs.some((tab) => tab.tab === id)).parent;
}

/** The first tab of the tree of a plan answer when that tree is one card, or null for a split or no tree. */
const oneCardFirst = (tree) => (tree && !tree.direction && tree.tabs ? tree.tabs[0].tab : null);

// contract: layout.apply.owned-one-card
test("an owned group holds one card, a group of the person keeps two or more", { timeout: 5000 }, async () => {
  const room = (await ownedRoom()).applied.group;
  const one = { group: room, tree: { tabs: [{ tab: "tab-aaaaa2" }] } };
  const plan = await asTab("tab-aaaaa1", "core.layout.plan", one);
  assert.equal(plan.feasible, true, plan.reason);
  const applied = await asTab("tab-aaaaa1", "core.layout.apply", one);
  assert.equal(oneCardFirst(applied.tree), "tab-aaaaa2", JSON.stringify(applied.tree));
  const after = plane.currentGrid().toJSON();
  assert.equal(boxData(room).owner, "tab-aaaaa1");
  assert.equal(await parentOfTab("tab-aaaaa2"), room);
  const grid = (await registry.handle({ id: 1, method: "status.get", params: { name: "core.grid" } })).result;
  assert.deepEqual(grid.cards.filter((card) => card.parent === room).length, 1, "the group holds one card");
  await asTab("tab-aaaaa1", "core.layout.apply", one);
  assert.deepEqual(plane.currentGrid().toJSON(), after, "a repeat changed the layout");
  // The release of the owner replaces the group of one member with its member.
  await run("core.tab.close", { tab: "tab-aaaaa1" });
  assert.equal(boxData(room), undefined);
  assert.equal(await parentOfTab("tab-aaaaa2"), null);
  // A group of the person refuses a tree of one card.
  arrange({ cut: "x", kids: [
    { share: 0.3, node: { card: "a", tabs: [view("tab-aaaaa1", PLAIN)] } },
    { share: 0.7, node: { card: "b", tabs: [view("tab-aaaaa2", PLAIN)] } },
  ] }, "a");
  const before = plane.currentGrid().toJSON();
  await refuses(asTab("tab-aaaaa1", "core.layout.apply", { group: { name: "Room", card: "b" }, tree: { tabs: [{ tab: "tab-aaaaa2" }] } }),
    "a group of the tree holds at least two cards");
  assert.deepEqual(plane.currentGrid().toJSON(), before);
});

// contract: layout.apply.owned-one-card.new-owner
test("owner true on a group of the person takes a tree of one card and records the owner", { timeout: 5000 }, async () => {
  arrange({ cut: "x", kids: [
    { share: 0.3, node: { card: "a", tabs: [view("tab-aaaaa1", PLAIN)] } },
    { share: 0.7, node: { card: "b", tabs: [view("tab-aaaaa2", PLAIN)] } },
  ] }, "a");
  const made = await asTab("tab-aaaaa1", "core.layout.apply", { group: { name: "Room", card: "b" },
    tree: { direction: "column", children: [{ tabs: [{ tab: "tab-aaaaa2" }] }, ...terminals(1)] } });
  const room = made.group;
  assert.equal(boxData(room).owner, undefined);
  const one = { group: room, tree: { tabs: [{ tab: "tab-aaaaa2" }] } };
  // Without owner the group stays a group of the person, which keeps two or more.
  const before = plane.currentGrid().toJSON();
  await refuses(asTab("tab-aaaaa1", "core.layout.apply", one), "a group of the tree holds at least two cards");
  assert.deepEqual(plane.currentGrid().toJSON(), before);
  // The plan with owner is feasible and records nothing.
  const plan = await asTab("tab-aaaaa1", "core.layout.plan", { ...one, owner: true });
  assert.equal(plan.feasible, true, plan.reason);
  assert.deepEqual(plane.currentGrid().toJSON(), before);
  // The apply records the owner before the group of one member is judged, so the group card stays around its one card.
  const applied = await asTab("tab-aaaaa1", "core.layout.apply", { ...one, owner: true });
  assert.equal(applied.group, room);
  assert.equal(oneCardFirst(applied.tree), "tab-aaaaa2", JSON.stringify(applied.tree));
  assert.deepEqual(applied.cards.length, 1);
  assert.deepEqual(boxData(room), { name: "Room", leader: boxData(room).leader, owner: "tab-aaaaa1" });
  assert.equal(await parentOfTab("tab-aaaaa2"), room);
});

// contract: layout.apply.owned-one-card.new-group
test("owner true makes a new group card of one card in the place of the card", { timeout: 5000 }, async () => {
  arrange({ cut: "x", kids: [
    { share: 0.3, node: { card: "a", tabs: [view("tab-aaaaa1", PLAIN)] } },
    { share: 0.7, node: { card: "b", tabs: [view("tab-aaaaa2", PLAIN)] } },
  ] }, "a");
  const one = { group: { name: "Room", card: "b" }, tree: { tabs: [{ tab: "tab-aaaaa2" }] } };
  const before = plane.currentGrid().toJSON();
  await refuses(asTab("tab-aaaaa1", "core.layout.apply", one), "a group of the tree holds at least two cards");
  assert.deepEqual(plane.currentGrid().toJSON(), before);
  const plan = await asTab("tab-aaaaa1", "core.layout.plan", { ...one, owner: true });
  assert.equal(plan.feasible, true, plan.reason);
  assert.deepEqual(plane.currentGrid().toJSON(), before);
  const applied = await asTab("tab-aaaaa1", "core.layout.apply", { ...one, owner: true });
  const room = applied.group;
  assert.equal(typeof room, "string");
  assert.equal(oneCardFirst(applied.tree), "tab-aaaaa2", JSON.stringify(applied.tree));
  assert.deepEqual(boxData(room), { name: "Room", leader: boxData(room).leader, owner: "tab-aaaaa1" });
  assert.equal(await parentOfTab("tab-aaaaa2"), room);
  const grid = (await registry.handle({ id: 1, method: "status.get", params: { name: "core.grid" } })).result;
  assert.equal(grid.cards.filter((card) => card.parent === room).length, 1, "the group holds one card");
  // A repeat with the group card changes nothing.
  const after = plane.currentGrid().toJSON();
  await asTab("tab-aaaaa1", "core.layout.apply", { group: room, tree: applied.tree, owner: true });
  assert.deepEqual(plane.currentGrid().toJSON(), after, "a repeat changed the layout");
});

/** The stored node of the root of the grid as docs/spec/cases/group-apply.json states it: each card and box by its id, each share rounded. */
const appliedNode = (node) => {
  if (node.cut) return { cut: node.cut, kids: node.kids.map((kid) => ({ share: Math.round(kid.share * 1e4) / 1e4, node: appliedNode(kid.node) })) };
  if (node.box) return { box: node.box, inner: appliedNode(node.inner) };
  return node.card;
};

// contract: layout.apply.group-by-the-library, group-apply.every-case
test("an apply with group stores the tree of the shared cases, built with the operations of the layout library", { timeout: 10000 }, async () => {
  const { cases } = JSON.parse(readFileSync(new URL("../../../docs/spec/cases/group-apply.json", import.meta.url), "utf8"));
  const TABS = { t1: "tab-aaaaa1", t2: "tab-aaaaa2", t3: "tab-aaaaa3" };
  const entry = (node) => {
    if (node.direction) return { ...node, children: node.children.map(entry) };
    if (node.group) return { ...node, tree: entry(node.tree) };
    const { tabs, ...rest } = node;
    return { ...rest, tabs: tabs.map((tab) => (tab.new ? { plugin: SESSION } : { tab: TABS[tab.tab] })) };
  };
  const settings = await import("../settings.js");
  for (const kase of cases) {
    // A case with windowSidebars shows the window sidebars of those sides with the set of the fixture, as a person who turned them on.
    const sides = kase.windowSidebars ?? [];
    settings.beginSettings({ common: sides.length === 0 ? {} : { left: sides.includes("left"), right: sides.includes("right"),
      links: sides.map((place) => ({ place, plugin: null, set: SIDEBAR_SET })) }, projects: [] }, null);
    arrange({ cut: "x", kids: [
      { share: 0.3, node: { card: "a", tabs: [view("tab-aaaaa1", PLAIN)] } },
      { share: 0.7, node: { card: "b", tabs: [view("tab-aaaaa2", PLAIN), view("tab-aaaaa3", PLAIN)] } },
    ] }, "a");
    let group;
    for (const [index, step] of kase.steps.entries()) {
      const request = { ...step.apply, group: step.apply.group === "$group" ? group : step.apply.group, tree: entry(step.apply.tree) };
      ({ group } = await run("core.layout.apply", request));
      assert.deepEqual(appliedNode(plane.currentGrid().toJSON().root), step.stored, `${kase.name}: step ${index + 1}`);
    }
  }
  // The later tests show no window sidebar.
  settings.beginSettings({ common: {}, projects: [] }, null);
});

// contract: layout.group-owner.release-one-card
test("a stored owned group of one card opens as its member when its owner is absent", { timeout: 5000 }, async () => {
  const stored = (owner) => {
    const state = { root: { cut: "x", kids: [
      { share: 0.5, node: { card: "c", data: { tabs: [view("tab-ccccc1", PLAIN)], activeId: "tab-ccccc1" } } },
      { share: 0.5, node: { box: "grp-aaaaaa", data: { name: "Room", leader: "d", owner },
        inner: { card: "d", data: { tabs: [view("tab-ddddd1", PLAIN)], activeId: "tab-ddddd1" } } } },
    ] } };
    plane.adopt({ focusedId: "c", named: 0, windowSidebars: {}, sidebars: {}, leader: "c", lastCard: 1, state }, "spc-aaaaaa");
    return boxData("grp-aaaaaa");
  };
  assert.deepEqual(stored("tab-ccccc1"), { name: "Room", leader: "d", owner: "tab-ccccc1" });
  assert.equal(stored("tab-gone01"), undefined);
  assert.equal(await parentOfTab("tab-ddddd1"), null);
});

/** The left sidebar of the card main as core.grid reports it. */
async function leftSidebar() {
  const grid = (await registry.handle({ id: 1, method: "status.get", params: { name: "core.grid" } })).result;
  return grid.cards.find((card) => card.id === "main").sidebars.left;
}

/** The sides of the card main as core.grid reports them. */
async function mainSides() {
  const grid = (await registry.handle({ id: 1, method: "status.get", params: { name: "core.grid" } })).result;
  return grid.cards.find((card) => card.id === "main").sidebars;
}

/** The stored sides of the card main. */
const storedSides = () => plane.currentGrid().card("main").data.sidebars;

// contract: layout.card-sidebar.set
test("core.card.sidebar.set shows a side with a set, off and inherit take it away, and an unknown set is refused", { timeout: 5000 }, async () => {
  single([view("tab-aaaaa1", PLAIN)]);
  await run("core.card.sidebar.set", { card: "main", side: "left", set: SIDEBAR_SET });
  const left = (await mainSides()).left;
  assert.deepEqual([left.set, left.size, left.collapsed, left.requestedCollapsed], [SIDEBAR_SET, 190, false, false]);
  assert.equal(storedSides().left.set, SIDEBAR_SET);
  await run("core.card.sidebar.set", { card: "main", side: "left", set: "off" });
  assert.equal((await mainSides()).left, undefined);
  assert.equal(storedSides().left.set, "off");
  await run("core.card.sidebar.set", { card: "main", side: "left", set: "inherit" });
  assert.equal((await mainSides()).left, undefined);
  assert.equal(storedSides().left.set, undefined);
  const stored = plane.storedLayoutText();
  await refuses(run("core.card.sidebar.set", { card: "main", side: "left", set: "gone" }), "unknown sidebar set gone");
  assert.equal(plane.storedLayoutText(), stored);
});

// contract: layout.card-sidebar.toggle
test("core.card.sidebar.toggle folds an open side and opens a folded one and keeps its size", { timeout: 5000 }, async () => {
  single([view("tab-aaaaa1", PLAIN)]);
  await run("core.card.sidebar.set", { card: "main", side: "left", set: SIDEBAR_SET });
  for (const folded of [true, false]) {
    await run("core.card.sidebar.toggle", { card: "main", side: "left" });
    const left = (await mainSides()).left;
    assert.deepEqual([left.collapsed, left.requestedCollapsed, left.size], [folded, folded, 190], `folded ${folded}`);
    assert.equal(storedSides().left.collapsed, folded);
  }
  const stored = plane.storedLayoutText();
  await refuses(run("core.card.sidebar.toggle", { card: "main", side: "right" }), "card main has no right sidebar");
  assert.equal(plane.storedLayoutText(), stored);
});

// contract: layout.card-sidebar.size
test("core.card.sidebar.size stores the size with an open choice and refuses a size outside the bounds", { timeout: 5000 }, async () => {
  single([view("tab-aaaaa1", PLAIN)]);
  await run("core.card.sidebar.set", { card: "main", side: "left", set: SIDEBAR_SET });
  await run("core.card.sidebar.toggle", { card: "main", side: "left" });
  await run("core.card.sidebar.size", { card: "main", side: "left", size: 240 });
  const left = (await mainSides()).left;
  assert.deepEqual([left.size, left.collapsed], [240, false]);
  assert.deepEqual([storedSides().left.size, storedSides().left.collapsed], [240, false]);
  const stored = plane.storedLayoutText();
  await refuses(run("core.card.sidebar.size", { card: "main", side: "left", size: 20 }), "sidebar size must be 120 to 480 points");
  assert.equal(plane.storedLayoutText(), stored);
});

// contract: layout.card-sidebar.show
test("core.card.sidebar.show sets the requested fold of a side and changes nothing when it already holds", { timeout: 5000 }, async () => {
  single([view("tab-aaaaa1", PLAIN)]);
  await run("core.card.sidebar.set", { card: "main", side: "left", set: SIDEBAR_SET });
  assert.equal((await leftSidebar()).requestedCollapsed, false);
  for (const shown of [false, true]) {
    await run("core.card.sidebar.show", { card: "main", side: "left", shown });
    assert.equal((await leftSidebar()).requestedCollapsed, !shown, `shown ${shown}`);
    // The same state again changes neither the stored layout nor the state.
    const stored = plane.storedLayoutText();
    await run("core.card.sidebar.show", { card: "main", side: "left", shown });
    assert.equal(plane.storedLayoutText(), stored, `a repeated shown ${shown} changed the stored layout`);
    assert.equal((await leftSidebar()).requestedCollapsed, !shown, `a repeated shown ${shown}`);
  }
  const stored = plane.storedLayoutText();
  await refuses(run("core.card.sidebar.show", { card: "main", side: "right", shown: true }), "card main has no right sidebar");
  await refuses(run("core.card.sidebar.show", { card: "main", side: "left", shown: "yes" }), "shown must be true or false");
  assert.equal(plane.storedLayoutText(), stored, "a refused show changed the stored layout");
});

// contract: layout.card-sidebar.sides-keep-their-order
test("the sides of a card keep the order top, bottom, left, right whatever order they were shown in", { timeout: 5000 }, async () => {
  single([view("tab-aaaaa1", PLAIN)]);
  for (const side of ["left", "right", "bottom", "top"]) await run("core.card.sidebar.set", { card: "main", side, set: SIDEBAR_SET });
  const order = ["top", "bottom", "left", "right"];
  const grips = [...document.querySelectorAll('[data-expose="core.card.sidebar.grip"]')].map((grip) => grip.dataset.sideOf);
  assert.deepEqual(grips, order, "the grips in document order");
  assert.deepEqual((await drawnSidebars()).map(({ sidebar }) => sidebar), order.map((side) => `main:${side}`), "core.sidebars");
});

// contract: layout.window-sidebar.reading-order
test("the window sidebars stand in the reading order of their places, which sidebarOrder lays out", { timeout: 5000 }, async () => {
  const settings = await import("../settings.js");
  const sides = ["right", "left", "bottom", "top"];
  settings.beginSettings({ common: { left: true, right: true, top: true, bottom: true, sidebarOrder: sides,
    links: sides.map((place) => ({ place, plugin: null, set: SIDEBAR_SET })) }, projects: [] }, null);
  try {
    single([view("tab-aaaaa1", PLAIN)]);
    // right and left span the plane, and bottom and top stand between them: the reading order by top, then left, of the places.
    const order = ["left", "top", "right", "bottom"];
    const heads = [...document.querySelectorAll('[data-expose="core.sidebar.head"]')].map((head) => head.closest("[data-card-id]")?.dataset.cardId);
    assert.deepEqual(heads, order, "the heads in document order");
    const reported = (await drawnSidebars()).filter(({ placement }) => placement === "window").map(({ sidebar }) => sidebar);
    assert.deepEqual(reported, order, "core.sidebars");
  } finally {
    // The later tests show no window sidebar.
    settings.beginSettings({ common: {}, projects: [] }, null);
  }
});

/** The drawn sidebars as core.sidebars reports them. */
async function drawnSidebars() {
  return (await registry.handle({ id: 1, method: "status.get", params: { name: "core.sidebars" } })).result;
}

/** The members of a reported sidebar that every host reports alike: no rectangle and no mount progress of a section view. */
const reportedSidebar = ({ rect, sections, ...sidebar }) => ({ ...sidebar,
  sections: sections.map(({ id, name, surfaceId, surface, height }) => ({ id, name, surfaceId, surface, height })) });

// contract: sidebars.card-sidebar.reports-its-sections
test("core.sidebars reports the side of a card with its set and its sections", { timeout: 10000 }, async () => {
  single([view("tab-aaaaa1", PLAIN)]);
  await run("core.card.sidebar.set", { card: "main", side: "left", set: "fixture-list" });
  const section = (id, name, height) => ({ id, name, surfaceId: `spc-aaaaaa/main:left/${id}`, surface: "tab-aaaaa1", height });
  const left = {
    sidebar: "main:left", set: "fixture-list", layout: "list", orientation: "vertical",
    tab: null, card: "main", surface: "tab-aaaaa1", placement: "card", plugin: null, side: null,
    sections: [section(SECTIONS[0], "표시", "fill"), section(SECTIONS[1], "메모", 80)],
  };
  assert.deepEqual((await drawnSidebars()).map(reportedSidebar), [left]);
  await run("core.card.sidebar.toggle", { card: "main", side: "left" });
  assert.deepEqual((await drawnSidebars()).map(reportedSidebar), [left], "a folded side is reported");
  await run("core.card.sidebar.set", { card: "main", side: "left", set: "off" });
  assert.deepEqual(await drawnSidebars(), []);
});

// contract: sidebars.section-select.keeps-the-tab-of-the-sidebar
test("core.sidebar.section.select shows one section of a tabs set and the space keeps it", { timeout: 5000 }, async () => {
  single([view("tab-aaaaa1", PLAIN)]);
  await run("core.card.sidebar.set", { card: "main", side: "left", set: "fixture-tabs" });
  assert.equal((await drawnSidebars())[0].tab, SECTIONS[0]);
  await run("core.sidebar.section.select", { sidebar: "main:left", section: SECTIONS[1] });
  assert.equal((await drawnSidebars())[0].tab, SECTIONS[1]);
  assert.deepEqual(plane.capture().sidebars["main:left"], { tab: SECTIONS[1] });
  const kept = JSON.stringify(plane.capture());
  await refuses(run("core.sidebar.section.select", { sidebar: "main:right", section: SECTIONS[0] }), "no sidebar main:right is drawn");
  await refuses(run("core.sidebar.section.select", { sidebar: "main:left", section: "fixture-parts.gone" }),
    "sidebar main:left has no section fixture-parts.gone");
  assert.equal(JSON.stringify(plane.capture()), kept, "a refused select changed the space");
  await run("core.card.sidebar.set", { card: "main", side: "left", set: "fixture-list" });
  const listed = JSON.stringify(plane.capture());
  await refuses(run("core.sidebar.section.select", { sidebar: "main:left", section: SECTIONS[1] }),
    "sidebar main:left does not use the tabs layout");
  assert.equal(JSON.stringify(plane.capture()), listed, "a refused select changed the space");
});

// contract: layout.apply.weights
test("a weight of a child of a split gives it that share of the split, and core.layout.balance makes the split even again", { timeout: 5000 }, async () => {
  const near = (actual, expected, what) => assert.ok(Math.abs(actual - expected) < 1e-6, `${what}: ${actual}, not ${expected}`);
  const weighed = (node, weight) => (weight === undefined ? node : { ...node, weight });
  const room = (weights = []) => ({ group: { name: "Room", card: "main" }, tree: { direction: "row", children: [
    weighed({ tabs: [{ tab: "tab-aaaaa1" }] }, weights[0]), weighed({ tabs: [{ plugin: SESSION }] }, weights[1]),
  ] } });
  single([view("tab-aaaaa1", PLAIN)]);
  const even = await run("core.layout.plan", room());
  const [roomWidth, workWidth] = even.cards.map(({ frame }) => frame.width);
  near(roomWidth, workWidth, "the even row");
  // The room card of the clubhouse is 660 points wide in its group card: the weights 660 and the rest of the row give it 660 points.
  const shared = roomWidth + workWidth;
  const request = room([660, shared - 660]);
  const plan = await run("core.layout.plan", request);
  assert.deepEqual([plan.feasible, plan.reason], [true, null]);
  near(plan.cards[0].frame.width, 660, "the planned room card");
  near(plan.cards[1].frame.width, shared - 660, "the planned work card");
  // The tree of the plan keeps the weights, so the apply of that tree builds the same row.
  assert.deepEqual(plan.tree.children.map(({ weight }) => weight), [660, shared - 660]);
  const applied = await twice("core.layout.apply", request);
  assert.deepEqual(applied.cards.map(({ frame }) => frame), plan.cards.map(({ frame }) => frame));
  near(frameOf(applied.cards[0].card).width, 660, "the drawn room card");
  // core.layout.balance gives every child of every cut an equal share, so it resets the weights.
  await run("core.layout.balance", {});
  near(frameOf(applied.cards[0].card).width, roomWidth, "the balanced room card");
  near(frameOf(applied.cards[1].card).width, workWidth, "the balanced work card");
  // Without group, the weights divide a split of the plane in the same way.
  single([view("tab-aaaaa1", PLAIN)]);
  const whole = await twice("core.layout.apply", { tree: { direction: "row", children: [
    { tabs: [{ tab: "tab-aaaaa1" }], weight: 2 }, { tabs: [{ plugin: SESSION }], weight: 1 },
  ] } });
  const [two, one] = whole.cards.map(({ frame }) => frame.width);
  near(two, 2 * one, "a row of the weights 2 and 1");
  // A card below the minimum states the plane that its weights need: a card of the weight w of the weights W is drawn at w / W of
  // what the row shares, so the plane at which it meets the minimum is the plane less W / w times what it lacks.
  single([view("tab-aaaaa1", PLAIN)]);
  const narrow = await run("core.layout.plan", room([1, 1000]));
  assert.equal(narrow.feasible, false);
  assert.match(narrow.reason, /^card 1 of the tree would be \d+ × \d+ points, below the minimum/);
  const lacking = narrow.cards[0].frame.width - narrow.minimum.width;
  assert.equal(narrow.needed.width, Math.ceil(Math.round((narrow.plane.width - 1001 * lacking) * 1e6) / 1e6));
  // A weight that is no number above 0 is a reason of the plan, and the apply fails with it and changes nothing.
  const before = layout();
  for (const weight of [0, -1, "2", null]) {
    const refused = await run("core.layout.plan", room([weight, 1]));
    assert.deepEqual([refused.feasible, refused.reason], [false, "tree.children[0].weight must be a finite number above 0"]);
    await refuses(run("core.layout.apply", room([weight, 1])), "tree.children[0].weight must be a finite number above 0");
  }
  assert.deepEqual(layout(), before);
});

// contract: exposure.keyboard.closing-the-focused-card-clears-the-ring
test("closing the focused card clears the ring, and closing another card or tab keeps it", { timeout: 5000 }, async () => {
  const three = () => arrange({ cut: "x", kids: [
    { share: 1 / 3, node: { card: "a", tabs: [view("tab-aaaaaa", PLAIN)] } },
    { share: 1 / 3, node: { card: "b", tabs: [view("tab-aaaaa2", PLAIN), view("tab-aaaaa3", PLAIN)] } },
    { share: 1 / 3, node: { card: "c", tabs: [view("tab-aaaaa4", PLAIN)] } },
  ] }, "b");
  // Another card and its tab: the ring stays on b.
  three();
  await run("core.card.close", { card: "c" });
  assert.equal(plane.focused(), "b", "closing another card moved the ring");
  await run("core.layout.close", { tab: "tab-aaaaaa" });
  assert.equal(plane.focused(), "b", "closing the last tab of another card moved the ring");
  // A tab of the focused card while the card stays: the ring stays and the card shows its remaining tab.
  await run("core.layout.close", { tab: "tab-aaaaa3" });
  assert.equal(plane.focused(), "b", "closing a tab of the focused card moved the ring");
  // The focused card by core.card.close: no card holds the ring.
  three();
  await run("core.card.close", { card: "b" });
  assert.equal(plane.focused(), null, "closing the focused card moved the ring to another card");
  await refuses(run("core.layout.close", { tab: "current" }), "card current names no card: window main has no focused card");
  // The focused card by the close of its last tab.
  three();
  await run("core.layout.close", { tab: "tab-aaaaa3" });
  await run("core.layout.close", { tab: "tab-aaaaa2" });
  assert.equal(plane.focused(), null, "closing the last tab of the focused card moved the ring to another card");
});

// The role status of a tab reads the surface of its request (docs/spec/agent-roles.md#tab-role-state). An observation of it without a
// surface is refused before it subscribes, an observation with a surface reads that surface, and a refused observation leaves no
// watcher that stops the later core watchers.
test("an observation of core.tab.role reads its surface, and a refused one leaves the other core watches delivered", { timeout: 5000 }, async () => {
  assert.throws(() => registry.observe("core.tab.role", undefined, () => {}), { message: "status.watch for core.tab.role requires a surface" });
  assert.throws(() => registry.observe("core.tab.role", "tab-aaaaa1", () => {}), { message: "projects.roleOf: the projects are not initialised" });
  const screens = [];
  const stop = registry.observe("core.screen", undefined, (value) => screens.push(value.screen));
  await new Promise((resolve) => setTimeout(resolve, 0));
  const before = screens.length;
  document.body.dataset.screen = "role-observation-probe";
  coreChanged();
  await new Promise((resolve) => setTimeout(resolve, 0));
  stop();
  assert.deepEqual(screens.slice(before), ["role-observation-probe"], "a change of core.screen was not delivered after the refused observations");
});

// Repeated splits of the last card toward right keep the cards of the row equal, so a row of n cards made by splits has n equal widths
// (docs/spec/groups.md#rule-of-sizes, F957).
test("repeated splits of the last card toward right keep the cards of the row equal", { timeout: 5000 }, () => {
  arrange({ card: "a", tabs: [view("tab-aaaaa1", PLAIN)] }, "a");
  let last = "a";
  for (let n = 0; n < 3; n++) last = plane.splitCard(last, "right", SESSION).card;
  const widths = cardIds(layout().root).map((id) => cardNode(layout().root, id).frame.width);
  assert.equal(widths.length, 4);
  const widest = Math.max(...widths), narrowest = Math.min(...widths);
  assert.ok(widest - narrowest <= 1, `the cards of the row have widths ${JSON.stringify(widths)}, want equal`);
});

// The view call tab.params replaces the params of the tab of the view: the layout, core.grid and the saved layout hold them, core.layout.open
// matches them, and the refusals are those of the open of a tab (docs/spec/plugins.md#pluginjson).
// contract: tab-params.replaces-the-params-of-the-tab
test("the params that the view of a tab replaces are held by the layout, matched by core.layout.open and checked as an open checks them", { timeout: 5000 }, async () => {
  single([view("tab-aaaaa1", SESSION, { name: "a" }), view("tab-aaaaa2", PLAIN)]);
  plane.replaceTabParams("tab-aaaaa1", { name: "b" });
  assert.deepEqual(layout().root.tabs.map(({ tab, params }) => ({ tab, params })),
    [{ tab: "tab-aaaaa1", params: { name: "b" } }, { tab: "tab-aaaaa2", params: null }]);
  assert.deepEqual(JSON.parse(plane.storedLayoutText()).state.root.data.tabs[0].params, { name: "b" });
  assert.deepEqual(await run("core.layout.open", { card: "main", plugin: SESSION, params: { name: "b" } }), { card: "main", tab: "tab-aaaaa1" });
  assert.equal(layout().root.tabs.length, 2, "the open of the replaced params added a tab");
  assert.throws(() => plane.replaceTabParams("tab-aaaaa1", { name: 5 }), { message: `params do not match ${SESSION} surface.params` });
  assert.throws(() => plane.replaceTabParams("tab-aaaaa1", { other: "x" }), { message: `params do not match ${SESSION} surface.params: unknown parameter other` });
  assert.throws(() => plane.replaceTabParams("tab-aaaaa2", { name: "x" }), { message: `plugin ${PLAIN} declares no tab params` });
  assert.throws(() => plane.replaceTabParams("tab-zzzzz9", null), { message: `tab tab-zzzzz9 is not in the layout of window ${WINDOW}` });
  plane.replaceTabParams("tab-aaaaa1", null);
  assert.equal(layout().root.tabs[0].params, null, "null removes the params");
  assert.equal(Object.hasOwn(JSON.parse(plane.storedLayoutText()).state.root.data.tabs[0], "params"), false);
});

// core.grid.size gives the named card its size on the axis in the stored layout; the other cards of its row or column keep theirs, a card
// below two cards side by side takes it as any card, and an unknown card and a size below zero fail and change nothing
// (docs/spec/cases/grid-size.json, docs/spec/example-model.md#card-tools).
// contract: grid.size.sizes-the-card-itself
test("each shared grid size step sizes the card itself and keeps the sizes of the other cards", { timeout: 5000 }, async () => {
  const cases = JSON.parse(readFileSync(new URL("../../../docs/spec/cases/grid-size.json", import.meta.url), "utf8"));
  // Each card of the case tree holds one tab whose id repeats the card id.
  const withTabs = (node) => node.cut !== undefined
    ? { ...node, kids: node.kids.map((kid) => ({ ...kid, node: withTabs(kid.node) })) }
    : { card: node.card, tabs: [view(`tab-${node.card.repeat(6)}`, PLAIN)] };
  arrange(withTabs(cases.root), "a");
  const sizes = () => {
    const found = {};
    const visit = (node) => {
      if (node.cut !== undefined) for (const kid of node.kids) visit(kid.node);
      else found[node.card] = { width: node.width ?? null, height: node.height ?? null };
    };
    visit(JSON.parse(plane.storedLayoutText()).state.root);
    return found;
  };
  for (const step of cases.steps) {
    if (step.error === null) await run("core.grid.size", step.params);
    else await refuses(run("core.grid.size", step.params), step.error);
    assert.deepEqual(sizes(), step.sizes, step.name);
  }
});
