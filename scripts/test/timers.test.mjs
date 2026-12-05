import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { dirname, join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

import { findTimers } from "../check-timers.mjs";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "../..");
const scan = (files) => findTimers(Object.keys(files), (file) => files[file]).map((line) => line.split(": ").slice(0, 2).join(": "));

test("the timers of each language without a stated reason are found in product code", () => {
  assert.deepEqual(scan({
    "packages/a/a.js": "setTimeout(run, 10);\nview.setInterval(run, 10);\n",
    "packages/b/src/b.go": "time.Sleep(beat)\nt := time.NewTimer(d)\nk := time.NewTicker(d)\n<-time.After(d)\ntime.AfterFunc(d, f)\n",
    "packages/c/src/c.rs": "std::thread::sleep(d);\nrx.recv_timeout(d);\nchange.wait_timeout(guard, d);\nchange.wait_timeout_while(guard, d, f);\nSetTimer(None, 0, ms, None);\n",
    "native/darwin/src/d.m": "dispatch_after(when, queue, ^{});\n[NSTimer scheduledTimerWithTimeInterval:1 repeats:NO block:^(NSTimer *t) {}];\n",
  }), [
    "packages/a/a.js:1: timer without a stated reason", "packages/a/a.js:2: timer without a stated reason",
    "packages/b/src/b.go:1: timer without a stated reason", "packages/b/src/b.go:2: timer without a stated reason",
    "packages/b/src/b.go:3: timer without a stated reason", "packages/b/src/b.go:4: timer without a stated reason",
    "packages/b/src/b.go:5: timer without a stated reason",
    "packages/c/src/c.rs:1: timer without a stated reason", "packages/c/src/c.rs:2: timer without a stated reason",
    "packages/c/src/c.rs:3: timer without a stated reason", "packages/c/src/c.rs:4: timer without a stated reason",
    "packages/c/src/c.rs:5: timer without a stated reason",
    "native/darwin/src/d.m:1: timer without a stated reason", "native/darwin/src/d.m:2: timer without a stated reason",
  ]);
});

test("a reason of the three kinds or of a port, on the line or in the comment lines right above it, accepts a timer", () => {
  assert.deepEqual(scan({
    "packages/a/a.js": [
      "// timer after resize: the size is saved once the drag of the window ends.",
      "save = setTimeout(store, 200);",
      "// The notice hides after its span.",
      "// timer clock notice span: the span of a notice is time, and its end hides the notice.",
      "hide = setTimeout(expire, span);",
      "late = setTimeout(fail, bound); // timer bound page answer: a request that is not answered gives no event.",
      "export const after = (f, ms) => setTimeout(f, ms); // timer port: each caller states the reason of its own timer.",
    ].join("\n"),
  }), []);
});

test("a reason that is not right above the timer, has no event or is too short does not accept it", () => {
  assert.deepEqual(scan({
    "packages/a/a.js": [
      "// timer after resize: the size is saved once the drag ends.",
      "const unrelated = 1;",
      "setTimeout(store, 200);",
      "// timer after: the size is saved once the drag ends.",
      "setTimeout(store, 200);",
      "// timer clock span: short",
      "setTimeout(store, 200);",
      "// Timer after resize: the size is saved once the drag ends.",
      "setTimeout(store, 200);",
    ].join("\n"),
  }), [
    "packages/a/a.js:3: timer without a stated reason",
    "packages/a/a.js:4: timer marker without the form `timer after|bound|clock <event>",
    "packages/a/a.js:5: timer without a stated reason",
    "packages/a/a.js:6: timer marker without the form `timer after|bound|clock <event>",
    "packages/a/a.js:7: timer without a stated reason",
    "packages/a/a.js:8: timer marker without the form `timer after|bound|clock <event>",
    "packages/a/a.js:9: timer without a stated reason",
  ]);
});

test("the calls of a timer port state their reason, and its definition does not count as a call", () => {
  assert.deepEqual(scan({
    "packages/workbench-mygo/src/a.go": "func (a *App) After(ms int64, run func()) {}\ns.ports.After(100, f)\n// timer after a change: the changes of a second coalesce into one write.\ns.ports.After(100, f)\n",
    "packages/host/go/src/platform/windows/b.go": "func afterOnUIThread(wait time.Duration, task func()) {}\nafterOnUIThread(step, check)\n",
    "native/darwin/src/c.m": "NSTimer *sp_observe_timer(const char *source) {}\nsp_observe_timer(\"x\");\n",
  }), [
    "packages/workbench-mygo/src/a.go:2: call of the After of the mygo workbench without a stated reason",
    "packages/host/go/src/platform/windows/b.go:2: call of the delay of the UI thread of Windows without a stated reason",
    "native/darwin/src/c.m:2: call of the timer of the observe registry without a stated reason",
  ]);
});

test("tests, check tools, benchmarks, generated output and comments are not product timers", () => {
  assert.deepEqual(scan({
    "packages/a/test/a.test.mjs": "setTimeout(run, 10);",
    "packages/b/src/b_test.go": "time.Sleep(d)",
    "packages/c/scripts/c.mjs": "setTimeout(run, 10);",
    "packages/d/dist/d.js": "setTimeout(run, 10);",
    "packages/host/mygo/benchmark/main.go": "time.Sleep(d)",
    "packages/window-check/app.mjs": "setTimeout(run, 10);",
    "e2e/app.mjs": "setTimeout(run, 10);",
    "scripts/tool.mjs": "setTimeout(run, 10);",
    "packages/e/e.js": "// setTimeout(run, 10) is not called here.\n * timers: each timer that the page started\n",
  }), []);
});

test("the repository states a reason for every timer of its product code", () => {
  const output = spawnSync(process.execPath, [join(ROOT, "scripts/check-timers.mjs")], { encoding: "utf8" });
  assert.equal(output.status, 0, output.stderr);
  assert.match(output.stdout, /^Timer checks passed$/m);
  const invalid = spawnSync(process.execPath, [join(ROOT, "scripts/check-timers.mjs"), "--unknown"], { encoding: "utf8" });
  assert.equal(invalid.status, 2);
  assert.match(invalid.stderr, /usage: node scripts\/check-timers\.mjs/);
});
