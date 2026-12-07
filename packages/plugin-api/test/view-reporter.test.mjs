// Checks the reporter of the view bridge (docs/spec/native-surfaces.md#view-surfaces): errors reach the page error hook, and the
// call counts and the reports of a closed surface or a coalesced snapshot stay console records.
import assert from "node:assert/strict";
import test from "node:test";
import { createViewReporter } from "../view.js";

function fixture() {
  const errors = [];
  const debug = [];
  const info = [];
  return {
    errors,
    debug,
    info,
    report: createViewReporter({
      reportError: (error) => errors.push(error),
      console: {
        debug: (...args) => debug.push(args),
        info: (...args) => info.push(args),
      },
    }),
  };
}

test("a failed view error report reaches the injected global error hook", { timeout: 1000 }, () => {
  const h = fixture();
  h.report({ where: "view command", text: "request failed", error: new Error("runtime.error refused") });

  assert.equal(h.errors.length, 1);
  assert.equal(h.errors[0].message, "view command: request failed: report error: runtime.error refused");
});

test("ordinary call counts and closed-surface call ends stay out of the application error path", { timeout: 1000 }, () => {
  const h = fixture();
  h.report({ kind: "open-calls", plugin: "probe", count: 2, oldestStartedAt: 5 });
  h.report({ kind: "peer-lost", plugin: "probe", command: "tab.state.write", reason: "surface-closed" });

  assert.deepEqual(h.errors, []);
  assert.equal(h.debug.length, 1);
  assert.equal(h.info.length, 1);
});

test("unexpected transport loss reaches the injected global error hook", { timeout: 1000 }, () => {
  const h = fixture();
  h.report({ kind: "peer-lost", plugin: "probe", command: "tab.state.read", reason: "process-ended" });

  assert.equal(h.errors.length, 1);
  assert.match(h.errors[0].message, /^view bridge peer-lost: /);
  assert.match(h.errors[0].message, /tab\.state\.read/);
});

test("the reporter refuses a missing error hook or console", { timeout: 1000 }, () => {
  assert.throws(() => createViewReporter({ console: { debug() {}, info() {} } }), /createViewReporter requires reportError/);
  assert.throws(() => createViewReporter({ reportError() {}, console: {} }), /createViewReporter requires console debug and info/);
});

// A reply that comes after the cancel of its call is expected: the cancel ended the call, and the peer still answers it
// (docs/spec/plugin-processes.md, rule 3). The reporter keeps it out of the error path as a console info record with its reason.
test("a late reply after the cancel of its call is a console info record, not an error", { timeout: 1000 }, () => {
  const h = fixture();
  h.report({ kind: "late-reply", plugin: "probe", command: "runtime.program.run", delay: 1884 });

  assert.deepEqual(h.errors, []);
  assert.deepEqual(h.info, [["view bridge late reply after the cancel of its call", { kind: "late-reply", plugin: "probe", command: "runtime.program.run", delay: 1884 }]]);
});
