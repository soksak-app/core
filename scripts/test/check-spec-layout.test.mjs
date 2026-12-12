// The check of hand layout in the spec surface renderers (scripts/check-spec-layout.mjs, F2183): a layout call outside a generated block
// and outside a named adapter is a finding in each language, a comment is no code, and the renderers of the repository hold none.
import assert from "node:assert/strict";
import test from "node:test";
import { ADAPTERS, auditRenderer, auditSpecLayout } from "../check-spec-layout.mjs";

test("a layout call of a renderer outside a generated block and an adapter is a finding in each language", () => {
  const js = auditRenderer("packages/workbench/spec-surface.js", "export function draw(el) {\n  el.style.flex = \"1 1 0\";\n}\n");
  assert.equal(js.length, 1);
  assert.equal(js[0].line, 2);
  assert.match(js[0].what, /lays out by hand \(\.style\.flex\) in draw/);
  const go = auditRenderer("packages/workbench-mygo/src/spec_host.go", "func (s *Shell) drawSpec(c *ui.Context) {\n\tui.Column(c).Grow(1)\n}\n");
  assert.equal(go.length, 1);
  assert.match(go[0].what, /in drawSpec/);
  const rust = auditRenderer("packages/workbench-gpuikit/src/spec_surface.rs", "pub fn root() -> Div {\n    div().size_full()\n}\n");
  assert.equal(rust.length, 1);
  assert.match(rust[0].what, /\.size_full\(/);
});

test("a generated block, a comment and a named adapter hold no finding", () => {
  const generated = "// generated:begin genericRow by scripts/generate-components.mjs\nfn render() { div().flex() }\n// generated:end genericRow\n";
  assert.deepEqual(auditRenderer("packages/workbench-gpuikit/src/components_spec.rs", generated), []);
  assert.deepEqual(auditRenderer("packages/workbench-gpuikit/src/spec_surface.rs", "// div().flex_1() is drawn by the component\n/* .w_full()\n.h_full() */\n"), []);
  const adapter = Object.keys(ADAPTERS["packages/workbench-gpuikit/src/components_spec.rs"])[0];
  assert.deepEqual(auditRenderer("packages/workbench-gpuikit/src/components_spec.rs", `pub fn ${adapter}() {\n    div().relative().w_full()\n}\n`), []);
});

test("the spec surface renderers of the repository lay out no node by hand", () => {
  assert.deepEqual(auditSpecLayout(), []);
});
