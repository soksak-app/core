// Replays docs/spec/cases/plugin-ui-protocol.json through the reader of @soksak/plugin-api; the Go and Rust sok replay the same file.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { applyUiMessage, applyUiMessageUndoable, UI_CAPS, UI_VOCABULARY, UiRefusal } from "../ui-protocol.js";

const read = (url) => JSON.parse(readFileSync(url, "utf8"));
const table = read(new URL("../../../docs/spec/cases/plugin-ui-protocol.json", import.meta.url));

test("the reader holds the values of plugin-ui.json", () => {
  const values = read(new URL("../../../docs/spec/plugin-ui.json", import.meta.url));
  assert.equal(UI_VOCABULARY, values.vocabulary);
  assert.deepEqual({ ...UI_CAPS }, values.caps);
});

for (const entry of table.cases) {
  test(`plugin UI protocol: ${entry.name}`, () => {
    const surface = structuredClone(entry.before);
    const params = structuredClone(entry.params);
    const options = { caps: table.caps, ...(entry.maxBytes === undefined ? {} : { maxBytes: entry.maxBytes }) };
    if (entry.refusal) {
      assert.throws(() => applyUiMessage(surface, entry.command, params, options), (error) => {
        assert.ok(error instanceof UiRefusal);
        assert.deepEqual({ reason: error.reason, text: error.message }, entry.refusal);
        return true;
      });
      assert.deepEqual(surface, entry.before);
    } else {
      assert.deepEqual(applyUiMessage(surface, entry.command, params, options), entry.reply);
      assert.deepEqual(surface, entry.after);
    }
  });
}

for (const entry of table.cases.filter((item) => item.reply)) {
  test(`plugin UI protocol undo: ${entry.name}`, () => {
    const surface = structuredClone(entry.before);
    const options = { caps: table.caps, ...(entry.maxBytes === undefined ? {} : { maxBytes: entry.maxBytes }) };
    const { undo } = applyUiMessageUndoable(surface, entry.command, structuredClone(entry.params), options);
    undo();
    assert.deepEqual(surface, entry.before);
  });
}
