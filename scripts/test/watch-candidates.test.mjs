import assert from "node:assert/strict";
import test from "node:test";

import { caseIds, goResults, rustCandidateResults, rustLibraryResults, table } from "../watch-candidates.mjs";

test("the case ids are read in the order of the case file", () => {
  assert.deepEqual(caseIds(JSON.stringify({ eventBoundMs: 2000, settleMs: 200, cases: [{ id: "b" }, { id: "a" }] })), ["b", "a"]);
});

test("a Go run gives each case its result and, for a failure, the last line that the runner logged under it", () => {
  const text = [
    "=== RUN   TestFsnotifyCandidate",
    "=== RUN   TestFsnotifyCandidate/one",
    "    runner.go:140: file-watch case one: pass, 3 events",
    "=== RUN   TestFsnotifyCandidate/two",
    "    runner.go:310: no event of watch w within 2000 ms after write /private/var/folders/xy/T/case-1/state, with a read",
    "    runner.go:140: file-watch case two: fail",
    "--- FAIL: TestFsnotifyCandidate (4.10s)",
    "    --- PASS: TestFsnotifyCandidate/one (1.00s)",
    "    --- FAIL: TestFsnotifyCandidate/two (3.10s)",
  ].join("\n");
  assert.deepEqual(
    [...goResults(text)],
    [
      ["one", ["pass", ""]],
      ["two", ["fail", "no event of watch w within 2000 ms after write /private/var/folders/xy/T/case-1/state, with a read"]],
    ],
  );
});

test("a Rust candidate run gives a column per candidate in the order of their first line and ignores other lines", () => {
  const text = [
    "candidate notify 9.0.0 KqueueWatcher",
    "notify 9.0.0 KqueueWatcher\tone\tpass",
    "notify 9.0.0 KqueueWatcher\ttwo\tfail: watch w delivered an event after unwatch w",
    "host\tone\tfail: no event",
    "noise\tunknown-case\tpass",
  ].join("\n");
  const columns = rustCandidateResults(text, ["one", "two"]);
  assert.deepEqual([...columns.keys()], ["notify 9.0.0 KqueueWatcher", "host"]);
  assert.deepEqual([...columns.get("notify 9.0.0 KqueueWatcher")], [["one", ["pass", ""]], ["two", ["fail", "watch w delivered an event after unwatch w"]]]);
});

test("a Rust library run gives each case its result", () => {
  const text = "file-watch case one: pass, 4 events, longest wait 30 ms, 900 ms in all\nfile-watch case two: fail: no event\n";
  assert.deepEqual([...rustLibraryResults(text)], [["one", ["pass", ""]], ["two", ["fail", "no event"]]]);
});

test("the table holds the result per case and candidate, the count of passed cases and each failure with the case folder named", () => {
  const columns = new Map([
    ["A", new Map([["one", ["pass", ""]], ["two", ["fail", "no event after write /private/var/folders/xy/T/case-1/state, with a read"]]])],
    ["B", new Map([["one", ["pass", ""]]])],
  ]);
  assert.equal(
    table("darwin", ["one", "two"], columns),
    [
      "# File watch cases on darwin",
      "",
      "| case | A | B |",
      "| --- | --- | --- |",
      "| one | pass | pass |",
      "| two | fail | not run |",
      "",
      "| candidate | passed |",
      "| --- | --- |",
      "| A | 1 of 2 |",
      "| B | 1 of 2 |",
      "",
      "## Failures",
      "",
      "- A / two: no event after write <case folder> with a read",
      "",
    ].join("\n"),
  );
});

test("a failure reason names the checkout that the run ran in as <checkout>", () => {
  const columns = new Map([["A", new Map([["one", ["fail", 'got Err("No path was found. about [\\"/home/user/core/packages/watch/candidates/rust/relative\\"]")']]])]]);
  assert.match(table("linux", ["one"], columns, "/home/user/core"), /^- A \/ one: got Err\("No path was found\. about \[\\"<checkout>\/packages\/watch\/candidates\/rust\/relative\\"\]"\)$/m);
});
