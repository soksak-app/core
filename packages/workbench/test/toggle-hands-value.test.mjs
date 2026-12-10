// The generated switch controlsToggle hands its caller the new value of a change in every host, so no caller inverts the shown value
// itself and a caller that forgets cannot write the old value back (docs/spec/components/controls.json controlsToggle).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";
import { controlsToggleElement } from "../components-form.js";

const read = (path) => readFileSync(new URL(`../../${path}`, import.meta.url), "utf8");

/** The generated block of controlsToggle in text. */
function block(text) {
  const found = /generated:begin controlsToggle [\s\S]*?generated:end controlsToggle/.exec(text);
  assert.ok(found, "no generated block of controlsToggle");
  return found[0];
}

test("the page switch hands its change the value that it does not show", () => {
  const { document } = new JSDOM("").window;
  for (const now of [false, true]) {
    const seen = [];
    const el = controlsToggleElement(document, { name: "core.settings-tab.set", label: "x", now, change: (element, value) => seen.push([element, value]) });
    assert.deepEqual(seen, [[el, !now]]);
  }
});

test("the mygo switch runs its change with the value that its press made", () => {
  const go = block(read("workbench-mygo/src/components_controls.go"));
  assert.match(go, /func \(s \*Shell\) controlsToggle\(c \*ui\.Context, name, label string, on, disabled bool, change func\(on bool\)\) ui\.Element/);
  assert.match(go, /if body\.Changed\(\) && change != nil \{\n\t\tchange\(on\)\n\t\}/);
});

test("no caller of the switch inverts the shown value for its change", () => {
  const callers = {
    "workbench-mygo/src/components_settings.go": /controlsToggle\(/,
    "workbench-mygo/src/notice_center_draw.go": /controlsToggle\(/,
    "workbench/notice-view.js": /controlsToggleElement\(/,
    "workbench/settings-components.js": /controlsToggleElement\(/,
    "plugin-api/ui.js": /controlsToggleElement\(/,
    "workbench-gpuikit/src/settings_tab_view.rs": /ControlsToggle::new\(/,
    "workbench-gpuikit/src/screens.rs": /ControlsToggle::new\(/,
  };
  for (const [path, call] of Object.entries(callers)) {
    const text = read(path);
    assert.match(text, call, `${path} draws no switch`);
    for (const inverted of ["!on", "!now", "!quiet", "json!(!on)", "Value::Bool(!on)"]) {
      for (const line of text.split("\n").filter((line) => line.includes(inverted) && /press|patch|params|change|bind|mark/.test(line))) {
        assert.fail(`${path} inverts the switch value itself: ${line.trim()}`);
      }
    }
  }
});
