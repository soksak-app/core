import assert from "node:assert/strict";
import test from "node:test";
import {
  PAGE_IMPORTS, checkReferences, checkSidebarReferences, modulePath, pageImports, settingDeclarations, validateEnvironment, validateManifest,
  validateReleaseFiles, validateSidebars, validateSidecar,
} from "../index.js";

const pageOf = (...items) => [{ id: "probe", label: "Probe", description: "Probe settings.", sections: [{ id: "main", label: "Main", items }] }];
const card = {
  id: "probe", maker: "soksak", name: "Probe", description: "검사용 표면.", mark: "p", icon: "<path/>",
  surface: { composition: { kind: "view", page: "ui/page.html", regions: [{ name: "page", kind: "document", input: "native" }], overlays: [] } }, dependencies: { "@scope/sidecar-worker": "^1.2.0" },
  settings: pageOf({ component: "Segmented", key: "cursor.shape", label: "커서 모양", default: "block", values: [{ value: "block", label: "블록" }, { value: "beam", label: "빔" }] }),
};
const side = {
  id: "side", maker: "soksak", name: "Side", description: "검사용 섹션.", sections: [{ id: "side.list", name: "List", composition: { kind: "view", page: "ui/page.html" }, height: "fill" }],
  exposes: { status: [{ name: "side.list", description: "검사용 상태.", schema: { type: "object" } }] },
};
const environment = () => ({
  runtime: "runtime",
  workspace: {
    focus: "main",
    grid: {
      root: {
        cut: "x",
        kids: [
          { share: 0.2, node: { card: "left", width: 190, fixed: true } },
          { share: 0.8, node: { card: "main", tabs: [{ plugin: "probe", title: "p 1" }] } },
        ],
      },
    },
  },
  sidebars: {
    sets: [{ id: "set-side", title: "Side", sections: ["side.list"], layout: "list" }],
    links: [{ place: "left", plugin: null, set: "set-side" }, { place: "window-right", plugin: "probe", set: "set-side" }],
  },
  settings: { probe: { "cursor.shape": "block" } },
});

test("a manifest with a page surface or with sections only is accepted", () => {
  assert.equal(validateManifest(card).id, card.id);
  assert.equal(validateManifest(side).id, side.id);
  assert.equal(validateManifest({ ...side, sections: [{ ...side.sections[0], height: 120 }] }).sections[0].height, 120);
  assert.equal(validateManifest({ ...card, preview: { ink: "--surface-fg" } }).preview.ink, "--surface-fg");
  // The range has the same format as sok: `*`, `>=x.y.z` with only a lower bound, and `>=x.y.z <a.b.c` with an upper bound (docs/spec/installation.md).
  for (const range of ["*", ">=0.0.6", ">=0.0.2 <0.1.0", "^1.2.0", "~1.2.0", "1.2.0"]) {
    assert.equal(validateManifest({ ...card, dependencies: { "@scope/sidecar-worker": range } }).dependencies["@scope/sidecar-worker"], range);
  }
  const address = (value) => ({ ...card, settings: pageOf({ component: "Text", key: "home", label: "홈 주소", kind: "address", default: value }) });
  assert.equal(settingDeclarations(address(""))["probe.home"].default, "");
  assert.equal(settingDeclarations(address("https://example.com/start"))["probe.home"].default, "https://example.com/start");
  assert.deepEqual(settingDeclarations(card)["probe.cursor.shape"].values, ["block", "beam"]);
  const background = { sidecar: "@scope/sidecar-worker", operation: "open" };
  assert.equal(validateManifest({ ...card, surface: { composition: { kind: "view", page: "ui/page.html", regions: [{ name: "page", kind: "document", input: "native" }], overlays: [] } }, background }).background.operation, "open");
  const withSettings = { ...background, settings: { shape: "cursor.shape" } };
  assert.deepEqual(validateManifest({ ...card, surface: { composition: { kind: "view", page: "ui/page.html", regions: [{ name: "page", kind: "document", input: "native" }], overlays: [] } }, background: withSettings }).background.settings, { shape: "cursor.shape" });
});

test("a manifest is rejected for each invalid field", () => {
  const cases = [
    [{ ...card, id: "Probe" }, /invalid id/],
    [{ ...card, id: "core" }, /plugin id core is reserved for the core root/],
    [{ ...card, name: "" }, /name is required/],
    [{ ...card, extra: 1 }, /unknown field extra/],
    [{ ...card, surface: { url: "https://a" } }, /unknown field url/],
    [{ ...card, surface: { url: "https://a", composition: { kind: "view", page: "ui/page.html", regions: [{ name: "page", kind: "document", input: "native" }], overlays: [] } } }, /unknown field url/],
    [{ ...card, surface: {} }, /surface requires a composition/],
    [{ ...card, surface: { module: "ui/probe.js" } }, /surface module is removed/],
    [{ ...card, home: "https://example.com" }, /unknown field home/],
    [{ ...card, settings: pageOf({ component: "Text", key: "home", label: "홈 주소", kind: "address", default: "file:///etc" }) }, /address default/],
    [{ ...card, settings: pageOf({ component: "Text", key: "home", label: "홈 주소", kind: "address", default: "https:///" }) }, /address default/],
    [{ ...card, settings: pageOf({ component: "Text", key: "home", label: "홈 주소", kind: "address", default: "", maxLength: 9 }) }, /unknown field maxLength/],
    [{ ...card, surface: { module: "../x.js", composition: { kind: "view", page: "ui/page.html", regions: [{ name: "page", kind: "document", input: "native" }], overlays: [] } } }, /surface module is removed/],
    [{ ...card, surface: { module: "../x.js", composition: { kind: "view", page: "ui/page.html", regions: [{ name: "page", kind: "document", input: "native" }], overlays: [] } } }, /surface module is removed/],
    [{ ...card, mark: undefined }, /mark is required/],
    [{ ...card, icon: undefined }, /icon is required/],
    [{ ...side, sections: [{ id: "other.list", name: "x" }] }, /must be side.<name>/],
    [{ ...side, sections: [side.sections[0], side.sections[0]] }, /duplicate section/],
    [{ ...side, sections: [{ id: "side.list", name: "List" }] }, /section side.list requires composition/],
    [{ ...side, sections: [{ ...side.sections[0], fill: "yes" }] }, /section side.list fill is removed; a section takes composition and height/],
    [{ ...side, sections: [{ id: "side.list", name: "List", module: "ui/list.js" }] }, /section side.list module is removed/],
    [{ ...side, sections: [{ ...side.sections[0], actions: [{ icon: "plus", label: "Add", command: "side.add" }] }] }, /section side.list actions is removed; a section takes composition and height/],
    [{ id: "empty", maker: "soksak", name: "Empty", description: "빈 플러그인." }, /surface, sections, a service, tab overlays or contributes/],
    [{ id: "side", maker: "soksak", name: "Side", description: "검사용 섹션.", dependencies: { "@scope/sidecar-worker": "^1.2.0" } }, /dependencies require a surface, sections, a service, tab overlays or contributes/],
    [{ ...card, dependencies: { Worker: "^1.2.0" } }, /dependencies: Worker is not a sidecar or plugin name/],
    [{ ...card, dependencies: ["@scope/sidecar-worker"] }, /dependencies must map sidecars and plugins to version ranges/],
    [{ ...card, dependencies: { "@scope/sidecar-worker": "**" } }, /dependencies @scope\/sidecar-worker: invalid range \*\*/],
    [{ ...card, dependencies: { "@scope/sidecar-worker": ">=" } }, /invalid range >=/],
    [{ ...card, dependencies: { "@scope/sidecar-worker": ">=0.0" } }, /invalid range >=0.0/],
    [{ ...card, dependencies: { "@scope/sidecar-worker": "^1.02.0" } }, /invalid range \^1.02.0/],
    [{ ...card, dependencies: { "@scope/sidecar-worker": ">=2.0.0 <1.0.0" } }, /invalid range >=2.0.0 <1.0.0/],
    [{ ...card, sidecars: ["@scope/sidecar-worker"] }, /unknown field sidecars/],
    [{ ...card, preview: { ink: "red" } }, /preview.ink must be a theme token/],
    [{ ...card, preview: { ink: "--rail", fill: "--bg" } }, /unknown field fill/],
    [{ ...side, preview: { ink: "--rail" } }, /preview requires a surface/],
    [{ ...card, background: { sidecar: "@scope/sidecar-worker", open: { operation: "open" } } }, /unknown field open/],
    [{ ...card, background: { sidecar: "@scope/sidecar-worker" } }, /operation must be a non-empty string/],
    [{ ...card, background: { sidecar: "@scope/sidecar-worker", operation: "" } }, /operation must be a non-empty string/],
    [{ ...card, background: { sidecar: "@scope/sidecar-other", operation: "open" } }, /sidecar must be declared/],
    [{ ...card, background: { sidecar: "@scope/sidecar-worker", operation: "open", settings: [] } }, /settings must map request fields/],
    [{ ...card, background: { sidecar: "@scope/sidecar-worker", operation: "open", settings: { program: "absent" } } }, /setting absent is not declared/],
    [{ ...card, background: { sidecar: "@scope/sidecar-worker", operation: "open", settings: { operation: "cursor.shape" } } }, /cannot replace operation/],
    [{ ...card, settings: pageOf({ component: "Segmented", key: "cursor.shape", label: "이름", default: "block", values: [{ value: "block", label: "블록" }, { value: "block", label: "블록" }] }) }, /distinct/],
    [{ ...card, settings: pageOf({ component: "Number", key: "cursor.shape", label: "이름", default: 1, min: 2, max: 3 }) }, /default and bounds/],
    [{ ...card, settings: pageOf({ component: "Text", key: "font.family", label: "이름", kind: "text", default: "", maxLength: 8 }) }, /string default and maxLength/],
    [{ ...card, settings: pageOf({ component: "Text", key: "font.family", label: "이름", kind: "text", default: "too long", maxLength: 3 }) }, /string default and maxLength/],
    [{ ...card, settings: pageOf({ component: "Text", key: "font.family", label: "글꼴", kind: "text", default: "Mono", maxLength: 0 }) }, /string default and maxLength/],
    [{ ...card, settings: pageOf({ component: "Text", key: "font.family", label: "글꼴", kind: "text", default: "Mono", maxLength: 8, values: [] }) }, /unknown field values/],
  ];
  for (const [manifest, message] of cases) assert.throws(() => validateManifest(manifest), message);
});

test("surface composition declarations are complete and fail closed", () => {
  const documentRegion = { name: "page", kind: "document", input: "native" };
  const imageRegion = {
    name: "view", kind: "image", sidecar: "@scope/sidecar-worker", present: "copy", input: "dom",
  };
  const hybrid = (regions = [documentRegion], overlays = []) => ({
    ...card, surface: { composition: { kind: "view", page: "ui/page.html", regions, overlays } },
  });
  assert.equal(validateManifest(hybrid()).surface.composition.kind, "view");
  assert.equal(validateManifest(hybrid([imageRegion])).surface.composition.regions[0].sidecar, "@scope/sidecar-worker");
  assert.equal(validateManifest(hybrid([{ ...imageRegion, present: "lease" }])).surface.composition.regions[0].present, "lease");

  const cases = [
    [{ ...card, surface: { ...card.surface, composition: { kind: "other" } } }, /composition kind must be view/],
    [{ ...card, surface: { ...card.surface, composition: { kind: "dom" } } }, /kind dom is removed/],
    [{ ...card, surface: { ...card.surface, composition: { kind: "hybrid", regions: [documentRegion], overlays: [] } } }, /kind hybrid is removed/],
    [hybrid([]), /regions must be a non-empty array/],
    [hybrid([{ ...documentRegion, input: "dom" }]), /document input must be native/],
    [hybrid([{ ...imageRegion, input: "native" }]), /image input must be dom/],
    [hybrid([{ ...imageRegion, sidecar: "@scope/sidecar-other" }]), /sidecar must be declared/],
    [hybrid([{ ...imageRegion, present: undefined }]), /image present must be copy or lease/],
    [hybrid([{ ...imageRegion, present: "move" }]), /image present must be copy or lease/],
    [hybrid([{ ...documentRegion, present: "lease" }]), /unknown field present/],
    [hybrid([{ ...imageRegion, fallback: "--surface" }]), /unknown field fallback/],
    [hybrid([{ ...documentRegion, extra: true }]), /unknown field extra/],
    [hybrid([documentRegion, { ...documentRegion }]), /duplicate name page/],
    [hybrid([documentRegion], ["page"]), /duplicate name page/],
    [hybrid([documentRegion], ["Bad Name"]), /invalid overlay name/],
  ];
  for (const [manifest, message] of cases) assert.throws(() => validateManifest(manifest), message);
});

test("a view composition declares its page and no module", () => {
  const view = (composition, extra = {}) => ({ ...card, surface: { composition, ...extra } });
  const documentRegion = { name: "page", kind: "document", input: "native" };
  const imageRegion = { name: "view", kind: "image", sidecar: "@scope/sidecar-worker", present: "copy", input: "dom" };
  assert.deepEqual(validateManifest(view({ kind: "view", page: "ui/page.html" })).surface.composition,
    { kind: "view", page: "ui/page.html" });
  assert.equal(validateManifest(view({ kind: "view", page: "page.html", regions: [documentRegion], overlays: ["menu"] })).surface.composition.overlays[0], "menu");
  assert.equal(validateManifest(view({ kind: "view", page: "ui/page.html", regions: [imageRegion] })).surface.composition.regions[0].sidecar, "@scope/sidecar-worker");
  assert.equal(validateManifest(view({ kind: "view", page: "ui/page.html", overlays: [] })).surface.composition.overlays.length, 0);
  const cases = [
    [view({ kind: "view", page: "ui/page.html" }, { module: "ui/probe.js" }), /surface module is removed/],
    [view({ kind: "view" }), /view composition requires page/],
    [view({ kind: "view", page: "/ui/page.html" }), /page must be a path inside the plugin release that ends in .html/],
    [view({ kind: "view", page: "../page.html" }), /page must be a path inside the plugin release that ends in .html/],
    [view({ kind: "view", page: "ui//page.html" }), /page must be a path inside the plugin release that ends in .html/],
    [view({ kind: "view", page: "ui/./page.html" }), /page must be a path inside the plugin release that ends in .html/],
    [view({ kind: "view", page: "ui/page.js" }), /page must be a path inside the plugin release that ends in .html/],
    [view({ kind: "view", page: "ui/.binary/page.html" }), /page must be a path inside the plugin release that ends in .html/],
    [view({ kind: "view", page: "ui/page.html", regions: [] }), /regions must be a non-empty array/],
    [view({ kind: "view", page: "ui/page.html", regions: [{ ...documentRegion, input: "dom" }] }), /document input must be native/],
    [view({ kind: "view", page: "ui/page.html", overlays: "menu" }), /overlays must be an array/],
    [view({ kind: "view", page: "ui/page.html", module: "ui/x.js" }), /unknown field module/],
    [{ ...card, surface: { composition: { kind: "view", page: "ui/page.html", regions: [documentRegion], overlays: [] }, module: "ui/probe.js" } }, /surface module is removed/],
  ];
  for (const [manifest, message] of cases) assert.throws(() => validateManifest(manifest), message);
});

test("an environment is accepted and its references are checked against manifests", () => {
  const value = environment();
  assert.equal(validateEnvironment(value), value);
  checkReferences(value, [card, side]);
});

test("an environment without a runtime is accepted: a host without a main page has no runtime module", () => {
  const value = environment();
  delete value.runtime;
  assert.equal(validateEnvironment(value), value);
});

test("an environment is rejected for each invalid field", () => {
  const cases = [
    [(e) => { e.runtime = "../runtime"; }, /runtime must be a directory/],
    [(e) => { e.runtime = ""; }, /runtime must be a directory/],
    [(e) => { e.runtime = null; }, /runtime must be a directory/],
    [(e) => { e.plugins = ["@scope/plugin-probe"]; }, /unknown field plugins/],
    [(e) => { e.workspace.focus = "left"; }, /environment.json: workspace.focus must name a content card/],
    [(e) => { e.workspace.grid.root.kids[1].node.tabs = {}; }, /environment.json: card main tabs must be an array/],
    // A content card declares its tabs, an empty list for an empty card, so that no grid card becomes a card without data (F1148-2).
    [(e) => { delete e.workspace.grid.root.kids[1].node.tabs; }, /environment.json: card main is a content card and declares tabs/],
    [(e) => { e.sidebars.links[0].set = "missing"; }, /known set/],
    [(e) => { e.sidebars.links[0].set = null; }, /known set/],
    [(e) => { e.sidebars.sets.push(e.sidebars.sets[0]); }, /duplicate set/],
    [(e) => { delete e.sidebars.sets[0].layout; }, /set set-side layout must be list or tabs/],
    [(e) => { e.sidebars.sets[0].layout = "grid"; }, /set set-side layout must be list or tabs/],
    [(e) => { e.workspace.grid.root.kids[0].node.width = "190"; }, /width must be a finite positive number/],
    [(e) => { e.workspace.grid.root.kids[0].node.width = 0; }, /width must be a finite positive number/],
    [(e) => { e.workspace.grid.root.kids[0].node.width = -190; }, /width must be a finite positive number/],
    [(e) => { e.workspace.grid.root.kids[0].node.width = Infinity; }, /width must be a finite positive number/],
    // The sides of the window are reserved card ids of the window sidebars, which hold no tabs and the size of their axis
    // (docs/spec/external-sidebars.md).
    [(e) => { e.workspace.grid.root.kids[0].node.tabs = [{ plugin: "probe", title: "p 2" }]; }, /environment.json: card left is a window sidebar and declares no tabs/],
    [(e) => { e.workspace.grid.root.kids.push({ share: 0, node: { card: "top", tabs: [{ plugin: "probe", title: "p 2" }] } }); }, /environment.json: card top is a window sidebar and declares no tabs/],
    [(e) => { e.workspace.grid.root.kids.push({ share: 0, node: { card: "bottom", width: 80 } }); }, /environment.json card bottom: unknown field width/],
    [(e) => { e.workspace.grid.root.kids[0].node.height = 80; }, /environment.json card left: unknown field height/],
    [(e) => { e.workspace.grid.root.kids[1].node.height = 80; }, /environment.json card main: unknown field height/],
    [(e) => { e.workspace.grid.root.kids.push({ share: 0, node: { card: "top", height: 0 } }); }, /environment.json: card top height must be a finite positive number/],
  ];
  for (const [change, message] of cases) {
    const value = environment();
    change(value);
    assert.throws(() => validateEnvironment(value), message);
  }
});

test("a top or bottom window sidebar card of the environment declares its height (docs/spec/external-sidebars.md)", () => {
  const value = environment();
  value.workspace.grid.root.kids.push({ share: 0, node: { card: "top", height: 96, fixed: true } }, { share: 0, node: { card: "bottom", fixed: true } });
  assert.doesNotThrow(() => validateEnvironment(value));
});

test("a content card of the environment may declare no tab, and a new space starts with it empty (F1148-2)", () => {
  const value = environment();
  value.workspace.grid.root.kids[1].node.tabs = [];
  assert.equal(validateEnvironment(value), value);
});

test("environment setting values are checked against the owning manifest", () => {
  const value = environment();
  value.settings.probe["cursor.shape"] = "underline";
  assert.throws(() => checkReferences(value, [card, side]), /not declared/);
});

test("references to missing sections, surfaceless tabs and repeated ids are rejected", () => {
  const cases = [
    [(e) => { e.workspace.grid.root.kids[1].node.tabs[0].plugin = "side"; }, /tab plugin side has no surface/],
    [(e) => { e.sidebars.sets[0].sections.push("side.missing"); }, /unknown section side.missing/],
  ];
  for (const [change, message] of cases) {
    const value = environment();
    change(value);
    assert.throws(() => checkReferences(value, [card, side]), message);
  }
  assert.throws(() => checkReferences(environment(), [card, side, { ...side }]), /same id/);
});

test("an environment does not list sidecars; plugins declare them", () => {
  assert.throws(() => validateEnvironment({ ...environment(), sidecars: ["@scope/sidecar-worker"] }), /sidecars must be true or false/);
});

test("a sidecar manifest names an executable inside its package and a protocol version", () => {
  const sidecar = { executable: "build/worker", displayName: "soksak://sidecar/probe", protocol: 1 };
  assert.equal(validateSidecar(sidecar), sidecar);
  const cases = [
    [{ ...sidecar, name: "worker" }, /unknown field name/],
    [{ ...sidecar, executable: "../worker" }, /executable must be a path inside the package/],
    [{ ...sidecar, executable: "/bin/sh" }, /executable must be a path inside the package/],
    [{ ...sidecar, protocol: 2 }, /protocol must be 1/],
    [[], /expected an object/],
  ];
  for (const [value, message] of cases) assert.throws(() => validateSidecar(value), message);
});

test("a declared executable path names no extension .exe, which Windows adds", () => {
  const inputs = Object.fromEntries(["output", "write", "resize", "selection", "viewport", "theme"].map((kind) => [kind, `sidecar.worker.${kind}`]));
  const sidecar = {
    executable: "build/worker", displayName: "soksak://sidecar/probe", protocol: 1,
    replay: { role: "worker", executable: "build/replay", inputs },
    helpers: [{ name: "@scope/helper", executable: "build/helper" }],
  };
  assert.equal(validateSidecar(sidecar), sidecar);
  const cases = [
    [{ ...sidecar, executable: "build/worker.exe" }, "sidecar.json: executable build/worker.exe names the extension .exe, which Windows adds"],
    [{ ...sidecar, replay: { ...sidecar.replay, executable: "build/replay.EXE" } }, "sidecar.json: replay.executable build/replay.EXE names the extension .exe, which Windows adds"],
    [{ ...sidecar, helpers: [{ name: "@scope/helper", executable: "build/helper.Exe" }] }, "sidecar.json: helpers[0].executable build/helper.Exe names the extension .exe, which Windows adds"],
  ];
  for (const [value, message] of cases) assert.throws(() => validateSidecar(value), { message });
});

test("a sidecar display name is one declared logical identity component", () => {
  const sidecar = { executable: "build/worker", protocol: 1, displayName: "soksak://sidecar/vt" };
  assert.equal(validateSidecar(sidecar), sidecar);
  const { displayName: omitted, ...withoutDisplayName } = sidecar;
  assert.equal(omitted, "soksak://sidecar/vt");
  assert.throws(() => validateSidecar(withoutDisplayName), /displayName must be soksak:\/\/sidecar\/ followed by one lowercase identifier/);
  for (const displayName of ["soksak://plugin/vt", "soksak://sidecar/", "soksak://sidecar/vt/child", "soksak://sidecar/../vt", "soksak://sidecar/Vt", "soksak://sidecar/vt name", ""]) {
    assert.throws(() => validateSidecar({ ...sidecar, displayName }), /displayName must be soksak:\/\/sidecar\/ followed by one lowercase identifier/);
  }
  for (const displayName of [null, 1, {}]) {
    assert.throws(() => validateSidecar({ ...sidecar, displayName }), /displayName must be soksak:\/\/sidecar\/ followed by one lowercase identifier/);
  }
});

test("a persistent sidecar declares its transport explicitly", () => {
  const declaration = { executable: "build/worker", displayName: "soksak://sidecar/probe", protocol: 1, transport: "persistent" };
  assert.equal(validateSidecar(declaration), declaration);
  for (const transport of [null, "tcp", "stdio", 1]) {
    assert.throws(() => validateSidecar({ ...declaration, transport }), /transport must be persistent/);
  }
});

test("a sidecar that starts processes for surfaces declares processes true", () => {
  const declaration = { executable: "build/worker", displayName: "soksak://sidecar/probe", protocol: 1, processes: true };
  assert.equal(validateSidecar(declaration), declaration);
  for (const processes of [false, null, "true", 1]) {
    assert.throws(() => validateSidecar({ ...declaration, processes }), /processes must be true/);
  }
});

test("a sidecar manifest may include optional helpers with name and executable", () => {
  const base = { executable: "build/worker", displayName: "soksak://sidecar/probe", protocol: 1 };
  const withHelpers = {
    ...base,
    helpers: [
      { name: "@scope/helper", executable: "build/ptyd" },
      { name: "lib-shared", executable: "dist/helper" },
    ],
  };
  assert.equal(validateSidecar(withHelpers), withHelpers);
});

test("a sidecar helpers field is rejected for invalid cases", () => {
  const base = { executable: "build/worker", displayName: "soksak://sidecar/probe", protocol: 1 };
  const cases = [
    [{ ...base, helpers: [{ name: "@scope/helper", executable: "build/ptyd", extra: "field" }] }, /unknown field extra/],
    [{ ...base, helpers: [{ name: "lib-shared" }] }, /executable must be a path inside the helper folder/],
    [{ ...base, helpers: [{ executable: "build/helper" }] }, /name must be a package\.json name/],
    [{ ...base, helpers: [{ name: "Bad Name", executable: "build/helper" }] }, /name must be a package\.json name/],
    [{ ...base, helpers: [{ name: "lib-shared", executable: "/bin/helper" }] }, /must be a path inside the helper folder/],
    [{ ...base, helpers: [{ name: "lib-shared", executable: "../helper" }] }, /must be a path inside the helper folder/],
    [{ ...base, helpers: [
      { name: "@scope/helper", executable: "build/ptyd" },
      { name: "lib-shared", executable: "build/ptyd" },
    ] }, /ptyd is declared twice/],
    [{ ...base, helpers: [{ name: "lib-shared", executable: "dist/worker" }] }, /worker is declared twice/],
    [{ ...base, helpers: [{ package: "lib-shared", executable: "build/helper" }] }, /unknown field package/],
  ];
  for (const [value, message] of cases) assert.throws(() => validateSidecar(value), message);
});

test("page imports resolve inside the staged layout", () => {
  assert.equal(PAGE_IMPORTS["soksak"], "/modules/soksak/dist/index.js");
  assert.equal(PAGE_IMPORTS["@soksak/runtime"], "/runtime/index.js");
  // A plugin page hashes the screen message of its sidecar with the screen hash (docs/spec/persistent-services.md#screen-message).
  assert.equal(PAGE_IMPORTS["@soksak/plugin-api/screen-hash"], "/modules/@soksak/plugin-api/screen-hash.js");
  // Shared modules of extension points come from /shared/<plugin id>.<point>/<specifier>.js (docs/spec/plugins.md#extension-points).
  assert.equal(PAGE_IMPORTS["@soksak/shared/"], "/shared/");
  assert.equal(modulePath("@scope/name", "ui/page.html"), "modules/@scope/name/ui/page.html");
  assert.throws(() => { PAGE_IMPORTS.extra = "/x.js"; }, TypeError);
});

test("a page's import map is read only when the page declares exactly one", () => {
  const map = `<script type="importmap">\n${JSON.stringify({ imports: PAGE_IMPORTS })}\n</script>`;
  assert.deepEqual(pageImports(`<title>x</title>${map}<script type="module"></script>`), { ...PAGE_IMPORTS });
  assert.throws(() => pageImports("<title>x</title>"), /found 0/);
  assert.throws(() => pageImports(map + map), /found 2/);
});

test("string settings declare a bounded non-empty default and reject other values", () => {
  const manifest = { ...card, settings: pageOf({ component: "Text", key: "font.family", label: "글꼴", kind: "text", default: "D2Coding", maxLength: 16 }) };
  assert.equal(validateManifest(manifest).name, manifest.name);
  const declared = settingDeclarations(manifest)["probe.font.family"];
  assert.deepEqual([declared.type, declared.default, declared.maxLength], ["string", "D2Coding", 16]);
  const value = environment();
  value.settings.probe = { "font.family": "Menlo" };
  checkReferences(value, [manifest, side]);
  for (const invalid of ["", "a font family name that is too long", 3]) {
    value.settings.probe = { "font.family": invalid };
    assert.throws(() => checkReferences(value, [manifest, side]), /string value/);
  }
});

test("the exported sidebars validator applies the environment rules to stored sets and links", () => {
  const sidebars = () => ({
    sets: [{ id: "set-1", title: "묶음", sections: ["side.tree"], layout: "list" }],
    links: [{ place: "left", plugin: null, set: "set-1" }],
  });
  const manifests = [{ id: "side", sections: [{ id: "side.tree", name: "트리", module: "ui/tree.js" }] }];
  validateSidebars(sidebars(), "settings");
  checkSidebarReferences(sidebars(), manifests, "settings");
  for (const [change, error] of [
    [(s) => { s.sets[0].title = ""; }, /settings: set set-1 title must be 1 to 40 characters/],
    [(s) => { s.sets[0].title = "가".repeat(41); }, /title must be 1 to 40/],
    [(s) => { s.sets[0].sections.push("side.tree"); }, /set set-1 lists section side.tree twice/],
    [(s) => { s.sets[0].layout = "grid"; }, /layout must be list or tabs/],
    [(s) => { s.links[0].set = "set-9"; }, /known set/],
    [(s) => { s.extra = 1; }, /settings sidebars/],
  ]) {
    const value = sidebars();
    change(value);
    assert.throws(() => validateSidebars(value, "settings"), error);
  }
  const unknown = sidebars();
  unknown.sets[0].sections = ["side.gone"];
  assert.throws(() => checkSidebarReferences(unknown, manifests, "settings"), /settings: set set-1 names unknown section side.gone/);
});

test("a setting item requires a label and allows a description", () => {
  const withSetting = (item) => ({
    ...card,
    settings: pageOf({ component: "Segmented", key: "cursor.shape", default: "block", values: [{ value: "block", label: "블록" }, { value: "beam", label: "빔" }], ...item }),
  });
  validateManifest(withSetting({ label: "커서 모양", description: "입력 위치를 그리는 모양." }));
  assert.throws(() => validateManifest(withSetting({})), /page probe, section main, item 0: label must be 1 to 40 characters/);
  assert.throws(() => validateManifest(withSetting({ label: "" })), /label must be 1 to 40/);
  assert.throws(() => validateManifest(withSetting({ label: "가".repeat(41) })), /label must be 1 to 40/);
  assert.throws(() => validateManifest(withSetting({ label: "모양", description: "" })), /description must be 1 to 200/);
});

test("a Select takes two or more values and a Segmented takes two or three", () => {
  const values = (count) => Array.from({ length: count }, (_, i) => ({ value: `v${i}`, label: `값 ${i}` }));
  const withSetting = (component, count) => ({
    ...card,
    settings: pageOf({ component, key: "probe.value", label: "값", default: "v0", values: values(count) }),
  });
  validateManifest(withSetting("Select", 3));
  validateManifest(withSetting("Select", 2));
  assert.throws(() => validateManifest(withSetting("Select", 1)), /component Select takes 2 or more values/);
  validateManifest(withSetting("Segmented", 3));
  assert.throws(() => validateManifest(withSetting("Segmented", 4)), /component Segmented takes 2 or 3 values/);
});

test("a plugin manifest requires a description of 1 to 200 characters", () => {
  const { description, ...without } = card;
  assert.throws(() => validateManifest(without), /plugin probe: description must be 1 to 200 characters/);
  assert.throws(() => validateManifest({ ...card, description: "" }), /description must be 1 to 200/);
  assert.throws(() => validateManifest({ ...card, description: "가".repeat(201) }), /description must be 1 to 200/);
  assert.equal(validateManifest({ ...card, description: "검사용 표면." }).description, "검사용 표면.");
});

test("sidebar links allow independent window and card choices and reject repeats and reserved set ids", () => {
  const base = () => ({
    sets: [{ id: "set-1", title: "묶음", sections: [], layout: "list" }],
    links: [
      { place: "left", plugin: null, set: "set-1" },
      { place: "right", plugin: null, set: "set-1" },
      { place: "window-right", plugin: "side", set: "set-1" },
      { place: "window-left", plugin: "side", set: "set-1" },
      { place: "card-left", plugin: "side", set: "set-1" },
    ],
  });
  validateSidebars(base(), "settings");
  for (const [change, error] of [
    [(s) => { s.links.push({ place: "window-right", plugin: "side", set: "set-1" }); }, /settings: link window-right side appears twice/],
    [(s) => { s.links[0].set = null; }, /known set/],
    [(s) => { s.links[4].set = null; }, /known set/],
    [(s) => { s.links[4].plugin = null; }, /a card-left link names a plugin/],
    [(s) => { s.sets[0].id = "off"; s.links = []; }, /set id off is reserved/],
    [(s) => { s.sets[0].id = "inherit"; s.links = []; }, /set id inherit is reserved/],
  ]) {
    const value = base();
    change(value);
    assert.throws(() => validateSidebars(value, "settings"), error);
  }
});

test("references to plugins that are not loaded are kept without failing the load", () => {
  // When the probe is turned off or removed, the environment and the stored sidebars still point to it (docs/spec/plugins.md).
  const value = environment();
  value.sidebars.sets[0].sections.push("probe.tree");
  value.sidebars.links.push({ place: "card-left", plugin: "probe", set: "set-side" });
  checkReferences(value, [side]);
  checkSidebarReferences(value.sidebars, [side], "settings");
});

test("references to a loaded plugin still name its declared sections and surface", () => {
  const unknown = environment();
  unknown.sidebars.sets[0].sections.push("side.missing");
  assert.throws(() => checkReferences(unknown, [card, side]), /unknown section side.missing/);
  const surfaceless = environment();
  surfaceless.sidebars.links.push({ place: "card-left", plugin: "side", set: "set-side" });
  assert.throws(() => checkSidebarReferences(surfaceless.sidebars, [card, side], "settings"), /plugin side without a surface/);
  const tab = environment();
  tab.workspace.grid.root.kids[1].node.tabs[0].plugin = "side";
  assert.throws(() => checkReferences(tab, [card, side]), /tab plugin side has no surface/);
});

const point = {
  version: "1.0.0",
  schema: { type: "object", properties: { extensions: { type: "array", items: { type: "string" } } } },
  modules: { "@scope/library": "ui/vendor/library.js" },
};
const provider = { ...card, extends: { language: point } };
const contributor = {
  id: "tidy", maker: "soksak", name: "Tidy", description: "검사용 기여.",
  contributes: { "probe.language": [{ range: "^1.0.0", module: "ui/tidy.js", extensions: ["tidy"] }] },
  dependencies: { "@scope/plugin-probe": ">=0.0.1" },
};

test("a provider declares extension points and a contributor may consist of contributions only", () => {
  assert.equal(validateManifest(provider).extends.language.version, "1.0.0");
  assert.equal(validateManifest({ ...provider, extends: { language: { version: "2.1.0", schema: { type: "object" } } } }).extends.language.version, "2.1.0");
  assert.equal(validateManifest(contributor).contributes["probe.language"][0].module, "ui/tidy.js");
  assert.equal(validateManifest({ ...side, contributes: contributor.contributes }).contributes["probe.language"].length, 1);
});

test("extends is accepted with a surface or with sections and refused without either", () => {
  assert.equal(validateManifest({ ...side, extends: { language: point } }).extends.language.version, "1.0.0");
  assert.throws(
    () => validateManifest({ id: "bare", maker: "soksak", name: "Bare", description: "검사용 확장.", extends: { language: point } }),
    /extends requires a surface, sections, a service or tab overlays$/,
  );
});

test("extension points and contributions are rejected for each invalid field", () => {
  const item = contributor.contributes["probe.language"][0];
  for (const [manifest, error] of [
    [{ ...card, extends: [] }, /extends must be an object/],
    [{ ...card, extends: { Language: point } }, /invalid extension point Language/],
    [{ ...card, extends: { language: { ...point, version: "1.0" } } }, /extension point language version must be x.y.z/],
    [{ ...card, extends: { language: { ...point, schema: { type: "text" } } } }, /unknown schema type/],
    [{ ...card, extends: { language: { ...point, owner: "probe" } } }, /unknown field owner/],
    [{ ...card, extends: { language: { ...point, modules: { "@scope/library": "../library.js" } } } }, /extension point language module @scope\/library must be a JavaScript path inside the package/],
    [{ ...card, extends: { language: { ...point, modules: { "./library.js": "ui/library.js" } } } }, /extension point language module \.\/library\.js is not a bare specifier/],
    [{ ...contributor, contributes: [] }, /contributes must be an object/],
    [{ ...contributor, contributes: { language: [item] } }, /contributes language must be <plugin id>.<point>/],
    [{ ...contributor, contributes: { "tidy.language": [item] } }, /contributes to its own extension point tidy.language/],
    [{ ...contributor, contributes: { "probe.language": item } }, /contributes probe.language must be a non-empty array/],
    [{ ...contributor, contributes: { "probe.language": [] } }, /contributes probe.language must be a non-empty array/],
    [{ ...contributor, contributes: { "probe.language": [{ ...item, range: "latest" }] } }, /contributes probe.language item 1 range latest is invalid/],
    [{ ...contributor, contributes: { "probe.language": [{ ...item, module: "/tidy.js" }] } }, /contributes probe.language item 1 module must be a JavaScript path inside the package/],
    [{ id: "none", maker: "soksak", name: "None", description: "아무것도 없다." }, /a plugin requires a surface, sections, a service, tab overlays or contributes/],
    [{ id: "side", maker: "soksak", name: "Side", description: "검사용 섹션.", dependencies: { "@scope/sidecar-worker": "^1.2.0" } }, /dependencies require a surface, sections, a service, tab overlays or contributes/],
  ]) assert.throws(() => validateManifest(manifest), error, JSON.stringify(manifest).slice(0, 120));
});

test("a surface declares the schema of its tab parameters", () => {
  const params = { type: "object", properties: { path: { type: "string" } } };
  assert.deepEqual(validateManifest({ ...card, surface: { ...card.surface, params } }).surface.params, params);
  assert.throws(() => validateManifest({ ...card, surface: { ...card.surface, params: { type: "string" } } }),
    /surface params must be a schema of type object/);
  assert.throws(() => validateManifest({ ...card, surface: { ...card.surface, params: { type: "object", minimum: 1 } } }),
    /unknown field minimum/);
});

test("a surface that opens files declares extensions and a path parameter", () => {
  const params = { type: "object", properties: { path: { type: "string" } } };
  const opener = { ...card, surface: { ...card.surface, params, opens: { extensions: ["md", "txt"] } } };
  assert.deepEqual(validateManifest(opener).surface.opens.extensions, ["md", "txt"]);
  for (const [surface, error] of [
    [{ ...card.surface, opens: { extensions: ["md"] } }, /surface opens requires surface params with a string property path/],
    [{ ...card.surface, params: { type: "object" }, opens: { extensions: ["md"] } }, /surface opens requires surface params with a string property path/],
    [{ ...opener.surface, opens: { extensions: [] } }, /surface opens extensions must be a non-empty array/],
    [{ ...opener.surface, opens: { extensions: ["*"] } }, /surface opens extension \* must be lowercase letters and digits/],
    [{ ...opener.surface, opens: { extensions: [".md"] } }, /surface opens extension \.md must be lowercase letters and digits/],
    [{ ...opener.surface, opens: { extensions: ["MD"] } }, /surface opens extension MD must be lowercase letters and digits/],
    [{ ...opener.surface, opens: { extensions: ["md", "md"] } }, /surface opens extension md is repeated/],
    [{ ...opener.surface, opens: { extensions: ["md"], mime: [] } }, /unknown field mime/],
  ]) assert.throws(() => validateManifest({ ...card, surface }), error);
});

test("a surface names its save command among its declared commands", () => {
  const exposes = { commands: [{ name: "probe.save", description: "Saves.", params: { type: "object", properties: {} }, result: { type: "null" } }] };
  assert.equal(validateManifest({ ...card, exposes, surface: { ...card.surface, save: "probe.save" } }).surface.save, "probe.save");
  assert.throws(() => validateManifest({ ...card, exposes, surface: { ...card.surface, save: "probe.write" } }),
    /surface save must name a command declared in exposes/);
});

test("a sidecar manifest and a plugin manifest name the file of their event catalog inside the package", () => {
  const sidecar = { executable: "build/worker", displayName: "soksak://sidecar/probe", protocol: 1, events: "events.json" };
  assert.equal(validateSidecar(sidecar), sidecar);
  for (const events of ["../events.json", "/events.json", "", 7]) {
    assert.throws(() => validateSidecar({ ...sidecar, events }), /sidecar\.json: events must be a path inside the package/, `sidecar events ${events}`);
    assert.throws(() => validateManifest({ ...card, events }), /plugin\.json: events must be a path inside the package/, `plugin events ${events}`);
  }
  assert.equal(validateManifest({ ...card, events: "events.json" }).events, "events.json");
});

test("a sidecar manifest declares its replay executable with the role of its event files", () => {
  const inputs = {
    output: "sidecar.worker.read", write: "sidecar.worker.write", resize: "sidecar.worker.resize",
    selection: "sidecar.worker.selection", viewport: "sidecar.worker.viewport", theme: "sidecar.worker.theme",
  };
  const replay = { role: "worker", executable: "build/replay", inputs };
  const sidecar = { executable: "build/worker", displayName: "soksak://sidecar/probe", protocol: 1, replay };
  assert.equal(validateSidecar(sidecar), sidecar);
  const cases = [
    [{ ...sidecar, replay: "build/replay" }, /sidecar\.json: replay must be an object/],
    [{ ...sidecar, replay: { role: "worker", inputs } }, /sidecar\.json replay: executable must be a path inside the package/],
    [{ ...sidecar, replay: { ...replay, executable: "../replay" } }, /sidecar\.json replay: executable must be a path inside the package/],
    [{ ...sidecar, replay: { ...replay, executable: "/bin/replay" } }, /sidecar\.json replay: executable must be a path inside the package/],
    [{ ...sidecar, replay: { executable: "build/replay", inputs } }, /sidecar\.json replay: role must be a lowercase word/],
    [{ ...sidecar, replay: { ...replay, role: "Worker-1" } }, /sidecar\.json replay: role must be a lowercase word/],
    [{ ...sidecar, replay: { ...replay, extra: 1 } }, /sidecar\.json replay: unknown field extra/],
  ];
  for (const [value, message] of cases) assert.throws(() => validateSidecar(value), message);
});

test("the replay of a sidecar manifest names the event of each kind of replay input", () => {
  const inputs = {
    output: "sidecar.worker.read", write: "sidecar.worker.write", resize: "sidecar.worker.resize",
    selection: "sidecar.worker.selection", viewport: "sidecar.worker.viewport", theme: "sidecar.worker.theme",
  };
  const sidecar = (replayInputs) => ({ executable: "build/worker", displayName: "soksak://sidecar/probe", protocol: 1, replay: { role: "worker", executable: "build/replay", inputs: replayInputs } });
  const { theme, ...withoutTheme } = inputs;
  const cases = [
    [undefined, /sidecar\.json replay: inputs must be an object that names the event of each kind/],
    [withoutTheme, /sidecar\.json replay inputs: theme must be the name of an event of the layer sidecar, found undefined/],
    [{ ...inputs, theme: "page.theme" }, /sidecar\.json replay inputs: theme must be the name of an event of the layer sidecar, found "page\.theme"/],
    [{ ...inputs, pointer: "sidecar.worker.pointer" }, /sidecar\.json replay inputs: unknown field pointer/],
  ];
  for (const [value, message] of cases) assert.throws(() => validateSidecar(sidecar(value)), message);
  assert.equal(theme, "sidecar.worker.theme");
});

test("a surface may declare unload, which is validated when present, also beside background", () => {
  const bare = card.surface;
  // A surface without unload is a valid form; its tabs are never unloaded (undeclared) (docs/spec/plugins.md#memory-saver).
  assert.equal(validateManifest({ ...card, surface: bare }).surface.unload, undefined);
  assert.throws(() => validateManifest({ ...card, surface: { ...bare, unload: false } }),
    /plugin probe: surface unload must be \{format, maxBytes\} with positive integers/);
  assert.deepEqual(validateManifest({ ...card, surface: { ...bare, unload: { format: 1, maxBytes: 4096 } } }).surface.unload,
    { format: 1, maxBytes: 4096 });
  const background = { sidecar: "@scope/sidecar-worker", operation: "open" };
  assert.equal(validateManifest({ ...card, surface: bare, background }).surface.unload, undefined);
  // The background session keeps the session of an unloaded tab, so a plugin with background may declare unload (F2042-5-2).
  assert.deepEqual(validateManifest({ ...card, surface: { ...bare, unload: { format: 1, maxBytes: 1 } }, background }).surface.unload,
    { format: 1, maxBytes: 1 });
  assert.throws(() => validateManifest({ ...card, surface: { ...bare, unload: { format: 0, maxBytes: 1 } }, background }),
    /plugin probe: surface unload must be \{format, maxBytes\} with positive integers/);
  for (const value of [true, null, 1, {}, { format: 1 }, { maxBytes: 1 }, { format: 0, maxBytes: 1 }, { format: 1.5, maxBytes: 1 },
    { format: 1, maxBytes: 0 }, { format: 1, maxBytes: "1" }]) {
    assert.throws(() => validateManifest({ ...card, surface: { ...bare, unload: value } }),
      /plugin probe: surface unload must be \{format, maxBytes\} with positive integers/, JSON.stringify(value));
  }
  assert.throws(() => validateManifest({ ...card, surface: { ...bare, unload: { format: 1, maxBytes: 1, extra: 1 } } }), /unknown field extra/);
});

test("a plugin release refuses a file whose path has a .binary segment", () => {
  assert.deepEqual(validateReleaseFiles({ files: ["ui", "binary/app.js", ".binaryfoo/app.js"] }), ["ui", "binary/app.js", ".binaryfoo/app.js"]);
  assert.throws(() => validateReleaseFiles({ files: ["ui", ".binary"] }), /plugin release lists \.binary: the \.binary path is reserved for the binary store/);
  assert.throws(() => validateReleaseFiles({ files: ["ui/.binary/app.js"] }), /plugin release lists ui\/\.binary\/app\.js: the \.binary path is reserved for the binary store/);
});

// The dom composition kind is removed: the reader refuses it with an error that names the plugin and the manifest field.
test("a dom composition is refused with the plugin and the manifest field", () => {
  assert.throws(
    () => validateManifest({ ...card, surface: { composition: { kind: "dom" } } }),
    { message: `plugin ${card.id} surface composition: kind dom is removed; the composition takes kind view` },
  );
});

// A section is a view with a composition and a height; its status, module and fill members are removed
// (docs/spec/plugins.md#sections).
const viewSide = {
  id: "side", maker: "soksak", name: "Side", description: "검사용 섹션.",
  sections: [{ id: "side.count", name: "Count", composition: { kind: "view", page: "ui/page.html" }, height: "fill" }],
};

test("a section takes a view composition and a height that is fill or a positive integer", () => {
  for (const height of ["fill", 1, 120]) {
    assert.doesNotThrow(() => validateManifest({ ...viewSide, sections: [{ ...viewSide.sections[0], height }] }));
  }
  const section = (extra) => ({ id: "side.count", name: "Count", composition: { kind: "view", page: "ui/page.html" }, ...extra });
  const rejects = [
    [{ ...viewSide, sections: [section({})] }, /section side.count requires height/],
    [{ ...viewSide, sections: [section({ height: 0 })] }, /section side.count height must be "fill" or a positive integer/],
    [{ ...viewSide, sections: [section({ height: "half" })] }, /section side.count height must be "fill" or a positive integer/],
    [{ ...viewSide, sections: [section({ height: 1.5 })] }, /section side.count height must be "fill" or a positive integer/],
    [{ ...viewSide, sections: [section({ height: 10, composition: { kind: "dom" } })] }, /section side.count composition: kind dom is removed/],
  ];
  for (const [manifest, message] of rejects) assert.throws(() => validateManifest(manifest), message);
});

test("the status, module and fill members of a section are refused as removed", () => {
  for (const [field, value] of [["status", "side.count"], ["module", "ui/count.js"], ["fill", true]]) {
    assert.throws(() => validateManifest({ ...viewSide, sections: [{ ...viewSide.sections[0], [field]: value }] }),
      { message: `plugin side: section side.count ${field} is removed; a section takes composition and height` });
  }
});

// The state module is removed: the reader refuses it with an error that names the plugin and the field.
test("a state module is refused with the plugin and the field", () => {
  assert.throws(
    () => validateManifest({ ...viewSide, state: { module: "state/side.js" } }),
    { message: "plugin side: state is removed; a plugin declares its project data with data (docs/spec/plugins.md#project-data)" },
  );
});

// The hybrid composition and the surface module are removed: a surface is a view, and the reader refuses each removed form with
// an error that names the plugin and the field.
test("a hybrid composition and a surface module are refused with the plugin and the field", () => {
  const view = { kind: "view", page: "ui/page.html", regions: [{ name: "page", kind: "document", input: "native" }], overlays: [] };
  assert.throws(
    () => validateManifest({ ...card, surface: { module: "ui/probe.js", composition: view } }),
    { message: "plugin probe: surface module is removed; a surface is a view (docs/spec/plugins.md#view-surfaces)" },
  );
  assert.throws(
    () => validateManifest({ ...card, surface: { composition: { kind: "hybrid", regions: [{ name: "page", kind: "document", input: "native" }], overlays: [] } } }),
    { message: "plugin probe surface composition: kind hybrid is removed; the composition takes kind view" },
  );
});

test("a secret text setting declares its consumer and no default, and is never stored in settings files (F1227)", () => {
  const secret = (item) => ({ ...card, settings: pageOf({ component: "Text", key: "token", label: "API 토큰", kind: "secret", consumer: "probe", ...item }) });
  const declared = settingDeclarations(secret({}))["probe.token"];
  assert.equal(declared.type, "secret");
  assert.equal(declared.consumer, "probe");
  assert.equal(Object.hasOwn(declared, "default"), false);
  assert.throws(() => validateManifest(secret({ consumer: undefined })), /secret token consumer is required/);
  assert.throws(() => validateManifest(secret({ consumer: "Not An Id" })), /secret token consumer must be a plugin id/);
  assert.throws(() => validateManifest(secret({ default: "x" })), /secret token takes no default/);
  assert.throws(() => validateManifest(secret({ maxLength: 9 })), /unknown field maxLength/);
  assert.throws(() => validateManifest(secret({ scope: "global" })), /secret token takes no scope/);
  const value = environment();
  value.settings.probe = { token: "x" };
  assert.throws(() => checkReferences(value, [{ ...card, settings: pageOf({ component: "Text", key: "token", label: "API 토큰", kind: "secret", consumer: "probe" }) }, side]), /never stored in the settings files/);
});
