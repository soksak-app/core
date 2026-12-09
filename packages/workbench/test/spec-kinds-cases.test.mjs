// The page replay of the shared cases of the generic kinds (docs/spec/cases/spec-kinds.json): the page renderer resolves each spec to
// the drawn tree of its case, an elapsed text gives the label of its case at each frame clock, and the suggestion list of a text area
// filters its rows and takes its side by the flip rule. mygo and gpuikit replay the same file. This test spawns nothing.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { SpecSurface, specElapsedLabel, specListAnchor, specListMeasure, specListRows, specStickEnd, specSuggestSide, specSuggestWord } from "../spec-surface.js";

const CASES = JSON.parse(readFileSync(new URL("../../../docs/spec/cases/spec-kinds.json", import.meta.url), "utf8"));

/** Fails unless drawn holds each field of want: a node its kind, its expose, its item, its props, its events and all its children. */
function holds(drawn, want, at) {
  assert.equal(drawn.kind, want.kind, `${at} kind`);
  if (want.expose !== undefined) assert.equal(drawn.expose, want.expose, `${at} expose`);
  if (want.item !== undefined) assert.equal(drawn.item, want.item, `${at} item`);
  for (const [name, value] of Object.entries(want.props ?? {})) assert.deepEqual(drawn.props[name], value, `${at} props.${name}`);
  for (const [name, event] of Object.entries(want.events ?? {})) {
    assert.equal(drawn.events[name]?.command, event.command, `${at} ${name}`);
    assert.deepEqual(drawn.events[name].params, event.params, `${at} ${name} params`);
  }
  const children = want.children ?? [];
  assert.equal(drawn.children.length, children.length, `${at} children`);
  children.forEach((child, i) => holds(drawn.children[i], child, `${at}/${i}`));
}

function resolved(each) {
  const surface = new SpecSurface("probe", "tab-1", each.spec);
  surface.offer("ui.state", { surface: "tab-1", revision: 1, state: each.state ?? {}, lists: each.lists ?? {} }, () => {});
  surface.frame();
  return surface.resolve(each.spec, each.row ?? null, "", "0", "", { nodes: 0 });
}

for (const each of CASES.cases.filter((one) => one.drawn !== undefined)) {
  test(`page: ${each.name}`, () => {
    const drawn = resolved(each);
    assert.equal(drawn.length, each.drawn.length);
    each.drawn.forEach((want, i) => holds(drawn[i], want, `${each.member}/${i}`));
  });
}

test("page: an elapsed text draws its prefix and the label of the time since its start at each frame clock", () => {
  for (const each of CASES.cases.filter((one) => one.clock !== undefined)) {
    const [drawn] = resolved(each);
    // A case of an offset reads the local time of that zone, minutes east of UTC; the host reads the zone of the system.
    const offset = each.offset === undefined ? undefined : () => each.offset;
    for (const tick of each.clock) {
      const { text, next } = specElapsedLabel(drawn, tick.now, offset);
      assert.equal(text, tick.label, `${each.name} at ${tick.now}`);
      if (tick.next !== undefined) assert.equal(next, tick.next, `${each.name} next at ${tick.now}`);
    }
  }
});

test("page: the suggestion list opens for a word that starts with @ and filters the rows by the prefix of their name", () => {
  const each = CASES.cases.find((one) => one.member === "TextArea.suggest");
  const rows = each.lists.members.rows;
  for (const step of each.input.filter((one) => one.key === undefined && one.pick === undefined)) {
    const word = specSuggestWord(step.draft, step.caret);
    const open = word === null ? [] : rows.filter((row) => row.value.name.toLowerCase().startsWith(word.toLowerCase())).map((row) => row.key);
    assert.deepEqual(open, step.open, `${step.draft} at ${step.caret}`);
  }
});

test("page: the suggestion list sits above at the start edge, below when it does not fit above and below has more room", () => {
  const each = CASES.cases.find((one) => one.member === "TextArea.suggest");
  for (const place of each.place) assert.equal(specSuggestSide(place.caret, place.list, place.window), place.side, JSON.stringify(place));
});

test("page: a text area commits on Enter of no modifier, not while composing, and clears its draft after the commit", () => {
  const each = CASES.cases.find((one) => one.member === "TextArea.commit");
  for (const step of each.input) {
    const surface = new SpecSurface("probe", "tab-1", each.spec);
    surface.offer("ui.state", { surface: "tab-1", revision: 1, state: each.state ?? {}, lists: {} }, () => {});
    surface.frame();
    surface.setDraft(each.spec.expose, "", step.draft);
    const call = surface.commitKey(each.spec.expose, "", step.key, step.composing, false);
    if (step.call === null) assert.equal(call, null, step.key);
    else {
      assert.equal(call.command, step.call.command);
      assert.deepEqual(call.params, step.call.params);
      surface.committed(each.spec.expose, "");
    }
    assert.equal(surface.draft(each.spec.expose, ""), step.after, `${step.key} after`);
  }
  const surface = new SpecSurface("probe", "tab-1", each.spec);
  surface.offer("ui.state", { surface: "tab-1", revision: 1, state: {}, lists: {} }, () => {});
  surface.frame();
  surface.setDraft(each.spec.expose, "", "hello");
  assert.equal(surface.commitKey(each.spec.expose, "", "Enter", false, true), null, "an open suggestion list takes the Enter");
});

test("page: the suggestion list marks its first row, moves the mark with the arrows, closes on Escape and runs its command", () => {
  const each = CASES.cases.find((one) => one.member === "TextArea.suggest");
  const surface = new SpecSurface("probe", "tab-1", each.spec);
  surface.offer("ui.state", { surface: "tab-1", revision: 1, state: {}, lists: each.lists }, () => {});
  surface.frame();
  surface.tree();
  for (const step of each.input) {
    surface.setDraft(each.spec.expose, "", step.draft);
    let shown = surface.suggestions(each.spec.expose, "", step.caret);
    // Each row is drawn by the item of the suggest, resolved with the row as item:.
    if (step.drawn !== undefined) {
      assert.deepEqual(shown.rows.map((row) => row.nodes.map((node) => ({ kind: node.kind, props: node.props }))), step.drawn, `${step.draft} drawn`);
    }
    if (step.key !== undefined || step.pick !== undefined) {
      // A press of a row picks it as Enter picks the marked row.
      const call = step.pick !== undefined ? surface.suggestPick(each.spec.expose, "", step.pick, step.caret)
        : surface.suggestKey(each.spec.expose, "", step.key, step.caret);
      if (step.call !== undefined) {
        assert.equal(call.command, step.call.command);
        assert.deepEqual(call.params, step.call.params);
      } else assert.equal(call, null, step.key);
      shown = surface.suggestions(each.spec.expose, "", step.caret);
    }
    assert.deepEqual(shown.rows.map((row) => row.key), step.open, `${step.key ?? step.pick ?? step.draft} open`);
    if (step.mark !== undefined) assert.equal(shown.mark, step.mark, `${step.key ?? step.draft} mark`);
    // The answer {text, caret} of the command sets the draft and gives the caret, in code points as every caret here.
    if (step.answer !== undefined) {
      assert.equal(surface.suggested(each.spec.expose, "", step.answer), step.answer.caret, "answer caret");
      assert.equal(surface.draft(each.spec.expose, ""), step.answer.text, "answer text");
    }
  }
});

test("page: a drawn list names its list and its stick, which its drawer reads", () => {
  const each = CASES.cases.find((one) => one.member === "List.stick");
  const [drawn] = resolved(each);
  assert.deepEqual(drawn.list, { surface: "tab-1", id: "lines", stick: "end" });
  const [plain] = resolved(CASES.cases.find((one) => one.member === "List"));
  assert.deepEqual(plain.list, { surface: "tab-1", id: "members", stick: "" });
});

test("page: a list of stick end keeps its view at the end only while the view was at the end", () => {
  const each = CASES.cases.find((one) => one.member === "List.stick");
  const [drawn] = resolved(each);
  for (const step of each.view) assert.equal(specStickEnd(drawn, step.atEnd), step.atEndAfter, JSON.stringify(step));
  const [plain] = resolved(CASES.cases.find((one) => one.member === "List"));
  assert.equal(specStickEnd(plain, true), false, "a list of no stick follows nothing");
});

test("page: a windowed list asks for the window of its reported view and an overscan of one screen", () => {
  const each = CASES.cases.find((one) => one.member === "List.virtual");
  const surface = new SpecSurface("probe", "tab-1", each.spec);
  surface.offer("ui.state", { surface: "tab-1", revision: 1, state: {}, lists: each.lists }, () => {});
  surface.frame();
  for (const step of each.view) {
    surface.view(each.spec.id, step.first, step.visible);
    const { rows } = surface.frame();
    assert.deepEqual(rows.map(({ list, from, count }) => ({ list, from, count })), [step.ask]);
  }
});

test("page: a list measures its view from its scroll and sizes the space of the rows that it does not draw", () => {
  const each = CASES.cases.find((one) => one.member === "List.view");
  for (const step of each.measure) {
    const { want, ...measure } = step;
    assert.deepEqual(specListMeasure(measure), want, JSON.stringify(measure));
  }
});

test("page: a list of rows of their own heights scrolls the sum of the heights and keeps its end row whole at the end", () => {
  const each = CASES.cases.find((one) => one.member === "List.heights");
  for (const step of each.rows) {
    const { want, ...rows } = step;
    const got = specListRows(rows);
    assert.deepEqual(got, want, JSON.stringify(rows));
    const known = rows.heights.map((height) => (height > 0 ? height : got.estimate));
    assert.equal(got.content, known.reduce((sum, height) => sum + height, 0));
    if (known.length > 0 && got.atEnd) {
      const last = got.content - known[known.length - 1];
      assert.ok(last >= rows.top && got.content <= rows.top + rows.viewport, "the end row is whole in the viewport");
    }
  }
});

test("page: a list keeps its first visible row in place as the rows above it measure, and scrolls to its end when stuck", () => {
  const each = CASES.cases.find((one) => one.member === "List.anchor");
  for (const step of each.rows) {
    const { want, old, heights, from, count, top, viewport, stick } = step;
    const next = specListAnchor({ old, heights, from, count, top, viewport, stick });
    assert.equal(next, want.top, JSON.stringify(step));
    assert.equal(specListRows({ heights, from, count, top: next, viewport }).first, want.first, JSON.stringify(step));
  }
});
