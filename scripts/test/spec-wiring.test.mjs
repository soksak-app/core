// The page mounts a spec composition through the host of the spec surfaces (spec-host.js) and not as a view, serves the calls ui.* of a
// service through it, makes its surfaces inert when the view process of the service ends, and runs the events of the tree on the service
// with ui {surface, revision} (docs/spec/plugin-ui.md#events-of-the-tree). The functional parts are in spec-host.test.mjs; this test
// holds the joints of the page that need a running host.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const read = (name) => readFileSync(new URL(`../../packages/workbench/${name}`, import.meta.url), "utf8");

test("mountSurfaceNow mounts a spec composition with the spec host before it requires a view composition", () => {
  const text = read("surface-modules.js");
  const spec = text.indexOf('if (surface?.composition?.kind === "spec") return mountSpecSurface(slot, surface, onState, registered);');
  const view = text.indexOf('if (surface?.composition?.kind !== "view") throw new TypeError');
  assert.ok(spec > 0 && spec < view);
});

test("a call ui.* of a view goes to the spec host, and the end of the view process of a service makes its spec surfaces inert", () => {
  const text = read("surface-modules.js");
  assert.match(text, /const specCall = \(command, params\) => specHost\(\)\.call\(command, params, surface\.pluginId, isServiceSurface\(surface\.surfaceId\), push\);/);
  assert.match(text, /return answerViewCall\(event, \{ \.\.\.receivedOptions, specCall \}\);/);
  // The router of the view calls routes each call ui.* to specCall (docs/spec/native-surfaces.md#view-call-names).
  const router = readFileSync(new URL("../../packages/plugin-api/view-answer.js", import.meta.url), "utf8");
  assert.match(router, /case "ui\.on":\n    case "ui\.state":\n    case "ui\.patch":\n    case "ui\.rows\.reply":\n    case "ui\.scroll":\n[^\n]*\n      return specCall\(command, params\);/);
  assert.match(text, /if \(isServiceSurface\(surface\.surfaceId\)\) specHost\(\)\.serviceEnded\(surface\.pluginId\);/);
});

test("the event of a spec surface carries ui {surface, revision} to the service of its plugin", () => {
  assert.match(read("exposure.js"), /return answer\("command\.run", \{ \.\.\.commandRequest\(name, params, service, undefined, \{ kind: "surface", surface: caller \}\), ui: marks \}\);/);
});

test("the surface of a spec composition carries the address of its spec in the release of the plugin", () => {
  assert.match(read("environment.js"), /spec: specSourceOf\(name, manifest\.ui\)/);
});

test("the slot of a spec surface is no native view", () => {
  assert.match(read("plane.js"), /if \(surface\.composition\?\.kind === "spec"\) delete slot\.dataset\.nativeSurface;\n  else setData\(slot, "nativeSurface", "view"\);/);
});
