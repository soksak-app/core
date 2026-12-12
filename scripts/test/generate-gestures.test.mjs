// The gestures of a generated part (F1987-8.30): a part runs a declared command for each gesture that it declares, press, doublePress
// or drag, and gpuikit holds them as one list of named gestures, crate::settings_controls::Gestures, in place of a single command.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { TARGETS, readSpec, repositorySpec } from "../generate-components.mjs";

const read = (path) => readFileSync(fileURLToPath(new URL(`../../${path}`, import.meta.url)), "utf8");
const declaration = JSON.parse(read("packages/workbench/workbench.json"));
const status = JSON.parse(read("docs/spec/components/status.json"));
const button = status.components.find((item) => item.name === "statusButton");
const gpuikit = TARGETS.find((entry) => entry.target === "gpuikit").write;

test("a gesture other than press needs press, and an unknown gesture is refused", () => {
  const refused = (behaviors, pattern) => assert.throws(() => readSpec({ components: [{ ...button, behaviors }] }, declaration), pattern);
  refused(["press", "triplePress"], /has the behavior triplePress/);
  assert.doesNotThrow(() => readSpec({ components: [{ ...button, behaviors: ["press", "doublePress", "drag"] }] }, declaration));
});

test("every gpuikit press part holds its commands as the list of its gestures", () => {
  const wrong = [];
  for (const component of repositorySpec()) {
    if (!component.behaviors.includes("press")) continue;
    const rust = gpuikit(component);
    if (!rust.includes("    pub fn on_press(mut self, press: Press) -> Self {")) continue;
    if (rust.includes("Option<crate::settings_controls::Command>")) wrong.push(`${component.name}: a single command`);
    if (!rust.includes("    commands: crate::settings_controls::Gestures,")) wrong.push(`${component.name}: no list of gestures`);
  }
  assert.deepEqual(wrong, []);
});

test("a part of a double press and a drag gets a builder for each, which sets the command of that gesture", () => {
  const [component] = readSpec({ components: [{ ...button, behaviors: ["press", "doublePress", "drag"] }] }, declaration);
  const rust = gpuikit(component);
  for (const [method, gesture] of [["command", "Press"], ["double_command", "DoublePress"], ["drag_command", "Drag"]]) {
    assert.ok(rust.includes(`    pub fn ${method}(mut self, command: crate::settings_controls::Command) -> Self {`), `no builder ${method}`);
    // The formatter breaks the chain before .on when it is wider than 60 columns.
    assert.ok(rust.includes(`.on(crate::settings_controls::Gesture::${gesture}, command);`), `${method} sets no ${gesture}`);
  }
  const plain = gpuikit(readSpec({ components: [button] }, declaration)[0]);
  assert.ok(!plain.includes("double_command") && !plain.includes("drag_command"), "a part of press only gets a builder of another gesture");
});
