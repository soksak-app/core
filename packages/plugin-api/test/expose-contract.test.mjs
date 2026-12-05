// Runs the published exposure cases (packages/plugin-api/contract/expose.json) against createExpose of core. Each case registers
// statuses and element names on a page, forwards host requests, and compares the registrations, replies, element effects, results and
// errors of each step with the published output.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { JSDOM } from "jsdom";
import { createExpose } from "../index.js";

const CONTRACT = JSON.parse(readFileSync(new URL("../contract/expose.json", import.meta.url), "utf8"));
const EXPECTED_IDS = [
  "expose.status.get-watch-and-changes-in-order",
  "expose.status.refuses-undeclared-and-duplicate",
  "expose.element.act-rect-and-refusals",
  "expose.dispose.ends-registrations-and-requests",
  "expose.dispose.refuses-a-registration-after-dispose",
  "expose.dispose.removes-bindings",
  "expose.dispose.races-a-registration-loading-declarations",
  "expose.bind.function-params-are-read-at-each-run",
  "expose.snapshot.answers-the-group-of-the-document",
];

// Lets every pending promise of the registration and reply chain settle before a step reports its output.
const settle = async () => {
  for (let index = 0; index < 5; index += 1) await new Promise((resolve) => setImmediate(resolve));
};

async function runCase(testCase) {
  const { window } = new JSDOM(`<body>${testCase.markup ?? ""}</body>`);
  try {
    const { document } = window;
    const registered = [];
    const replies = [];
    const changed = [];
    const effects = [];
    let request = null;
    for (const element of document.querySelectorAll("[id]")) {
      const rect = testCase.rects?.[element.id];
      if (rect) element.getBoundingClientRect = () => ({ ...rect, right: rect.left + rect.width, bottom: rect.top + rect.height });
      element.addEventListener("click", () => effects.push(`click ${element.id}`));
    }
    const port = {

      caller: { kind: "surface", surface: "probe-surface" },
      // The remover of the request listener is the one that the host port returns; dispose must call it.
      onRequest(listener) {
        request = listener;
        return () => {
          request = null;
        };
      },
      reply(id, payload) {
        replies.push({ id, payload: structuredClone(payload) });
        return Promise.resolve();
      },
      register(kind, name) {
        registered.push({ kind, name });
        return Promise.resolve();
      },
      // The unregister of the surface port: the page registration ends, which the case records as an unregister.
      unregister() {
        registered.push({ kind: "unregister" });
        return Promise.resolve();
      },
      changed(name, value, version) {
        changed.push({ name, value: structuredClone(value), version });
        return Promise.resolve();
      },
      report() {},
    };
    const expose = createExpose(port, () => structuredClone(testCase.declarations));
    let value = testCase.initial ?? null;
    const subscribers = new Set();
    const outputs = [];
    for (const step of testCase.steps) {
      let result = null;
      let throws = null;
      try {
        if ("status" in step) {
          result = await expose.status(step.status.name, () => value, (listener) => {
            subscribers.add(listener);
            return () => subscribers.delete(listener);
          });
        } else if ("element" in step) {
          result = await expose.element(step.element.name, document.querySelector(step.element.selector));
        } else if ("request" in step) {
          // A request after the listener is removed is not dispatched, so no reply is sent.
          request?.(step.request);
        } else if ("command" in step) {
          // The handler records each run in effects and echoes its parameters as the result.
          result = await expose.command(step.command.name, (params) => {
            effects.push(`run ${step.command.name} ${JSON.stringify(params)}`);
            return params;
          });
        } else if ("bind" in step) {
          // paramsFromValue gives a params function that reads the value of the element at each run.
          const params = step.bind.paramsFromValue ? (event) => ({ value: event.target.value }) : step.bind.params;
          await expose.bind(document.querySelector(step.bind.selector), step.bind.command, params);
        } else if ("inspect" in step) {
          // The result is the data-params attribute of the selected element, or null when it has none.
          result = document.querySelector(step.inspect.selector).dataset.params ?? null;
        } else if ("race" in step) {
          // Starts a status registration and disposes the exposure in the same turn, before its declarations are loaded.
          const pending = expose.status(step.race.name, () => value, () => () => {});
          await expose.dispose();
          await pending.catch((error) => {
            throws = error.message;
          });
        } else if ("click" in step) {
          const element = document.querySelector(step.click.selector);
          if (step.click.value !== undefined) element.value = step.click.value;
          element.click();
        } else if ("dispose" in step) {
          await expose.dispose();
        } else if ("set" in step) {
          value = step.set;
          for (const listener of [...subscribers]) listener(value);
        } else {
          throw new Error(`unsupported expose step ${Object.keys(step).join(", ")}`);
        }
      } catch (error) {
        throws = error.message;
      }
      await settle();
      outputs.push({
        registered: registered.splice(0),
        replies: replies.splice(0),
        changed: changed.splice(0),
        effects: effects.splice(0),
        result: result ?? null,
        throws,
      });
    }
    return outputs;
  } finally {
    window.close();
  }
}

test("exposure contract publishes the required cases in order", () => {
  assert.deepEqual(CONTRACT.cases.map(({ id }) => id), EXPECTED_IDS);
});

for (const testCase of CONTRACT.cases) {
  test(`exposure ${testCase.id} matches each ordered step`, async () => {
    const actual = await runCase(testCase);
    assert.deepEqual(actual, testCase.steps.map(({ output }) => output));
  });
}
