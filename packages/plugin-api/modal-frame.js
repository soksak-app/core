// The frame of a modal (docs/spec/plugins.md#presentations). A modal presents the page of a tab of a plugin over the window as a dialog
// surface, so the page of the plugin draws no frame of its own: the view bridge draws it in the document of the view, on every host, when
// the start value dialog has the name @modal. The frame is the backdrop of a dialog on the root, the body of the page as a card inset from
// the edges of the window, and above the card the head of the modal: the title that the view reports, the count of the modals that wait
// after it, the open-as-tab control and the close control, and below it the row of the other places, each bound to its core command and registered as an element of the window. The module imports only modules of this
// package, so the core root serves it to a view.
import { createBinder } from "./binder.js";
import { createUi } from "./ui.js";
import { frameSheetElement, modalHeadElement, modalPlacesCaptionElement, modalPlacesElement, modalTitleElement, modalWaitingElement } from "./ui-frames.js";
import { FRAMES_STYLE, SCRIM_ALPHA } from "./ui-frames-style.js";

/** The name of the start value dialog of a modal, which no declared dialog has. */
export const MODAL_DIALOG = "@modal";

/** Whether the start values of a view are those of a modal. */
export const isModalStart = (start) => start?.dialog?.name === MODAL_DIALOG;

// The sides of the place of a modal, in the order of the select, with their texts.
const SIDES = [["right", "오른쪽 분할"], ["left", "왼쪽 분할"], ["bottom", "아래 분할"], ["top", "위 분할"]];

// The margin of the card from the edges of the window, and the gap below the head.
const FRAME_STYLE = `
html { background: rgba(0, 0, 0, var(--sok-scrim-alpha)) !important; }
body {
  position: fixed !important; box-sizing: border-box !important; margin: 0 !important; width: auto !important; height: auto !important;
  top: var(--sok-modal-top, 72px) !important; left: var(--sok-modal-side) !important; right: var(--sok-modal-side) !important;
  bottom: var(--sok-modal-bottom) !important; overflow: hidden !important; transform: translateZ(0);
  background: var(--bg, Canvas); border: 1px solid var(--edge, rgba(128, 128, 128, 0.4)); border-top: 0; border-radius: 0 0 10px 10px;
}
:root { --sok-modal-side: max(16px, 5vw); --sok-modal-bottom: max(16px, 5vh); --sok-modal-head-top: max(16px, 5vh); --sok-scrim-alpha: ${SCRIM_ALPHA}; }
sok-modal-frame {
  position: fixed; display: block; z-index: 2147483647; top: var(--sok-modal-head-top); left: var(--sok-modal-side);
  right: var(--sok-modal-side);
}
`;

// The host of the head takes no inherited style of the page of the view; the parts of the head draw from the generated rules of frames.css
// (docs/spec/components/frames.json), which the kit carries as FRAMES_STYLE.
const HEAD_STYLE = `
:host { all: initial; display: block; }
`;

/**
 * The value of a place in the select of the places: same for the card of the place, side:<side> for a side of that card, card:<id> for
 * another card. Returns the params {card, side?} of core.modal.place.
 */
function placeOf(value, home) {
  if (value === "same") return { card: home };
  if (value.startsWith("side:")) return { card: home, side: value.slice("side:".length) };
  if (value.startsWith("card:")) return { card: value.slice("card:".length) };
  throw new Error(`modal place ${value} is not same, side:<side> or card:<id>`);
}

/** The text of a card in the select: the title of its active tab, or its id. */
function cardText(card) {
  // default: a card without an active tab, or a tab without a title, is named by the card id.
  const active = card.tabs?.find((tab) => tab.active) ?? null;
  // default: an active tab without a label or title is named by the card id, so every card of the select has a text.
  return `카드: ${active?.label ?? active?.title ?? card.id}`;
}

/**
 * Draws the frame of the modal of the view in its document and keeps it current with core.modals and core.grid. bridge is the view bridge
 * (createViewBridge); report receives the error of a refused press. Returns a function that removes the frame.
 */
export function installModalFrame(bridge, { window: win = globalThis.window, report, expose, repliesTaken = () => Promise.resolve() }) {
  if (typeof report !== "function") throw new TypeError("installModalFrame requires the report function");
  if (typeof expose?.element !== "function") throw new TypeError("installModalFrame requires the core exposure of the view document");
  const start = win.sokSurface;
  if (!isModalStart(start)) throw new Error(`view ${start?.surface} is no modal`);
  const doc = win.document;
  const id = start.surface;
  const style = frameSheetElement(doc);
  style.textContent = FRAME_STYLE;
  // default: a document without a head takes the style at the start of its root element.
  (doc.head ?? doc.documentElement).prepend(style);
  const frame = doc.createElement("sok-modal-frame");
  doc.documentElement.append(frame);
  const shadow = frame.attachShadow({ mode: "open" });
  const own = frameSheetElement(doc);
  own.textContent = `${HEAD_STYLE}\n${FRAMES_STYLE}`;
  shadow.append(own);
  const head = modalHeadElement(doc);
  shadow.append(head);

  let modal = null;
  let cards = [];
  // The place of a pick of the select is decoded here, so the select sends one value and the command receives {tab, card, side?}.
  // A press runs its command in a later task and after the page took every reply of an element request: the command ends the modal and
  // its view, so an element request that pressed the button is answered first; a press of the person waits the same task.
  const binder = createBinder((name, params) => {
    // default: a binding of a button without params runs its command with the tab of the modal only.
    const { place, ...rest } = params ?? {};
    const sent = place === undefined ? rest : { ...rest, ...placeOf(place, modal.place.card) };
    // timer after a press: the command runs in a later task, after the page took every reply of the element request that pressed
    // the button, and no event marks that later task.
    return new Promise((resolve) => win.setTimeout(resolve, 0)).then(repliesTaken).then(() => bridge.runtime.command(name, sent));
  }, {
    check(name) {
      if (name !== "core.modal.place" && name !== "core.modal.close") throw new Error(`command ${name} is not a command of the modal frame`);
    },
  });
  const ui = createUi({ root: shadow, binder, report });

  // The top of the card follows the bottom of the head, so a head that wraps keeps the card below it.
  const placeCard = () => {
    const bottom = frame.getBoundingClientRect().bottom;
    doc.documentElement.style.setProperty("--sok-modal-top", `${Math.ceil(bottom)}px`);
  };
  const render = () => {
    head.replaceChildren();
    shadow.querySelector(".sok-modal__places")?.remove();
    // default: a view that reported no title is named by its plugin.
    head.append(modalTitleElement(doc, { text: modal?.title ?? modal?.plugin ?? "" }));
    if (modal === null) {
      placeCard();
      return;
    }
    const waiting = modal.waiting;
    if (waiting > 0) head.append(modalWaitingElement(doc, { text: `대기 ${waiting}` }));
    head.append(ui.Button({ label: "탭으로 열기", variant: "primary", size: "sm", command: "core.modal.place", params: { tab: id },
      expose: "core.modal.place" }));
    head.append(ui.Button({ label: "닫기", variant: "ghost", size: "sm", command: "core.modal.close", params: { tab: id },
      expose: "core.modal.close" }));
    // The other places stand in a row below the head and not in a list that opens, because the document of the page lies above the
    // elements of the view and would cover a list over the card.
    const row = modalPlacesElement(doc);
    row.append(modalPlacesCaptionElement(doc, { text: "다른 곳에 열기" }));
    // A card of a fixed width is the place of a window sidebar and holds no tab of a plugin.
    const others = cards.filter((card) => card.fixed !== true && card.id !== modal.place.card).map((card) => [`card:${card.id}`, cardText(card)]);
    for (const [value, text] of [["same", "같은 카드"], ...SIDES.map(([side, label]) => [`side:${side}`, label]), ...others]) {
      row.append(ui.Button({ label: text, variant: "ghost", size: "sm", command: "core.modal.place", params: { tab: id, place: value },
        expose: "core.modal.places" }));
    }
    shadow.append(row);
    placeCard();
    return;
  };

  // Each control of the frame is an element of the window, as every operable element of core is: the core exposure of the view answers
  // the element requests that the main page forwards for these names with the buttons that the frame draws now.
  for (const name of ["core.modal.place", "core.modal.places", "core.modal.close"]) {
    expose.element(name, () => [...shadow.querySelectorAll(`[data-expose="${name}"]`)]).catch(report);
  }
  const stops = [];
  stops.push(bridge.runtime.status.watch("core.modals", (value) => {
    // default: a window without modals reports none, and this view then shows its last state until the page removes it.
    const list = Array.isArray(value) ? value : [];
    // default: a modal that core.modals no longer lists has no entry, and the frame keeps its last state.
    const entry = list.find((item) => item.tab === id) ?? null;
    modal = entry === null ? null : { ...entry, waiting: list.filter((item) => !item.shown).length };
    render();
  }));
  stops.push(bridge.runtime.status.watch("core.grid", (value) => {
    // default: a window without a grid has no card to offer.
    cards = Array.isArray(value?.cards) ? value.cards : [];
    render();
  }));
  render();
  const resize = () => placeCard();
  win.addEventListener("resize", resize);
  return () => {
    for (const stop of stops) Promise.resolve(stop).then((fn) => (typeof fn === "function" ? fn() : undefined));
    win.removeEventListener("resize", resize);
    frame.remove();
    style.remove();
    doc.documentElement.style.removeProperty("--sok-modal-top");
  };
}
