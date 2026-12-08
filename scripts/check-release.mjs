// Checks the diagnostic code of the release bundles. While the version is 0.0.x every release is a diagnostic build
// (AGENTS.md), so its executables carry the diagnostic methods and the frontend embeds the page diagnostic module; a
// later version series carries no diagnostic code and embeds the release page diagnostic module.
//
// Diagnostic code (the diagnostic methods of the host, window recording, the page diagnostic module) is included only in diagnostic builds. This check
// reads every executable in Contents/MacOS of the given bundle. Each application puts the frontend into the executable without compression,
// so every file that the workbench publishes and the release page diagnostic module must appear verbatim in the executable for
// the frontend to be checked. If any is missing, the frontend cannot be read and the check reports an error. The workbench is found as a dependency of the application
// package.json. An application whose environment.json names no runtime has no main page, so its frontend is the staged view root, every file of its frontend folder. Plugins and sidecars are not in the bundle; they are installed into the configuration folder (docs/spec/installation.md).
// `make check-release` runs the release build first.
//
// The check compares each selected bundle with the macOS minimum of the Makefile (`MACOS_MINIMUM`): Info.plist declares
// it in LSMinimumSystemVersion, the application executable is built for it, and no other executable is built for a newer
// macOS (docs/spec/hosts.md#packagesnative). Without --host, every application bundle remains required.
//
//   node scripts/check-release.mjs --macos-minimum VERSION --wailsv3-bundle PATH --tauriv2-bundle PATH --mygo-bundle PATH --gpuikit-bundle PATH
//   node scripts/check-release.mjs --host wailsv3|tauriv2|mygo|gpuikit --macos-minimum VERSION --<host>-bundle PATH
// The frontend of a host is read from its application directory, apps/<host> of the checkout unless --<host>-app DIR
// gives another one; the application directory holds the staged frontend (src/frontend, or frontend for gpuikit) and the workbench
// dependency. The gpuikit application reads its pages from the folder frontend beside its executable, so its bundle holds that
// folder in Contents/MacOS instead of a frontend in the executable.
import { parseArgs } from "node:util";
import { existsSync, readFileSync, readdirSync, statSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join, resolve } from "node:path";
import { plistString, RELEASE } from "./check-versions.mjs";
import { urlPath } from "./url-path.mjs";

const ROOT = urlPath(new URL("../", import.meta.url));

const APPS = ["wailsv3", "tauriv2", "mygo", "gpuikit"];

/** The folder of the staged frontend in the application directory of each host, and the hosts that read it from a folder of the bundle. */
const STAGED_FRONTEND = { gpuikit: "frontend" };
const FOLDER_FRONTEND = new Set(["gpuikit"]);

/** The markers of diagnostic code: diagnostic method names, recording library symbols, and sidecar diagnostic symbols. */
const MARKS = [
  { what: "diagnostic method", pattern: /diagnostics\.(fixture|drag|knob|transcript|capture|modal|surface|window\.draw-covered|windows\.raise)/ },
  { what: "window capture symbol", pattern: /sp_capture_/ },
  // A release executable with symbols stripped has no sp_capture_. The ObjC class names of the recording remain as strings.
  { what: "window capture class", pattern: /SPCapture/ },
  { what: "sidecar diagnostic symbol", pattern: /sp_diag_/ },
  // The release build does not declare the diagnostic argument --registry-ca (docs/spec/hosts.md#application-arguments).
  { what: "diagnostic argument", pattern: /registry-ca/ },
  // Nor --system-notifications, which turns the system notifications of a window check off.
  { what: "diagnostic argument", pattern: /system-notifications/ },
];

/** Whether a release of version is a diagnostic build: every 0.0.x release is one (AGENTS.md). */
export const diagnosticRelease = (version) => /^0\.0\./.test(version);

/**
 * Audits the diagnostic code of an executable. A diagnostic release requires the diagnostic methods; another release
 * refuses every diagnostic mark.
 */
export function auditDiagnostics(errors, label, text, required) {
  if (!required) return find(errors, label, text);
  if (!MARKS[0].pattern.test(text)) errors.push(`${label}: lacks the diagnostic methods that a 0.0.x release carries`);
}

// Finds diagnostic markers in the text. Adds each one found to the errors array.
export const find = (errors, label, text) => {
  for (const mark of MARKS) {
    if (mark.pattern.test(text)) errors.push(`${label}: contains a ${mark.what} (${mark.pattern.exec(text)[0]})`);
  }
};

const latin1 = (bytes) => Buffer.from(bytes).toString("latin1");

/**
 * Checks the frontend included in an application executable. text is the executable read as latin1.
 * published is the files {path, bytes} that the workbench publishes, and releaseModule is the bytes of the release page diagnostic module.
 * If a published file or the release module is not present verbatim, the check reports that the frontend cannot be read. A frontend
 * without a main page has no page module: pageModule is null.
 */
export function auditFrontend(errors, label, text, { published, pageModule, pageModuleName }) {
  const missing = published.filter((file) => !text.includes(latin1(file.bytes))).map((file) => file.path);
  if (pageModule !== null && !text.includes(latin1(pageModule))) missing.push(pageModuleName);
  if (missing.length) errors.push(`${label}: does not embed a readable frontend; missing ${missing.join(", ")}`);
}

/** The minimum macOS version of a thin 64-bit Mach-O executable, from LC_BUILD_VERSION or LC_VERSION_MIN_MACOSX. */
export function machoMinimum(bytes) {
  if (bytes.length < 32 || bytes.readUInt32LE(0) !== 0xfeedfacf) throw new Error("not a 64-bit Mach-O executable");
  const count = bytes.readUInt32LE(16);
  for (let offset = 32, index = 0; index < count && offset + 16 <= bytes.length; index += 1) {
    const cmd = bytes.readUInt32LE(offset);
    const at = cmd === 0x32 ? offset + 12 : cmd === 0x24 ? offset + 8 : -1;
    if (at >= 0) {
      const encoded = bytes.readUInt32LE(at);
      const patch = encoded & 0xff;
      return `${encoded >>> 16}.${(encoded >>> 8) & 0xff}${patch ? `.${patch}` : ""}`;
    }
    offset += bytes.readUInt32LE(offset + 4);
  }
  throw new Error("declares no minimum macOS version");
}

/** Negative, zero or positive as version a is older than, equal to or newer than version b. */
function compareVersions(a, b) {
  const [x, y] = [a, b].map((version) => version.split(".").map(Number));
  for (let index = 0; index < Math.max(x.length, y.length); index += 1) {
    const difference = (x[index] ?? 0) - (y[index] ?? 0); // default: a missing component is 0
    if (difference) return difference;
  }
  return 0;
}

/**
 * Compares a bundle with the macOS minimum. plist is the text of Contents/Info.plist; executables are
 * {path, application, minimum}. The application executable is built for the minimum, and no other executable is
 * built for a newer macOS.
 */
export function auditMinimum(errors, bundle, minimum, plist, executables) {
  const declared = plistString(plist, "LSMinimumSystemVersion");
  // default: an absent key is reported as missing.
  if (declared !== minimum) errors.push(`${join(bundle, "Contents/Info.plist")}: LSMinimumSystemVersion is ${declared ?? "missing"}, not the macOS minimum ${minimum}`);
  for (const executable of executables) {
    if (executable.application && compareVersions(executable.minimum, minimum) !== 0) {
      errors.push(`${executable.path}: built for macOS ${executable.minimum}, not the macOS minimum ${minimum}`);
    } else if (compareVersions(executable.minimum, minimum) > 0) {
      errors.push(`${executable.path}: built for macOS ${executable.minimum}, newer than the macOS minimum ${minimum}`);
    }
  }
}

/** Finds the directory of package name by the dependencies of package from. */
function packageDir(from, name) {
  return dirname(createRequire(join(from, "package.json")).resolve(`${name}/package.json`));
}

/** Expands a directory entry into the files below it. */
function* expand(dir, path) {
  const full = join(dir, path);
  if (!statSync(full).isDirectory()) yield path;
  else for (const name of readdirSync(full)) yield* expand(dir, join(path, name));
}

/**
 * The files that a release embeds: each published file of the workbench as staging wrote it into the frontend folder of
 * the application, and the page diagnostic module, which staging copies as diagnostics.js (the diagnostic module observe.js
 * in a diagnostic release, the release module otherwise). Staging changes some published files, such as the import map
 * of index.html, so the files of the workbench package are not the embedded files.
 */
export function frontendSources(workbench, frontend, diagnostic) {
  const { files } = JSON.parse(readFileSync(join(workbench, "package.json"), "utf8"));
  const published = files.flatMap((file) => [...expand(workbench, file)]).map((path) => ({ path, bytes: readFileSync(join(frontend, path)) }));
  const source = diagnostic ? "observe.js" : "release-diagnostics.js";
  const pageModule = readFileSync(join(frontend, "diagnostics.js"));
  if (!pageModule.equals(readFileSync(join(workbench, source)))) {
    throw new Error(`${join(frontend, "diagnostics.js")} is not ${source} of the workbench; the frontend was staged for another kind of build`);
  }
  return { published, pageModule, pageModuleName: `page diagnostics module ${source}` };
}

/** The files that a release of an application without a main page embeds: every file of the staged view root, and no page module. */
export function viewRootSources(frontend) {
  const published = [...expand(frontend, "")].map((path) => ({ path, bytes: readFileSync(join(frontend, path)) }));
  return { published, pageModule: null, pageModuleName: null };
}

/**
 * Checks a frontend that the application reads from the folder `folder` of its bundle: each file of sources is in the folder with the
 * same bytes, and so is the page module, diagnostics.js.
 */
export function auditFolderFrontend(errors, folder, { published, pageModule, pageModuleName }) {
  const same = (path, bytes) => existsSync(join(folder, path)) && readFileSync(join(folder, path)).equals(bytes);
  const missing = published.filter((file) => !same(file.path, file.bytes)).map((file) => file.path);
  if (pageModule !== null && !same("diagnostics.js", pageModule)) missing.push(pageModuleName);
  if (missing.length) errors.push(`${folder}: does not hold the staged frontend; missing or changed ${missing.join(", ")}`);
}

/**
 * The frontend that the application directory staged. An application whose environment.json names a runtime has a main page, so the
 * workbench that it depends on says which files staging wrote; any other application staged the view root.
 */
function applicationSources(appDir, diagnostic, app) {
  const frontend = join(appDir, STAGED_FRONTEND[app] ?? "src/frontend");
  const { runtime } = JSON.parse(readFileSync(join(appDir, "environment.json"), "utf8"));
  return runtime === undefined ? viewRootSources(frontend) : frontendSources(packageDir(appDir, "@soksak/workbench"), frontend, diagnostic);
}

// Runs the check only when executed directly as a CLI.
if (import.meta.main) {
  // parseArgs keeps the last value of a repeated option, so a repeated option is found from the tokens and refused.
  const { values, tokens } = parseArgs({
    strict: true, tokens: true,
    options: Object.fromEntries([["host", { type: "string" }], ["macos-minimum", { type: "string" }], ...APPS.map((app) => [`${app}-bundle`, { type: "string" }]), ...APPS.map((app) => [`${app}-app`, { type: "string" }])]),
  });
  const seen = new Set();
  for (const token of tokens.filter((entry) => entry.kind === "option")) {
    if (seen.has(token.name)) throw new Error(`duplicate release option: --${token.name}`);
    seen.add(token.name);
  }
  const selectedHost = values.host;
  if (selectedHost !== undefined && !APPS.includes(selectedHost)) throw new Error("--host must be wailsv3, tauriv2, mygo or gpuikit");
  const apps = selectedHost === undefined ? APPS : [selectedHost];
  const minimum = values["macos-minimum"];
  if (minimum !== undefined && !/^\d+\.\d+(?:\.\d+)?$/.test(minimum)) throw new Error("--macos-minimum requires a macOS version such as 14.4");
  const bundles = new Map();
  for (const app of APPS) {
    const path = values[`${app}-bundle`];
    if (path === undefined) continue;
    if (path === "") throw new Error(`--${app}-bundle requires a bundle path`);
    if (selectedHost !== undefined && app !== selectedHost) {
      throw new Error(`--${app}-bundle is not accepted with --host ${selectedHost}`);
    }
    bundles.set(app, resolve(path));
  }
  const appDirs = new Map();
  for (const app of APPS) {
    const path = values[`${app}-app`];
    if (path === undefined) continue;
    if (path === "") throw new Error(`--${app}-app requires a directory path`);
    if (selectedHost !== undefined && app !== selectedHost) {
      throw new Error(`--${app}-app is not accepted with --host ${selectedHost}`);
    }
    appDirs.set(app, resolve(path));
  }
  if (selectedHost !== undefined) {
    if (minimum === undefined) throw new Error("required release option: --macos-minimum VERSION");
    if (!bundles.has(selectedHost)) {
      throw new Error(`required release option: --${selectedHost}-bundle PATH`);
    }
  } else if (minimum === undefined || bundles.size !== APPS.length) {
    throw new Error("required release options: --macos-minimum VERSION --wailsv3-bundle PATH --tauriv2-bundle PATH --mygo-bundle PATH --gpuikit-bundle PATH");
  }
  const errors = [];
  // The version of the release is the declared workspace version.
  const version = RELEASE;
  const diagnostic = diagnosticRelease(version);

  for (const app of apps) {
    // The application and the command line sok are in Contents/MacOS of the bundle (docs/spec/hosts.md).
    const executables = join(bundles.get(app), "Contents", "MacOS");
    const executable = join(executables, `sok-${app}`);
    if (!existsSync(executable)) {
      errors.push(`${executable}: missing; run the release build first`);
      continue;
    }
    // The executable is read as bytes. The markers are ASCII, so interpreting as latin1 does not change positions.
    const built = [];
    const sources = applicationSources(appDirs.get(app) ?? join(ROOT, "apps", app), diagnostic, app);
    if (FOLDER_FRONTEND.has(app)) {
      const folder = join(executables, "frontend");
      auditFolderFrontend(errors, folder, sources);
      // An embedded frontend is read with the bytes of its executable; a frontend in a folder of the bundle is read file by file, so a
      // release that carries no diagnostics finds no marker in it either.
      if (!diagnostic && existsSync(folder)) {
        for (const name of readdirSync(folder, { recursive: true })) {
          const path = join(folder, name);
          if (statSync(path).isFile()) find(errors, path, latin1(readFileSync(path)));
        }
      }
    }
    for (const name of readdirSync(executables)) {
      const path = join(executables, name);
      // The frontend folder of an application that reads its pages from the bundle is checked above, file by file.
      if (FOLDER_FRONTEND.has(app) && name === "frontend") continue;
      const bytes = readFileSync(path);
      const text = latin1(bytes);
      // A diagnostic release requires the diagnostic methods in the application and in sok; the other executables
      // are sidecar helpers that carry none.
      if (path === executable || name === "sok") auditDiagnostics(errors, path, text, diagnostic);
      else find(errors, path, text);
      if (path === executable && !FOLDER_FRONTEND.has(app)) auditFrontend(errors, path, text, sources);
      try {
        built.push({ path, application: path === executable, minimum: machoMinimum(bytes) });
      } catch (error) {
        errors.push(`${path}: ${error.message}`);
      }
    }
    const plist = join(bundles.get(app), "Contents", "Info.plist");
    auditMinimum(errors, bundles.get(app), minimum, existsSync(plist) ? readFileSync(plist, "utf8") : "", built);
  }

  if (errors.length) {
    console.error(errors.join("\n"));
    process.exitCode = 1;
  } else {
    console.log(`Release checks passed: ${apps.join(", ")}, ${diagnostic ? "diagnostic" : "without diagnostics"} for version ${version}`);
  }
}
