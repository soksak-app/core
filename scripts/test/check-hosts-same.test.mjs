import assert from "node:assert/strict";
import test from "node:test";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { workbenchExemptions } from "../workbench-exemptions.mjs";
import { dirname, join } from "node:path";
import { answerViewCallImport, auditWorkbenchViewCalls, goViewRoutes, javascriptViewRoutes, repositoryViewRouter, rustViewRoutes, specViewCalls, workbenchViewRoutes, allowedEndpointMethods, allowedPortMethods, auditGlobalKeys, auditWindowCheckApplications, auditHostParity, nativeWorkbenchHostCalls, auditMenuTables, auditPlatformCallers, auditPortMethods, globalKeys, goMenuTables, goPlatformMethods, goPortMethods, hostProductSources, libraryCrate, rustHandlers, rustMenuTables, rustPlatformMethods, rustPortMethods, snake, specMenuTables, withoutRustTestItems } from "../check-hosts-same.mjs";

// The base sources of the injection checks. Changing only one name in the real sources proves that each failure is produced mechanically.
const sources = () => ({
  tauriv2Runtime: 'const COMMAND = {\n  windowNew: "window_new",\n  overlayShow: "overlay_show",\n};',
  tauriv2Bindings: 'macro_rules! bindings {}\nbindings! {\n#[tauri::command]\nfn window_new() {}\n#[tauri::command(async)]\nasync fn overlay_show() {}\n}',
  gpuikitRuntime: 'const COMMAND = {\n  windowNew: "window_new",\n  overlayShow: "overlay_show",\n};',
  gpuikitBindings: 'fn dispatch(\n    method: &str,\n) -> Result<Value, String> {\n    let value = match method {\n        "window_new" => {\n            Value::Null\n        }\n        "overlay_show" => Value::Null,\n        unknown => return Err(unknown),\n    };\n}',
  wailsv3Runtime: 'const METHOD = {\n  windowNew: "WindowNew",\n  overlayShow: "OverlayShow",\n}',
  workbenchHostCalls: [
    { file: "packages/gobench/src/host_calls.go", workbench: "gobench", language: "Go", application: "gobench", source: 'func hostCalls(h *host.Host, ctx context.Context) map[string]HostCall {\n\treturn map[string]HostCall{\n\t\t"windowNew": run(h.WindowNew),\n\t\t"setDialogBackground": doneOf(h.SetDialogBackground),\n\t}\n}' },
    { file: "packages/rustbench/src/host_calls.rs", workbench: "rustbench", language: "Rust", application: "rustbench", source: 'pub static HOST_CALLS: &[(&str, HostCall)] = &[\n    ("windowNew", |window, _| {\n        windows::window_new(window).map(|()| Value::Null)\n    }),\n    ("overlayShow", |window, argument| overlays::show(window, argument)),\n];\n' },
  ],
  wailsv3HostSources: { "host.go": "func (h *Host) WindowNew(ctx context.Context) error { return nil }\nfunc (h *Host) SetDialogBackground(ctx context.Context) error { return nil }\nfunc (h *Host) OverlayShow(ctx context.Context) error { return nil }" },
  tauriv2EndpointSource: 'const METHODS: &[&str] = &[\n  "windows.list",\n];\nconst DIAGNOSTICS: &[&str] = &[\n  "diagnostics.fixture",\n];',
  wailsv3EndpointSource: 'var endpointMethods = map[string]endpointMethod{\n  "windows.list": nil,\n}\nvar subscriptionMethods = map[string]subscriptionMethod{}\nvar diagnosticSubscriptions = map[string]subscriptionMethod{}',
  wailsv3DiagnosticsSource: 'func init() {\n  diagnosticMethods["diagnostics.fixture"] = nil\n}',
  hostContractSpec: specFixture,
  tauriv2MenuSource: rustMenuFixture,
  wailsv3MenuSource: goMenuFixture,
  hostsSpec: hostsFixture,
  endpointSpec: endpointFixture,
  tauriv2DeclarationSource: '{"settings": {}, "settingsPages": [{"sections": [{"items": [{"key": "projectOpening", "scope": "global"}, {"key": "textSize", "scope": "global"}]}]}]}',
  wailsv3DeclarationSource: '{"settings": {}, "settingsPages": [{"sections": [{"items": [{"key": "projectOpening", "scope": "global"}, {"key": "textSize", "scope": "global"}]}]}]}',
  workbenchDeclarationSource: '{"settings": {}, "settingsPages": [{"sections": [{"items": [{"key": "projectOpening", "scope": "global"}, {"key": "textSize", "scope": "global"}]}]}]}',
  tauriv2PlatformSource: rustPlatformFixture,
  wailsv3PlatformSource: goPlatformFixture,
  tauriv2ProductSources: platformSources().tauriv2,
  wailsv3ProductSources: platformSources().wailsv3,
  tauriv2ApplicationSources: applicationSources().tauriv2,
  goApplicationSources: applicationSources().wailsv3,
  tauriv2Crate: tauriv2Crate,
  tauriv2PortSource: rustPortFixture,
  wailsv3PortSource: goPortFixture,
});

// The platform interfaces of the two hosts and host sources outside the platform folder that call each method; in Go one method is passed
// as a method value.
const platformSources = () => ({
  tauriv2: { "surfaces.rs": "pub fn sync(p: &dyn Platform) {\n    p.set_core_root(resolve)?;\n    let surface = p.create_surface(main)?;\n    p.place_webview(&view, frame)?;\n}" },
  wailsv3: { "host.go": "package host\n\nfunc Run() {\n\tsystem.SetCoreRoot(resolve)\n\tsurface, err := system.CreateSurface(window)\n\tapplication.InvokeSync(system.AnswerQuitRequests)\n}" },
});

// The applications that link each host: their main functions call the host functions of the platform sources.
const applicationSources = () => ({
  tauriv2: { "apps/tauriv2/src/main.rs": "fn main() {\n    soksak_host_tauriv2::surfaces::sync(platform);\n}" },
  wailsv3: { "apps/wailsv3/src/main.go": "package main\n\nfunc main() {\n\thost.Run()\n}" },
});

// The library crate of the Tauri host: its root source and the name that applications use.
const tauriv2Crate = { root: "host.rs", name: "soksak_host_tauriv2" };

// Audits the platform callers of both hosts.
const platformFailures = (sources, applications = applicationSources()) => [
  ...auditPlatformCallers("tauriv2", rustPlatformMethods(rustPlatformFixture), sources.tauriv2,
    { language: "rust", crate: tauriv2Crate, applications: applications.tauriv2 }),
  ...auditPlatformCallers("wailsv3", goPlatformMethods(goPlatformFixture), sources.wailsv3,
    { language: "go", applications: applications.wailsv3 }),
];

const rustPlatformFixture = `pub trait CoreRootHost {
    fn set_core_root(&self, resolve: CoreRootResolver) -> Result<(), String>;
}

pub trait Platform: CoreRootHost + Send + Sync {
    /// Creates a surface.
    fn create_surface(&self, main: Handle) -> Result<Handle, String>;
    fn place_webview(
        &self,
        view: &PlatformWebview,
        frame: Frame,
    ) -> Result<(), String>;
}`;

const goPlatformFixture = `type CoreRootHost interface {
	SetCoreRoot(resolve CoreRootResolver) error
}

type Platform interface {
	CoreRootHost
	// CreateSurface creates a surface.
	CreateSurface(window unsafe.Pointer) (unsafe.Pointer, error)
	AnswerQuitRequests()
}`;

const endpointFixture = `## Diagnostic builds

| Method | Params | Purpose |
| --- | --- | --- |
| \`diagnostics.fixture\` | \`{window}\` | fixture |

## Clients`;

// Adds a row of the diagnostic builds table before the next section.
const withDiagnosticRow = (endpointSpec, method) => endpointSpec.replace("\n\n## Clients", `\n| \`${method}\` | \`{window}\` | ${method} |\n\n## Clients`);

const hostsFixture = `## Allowed differences

### Language table

| ID | Go | Rust | Reason |
| --- | --- | --- | --- |
| H1 | none | \`build.rs\` | file difference |
| E1 | \`diagnostics.heap.profile\` | none | endpoint method difference |
| P1 | \`Framework.Step\` | none | port method difference |
| P2 | none | \`Frontend.scale_factor\` | port method difference |

### Framework table

| ID | Wails | Tauri | gobench | rustbench | Reason |
| --- | --- | --- | --- | --- | --- |
| H9 | \`tests/framework_log_test.go\` | none | none | none | file difference |
| B1 | \`overlayShow\` | \`overlayShow\` | none | \`overlayShow\` | calls that a gobench window does not have |
| B2 | none | none | \`setDialogBackground\` | none | calls that only a gobench window has |

## Process lifecycle`;

// The framework ports of the two languages: the methods that both have, and the two that rows P1 and P2 of the fixture list.
const goPortFixture = 'type Framework interface {\n\t// ApplicationName names it.\n\tApplicationName() string\n\tStep(task func())\n\tWindows() []Frontend\n}\n\ntype Frontend interface {\n\tNativeWindow() unsafe.Pointer\n\tIsMaximized() bool\n}\n';
const rustPortFixture = 'pub trait Framework: Send + Sync {\n    /// Names it.\n    fn application_name(&self) -> &\'static str;\n    fn windows(&self) -> Vec<Arc<dyn Frontend>>;\n}\n\npub trait Frontend: Send + Sync {\n    fn native_window(&self) -> Result<*mut c_void>;\n    fn is_maximized(&self) -> Result<bool>;\n    fn scale_factor(\n        &self,\n    ) -> Result<f64>;\n}\n';

const specFixture = `## Application menu

Menus:

| id | ko | en | ja |
|---|---|---|---|
| app | (the application name) | (the application name) | (アプリケーション名) |
| file | 파일 | File | ファイル |

Items:

| menu | id | source | ko | en | ja | key |
|---|---|---|---|---|---|---|
| file | close-window | title | 윈도우 닫기 | Close Window | ウインドウを閉じる | cmd+w |

## Contract cases`;

const rustMenuFixture = 'pub const MENUS: &[(&str, &str, &str, &str)] = &[\n    ("app", "", "", ""),\n    ("file", "파일", "File", "ファイル"),\n];\npub const ITEMS: &[(&str, &str, &str, &str, &str, &str, &str)] = &[\n    ("file", "close-window", "title", "윈도우 닫기", "Close Window", "ウインドウを閉じる", "cmd+w"),\n];';

const goMenuFixture = 'var menuTable = []struct{ id, ko, en, ja string }{\n\t{"app", "", "", ""},\n\t{"file", "파일", "File", "ファイル"},\n}\nvar itemTable = []struct{ menu, id, source, ko, en, ja, key string }{\n\t{"file", "close-window", "title", "윈도우 닫기", "Close Window", "ウインドウを閉じる", "cmd+w"},\n}';

test("the applications of the window checks are the applications of the workbench implementations table", async () => {
  const workbenches = [
    { name: "page", packages: ["packages/workbench"], language: "JavaScript", applications: ["wailsv3", "tauriv2"] },
    { name: "gobench", packages: ["packages/gobench"], language: "Go", applications: ["gobench"] },
  ];
  assert.deepEqual(auditWindowCheckApplications(["wailsv3", "gobench", "tauriv2"], workbenches), []);
  assert.deepEqual(auditWindowCheckApplications(["wailsv3", "tauriv2", "other"], workbenches), [
    "APP_NAMES of packages/window-check/app.mjs lacks the application gobench of the workbench gobench (docs/spec/hosts.md#workbench-implementations)",
    "APP_NAMES of packages/window-check/app.mjs names other, which no workbench of docs/spec/hosts.md#workbench-implementations shows",
  ]);
  assert.deepEqual(auditWindowCheckApplications(["wailsv3", "tauriv2", "gobench", "gobench"], workbenches), [
    "APP_NAMES of packages/window-check/app.mjs names gobench twice",
  ]);
  // The window checks of the repository cover every application of its table.
  const { APP_NAMES } = await import("../../packages/window-check/app.mjs");
  const { repositoryWorkbenches } = await import("../workbench-implementations.mjs");
  assert.deepEqual(auditWindowCheckApplications(APP_NAMES, repositoryWorkbenches(join(import.meta.dirname, "..", ".."))), []);
});

test("equal surfaces pass with no failure", () => {
  assert.deepEqual(auditHostParity(sources()), []);
});

// The host-call table of a native workbench, each fixture with its file in the failure.
const go = (changed) => changed.workbenchHostCalls[0];
const rust = (changed) => changed.workbenchHostCalls[1];
const GO = "packages/gobench/src/host_calls.go";
const RUST = "packages/rustbench/src/host_calls.rs";

test("a name of a Go host-call table without a handler fails and names the file of the table", () => {
  const changed = sources();
  go(changed).source = go(changed).source.replace('"windowNew": run(h.WindowNew),', '"windowNew": run(h.WindowNew),\n\t\t"overlayShow": run(h.OverlayShow),\n\t\t"absent": run(h.Absent),');
  assert.deepEqual(auditHostParity(changed), [`${GO}: gobench host.call(absent) does not exist on wailsv3`, `${GO}: gobench host.call(absent) has no Host method`, `${GO}: gobench host.call(overlay_show) is listed as absent on gobench`]);
});

test("a call that only one workbench has fails unless a row B lists it in the column of its application", () => {
  const changed = sources();
  changed.hostsSpec = changed.hostsSpec.replace(/\| B2 .*\n/, "");
  assert.deepEqual(auditHostParity(changed), [`${GO}: gobench host.call(set_dialog_background) does not exist on wailsv3`]);
});

test("a row B of a call that the host-call table does not name fails", () => {
  const changed = sources();
  go(changed).source = go(changed).source.replace(/\n\t\t"setDialogBackground": [^\n]*/, "");
  assert.deepEqual(auditHostParity(changed), [`${GO}: host.call(set_dialog_background) is listed as only on gobench and the table does not name it`]);
});

test("a call that a row B lists as only on the application of a workbench fails when the page runtime of its language has it", () => {
  const changed = sources();
  changed.wailsv3Runtime = changed.wailsv3Runtime.replace('windowNew: "WindowNew",', 'windowNew: "WindowNew",\n  setDialogBackground: "SetDialogBackground",');
  const failures = auditHostParity(changed);
  assert.ok(failures.includes(`${GO}: host.call(set_dialog_background) is listed as only on gobench and exists on wailsv3`), failures.join("\n"));
});

test("a call that only the host-call table names passes when a row B lists it in the column of its application", () => {
  const changed = sources();
  go(changed).source = go(changed).source.replace('"windowNew": run(h.WindowNew),', '"windowNew": run(h.WindowNew),\n\t\t"benchOwn": run(h.WindowNew),');
  changed.hostsSpec = changed.hostsSpec.replace('\`setDialogBackground\`', '\`setDialogBackground\`, \`benchOwn\`');
  assert.deepEqual(auditHostParity(changed), []);
  changed.hostsSpec = changed.hostsSpec.replace(', \`benchOwn\`', '');
  assert.deepEqual(auditHostParity(changed), [`${GO}: gobench host.call(bench_own) does not exist on wailsv3`]);
});

test("a call of wailsv3 that a Go host-call table does not name fails unless a row B or an open item lists it", () => {
  const changed = sources();
  go(changed).source = go(changed).source.replace('"windowNew": run(h.WindowNew),', '');
  assert.deepEqual(auditHostParity(changed), [`${GO}: gobench is missing the host call of wailsv3 window_new, and no open item of gobench lists it under Host calls:`]);
});

test("a name of a Rust host-call table that tauriv2 does not have fails and names the file of the table", () => {
  const changed = sources();
  rust(changed).source = rust(changed).source.replace("];", '    ("absent", |_, _| Ok(Value::Null)),\n];');
  assert.deepEqual(auditHostParity(changed), [`${RUST}: rustbench host.call(absent) does not exist on tauriv2`]);
  rust(changed).source = rust(changed).source.replace('    ("absent", |_, _| Ok(Value::Null)),\n', '    ("overlayShow", |_, _| Ok(Value::Null)),\n');
  assert.deepEqual(auditHostParity(changed), []);
});

test("a call of tauriv2 that a Rust host-call table lacks fails unless an open item of the workbench lists it under Host calls", () => {
  const changed = sources();
  rust(changed).source = rust(changed).source.replace(/ {4}\("windowNew"[\s\S]*?\}\),\n/, "");
  const missing = `${RUST}: rustbench is missing the host call of tauriv2 window_new, and no open item of rustbench lists it under Host calls:`;
  assert.deepEqual(auditHostParity(changed), [missing]);
  const exemption = (open, ids) => ({ file: "docs/features.md", item: "F1", open, workbench: "rustbench", lists: { cases: [], names: [], hostCalls: ids } });
  changed.exemptions = [exemption(true, ["windowNew"])];
  assert.deepEqual(auditHostParity(changed), []);
  changed.exemptions = [exemption(false, ["windowNew"])];
  assert.deepEqual(auditHostParity(changed), ["docs/features.md: F1 is closed, and rustbench is still missing the host call of tauriv2 windowNew that it lists", missing]);
  const covered = sources();
  covered.exemptions = [exemption(true, ["windowNew"])];
  assert.deepEqual(auditHostParity(covered), ["docs/features.md: F1 lists the host call of tauriv2 windowNew under Host calls:, and rustbench is not missing it"]);
});

test("a host-call table that its file does not hold, and a framework table without the column of an application, are errors", () => {
  const missing = sources();
  rust(missing).source = "pub static CALLS: &[(&str, HostCall)] = &[];";
  assert.throws(() => auditHostParity(missing), /^Error: packages\/rustbench\/src\/host_calls.rs has no HOST_CALLS table$/);
  const column = sources();
  column.hostsSpec = column.hostsSpec.replace(" rustbench |", " other |");
  assert.throws(() => auditHostParity(column), /^Error: the framework table of the host specification has no column rustbench$/);
});

test("the host-call tables are read from each native row of the implementations table", () => {
  const read = (file) => `source of ${file}`;
  const rows = [
    { name: "page", packages: ["packages/page"], language: "JavaScript", applications: ["web"] },
    { name: "gobench", packages: ["packages/gobench"], language: "Go", applications: ["gobench"] },
    { name: "rustbench", packages: ["packages/rustbench"], language: "Rust", applications: ["rustbench"] },
  ];
  assert.deepEqual(nativeWorkbenchHostCalls(read, rows), [
    { file: GO, workbench: "gobench", language: "Go", application: "gobench", source: `source of ${GO}` },
    { file: RUST, workbench: "rustbench", language: "Rust", application: "rustbench", source: `source of ${RUST}` },
  ]);
  assert.throws(() => nativeWorkbenchHostCalls(read, [{ ...rows[1], applications: ["one", "two"] }]), /^Error: the native workbench gobench names 2 applications, not one$/);
});

test("a call name that exists on one host only fails", () => {
  const changed = sources();
  changed.tauriv2Runtime = changed.tauriv2Runtime.replace('windowNew: "window_new",', 'windowNew: "window_new",\n  linkOpen: "link_open",');
  changed.tauriv2Bindings = changed.tauriv2Bindings.replace('fn window_new() {}', 'fn window_new() {}\n#[tauri::command]\nfn link_open() {}');
  assert.deepEqual(auditHostParity(changed), ["tauriv2 host.call(link_open) does not exist on wailsv3", "tauriv2 host.call(link_open) does not exist on gpuikit",
    `${RUST}: rustbench is missing the host call of tauriv2 link_open, and no open item of rustbench lists it under Host calls:`]);
});

test("a call name without its host implementation fails", () => {
  for (const [label, changed] of [
    ["tauriv2", () => { const next = sources(); next.tauriv2Bindings = next.tauriv2Bindings.replace("#[tauri::command(async)]\nasync fn overlay_show() {}", ""); return next; }],
    ["wailsv3", () => { const next = sources(); next.wailsv3HostSources["host.go"] = next.wailsv3HostSources["host.go"].replace("func (h *Host) OverlayShow(ctx context.Context) error { return nil }", "func (h *Host) Removed(ctx context.Context) error { return nil }"); return next; }],
  ]) {
    const failures = auditHostParity(changed());
    assert.ok(failures.length >= 1 && failures.every((failure) => failure.includes(`${label} host.call(overlay_show) has no`)),
      `${label} wiring failure must name overlay_show, got ${JSON.stringify(failures)}`);
  }
});

test("an endpoint method that exists on one host only fails per build flavor", () => {
  const changed = sources();
  changed.tauriv2EndpointSource = changed.tauriv2EndpointSource.replace('"windows.list",', '"windows.list",\n  "windows.tiles",');
  assert.deepEqual(auditHostParity(changed), ['tauriv2 endpoint base methods has "windows.tiles" that wailsv3 does not']);
  const diagnosticOnly = sources();
  diagnosticOnly.wailsv3DiagnosticsSource = diagnosticOnly.wailsv3DiagnosticsSource.replace(
    'diagnosticMethods["diagnostics.fixture"] = nil',
    'diagnosticMethods["diagnostics.fixture"] = nil\n  diagnosticMethods["diagnostics.ticks"] = nil');
  diagnosticOnly.endpointSpec = withDiagnosticRow(diagnosticOnly.endpointSpec, "diagnostics.ticks");
  assert.deepEqual(auditHostParity(diagnosticOnly), ['wailsv3 endpoint diagnostics methods has "diagnostics.ticks" that tauriv2 does not']);
});

test("snake keeps concatenated capitals apart", () => {
  assert.equal(snake("ClipboardPersistPNG"), "clipboard_persist_png");
  assert.equal(snake("WindowNew"), "window_new");
});

test("menu tables that differ from the spec fail mechanically", () => {
  const spec = specMenuTables(specFixture);
  const changed = rustMenuFixture.replace('("file", "파일", "File", "ファイル")', '("file", "파일", "Files")');
  const failures = auditMenuTables(spec, rustMenuTables(changed), goMenuTables(goMenuFixture));
  assert.ok(failures.some((line) => line.includes("menu menus table differs")), JSON.stringify(failures));
  assert.deepEqual(auditMenuTables(spec, rustMenuTables(rustMenuFixture), goMenuTables(goMenuFixture)), []);
});

test("an endpoint method of one host passes only when the allowed differences declare it", () => {
  const changed = sources();
  changed.wailsv3DiagnosticsSource = changed.wailsv3DiagnosticsSource.replace("}", '  diagnosticMethods["diagnostics.heap.profile"] = nil\n}');
  changed.endpointSpec = withDiagnosticRow(changed.endpointSpec, "diagnostics.heap.profile");
  assert.deepEqual(auditHostParity(changed), []);
  changed.hostsSpec = changed.hostsSpec.replace(/\| E1 .*\n/, "");
  assert.deepEqual(auditHostParity(changed),
    ['wailsv3 endpoint diagnostics methods has "diagnostics.heap.profile" that tauriv2 does not']);
});

test("an endpoint method of one language passes only when the language table declares it", { timeout: 1000 }, () => {
  const tables = "## Allowed differences\n\n### Language table\n\n| ID | Go | Rust | Reason |\n| --- | --- | --- | --- |\n"
    + "| E1 | `diagnostics.heap.profile` | none | Reason |\n\n### Framework table\n\n| ID | Wails | Tauri | Reason |\n"
    + "| --- | --- | --- | --- |\n| H3 | `src/bridge.js` | none | Reason |\n\n## Memory pressure\n";
  const allowed = allowedEndpointMethods(tables);
  assert.deepEqual([...allowed.go], ["diagnostics.heap.profile"]);
  assert.deepEqual([...allowed.rust], []);
});

test("the methods of the framework ports are read from the Go interfaces and the Rust traits", { timeout: 1000 }, () => {
  assert.deepEqual(Object.fromEntries(goPortMethods(goPortFixture)), {
    Framework: ["ApplicationName", "Step", "Windows"], Frontend: ["NativeWindow", "IsMaximized"],
  });
  assert.deepEqual(Object.fromEntries(rustPortMethods(rustPortFixture)), {
    Framework: ["application_name", "windows"], Frontend: ["native_window", "is_maximized", "scale_factor"],
  });
  assert.throws(() => goPortMethods("type Framework interface {\n}\n"), /framework.go has no Frontend interface/);
  assert.throws(() => rustPortMethods("pub trait Frontend {\n}\n"), /framework.rs has no Framework trait/);
});

test("a method of one framework port passes only when a row P lists it", { timeout: 1000 }, () => {
  const changed = sources();
  assert.deepEqual(auditHostParity(changed), []);
  changed.wailsv3PortSource = goPortFixture.replace("IsMaximized() bool", "IsMaximised() bool");
  assert.deepEqual(auditHostParity(changed), [
    "the Go Frontend port has IsMaximised, which the Rust Frontend port does not have (is_maximised) and no row P lists",
    "the Rust Frontend port has is_maximized, which the Go Frontend port does not have and no row P lists",
  ]);
});

test("a row P of a method that its language does not have, or that both languages have, fails", { timeout: 1000 }, () => {
  const go = goPortMethods(goPortFixture);
  const rust = rustPortMethods(rustPortFixture);
  const allowed = { go: new Map([["Framework.Windows", "P3"], ["Framework.Quit", "P4"]]), rust: new Map([["Frontend.scale_factor", "P2"], ["Frontend.focus", "P5"]]) };
  go.get("Framework").splice(1, 1);
  assert.deepEqual(auditPortMethods(go, rust, allowed), [
    "row P3 lists Framework.Windows, which both framework ports have",
    "row P4 lists Framework.Quit, which the Go framework port does not have",
    "row P5 lists Frontend.focus, which the Rust framework port does not have",
  ]);
});

test("a row P reads the port methods of each cell and refuses a cell without one", { timeout: 1000 }, () => {
  const allowed = allowedPortMethods(hostsFixture);
  assert.deepEqual([...allowed.go], [["Framework.Step", "P1"]]);
  assert.deepEqual([...allowed.rust], [["Frontend.scale_factor", "P2"]]);
  assert.throws(() => allowedPortMethods(hostsFixture.replace("\`Framework.Step\`", "Step")), /row P1 has no port method or none in the go cell/);
});

test("hyphenated diagnostic endpoint methods are read from both hosts", () => {
  const changed = sources();
  changed.tauriv2EndpointSource = changed.tauriv2EndpointSource.replace(
    '"diagnostics.fixture",', '"diagnostics.fixture",\n  "diagnostics.native.window-color-space",');
  changed.wailsv3DiagnosticsSource = changed.wailsv3DiagnosticsSource.replace(
    'diagnosticMethods["diagnostics.fixture"] = nil',
    'diagnosticMethods["diagnostics.fixture"] = nil\n  diagnosticMethods["diagnostics.native.window-color-space"] = nil');
  changed.endpointSpec = withDiagnosticRow(changed.endpointSpec, "diagnostics.native.window-color-space");
  assert.deepEqual(auditHostParity(changed), []);
});

test("a diagnostic method that the diagnostic builds table does not list fails", { timeout: 1000 }, () => {
  const changed = sources();
  changed.tauriv2EndpointSource = changed.tauriv2EndpointSource.replace('"diagnostics.fixture",', '"diagnostics.fixture",\n  "diagnostics.ticks",');
  changed.wailsv3DiagnosticsSource = changed.wailsv3DiagnosticsSource.replace(
    'diagnosticMethods["diagnostics.fixture"] = nil',
    'diagnosticMethods["diagnostics.fixture"] = nil\n  diagnosticMethods["diagnostics.ticks"] = nil');
  assert.deepEqual(auditHostParity(changed), [
    'tauriv2 diagnostic method "diagnostics.ticks" is not in the diagnostic builds table of the endpoint specification',
    'wailsv3 diagnostic method "diagnostics.ticks" is not in the diagnostic builds table of the endpoint specification',
  ]);
});

test("a method of the diagnostic builds table that no host declares fails", { timeout: 1000 }, () => {
  const changed = sources();
  changed.endpointSpec = withDiagnosticRow(changed.endpointSpec, "diagnostics.retired");
  assert.deepEqual(auditHostParity(changed), [
    'the diagnostic builds table of the endpoint specification lists "diagnostics.retired", which no host declares',
  ]);
});

test("rustHandlers reads a command that is generic over the runtime", { timeout: 1000 }, () => {
  const bindings = "\nbindings! {\n#[tauri::command]\nasync fn plugins_run<R: tauri::Runtime>(\n    app: AppHandle<R>,\n) -> Result<(), String> {}\n#[tauri::command]\nfn release(window: Window) -> Result<(), String> {}\n}\n";
  assert.deepEqual([...rustHandlers(bindings)], ["plugins_run", "release"]);
});

test("rustHandlers reads a command of MAIN_REPLY_COMMANDS that main_reply answers", { timeout: 1000 }, () => {
  const bindings = 'pub(crate) const MAIN_REPLY_COMMANDS: &[&str] = &["sync_surfaces", "present_surfaces"];\nfn main_reply(invoke: Invoke) -> bool {\n    match message.command() {\n        "sync_surfaces" => {}\n        _ => return false,\n    }\n}\nbindings! {\n#[tauri::command]\nfn release(window: Window) -> Result<(), String> {}\n}\n';
  // present_surfaces is listed but main_reply has no arm for it, so no handler answers it.
  assert.deepEqual([...rustHandlers(bindings)].sort(), ["release", "sync_surfaces"]);
});

test("a global key that the workbench refuses and a host accepts fails", { timeout: 1000 }, () => {
  const changed = { ...sources(), workbenchDeclarationSource: '{"settings": {}, "settingsPages": [{"sections": [{"items": [{"key": "projectOpening", "scope": "global"}, {"key": "textSize", "scope": "global"}, {"key": "memorySaver", "scope": "global"}]}]}]}' };
  assert.deepEqual(auditHostParity(changed), [
    'tauriv2 global keys ["projectOpening","textSize"] differ from the global keys of the workbench ["memorySaver","projectOpening","textSize"]',
    'wailsv3 global keys ["projectOpening","textSize"] differ from the global keys of the workbench ["memorySaver","projectOpening","textSize"]',
  ]);
});

test("the global keys of the hosts and the workbench are read from their sources", { timeout: 1000 }, async () => {
  const { readFileSync } = await import("node:fs");
  const read = (path) => readFileSync(new URL(`../../${path}`, import.meta.url), "utf8");
  const keys = globalKeys({
    tauriv2DeclarationSource: read("packages/host/rust/src/workbench.json"),
    wailsv3DeclarationSource: read("packages/host/go/src/workbench.json"),
    workbenchDeclarationSource: read("packages/workbench/workbench.json"),
  });
  assert.deepEqual(keys.workbench, ["textSize", "projectOpening", "projectsFolder", "sidebarMinWidth", "sidebarMaxWidth", "sidebarWidth", "language", "viewProcess", "memorySaver", "memorySaverDelay", "toastStyle", "noticeCenterStyle", "quietToasts", "autoDismissProblemToasts", "problemToastDismissSeconds"]);
  assert.deepEqual(auditGlobalKeys(keys), []);
});

test("every platform method with a caller passes", { timeout: 1000 }, () => {
  assert.deepEqual(rustPlatformMethods(rustPlatformFixture), ["set_core_root", "create_surface", "place_webview"]);
  assert.deepEqual(goPlatformMethods(goPlatformFixture), ["SetCoreRoot", "CreateSurface", "AnswerQuitRequests"]);
  assert.deepEqual(platformFailures(platformSources()), []);
});

test("a platform method without a caller outside the platform fails", { timeout: 1000 }, () => {
  const changed = platformSources();
  changed.tauriv2["surfaces.rs"] = changed.tauriv2["surfaces.rs"].replace("    p.place_webview(&view, frame)?;\n", "");
  changed.wailsv3["host.go"] = changed.wailsv3["host.go"].replace("\tapplication.InvokeSync(system.AnswerQuitRequests)\n", "");
  assert.deepEqual(platformFailures(changed), [
    "tauriv2 platform method place_webview has no caller outside src/platform",
    "wailsv3 platform method AnswerQuitRequests has no caller outside src/platform",
  ]);
});

test("a platform method that only a Go framework adapter calls has a caller", { timeout: 1000 }, () => {
  const changed = platformSources();
  changed.wailsv3["host.go"] = changed.wailsv3["host.go"].replace("\tapplication.InvokeSync(system.AnswerQuitRequests)\n", "");
  const applications = applicationSources();
  applications.wailsv3["packages/host/mygo/src/framework.go"] = "package host\n\nfunc (f *Framework) Quit() {\n\tsystem.AnswerQuitRequests()\n}";
  applications.wailsv3["apps/wailsv3/src/main.go"] = "package main\n\nfunc main() {\n\thost.Run()\n\tframework.Quit()\n}";
  assert.deepEqual(platformFailures(changed, applications), []);
});

test("a platform method named only in a comment has no caller", { timeout: 1000 }, () => {
  const changed = platformSources();
  changed.tauriv2["surfaces.rs"] = changed.tauriv2["surfaces.rs"].replace("    p.place_webview(&view, frame)?;", "    // p.place_webview(&view, frame)?;");
  changed.wailsv3["host.go"] = changed.wailsv3["host.go"].replace("\tsurface, err := system.CreateSurface(window)", "\t// system.CreateSurface(window)");
  assert.deepEqual(platformFailures(changed), [
    "tauriv2 platform method place_webview has no caller outside src/platform",
    "wailsv3 platform method CreateSurface has no caller outside src/platform",
  ]);
});

test("auditHostParity reports a platform method of either host that no source outside the platform calls", { timeout: 1000 }, () => {
  const changed = sources();
  changed.tauriv2ProductSources = { "surfaces.rs": changed.tauriv2ProductSources["surfaces.rs"].replace("    let surface = p.create_surface(main)?;\n", "    let surface = 0;\n") };
  changed.wailsv3ProductSources = { "host.go": changed.wailsv3ProductSources["host.go"].replace("\tsystem.SetCoreRoot(resolve)\n", "") };
  assert.deepEqual(auditHostParity(changed), [
    "tauriv2 platform method create_surface has no caller outside src/platform",
    "wailsv3 platform method SetCoreRoot has no caller outside src/platform",
  ]);
});

test("a platform method that only a test item of a Rust source calls has no caller", { timeout: 1000 }, () => {
  const changed = sources();
  const surfaces = changed.tauriv2ProductSources["surfaces.rs"];
  changed.tauriv2ProductSources = {
    "surfaces.rs": surfaces.replace("    p.place_webview(&view, frame)?;\n", "")
      + "\n#[cfg(test)]\n#[path = \"surfaces_test.rs\"]\nmod surfaces_test;\n"
      + "\n#[cfg(test)]\nmod tests {\n    fn probe(p: &dyn Platform) {\n        p.place_webview(&view, frame).unwrap();\n    }\n}\n"
      + "\nfn after() {}\n",
    "diagnostics.rs": "#[cfg(all(test, feature = \"diagnostics\"))]\npub(crate) fn probe(p: &dyn Platform) {\n    p.place_webview(&view, frame).unwrap();\n}\n",
  };
  assert.deepEqual(auditHostParity(changed), ["tauriv2 platform method place_webview has no caller outside src/platform"]);
  assert.equal(withoutRustTestItems(changed.tauriv2ProductSources["surfaces.rs"]),
    surfaces.replace("    p.place_webview(&view, frame)?;\n", "") + "\n\n\nfn after() {}\n");
});

test("a test item without its closing line is an error", { timeout: 1000 }, () => {
  assert.throws(() => withoutRustTestItems("#[cfg(test)]\nmod tests {\n    fn probe() {}\n"),
    /the #\[cfg\(test\)\] item at line 1 has no closing line at its indentation/);
});

test("the product sources of a host are its source files outside the platform folder, without test files", { timeout: 1000 }, (t) => {
  const directory = mkdtempSync(join(tmpdir(), "host-parity-"));
  t.after(() => rmSync(directory, { recursive: true, force: true }));
  for (const [file, text] of [["surfaces.rs", "a"], ["routine/routine.rs", "b"], ["platform/darwin/darwin.rs", "c"],
    ["surfaces_test.rs", "d"], ["bridge.js", "e"], ["routine/routine_test.rs", "f"]]) {
    mkdirSync(dirname(join(directory, file)), { recursive: true });
    writeFileSync(join(directory, file), text);
  }
  assert.deepEqual(hostProductSources(directory, ".rs"), { "routine/routine.rs": "b", "surfaces.rs": "a" });
});

test("a platform method whose only callers are free functions that no live function calls has no caller", { timeout: 1000 }, () => {
  const changed = platformSources();
  changed.tauriv2["surfaces.rs"] = changed.tauriv2["surfaces.rs"].replace("    p.place_webview(&view, frame)?;\n", "");
  changed.tauriv2["layout.rs"] = "pub fn place_all(p: &dyn Platform) {\n    p.place_webview(&view, frame)?;\n}\n\npub fn place_twice(p: &dyn Platform) {\n    place_all(p);\n    place_all(p);\n}\n";
  changed.wailsv3["host.go"] = changed.wailsv3["host.go"].replace("\tsurface, err := system.CreateSurface(window)\n", "");
  changed.wailsv3["surfaces.go"] = "package host\n\nfunc createAll() {\n\tsurface, err := system.CreateSurface(window)\n}\n";
  assert.deepEqual(platformFailures(changed), [
    "tauriv2 platform method place_webview has no caller outside src/platform",
    "wailsv3 platform method CreateSurface has no caller outside src/platform",
  ]);
});

test("a free function that a live function, an application or a command calls keeps its platform method called", { timeout: 1000 }, () => {
  const changed = platformSources();
  changed.tauriv2["surfaces.rs"] = changed.tauriv2["surfaces.rs"]
    .replace("    p.place_webview(&view, frame)?;\n", "    crate::layout::place_twice(p);\n")
    .replace("    let surface = p.create_surface(main)?;\n", "");
  changed.tauriv2["layout.rs"] = "pub fn place_all(p: &dyn Platform) {\n    p.place_webview(&view, frame)?;\n}\n\npub fn place_twice(p: &dyn Platform) {\n    place_all(p);\n    place_all(p);\n}\n";
  changed.tauriv2["bindings.rs"] = "bindings! {\n#[tauri::command]\nfn window_new(p: &dyn Platform) {\n    let surface = p.create_surface(main)?;\n}\n}\n";
  changed.wailsv3["host.go"] = changed.wailsv3["host.go"]
    .replace("\tsurface, err := system.CreateSurface(window)\n", "\tcreateAll()\n")
    .replace("\tapplication.InvokeSync(system.AnswerQuitRequests)\n", "");
  changed.wailsv3["surfaces.go"] = "package host\n\nfunc createAll() {\n\tsurface, err := system.CreateSurface(window)\n}\n\nfunc (h *Host) Quit() {\n\tapplication.InvokeSync(system.AnswerQuitRequests)\n}\n";
  assert.deepEqual(platformFailures(changed), []);
});

test("free functions that only call each other have no caller", { timeout: 1000 }, () => {
  const changed = platformSources();
  changed.tauriv2["surfaces.rs"] = changed.tauriv2["surfaces.rs"].replace("    p.place_webview(&view, frame)?;\n", "");
  changed.tauriv2["layout.rs"] = "fn ping(p: &dyn Platform) {\n    pong(p);\n    p.place_webview(&view, frame)?;\n}\n\nfn pong(p: &dyn Platform) {\n    ping(p);\n}\n";
  changed.wailsv3["host.go"] = changed.wailsv3["host.go"].replace("\tsurface, err := system.CreateSurface(window)\n", "");
  changed.wailsv3["surfaces.go"] = "package host\n\nfunc ping() {\n\tpong()\n\tsurface, err := system.CreateSurface(window)\n}\n\nfunc pong() {\n\tping()\n}\n";
  assert.deepEqual(platformFailures(changed), [
    "tauriv2 platform method place_webview has no caller outside src/platform",
    "wailsv3 platform method CreateSurface has no caller outside src/platform",
  ]);
});

test("the library crate of a host is the package name in Rust form and its root file under src", { timeout: 1000 }, () => {
  const manifest = '[package]\nname = "soksak-host-tauriv2"\nedition = "2024"\n\n[lib]\npath = "src/host.rs"\n';
  assert.deepEqual(libraryCrate(manifest, "Cargo.toml"), { root: "host.rs", name: "soksak_host_tauriv2" });
  assert.throws(() => libraryCrate('[package]\nname = "soksak-host-tauriv2"\n', "Cargo.toml"),
    /Cargo.toml declares no package name or no \[lib\] path under src\//);
  assert.throws(() => libraryCrate('[lib]\npath = "src/host.rs"\n', "Cargo.toml"),
    /Cargo.toml declares no package name or no \[lib\] path under src\//);
});

// F1136-5: gpuikit is compared with tauriv2, the other Rust host: each frontend runtime accepts the same host.call names, and each
// name of the gpuikit runtime has an arm of the dispatch of the GPUI adapter.
test("a call that tauriv2 or gpuikit has and the other host has not fails (F1136-5)", () => {
  const missing = sources();
  missing.gpuikitRuntime = missing.gpuikitRuntime.replace('  overlayShow: "overlay_show",\n', "");
  missing.gpuikitBindings = missing.gpuikitBindings.replace('        "overlay_show" => Value::Null,\n', "");
  assert.deepEqual(auditHostParity(missing), ["tauriv2 host.call(overlay_show) does not exist on gpuikit"]);
  const extra = sources();
  extra.gpuikitRuntime = extra.gpuikitRuntime.replace('windowNew: "window_new",', 'windowNew: "window_new",\n  linkOpen: "link_open",');
  extra.gpuikitBindings = extra.gpuikitBindings.replace('"overlay_show" => Value::Null,', '"overlay_show" => Value::Null,\n        "link_open" => Value::Null,');
  assert.deepEqual(auditHostParity(extra), ["gpuikit host.call(link_open) does not exist on tauriv2"]);
});

test("a call of the gpuikit runtime without an arm of the dispatch fails (F1136-5)", () => {
  const changed = sources();
  changed.gpuikitBindings = changed.gpuikitBindings.replace('        "overlay_show" => Value::Null,\n', "");
  assert.deepEqual(auditHostParity(changed), ["gpuikit host.call(overlay_show) has no dispatch arm"]);
});

// The view call names table of a specification fixture and the routers of three workbenches, one of each language, that route it
// (docs/spec/host-parity.md#workbench-conformance, rule 5).
const viewCallsSpec = "## View surfaces\n\n### View call names\n\nThe calls.\n\n| View call | Stated in |\n| --- | --- |\n| `tab.title` | [view surfaces](#view-surfaces) |\n| `page.done` | [view surfaces](#view-surfaces) |\n| `document.load` | [view surfaces](#view-surfaces) |\n\n### Section seats\n";
const jsRouter = "async function run(command, params, { tab }) {\n  if (command === \"x\") throw new Error(\"x\");\n\n  switch (command) {\n    case \"tab.title\":\n    case \"page.done\":\n      return null;\n    case \"document.load\": {\n      return load(params);\n    }\n    case \"runtime.theme\":\n      throw new Error(\"view call runtime.theme is not served\");\n    default:\n      break;\n  }\n  return runCommandCall(command, params);\n}\n";
const goRouter = "func (s *Shell) runRegion(call viewCallEvent) error {\n\tswitch call.Command {\n\tcase \"document.load\":\n\t\treturn s.load(call)\n\t}\n\treturn nil\n}\n\nfunc (s *Shell) runViewCall(call viewCallEvent) error {\n\tswitch call.Command {\n\tcase \"tab.title\", \"page.done\":\n\t\tswitch kind {\n\t\tcase \"inner.call\":\n\t\t}\n\t\treturn nil\n\tcase \"runtime.theme\":\n\t\treturn fmt.Errorf(\"view call %s is not served\", call.Command)\n\t}\n\treturn nil\n}\n";
const rustRouter = "pub fn route(command: &str) -> Route {\n    match command {\n        _ if command.starts_with(\"core.\") => Route::Command,\n        \"tab.title\" => Route::Title,\n        \"page.done\"\n        | \"document.load\" => {\n            Route::Page\n        }\n        \"runtime.theme\" | \"runtime.log.levels\" => {\n            Route::Refused(format!(\"view call {command} is not served\"))\n        }\n        _ => Route::Refused(format!(\"view call {command} is not implemented\")),\n    }\n}\n";
const viewRouters = (changes = {}) => [
  { workbench: "web", file: "packages/web-api/answer.js", routes: javascriptViewRoutes(changes.js ?? jsRouter, "packages/web-api/answer.js") },
  { workbench: "gobench", file: "packages/gobench/src/view_calls.go", routes: goViewRoutes(changes.go ?? goRouter, "packages/gobench/src/view_calls.go") },
  { workbench: "rustbench", file: "packages/rustbench/src/view_calls.rs", routes: rustViewRoutes(changes.rust ?? rustRouter, "packages/rustbench/src/view_calls.rs") },
];
const VIEW_ROWS = [
  { name: "web", packages: ["packages/web"], language: "JavaScript", applications: ["web"] },
  { name: "gobench", packages: ["packages/gobench"], language: "Go", applications: ["gobench"] },
  { name: "rustbench", packages: ["packages/rustbench"], language: "Rust", applications: ["rustbench"] },
];
const viewExemptions = (text) => workbenchExemptions([{ file: "docs/features.md", text }], VIEW_ROWS);

test("the view call names table is read from its section, and a table that does not read is an error", () => {
  assert.deepEqual([...specViewCalls(viewCallsSpec)], ["tab.title", "page.done", "document.load"]);
  assert.throws(() => specViewCalls("## View surfaces\n"), /docs\/spec\/native-surfaces.md has no section View call names/);
  assert.throws(() => specViewCalls(viewCallsSpec.replace("| View call | Stated in |", "| Call | Stated in |")), /no view call names table/);
  assert.throws(() => specViewCalls(viewCallsSpec.replace("| `page.done` |", "| page.done |")), /names no call in one code span/);
  assert.throws(() => specViewCalls(viewCallsSpec.replace("| `page.done` |", "| `tab.title` |")), /names tab.title twice/);
});

test("the reader of each language reads the calls that a router routes and not the calls that it only refuses", () => {
  const routes = viewRouters().map(({ routes }) => [...routes].sort());
  assert.deepEqual(routes, [["document.load", "page.done", "tab.title"], ["document.load", "page.done", "tab.title"], ["document.load", "page.done", "tab.title"]]);
  assert.throws(() => javascriptViewRoutes("function other() {}\n", "a.js"), /a.js has no function run/);
  assert.throws(() => goViewRoutes("func run() {}\n", "a.go"), /a.go has no switch call.Command/);
  assert.throws(() => rustViewRoutes("fn other() {}\n", "a.rs"), /a.rs has no function route/);
});

test("every row of the table that each router routes passes", () => {
  assert.deepEqual(auditWorkbenchViewCalls(viewRouters(), specViewCalls(viewCallsSpec)), []);
});

test("a view call that a router does not route fails unless an open item of the workbench lists it under View calls", () => {
  const routers = viewRouters({ rust: rustRouter.replace("        \"tab.title\" => Route::Title,\n", ""), go: goRouter.replace("\"tab.title\", ", "") });
  const calls = specViewCalls(viewCallsSpec);
  assert.deepEqual(auditWorkbenchViewCalls(routers, calls), [
    "packages/gobench/src/view_calls.go: gobench is missing the view call tab.title, and no open item of gobench lists it under View calls:",
    "packages/rustbench/src/view_calls.rs: rustbench is missing the view call tab.title, and no open item of rustbench lists it under View calls:",
  ]);
  const listed = viewExemptions("- [ ] F1 — `packages/rustbench` and `packages/gobench` route each view call. View calls: `tab.title`.");
  assert.deepEqual(auditWorkbenchViewCalls(routers, calls, listed), []);
  assert.deepEqual(auditWorkbenchViewCalls(viewRouters(), calls, listed), [
    "docs/features.md: F1 lists the view call tab.title under View calls:, and gobench is not missing it",
    "docs/features.md: F1 lists the view call tab.title under View calls:, and rustbench is not missing it",
  ]);
  const closed = viewExemptions("- [o] F1 — `packages/rustbench` routes each view call. View calls: `tab.title`. Done: routed.");
  assert.deepEqual(auditWorkbenchViewCalls(routers.slice(2), calls, closed), [
    "docs/features.md: F1 is closed, and rustbench is still missing the view call tab.title that it lists",
    "packages/rustbench/src/view_calls.rs: rustbench is missing the view call tab.title, and no open item of rustbench lists it under View calls:",
  ]);
});

test("a view call that a router routes and the table lacks fails, and a core command is no view call", () => {
  const js = jsRouter.replace("    case \"tab.title\":\n", "    case \"tab.title\":\n    case \"tab.extra\":\n    case \"core.layout\":\n");
  assert.deepEqual(auditWorkbenchViewCalls(viewRouters({ js }).slice(0, 1), specViewCalls(viewCallsSpec)), [
    "packages/web-api/answer.js: web routes the view call tab.extra, which the view call names table of docs/spec/native-surfaces.md does not state",
  ]);
});

test("the router of each workbench is the file of its language, and a workbench without one router is an error", () => {
  const files = { "packages/web": "packages/web-api/answer.js", "packages/gobench": "packages/gobench/src/view_calls.go", "packages/rustbench": "packages/rustbench/src/view_calls.rs" };
  const read = (file) => ({ "packages/web-api/answer.js": jsRouter, "packages/gobench/src/view_calls.go": goRouter, "packages/rustbench/src/view_calls.rs": rustRouter })[file];
  assert.deepEqual(workbenchViewRoutes(VIEW_ROWS, (dir) => files[dir], read).map(({ workbench, file, routes }) => [workbench, file, routes.size]),
    [["web", "packages/web-api/answer.js", 3], ["gobench", "packages/gobench/src/view_calls.go", 3], ["rustbench", "packages/rustbench/src/view_calls.rs", 3]]);
  assert.throws(() => workbenchViewRoutes(VIEW_ROWS, () => null, read), /the workbench web has 0 view-call routers in packages\/web, not one/);
  const twoPackages = [{ name: "web", packages: ["packages/web", "packages/web-layout"], language: "JavaScript", applications: ["web"] }];
  assert.throws(() => workbenchViewRoutes(twoPackages, (dir) => `${dir}/answer.js`, () => jsRouter), /the workbench web has 2 view-call routers/);
  assert.equal(answerViewCallImport("import { answerViewCall, other } from \"@scope/api/answer\";\n"), "@scope/api/answer");
  assert.equal(answerViewCallImport("// answerViewCall\nimport { other } from \"./a.js\";\n"), null);
});

test("the router of a package is found in its folder, outside its test folders", () => {
  const root = mkdtempSync(join(tmpdir(), "view-router-"));
  try {
    const write = (path, text) => { mkdirSync(dirname(join(root, path)), { recursive: true }); writeFileSync(join(root, path), text); };
    write("packages/web/package.json", "{}");
    write("packages/web/surface.js", "import { answerViewCall } from \"./answer.js\";\n");
    write("packages/web/test/surface.test.js", "import { answerViewCall } from \"./other.js\";\n");
    write("packages/web/answer.js", jsRouter);
    write("packages/gobench/src/view_calls.go", goRouter);
    write("packages/bare/package.json", "{}");
    assert.equal(repositoryViewRouter(root, "packages/web", "JavaScript"), "packages/web/answer.js");
    assert.equal(repositoryViewRouter(root, "packages/gobench", "Go"), "packages/gobench/src/view_calls.go");
    assert.equal(repositoryViewRouter(root, "packages/rustbench", "Rust"), null);
    assert.equal(repositoryViewRouter(root, "packages/bare", "JavaScript"), null);
    write("packages/web/other.js", "import { answerViewCall } from \"./second.js\";\n");
    assert.throws(() => repositoryViewRouter(root, "packages/web", "JavaScript"), /packages\/web imports answerViewCall from .*, not one module/);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});
