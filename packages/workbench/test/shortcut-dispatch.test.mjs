// The page keydown runs the workbench rows of shortcuts.json whose key has cmd, through a condition map keyed by the
// when text of each row (docs/spec/exposure.md#keyboard-shortcuts). A row without a condition is an error at load.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { shortcutConditions, shortcutContext } from "../shortcut-conditions.js";
import { shortcutDispatcher } from "../shortcut-dispatch.js";

const table = JSON.parse(readFileSync(new URL("../shortcuts.json", import.meta.url), "utf8")).shortcuts;
const commandRows = table.filter((row) => row.owner === "workbench" && row.key.split("+").includes("cmd"));

// A context that holds every condition of the rows above, with the settings tab shown and the home on a row.
const workContext = { chrome: true, inHome: false, settingsTabShown: false, textInput: false, homeRowSelected: false };
const homeContext = { ...workContext, inHome: true, homeRowSelected: true };

test("every workbench row with cmd has a condition keyed by its exact when text", () => {
  assert.equal(commandRows.length, 8, "the table has eight workbench rows with cmd");
  for (const row of commandRows) {
    assert.equal(typeof shortcutConditions[row.when], "function", `a condition exists for the when text of ${row.key}: ${row.when}`);
  }
});

test("a cmd letter key runs its row through the physical key of the event and the Command or Control modifier", () => {
  const dispatch = shortcutDispatcher(table, shortcutConditions);
  assert.deepEqual(dispatch({ metaKey: true, key: "ø", code: "KeyO" }, homeContext), { command: "core.home.search.focus", params: {} });
  assert.deepEqual(dispatch({ ctrlKey: true, key: "o", code: "KeyO" }, homeContext), { command: "core.home.search.focus", params: {} });
});

test("a shift or option modifier must match the event exactly", () => {
  const dispatch = shortcutDispatcher(table, shortcutConditions);
  assert.equal(dispatch({ metaKey: true, shiftKey: true, key: "O", code: "KeyO" }, homeContext), null, "cmd+o does not match with Shift");
  assert.deepEqual(dispatch({ metaKey: true, code: "KeyB", key: "b" }, workContext), { command: "core.sidebar.toggle", params: { side: "left" } });
  assert.deepEqual(dispatch({ metaKey: true, altKey: true, code: "KeyB", key: "∫" }, workContext), { command: "core.sidebar.toggle", params: { side: "right" } });
});

test("the settings find row runs only while the settings tab is shown", () => {
  const dispatch = shortcutDispatcher(table, shortcutConditions);
  const find = { metaKey: true, key: "f", code: "KeyF" };
  assert.deepEqual(dispatch(find, { ...workContext, settingsTabShown: true }), { command: "core.settings-tab.find.focus", params: {} });
  assert.equal(dispatch(find, workContext), null);
});

test("the side keys leave the keys to a focused text input", () => {
  const dispatch = shortcutDispatcher(table, shortcutConditions);
  const sideKey = { metaKey: true, code: "KeyJ", key: "j" };
  assert.deepEqual(dispatch(sideKey, { ...workContext, textInput: false }), { command: "core.sidebar.toggle", params: { side: "bottom" } });
  assert.equal(dispatch(sideKey, { ...workContext, textInput: true }), null);
  assert.equal(dispatch(sideKey, homeContext), null, "the side keys do not run on the project home");
});

test("cmd+Backspace runs the removal request only while a row is selected and no form field has focus", () => {
  const dispatch = shortcutDispatcher(table, shortcutConditions);
  const remove = { metaKey: true, key: "Backspace", code: "Backspace" };
  assert.deepEqual(dispatch(remove, homeContext), { command: "core.home.confirm", params: { answer: "ask" } });
  assert.equal(dispatch(remove, { ...homeContext, homeRowSelected: false }), null);
});

test("the context of the web home with a selected row runs cmd+Backspace", () => {
  const dispatch = shortcutDispatcher(table, shortcutConditions);
  const remove = { metaKey: true, key: "Backspace", code: "Backspace" };
  // The page builds this context from home.state(), which reports the selected row (home.js state()).
  const context = shortcutContext({ chrome: true, inHome: true, settingsTabShown: false, textInput: false, homeState: { selected: "p1", rows: ["p1"], query: "" } });
  assert.deepEqual(dispatch(remove, context), { command: "core.home.confirm", params: { answer: "ask" } });
});

test("the browser build runs the new window row only without host chrome", () => {
  const dispatch = shortcutDispatcher(table, shortcutConditions);
  const newWindow = { metaKey: true, shiftKey: true, key: "N", code: "KeyN" };
  assert.deepEqual(dispatch(newWindow, { ...workContext, chrome: false }), { command: "core.window.new", params: {} });
  assert.equal(dispatch(newWindow, workContext), null);
});

test("a key with no row returns null, and a row added to the table runs without a change to the dispatcher", () => {
  const rows = [{ key: "opt+cmd+k", owner: "workbench", command: "test.run", menu: null, when: "Test row", params: { n: 1 } }];
  const dispatch = shortcutDispatcher(rows, { "Test row": () => true });
  assert.deepEqual(dispatch({ metaKey: true, altKey: true, code: "KeyK", key: "˚" }, workContext), { command: "test.run", params: { n: 1 } });
  assert.equal(dispatch({ metaKey: true, code: "KeyK", key: "k" }, workContext), null);
});

test("a cmd row whose when text has no condition is an error at load, and the error names the row", () => {
  const rows = [{ key: "cmd+k", owner: "workbench", command: "test.run", menu: null, when: "Unmapped row" }];
  assert.throws(() => shortcutDispatcher(rows, {}), /cmd\+k.*Unmapped row/);
});
