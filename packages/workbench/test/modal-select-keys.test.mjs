// A key on a select box of a native modal copy reaches the box of the main card (F1987-7.07, docs/spec/native-modals.md): the copy runs no
// listener, so card.js answers ArrowDown, ArrowUp and, with the list open, Enter, Space and Escape as (key of the box, "key:<key>"), and the
// debug view hands that key to the same box of its card, whose generated select moves, chooses or closes.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";

const dom = new JSDOM('<body></body>', { url: "https://example.test/" });
globalThis.window = dom.window;
globalThis.document = dom.window.document;

const { onAnswer, MODAL_KEY } = await import("../card.js");

const copy = (expanded) => {
  const root = document.createElement("div");
  root.dataset.nativeModal = "dialog";
  root.innerHTML = `<button type="button" role="combobox" aria-expanded="${expanded}" data-key="state-with"></button>`;
  document.body.append(root);
  return root;
};
const press = (el, key) => {
  const event = new dom.window.KeyboardEvent("keydown", { key, bubbles: true, cancelable: true });
  el.dispatchEvent(event);
  return event;
};

test("arrows on a closed select box of the copy answer the key of the box with the key, and prevent their default", () => {
  const root = copy(false);
  try {
    const answers = [];
    onAnswer(root, (key, value) => answers.push([key, value]));
    const box = root.firstElementChild;
    assert.equal(press(box, "ArrowDown").defaultPrevented, true);
    press(box, "ArrowUp");
    // A closed list has nothing to choose or close: Enter and Space press the button, Escape belongs to the dialog.
    press(box, "Enter");
    press(box, "Escape");
    assert.deepEqual(answers, [["state-with", `${MODAL_KEY}ArrowDown`], ["state-with", `${MODAL_KEY}ArrowUp`]]);
  } finally {
    root.remove();
  }
});

test("Enter, Space and Escape on an open select box of the copy answer their key", () => {
  const root = copy(true);
  try {
    const answers = [];
    onAnswer(root, (key, value) => answers.push([key, value]));
    const box = root.firstElementChild;
    for (const key of ["Enter", " ", "Escape"]) assert.equal(press(box, key).defaultPrevented, true, key);
    assert.deepEqual(answers.map(([, value]) => value), ["Enter", " ", "Escape"].map((key) => `${MODAL_KEY}${key}`));
  } finally {
    root.remove();
  }
});

test("the debug view hands a key answer to the box of its card as a key event, and a press answer stays a click", () => {
  const view = readFileSync(new URL("../debug-ui.js", import.meta.url), "utf8");
  assert.match(view, /val\.startsWith\(MODAL_KEY\)/);
  assert.match(view, /pressed\.dispatchEvent\(new KeyboardEvent\("keydown"/);
  assert.match(view, /pressed\.click\(\);/);
});
