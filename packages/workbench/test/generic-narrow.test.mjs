// The generic kinds at a narrow width (docs/spec/spec-renderer.md#generic-kinds, F2150): a TextArea of rows shows its whole hint, wrapped
// at its width, and fits its height to it as it fits its draft. JSDOM has no layout, so the field reports the height of the content
// that it holds: the height of one line of each 10 characters of its value, as a field 100 points wide wraps them. This test spawns
// nothing.
import assert from "node:assert/strict";
import test from "node:test";
import { JSDOM } from "jsdom";
import { genericTextAreaElement } from "../components-generic.js";

const LINE = 20;

/** A document whose fields of lines report the height of their value wrapped 10 characters a line, and whose frames run at once. */
function laidOut() {
  const { window } = new JSDOM("<main></main>");
  const observed = [];
  window.ResizeObserver = class {
    constructor(fit) { this.fit = fit; }
    observe(el) { observed.push(() => this.fit([{ contentRect: { width: el.width ?? 100 } }])); }
    disconnect() {}
  };
  window.requestAnimationFrame = (run) => run();
  Object.defineProperty(window.HTMLTextAreaElement.prototype, "scrollHeight", {
    get() { return Math.max(1, Math.ceil(this.value.length / 10)) * LINE; },
  });
  return { document: window.document, resize: () => observed.forEach((each) => each()) };
}

test("a TextArea of rows fits its height to its whole hint while its draft is empty, and to its draft once it holds one", () => {
  const { document, resize } = laidOut();
  const hint = "Message… (Enter to send, @name to mention, @all for everyone)";
  const field = genericTextAreaElement(document, { name: "room.input", hint, rows: 2, maxRows: 8 });
  document.querySelector("main").append(field);
  resize();
  assert.equal(field.placeholder, hint);
  assert.equal(field.style.minHeight, `${Math.ceil(hint.length / 10) * LINE}px`, "the field holds every line of its wrapped hint");
  assert.equal(field.value, "", "the measure leaves the draft empty");
  field.value = "hi";
  field.dispatchEvent(new document.defaultView.Event("input"));
  assert.equal(field.style.minHeight, `${LINE}px`, "a draft takes the place of the hint");
});
