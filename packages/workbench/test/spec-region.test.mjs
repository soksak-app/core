// The mount of a region of the workbench on the page (docs/spec/spec-renderer.md#regions-of-the-workbench, F2190): the workbench gives the
// state, the events run commands of core, and the elements stay elements of core.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";
import { createSpecHost } from "../spec-host.js";

const { cases } = JSON.parse(readFileSync(new URL("../../../docs/spec/cases/regions/settings-accounts.json", import.meta.url), "utf8"));

function harness(options = {}) {
  const { window } = new JSDOM("<!doctype html><body></body>");
  const frames = [];
  const ran = [];
  const reports = [];
  const host = createSpecHost({
    requestFrame: (run) => frames.push(run), emit: () => {}, report: (text) => reports.push(text), showError: () => {},
    runUI: () => assert.fail("an event of a region runs no plugin"),
    runCore: (command, params) => { ran.push({ command, params }); return Promise.resolve(null); },
    layout: () => new Promise(() => {}), resized: () => () => {}, ...options,
  });
  const flush = () => { while (frames.length > 0) frames.shift()(); };
  const region = (state, id = "accounts:agents") => {
    const root = host.region(window.document, id, "settings-accounts", state);
    window.document.body.append(root);
    flush();
    return root;
  };
  return { window, host, ran, reports, flush, region };
}

const at = (root, name, item) => [...root.querySelectorAll(`[data-expose="${name}"]`)].find((el) => el.dataset.key === item);

test("a region draws the state of the workbench and runs commands of core with the row of the element", async () => {
  const h = harness();
  const root = h.region(cases[0].state);
  const key = at(root, "core.settings-tab.account-key", "mesh");
  key.value = "typed";
  key.dispatchEvent(new h.window.Event("input", { bubbles: true }));
  at(root, "core.settings-tab.account-key-set", "mesh").click();
  assert.deepEqual(h.ran, [{ command: "core.accounts.key-set", params: { plugin: "agents", id: "mesh", value: "typed" } }]);
  await new Promise((resolve) => { setImmediate(resolve); });
  h.flush();
  assert.equal(at(root, "core.settings-tab.account-key", "mesh").value, "", "the field is empty once the key is set");
  assert.deepEqual(h.reports, []);
});

test("a new state keeps the root, and two states before a frame draw the last one", () => {
  const h = harness();
  const { state } = cases[0];
  const root = h.region(state);
  const named = (id) => ({ ...state, accounts: [{ ...state.accounts[0], id }] });
  h.host.region(h.window.document, "accounts:agents", "settings-accounts", named("one"));
  assert.equal(h.region(named("two")), root);
  assert.notEqual(at(root, "core.settings-tab.account", "two"), undefined);
  assert.equal(at(root, "core.settings-tab.account", "one"), undefined);
  assert.deepEqual(h.reports, []);
});

test("the elements of a region are no elements of a spec surface, and an unknown region is refused", () => {
  const h = harness();
  h.region(cases[0].state);
  assert.equal(h.host.declares("core.settings-tab.account-key"), false);
  assert.deepEqual(h.host.groups(), {});
  assert.throws(() => h.host.region(h.window.document, "x", "none", {}), { message: "the workbench has no region none" });
});

test("each element of an event of a region is attached to its command, with no typed text, and a select lists its options", () => {
  const attached = new Map();
  const h = harness({ attach: (el, command, params) => attached.set(el, [command, params]) });
  const root = h.region(cases[0].state);
  const of = (name, item) => attached.get(at(root, name, item));
  const key = at(root, "core.settings-tab.account-key", "mesh");
  key.value = "typed";
  key.dispatchEvent(new h.window.Event("input", { bubbles: true }));
  assert.deepEqual(of("core.settings-tab.account-key-set", "mesh"), ["core.accounts.key-set", { plugin: "agents", id: "mesh" }]);
  assert.deepEqual(of("core.settings-tab.account-key", "mesh"), ["core.accounts.key-set", { plugin: "agents", id: "mesh" }]);
  const kind = root.querySelector('[data-expose="core.settings-tab.account-kind"]');
  assert.deepEqual(attached.get(kind), ["core.settings-tab.account-kind", { plugin: "agents" }]);
  assert.deepEqual(JSON.parse(kind.dataset.options), cases[0].state.fresh.kinds.map(({ value }) => value));
});

test("an optional icon of a spec button is drawn as its design icon, never as its name", () => {
  const root = harness().region(cases[0].state);
  const remove = at(root, "core.settings-tab.account-remove", "mesh");
  assert.ok(remove.querySelector("svg"));
  assert.equal(remove.textContent, "");
});

test("Enter in the key field of a new account of a provider adds the account with the typed key, as the button does", () => {
  const h = harness();
  const { state } = cases[0];
  const root = h.region({ ...state, fresh: { ...state.fresh, id: "next", kind: "mesh", provider: true, blocked: false, error: null } });
  const key = root.querySelector('[data-expose="core.settings-tab.account-new-key"]');
  key.value = "typed";
  key.dispatchEvent(new h.window.Event("input", { bubbles: true }));
  key.dispatchEvent(new h.window.KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
  assert.deepEqual(h.ran, [{ command: "core.accounts.add", params: { plugin: "agents", id: "next", kind: "mesh", key: "typed" } }]);
});

test("the button that adds a model row has the text and the one icon of its case", () => {
  const { button } = JSON.parse(readFileSync(new URL("../../../docs/spec/cases/account-model-add.json", import.meta.url), "utf8"));
  const attached = new Map();
  const root = harness({ attach: (el, command) => attached.set(el, command) }).region(cases[0].state);
  const add = at(root, button.element, "mesh");
  assert.equal(add.textContent, button.text);
  assert.equal(attached.get(add), button.command);
  assert.equal(add.querySelectorAll("svg").length, 1);
});
