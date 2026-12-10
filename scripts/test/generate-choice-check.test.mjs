// A choice parameter of a component takes one of its values in every host (F1987-38.45): the page factory, which the plugin kit copies,
// throws on any other value; mygo and gpuikit record the error once and draw the default. The test runs the writers on the spec of
// controlsButton and on genericText; it spawns nothing.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import * as generator from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));
const writerOf = (target) => generator.TARGETS.find((entry) => entry.target === target).write;
const specOf = (family, name) => {
  const spec = JSON.parse(readFileSync(join(REPOSITORY, `docs/spec/components/${family}.json`), "utf8"));
  return generator.readSpec(spec, DECLARATION).find((component) => component.name === name);
};
const flat = (text) => text.replace(/\s+/g, "");

for (const [family, name, param, fallback] of [["controls", "controlsButton", "variant", "secondary"], ["generic", "genericText", "tone", "default"]]) {
  test(`the choice ${param} of ${name} refuses a value that is none of its values in every host`, () => {
    const component = specOf(family, name);
    const values = component.params.find((each) => each.name === param).values;
    const list = values.join(", ");
    assert.match(writerOf("page")(component), new RegExp(`if \\(!${JSON.stringify(JSON.stringify(values)).slice(1, -1).replace(/[[\]]/g, "\\$&")}\\.includes\\(${param}\\)\\) throw new Error\\(\`${name} ${param} \\$\\{${param}\\} is not one of ${list}\`\\);`));
    assert.match(flat(writerOf("mygo")(component)), new RegExp(flat(`${param} = s.choiceOr("${name}", "${param}", ${param}, "${fallback}", ${values.map((v) => JSON.stringify(v)).join(", ")})`).replace(/[().]/g, "\\$&")));
    assert.match(flat(writerOf("gpuikit")(component)), new RegExp(flat(`${param}: crate::components::choice_or("${name}", "${param}", ${param}.into(), "${fallback}", &[${values.map((v) => JSON.stringify(v)).join(", ")}]`).replace(/[().[\]]/g, "\\$&")));
  });
}

// A seam names its side by a choice of its spec, which mygo takes as the rectangle side ui.Rect and the edge as a string (F1987-45.44):
// mygo checks only a choice that its method takes as a string, so the rectangle stays the rectangle and the method compiles.
test("mygo checks a choice only where its method takes it as a string", () => {
  const go = writerOf("mygo")(generator.repositorySpec().find((component) => component.name === "sidebarGrip"));
  assert.match(go, /func \(s \*Shell\) sidebarGrip\(c \*ui\.Context, side ui\.Rect,/);
  assert.doesNotMatch(go, /side = s\.choiceOr\(/);
});

// The list of a mygo select closes on Tab (F1987-45.18), so the method keeps no handle of the popup, which Go refuses as a variable
// that is declared and not used (F1987-45.44).
test("a mygo select binds no handle of its popup that it does not read", () => {
  for (const name of ["controlsSelect", "genericSelect"]) {
    const go = writerOf("mygo")(generator.repositorySpec().find((component) => component.name === name));
    // The select binds the handle of its popup because it reads it after the popup: the close as the focus leaves the box and its list
    // reads panel.FocusWithin() (F1987-66.15). A handle that no line after the popup reads would be a finding.
    assert.match(go, /\n\tpanel := selector\.Popup\(func\(panel ui\.Element\) \{/, name);
    const after = go.slice(go.lastIndexOf("\n\t})\n") + 1);
    assert.match(after, /within := trigger\.Focused\(\) \|\| panel\.FocusWithin\(\)/, `${name} binds a handle of its popup that it does not read`);
  }
});
