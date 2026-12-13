// A Chrome that ends without an answer is told from a wrong rect (packages/layout/css/chrome.mjs): it is started once more, and a second
// end without an answer is a ChromeStopped, which region-styles.mjs reports with its own exit code.
import assert from "node:assert/strict";
import test from "node:test";
import { ChromeStopped, inChrome } from "../../layout/css/chrome.mjs";
import { STOPPED, exitCodeOf } from "../../layout/css/region-styles.mjs";

const page = (answer) => `<html data-answer="${Buffer.from(JSON.stringify(answer)).toString("base64")}"></html>`;

/** A start of Chrome that gives the answers in turn: an Error is an end of the process, a string its output. */
function starts(...answers) {
  const start = async () => {
    const answer = answers[start.count];
    start.count += 1;
    if (answer instanceof Error) throw answer;
    return answer;
  };
  start.count = 0;
  return start;
}

test("a Chrome that ends without an answer is started once more", async () => {
  for (const first of [new Error("Teardown watchdog expired"), "<html></html>"]) {
    const start = starts(first, page({ value: 7 }));
    assert.equal(await inChrome(() => 7, [], "", start), 7);
    assert.equal(start.count, 2);
  }
});

test("a second end without an answer is a ChromeStopped with its own exit code", async () => {
  const start = starts(new Error("first"), new Error("second"), page({ value: 7 }));
  const error = await inChrome(() => 7, [], "", start).then(() => assert.fail("an answer"), (thrown) => thrown);
  assert.ok(error instanceof ChromeStopped);
  assert.match(error.message, /no rect was compared: second/);
  assert.equal(start.count, 2);
  assert.equal(exitCodeOf(error), STOPPED);
  assert.notEqual(STOPPED, 1);
});

test("an error of the page is no stop of Chrome and starts nothing again", async () => {
  const start = starts(page({ error: "Chrome takes no gap: x" }));
  const error = await inChrome(() => 7, [], "", start).then(() => assert.fail("an answer"), (thrown) => thrown);
  assert.ok(!(error instanceof ChromeStopped));
  assert.equal(start.count, 1);
  assert.equal(exitCodeOf(error), null);
});
