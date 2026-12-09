// The vanilla builder returns the nodes of docs/spec/plugin-ui.md#surface-spec as plain data.
import { test } from "node:test";
import assert from "node:assert/strict";
import { Column, Row, List, Switch, Region, kind, node, slot, item, literal, command, jsx } from "../ui-builder.js";

const roomBubble = kind("roomBubble");

test("builder: a room tree is plain JSON data", () => {
  const tree = Column(
    List({ id: "lines", stick: "end", item: Switch({
      on: item("/speaker"),
      cases: { owner: roomBubble({ owner: true, text: item("/text") }) },
      default: roomBubble({ who: item("/speaker"), text: item("/text") }),
    }) }),
    node("TextArea", { expose: "clubhouse.composer", commit: { ...command("clubhouse.send"), valueName: "text", on: ["enter"] } }),
  );
  assert.deepEqual(JSON.parse(JSON.stringify(tree)), tree);
  assert.deepEqual(tree, {
    kind: "Column",
    children: [
      { kind: "List", id: "lines", stick: "end", item: { kind: "Switch", on: "item:/speaker",
        cases: { owner: { kind: "roomBubble", props: { owner: true, text: "item:/text" } } },
        default: { kind: "roomBubble", props: { who: "item:/speaker", text: "item:/text" } } } },
      { kind: "TextArea", expose: "clubhouse.composer", commit: { command: "clubhouse.send", valueName: "text", on: ["enter"] } },
    ],
  });
});

test("builder: members, slots, literals and empty children", () => {
  assert.deepEqual(Row({ when: { empty: slot("/items") } }, null, false, [node("Text", { props: { text: literal("/x") } })]),
    { kind: "Row", when: { empty: "/items" }, children: [{ kind: "Text", props: { text: { text: "/x" } } }] });
  assert.deepEqual(literal("plain"), "plain");
  assert.deepEqual(command("a.b", { member: item("/id") }), { command: "a.b", params: { member: "item:/id" } });
  assert.deepEqual(Region("view"), { kind: "Region", region: { name: "view" } });
  assert.throws(() => slot("x"), /slot x must be a JSON pointer/);
  assert.throws(() => List({ id: "Lines", item: node("Text") }), /list id Lines/);
});

test("builder: jsx maps to the same calls", () => {
  assert.deepEqual(jsx(List, { id: "lines", item: jsx("Text", { props: { text: item("/t") } }) }),
    List({ id: "lines", item: node("Text", { props: { text: "item:/t" } }) }));
  assert.deepEqual(jsx("Column", null, jsx("Text", null), [jsx("Text", null)]), Column(node("Text"), node("Text")));
});
