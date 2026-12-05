// The frame of a modal (docs/spec/plugins.md#presentations): a view whose start value dialog has the name @modal gets, from the view bridge,
// the backdrop, its body as a card below the head, and the head with the title of core.modals, the count of the waiting modals, 탭으로 열기,
// 닫기 and the row of the other places, each running its core command with the tab of the modal; a view of a tab gets no frame.
import assert from "node:assert/strict";
import test from "node:test";
import { modalStart, openView, turn } from "../testing.js";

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
const press = async (view, el) => {
  el.dispatchEvent(new view.window.MouseEvent("click", { bubbles: true }));
  await turn();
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
  assert.equal(head.querySelector(".title").textContent, "로그인");
  assert.equal(head.querySelector(".waiting").textContent, "대기 1");
  const exposed = [...head.querySelectorAll("[data-expose]")].map((el) => el.dataset.expose);
  assert.ok(exposed.includes("core.modal.place") && exposed.includes("core.modal.places") && exposed.includes("core.modal.close"),
    `the head exposes ${exposed.join(", ")}`);
  const options = [...head.querySelectorAll('[data-expose="core.modal.places"]')].map((el) => el.textContent.trim());
  for (const text of ["같은 카드", "오른쪽 분할", "왼쪽 분할", "아래 분할", "위 분할", "카드: README.md"]) {
    assert.ok(options.some((option) => option.includes(text)), `the places lack ${text}: ${options.join(" | ")}`);
  }
  assert.ok(!options.some((option) => option.includes("카드: zsh")), "the places offer the card of the place as another card");
  assert.equal(options.filter((option) => option.startsWith("카드:")).length, 1, `the places offer a sidebar or an unnamed card: ${options.join(" | ")}`);
  assert.equal(view.window.document.documentElement.style.backgroundColor, "rgba(0, 0, 0, 0.5)");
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
