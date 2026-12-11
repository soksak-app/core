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

// A Row of wrap breaks its children into lines, and a Select of shrink gives way to the room of its line, its chosen text ending with an
// ellipsis, while a Badge and a Button keep their width (F2150.2): the head of the room keeps its stop button and its summary whole at
// 168 points. The page draws the flags as the classes of the generated rules of app.css, which jsdom does not lay out.
test("a Row of wrap and a Select of shrink draw the generated rules that wrap the row and let the select give way", async () => {
  const { readFileSync } = await import("node:fs");
  const { generatedSpecKinds } = await import("../spec-kinds.js");
  const { document } = new JSDOM("<main></main>").window;
  const kinds = generatedSpecKinds();
  const node = (kind, props) => ({ kind, props, expose: "", item: "", events: {}, children: [], context: [] });
  const row = kinds.Row(document, node("Row", { wrap: true }), [], {});
  const ctx = { report: () => {}, select: () => {} };
  const select = kinds.Select(document, { ...node("Select", { options: [{ value: "a", label: "processing" }], now: "a", shrink: true }), expose: "room.group" }, [], ctx);
  assert.ok(row.classList.contains("spec-row--wrap"), "the row of wrap draws its modifier");
  assert.ok(select.classList.contains("spec-select-w--shrink"), "the select of shrink draws its modifier");
  const css = readFileSync(new URL("../app.css", import.meta.url), "utf8");
  assert.match(css, /\.spec-row\.spec-row--wrap\{[^}]*flex-wrap:wrap/);
  assert.match(css, /\.spec-select-w\.spec-select-w--shrink\{[^}]*min-width:0/);
  assert.match(css, /\.spec-badge\{[^}]*flex:none/);
});
