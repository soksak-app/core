// The file watches of a view through the view bridge, the view calls and the host, in the host mode of the testing module:
// runtime.files.watch refuses its form before any host call, answers {watch} after the host holds the paths, calls each listener of the
// watch with {watch} at each change, keeps a change that arrives before the reply of its call, and the stop function releases one answer
// of the watch (docs/spec/native-surfaces.md#file-watches).
import assert from "node:assert/strict";
import test from "node:test";
import { openView } from "../testing.js";

const START = { surface: "probe-surface", params: null, origin: { directory: null }, project: null, section: null };
const fixtures = (more = {}) => ({
  surface: "probe-surface",
  declarations: { status: [], commands: [], element: [] },
  contributions: [],
  project: null,
  ...more,
});

test("runtime.files.watch refuses its form before any host call and follows the changes of a watch until its stop", { timeout: 5000 }, async () => {
  const view = await openView("probe", { start: START, host: fixtures() });
  try {
    const { runtime, calls } = view.bridge;
    const watchRefusal = "view call runtime.files.watch requires paths as a non-empty array of texts";
    await assert.rejects(calls.request("runtime.files.watch", { paths: [] }), { message: watchRefusal });
    await assert.rejects(calls.request("runtime.files.watch", { paths: ["/notes", 3] }), { message: watchRefusal });
    await assert.rejects(calls.request("runtime.files.watch", { paths: ["/notes"], recursive: "yes" }),
      { message: "view call runtime.files.watch requires recursive as a boolean" });
    await assert.rejects(calls.request("runtime.files.unwatch", { watch: 0 }),
      { message: "view call runtime.files.unwatch requires watch as a positive integer" });
    assert.deepEqual(view.observed.files, []);
    assert.throws(() => runtime.files.watch([], () => {}), { name: "TypeError", message: "runtime.files.watch requires paths as a non-empty array of texts" });
    assert.throws(() => runtime.files.watch(["/notes"], null), { name: "TypeError", message: "runtime.files.watch requires a listener" });

    const first = [];
    const second = [];
    const stopFirst = runtime.files.watch(["/notes"], (data) => first.push(data), { recursive: true });
    assert.deepEqual(await stopFirst.ready, { watch: 1 });
    const stopSecond = runtime.files.watch(["/notes"], (data) => second.push(data), { recursive: true });
    assert.deepEqual(await stopSecond.ready, { watch: 1 });
    view.filesChanged(1);
    await view.settled();
    assert.deepEqual(first, [{ watch: 1 }]);
    assert.deepEqual(second, [{ watch: 1 }]);
    stopFirst();
    await view.settled();
    view.filesChanged(1);
    await view.settled();
    assert.deepEqual(first, [{ watch: 1 }]);
    assert.deepEqual(second, [{ watch: 1 }, { watch: 1 }]);
    stopSecond();
    await view.settled();
    // Each stop released one answer, so the host holds the watch no longer.
    assert.deepEqual(view.observed.files, [
      { watch: ["/notes"], recursive: true },
      { watch: ["/notes"], recursive: true },
      { unwatch: 1 },
      { unwatch: 1 },
    ]);
    await assert.rejects(calls.request("runtime.files.unwatch", { watch: 1 }), { message: "file watch: no watch 1" });
    // A watch without recursive watches the paths alone.
    assert.deepEqual(await runtime.files.watch(["/notes"], () => {}).ready, { watch: 2 });
    assert.deepEqual(view.observed.files.at(-1), { watch: ["/notes"], recursive: false });
  } finally {
    await view.close();
  }
});

test("a change that arrives before the reply of its watch call reaches the listener at the reply", { timeout: 5000 }, async () => {
  let answer;
  const view = await openView("probe", { start: START, host: fixtures({
    files: { watch: () => new Promise((resolve) => { answer = resolve; }), unwatch: () => null },
  }) });
  try {
    const seen = [];
    const stop = view.bridge.runtime.files.watch(["/notes/a.md"], (data) => seen.push(data));
    while (answer === undefined) await new Promise((resolve) => setImmediate(resolve));
    // The host posts the change itself, before the reply of the call passes through the main page.
    view.filesChanged(4);
    answer({ watch: 4 });
    assert.deepEqual(await stop.ready, { watch: 4 });
    assert.deepEqual(seen, [{ watch: 4 }]);
  } finally {
    await view.close();
  }
});

test("a refused file watch rejects ready and records the refusal as an error line of the view", { timeout: 5000 }, async () => {
  const view = await openView("probe", { start: START, host: fixtures({ faults: { "files.watch": "file watch: notes is not an absolute path" } }) });
  try {
    const seen = [];
    const stop = view.bridge.runtime.files.watch(["notes"], (data) => seen.push(data));
    await assert.rejects(stop.ready, { message: "file watch: notes is not an absolute path" });
    await view.settled();
    assert.ok(view.observed.errors.some((line) => line.includes("files watch: file watch: notes is not an absolute path")), view.observed.errors.join("\n"));
    assert.deepEqual(seen, []);
  } finally {
    await view.close();
  }
});
