// The edge of the stage shares the lines of the bars beside it at the seam by the spec (F1987-62.02): a border look share names the sides
// on which the box reaches over the line of its neighbour while the cards share one line, and a holder entry of a border adds a side while
// the holder holds it after another part, as the stage reaches over the right line of the project column when the column stands before
// the work screen (docs/spec/settings.md#values). The page writes the negative margin at :root[data-seam=line]; mygo and gpuikit take the
// shares of the four sides from the generated code and place the stage by them.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { readSpec, TARGETS } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const read = (path) => readFileSync(join(REPOSITORY, path), "utf8");
const DECLARATION = JSON.parse(read("packages/workbench/workbench.json"));
const writer = (target, comment) => TARGETS.find((each) => each.target === target && (comment === undefined || each.comment === comment)).write;

const row = (name, cls) => ({ name, family: "card", summary: `a ${name}`, element: null, role: null, params: [{ name: "children", kind: "children" }],
  parts: { kind: "row", children: "children" }, look: { gap: "u-1" }, states: [], behaviors: [], targets: { page: { class: cls } } });
const edge = (look = {}, holders) => ({ name: "sampleEdge", family: "card", summary: "the edge of a sample box", element: null, role: null, params: [],
  parts: { kind: "border" }, look: { edge: "rule", radius: "r", seam: "square", ...look }, states: [], behaviors: [], modifiers: [],
  targets: { page: { class: "sample-edge" } }, ...(holders === undefined ? {} : { holders }) });
const HELD = [{ holder: "sampleScreen", direct: true, follows: "sampleColumn", look: { share: ["left"] } }];
// A holder that follows another part stands after it among the children of their parent, with others between them, as the settings tab
// stands between the project column and the work screen, so the page reads the general sibling (~).
const spec = (look, holders) => ({ components: [edge(look, holders), row("sampleScreen", "sample-screen"), row("sampleColumn", "sample-column")] });

test("the page draws each shared side of a border as a margin of less its line at the seam, under its holder after the part before it", () => {
  const [read] = readSpec(spec({ share: ["top"] }, HELD), DECLARATION);
  assert.equal(writer("page", "css")(read), [
    ".sample-edge{border:var(--bw) solid var(--rule);border-radius:var(--r)}",
    ":root[data-seam=line] .sample-edge{border-radius:0}",
    ":root[data-seam=line] .sample-edge{margin-top:calc(0px - var(--bw))}",
    ":root[data-seam=line] .sample-column ~ .sample-screen > .sample-edge{margin-left:calc(0px - var(--bw))}",
  ].join("\n"));
});

test("mygo and gpuikit give the shares of the four sides, the line at the seam on each shared side", () => {
  const [read] = readSpec(spec({ share: ["top"] }, HELD), DECLARATION);
  const go = writer("mygo")(read);
  assert.match(go, /func \(s \*Shell\) sampleEdgeShare\(insamplescreenaftersamplecolumn bool\) \(top, right, bottom, left float32\) \{\n\tif !s\.palette\.Seam\(\) \{\n\t\treturn 0, 0, 0, 0\n\t\}\n\ttop = s\.palette\.BorderWidth\n\tif insamplescreenaftersamplecolumn \{\n\t\tleft = s\.palette\.BorderWidth\n\t\}\n\treturn top, right, bottom, left\n\}/);
  const rust = writer("gpuikit")(read);
  assert.match(rust, /pub fn share\(seam: bool, bw: Pixels, insamplescreenaftersamplecolumn: bool\) -> \[Pixels; 4\] \{/);
  assert.match(rust, /let mut share = \[Pixels::ZERO; 4\];/);
  assert.match(rust, /share\[0\] = bw;/);
  assert.match(rust, /if insamplescreenaftersamplecolumn \{\s*share\[3\] = bw;\s*\}/);
  // A border of no share keeps no share function.
  const [plain] = readSpec({ components: [edge()] }, DECLARATION);
  assert.doesNotMatch(writer("mygo")(plain), /Share\(/);
  assert.doesNotMatch(writer("gpuikit")(plain), /pub fn share/);
});

test("the reader refuses a share that is no list of sides and a holder of a border that draws more than a share", () => {
  assert.throws(() => readSpec(spec({ share: ["middle"] }), DECLARATION), /the look share side middle is not top, right, bottom or left/);
  assert.throws(() => readSpec(spec({ share: [] }), DECLARATION), /the look share names no side/);
  assert.throws(() => readSpec(spec({}, [{ ...HELD[0], look: { share: ["left"], margin: ["u-1"] } }]), DECLARATION), /the holder sampleScreen draws over a border only share/);
  assert.throws(() => readSpec(spec({}, [{ ...HELD[0], follows: "nothing" }]), DECLARATION), /the holder sampleScreen follows nothing, which is no component of the spec/);
  assert.throws(() => readSpec({ components: [edge({}, HELD), row("sampleColumn", "sample-column")] }, DECLARATION), /the holder sampleScreen is no component of the spec/);
});

test("the stage reaches over the line of the space bar and of the project column before the work screen by the spec", () => {
  const stage = JSON.parse(read("docs/spec/components/card.json")).components.find((each) => each.name === "planeStage");
  assert.deepEqual(stage.look.share, ["top"]);
  assert.deepEqual(stage.holders, [{ holder: "workScreen", direct: true, follows: "projectColumn", look: { share: ["left"] } }]);
  const css = read("packages/workbench/app.css");
  const begin = css.indexOf("/* generated:begin planeStage");
  const block = css.slice(begin, css.indexOf("/* generated:end planeStage */"));
  assert.match(block, /^:root\[data-seam=line\] \.stage\{margin-top:calc\(0px - var\(--bw\)\)\}$/m);
  assert.match(block, /^:root\[data-seam=line\] \.project-column ~ \.work > \.stage\{margin-left:calc\(0px - var\(--bw\)\)\}$/m);
  assert.doesNotMatch(css.replace(block, ""), /\.stage\{margin/);
  // mygo and gpuikit take the shares from planeStage, passing whether the column stands at the left of the work screen.
  assert.match(read("packages/workbench-mygo/src/cards.go"), /s\.planeStageShare\(s\.projectColumnWidth\(\) > 0\)/);
  assert.match(read("packages/workbench-gpuikit/src/cards.rs"), /PlaneStage::share\(seam, p\.bw, crate::chrome::project_tabs_place\(draw\) == "left"\)/);
});

test("the page shell puts the settings tab between the project column and the work screen, which the stage share reads", async () => {
  const { JSDOM } = createRequire(join(REPOSITORY, "packages/workbench/package.json"))("jsdom");
  const dom = new JSDOM("<!doctype html><body></body>");
  globalThis.document = dom.window.document;
  globalThis.window = dom.window;
  try {
    const { shell } = await import("../../packages/workbench/components-shell.js");
    const { projectColumnElement } = await import("../../packages/workbench/components-home.js");
    document.body.append(shell(document));
    // bar-tabs.js prepends the column to the work area while the project tabs stand at the left.
    document.getElementById("workarea").prepend(projectColumnElement(document, { name: "core.projects.column", label: "프로젝트 탭", place: "left" }));
    assert.equal(document.querySelectorAll(".project-column ~ .work > .stage").length, 1);
  } finally {
    dom.window.close();
    delete globalThis.document;
    delete globalThis.window;
  }
});
