// The room family of the components spec (F1987-6.81 and after, docs/spec/host-parity.md#targets-of-the-generator): the parts of
// docs/spec/components/room.json are workbench components of the page, mygo and gpuikit, and the plugin kit copies the page files
// (ui-room.js, ui-room-style.js). This test runs only the page, mygo and gpuikit writers of scripts/generate-components.mjs and reads the
// files of the repository; it starts no process and does not reach the writer of the plugin binding.
import assert from "node:assert/strict";
import { readFileSync, statSync } from "node:fs";
import { dirname, join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { blocksOf, FAMILIES, readSpec, TARGETS } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const read = (path) => readFileSync(join(REPOSITORY, path), "utf8");
const DECLARATION = JSON.parse(read("packages/workbench/workbench.json"));
const write = (target, comment) => TARGETS.find((each) => each.target === target && each.comment === comment).write;
const pageJs = write("page", "js");
const pageCss = write("page", "css");
const mygo = write("mygo", "go");
const gpuikit = write("gpuikit", "rust");
const one = (component) => readSpec({ components: [component] }, DECLARATION)[0];

/** A dot of state whose tone none draws an inset ring of the width bw in muted and no fill. */
const ringDot = (change = {}) => ({
  name: "sampleRingDot",
  family: "room",
  summary: "a sample dot of a member state",
  element: null,
  role: null,
  params: [{ name: "state", kind: "tone", tones: { work: { fill: "rail" }, none: { ring: "muted" } }, default: { fill: "edge" } }],
  parts: { kind: "dot" },
  look: { diameter: "u-3", fill: "state" },
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-ring-dot" } },
  ...change,
});

// A value of a tone of a dot may draw an inset ring of the width bw in a theme token in place of a fill, as the dot of a member without
// an open session (F1987-6.81).
test("the reader takes a ring tone of a dot and refuses a ring of no token and a ring on a box", () => {
  assert.doesNotThrow(() => one(ringDot()));
  assert.doesNotThrow(() => one(ringDot({ params: [{ name: "state", kind: "tone", tones: { work: { fill: "rail" } }, default: { ring: "muted" } }] })));
  for (const [component, refusal] of [
    [ringDot({ params: [{ name: "state", kind: "tone", tones: { none: { ring: "mute" } }, default: { fill: "edge" } }] }), /the tone none of state ring mute is no theme token/],
    [ringDot({ params: [{ name: "state", kind: "tone", tones: { none: { ring: "muted", fill: "rail" } }, default: { fill: "edge" } }] }), /the tone none of state of a dot sets not one of a fill and a ring/],
    [ringDot({ params: [{ name: "state", kind: "tone", tones: { work: { fill: "rail" } }, default: { ring: "mute" } }] }), /the default of the tone parameter state ring mute is no theme token/],
    [{ ...ringDot(), parts: { kind: "text", text: "text" }, params: [...ringDot().params, { name: "text", kind: "text" }],
      look: { scale: "text-small-at-base", fill: "state", padding: ["u-1"], radius: "r-3" } }, /the tone parameter state draws a ring, which only a dot draws/],
  ]) {
    assert.throws(() => one(component), refusal);
  }
});

test("a ring tone of a dot on the page is an inset shadow of the width bw and no background", () => {
  assert.equal(pageCss(one(ringDot())), [
    ".sample-ring-dot{flex:none;width:var(--u-3);height:var(--u-3);border-radius:var(--circle);background:var(--edge)}",
    '.sample-ring-dot[data-state="work"]{background:var(--rail)}',
    '.sample-ring-dot[data-state="none"]{background:none;box-shadow:inset 0 0 0 var(--bw) var(--muted)}',
  ].join("\n"));
  const ringDefault = one(ringDot({ params: [{ name: "state", kind: "tone", tones: { work: { fill: "rail" } }, default: { ring: "muted" } }] }));
  assert.match(pageCss(ringDefault), /^\.sample-ring-dot\{flex:none;width:var\(--u-3\);height:var\(--u-3\);border-radius:var\(--circle\);background:none;box-shadow:inset 0 0 0 var\(--bw\) var\(--muted\)\}\n\.sample-ring-dot\[data-state="work"\]\{background:var\(--rail\);box-shadow:none\}$/);
});

// mygo and gpuikit draw a ring as a line of the width of the theme line inside the box of the dot, whose size counts its border in both,
// so the ring takes no room, as the inset shadow of the page; a value of a fill draws no line (F1987-6.82).
test("the writer of mygo draws a ring tone as a border of the line width with no fill", () => {
  assert.equal(mygo(one(ringDot())), [
    "// sampleRingDot draws a sample dot of a member state, in the tone of state, and returns it.",
    "func (s *Shell) sampleRingDot(c *ui.Context, state string) ui.Element {",
    "\tfill, ring := s.palette.Edge, ui.Transparent",
    "\tswitch state {",
    '\tcase "work":',
    "\t\tfill, ring = s.palette.Rail, ui.Transparent",
    '\tcase "none":',
    "\t\tfill, ring = ui.Transparent, s.palette.Muted",
    "\t}",
    '\tdiameter := s.step("u-3")',
    "\treturn ui.Box(c).Size(diameter, diameter).Radius(diameter/2).Shrink(0).Background(fill).Border(s.palette.BorderWidth, ring)",
    "}",
  ].join("\n"));
});

test("the writer of gpuikit draws a ring tone as a border of the line width with no fill", () => {
  const ringDefault = one(ringDot({ params: [{ name: "state", kind: "tone", tones: { work: { fill: "rail" } }, default: { ring: "muted" } }] }));
  assert.match(gpuikit(ringDefault), new RegExp([
    "        let \\(fill, ring\\) = match self\\.state\\.as_ref\\(\\) \\{",
    '            "work" => \\(self\\.look\\.palette\\.rail, crate::components::transparent\\(\\)\\),',
    "            _ => \\(crate::components::transparent\\(\\), self\\.look\\.palette\\.muted\\),",
    "        \\};",
    '        let diameter = self\\.look\\.step\\("u-3"\\);',
    "        div\\(\\)",
    "            \\.flex_none\\(\\)",
    "            \\.size\\(diameter\\)",
    "            \\.rounded_full\\(\\)",
    "            \\.bg\\(fill\\)",
    "            \\.border\\(self\\.look\\.palette\\.bw\\)",
    "            \\.border_color\\(ring\\)",
    "    \\}",
  ].join("\n")));
});

// A dot of no ring keeps its one fill and draws no line in every writer.
test("a dot of no ring tone draws no border in mygo and gpuikit", () => {
  const plain = one(ringDot({ params: [{ name: "state", kind: "tone", tones: { work: "rail" }, default: "edge" }] }));
  assert.doesNotMatch(mygo(plain), /Border|\bring\b/);
  assert.doesNotMatch(gpuikit(plain), /border|\bring\b/);
});

// ---- the room spec in the files of the page ------------------------------------------------------------------------------------------

/** The components of the room spec, read when a test asks, so a missing spec fails the tests of the room only. */
const roomComponents = () => readSpec({ components: JSON.parse(read("docs/spec/components/room.json")).components }, DECLARATION);
const byName = (name) => roomComponents().find((component) => component.name === name);
/** The text between the markers of the block name of the file path, without the markers. */
const blockText = (path, name) => {
  const text = read(path);
  const block = blocksOf(text, path).get(name);
  assert.ok(block !== undefined, `${path} has the block ${name}`);
  return text.split("\n").slice(block.start + 1, block.end).join("\n");
};

test("every component of the room spec stands in its blocks of components-room.js and room.css as the page writers give it", () => {
  for (const component of roomComponents()) {
    assert.equal(blockText("packages/workbench/components-room.js", component.name), pageJs(component));
    assert.equal(blockText("packages/workbench/room.css", component.name), pageCss(component));
  }
});

// The clubhouse is a bundled plugin, so its room parts are workbench components of every host: mygo and gpuikit draw them from their
// files of the family as the page does (docs/spec/host-parity.md#targets-of-the-generator).
test("the room family has a file of mygo and of gpuikit, and every room component stands in their blocks as the writers give it", () => {
  assert.equal(FAMILIES.room.mygo, "packages/workbench-mygo/src/components_room.go");
  assert.equal(FAMILIES.room.gpuikit, "packages/workbench-gpuikit/src/components_room.rs");
  for (const component of roomComponents()) {
    assert.equal(blockText(FAMILIES.room.mygo, component.name), ["", mygo(component), ""].join("\n"));
    assert.equal(blockText(FAMILIES.room.gpuikit, component.name), ["", gpuikit(component), ""].join("\n"));
  }
  assert.match(read("packages/workbench-gpuikit/src/workbench.rs"), /^pub mod components_room;$/m);
});

test("the state dot of a member is a dot u-3: work rail, wait warn, idle edge, none a ring of muted", () => {
  const dot = byName("roomStateDot");
  assert.deepEqual(dot.look, { diameter: "u-3", fill: "state" });
  assert.deepEqual(dot.params, [{ name: "state", kind: "tone", tones: { work: { fill: "rail" }, wait: { fill: "warn" }, idle: { fill: "edge" }, none: { ring: "muted" } }, default: { fill: "edge" } }]);
  assert.equal(dot.targets.page.class, "room-dot");
});

// A modifier of a row draws only align, grow and scroll, which every writer draws; another field is refused (F1987-6.94).
test("the reader refuses a modifier of a row of a field that no writer draws", () => {
  const row = { name: "sampleRow", family: "room", summary: "a sample row", element: null, role: null,
    params: [{ name: "owner", kind: "flag" }, { name: "items", kind: "children" }], parts: { kind: "row", children: "items" },
    look: { direction: "column" }, states: [], behaviors: [], targets: { page: { class: "sample-row" } } };
  assert.throws(() => one({ ...row, modifiers: [{ modifier: "owner", look: { alignSelf: "end" } }] }), /alignSelf/);
});

// Core owns generic kinds only: the bubble, the mention, the head, the unseen pill and the composer are compositions of generic kinds in
// the spec of the clubhouse plugin (its ui/room.json), not components of core (F1987-6.94).
const ROOM_COMPOSED = ["roomBubble", "roomOwnerBubble", "roomMention", "roomHead", "roomUnseenPill", "roomComposer"];

test("the core room spec holds no part that only the room draws (F1987-6.94)", () => {
  const names = roomComponents().map((component) => component.name);
  assert.deepEqual(names.filter((name) => ROOM_COMPOSED.includes(name)), []);
  for (const path of ["packages/workbench/components-room.js", "packages/workbench/room.css", FAMILIES.room.mygo, FAMILIES.room.gpuikit,
    "packages/plugin-api/ui-elements.js"]) {
    const blocks = blocksOf(read(path), path);
    assert.deepEqual(ROOM_COMPOSED.filter((name) => blocks.has(name)), [], `${path} holds no block of a room composition`);
  }
  // The breakpoint of the head stays in the scale, for the composition of the plugin.
  assert.equal(DECLARATION.scale.breakpoint["room-head"], 360);
});

// The checkout of the clubhouse plugin beside this repository (soksak/plugins/agents-clubhouse beside soksak/core and its worktrees),
// or CLUBHOUSE_ROOT. Its src/room/room-spec.ts names each composition of the room in COMPOSITIONS.
function clubhouseRoot() {
  if (process.env.CLUBHOUSE_ROOT) return process.env.CLUBHOUSE_ROOT;
  const dotGit = join(REPOSITORY, ".git");
  // A worktree has a .git file `gitdir: <main>/.git/worktrees/<name>`; the main checkout has a .git folder.
  const main = statSync(dotGit).isFile() ? dirname(dirname(dirname(readFileSync(dotGit, "utf8").replace(/^gitdir:\s*/, "").trim()))) : REPOSITORY;
  return join(dirname(main), "plugins", "agents-clubhouse");
}

/** The names of the compositions of the clubhouse room spec: the members of its COMPOSITIONS. */
function clubhouseCompositions() {
  const source = readFileSync(join(clubhouseRoot(), "src/room/room-spec.ts"), "utf8");
  const block = /export const COMPOSITIONS\b[^=]*=\s*Object\.freeze\(\{([^}]*)\}\)/.exec(source);
  assert.ok(block, "the clubhouse room spec exports COMPOSITIONS");
  return new Set(block[1].split(",").map((name) => name.trim()).filter((name) => name !== ""));
}

test("every room part of the inventory names its composition in the clubhouse spec and no place of core (F1987-6.94)", () => {
  const parts = JSON.parse(read("docs/spec/component-inventory.json")).parts.filter((part) => part.family === "room");
  const compositions = clubhouseCompositions();
  for (const part of parts.filter((each) => each.spec !== "roomStateDot")) {
    assert.equal(part.spec, null, `${part.name} names no core component`);
    assert.ok(typeof part.composition === "string" && part.composition.length > 0, `${part.name} names its composition`);
    assert.ok(compositions.has(part.composition), `${part.name} names ${part.composition}, a composition of the clubhouse spec`);
    for (const host of ["page", "mygo", "gpuikit"]) assert.deepEqual(part[host], [], `${part.name} has no place of ${host}`);
  }
});
