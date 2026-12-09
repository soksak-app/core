// The icon button of the components spec (F1987-6.9, docs/spec/host-parity.md#components-from-one-spec): a button part that draws the
// declared icon of an icon parameter at a size and a named stroke of iconStrokes, in a box of chrome metrics, with its text as its name and
// its tooltip, as the switches of the title bar.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { readSpec } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));

/** A switch of the title bar: the icon of icon at act-icon and the stroke act in a box of act-w by act-h, pressed while on. */
const iconButton = (change = {}, look = {}) => ({
  name: "sampleAct",
  family: "menu",
  summary: "a sample icon switch",
  element: "name",
  role: "button",
  params: [{ name: "name", kind: "element" }, { name: "label", kind: "text" }, { name: "icon", kind: "icon" }, { name: "pressed", kind: "flag" }],
  parts: { kind: "button", text: "label", icon: "icon" },
  look: { icon: { size: "act-icon", stroke: "act", width: "act-w", height: "act-h" }, radius: "r-xs", color: "fg2", frame: true, ...look },
  states: [{ state: "pressed", look: {} }, { state: "hover", look: { color: "fg", background: "inset" } }],
  behaviors: ["press"],
  targets: { page: { class: "sample-act" } },
  ...change,
});

test("the reader takes a button of an icon parameter in a box of chrome metrics at a named stroke, and refuses the rest", () => {
  const read = (component) => readSpec({ components: [component] }, DECLARATION);
  assert.equal(read(iconButton()).length, 1);
  assert.equal(read(iconButton({}, { icon: { size: "size-lead", stroke: "icon" }, radius: undefined, frame: undefined })).length, 1, "a text step and no box");
  assert.equal(read(iconButton({ params: [...iconButton().params.slice(0, 2), { name: "icon", kind: "icon", default: "settings" }, iconButton().params[3]] })).length, 1);
  const params = iconButton().params;
  for (const [component, refusal] of [
    [iconButton({ parts: { kind: "button", text: "label", icon: "label" } }), /its part draws the icon label, which is no icon parameter/],
    [iconButton({ parts: { kind: "button", text: "label" }, look: { color: "fg2" } }), /the icon parameter icon is drawn by no part/],
    [iconButton({ parts: { kind: "button", text: "label" } }), /the look icon needs a button of an icon/],
    [iconButton({ params: [...params.slice(0, 2), { name: "icon", kind: "icon", default: "no-such-icon" }, params[3]] }), /the icon parameter icon defaults to no-such-icon, which is no declared icon/],
    [iconButton({}, { icon: undefined }), /a button of an icon needs the look icon/],
    [iconButton({}, { icon: { stroke: "act" } }), /the look icon needs a size/],
    [iconButton({}, { icon: { size: "act-icon", stroke: "1.5" } }), /the look icon stroke 1.5 is no named stroke of iconStrokes/],
    [iconButton({}, { icon: { size: "act-icon", stroke: "act", width: "act-w" } }), /the look icon needs both a width and a height or neither/],
    [iconButton({}, { icon: { size: "act-icon", stroke: "act", width: "act-wide", height: "act-h" } }), /look width names act-wide, which is no chrome metric/],
    [iconButton({}, { icon: { size: "act-icon", stroke: "act", box: "0 0 24 24" } }), /the look icon has the unknown field box/],
    [iconButton({}, { radius: "r-xl" }), /the look radius r-xl is no step r- of the scale and no radius r-xs of the theme/],
    [iconButton({}, { frame: false }), /the look frame is not true/],
    [iconButton({}, { size: "size-lead" }), /the look has the unknown field size/],
    [iconButton({ states: [{ state: "hover", look: { color: "fg", background: "insets" } }] }), /color insets is no color parameter and no theme token/],
  ]) {
    assert.throws(() => read(component), refusal);
  }
  // The look of an icon is the look of a button of an icon only.
  const text = { ...iconButton(), params: params.slice(0, 2), parts: { kind: "button", text: "label" }, look: { color: "fg2", radius: "r-xs" }, states: [] };
  assert.throws(() => read(text), /the look radius needs a button of an icon/);
});

// A switch of the title bar is pressed while it is on: aria-pressed on the page, Checked in mygo, as the design .tb-tg[aria-pressed].
test("the reader takes the state pressed of a flag on a button part only", () => {
  const read = (component) => readSpec({ components: [component] }, DECLARATION);
  assert.equal(read(iconButton()).length, 1);
  assert.throws(() => read(iconButton({ params: iconButton().params.slice(0, 3) })), /the state pressed needs the flag parameter pressed/);
});
