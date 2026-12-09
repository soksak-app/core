// The states of an item of a window snapshot (docs/spec/exposure.md#window-snapshot) by the shared cases of
// docs/spec/cases/snapshot-item-states.json: the page draws each element of a case with its tag and its aria states, and the item of
// the main document in the answer of exposure.snapshot carries level, checked and expanded as the element states them.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";

const dom = new JSDOM("<body></body>", { url: "https://example.test/" });
globalThis.window = dom.window;
globalThis.document = dom.window.document;
const { createRegistry } = await import("../exposure.js");
const { cases } = JSON.parse(readFileSync(new URL("../../../docs/spec/cases/snapshot-item-states.json", import.meta.url), "utf8"));

/** The element of a case: a heading of its level, a paragraph, or a button, with the role and the aria states that the case gives. */
function drawn({ role, level, checked, expanded }) {
  const element = document.createElement(role === "heading" ? `h${level}` : role === "paragraph" ? "p" : "button");
  if (role === "radio") element.setAttribute("role", "radio");
  if (checked !== undefined) element.setAttribute("aria-checked", String(checked));
  if (expanded !== undefined) element.setAttribute("aria-expanded", String(expanded));
  element.dataset.expose = "core.fixture.state";
  element.getBoundingClientRect = () => ({ left: 1, top: 2, width: 3, height: 4, right: 4, bottom: 6 });
  return element;
}

// contract: snapshot.item-states-by-the-shared-cases
test("the item of each case carries the level, the checked state and the expanded state of its element, and no other state", async () => {
  assert.ok(cases.length > 0, "snapshot-item-states.json has no case");
  for (const { name, element, item } of cases) {
    document.body.replaceChildren(drawn(element));
    document.body.firstChild.textContent = name;
    const made = createRegistry({});
    made.configure({ snapshotParts: () => ({ layout: null, plugins: [], surfaces: [] }) });
    made.declare("core", { status: [], commands: [], element: [{ name: "core.fixture.state", description: "States.", many: true }] });
    made.element("core.fixture.state");
    const { result } = await made.handle({ id: 1, method: "exposure.snapshot", params: {} });
    const [got] = result.groups[0].element.find((entry) => entry.name === "core.fixture.state").items;
    assert.equal(got.role, element.role, name);
    const states = Object.fromEntries(["level", "checked", "expanded"].filter((key) => Object.hasOwn(got, key)).map((key) => [key, got[key]]));
    assert.deepEqual(states, item, name);
  }
});
