// The frame of a modal (docs/spec/plugins.md#presentations): a view whose start value dialog has the name @modal gets, from the view bridge,
// the backdrop, its body as a card below the head, and the head with the title of core.modals, the count of the waiting modals, the open-as-tab control,
// the close control and the row of the other places, each running its core command with the tab of the modal; a view of a tab gets no frame.
import assert from "node:assert/strict";
import test from "node:test";
import { modalStart, openView, turn } from "../testing.js";
import { FRAMES_STYLE } from "../ui-frames-style.js";

const SURFACE = "dialog/main/probe/@modal-1";
const fixtures = (ran, extra = {}) => ({
  declarations: { status: [], commands: [], element: [] },
  contributions: [],
  statuses: {
    "core.modals": [
      { tab: SURFACE, plugin: "probe", params: { url: "https://example.com/" }, title: "로그인", place: { card: "card-1", side: "right", neighbour: true }, opener: "tab-a", shown: true },
      { tab: "dialog/main/probe/@modal-2", plugin: "probe", params: { url: "https://example.com/2" }, title: null, place: { card: "card-1", side: "right", neighbour: true }, opener: "tab-a", shown: false },
    ],
    "core.grid": { cards: [
      { id: "left", fixed: true, tabs: [] },
      { id: "card-1", fixed: false, tabs: [{ tab: "tab-a", title: "zsh", active: true }] },
      { id: "card-2", fixed: false, tabs: [{ tab: "tab-b", title: "editor", label: "README.md", active: true }] },
    ] },
  },
  commands: {
    "core.modal.place": (params) => { ran.push(["core.modal.place", params]); return { card: "card-2", tab: "tab-new" }; },
    "core.modal.close": (params) => { ran.push(["core.modal.close", params]); return { closed: true }; },
  },
  ...extra,
});

const frameOf = (view) => view.window.document.querySelector("sok-modal-frame");
// A press runs its command in a later task of the window, so the wait takes that task.
const task = (view) => new Promise((resolve) => view.window.setTimeout(resolve, 0));
const press = async (view, el) => {
  el.dispatchEvent(new view.window.MouseEvent("click", { bubbles: true }));
  await turn();
  await task(view);
  await view.settled();
};

test("a modal view draws the head of the modal from core.modals and core.grid above its card", { timeout: 5000 }, async () => {
  const ran = [];
  const view = await openView("probe", { start: modalStart("probe", { url: "https://example.com/" }, { opener: "tab-a" }), host: fixtures(ran) });
  // The page of a view creates the view bridge at its start, which draws the frame of a modal.
  assert.ok(view.bridge);
  await view.settled();
  const frame = frameOf(view);
  assert.ok(frame, "the modal view has no frame");
  const head = frame.shadowRoot;
  assert.equal(head.querySelector(".sok-modal__title").textContent, "로그인");
  assert.equal(head.querySelector(".sok-modal__waiting").textContent, "대기 1");
  const exposed = [...head.querySelectorAll("[data-expose]")].map((el) => el.dataset.expose);
  assert.ok(exposed.includes("core.modal.place") && exposed.includes("core.modal.places") && exposed.includes("core.modal.close"),
    `the head exposes ${exposed.join(", ")}`);
  const options = [...head.querySelectorAll('[data-expose="core.modal.places"]')].map((el) => el.textContent.trim());
  for (const text of ["같은 카드", "오른쪽 분할", "왼쪽 분할", "아래 분할", "위 분할", "카드: README.md"]) {
    assert.ok(options.some((option) => option.includes(text)), `the places lack ${text}: ${options.join(" | ")}`);
  }
  assert.ok(!options.some((option) => option.includes("카드: zsh")), "the places offer the card of the place as another card");
  assert.equal(options.filter((option) => option.startsWith("카드:")).length, 1, `the places offer a sidebar or an unnamed card: ${options.join(" | ")}`);
  // The dim is the rule of the generated modalFrame below, and no inline color of the root; a modal is no plain dialog frame.
  assert.equal(view.window.document.documentElement.style.backgroundColor, "");
  assert.equal(view.window.document.documentElement.classList.contains("sok-dialog"), false);
  // The root is the document of the modal frame (modalFrame of docs/spec/components/frames.json): the window dimmed at scrim-alpha and the
  // body a card below the head, whose top Place sets from the bottom of the head.
  const root = view.window.document.documentElement;
  assert.ok(root.classList.contains("sok-modal"), "the root is not marked as the document of the modal frame");
  assert.match(root.style.getPropertyValue("--sok-modal-top"), /^\d+px$/);
  assert.match(FRAMES_STYLE, /:root\.sok-modal \{\n {2}background: rgb\(0 0 0 \/ var\(--scrim-alpha\)\) !important;/);
  assert.match(FRAMES_STYLE, /:root\.sok-modal body \{[^}]*top: var\(--sok-modal-top, var\(--set-card-top\)\) !important;/);
  await view.close();
});

test("탭으로 열기, a place of the row and 닫기 run their core commands with the tab of the modal", { timeout: 5000 }, async () => {
  const ran = [];
  const view = await openView("probe", { start: modalStart("probe", { url: "https://example.com/" }, { opener: "tab-a" }), host: fixtures(ran) });
  assert.ok(view.bridge);
  await view.settled();
  const head = frameOf(view).shadowRoot;
  const button = (label) => [...head.querySelectorAll("button")].find((el) => el.textContent.trim() === label);
  await press(view, button("탭으로 열기"));
  await press(view, button("아래 분할"));
  await press(view, button("카드: README.md"));
  await press(view, button("닫기"));
  await view.settled();
  assert.deepEqual(ran, [
    ["core.modal.place", { tab: SURFACE }],
    ["core.modal.place", { tab: SURFACE, card: "card-1", side: "bottom" }],
    ["core.modal.place", { tab: SURFACE, card: "card-2" }],
    ["core.modal.close", { tab: SURFACE }],
  ]);
  await view.close();
});

test("the view of a tab gets no frame of a modal", { timeout: 5000 }, async () => {
  const view = await openView("probe", { start: { surface: "tab-a", params: null, origin: { directory: null }, project: null, section: null, dialog: null },
    host: fixtures([]) });
  assert.ok(view.bridge);
  await view.settled();
  assert.equal(frameOf(view), null);
  await view.close();
});

// Every control of the frame is an element of the window (docs/spec/plugins.md#presentations): the view registers core.modal.place,
// core.modal.places and core.modal.close, and an element request of the window that the host forwards acts on the button of the frame.
test("the view of a modal registers the controls of its frame as elements and an element request presses them", { timeout: 5000 }, async () => {
  const ran = [];
  // The host takes the reply of each element request that it forwarded.
  const view = await openView("probe", { start: modalStart("probe", { url: "https://example.com/" }, { opener: "tab-a" }),
    host: fixtures(ran, { native: { exposureReply: () => null } }) });
  assert.ok(view.bridge);
  await view.settled();
  const registered = view.calls.filter(({ command, params }) => command === "runtime.native.call" && params.name === "registered"
    && params.payload.kind === "element").map(({ params }) => params.payload.name);
  for (const name of ["core.modal.place", "core.modal.places", "core.modal.close"]) assert.ok(registered.includes(name), `${name} is not registered: ${registered.join(", ")}`);
  await view.push("exposure-request", { id: 41, surface: SURFACE, method: "element.act", params: { name: "core.modal.places", index: 2, action: "click" } });
  // The element request is answered before its press runs the command that ends the modal and its view.
  await turn();
  await task(view);
  const replyAt = view.calls.findIndex(({ command, params }) => command === "runtime.native.call" && params.name === "exposureReply" && params.payload.id === 41);
  const runAt = view.calls.findIndex(({ command }) => command === "core.modal.place");
  assert.ok(replyAt >= 0 && runAt > replyAt, `the element request was not answered before its command ran: reply ${replyAt}, command ${runAt}`);
  await view.push("exposure-request", { id: 42, surface: SURFACE, method: "element.act", params: { name: "core.modal.close", action: "click" } });
  await turn();
  await task(view);
  await view.settled();
  assert.deepEqual(ran, [["core.modal.place", { tab: SURFACE, card: "card-1", side: "left" }], ["core.modal.close", { tab: SURFACE }]]);
  const replies = view.calls.filter(({ command, params }) => command === "runtime.native.call" && params.name === "exposureReply").map(({ params }) => params.payload);
  assert.deepEqual(replies.filter(({ id }) => id === 41 || id === 42).map(({ id, error }) => ({ id, error: error ?? null })), [{ id: 41, error: null }, { id: 42, error: null }]);
  await view.close();
});

// A press of a control waits until the page took the reply of the element request that pressed it, so the command that ends the modal
// and its view never ends the document before that reply (docs/spec/plugins.md#presentations).
test("an element request that closes the modal is answered before the command ends the view", { timeout: 5000 }, async () => {
  const order = [];
  const view = await openView("probe", { start: modalStart("probe", { url: "https://example.com/" }, { opener: "tab-a" }), host: fixtures([], {
    native: { exposureReply: () => new Promise((resolve) => { setTimeout(() => { order.push("reply taken"); resolve(null); }, 40); }) },
    commands: { "core.modal.close": () => { order.push("core.modal.close"); return { closed: true }; } } }) });
  assert.ok(view.bridge);
  await view.settled();
  await view.push("exposure-request", { id: 51, surface: SURFACE, method: "element.act", params: { name: "core.modal.close", action: "click" } });
  await new Promise((resolve) => { setTimeout(resolve, 120); });
  await view.settled();
  assert.deepEqual(order, ["reply taken", "core.modal.close"]);
  await view.close();
});
