// The data files of a view (docs/spec/native-surfaces.md#data-files, F2043): the page sends runtime.dataFile.append, runtime.dataFile.read and
// runtime.dataFile.remove to the host commands dataFileAppend, dataFileRead and dataFileRemove with the surface of the view, and answers the
// view with the reply of the host.
import assert from "node:assert/strict";
import test from "node:test";
import { createDataFiles } from "../data-files.js";

test("an append and a read of a view go to the host with the surface of the view and answer its reply", async () => {
  const sent = [];
  const replies = { dataFileAppend: { offset: 0, size: 6 }, dataFileRead: { text: "line\n", size: 6 }, dataFileRemove: null };
  const files = createDataFiles("tab-a", async (name, payload) => {
    sent.push({ name, payload });
    return replies[name];
  });
  assert.deepEqual(await files.append("room.jsonl", "line\n"), { offset: 0, size: 6 });
  assert.deepEqual(await files.read("room.jsonl", 0, 5), { text: "line\n", size: 6 });
  assert.equal(await files.remove("room.jsonl"), null);
  assert.deepEqual(sent, [
    { name: "dataFileAppend", payload: { surface: "tab-a", name: "room.jsonl", text: "line\n" } },
    { name: "dataFileRead", payload: { surface: "tab-a", name: "room.jsonl", from: 0, to: 5 } },
    { name: "dataFileRemove", payload: { surface: "tab-a", name: "room.jsonl" } },
  ]);
});

test("a refusal of the host is the refusal of the view call", async () => {
  const files = createDataFiles("tab-a", async () => {
    throw new Error("data file room.jsonl: range 0 to 9 is outside 0 to 6");
  });
  await assert.rejects(files.read("room.jsonl", 0, 9), /range 0 to 9 is outside 0 to 6/u);
});
