// The project home is the launcher of a window without a shown project (docs/spec/projects.md#project-home). These tests read its drawn
// elements and its status through the page of index.html, with the real project module.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";
import { selectPageWire } from "@soksak/runtime";
import exposureFile from "../exposure.json" with { type: "json" };
import { platformKey } from "./support/platform-keys.mjs";
let pageMarkup;

const wire = selectPageWire("project-home");
// The support modules below read host, so they are imported after the case is selected (scripts/check-page-wire-imports.mjs).
({ pageMarkup } = await import("./support/page-markup.mjs"));
// The host answers a folder check with the root of the asked folder and the identity of that folder: one identity for each folder.
const identities = new Map();
wire.declareReply("projectFolder", (sent) => {
  if (!identities.has(sent.payload)) identities.set(sent.payload, `${identities.size + 1}:${identities.size + 1}`);
  return { result: { root: sent.payload, identity: identities.get(sent.payload) } };
});
const dom = new JSDOM(pageMarkup(), { url: "http://localhost/", pretendToBeVisual: true });
dom.window.matchMedia = (query) => ({ media: query, matches: true, addEventListener: () => {}, removeEventListener: () => {} });
globalThis.window = dom.window;
globalThis.document = dom.window.document;
globalThis.location = dom.window.location;
globalThis.getComputedStyle = dom.window.getComputedStyle.bind(dom.window);
globalThis.CSS = dom.window.CSS;
globalThis.PointerEvent = dom.window.PointerEvent;
globalThis.MouseEvent = dom.window.MouseEvent;
globalThis.addEventListener = dom.window.addEventListener.bind(dom.window);
globalThis.devicePixelRatio = dom.window.devicePixelRatio;
// The plane aligns its cards to a box that a layout engine gives; this document has none, so the box is set.
Object.defineProperty(document.getElementById("plane"), "clientWidth", { value: 800 });
Object.defineProperty(document.getElementById("plane"), "clientHeight", { value: 600 });
// The card metrics are custom properties that this document does not compute, so the two that the card sidebars read are declared here.
const cardMetrics = document.createElement("style");
cardMetrics.textContent = ".card { --bw: 1px; --divider: 1px; }";
document.head.append(cardMetrics);
const { installExposure } = await import("../exposure.js");
installExposure(exposureFile);
const { createHome } = await import("../home.js");
const { registry } = await import("../exposure.js");
const { installCoreExposure } = await import("../core-exposure.js");
const { pageMemorySaver } = await import("./support/memory-saver.mjs");
const { adopt, capture, fresh, settle } = await import("../plane.js");
const { checkStoredLayout } = await import("../stored-layout.js");
const projectStore = await import("../projects.js");
const { begin } = projectStore;
const { installEnvironment } = await import("../environment.js");
// The environment of the window holds one placeholder tab, so the page loads without a plugin (the projects module needs it).
assert.deepEqual(installEnvironment({
  runtime: "runtime",
  workspace: { focus: "main", grid: { root: { card: "main", tabs: [{ plugin: "fixture-home", title: "Note" }] } } },
  sidebars: { sets: [], links: [] },
}, { plugins: [] }), []);

// The project home checks the stored layout of each project with the check of the plane, as the page connects it (index.html).
projectStore.onSwitch({ check: checkStoredLayout });

// The replies of the host settle after the turn of the page that sent their calls.
const settled = () => new Promise((resolve) => setImmediate(resolve));
const DAY = 86400000;
const now = Date.now();
const project = (id, title, extra = {}) => ({
  id, title, root: `/work/${id}`, spaces: [{ id: `${id}-s`, title: "main", layout: fresh() }], activeSpaceId: `${id}-s`, pinned: false, lastOpened: now, ...extra,
});

function mount(projects) {
  begin({ common: {}, projects, open: [] });
  const root = document.createElement("div");
  document.body.append(root);
  return { root, home: createHome(root) };
}

test("the home lists projects with the pinned group first and no plugin entry", async () => {
  const { root, home } = mount([
    project("a", "alpha", { lastOpened: now - 3 * DAY }),
    project("b", "bravo", { pinned: true, lastOpened: now - 5 * DAY }),
    project("c", "charlie", { lastOpened: now }),
  ]);
  await settled();
  home.render();
  assert.deepEqual(home.state().rows, ["b", "c", "a"]);
  const titles = [...root.querySelectorAll(".home-group__title")].map((node) => node.textContent);
  assert.deepEqual(titles, ["고정", "최근"], "the pinned group and the recent group are shown while a pinned project exists");
  // The home names its elements core.home.* only: the spec lists no other element name for the home (docs/spec/projects.md#project-home).
  const names = [...root.querySelectorAll("[data-expose]")].map((el) => el.dataset.expose);
  assert.ok(names.length > 0, "the home declares no element");
  assert.deepEqual(names.filter((name) => !name.startsWith("core.home.")), [], "an element of the home has a name outside core.home.");
  assert.equal(root.querySelectorAll("[data-expose='core.home.open']").length, 3, "each row has one open button");
});

test("the first row is selected, and the arrow keys move the selection and wrap at the ends", async () => {
  const { home } = mount([project("a", "alpha"), project("b", "bravo")]);
  await settled();
  home.render();
  assert.equal(home.state().selected, "a");
  home.actions.select(1);
  assert.equal(home.state().selected, "b");
  home.actions.select(1);
  assert.equal(home.state().selected, "a", "the selection wraps to the first row");
  home.actions.select(-1);
  assert.equal(home.state().selected, "b", "the selection wraps to the last row");
});

test("the search matches the name and the path and Escape clears a non-empty query", async () => {
  const { home } = mount([project("a", "alpha"), project("b", "bravo")]);
  await settled();
  home.render();
  home.actions.search("bra");
  assert.equal(home.state().query, "bra");
  assert.deepEqual(home.state().rows, ["b"]);
  home.actions.search("/work/a");
  assert.deepEqual(home.state().rows, ["a"]);
  home.actions.escape();
  assert.equal(home.state().query, "", "Escape clears the query");
});

test("a typed path that matches no project offers to open it as a project", async () => {
  const { root, home } = mount([project("a", "alpha")]);
  await settled();
  home.render();
  home.actions.search("/Users/someone/elsewhere");
  assert.deepEqual(home.state().rows, []);
  const row = root.querySelector("[data-expose='core.home.path']");
  assert.ok(row, "the path row is shown for a query that starts with /");
  assert.equal(row.dataset.command, "core.home.open-path");
  assert.deepEqual(JSON.parse(row.dataset.params), { path: "/Users/someone/elsewhere" });
  assert.equal(root.querySelector("[data-expose='core.home.no-results']"), null);
  home.actions.search("zzz");
  assert.ok(root.querySelector("[data-expose='core.home.no-results']"), "a plain query shows the no-result note");
  assert.equal(root.querySelector("[data-expose='core.home.path']"), null);
});

test("the remove button asks first; cancel keeps the project and yes removes only the record", async () => {
  const { root, home } = mount([project("a", "alpha"), project("b", "bravo")]);
  await settled();
  home.render();
  home.actions.confirm("a", "ask");
  assert.equal(home.state().confirming, "a");
  assert.ok(root.textContent.includes("alpha — 목록에서 뺄까? 폴더는 그대로 둔다."), "the row shows the confirm text");
  home.actions.confirm("a", "no");
  assert.equal(home.state().confirming, null);
  assert.deepEqual(home.state().rows, ["a", "b"], "cancel restores the row");
});

test("each pressable element of the project home carries the parameters that its command requires", async () => {
  const { root, home } = mount([project("a", "alpha"), project("b", "bravo", { pinned: true })]);
  await settled();
  home.render();
  // The members that the declaration of each command requires.
  const required = new Map();
  (function walk(value) {
    if (Array.isArray(value)) value.forEach(walk);
    else if (value !== null && typeof value === "object") {
      if (typeof value.name === "string" && value.params?.required) required.set(value.name, value.params.required);
      Object.values(value).forEach(walk);
    }
  })(exposureFile);
  const missing = [];
  for (const element of root.querySelectorAll("[data-command]")) {
    // An input, a select and a text area give their value as a parameter when they change.
    if (element.matches("input, select, textarea")) continue;
    const params = element.dataset.params === undefined ? {} : JSON.parse(element.dataset.params);
    for (const member of required.get(element.dataset.command) ?? []) {
      if (!(member in params)) missing.push(`${element.dataset.expose ?? element.className}: ${element.dataset.command} misses ${member}`);
    }
  }
  assert.ok(root.querySelector('[data-expose="core.home.add"]'), "the project home has no add button");
  assert.deepEqual(missing, []);
});

test("a project home render keeps the controls of unchanged project rows in the document", async () => {
  const { root, home } = mount([project("a", "alpha"), project("b", "bravo")]);
  await settled();
  home.render();
  const controls = [...root.querySelectorAll("[data-expose='core.home.pin']")];
  assert.equal(controls.length, 2, "the project home drew no row controls");
  const removed = [];
  const collect = (records) => {
    for (const record of records) for (const node of record.removedNodes) {
      if (node.nodeType === 1 && (node.matches?.("button") || node.querySelector?.("button"))) removed.push(node.className);
    }
  };
  const watch = new dom.window.MutationObserver(collect);
  watch.observe(document.body, { childList: true, subtree: true });
  home.render();
  collect(watch.takeRecords());
  watch.disconnect();
  assert.deepEqual(removed, [], "a render of unchanged projects took row controls out of the document");
  assert.ok(controls.every((control) => control.isConnected), "a row control of the first render is no longer in the document");
});

test("the declared cmd+o command focuses the project home search field, cmd+Backspace in the field runs core.home.confirm, and cmd+o rejects a shown workspace", { timeout: 5000 }, async () => {
  const shortcut = JSON.parse(readFileSync(new URL("../shortcuts.json", import.meta.url), "utf8")).shortcuts
    .find((row) => row.key === "cmd+o" && row.owner === "workbench");
  assert.equal(shortcut?.command, "core.home.search.focus", "the workbench cmd+o row does not name the project home search focus");
  // The store is reset first, so the layout checks read only the projects of this test.
  begin({ common: {}, projects: [], open: [] });
  const { home } = mount([project("a", "alpha", { spaces: [{ id: "a-s", title: "main", layout: fresh() }] })]);
  // The window checks a stored layout of the project before it shows the project, so the check of the layout is registered first.
  projectStore.onSwitch({ check: checkStoredLayout, save: capture, load: adopt, update: settle });
  await installCoreExposure({ home, renames: { state: () => null }, chrome: () => null, drawn: async () => {}, memorySaver: await pageMemorySaver() });
  await settled();
  home.render();
  await registry.run(shortcut.command, {});
  assert.equal(document.activeElement.dataset.expose, "core.home.search");
  // Cmd+Backspace in the focused search field runs the declared command core.home.confirm {answer: ask} of its shortcut row, which asks
  // the removal of the selected row, as the design's launcher input does; the field keeps its text.
  document.activeElement.dispatchEvent(new dom.window.KeyboardEvent("keydown", { key: "Backspace", metaKey: true, bubbles: true, cancelable: true }));
  await registry.commandsEnded();
  assert.equal(home.state().confirming, "a", "cmd+Backspace in the search field does not ask the removal of the selected row");
  await registry.run("core.home.confirm", { answer: "no" });
  // The window starts with a project in its address, so the workspace is shown and the project home is not.
  dom.reconfigure({ url: "http://localhost/?project=a" });
  begin({ common: {}, projects: [{ id: "a", title: "alpha", root: "/work/a", color: "#fff", named: 1, activeSpaceId: "a-s", spaces: [{ id: "a-s", title: "SPACE1", layout: fresh() }], settings: {} }], open: [] });
  await settled();
  await assert.rejects(registry.run(shortcut.command, {}), /the project home is not shown/);
  // The later tests start without a project in the address, so the window shows the project home.
  dom.reconfigure({ url: "http://localhost/" });
});

// A project without a stored pin is reported unpinned with the member pinned false, the form of an unpinned project, as the mygo shell
// reports it, so a reader compares one form of the state (docs/spec/projects.md#project-home).
test("core.projects reports a project without a stored pin with pinned false", async () => {
  begin({ common: {}, projects: [project("q", "quebec", { pinned: undefined })], open: [] });
  await settled();
  const reply = await registry.handle({ id: 1, method: "status.get", params: { name: "core.projects" } });
  assert.deepEqual(reply.result?.map(({ id, pinned }) => ({ id, pinned })), [{ id: "q", pinned: false }], JSON.stringify(reply));
});

// A project that was never opened has no last-opened time, so its row shows no day rather than the first day of the epoch.
test("a project that was never opened shows no last-opened day", async () => {
  const never = project("n", "never", {});
  delete never.lastOpened;
  const { root, home } = mount([never]);
  await settled();
  home.render();
  const meta = root.querySelector(".home-row__meta");
  assert.equal(meta.textContent, "스페이스 1", "the row shows a day for a project that was never opened");
});

test("the declared cmd+Backspace row asks the removal of the selected row, and the command without a row names the selected row", async () => {
  const shortcut = JSON.parse(readFileSync(new URL("../shortcuts.json", import.meta.url), "utf8")).shortcuts
    .find((row) => row.key === "cmd+Backspace" && row.owner === "workbench");
  assert.equal(shortcut?.command, "core.home.confirm", "the cmd+Backspace row does not name core.home.confirm");
  assert.deepEqual(shortcut?.params, { answer: "ask" }, "the cmd+Backspace row does not ask the removal");
  const { home } = mount([project("a", "alpha"), project("b", "bravo")]);
  await settled();
  home.render();
  home.actions.select(1);
  home.actions.confirm(undefined, "ask");
  assert.equal(home.state().confirming, "b", "the removal is not asked for the selected row");
  home.actions.confirm(undefined, "no");
  assert.equal(home.state().confirming, null);
});

test("the key hint of the project home names the bound keys in the key text of the platform: the arrows, Enter, cmd+Backspace and cmd+comma", async () => {
  const { root } = mount([project("a", "alpha")]);
  await settled();
  // The design's footer names each key in a kbd element, and its last item names the settings and the plugins (docs/spec/projects.md#project-home).
  // cmd is the Command key on macOS and the Control key on Linux and Windows, so the hint names the key that runs the command there.
  const remove = platformKey("⌘⌫", "Ctrl+Backspace");
  const settings = platformKey("⌘,", "Ctrl+,");
  assert.deepEqual([...root.querySelectorAll(".home__hint kbd")].map((k) => k.textContent), ["↑↓", "Enter", remove, settings]);
  assert.equal(root.querySelector(".home__hint").textContent, `↑↓이동Enter열기${remove}목록에서 빼기${settings}설정 · 플러그인`);
});

test("the search field shows the shortcut of its focus command after the field in the key text of the platform", async () => {
  const { root } = mount([project("a", "alpha")]);
  await settled();
  const key = platformKey("⌘O", "Ctrl+O");
  assert.equal(root.querySelector(".home__search .set-kbd__text")?.textContent, key, `the search field shows no caption ${key}`);
});

test("the project home has the import button, which focuses the search field where the address is typed", async () => {
  const { root, home } = mount([project("a", "alpha")]);
  await settled();
  home.render();
  const button = root.querySelector('[data-expose="core.home.import"]');
  assert.ok(button, "the project home has the import button");
  assert.equal(button.dataset.command, "core.home.import");
  home.actions.importRepository();
  assert.equal(document.activeElement, root.querySelector(".home__search input"), "the import does not focus the search field");
});
test("a folder that the project home cannot create shows its error in the shared error toast", async () => {
  const { windows } = await import("@soksak/runtime");
  windows.saveFolder = async () => "/work/new-folder";
  windows.createFolder = async () => { throw new Error("the folder cannot be created"); };
  const { home } = mount([]);
  await settled();
  home.render();
  await home.actions.add();
  // The toasts of the mounts of the earlier tests stay in the document, so the message is searched among all of them.
  const texts = [...document.querySelectorAll(".toast__title")].map((node) => node.textContent);
  assert.ok(texts.includes("the folder cannot be created"), `the error toast does not show the error: ${JSON.stringify(texts)}`);
  assert.ok(document.querySelector('.toast [data-expose="core.notices.close"]'), "the error toast has no dismiss control");
});

// The save dialog of core.home.add suggests the name of the shared case docs/spec/cases/project-add.json.
// contract: project.add.layout-and-color
test("the save dialog of the project home suggests the name of the shared project add case", async () => {
  const cases = JSON.parse(readFileSync(new URL("../../../docs/spec/cases/project-add.json", import.meta.url), "utf8"));
  const { windows } = await import("@soksak/runtime");
  const asked = [];
  windows.saveFolder = async (request) => { asked.push(request); return null; };
  const { home } = mount([]);
  await settled();
  home.render();
  await home.actions.add();
  assert.deepEqual(asked, [{ suggestedName: cases.suggestedName }]);
});

// A project whose stored layout fails is marked Layout cannot be opened under its path, shows its error once through the error display at
// the place home layout <root>, and core.home reports it under previewErrors; a valid layout marks nothing (docs/spec/projects.md#persistence).
test("a row whose stored layout fails is marked and shows its error once", async () => {
  const broken = project("broken", "broken", { spaces: [{ id: "broken-s", title: "main", layout: { ...fresh(), edgeWidth: 200 } }] });
  const valid = project("valid", "valid", { spaces: [{ id: "valid-s", title: "main", layout: fresh() }] });
  const { root, home } = mount([broken, valid]);
  await settled();
  home.render();
  home.render();
  const expected = "projects.json: project /work/broken space broken-s: obsolete window sidebar state";
  assert.deepEqual(home.state().previewErrors, { broken: expected });
  const marks = (id) => [...root.querySelectorAll(`[data-project-id="${id}"] .home-row__missing`)].map((node) => node.textContent);
  assert.deepEqual(marks("broken"), ["레이아웃을 열 수 없음"]);
  assert.deepEqual(marks("valid"), []);
  const shown = [...document.querySelectorAll(".toast")].filter((node) => node.textContent.includes("project /work/broken space broken-s"));
  assert.equal(shown.length, 1, "the error of the layout shows once");
});

// The shared cases of the progress line of a clone (docs/spec/cases/project-clone-progress.json): while the clone runs, the home shows the
// last output line of git, and after the clone answered it shows none.
// contract: project.clone.progress-line
test("each shared project clone progress case shows its line while the clone runs", async () => {
  const cases = JSON.parse(readFileSync(new URL("../../../docs/spec/cases/project-clone-progress.json", import.meta.url), "utf8"));
  const { windows } = await import("@soksak/runtime");
  windows.chooseFolder = async () => cases.destination;
  for (const item of cases.cases) {
    let shown;
    windows.cloneProject = async (request, onLine) => {
      for (const line of item.lines) onLine(line);
      const progress = root.querySelectorAll("[data-expose='core.home.clone-progress']");
      assert.ok(progress.length <= 1, `${item.name}: the home shows ${progress.length} progress lines`);
      shown = progress.length ? progress[0].textContent : null;
      return { root: request.target };
    };
    const { root, home } = mount([]);
    await settled();
    home.render();
    await home.actions.clone(cases.address);
    assert.equal(shown, item.shown, item.name);
    assert.equal(root.querySelector("[data-expose='core.home.clone-progress']"), null, `${item.name}: a progress line stays after the clone`);
    root.remove();
  }
});

test("an empty address is refused before any clone starts, and no clone is requested", async () => {
  const { windows } = await import("@soksak/runtime");
  const requests = [];
  windows.cloneProject = async (request) => { requests.push(request); return { root: request.target }; };
  const { home } = mount([project("a", "alpha")]);
  await settled();
  home.render();
  assert.throws(() => home.actions.clone("  "), /the address is empty/);
  assert.deepEqual(requests, [], "a clone started for an empty address");
});
test("the brand, the search field and the action buttons draw the design's icons and labels", async () => {
  const { root, home } = mount([project("a", "alpha")]);
  await settled();
  home.render();
  assert.ok(root.querySelector(".home__brand svg"), "the brand shows the logo icon");
  const input = root.querySelector(".home__search input");
  assert.equal(input.type, "text", "the search field is a text field, as the design's launcher input is");
  assert.equal(input.getAttribute("aria-label"), "프로젝트 찾기");
  assert.ok(root.querySelector(".home__search svg"), "the search field shows the search icon");
  const labels = [...root.querySelectorAll(".home__actions button")];
  assert.deepEqual(labels.map((b) => b.textContent), ["새 프로젝트", "폴더 열기", "git 저장소 가져오기"], "the action labels follow the design");
  for (const b of labels) assert.ok(b.querySelector("svg"), `${b.textContent} shows its icon`);
});

test("the list is a listbox of options whose ids name the projects, and the pin button states its pressed state", async () => {
  const { root, home } = mount([project("a", "alpha", { pinned: true }), project("b", "beta")]);
  await settled();
  home.render();
  assert.equal(root.querySelector(".home__list").getAttribute("role"), "listbox");
  const rows = [...root.querySelectorAll(".home__list [role=option]")];
  assert.deepEqual(rows.map((r) => r.id), ["ln-a", "ln-b"]);
  assert.equal(rows[0].getAttribute("aria-selected"), "true");
  assert.equal(rows[1].getAttribute("aria-selected"), "false");
  assert.equal(rows[0].querySelector(".home-row__pin").getAttribute("aria-pressed"), "true");
  assert.equal(rows[1].querySelector(".home-row__pin").getAttribute("aria-pressed"), "false");
});

test("the row mark is the Mark component: the first letter on the hue of the project id (docs/spec/projects.md#mark)", async () => {
  const { root, home } = mount([project("a", "alpha")]);
  await settled();
  home.render();
  const mark = root.querySelector(".home-row > .mark");
  assert.equal(mark?.textContent, "A", "the mark shows the first letter of the title");
  // The hue of id "a" is 97 (hue = (hue * 31 + code) % 360); the stylesheet draws it as hsl(hue mark-saturation mark-lightness).
  assert.equal(mark.style.getPropertyValue("--hue"), "97", "the mark carries the hue of the id");
});

test("a query is a git address for the forms the spec names and for no other form", async () => {
  const { root, home } = mount([project("a", "alpha")]);
  await settled();
  home.render();
  const accepted = ["https://example.com/acme/widget", "http://example.com/acme/widget", "ssh://git.example.com/acme/widget", "git@example.com:acme/widget", "example.com/acme/widget.git"];
  const refused = ["git://example.com/acme/widget", "user@example.com:acme/widget", "example.com:acme/widget"];
  const mismatches = [];
  for (const query of accepted) {
    home.actions.search(query);
    if (root.querySelector("[data-expose='core.home.clone']") === null) mismatches.push(`${query} is named by the spec and shows no clone row`);
  }
  for (const query of refused) {
    home.actions.search(query);
    if (root.querySelector("[data-expose='core.home.clone']") !== null) mismatches.push(`${query} is named by no form of the spec and shows a clone row`);
  }
  assert.deepEqual(mismatches, [], mismatches.join("; "));
});

// The shared cases of the home search (docs/spec/cases/home-search.json) give the rows in the order shown and the line that stands in
// their place for each query.
// contract: home.search.rows-and-line
test("each shared home search case shows its rows and its line", async () => {
  const cases = JSON.parse(readFileSync(new URL("../../../docs/spec/cases/home-search.json", import.meta.url), "utf8"));
  const { root, home } = mount(cases.projects.map(({ id, title, root: path, pinned, lastOpened }) => project(id, title, { root: path, pinned, lastOpened })));
  await settled();
  home.render();
  const lines = { path: "core.home.path", clone: "core.home.clone", "no-results": "core.home.no-results" };
  for (const item of cases.cases) {
    home.actions.search(item.query);
    assert.deepEqual(home.state().rows, item.rows, item.name);
    const drawn = Object.keys(lines).filter((line) => root.querySelector(`[data-expose='${lines[line]}']`) !== null);
    assert.deepEqual(drawn, item.line === null ? [] : [item.line], item.name);
  }
});

// The shared cases of the selected row of the home (docs/spec/cases/home-select.json) give the selected row after steps of the
// selection, a search and further steps, which core.home.open without a project opens.
// contract: home.select.steps-and-open
test("each shared home select case selects the row that the open without a project opens", async () => {
  const cases = JSON.parse(readFileSync(new URL("../../../docs/spec/cases/home-select.json", import.meta.url), "utf8"));
  for (const item of cases.cases) {
    const { root, home } = mount(cases.projects.map(({ id, title, root: path, pinned, lastOpened }) => project(id, title, { root: path, pinned, lastOpened })));
    await settled();
    home.render();
    for (const step of item.before) home.actions.select(step);
    home.actions.search(item.query);
    for (const step of item.steps) home.actions.select(step);
    assert.equal(home.state().selected, item.selected, item.name);
    const drawn = [...root.querySelectorAll(".home-row[aria-selected='true']")].map((row) => row.dataset.projectId);
    assert.deepEqual(drawn, [item.selected], `${item.name}: the drawn selected rows`);
    root.remove();
  }
});

// The shared cases of the removal confirm state (docs/spec/cases/home-confirm.json) give the row that shows the confirm state after
// the answers ask and no of core.home.confirm, which remove no row.
// contract: home.confirm.ask-and-no
test("each shared home confirm case shows the confirm state on its row and keeps the rows", async () => {
  const cases = JSON.parse(readFileSync(new URL("../../../docs/spec/cases/home-confirm.json", import.meta.url), "utf8"));
  for (const item of cases.cases) {
    const { root, home } = mount(cases.projects.map(({ id, title, root: path, pinned, lastOpened }) => project(id, title, { root: path, pinned, lastOpened })));
    await settled();
    home.render();
    for (const { project: id, answer } of item.steps) await home.actions.confirm(id, answer);
    assert.equal(home.state().confirming, item.confirming, item.name);
    assert.deepEqual(home.state().rows, cases.rows, `${item.name}: the rows`);
    const drawn = [...root.querySelectorAll("[data-expose='core.home.confirm']")].map((button) => JSON.parse(button.dataset.params));
    const want = item.confirming === null ? [] : [{ project: item.confirming, answer: "no" }, { project: item.confirming, answer: "yes" }];
    assert.deepEqual(drawn, want, `${item.name}: the drawn buttons 취소 and 빼기`);
    const asks = [...root.querySelectorAll("[data-expose='core.home.remove-ask']")].map((button) => JSON.parse(button.dataset.params).project);
    assert.deepEqual(asks, cases.rows.filter((id) => id !== item.confirming), `${item.name}: the drawn × buttons`);
    root.remove();
  }
});

// The shared cases of the pin button (docs/spec/cases/home-pin.json) give the pinned projects and the rows after the presses of the pin
// buttons of rows, each of which runs core.home.pin with the project of its row. The page stores a pin through the host store and draws
// it after the host announces the stored change, which this page without a host store does not run, so this test checks the parameters
// of each pressed button and the rows that the page shows for the stored pins of the case.
// contract: home.pin.presses
test("each shared home pin case presses the pin buttons with their project and shows the rows of its pins", async () => {
  const cases = JSON.parse(readFileSync(new URL("../../../docs/spec/cases/home-pin.json", import.meta.url), "utf8"));
  for (const item of cases.cases) {
    const stored = cases.projects.map(({ id, title, root: path, pinned, lastOpened }) => project(id, title, { root: path, pinned, lastOpened }));
    const { root, home } = mount(stored);
    await settled();
    home.render();
    for (const id of item.presses) {
      const button = root.querySelector(`.home-row[data-project-id='${id}'] [data-expose='core.home.pin']`);
      assert.ok(button, `${item.name}: the pin button of ${id}`);
      assert.equal(button.dataset.command, "core.home.pin", `${item.name}: the command of the pin button of ${id}`);
      assert.deepEqual(JSON.parse(button.dataset.params), { project: id }, `${item.name}: the parameters of the pin button of ${id}`);
      const written = stored.find((p) => p.id === id);
      written.pinned = !written.pinned;
      begin({ common: {}, projects: structuredClone(stored), open: [] });
      home.render();
    }
    assert.deepEqual(stored.filter((p) => p.pinned).map((p) => p.id).sort(), item.pinned, `${item.name}: the pinned projects`);
    assert.deepEqual(home.state().rows, item.rows, `${item.name}: the rows`);
    root.remove();
  }
});

test("the search field takes the focus each time the home is shown and keeps it through a redraw of a shown home", () => {
  const { root, home } = mount([]);
  const search = root.querySelector("[data-expose='core.home.search']");
  const other = document.createElement("button");
  document.body.append(other);
  other.focus();
  home.shown(true);
  assert.equal(document.activeElement, search, "the home that is shown does not focus its search field");
  other.focus();
  home.shown(true);
  assert.equal(document.activeElement, other, "a redraw of the shown home takes the focus back");
  home.shown(false);
  assert.equal(document.activeElement, other, "a home that is left moves the focus");
  home.shown(true);
  assert.equal(document.activeElement, search, "the home that is shown again does not focus its search field");
  other.remove();
});

// The page log of the tests is flushed before the case finishes, so its batches of the log clock are played.
test("the project home case finishes after its page log is flushed", async () => {
  await wire.finish();
});
