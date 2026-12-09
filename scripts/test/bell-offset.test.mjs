// The bell of the title bar keeps the design .tb-bell margin of 2 before it and the count .tb-n offset of -3 past its top end corner
// (F1987-7.14, docs/spec/host-parity.md "Components from one spec"): an icon button takes the look start, a space step before it, and the
// look badge offset, a chrome metric that places its badge from the corner, in every workbench.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const read = (path) => readFileSync(join(REPOSITORY, path), "utf8");

test("the spec of the bell names the start and the badge offset", () => {
  const bell = JSON.parse(read("docs/spec/components/menu.json")).components.find((each) => each.name === "chromeBell");
  assert.equal(bell.look.start, "u-1");
  assert.deepEqual(bell.look.badge, { offset: "notice-badge-offset" });
  assert.equal(JSON.parse(read("packages/workbench/workbench.json")).chrome["notice-badge-offset"], "-3px");
});

test("the page draws the start and the offset", () => {
  const css = read("packages/workbench/app.css");
  assert.match(css, /button\.notice-bell\{[^}]*margin-left:var\(--u-1\)/);
  assert.match(css, /button\.notice-bell > \.notice-bell__badge\{position:absolute;top:var\(--notice-badge-offset\);right:var\(--notice-badge-offset\)/);
});

test("mygo draws the start and the offset", () => {
  const go = read("packages/workbench-mygo/src/components_chrome.go");
  const body = go.slice(go.indexOf("func (s *Shell) chromeBell("), go.indexOf("func (s *Shell) chromeBellCount("));
  assert.match(body, /\.MarginStart\(/);
  assert.match(body, /Absolute\(\)\.Top\(offset\)\.Right\(offset\)/);
});

test("gpuikit draws the start and the offset", () => {
  const rust = read("packages/workbench-gpuikit/src/components_chrome.rs");
  const body = rust.slice(rust.indexOf("pub struct ChromeBell {"), rust.indexOf("pub struct ChromeBellCount {"));
  assert.match(body, /\.ml\(self\.look\.step\("u-1"\)\)/);
  assert.match(body, /div\(\)\.absolute\(\)\.top\(offset\)\.right\(offset\)/);
});
