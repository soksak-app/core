// Checks the folder grant declarations: sidecar.json declares grant true for a sidecar that serves grant requests, and plugin.json
// declares each grant as a dependency sidecar and a global folder setting (docs/spec/sidecars.md#folder-grant).
import assert from "node:assert/strict";
import test from "node:test";
import { validateManifest, validateSidecar } from "../index.js";

const pageOf = (...items) => [{ id: "probe", label: "Probe", description: "Probe settings.", sections: [{ id: "main", label: "Main", items }] }];
const folder = { component: "Folder", key: "assets", label: "자산 폴더", command: "assets.choose", default: "~/assets", scope: "global" };
const card = {
  id: "probe", maker: "soksak", name: "Probe", description: "검사용 표면.", mark: "p", icon: "<path/>",
  surface: { composition: { kind: "view", page: "ui/page.html", regions: [{ name: "page", kind: "document", input: "native" }], overlays: [] } },
  dependencies: { "@scope/sidecar-files": "^0.0.13" },
  settings: pageOf(folder),
};

test("a sidecar that serves folder grant requests declares grant true", () => {
  const declaration = { executable: "build/worker", displayName: "soksak://sidecar/probe", protocol: 1, grant: true };
  assert.equal(validateSidecar(declaration), declaration);
  for (const grant of [false, null, "true", 1]) {
    assert.throws(() => validateSidecar({ ...declaration, grant }), /grant must be true/);
  }
});

test("a plugin grant names a dependency sidecar and a global folder setting", () => {
  const manifest = { ...card, grants: [{ sidecar: "@scope/sidecar-files", setting: "assets" }] };
  assert.equal(validateManifest(manifest).grants.length, 1);
});

test("a plugin grant refuses an unknown member, a sidecar that is not a dependency, a setting that is not a global folder, and a repeated pair", () => {
  const grant = { sidecar: "@scope/sidecar-files", setting: "assets" };
  assert.throws(() => validateManifest({ ...card, grants: [{ ...grant, operations: ["list"] }] }), /unknown field operations/);
  assert.throws(() => validateManifest({ ...card, grants: [{ ...grant, sidecar: "@scope/other" }] }), /is not a dependency/);
  assert.throws(() => validateManifest({ ...card, grants: [{ ...grant, setting: "missing" }] }), /is not a global folder setting/);
  const local = { ...folder, scope: undefined };
  assert.throws(() => validateManifest({ ...card, settings: pageOf(local), grants: [grant] }), /is not a global folder setting/);
  assert.throws(() => validateManifest({ ...card, grants: [grant, grant] }), /is repeated/);
});
