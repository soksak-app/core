// The rows of the notice center from the spec (F1987-7.61, docs/spec/notifications.md#notice-center): the head, the label of a group,
// the meta row and the action row of an entry, the side column of an entry, the empty state with its mark, the foot and the space of
// a row are components of docs/spec/components/notice.json in the page, mygo and gpuikit. A row may align its items at its end, as the
// side column holds its time and its close control at the right of the entry.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import * as generator from "../generate-components.mjs";
import { readSpec } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const read = (path) => readFileSync(join(REPOSITORY, path), "utf8");
const DECLARATION = JSON.parse(read("packages/workbench/workbench.json"));
const ROWS = ["noticeHead", "noticeSpacer", "noticeGroupLabel", "noticeMeta", "noticeEntryActions", "noticeSide", "noticeEmpty", "noticeEmptyMark",
  "noticeFoot"];

const sampleSide = (align) => ({
  name: "sampleSide",
  family: "notice",
  summary: "a sample side column",
  element: null,
  role: null,
  params: [{ name: "items", kind: "children" }],
  parts: { kind: "row", children: "items" },
  look: { direction: "column", align, gap: "toast-gap" },
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-side" } },
});
const readOne = (component) => {
  try {
    return readSpec({ components: [component] }, DECLARATION)[0];
  } catch (error) {
    return `the reader refused: ${error.message}`;
  }
};
const written = (target, component, index = 0) => generator.TARGETS.filter((entry) => entry.target === target)[index].write(component);

test("a row aligns its items at its end in every host, and the reader refuses another align", () => {
  const component = readOne(sampleSide("end"));
  assert.equal(typeof component, "object", component);
  assert.match(String(readOne(sampleSide("stretch"))), /the look align stretch is not center, start or end/);
  assert.ok(written("page", component, 1).includes("align-items:flex-end"), written("page", component, 1));
  assert.ok(written("mygo", component).includes(".AlignItems(ui.End)"), written("mygo", component));
  assert.ok(written("gpuikit", component).includes(".items_end()"), written("gpuikit", component));
});

test("the rows of the notice center are components of the spec in every host, and no host draws them by hand", () => {
  const names = JSON.parse(read("docs/spec/components/notice.json")).components.map((component) => component.name);
  for (const name of ROWS) assert.ok(names.includes(name), `notice.json has no ${name}`);
  const css = read("packages/workbench/app.css");
  for (const rule of ["head", "head strong", "spacer", "label", "meta", "actions", "side", "empty", "foot"]) {
    assert.ok(!css.includes(`\n.notice-center__${rule} {`), `app.css draws .notice-center__${rule} by hand`);
  }
  const page = read("packages/workbench/notice-view.js");
  for (const name of ROWS) assert.ok(page.includes(`${name}Element(`), `the page does not draw ${name}`);
  const go = read("packages/workbench-mygo/src/notice_center_draw.go");
  for (const call of ["s.noticeHead(c,", "s.noticeGroupLabel(c,", "s.noticeMeta(c,", "s.noticeEntryActions(c,", "s.noticeSide(c,", "s.noticeEmpty(c,",
    "s.noticeEmptyMark(c,", "s.noticeFoot(c,"]) assert.ok(go.includes(call), `mygo does not draw ${call}`);
  const goParts = read("packages/workbench-mygo/src/components_notice.go");
  for (const hand of ["func noticeBar(", "func noticeRow(", "func noticeActionRow(", "func noticeFootRow(", "func noticeSideColumn(", "func noticeEmpty("]) {
    assert.ok(!goParts.includes(hand), `mygo keeps ${hand}`);
  }
  const rust = read("packages/workbench-gpuikit/src/screens.rs");
  for (const part of ["NoticeHead::new(", "NoticeSpacer", "NoticeGroupLabel::new(", "NoticeMeta::new(", "NoticeEntryActions::new(", "NoticeSide::new(",
    "NoticeEmpty::new(", "NoticeEmptyMark::new(", "NoticeFoot::new("]) assert.ok(rust.includes(part), `gpuikit does not draw ${part}`);
  const rustParts = read("packages/workbench-gpuikit/src/components_notice.rs");
  for (const hand of ["pub fn notice_spacer(", "pub fn notice_empty(", "pub fn notice_meta_row(", "pub enum Section"]) {
    assert.ok(!rustParts.includes(hand), `gpuikit keeps ${hand}`);
  }
});
