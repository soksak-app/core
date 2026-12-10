// The notice panel casts its declared shadows and draws its unread dot and progress bar from declared tokens
// (docs/spec/notifications.md, the notice center).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

const css = readFileSync(new URL("../app.css", import.meta.url), "utf8");
const { chrome } = JSON.parse(readFileSync(new URL("../workbench.json", import.meta.url), "utf8"));

test("the popover of the notice center casts the declared popover shadow", () => {
  // The panel is noticePanel of the components spec, whose generated rule is written without spaces (F1987-42.07).
  assert.match(css, /\.notice-center\{[^}]*box-shadow:0 var\(--notice-shadow-y\) var\(--notice-shadow-blur\) rgb\(0 0 0 \/ var\(--notice-shadow-alpha\)\)/);
  assert.equal(chrome["notice-shadow-y"], "14px");
  assert.equal(chrome["notice-shadow-blur"], "36px");
  assert.equal(chrome["notice-shadow-alpha"], ".32");
});

test("the drawer of the notice center casts the declared drawer shadow", () => {
  assert.match(css, /\.notice-center\[data-style="drawer"\]\{[^}]*box-shadow:var\(--notice-drawer-shadow-x\) var\(--notice-drawer-shadow-y\) var\(--notice-drawer-shadow-blur\) rgb\(0 0 0 \/ var\(--notice-drawer-shadow-alpha\)\)/);
  assert.equal(chrome["notice-drawer-shadow-x"], "-12px");
  assert.equal(chrome["notice-drawer-shadow-blur"], "32px");
  assert.equal(chrome["notice-drawer-shadow-alpha"], ".25");
});

// The unread dot is noticeUnreadDot of the components spec, of the step u-3, placed by its look at notice-dot-left and notice-dot-top.
test("the unread dot of an entry is the dot of the spec at the declared place", () => {
  assert.match(css, /\.notice-center__dot\{flex:none;width:var\(--u-3\);height:var\(--u-3\);/);
  assert.match(css, /\.notice-center__dot\{[^}]*position:absolute;top:var\(--notice-dot-top\);left:var\(--notice-dot-left\)\}/);
  assert.equal(chrome["notice-entry-dot-size"], undefined);
});

test("the notice panel draws its secondary text with the design tokens fg2 and fg3", () => {
  const rule = (selector) => new RegExp(`${selector.replace(/[.[\]()]/g, "\\$&")} \\{[^}]*\\}`).exec(css)?.[0] ?? "";
  assert.match(css, /button\.notice-center__head-button\{[^}]*color:var\(--fg2\)/);
  // The label of a group is noticeGroupLabel of the spec, whose name is the generated noticeGroupName in fg3 (F1987-33.06).
  assert.match(css, /\.notice-center__group-name\{[^}]*color:var\(--fg3\)/);
  // The meta row, the time, the entry text and the source chip are generated rules of the components spec (F2011, F1987-27), written
  // without spaces.
  assert.match(css, /\.notice-center__meta\{[^}]*color:var\(--fg3\)/);
  assert.match(css, /\.notice-center__time\{[^}]*color:var\(--fg3\)/);
  assert.match(css, /\.notice-center__text\{[^}]*color:var\(--fg2\)/);
  assert.match(css, /\.notice-center__source\{[^}]*color:var\(--fg2\)/);
});
