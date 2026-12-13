// The page replay of the shared cases of the events of a spec surface (docs/spec/cases/spec-events.json, F2190): a press reads the drafts
// that its params name at the press, the drawn tree holds none of them, and a select gives its value under its valueName.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { SpecSurface } from "../spec-surface.js";

const { cases, refusals, fields } = JSON.parse(readFileSync(new URL("../../../docs/spec/cases/spec-events.json", import.meta.url), "utf8"));

const eventsOf = (nodes) => nodes.flatMap((node) => [node.events, ...eventsOf(node.children)]);

for (const each of cases) {
  test(`spec event: ${each.name}`, () => {
    const surface = new SpecSurface("probe", "tab-1", each.spec);
    const errors = [];
    surface.offer("ui.state", { surface: "tab-1", revision: 1, state: each.state, lists: {} }, (_reply, error) => { if (error) errors.push(error.message); });
    surface.frame();
    assert.deepEqual(errors, []);
    for (const { name, item, value } of each.drafts) surface.setDraft(name, item, value);
    const held = JSON.stringify(eventsOf(surface.tree()));
    for (const { value } of each.drafts) assert.ok(!held.includes(value), `the tree holds the draft ${value}`);
    const { name, item, event, value } = each.event;
    const call = surface.press(name, item, event, value);
    assert.deepEqual({ command: call.command, params: call.params }, each.call);
  });
}

for (const each of refusals) {
  test(`spec event refusal: ${each.name}`, () => {
    assert.throws(() => new SpecSurface("probe", "tab-1", each.spec), { message: each.error });
  });
}

for (const each of fields) {
  test(`spec field: ${each.name}`, () => {
    const surface = new SpecSurface("probe", "tab-1", each.spec);
    const { expose } = each.spec;
    let revision = 0;
    each.steps.forEach((step, i) => {
      if (step.state !== undefined) {
        surface.offer("ui.state", { surface: "tab-1", revision: ++revision, state: step.state, lists: {} }, () => {});
        surface.frame();
      }
      if (step.type !== undefined) surface.setDraft(expose, "", step.type);
      if (step.commit !== undefined) {
        const call = surface.commit(expose, "", step.commit);
        assert.deepEqual(call?.params ?? null, step.call, `step ${i}`);
        if (call !== null && step.commit === "enter") surface.committed(expose, "");
      }
      assert.equal(surface.tree()[0].draft, step.text, `step ${i}`);
    });
  });
}
