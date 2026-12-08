import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import test from "node:test";
import { auditDiagnostics, auditFrontend, auditMinimum, diagnosticRelease, frontendSources, machoMinimum, viewRootSources } from "../check-release.mjs";

const script = fileURLToPath(new URL("../check-release.mjs", import.meta.url));

function run(args) {
  const result = spawnSync(process.execPath, [script, ...args], { encoding: "utf8", timeout: 4000 });
  assert.ifError(result.error);
  return result;
}

function check(args) {
  const result = run(args);
  assert.equal(result.status, 1, result.stdout + result.stderr);
  return result.stderr;
}

const bytes = (text) => Buffer.from(text, "utf8");
const sources = {
  published: [{ path: "index.html", bytes: bytes("<main>작업</main>") }, { path: "card.js", bytes: bytes("export const card = 1;") }],
  pageModule: bytes("// 진단 빌드가 아니다.\nexport {};\n"),
  pageModuleName: "release page diagnostics module",
};
const [page, card, release] = ["<main>작업</main>", "export const card = 1;", "// 진단 빌드가 아니다.\nexport {};\n"];

/** Makes a latin1 string from bytes separated by NUL, like an executable. */
const executable = (...parts) => Buffer.concat(parts.flatMap((part) => [bytes("\0"), bytes(part)])).toString("latin1");

function audit(text) {
  const errors = [];
  auditFrontend(errors, "app", text, sources);
  return errors;
}

/** A thin 64-bit Mach-O header with one LC_BUILD_VERSION (or LC_VERSION_MIN_MACOSX) command for the version. */
function macho(version, cmd = 0x32) {
  const [major, minor = 0, patch = 0] = version.split(".").map(Number);
  const bytes = Buffer.alloc(32 + 24);
  bytes.writeUInt32LE(0xfeedfacf, 0);
  bytes.writeUInt32LE(1, 16);
  bytes.writeUInt32LE(24, 20);
  bytes.writeUInt32LE(cmd, 32);
  bytes.writeUInt32LE(24, 36);
  const encoded = (major << 16) | (minor << 8) | patch;
  if (cmd === 0x32) bytes.writeUInt32LE(1, 40);
  bytes.writeUInt32LE(encoded, cmd === 0x32 ? 44 : 40);
  return bytes;
}

test("machoMinimum reads the minimum macOS version of an executable", () => {
  assert.equal(machoMinimum(macho("14.4")), "14.4");
  assert.equal(machoMinimum(macho("13.0")), "13.0");
  assert.equal(machoMinimum(macho("11.2.1", 0x24)), "11.2.1");
  assert.throws(() => machoMinimum(Buffer.from("\0application\0")), /not a 64-bit Mach-O executable/);
});

test("minimum audit requires the declared minimum in Info.plist and the application, and no newer executable", () => {
  const audit = (plist, executables) => {
    const errors = [];
    auditMinimum(errors, "app.app", "14.4", plist, executables);
    return errors;
  };
  const plist = (version) => `<plist><dict><key>LSMinimumSystemVersion</key>\n\t<string>${version}</string></dict></plist>`;
  assert.deepEqual(audit(plist("14.4"), [{ path: "app", application: true, minimum: "14.4" }, { path: "sok", application: false, minimum: "11.0" }]), []);
  assert.deepEqual(audit(plist("14.0"), [{ path: "app", application: true, minimum: "14.0" }, { path: "sok", application: false, minimum: "14.10" }]), [
    `${join("app.app", "Contents/Info.plist")}: LSMinimumSystemVersion is 14.0, not the macOS minimum 14.4`,
    "app: built for macOS 14.0, not the macOS minimum 14.4",
    "sok: built for macOS 14.10, newer than the macOS minimum 14.4",
  ]);
  assert.deepEqual(audit("<plist><dict></dict></plist>", []), [`${join("app.app", "Contents/Info.plist")}: LSMinimumSystemVersion is missing, not the macOS minimum 14.4`]);
});

/**
 * Makes four bundle folders that hold an application executable and an extra executable, whose bytes the audit reads as data. The
 * gpuikit application reads its pages from the folder frontend beside its executable, so its bundle holds that folder with `frontend`.
 */
function bundles(t, extra = {}, frontend = {}) {
  const dir = mkdtempSync(join(tmpdir(), "soksak-release-bundles-"));
  t.after(() => rmSync(dir, { recursive: true }));
  const paths = {};
  for (const app of ["wailsv3", "tauriv2", "mygo", "gpuikit"]) {
    const executables = join(dir, `${app}.app/Contents/MacOS`);
    mkdirSync(executables, { recursive: true });
    writeFileSync(join(executables, `sok-${app}`), "\0application\0");
    writeFileSync(join(executables, "soksak-fixture-sidecar"), extra[app] ?? "\0clean sidecar\0");
    paths[app] = { bundle: join(dir, `${app}.app`), executables };
  }
  for (const [path, text] of Object.entries(frontend)) {
    mkdirSync(dirname(join(paths.gpuikit.executables, "frontend", path)), { recursive: true });
    writeFileSync(join(paths.gpuikit.executables, "frontend", path), text);
  }
  return { paths, args: ["--macos-minimum", "14.4", "--wailsv3-bundle", paths.wailsv3.bundle, "--tauriv2-bundle", paths.tauriv2.bundle,
    "--mygo-bundle", paths.mygo.bundle, "--gpuikit-bundle", paths.gpuikit.bundle] };
}

test("frontend audit accepts an executable that embeds every published file and the release module", () => {
  assert.deepEqual(audit(executable(page, card, release)), []);
});

test("frontend audit rejects an executable whose frontend is not readable", () => {
  assert.deepEqual(audit(executable(release, "<compressed>")), ["app: does not embed a readable frontend; missing index.html, card.js"]);
  assert.deepEqual(audit(executable(page, card)), ["app: does not embed a readable frontend; missing release page diagnostics module"]);
});

test("the frontend sources are the files that staging wrote, which a release embeds", (t) => {
  const dir = mkdtempSync(join(tmpdir(), "soksak-release-frontend-"));
  t.after(() => rmSync(dir, { recursive: true }));
  const workbench = join(dir, "workbench");
  const frontend = join(dir, "frontend");
  mkdirSync(join(workbench, "runtime"), { recursive: true });
  mkdirSync(join(frontend, "runtime"), { recursive: true });
  writeFileSync(join(workbench, "package.json"), JSON.stringify({ files: ["index.html", "runtime"] }));
  // Staging replaces the import map of the page and copies the page diagnostic module as diagnostics.js.
  for (const [root, map] of [[workbench, "source map"], [frontend, "staged map"]]) {
    writeFileSync(join(root, "index.html"), `<script type="importmap">${map}</script>`);
    writeFileSync(join(root, "runtime/start.js"), "export {};");
  }
  writeFileSync(join(workbench, "observe.js"), "diagnostic module");
  writeFileSync(join(workbench, "release-diagnostics.js"), "release module");
  writeFileSync(join(frontend, "diagnostics.js"), "diagnostic module");
  const { published, pageModule, pageModuleName } = frontendSources(workbench, frontend, true);
  assert.deepEqual(published.map(({ path, bytes }) => [path, bytes.toString()]), [
    ["index.html", '<script type="importmap">staged map</script>'],
    [join("runtime", "start.js"), "export {};"],
  ]);
  assert.equal(pageModule.toString(), "diagnostic module");
  assert.equal(pageModuleName, "page diagnostics module observe.js");
  assert.throws(() => frontendSources(workbench, frontend, false),
    /diagnostics\.js is not release-diagnostics\.js of the workbench; the frontend was staged for another kind of build/);
});

// A host without a main page embeds the view root and no page diagnostic module (docs/spec/hosts.md#mygo-host).
test("the view root of a host without a main page is every staged file, and the audit asks for no page module", (t) => {
  const frontend = mkdtempSync(join(tmpdir(), "soksak-release-view-root-"));
  t.after(() => rmSync(frontend, { recursive: true }));
  mkdirSync(join(frontend, "modules/soksak"), { recursive: true });
  writeFileSync(join(frontend, "environment.json"), "{\"name\":\"soksak\"}");
  writeFileSync(join(frontend, "modules/soksak/card.js"), "export const card = 1;");
  const sources = viewRootSources(frontend);
  assert.deepEqual(sources.published.map(({ path, bytes }) => [path, bytes.toString()]).sort(), [
    ["environment.json", "{\"name\":\"soksak\"}"],
    [join("modules", "soksak", "card.js"), "export const card = 1;"],
  ]);
  const audited = (text) => {
    const errors = [];
    auditFrontend(errors, "app", text, sources);
    return errors;
  };
  assert.deepEqual(audited(executable("{\"name\":\"soksak\"}", "export const card = 1;")), []);
  assert.deepEqual(audited(executable("{\"name\":\"soksak\"}")),
    [`app: does not embed a readable frontend; missing ${join("modules", "soksak", "card.js")}`]);
});

test("release CLI inspects the supplied bundles instead of default release paths", { timeout: 5000 }, (t) => {
  const dir = mkdtempSync(join(tmpdir(), "soksak-release-paths-"));
  t.after(() => rmSync(dir, { recursive: true }));
  const wails = join(dir, "isolated-wails.app");
  const tauri = join(dir, "isolated-tauri.app");
  const mygo = join(dir, "isolated-mygo.app");
  const gpuikit = join(dir, "isolated-gpuikit.app");
  const stderr = check(["--macos-minimum", "14.4", "--wailsv3-bundle", wails, "--tauriv2-bundle", tauri, "--mygo-bundle", mygo,
    "--gpuikit-bundle", gpuikit]);
  assert.ok(stderr.includes(join(wails, "Contents/MacOS/sok-wailsv3") + ": missing"), stderr);
  assert.ok(stderr.includes(join(tauri, "Contents/MacOS/sok-tauriv2") + ": missing"), stderr);
  assert.ok(stderr.includes(join(mygo, "Contents/MacOS/sok-mygo") + ": missing"), stderr);
  assert.ok(stderr.includes(join(gpuikit, "Contents/MacOS/sok-gpuikit") + ": missing"), stderr);
});

for (const [host, other] of [["wailsv3", "tauriv2"], ["tauriv2", "mygo"], ["mygo", "gpuikit"], ["gpuikit", "wailsv3"]]) {
  test(`release CLI audits only the explicitly selected ${host} bundle`, { timeout: 5000 }, (t) => {
    const dir = mkdtempSync(join(tmpdir(), "soksak-release-host-path-"));
    t.after(() => rmSync(dir, { recursive: true }));
    const bundle = join(dir, `isolated-${host}.app`);
    const stderr = check(["--host", host, "--macos-minimum", "14.4", `--${host}-bundle`, bundle]);
    assert.ok(stderr.includes(join(bundle, `Contents/MacOS/sok-${host}`) + ": missing"), stderr);
    assert.doesNotMatch(stderr, new RegExp(`sok-${other}:`), stderr);
    assert.doesNotMatch(stderr, /required release options/, stderr);
  });

  test(`release CLI rejects an unselected ${other} bundle in ${host} mode`, { timeout: 5000 }, () => {
    const stderr = check([
      "--host", host,
      "--macos-minimum", "14.4",
      `--${host}-bundle`, "selected.app",
      `--${other}-bundle`, "unselected.app",
    ]);
    assert.match(stderr, new RegExp(`--${other}-bundle is not accepted with --host ${host}`), stderr);
  });

  test(`release CLI rejects an unselected ${other} application directory in ${host} mode`, { timeout: 5000 }, () => {
    const stderr = check([
      "--host", host,
      "--macos-minimum", "14.4",
      `--${host}-bundle`, "selected.app",
      `--${other}-app`, "unselected",
    ]);
    assert.match(stderr, new RegExp(`--${other}-app is not accepted with --host ${host}`), stderr);
  });
}

test("release CLI identifies a missing minimum in selected-host mode", { timeout: 5000 }, () => {
  assert.match(check(["--host", "wailsv3", "--wailsv3-bundle", "selected.app"]), /required release option: --macos-minimum VERSION/);
});

test("release CLI preserves the default audit of every host bundle", { timeout: 5000 }, (t) => {
  const dir = mkdtempSync(join(tmpdir(), "soksak-release-both-paths-"));
  t.after(() => rmSync(dir, { recursive: true }));
  const wails = join(dir, "isolated-wails.app");
  const tauri = join(dir, "isolated-tauri.app");
  const mygo = join(dir, "isolated-mygo.app");
  const gpuikit = join(dir, "isolated-gpuikit.app");
  const stderr = check(["--macos-minimum", "14.4", "--wailsv3-bundle", wails, "--tauriv2-bundle", tauri, "--mygo-bundle", mygo,
    "--gpuikit-bundle", gpuikit]);
  assert.ok(stderr.includes(join(wails, "Contents/MacOS/sok-wailsv3") + ": missing"), stderr);
  assert.ok(stderr.includes(join(tauri, "Contents/MacOS/sok-tauriv2") + ": missing"), stderr);
  assert.ok(stderr.includes(join(mygo, "Contents/MacOS/sok-mygo") + ": missing"), stderr);
  assert.ok(stderr.includes(join(gpuikit, "Contents/MacOS/sok-gpuikit") + ": missing"), stderr);
});

/**
 * Makes the application directory of each host with a staged frontend and the workbench package that it depends on. The
 * directories are fixtures, so the check reads no frontend that the checkout staged.
 */
function applications(t) {
  const dir = mkdtempSync(join(tmpdir(), "soksak-release-apps-"));
  t.after(() => rmSync(dir, { recursive: true }));
  const args = [];
  for (const app of ["wailsv3", "tauriv2"]) {
    const appDir = join(dir, app);
    writeFileSync(join(mkdirSync(appDir, { recursive: true }), "environment.json"), JSON.stringify({ runtime: "runtime" }));
    const workbench = join(appDir, "node_modules/@soksak/workbench");
    const frontend = join(appDir, "src/frontend");
    mkdirSync(workbench, { recursive: true });
    mkdirSync(frontend, { recursive: true });
    writeFileSync(join(workbench, "package.json"), JSON.stringify({ name: "@soksak/workbench", exports: { "./package.json": "./package.json" }, files: ["index.html"] }));
    writeFileSync(join(workbench, "index.html"), "<main>source</main>");
    writeFileSync(join(workbench, "observe.js"), "diagnostic module");
    writeFileSync(join(frontend, "index.html"), "<main>staged</main>");
    writeFileSync(join(frontend, "diagnostics.js"), "diagnostic module");
    args.push(`--${app}-app`, appDir);
  }
  // An application without a runtime has no main page, so its frontend is the staged view root.
  const mygo = join(dir, "mygo");
  mkdirSync(join(mygo, "src/frontend/modules"), { recursive: true });
  writeFileSync(join(mygo, "environment.json"), "{}");
  writeFileSync(join(mygo, "src/frontend/modules/view.js"), "staged view root");
  args.push("--mygo-app", mygo);
  // The gpuikit application has no main page either, and stages its view root in frontend, which its bundle carries as a folder.
  const gpuikit = join(dir, "gpuikit");
  mkdirSync(join(gpuikit, "frontend/modules"), { recursive: true });
  writeFileSync(join(gpuikit, "environment.json"), "{}");
  writeFileSync(join(gpuikit, "frontend/modules/view.js"), "staged view root");
  writeFileSync(join(gpuikit, "frontend/modules/panel.js"), "staged panel");
  args.push("--gpuikit-app", gpuikit);
  return args;
}

test("release CLI inspects every executable in the bundle", { timeout: 5000 }, (t) => {
  const { paths, args } = bundles(t, { tauriv2: "\0sp_diag_probe\0" });
  const stderr = check([...args, ...applications(t)]);
  assert.ok(stderr.includes(`${join(paths.tauriv2.executables, "soksak-fixture-sidecar")}: contains a sidecar diagnostic symbol`), stderr);
  assert.ok(stderr.includes(`${join(paths.wailsv3.executables, "sok-wailsv3")}: does not embed a readable frontend`), stderr);
  assert.ok(stderr.includes(`${join(paths.mygo.executables, "sok-mygo")}: does not embed a readable frontend; missing ${join("modules", "view.js")}`), stderr);
  // The staged files are read in the order of their names, so panel.js comes before view.js.
  assert.ok(stderr.includes(`${join(paths.gpuikit.executables, "frontend")}: does not hold the staged frontend; missing or changed ${join("modules", "panel.js")}, ${join("modules", "view.js")}`), stderr);
  assert.doesNotMatch(stderr, /sok-gpuikit: does not embed/, "the executable of a folder frontend is not searched for an embedded frontend");
  assert.doesNotMatch(stderr, /frontend: contains a /, "the frontend folder is not read as an executable");
});

// The gpuikit application reads its pages from the folder frontend beside its executable (apps/gpuikit/src/main.rs), so the audit
// compares that folder with the staged view root file by file: a copied file passes and a changed one is named.
test("release CLI compares the frontend folder of the gpuikit bundle with its staged view root", { timeout: 5000 }, (t) => {
  const { paths, args } = bundles(t, {}, { [join("modules", "view.js")]: "staged view root", [join("modules", "panel.js")]: "changed panel" });
  const stderr = check([...args, ...applications(t)]);
  assert.ok(stderr.includes(`${join(paths.gpuikit.executables, "frontend")}: does not hold the staged frontend; missing or changed ${join("modules", "panel.js")}`), stderr);
  assert.doesNotMatch(stderr, new RegExp(`missing or changed [^\\n]*${join("modules", "view.js").replace(/[.\\/]/g, "\\$&")}`), stderr);
});

for (const [name, args, message] of [
  ["missing paths", [], /required release options/],
  ["missing minimum", ["--wailsv3-bundle", "a", "--tauriv2-bundle", "b"], /required release options/],
  ["invalid minimum", ["--macos-minimum", "fourteen"], /requires a macOS version/],
  ["duplicate minimum", ["--macos-minimum", "14.4", "--macos-minimum", "14.4"], /duplicate release option/],
  ["unknown option", ["--unknown"], /Unknown option '--unknown'/],
  ["missing value", ["--wailsv3-bundle"], /argument missing/],
  ["empty value", ["--wailsv3-bundle", ""], /requires a bundle path/],
  ["option as value", ["--wailsv3-bundle", "--tauriv2-bundle"], /argument is ambiguous/],
  ["duplicate option", ["--wailsv3-bundle", "a", "--wailsv3-bundle", "b"], /duplicate release option/],
  ["unknown host", ["--host", "other", "--macos-minimum", "14.4", "--wailsv3-bundle", "a"], /--host must be wailsv3, tauriv2, mygo or gpuikit/],
  ["missing selected host bundle", ["--host", "wailsv3", "--macos-minimum", "14.4"], /required release option: --wailsv3-bundle PATH/],
  ["empty selected host bundle", ["--host", "wailsv3", "--macos-minimum", "14.4", "--wailsv3-bundle", ""], /--wailsv3-bundle requires a bundle path/],
  ["duplicate host", ["--host", "wailsv3", "--host", "tauriv2", "--macos-minimum", "14.4", "--wailsv3-bundle", "a"], /duplicate release option: --host/],
]) {
  test(`release CLI rejects ${name}`, { timeout: 5000 }, () => {
    assert.match(check(args), message);
  });
}

// While the version is 0.0.x, a release is a diagnostic build, so its executables carry the diagnostic methods; a later
// version series carries none (AGENTS.md, F124).
test("a 0.0.x release requires the diagnostic methods and a later release refuses them", () => {
  assert.equal(diagnosticRelease("0.0.8"), true);
  assert.equal(diagnosticRelease("0.1.0"), false);
  const audited = (text, required) => {
    const errors = [];
    auditDiagnostics(errors, "app", text, required);
    return errors;
  };
  const diagnostic = executable("diagnostics.capture.still", "sp_capture_start");
  const plain = executable("host.window", "page");
  assert.deepEqual(audited(diagnostic, true), []);
  assert.deepEqual(audited(plain, true), ["app: lacks the diagnostic methods that a 0.0.x release carries"]);
  assert.deepEqual(audited(plain, false), []);
  assert.match(audited(diagnostic, false).join("\n"), /app: contains a diagnostic method/);
});
