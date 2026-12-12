// Validates the format of a plugin manifest (plugin.json) and of an application environment.json.
//
// The workbench validates each loaded file with these functions; plugins and applications validate their own
// files with the same functions in their tests.

/*
 * Path rules of the staged frontend.
 *
 * Workbench files are placed in the document root. Other modules are placed under `modules/<package.json name>/`
 * with their path inside the package. Runtime modules are placed in `runtime/`.
 */
import { isAbsolutePath } from "./absolute-path.js";
import { createBinder, roleOf } from "./binder.js";
import pluginCategoryCases from "./contract/plugin-categories.json" with { type: "json" };
import { causeCids, isCommandCaller } from "./calls.js";
import { scalarLength } from "./tab-notice.js";
import { TONES } from "./ui-shapes.js";
import { viewThemeApply } from "./ui-frames.js";

export { INTERACTIVE, commandOf, createBinder, labelText, valueOf } from "./binder.js";
export { LAYER_FRAME_ELEMENTS, surfaceDocumentEntry } from "./surface-document.js";
export { focusedExposedElement, focusedExposure } from "./focus.js";
export { DOCUMENT_ACTIONS, DOCUMENT_NAME, observeRegionInsets, regionInsets } from "./document-region.js";
export { IMAGE_NAME } from "./image-region.js";
export { createPluginRuntime, LOG_LEVELS } from "./plugin-runtime.js";
export { isAbsolutePath } from "./absolute-path.js";
export { createSurfaceContext, mountSurfaceModule, originFault, releaseSurfaceReady } from "./surface.js";
export { createSurfaceCompositionController } from "./surface-composition.js";
export { orderedSidecar } from "./sidecar-port.js";
export { CLIPBOARD_TYPES, ClipboardError, base64Of, bytesFrom, createClipboardBridge, shellQuotePath } from "./clipboard.js";
export { createLinkBridge } from "./links.js";
export { drawList } from "./list.js";
export { createOperationCids } from "./operation.js";
export { causeCids, commandCaller, createCalls, ENDED_CALLS_KEPT, isCommandCaller, PEER_LOST_REASONS } from "./calls.js";
export { checkNotice, checkNoticeDone, checkNoticeProgress, NOTICE_KINDS, NOTICE_LABEL_LIMIT, NOTICE_TEXT_LIMIT, NOTICE_TITLE_LIMIT, scalarLength } from "./tab-notice.js";

export const ENVIRONMENT = "environment.json";
export const MANIFEST = "plugin.json";
export const SIDECAR = "sidecar.json";
export const RUNTIME = "runtime";
/** The declaration file of the entries that the core exposes. It is in the workbench package root. */
export const EXPOSURE = "exposure.json";
/** The diagnostic declaration file at the root of a plugin. Only diagnostic builds stage it. */
export const DIAGNOSTICS = "diagnostics.json";
/** The list of plugin diagnostics declarations in the staging root. It is {} unless the build is a diagnostic build. */
/** The document in which the host provides the list of plugins installed in the configuration folder (installed plugin provision in docs/spec/installation.md). */
export const INSTALLED_PLUGINS = "installed-plugins.json";
/** The list of the core targets of the view import map in the staged frontend, written by the staging tool from viewCoreTargets. */
export const CORE_ROOT_FILE = "core-root.json";
/** The view import map of the staged frontend, written by the staging tool as the JSON text of VIEW_IMPORTS; each host passes the text to the view handler (docs/spec/plugin-processes.md, rule 4). */
export const VIEW_IMPORTS_FILE = "view-imports.json";

/** Returns a path inside the package as a path relative to the document root. */
export const modulePath = (name, path) => `modules/${name}/${path}`;

/** The kinds of the replay inputs, which `replay.inputs` of a sidecar.json maps to event names (docs/spec/replay.md#records). */
const REPLAY_KINDS = ["output", "write", "resize", "selection", "viewport", "theme"];

/** The imports of the import map that every page declares. A page has an import map equal to this value. */
export const PAGE_IMPORTS = Object.freeze({
  "soksak": `/${modulePath("soksak", "dist/index.js")}`,
  "@soksak/plugin-api": `/${modulePath("@soksak/plugin-api", "index.js")}`,
  "@soksak/plugin-api/bounded-json.js": `/${modulePath("@soksak/plugin-api", "bounded-json.js")}`,
  "@soksak/plugin-api/log-batch.js": `/${modulePath("@soksak/plugin-api", "log-batch.js")}`,
  "@soksak/plugin-api/page": `/${modulePath("@soksak/plugin-api", "page.js")}`,
  "@soksak/plugin-api/screen-hash": `/${modulePath("@soksak/plugin-api", "screen-hash.js")}`,
  "@soksak/plugin-api/command-route": `/${modulePath("@soksak/plugin-api", "command-route.js")}`,
  "@soksak/plugin-api/view-commands": `/${modulePath("@soksak/plugin-api", "view-commands.js")}`,
  "@soksak/plugin-api/view-events": `/${modulePath("@soksak/plugin-api", "view-events.js")}`,
  "@soksak/plugin-api/view-answer": `/${modulePath("@soksak/plugin-api", "view-answer.js")}`,
  "@soksak/runtime": `/${RUNTIME}/index.js`,
  "@soksak/shared/": "/shared/",
  "@soksak/workbench/": "/",
});

/** Returns the declared workbench page import map; diagnostic builds add the helper imported by plugin diagnostic modules. */
export function pageImportsForBuild({ diagnostics }) {
  if (typeof diagnostics !== "boolean") throw new TypeError("pageImportsForBuild requires diagnostics as a boolean");
  if (!diagnostics) return PAGE_IMPORTS;
  return Object.freeze({
    ...PAGE_IMPORTS,
    "@soksak/plugin-api/diagnostic-view-frames": `/${modulePath("@soksak/plugin-api", "diagnostic-view-frames.js")}`,
  });
}

/** The six entries of the release view import map (docs/spec/plugins.md, view page). */
export const VIEW_IMPORTS = Object.freeze({
  "soksak": `soksak://core/${modulePath("soksak", "dist/index.js")}`,
  "@soksak/plugin-api": `soksak://core/${modulePath("@soksak/plugin-api", "index.js")}`,
  "@soksak/plugin-api/view": `soksak://core/${modulePath("@soksak/plugin-api", "view.js")}`,
  "@soksak/plugin-api/ui": `soksak://core/${modulePath("@soksak/plugin-api", "ui.js")}`,
  "@soksak/plugin-api/screen-hash": `soksak://core/${modulePath("@soksak/plugin-api", "screen-hash.js")}`,
  "@soksak/shared/": "soksak://core/shared/",
});

/** Returns the declared view import map for the build; diagnostic builds add only the diagnostic view observer entry. */
export function viewImports({ diagnostics }) {
  if (typeof diagnostics !== "boolean") throw new TypeError("viewImports requires diagnostics as a boolean");
  if (!diagnostics) return VIEW_IMPORTS;
  return Object.freeze({
    ...VIEW_IMPORTS,
    "@soksak/plugin-api/diagnostic-view-frames": `soksak://core/${modulePath("@soksak/plugin-api", "diagnostic-view-frames.js")}`,
  });
}

/** The entry files of the view import closure, by package name (docs/spec/plugin-processes.md, rule 4). */
const VIEW_CLOSURE_ENTRIES = Object.freeze({
  "@soksak/plugin-api": Object.freeze(["index.js", "view.js", "ui.js", "screen-hash.js"]),
  "soksak": Object.freeze(["dist/index.js"]),
});

/** Returns the specifiers of the static imports, dynamic imports and re-exports of a module, without comments. */
export function importSpecifiers(source) {
  const code = source.replace(/\/\*[\s\S]*?\*\//g, "").replace(/^\s*\/\/.*$/gm, "");
  const found = [];
  const pattern = /\bfrom\s+["']([^"']+)["']|\bimport\s+["']([^"']+)["']|\bimport\(\s*["']([^"']+)["']\s*\)/g;
  // Each alternative of the pattern has one capture group; the group that did not match is undefined.
  for (const match of code.matchAll(pattern)) found.push(match.slice(1).find((group) => group !== undefined));
  return found;
}

/**
 * Returns the core root paths (`/modules/<package>/<file>`) of the files that the import closure of the view entries reaches,
 * sorted and without repeats. `read(name, file)` returns the source of a file of the package `name`, or undefined when the
 * package has no such file. A core target imports only relative paths inside its own package; any other import fails.
 * The staging tool writes the result to core-root.json, which each host reads as the list of its core targets.
 */
export function viewCoreTargets(read) {
  const reached = new Map();
  const pending = Object.entries(VIEW_CLOSURE_ENTRIES).flatMap(([name, files]) => files.map((file) => [name, file]));
  while (pending.length > 0) {
    const [name, file] = pending.shift();
    const key = `${name}/${file}`;
    if (reached.has(key)) continue;
    reached.set(key, `/${modulePath(name, file)}`);
    const source = read(name, file);
    if (source === undefined) throw new Error(`${key} is missing`);
    for (const specifier of importSpecifiers(source)) {
      if (!specifier.startsWith("./") && !specifier.startsWith("../")) {
        throw new Error(`${key} imports ${specifier}, which a core target may not import`);
      }
      const target = joinInside(file, specifier);
      if (target === undefined) throw new Error(`${key} imports ${specifier}, which is outside the package`);
      const targetKey = `${name}/${target}`;
      if (!reached.has(targetKey)) {
        if (read(name, target) === undefined) throw new Error(`${key} imports ${specifier}, which is missing`);
        pending.push([name, target]);
      }
    }
  }
  return [...reached.values()].sort();
}

/** Joins a relative specifier to the directory of a file of a package. Returns undefined when the path leaves the package. */
function joinInside(file, specifier) {
  const parts = file.includes("/") ? file.slice(0, file.lastIndexOf("/")).split("/") : [];
  for (const part of specifier.split("/")) {
    if (part === "" || part === ".") continue;
    if (part !== "..") {
      parts.push(part);
    } else if (parts.length > 0) {
      parts.pop();
    } else {
      return undefined;
    }
  }
  return parts.join("/");
}

/** Reads the import map object of an HTML document. Throws unless the document has exactly one import map. */
function importMap(html) {
  const maps = [...html.matchAll(/<script type="importmap">([\s\S]*?)<\/script>/g)];
  if (maps.length !== 1) throw new Error(`expected one import map, found ${maps.length}`);
  return JSON.parse(maps[0][1]);
}

/** Reads the imports of the import map from an HTML document. Throws unless the document has exactly one import map. */
export function pageImports(html) {
  return importMap(html).imports;
}

export { checkViewPage } from "./view-page.js";

const ID = /^[a-z][a-z0-9-]*$/;
const PACKAGE = /^(@[a-z0-9-]+\/)?[a-z0-9-]+$/;
const REGION = /^[a-z0-9][a-z0-9-]{0,63}$/;
const TOKEN = /^--[a-z][a-z0-9-]*$/;
const SETTING = /^[a-z][A-Za-z0-9-]*(?:\.[a-z][A-Za-z0-9-]*)*$/;

const isObject = (value) => typeof value === "object" && value !== null && !Array.isArray(value);

/** The text that a record shows in place of a secret value (docs/spec/exposure.md#command-parameters). */
export const SECRET_MARK = "<secret>";

/**
 * The parameters as a record of their run shows them: each member whose property of the schema has `secret: true` is SECRET_MARK.
 * The command itself receives the given parameters; only the records and the observers of the run take this shown form.
 */
export function secretParamsShown(schema, params) {
  if (!isObject(params)) return params;
  const properties = isObject(schema?.properties) ? schema.properties : {};
  const secret = Object.keys(params).filter((key) => Object.hasOwn(properties, key) && properties[key]?.secret === true);
  if (secret.length === 0) return params;
  const shown = { ...params };
  for (const key of secret) shown[key] = SECRET_MARK;
  return shown;
}
const isText = (value) => typeof value === "string" && value.length > 0;

const VERSION = /^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$/;

/** Compares two versions numerically. */
function compareVersion(a, b) {
  const [x, y] = [a, b].map((value) => value.split(".").map(Number));
  const part = x.findIndex((number, index) => number !== y[index]);
  return part === -1 ? 0 : x[part] - y[part];
}

/** Compares two versions by number; a version of another form than `x.y.z` (docs/spec/installation.md#versions-and-ranges) is an error. */
export function compareVersions(a, b) {
  for (const version of [a, b]) {
    if (!VERSION.test(version)) throw new Error(`version ${version} must be x.y.z with numeric parts and no leading zeros`);
  }
  return compareVersion(a, b);
}

/** The separator of the parts of a union of ranges; no other spacing around `||` separates parts. */
const RANGE_SEPARATOR = " || ";

/**
 * Checks that the version range has the format of docs/spec/installation.md#versions-and-ranges: one form, or a union of forms
 * joined by RANGE_SEPARATOR.
 */
function isRange(range) {
  return typeof range === "string" && range.split(RANGE_SEPARATOR).every(isRangeForm);
}

/** Whether the text is one form of a range. */
function isRangeForm(range) {
  if (range === "*") return true;
  const bounded = /^>=(\S+) <(\S+)$/.exec(range);
  if (bounded) return VERSION.test(bounded[1]) && VERSION.test(bounded[2]) && compareVersion(bounded[1], bounded[2]) < 0;
  // `>=x.y.z` has a lower bound and no upper bound.
  const lower = /^>=(\S+)$/.exec(range);
  if (lower) return VERSION.test(lower[1]);
  return VERSION.test(range.replace(/^[\^~]/, ""));
}

/**
 * Checks the message form of a sidecar, which the body of a request to it takes (docs/spec/sidecars.md#messages). where names the
 * declaration that holds it.
 */
function checkSidecarMessage(where, message) {
  if (!isObject(message)) throw new Error(`${where}: message must be an object`);
  only(`${where} message`, message, ["form", "operationField"]);
  if (message.form !== "json-object") throw new Error(`${where}: message form must be json-object`);
  if (!isText(message.operationField) || !/^[a-zA-Z][a-zA-Z0-9_]*$/.test(message.operationField)) {
    throw new Error(`${where}: message operationField must be a field name`);
  }
}

/**
 * Checks the sidecar facts of an installed plugin: each sidecar dependency maps to the message form of its sidecar.json, which the
 * installed document carries (docs/spec/installation.md). A name that is not a dependency is refused.
 */
function checkSidecarFacts(where, sidecars, dependencies) {
  if (!isObject(sidecars)) throw new Error(`${where}: sidecars must map sidecars to facts`);
  for (const [name, facts] of Object.entries(sidecars)) {
    if (!Object.hasOwn(dependencies, name)) throw new Error(`${where}: sidecars ${name} is not a dependency`);
    const sidecarWhere = `${where} sidecar ${name}`;
    if (!isObject(facts)) throw new Error(`${sidecarWhere}: facts must be an object`);
    only(sidecarWhere, facts, ["message"]);
    if (facts.message !== undefined) checkSidecarMessage(sidecarWhere, facts.message);
  }
}

/* checkGrants checks the folder grants of plugin.json: each names a dependency and a global folder setting of the plugin, once per pair. The
   sidecar's declaration of grant true is checked by the host that reads the sidecar.json (docs/spec/sidecars.md#folder-grant). */
function checkGrants(where, grants, manifest) {
  if (grants === undefined) return;
  if (!Array.isArray(grants)) throw new Error(`${where}: grants must be an array`);
  const items = settingItemsByKey(manifest.settings);
  const seen = new Set();
  for (const grant of grants) {
    if (!isObject(grant)) throw new Error(`${where}: grant must be an object`);
    only(`${where} grant`, grant, ["sidecar", "setting"]);
    // default: a manifest without dependencies requires no sidecar, so a grant names none.
    if (typeof grant.sidecar !== "string" || !Object.hasOwn(manifest.dependencies ?? {}, grant.sidecar)) {
      throw new Error(`${where}: grant sidecar ${grant.sidecar} is not a dependency`);
    }
    const item = items.get(grant.setting);
    if (item === undefined || item.component !== "Folder" || item.scope !== "global") {
      throw new Error(`${where}: grant setting ${grant.setting} is not a global folder setting`);
    }
    const pair = `${grant.sidecar}\n${grant.setting}`;
    if (seen.has(pair)) throw new Error(`${where}: grant ${grant.sidecar} ${grant.setting} is repeated`);
    seen.add(pair);
  }
}

/** Checks that dependencies give each sidecar or plugin a version range and returns their names. */
function checkDependencies(where, dependencies) {
  if (!isObject(dependencies)) throw new Error(`${where}: dependencies must map sidecars and plugins to version ranges`);
  for (const [name, range] of sortedEntries(dependencies)) {
    if (!PACKAGE.test(name)) throw new Error(`${where}: dependencies: ${name} is not a sidecar or plugin name`);
    if (!isRange(range)) throw new Error(`${where}: dependencies ${name}: invalid range ${range}`);
  }
  return Object.keys(dependencies);
}

/**
 * The sidecars that the dependencies of plugin.json name. plugins holds the names of installed plugins; such a name
 * is a plugin dependency and is left out (docs/spec/plugins.md#pluginjson).
 */
export function manifestSidecars(manifest, plugins = new Set()) {
  // default: dependencies is an optional field of plugin.json; a plugin without it uses no sidecar.
  return Object.keys(manifest.dependencies ?? {}).filter((name) => !plugins.has(name));
}

/**
 * Whether version is in range, a range of the form in docs/spec/installation.md#versions-and-ranges; a union contains the
 * versions that one of its parts contains.
 */
export function rangeContains(range, version) {
  if (!isRange(range)) throw new Error(`invalid range ${range}`);
  if (!VERSION.test(version)) throw new Error(`invalid version ${version}`);
  return range.split(RANGE_SEPARATOR).some((part) => formContains(part, version));
}

/** Whether version is in one form of a range; both were checked. */
function formContains(range, version) {
  if (range === "*") return true;
  const bounded = /^>=(\S+) <(\S+)$/.exec(range);
  if (bounded) return compareVersion(version, bounded[1]) >= 0 && compareVersion(version, bounded[2]) < 0;
  const lower = /^>=(\S+)$/.exec(range);
  if (lower) return compareVersion(version, lower[1]) >= 0;
  const operator = /^[\^~]/.test(range) ? range[0] : "";
  const [major, minor, patch] = range.slice(operator.length).split(".").map(Number);
  const low = `${major}.${minor}.${patch}`;
  const below = operator === "" ? `${major}.${minor}.${patch + 1}`
    : operator === "~" ? `${major}.${minor + 1}.0`
    // Below 1.0.0 the minor part changes for an incompatible release, and a patch release is compatible, also in 0.0.
    : major > 0 ? `${major + 1}.0.0` : `0.${minor + 1}.0`;
  return compareVersion(version, low) >= 0 && compareVersion(version, below) < 0;
}

/**
 * Resolves the contributions of the installed and enabled plugins ({id, package, version, folder, manifest})
 * (docs/spec/plugins.md#extension-points). Each item is {plugin, point, index, state, reason}; a connected item also has
 * provider, item (the fields without range and module), module (a URL) and folder (the installed folder of the contributor). Items are sorted by plugin id, point and index.
 */
export function resolveContributions(installed) {
  const providers = new Map(installed.map((plugin) => [plugin.id, plugin]));
  const resolved = [];
  for (const plugin of [...installed].sort((a, b) => a.id.localeCompare(b.id))) {
    // default: contributes is an optional field of plugin.json; a plugin without it contributes nothing.
    for (const [point, items] of Object.entries(plugin.manifest.contributes ?? {}).sort(([a], [b]) => a.localeCompare(b))) {
      const [providerId, name] = [point.slice(0, point.indexOf(".")), point.slice(point.indexOf(".") + 1)];
      const provider = providers.get(providerId);
      // default: extends is an optional field; a plugin without it declares no extension point.
      const declaration = provider?.manifest.extends?.[name];
      items.forEach((entry, index) => {
        const base = { plugin: plugin.id, point, index };
        const { range, module, ...item } = entry;
        if (!provider) return resolved.push({ ...base, state: "provider-missing", reason: `plugin ${providerId} is not installed or not enabled` });
        if (!declaration) return resolved.push({ ...base, state: "invalid", reason: `${providerId} ${provider.version} declares no extension point ${name}` });
        if (!rangeContains(range, declaration.version)) {
          return resolved.push({ ...base, state: "version-mismatch", reason: `range ${range} does not contain ${point} ${declaration.version}` });
        }
        if (!matchesSchema(declaration.schema, item)) return resolved.push({ ...base, state: "invalid", reason: `item does not match the schema of ${point}` });
        resolved.push({ ...base, state: "connected", reason: null, provider: providerId, item, module: `/${modulePath(plugin.package, module)}`, folder: plugin.folder });
      });
    }
  }
  return resolved;
}

/**
 * Compares two keys by code point, so the order of the members that the checks read does not depend on the locale or on the
 * order of the members in the file (docs/spec/installation.md#plugin-release).
 */
function compareKeys(a, b) {
  const x = [...a].map((char) => char.codePointAt(0));
  const y = [...b].map((char) => char.codePointAt(0));
  const length = Math.min(x.length, y.length);
  for (let index = 0; index < length; index += 1) {
    if (x[index] !== y[index]) return x[index] - y[index];
  }
  return x.length - y.length;
}

/** The members of an object as [key, value] pairs sorted by key, the order in which the checks read them. */
function sortedEntries(value) {
  return Object.keys(value).sort(compareKeys).map((key) => [key, value[key]]);
}

function only(where, value, keys) {
  for (const key of Object.keys(value).sort(compareKeys)) {
    if (!keys.includes(key)) throw new Error(`${where}: unknown field ${key}`);
  }
}

/** The command names that exposes declares. A commands value that is not a list declares no command. */
function declaredCommandNames(manifest) {
  const commands = manifest.exposes?.commands;
  return Array.isArray(commands) ? commands.filter(isObject).map((command) => command.name) : [];
}

/** The program states of a tab, from the first to the last (docs/spec/program-state.md#value). */
export const PROGRAM_STATES = Object.freeze(["idle", "working", "blocked"]);

/**
 * Checks surface.program: the name of a status of exposes whose schema is of type object and null, requires state, gives state the
 * three program states, and declares pid as an integer or null and app as a string or null (docs/spec/program-state.md#declaration).
 */
function checkProgram(where, program, manifest) {
  if (!isText(program)) throw new Error(`${where}: surface program must be a status name`);
  // default: exposes or its status list that is absent declares no status, so the program check refuses the name.
  const status = (manifest.exposes?.status ?? []).find((entry) => isObject(entry) && entry.name === program);
  if (status === undefined) throw new Error(`${where}: surface program ${program} must name a status declared in exposes`);
  const { schema } = status;
  const types = Array.isArray(schema?.type) ? schema.type : [];
  const states = schema?.properties?.state?.enum;
  const pidTypes = Array.isArray(schema?.properties?.pid?.type) ? schema.properties.pid.type : [];
  const appTypes = Array.isArray(schema?.properties?.app?.type) ? schema.properties.app.type : [];
  const valid = isObject(schema) && types.length === 2 && types.includes("object") && types.includes("null") &&
    Array.isArray(schema.required) && schema.required.includes("state") && Array.isArray(states) && states.length === PROGRAM_STATES.length &&
    PROGRAM_STATES.every((state) => states.includes(state)) &&
    pidTypes.length === 2 && pidTypes.includes("integer") && pidTypes.includes("null") &&
    appTypes.length === 2 && appTypes.includes("string") && appTypes.includes("null");
  if (!valid) {
    throw new Error(`${where}: surface program ${program} must have a schema of type object and null whose state is one of ${PROGRAM_STATES.join(", ")}, whose pid is an integer or null and whose app is a string or null`);
  }
}

/** Whether two JSON values are equal: objects have the same members in any order, and lists have equal items in order. */
export function sameJson(a, b) {
  if (Array.isArray(a)) return Array.isArray(b) && a.length === b.length && a.every((item, index) => sameJson(item, b[index]));
  if (isObject(a)) {
    const keys = Object.keys(a);
    return isObject(b) && keys.length === Object.keys(b).length && keys.every((key) => Object.hasOwn(b, key) && sameJson(a[key], b[key]));
  }
  return a === b;
}

/* The maximum length of the plugin description that the settings tab shows. */
const PLUGIN_DESCRIPTION_MAX = 200;

/** The longest maker of a plugin.json, in characters (docs/spec/plugins.md#pluginjson). */
const PLUGIN_MAKER_MAX = 100;

/* The maximum length of the setting name and description that the settings tab shows. */
const SETTING_LABEL_MAX = 40;
const SETTING_DESCRIPTION_MAX = 200;
const ADDRESS_MAX = 2048;

/** The longest title of an entry of the surface menu, in characters (docs/spec/plugins.md#pluginjson). */
const MENU_TITLE_MAX = 40;

/**
 * The plugin categories of core (docs/spec/plugins.md#plugin-categories), read from the published copy of the case file
 * docs/spec/cases/plugin-categories.json in contract/, which is the one authored list that plugin-api, sok in Go and sok in Rust read.
 */
export const PLUGIN_CATEGORIES = Object.freeze([...pluginCategoryCases.categories]);

/** The plugin categories that have a function, which requires may name (docs/spec/plugins.md#plugin-categories). */
const PLUGIN_CATEGORY_FUNCTIONS = Object.freeze([...pluginCategoryCases.functions]);

/** Address setting value: an empty string or an http or https address of at most 2048 characters. */
export function isSettingAddress(value) {
  return value === "" || (typeof value === "string" && scalarLength(value) <= ADDRESS_MAX && /^https?:\/\/[^/]/i.test(value));
}

/**
 * Folder setting value: an absolute path of a POSIX system or of Windows (docs/spec/hosts.md#absolute-paths) or a path that starts
 * with ~/, of at most 2048 characters (docs/spec/settings.md#controls).
 */
export function isSettingFolder(value) {
  return typeof value === "string" && scalarLength(value) >= 1 && scalarLength(value) <= ADDRESS_MAX && (isAbsolutePath(value) || value.startsWith("~/"));
}

const SETTING_COMPONENTS = Object.freeze(["Toggle", "Segmented", "Select", "Text", "Number", "Slider", "Search", "Badge", "Chip",
  "Order", "Theme", "Folder", "Button", "Status", "PluginHead", "PluginRow", "InstalledList", "BrowseHead", "BrowseRow", "LookPreview",
  "SetList", "AccountList", "SetupStatus"]);
/* The components that hold a stored setting by key. */
const SETTING_KEYED = new Set(["Toggle", "Segmented", "Select", "Text", "Number", "Slider", "Order", "Theme", "Folder"]);
/* The components whose source is a status of core. A plugin item reads only the statuses that its plugin declares, so a plugin refuses them
 * (docs/spec/settings.md#declarations). */
const SETTING_CORE_STATUS = new Set(["LookPreview", "SetList", "SetupStatus", "PluginHead", "InstalledList", "BrowseHead", "BrowseRow", "PluginRow"]);
/* The components that show a status, so each names its source. */
const SETTING_DATA = new Set(["Status", "Badge", "PluginHead", "PluginRow", "InstalledList", "BrowseHead", "BrowseRow", "LookPreview",
  "SetList", "AccountList", "SetupStatus"]);
const SETTING_ITEM_FIELDS = ["component", "label", "description", "key", "source", "default", "values", "icons", "min", "max", "step",
  "unit", "dependsOn", "validate", "command", "commands", "kind", "consumer", "maxLength", "placeholder", "shortcut", "remove", "category",
  "variant", "size", "icon", "iconOnly", "disabled", "scope", "tone", "rowControls", "note", "shortcuts", "warnIf", "warn"];
const SETTING_ID = /^[a-z][a-z0-9-]*$/;
const BUTTON_VARIANTS = Object.freeze(["primary", "secondary", "ghost", "danger"]);
const BUTTON_SIZES = Object.freeze(["md", "sm"]);
/* The components that take each prop (docs/spec/settings.md#controls); a prop of another component is an unknown field. */
const PROP_COMPONENTS = Object.freeze({
  values: ["Segmented", "Select", "Chip"], warnIf: ["Segmented", "Select"], warn: ["Segmented", "Select"], min: ["Number", "Slider"], max: ["Number", "Slider"], step: ["Number", "Slider"], unit: ["Number", "Slider"],
  icons: ["Segmented"], kind: ["Text"], consumer: ["Text"], maxLength: ["Text"], placeholder: ["Text", "Search"], shortcut: ["Search"], remove: ["Chip"],
  tone: ["Badge"], variant: ["Button"], size: ["Button"], icon: ["Button"], disabled: ["Button"],
  commands: ["Status", "PluginHead", "PluginRow", "InstalledList", "BrowseHead", "BrowseRow", "SetList", "AccountList", "SetupStatus"],
  rowControls: ["Order"], note: ["Order"], shortcuts: ["Order"],
  // The fields a component takes (docs/spec/settings.md#controls and the item shape); the Go and Rust readers apply the same lists.
  iconOnly: ["Button", "PluginHead", "PluginRow", "InstalledList", "BrowseHead", "BrowseRow", "LookPreview", "SetList", "SetupStatus"],
  command: ["Toggle", "Search", "Chip", "Folder", "Button", "PluginHead", "PluginRow", "InstalledList", "BrowseHead", "BrowseRow", "LookPreview", "SetList", "SetupStatus"],
  key: ["Toggle", "Segmented", "Select", "Text", "Number", "Slider", "Order", "Theme", "Folder", "PluginHead", "PluginRow", "InstalledList", "BrowseHead", "BrowseRow", "LookPreview", "SetList", "SetupStatus"],
  default: ["Toggle", "Segmented", "Select", "Text", "Number", "Slider", "Order", "Theme", "Folder", "PluginHead", "PluginRow", "InstalledList", "BrowseHead", "BrowseRow", "LookPreview", "SetList", "SetupStatus"],
  source: ["Toggle", "Badge", "Chip", "Status", "PluginHead", "PluginRow", "InstalledList", "BrowseHead", "BrowseRow", "LookPreview", "SetList", "AccountList", "SetupStatus"],
});
/* The data components that name their commands by commands (docs/spec/settings.md#controls). */
const COMMANDS_COMPONENTS = PROP_COMPONENTS.commands;
/* The entries of the rowControls of an Order: "toggle", or {select: "sidebar-sets", prefix}, where the prefix is a text that may be empty
 * (docs/spec/settings.md#controls). */
function checkRowControls(where, rowControls) {
  if (!Array.isArray(rowControls)) throw new Error(`${where}: rowControls must be a list of toggle and select entries`);
  for (const entry of rowControls) {
    const select = isObject(entry) && Object.keys(entry).length === 2 && entry.select === "sidebar-sets" && typeof entry.prefix === "string";
    if (entry !== "toggle" && !select) throw new Error(`${where}: rowControls entry must be toggle or a select of sidebar-sets with a prefix`);
  }
}
/* The sides of an Order item, each once (docs/spec/settings.md#controls). */
const ORDER_SIDES = Object.freeze(["left", "right", "top", "bottom"]);
const isSideOrder = (value) => Array.isArray(value) && value.length === ORDER_SIDES.length && ORDER_SIDES.every((side) => value.includes(side));

/* The five commands of an AccountList, in the order of the roles add, remove, login, login-cancel and logout (docs/spec/settings.md#controls). */
const ACCOUNT_LIST_COMMANDS = 5;
/* The three commands of a SetupStatus, in the order of the roles check, install and change (docs/spec/settings.md#controls). */
const SETUP_STATUS_COMMANDS = 3;
/* The one command of a BrowseHead, the role browse (docs/spec/settings.md#special-components). */
const BROWSE_HEAD_COMMANDS = 1;
/* The three commands of a BrowseRow, in the order of the roles install, open and more (docs/spec/settings.md#special-components). */
const BROWSE_ROW_COMMANDS = 3;
/* The six commands of a PluginHead, in the order of the roles search, filter, update-all, release, app-update and replace
 * (docs/spec/settings.md#special-components). */
const PLUGIN_HEAD_COMMANDS = 6;
/* The six commands of an InstalledList, in the order of the roles install, update, enable, disable, open and browse
 * (docs/spec/settings.md#special-components). */
const INSTALLED_LIST_COMMANDS = 6;

/**
 * Whether a theme declares a token: a shape key, or a color key of both modes. A theme catalog entry is declared by workbench.json
 * (docs/spec/settings.md#declarations).
 */
function themeDeclares(theme, token) {
  // default: a theme without a shape or a mode declares no token of that kind.
  return Object.hasOwn(theme.shape ?? {}, token) || (Object.hasOwn(theme.dark ?? {}, token) && Object.hasOwn(theme.light ?? {}, token));
}

/**
 * Checks an item. core is the core declarations (themes, icons, shortcuts) when the reader checks core's own declaration; it is
 * undefined for a plugin, whose icon, shortcut and theme names are checked by sok at install against the same declarations.
 */
function checkSettingItem(where, item, core, declared) {
  if (!isObject(item)) throw new Error(`${where}: item must be an object`);
  only(where, item, SETTING_ITEM_FIELDS);
  if (typeof item.component !== "string" || !SETTING_COMPONENTS.includes(item.component)) {
    throw new Error(`${where}: component ${item.component} is not in the component set`);
  }
  if (core === undefined && SETTING_CORE_STATUS.has(item.component)) {
    throw new Error(`${where}: component ${item.component} reads a core status and is not allowed on a plugin page`);
  }
  if (typeof item.label !== "string" || scalarLength(item.label) < 1 || scalarLength(item.label) > SETTING_LABEL_MAX) {
    throw new Error(`${where}: label must be 1 to ${SETTING_LABEL_MAX} characters`);
  }
  if (item.description !== undefined &&
      (typeof item.description !== "string" || scalarLength(item.description) < 1 || scalarLength(item.description) > SETTING_DESCRIPTION_MAX)) {
    throw new Error(`${where}: description must be 1 to ${SETTING_DESCRIPTION_MAX} characters`);
  }
  // A validate member is an object with a non-empty pattern and a non-empty message (docs/spec/settings.md#controls).
  if (item.validate !== undefined && !(isObject(item.validate) && typeof item.validate.pattern === "string" && item.validate.pattern.length > 0 &&
      typeof item.validate.message === "string" && item.validate.message.length > 0)) {
    throw new Error(`${where}: validate must be an object with a pattern and a message`);
  }
  if (item.key !== undefined && item.source !== undefined) throw new Error(`${where}: an item sets key or source, not both`);
  if (item.key !== undefined && (typeof item.key !== "string" || !SETTING.test(item.key))) {
    throw new Error(`${where}: invalid setting name ${item.key}`);
  }
  if (item.source !== undefined && (typeof item.source !== "string" || item.source.length === 0)) {
    throw new Error(`${where}: source must be a name`);
  }
  if (SETTING_DATA.has(item.component) && item.source === undefined) throw new Error(`${where}: component ${item.component} needs a source`);
  if (SETTING_KEYED.has(item.component) && item.key === undefined && item.source === undefined) {
    throw new Error(`${where}: component ${item.component} needs a key or a source`);
  }
  if (item.scope !== undefined) {
    // A global setting holds its value in the common scope; the scope needs a key (docs/spec/settings.md#declarations).
    if (item.scope !== "global") throw new Error(`${where}: scope must be "global"`);
    if (item.key === undefined) throw new Error(`${where}: scope needs a key`);
  }
  if (item.category !== undefined) {
    // A plugin select names the plugin category; it holds no default and no value list (docs/spec/settings.md#controls).
    // The category select takes only these fields; a prop of another component is refused here too.
    only(where, item, ["component", "label", "description", "key", "category", "scope", "dependsOn", "validate"]);
    if (item.component !== "Select") throw new Error(`${where}: category needs component Select`);
    if (!PLUGIN_CATEGORIES.includes(item.category)) throw new Error(`${where}: category ${item.category} is not a plugin category of core`);
    if (!PLUGIN_CATEGORY_FUNCTIONS.includes(item.category)) throw new Error(`${where}: category ${item.category} is catalog-only: no plugin provides it`);
    return;
  }
  // A prop belongs only to the components that take it (docs/spec/settings.md#controls); any other prop is an unknown field.
  for (const [field, components] of Object.entries(PROP_COMPONENTS)) {
    if (item[field] !== undefined && !components.includes(item.component)) throw new Error(`${where}: unknown field ${field}`);
  }
  if (COMMANDS_COMPONENTS.includes(item.component)) {
    if (!Array.isArray(item.commands) || item.commands.length === 0) throw new Error(`${where}: component ${item.component} needs commands`);
    if (item.commands.some((name) => !isText(name))) throw new Error(`${where}: commands must be a list of command names`);
  }
  if (SETTING_KEYED.has(item.component) && item.key !== undefined && item.default === undefined && item.kind !== "secret") {
    throw new Error(`${where}: default is required`);
  }
  // A core keyed item may take {"theme": token} as its default: the theme supplies the value, so the value checks do not apply.
  const themed = isObject(item.default) && item.default.theme !== undefined;
  if (isObject(item.default) && item.default.theme !== undefined) {
    if (core === undefined) throw new Error(`${where}: theme default is core-only: a plugin declares no theme token`);
    if (!isText(item.default.theme) || !core.themes.every((theme) => themeDeclares(theme, item.default.theme))) {
      throw new Error(`${where}: theme token ${item.default.theme} is not declared by every theme of the catalog`);
    }
  }
  if (item.component === "Toggle" && item.key !== undefined && !themed && typeof item.default !== "boolean") {
    throw new Error(`${where}: default must be a boolean`);
  }
  if (item.component === "Segmented" || item.component === "Select") {
    const values = item.values;
    if (!Array.isArray(values)) throw new Error(`${where}: component ${item.component} needs values`);
    const count = values.length;
    if (item.component === "Segmented" && (count < 2 || count > 3)) throw new Error(`${where}: component Segmented takes 2 or 3 values`);
    if (item.component === "Select" && count < 2) throw new Error(`${where}: component Select takes 2 or more values`);
    const names = Array.isArray(values) ? values.map((value) => (isObject(value) ? value.value : undefined)) : [];
    // The values have the type of the setting: all text, or all finite numbers for a number setting (docs/spec/settings.md#declarations).
    const allText = names.every((name) => typeof name === "string" && name.length > 0);
    const allNumber = names.every((name) => typeof name === "number" && Number.isFinite(name));
    if (!(allText || allNumber) || new Set(names).size !== names.length) {
      throw new Error(`${where}: values must be distinct non-empty strings or distinct finite numbers`);
    }
    // An icon map key is a value written as text, so an integer value is matched by its text form.
    const valueKeys = names.map(String);
    if (item.icons !== undefined && (!isObject(item.icons) || Object.keys(item.icons).some((key) => !valueKeys.includes(key)) ||
        Object.values(item.icons).some((icon) => !isText(icon)))) {
      throw new Error(`${where}: icons must map values to icon names`);
    }
    if (!themed && !names.includes(item.default)) throw new Error(`${where}: default must be one of values`);
    // A warning line shows when the value equals warnIf; the two props go together (docs/spec/settings.md#declarations).
    if (item.warnIf !== undefined || item.warn !== undefined) {
      if (item.warnIf === undefined || item.warn === undefined) throw new Error(`${where}: warnIf and warn go together`);
      if (!names.includes(item.warnIf)) throw new Error(`${where}: warnIf must be one of values`);
      if (!isText(item.warn) || scalarLength(item.warn) > SETTING_DESCRIPTION_MAX) throw new Error(`${where}: warn must be 1 to ${SETTING_DESCRIPTION_MAX} characters`);
    }
  }
  if (item.component === "Order" && item.key !== undefined && !themed && !isSideOrder(item.default)) {
    throw new Error(`${where}: default must hold the four sides, each once`);
  }
  if (item.component === "Order") {
    if (item.rowControls !== undefined) checkRowControls(where, item.rowControls);
    if (item.note !== undefined && item.note !== "focus") throw new Error(`${where}: note must be focus`);
    // The shortcuts flag draws the shortcut line and reset line of the workspace sidebar, which names core shortcuts: core declares it
    // (docs/spec/settings.md#order-rows), and a plugin refuses it as an unknown field.
    if (item.shortcuts !== undefined) {
      if (core === undefined) throw new Error(`${where}: unknown field shortcuts`);
      if (typeof item.shortcuts !== "boolean") throw new Error(`${where}: shortcuts must be true or false`);
    }
  }
  if (item.component === "Theme" && item.key !== undefined && !themed && !isText(item.default)) {
    throw new Error(`${where}: default must be a theme name`);
  }
  if (item.component === "Number" || item.component === "Slider") {
    if (item.component === "Slider" && (!Number.isInteger(item.step) || typeof item.unit !== "string" || item.unit === "")) {
      throw new Error(`${where}: component Slider needs an integer step and a unit`);
    }
    if (!Number.isInteger(item.min) || !Number.isInteger(item.max) || item.min >= item.max ||
        (!themed && (!Number.isInteger(item.default) || item.default < item.min || item.default > item.max))) {
      throw new Error(`${where}: integer default and bounds are invalid`);
    }
  }
  // The props of Toggle, Button, Badge, Chip and Search (docs/spec/settings.md#controls).
  if (item.component === "Toggle" && item.source !== undefined && item.command === undefined) {
    throw new Error(`${where}: component Toggle with a source needs a command`);
  }
  if (item.component === "Button") {
    if (item.disabled !== undefined && typeof item.disabled !== "boolean") throw new Error(`${where}: disabled must be a boolean`);
    if (item.disabled !== true && item.command === undefined) throw new Error(`${where}: component Button needs a command`);
    if (item.variant !== undefined && !BUTTON_VARIANTS.includes(item.variant)) {
      throw new Error(`${where}: variant must be primary, secondary, ghost or danger`);
    }
    if (item.size !== undefined && !BUTTON_SIZES.includes(item.size)) throw new Error(`${where}: size must be md or sm`);
    if (item.icon !== undefined && !isText(item.icon)) throw new Error(`${where}: icon must be a name`);
    if (item.iconOnly !== undefined && typeof item.iconOnly !== "boolean") throw new Error(`${where}: iconOnly must be a boolean`);
    if (item.iconOnly === true && item.icon === undefined) throw new Error(`${where}: an icon-only button needs an icon`);
  }
  // A declared Badge takes the tones of every Badge (docs/spec/settings.md#declarations).
  if (item.component === "Badge" && item.tone !== undefined && !TONES.includes(item.tone)) {
    throw new Error(`${where}: tone must be ok, warn, err, acc or neutral`);
  }
  if (item.component === "Chip") {
    if (item.values === undefined && item.source === undefined) throw new Error(`${where}: component Chip needs values or a source`);
    if (item.values !== undefined && (!Array.isArray(item.values) || item.values.length === 0)) throw new Error(`${where}: values must be a non-empty list`);
    if (item.command === undefined) throw new Error(`${where}: component Chip needs a command`);
    if (item.remove !== undefined && typeof item.remove !== "boolean") throw new Error(`${where}: remove must be a boolean`);
  }
  if (item.component === "Search") {
    if (item.command === undefined) throw new Error(`${where}: component Search needs a command`);
    if (item.placeholder !== undefined && !isText(item.placeholder)) throw new Error(`${where}: placeholder must be a text`);
    if (item.shortcut !== undefined && !isText(item.shortcut)) throw new Error(`${where}: shortcut must be a name`);
  }
  if (item.component === "Text" && item.placeholder !== undefined && !isText(item.placeholder)) {
    throw new Error(`${where}: placeholder must be a text`);
  }
  if (item.component === "Folder") {
    if (item.command === undefined) throw new Error(`${where}: component Folder needs a command`);
    if (!isText(item.command)) throw new Error(`${where}: command must be a command name`);
    if (!themed && !isSettingFolder(item.default)) throw new Error(`${where}: default must be an absolute path or a path that starts with ~/`);
  }
  if (item.component === "AccountList" && item.commands.length !== ACCOUNT_LIST_COMMANDS) {
    throw new Error(`${where}: component AccountList needs the five commands add, remove, login, login-cancel and logout`);
  }
  if (item.component === "SetupStatus" && item.commands.length !== SETUP_STATUS_COMMANDS) {
    throw new Error(`${where}: component SetupStatus needs the three commands check, install and change`);
  }
  if (item.component === "BrowseHead" && item.commands.length !== BROWSE_HEAD_COMMANDS) {
    throw new Error(`${where}: component BrowseHead needs the one command browse`);
  }
  if (item.component === "BrowseRow" && item.commands.length !== BROWSE_ROW_COMMANDS) {
    throw new Error(`${where}: component BrowseRow needs the three commands install, open and more`);
  }
  if (item.component === "PluginHead" && item.commands.length !== PLUGIN_HEAD_COMMANDS) {
    throw new Error(`${where}: component PluginHead needs the six commands search, filter, update-all, release, app-update and replace`);
  }
  if (item.component === "InstalledList" && item.commands.length !== INSTALLED_LIST_COMMANDS) {
    throw new Error(`${where}: component InstalledList needs the six commands install, update, enable, disable, open and browse`);
  }
  // Each position names a command the plugin exposes (or the core option declares for a core item); the positions carry the roles.
  if (item.component === "AccountList" || item.component === "SetupStatus") {
    item.commands.forEach((name, index) => {
      if (!declared.includes(name)) throw new Error(`${where}: component ${item.component} command ${index + 1} ${name} is not a declared command`);
    });
  }
  if (core !== undefined && item.shortcut !== undefined && !core.shortcuts.includes(item.shortcut)) {
    throw new Error(`${where}: shortcut ${item.shortcut} is not the command of an entry of shortcuts.json`);
  }
  if (core !== undefined) {
    const icons = [...(item.icons ? Object.values(item.icons) : []), ...(item.icon !== undefined ? [item.icon] : [])];
    const unknown = icons.find((name) => !Object.hasOwn(core.icons, name));
    if (unknown !== undefined) throw new Error(`${where}: icon ${unknown} is not in the icon map of workbench.json`);
  }
  if (item.component === "Text" && item.kind !== "text" && item.kind !== "address" && item.kind !== "secret") {
    throw new Error(`${where}: kind must be text, address or secret`);
  }
  if (item.consumer !== undefined && !(item.component === "Text" && item.kind === "secret")) throw new Error(`${where}: unknown field consumer`);
  if (item.component === "Text" && item.kind === "secret") {
    if (item.consumer === undefined) throw new Error(`${where}: secret ${item.key} consumer is required`);
    if (typeof item.consumer !== "string" || !ID.test(item.consumer)) throw new Error(`${where}: secret ${item.key} consumer must be a plugin id`);
    if (item.default !== undefined) throw new Error(`${where}: secret ${item.key} takes no default`);
    if (item.maxLength !== undefined) throw new Error(`${where}: unknown field maxLength`);
    if (item.scope !== undefined) throw new Error(`${where}: secret ${item.key} takes no scope`);
  } else if (item.component === "Text" && item.kind === "address") {
    if (item.maxLength !== undefined) throw new Error(`${where}: unknown field maxLength`);
    if (!themed && !isSettingAddress(item.default)) throw new Error(`${where}: address default must be empty or an http or https address`);
  } else if (item.component === "Text") {
    if (!Number.isInteger(item.maxLength) || item.maxLength < 1 ||
        (!themed && (typeof item.default !== "string" || item.default.length === 0 || scalarLength(item.default) > item.maxLength))) {
      throw new Error(`${where}: string default and maxLength are invalid`);
    }
  }
}

function checkSettingPage(where, page, core, declared, corePages) {
  const pageWhere = `${where}: plugin.json settings: page ${isObject(page) ? page.id : page}`;
  if (!isObject(page)) throw new Error(`${where}: plugin.json settings: a page must be an object`);
  // A core page names its head title; a plugin page draws the name of its plugin as its title, so it takes no title (docs/spec/settings.md#declarations).
  only(pageWhere, page, corePages ? ["id", "label", "title", "description", "icon", "scope", "sections"] : ["id", "label", "description", "icon", "scope", "sections"]);
  if (corePages && (typeof page.title !== "string" || scalarLength(page.title) < 1 || scalarLength(page.title) > SETTING_LABEL_MAX)) {
    throw new Error(`${pageWhere}: title must be 1 to ${SETTING_LABEL_MAX} characters`);
  }
  if (typeof page.id !== "string" || !SETTING_ID.test(page.id)) throw new Error(`${pageWhere}: id must be a lowercase name`);
  if (typeof page.label !== "string" || scalarLength(page.label) < 1 || scalarLength(page.label) > SETTING_LABEL_MAX) {
    throw new Error(`${pageWhere}: label must be 1 to ${SETTING_LABEL_MAX} characters`);
  }
  if (typeof page.description !== "string" || scalarLength(page.description) < 1 || scalarLength(page.description) > SETTING_DESCRIPTION_MAX) {
    throw new Error(`${pageWhere}: description must be 1 to ${SETTING_DESCRIPTION_MAX} characters`);
  }
  if (page.scope !== undefined && page.scope !== "global") throw new Error(`${pageWhere}: scope must be "global"`);
  if (!Array.isArray(page.sections) || page.sections.length === 0) throw new Error(`${pageWhere}: sections must be a non-empty array`);
  for (const section of page.sections) {
    const sectionWhere = `${pageWhere}, section ${isObject(section) ? section.id : section}`;
    if (!isObject(section)) throw new Error(`${pageWhere}: a section must be an object`);
    only(sectionWhere, section, ["id", "label", "description", "items", "rules"]);
    if (typeof section.id !== "string" || !SETTING_ID.test(section.id)) throw new Error(`${sectionWhere}: id must be a lowercase name`);
    // default: the label of a section is optional; a section without one draws no group title (docs/spec/settings.md#sidebar-sets).
    if (section.label !== undefined &&
        (typeof section.label !== "string" || scalarLength(section.label) < 1 || scalarLength(section.label) > SETTING_LABEL_MAX)) {
      throw new Error(`${sectionWhere}: label must be 1 to ${SETTING_LABEL_MAX} characters`);
    }
    // default: the description of a section is optional (docs/spec/settings.md#declarations).
    if (section.description !== undefined &&
        (typeof section.description !== "string" || scalarLength(section.description) < 1 || scalarLength(section.description) > SETTING_DESCRIPTION_MAX)) {
      throw new Error(`${sectionWhere}: description must be 1 to ${SETTING_DESCRIPTION_MAX} characters`);
    }
    if (!Array.isArray(section.items)) throw new Error(`${sectionWhere}: items must be an array`);
    section.items.forEach((item, index) => checkSettingItem(`${sectionWhere}, item ${index}`, item, core, declared));
    checkSectionRules(sectionWhere, section);
  }
  checkDependsOn(pageWhere, page);
}

/**
 * The dependsOn of each item of a page: the key of a Toggle of the same page, whose off state disables the item
 * (docs/spec/settings.md#declarations).
 */
function checkDependsOn(pageWhere, page) {
  const toggles = new Set(page.sections.flatMap((section) => section.items.filter((item) => item.component === "Toggle" && item.key !== undefined).map((item) => item.key)));
  for (const section of page.sections) {
    section.items.forEach((item, index) => {
      if (item.dependsOn !== undefined && !(typeof item.dependsOn === "string" && toggles.has(item.dependsOn))) {
        throw new Error(`${pageWhere}, section ${section.id}, item ${index}: dependsOn must name the key of a Toggle of the page`);
      }
    });
  }
}

/**
 * The rules of a section: each rule names Slider items of the same section (docs/spec/settings.md#declarations).
 * minBelowMax names the items min and max, and inRange names the item key with min and max and may set fix to true.
 */
function checkSectionRules(sectionWhere, section) {
  if (section.rules === undefined) return;
  if (!Array.isArray(section.rules)) throw new Error(`${sectionWhere}: rules must be an array`);
  const sliders = new Set(section.items.filter((item) => isObject(item) && item.component === "Slider").map((item) => item.key));
  section.rules.forEach((rule, index) => {
    const ruleWhere = `${sectionWhere}, rule ${index}`;
    if (!isObject(rule)) throw new Error(`${ruleWhere}: a rule must be an object`);
    const fields = rule.rule === "minBelowMax" ? ["min", "max"] : rule.rule === "inRange" ? ["key", "min", "max"] : null;
    if (fields === null) throw new Error(`${ruleWhere}: rule must be minBelowMax or inRange`);
    only(ruleWhere, rule, ["rule", ...fields, ...(rule.rule === "inRange" ? ["fix"] : [])]);
    for (const field of fields) {
      if (!sliders.has(rule[field])) throw new Error(`${ruleWhere}: ${field} must name a Slider item of the section`);
    }
    if (rule.fix !== undefined && typeof rule.fix !== "boolean") throw new Error(`${ruleWhere}: fix must be a boolean`);
  });
}

function checkSettings(where, settings, core, declared, corePages) {
  if (settings === undefined) return;
  if (!Array.isArray(settings)) {
    throw new Error(`${where}: plugin.json settings: ${isObject(settings)
      ? "the flat form is removed; declare settings as an array of pages (docs/spec/settings.md#declarations)"
      : "settings must be an array of pages"}`);
  }
  for (const page of settings) checkSettingPage(where, page, core, declared, corePages);
}

/* The first item of each key of the settings pages, in the order of the declaration. */
function settingItemsByKey(settings) {
  const items = new Map();
  for (const page of Array.isArray(settings) ? settings : []) {
    // default: a page without sections is refused by checkSettingPage, so this scan reads no section of it.
    for (const section of page.sections ?? []) {
      // default: a section without items is refused by checkSettingPage, so this scan reads no item of it.
      for (const item of section.items ?? []) {
        if (item.key !== undefined && !items.has(item.key)) items.set(item.key, item);
      }
    }
  }
  return items;
}

/* The value form of a keyed item, in the declaration form that checkSettingValue reads; null for a component with no stored value. */
function settingDeclarationOf(item) {
  const label = { label: item.label, description: item.description };
  if (item.category !== undefined) return { type: "plugin", category: item.category, ...label };
  if (item.component === "Toggle") return { type: "boolean", default: item.default, ...label };
  if (item.component === "Order") return { type: "order", default: item.default, ...label };
  if (item.component === "Segmented" || item.component === "Select") {
    return { type: "enum", default: item.default, values: item.values.map((value) => value.value), ...label };
  }
  if (item.component === "Number" || item.component === "Slider") {
    return { type: "integer", default: item.default, minimum: item.min, maximum: item.max, ...label };
  }
  if (item.component === "Text") {
    if (item.kind === "secret") return { type: "secret", consumer: item.consumer, ...label };
    return item.kind === "address" ? { type: "address", default: item.default, ...label }
      : { type: "string", default: item.default, maxLength: item.maxLength, ...label };
  }
  if (item.component === "Folder") return { type: "folder", default: item.default, ...label };
  return null;
}

/* The declarations of the keyed settings of one plugin, by local key. */
function localDeclarations(settings) {
  const declarations = {};
  for (const [key, item] of settingItemsByKey(settings)) {
    const declaration = settingDeclarationOf(item);
    if (declaration !== null) declarations[key] = declaration;
  }
  return declarations;
}

function checkSettingValue(where, declaration, value) {
  if (declaration.type === "secret") throw new Error(`${where}: secret value is never stored in the settings files`);
  if (declaration.type === "boolean" && typeof value !== "boolean") throw new Error(`${where}: boolean value is required`);
  if (declaration.type === "enum" && !declaration.values.includes(value)) {
    throw new Error(`${where}: value is not declared`);
  }
  if (declaration.type === "integer" &&
      (!Number.isInteger(value) || value < declaration.minimum || value > declaration.maximum)) {
    throw new Error(`${where}: integer value is outside its declared range`);
  }
  if (declaration.type === "string" &&
      (typeof value !== "string" || value.length === 0 || scalarLength(value) > declaration.maxLength)) {
    throw new Error(`${where}: string value must be non-empty and at most ${declaration.maxLength} characters`);
  }
  if (declaration.type === "order" && !isSideOrder(value)) throw new Error(`${where}: order value must hold the four sides, each once`);
  if (declaration.type === "address" && !isSettingAddress(value)) {
    throw new Error(`${where}: address value must be empty or an http or https address`);
  }
  if (declaration.type === "folder" && !isSettingFolder(value)) {
    throw new Error(`${where}: folder value must be an absolute path or a path that starts with ~/`);
  }  // The window checks that the plugin is a loaded and enabled plugin of the category (docs/spec/plugins.md#plugin-categories).
  if (declaration.type === "plugin" && !(typeof value === "string" && ID.test(value))) {
    throw new Error(`${where}: plugin value must be a plugin id`);
  }
}

export function settingDeclarations(manifest) {
  // The form of settings is an array of pages; a flat map of setting names is refused with the same error as checkSettings, which names the
  // removed form (docs/spec/settings.md#declarations).
  if (manifest.settings !== undefined && !Array.isArray(manifest.settings)) {
    throw new Error(`plugin ${manifest.id}: plugin.json settings: ${isObject(manifest.settings)
      ? "the flat form is removed; declare settings as an array of pages (docs/spec/settings.md#declarations)"
      : "settings must be an array of pages"}`);
  }
  // A plugin item reads only the statuses of its plugin, so a core-status component is refused at load, as checkSettingItem refuses it
  // (docs/spec/settings.md#declarations).
  for (const page of Array.isArray(manifest.settings) ? manifest.settings : []) {
    // default: a page without sections is refused by checkSettingPage, so this scan reads no section of it.
    for (const section of page.sections ?? []) {
      // default: a section without items is refused by checkSettingPage, so this scan reads no item of it.
      (section.items ?? []).forEach((item, index) => {
        if (SETTING_CORE_STATUS.has(item.component)) {
          throw new Error(`plugin ${manifest.id}: plugin.json settings: page ${page.id}, section ${section.id}, item ${index}: component ${item.component} reads a core status and is not allowed on a plugin page`);
        }
      });
    }
  }
  // default: settings is an optional field of plugin.json; a plugin without it has no settings.
  return Object.fromEntries(Object.entries(localDeclarations(manifest.settings)).map(([key, declaration]) => [
    `${manifest.id}.${key}`, { ...declaration, plugin: manifest.id, key },
  ]));
}

/** The page of a view is a path inside the plugin release: relative, no empty, `.` or `..` segment, no `.binary` segment, ending in `.html`. */
const isViewPage = (page) => isText(page) && page.endsWith(".html") &&
  page.split("/").every((segment) => segment !== "" && segment !== "." && segment !== ".." && segment !== ".binary");

// UI_VOCABULARY and UI_CAPS of the plugin UI protocol (docs/spec/plugin-ui.json).
const UI_VOCABULARY_MAJOR = 1;
const UI_VOCABULARY_MINOR = 0;
const UI_STATE_BYTES = 4194304;
const UI_SURFACE_NAME = /^[a-z][a-z0-9-]{0,63}$/;
const isSpecFile = (path) => isText(path) && path.endsWith(".json") &&
  path.split("/").every((segment) => segment !== "" && segment !== "." && segment !== ".." && segment !== ".binary");

// checkUi checks the ui of plugin.json: {vocabulary, surfaces, components?} (docs/spec/plugin-ui.md#declaration).
function checkUi(where, ui) {
  if (!isObject(ui) || !Object.hasOwn(ui, "vocabulary") || !Object.hasOwn(ui, "surfaces") ||
      Object.keys(ui).some((key) => key !== "vocabulary" && key !== "surfaces" && key !== "components")) {
    throw new Error(`${where}: ui must be {vocabulary, surfaces, components?}`);
  }
  const version = typeof ui.vocabulary === "string" ? /^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$/.exec(ui.vocabulary) : null;
  if (version === null) throw new Error(`${where}: ui vocabulary must be <major>.<minor>`);
  if (Number(version[1]) !== UI_VOCABULARY_MAJOR || Number(version[2]) > UI_VOCABULARY_MINOR) {
    throw new Error(`${where}: ui vocabulary ${ui.vocabulary} is not supported by core ${UI_VOCABULARY_MAJOR}.${UI_VOCABULARY_MINOR}`);
  }
  if (ui.components !== undefined && !isSpecFile(ui.components)) {
    throw new Error(`${where}: ui components must be a path inside the plugin release that ends in .json`);
  }
  if (!isObject(ui.surfaces) || Object.keys(ui.surfaces).length === 0) throw new Error(`${where}: ui surfaces must be a non-empty object`);
  // The names are read in sorted order, as the Go and Rust readers read them, so each reader names the same entry.
  for (const name of Object.keys(ui.surfaces).sort()) {
    if (!UI_SURFACE_NAME.test(name)) throw new Error(`${where}: ui surface name ${name} must match ^[a-z][a-z0-9-]{0,63}$`);
    const surface = ui.surfaces[name];
    if (!isObject(surface) || !Object.hasOwn(surface, "spec") || Object.keys(surface).some((key) => key !== "spec" && key !== "state")) {
      throw new Error(`${where}: ui surface ${name} must be {spec, state?}`);
    }
    if (!isSpecFile(surface.spec)) throw new Error(`${where}: ui surface ${name} spec must be a path inside the plugin release that ends in .json`);
    if (surface.state === undefined) continue;
    if (!isObject(surface.state) || Object.keys(surface.state).some((key) => key !== "maxBytes")) {
      throw new Error(`${where}: ui surface ${name} state must be {maxBytes?}`);
    }
    const { maxBytes } = surface.state;
    if (maxBytes !== undefined && (!Number.isInteger(maxBytes) || maxBytes < 1 || maxBytes > UI_STATE_BYTES)) {
      throw new Error(`${where}: ui surface ${name} state maxBytes must be a positive integer up to ${UI_STATE_BYTES}`);
    }
  }
}

// The compositions of the plugin that name a spec surface: the surface, the sections and the tab overlays.
function specCompositions(manifest) {
  const compositions = [manifest.surface?.composition, ...(Array.isArray(manifest.sections) ? manifest.sections.map((section) => section?.composition) : []),
    ...(Array.isArray(manifest.tabOverlays) ? manifest.tabOverlays.map((overlay) => overlay?.composition) : [])];
  return compositions.filter((composition) => isObject(composition) && composition.kind === "spec");
}

// checkUiNames runs the cross checks of ui: a spec composition requires ui and a service, and every spec surface is named.
function checkUiNames(where, manifest) {
  const specs = specCompositions(manifest);
  if (specs.length > 0 && manifest.ui === undefined) throw new Error(`${where}: a spec composition requires ui`);
  if (specs.length > 0 && manifest.service === undefined) throw new Error(`${where}: a spec composition requires a service`);
  if (manifest.ui === undefined) return;
  const named = new Set(specs.map((composition) => composition.ui));
  for (const name of Object.keys(manifest.ui.surfaces).sort()) {
    if (!named.has(name)) throw new Error(`${where}: ui surface ${name} is named by no composition`);
  }
}

// checkService checks the service of plugin.json: {page}, whose page is a path inside the plugin release that ends in .html
// (docs/spec/plugins.md#services).
function checkService(where, service) {
  if (!isObject(service) || !Object.hasOwn(service, "page") || Object.keys(service).length !== 1) throw new Error(`${where}: service must be {page}`);
  if (!isViewPage(service.page)) throw new Error(`${where}: service page must be a path inside the plugin release that ends in .html`);
}

// checkDialogs checks the dialogs of plugin.json: each name has the form of a region name and maps to {page, regions?}, whose page is
// a page of the plugin as the page of a view composition and whose regions are the regions of a view composition
// (docs/spec/plugins.md#dialogs).
function checkDialogs(where, dialogs, sidecars) {
  if (!isObject(dialogs)) throw new Error(`${where}: dialogs must be an object`);
  // The names are read in sorted order, as the Go and Rust readers read them, so each reader names the same entry.
  for (const name of Object.keys(dialogs).sort()) {
    const dialog = dialogs[name];
    if (!REGION.test(name)) throw new Error(`${where}: dialogs.${name} is not a dialog name`);
    if (!isObject(dialog) || !Object.hasOwn(dialog, "page") || Object.keys(dialog).some((key) => key !== "page" && key !== "regions")) {
      throw new Error(`${where}: dialogs.${name} must be {page, regions?}`);
    }
    if (!isViewPage(dialog.page)) throw new Error(`${where}: dialogs.${name} page must be a path inside the plugin release that ends in .html`);
    if (dialog.regions === undefined) continue;
    if (!Array.isArray(dialog.regions) || dialog.regions.length === 0) {
      throw new Error(`${where}: dialogs.${name} composition: regions must be a non-empty array`);
    }
    checkRegions(`${where}: dialogs.${name}`, dialog.regions, [], sidecars);
  }
}

/**
 * Checks a stored state declaration {format, maxBytes} with positive integers: the unload of a surface or a section
 * (docs/spec/plugins.md#memory-saver) and the state of a tab overlay (docs/spec/plugins.md#overlay-state). label names the owner and
 * member the declaring member in the messages.
 */
function checkStateDeclaration(where, label, member, declaration) {
  if (!isObject(declaration) || !Number.isInteger(declaration.format) || declaration.format < 1 ||
      !Number.isInteger(declaration.maxBytes) || declaration.maxBytes < 1) {
    throw new Error(`${where}: ${label} ${member} must be {format, maxBytes} with positive integers`);
  }
  only(`${where} ${label} ${member}`, declaration, ["format", "maxBytes"]);
}

/** Checks an unload declaration of a surface or a section (docs/spec/plugins.md#memory-saver). */
const checkUnload = (where, label, unload) => checkStateDeclaration(where, label, "unload", unload);

/** Validates the surface composition declaration. This declaration is the host's list of region permissions. */
function checkComposition(where, composition, sidecars, uiSurfaces) {
  if (!isObject(composition)) throw new Error(`${where}: composition must be an object`);
  if (composition.kind === "spec") {
    if (!Object.hasOwn(composition, "ui") || Object.keys(composition).length !== 2) {
      throw new Error(`${where} composition: spec composition must be {kind, ui}`);
    }
    // Without ui the cross check of validateManifest refuses the plugin with "a spec composition requires ui".
    if (uiSurfaces !== undefined && (typeof composition.ui !== "string" || !Object.hasOwn(uiSurfaces, composition.ui))) {
      throw new Error(`${where} composition: ui ${composition.ui} is not a surface of ui.surfaces`);
    }
    return;
  }
  if (composition.kind === "dom") {
    throw new Error(`${where} composition: kind dom is removed; the composition takes kind view`);
  }
  if (composition.kind === "view") {
    only(`${where} composition`, composition, ["kind", "page", "regions", "overlays"]);
    if (composition.page === undefined) throw new Error(`${where} composition: view composition requires page`);
    if (!isViewPage(composition.page)) {
      throw new Error(`${where} composition: page must be a path inside the plugin release that ends in .html`);
    }
    if (composition.regions !== undefined && (!Array.isArray(composition.regions) || composition.regions.length === 0)) {
      throw new Error(`${where} composition: regions must be a non-empty array`);
    }
    if (composition.overlays !== undefined && !Array.isArray(composition.overlays)) {
      throw new Error(`${where} composition: overlays must be an array`);
    }
    // default: regions and overlays are optional in a view; a view without them declares no native region or overlay.
    checkRegions(where, composition.regions ?? [], composition.overlays ?? [], sidecars);
    return;
  }
  if (composition.kind === "hybrid") throw new Error(`${where} composition: kind hybrid is removed; the composition takes kind view`);
  throw new Error(`${where} composition: composition kind must be view or spec`);
}

/** Validates the regions and overlays of a view composition; the names of both are unique. */
function checkRegions(where, regions, overlays, sidecars) {
  const names = new Set();
  for (const region of regions) {
    if (!isObject(region)) throw new Error(`${where} composition region: expected an object`);
    if (typeof region.name !== "string" || !REGION.test(region.name)) {
      throw new Error(`${where} composition: invalid region name ${region.name}`);
    }
    if (names.has(region.name)) throw new Error(`${where} composition: duplicate name ${region.name}`);
    names.add(region.name);
    const regionWhere = `${where} composition region ${region.name}`;
    if (region.kind === "document") {
      only(regionWhere, region, ["name", "kind", "input"]);
      if (region.input !== "native") throw new Error(`${regionWhere}: document input must be native`);
      continue;
    }
    if (region.kind === "image") {
      only(regionWhere, region, ["name", "kind", "sidecar", "present", "input"]);
      if (region.input !== "dom") throw new Error(`${regionWhere}: image input must be dom`);
      if (typeof region.sidecar !== "string" || !sidecars.includes(region.sidecar)) {
        throw new Error(`${regionWhere}: sidecar must be declared by the plugin`);
      }
      // The presentation mode has no default (docs/spec/native-surfaces.md#image-regions).
      if (region.present !== "copy" && region.present !== "lease") {
        throw new Error(`${regionWhere}: image present must be copy or lease`);
      }
      continue;
    }
    throw new Error(`${regionWhere}: kind must be document or image`);
  }
  for (const overlay of overlays) {
    if (typeof overlay !== "string" || !REGION.test(overlay)) {
      throw new Error(`${where} composition: invalid overlay name ${overlay}`);
    }
    if (names.has(overlay)) throw new Error(`${where} composition: duplicate name ${overlay}`);
    names.add(overlay);
  }
}

const PROGRAM_NAME = /^[a-z][a-z0-9-]*$/;
const PROGRAM_TEXT_MAX_BYTES = 255;
const PROGRAM_PLUGIN_PREFIX = "plugin:";

/** Reports whether path is a relative path of `/` separated segments, none empty, `.` or `..`, and without a backslash. */
function validPluginPath(path) {
  return path.length > 0 && !path.includes("\\") && path.split("/").every((segment) => segment !== "" && segment !== "." && segment !== "..");
}
const PROGRAM_SLOTS_MAX = 16;
const PROGRAM_PATTERN_MAX_BYTES = 512;
// Control characters are U+0000 to U+001F and U+007F; the byte limits count UTF-8 bytes, as the hosts do.
const hasControlCharacter = (text) => /[\u0000-\u001f\u007f]/.test(text);
const utf8Length = (text) => new TextEncoder().encode(text).length;

const ACCOUNT_KIND = /^[a-z][a-z0-9-]*$/;
const ACCOUNT_LABEL_MAX = 40;

/** Checks the programs declaration (docs/spec/plugins.md#pluginjson): the programs a page runs through a view call. */
function checkPrograms(where, programs) {
  if (!isObject(programs)) throw new Error(`${where}: programs must be an object`);
  for (const [name, entry] of sortedEntries(programs)) {
    if (!PROGRAM_NAME.test(name)) throw new Error(`${where}: programs.${name} name must match [a-z][a-z0-9-]*`);
    const at = `${where}: programs.${name}`;
    if (!isObject(entry)) throw new Error(`${at} must be an object`);
    for (const member of Object.keys(entry).sort(compareKeys)) {
      if (member !== "program" && member !== "args") throw new Error(`${at} member ${member} is unknown`);
    }
    const { program } = entry;
    if (typeof program !== "string" || program.length === 0 || utf8Length(program) > PROGRAM_TEXT_MAX_BYTES || hasControlCharacter(program)) {
      throw new Error(`${at} program must be a non-empty text of at most ${PROGRAM_TEXT_MAX_BYTES} bytes without a control character`);
    }
    // A plugin path is a relative path of segments that are not empty, `.` or `..`, with no backslash, so no file outside the
    // installed version folder of the plugin is named (docs/spec/native-surfaces.md#program-runs).
    if (program.startsWith(PROGRAM_PLUGIN_PREFIX) && !validPluginPath(program.slice(PROGRAM_PLUGIN_PREFIX.length))) {
      throw new Error(`${at} program plugin path must be a relative path of / separated segments that are not empty, . or .., without a backslash`);
    }
    if (entry.args === undefined) continue;
    // counts items: the argument slots of a program.
    if (!Array.isArray(entry.args) || entry.args.length > PROGRAM_SLOTS_MAX) {
      throw new Error(`${at} args must be an array of at most ${PROGRAM_SLOTS_MAX} slots`);
    }
    entry.args.forEach((slot, index) => {
      const number = index + 1;
      if (typeof slot === "string") return;
      if (!isObject(slot) || Object.keys(slot).length !== 1 || !("pattern" in slot)) {
        throw new Error(`${at} args slot ${number} must be a text or an object with the member pattern only`);
      }
      if (typeof slot.pattern !== "string" || utf8Length(slot.pattern) > PROGRAM_PATTERN_MAX_BYTES) {
        throw new Error(`${at} args slot ${number} pattern must be a text of at most ${PROGRAM_PATTERN_MAX_BYTES} bytes`);
      }
    });
  }
}

/** Checks model mappings of a custom provider (docs/spec/plugins.md#model-mapping). */
function checkProviderModels(at, interfaceKind, models) {
  if (!Array.isArray(models)) throw new Error(`${at} models must be a list of {alias, model}`);
  const seen = new Set();
  models.forEach((row, index) => {
    const number = index + 1;
    if (!isObject(row) || Object.keys(row).length !== 2 || !("alias" in row) || !("model" in row)) {
      throw new Error(`${at} models must be a list of {alias, model}`);
    }
    const { alias, model } = row;
    let reason;
    if (typeof alias !== "string" || alias.length === 0) reason = "별칭을 입력한다.";
    else if (seen.has(alias)) reason = "이미 있는 별칭이다.";
    else if (interfaceKind === "claude" && !["opus", "sonnet", "haiku", "fast"].includes(alias)) reason = "opus, sonnet, haiku, fast 중 하나다.";
    else if (/\s/u.test(alias)) reason = "별칭에 공백을 쓸 수 없다.";
    else if (typeof model !== "string" || model.length === 0 || /\s/u.test(model)) reason = "모델을 입력한다.";
    if (reason !== undefined) throw new Error(`${at} models row ${number}: ${reason}`);
    seen.add(alias);
  });
}

/** Checks provider declarations of accounts (docs/spec/plugins.md#accounts). */
function checkAccountProviders(at, providers, kinds) {
  if (!Array.isArray(providers)) throw new Error(`${at} providers must be a list of {id, label, interface, base, models?}`);
  const seen = new Set();
  for (const provider of providers) {
    if (!isObject(provider) || ![4, 5].includes(Object.keys(provider).length) ||
        !["id", "label", "interface", "base"].every((key) => Object.hasOwn(provider, key)) ||
        Object.keys(provider).some((key) => !["id", "label", "interface", "base", "models"].includes(key))) {
      throw new Error(`${at} providers must be a list of {id, label, interface, base, models?}`);
    }
    const { id, label, interface: interfaceKind, base } = provider;
    if (typeof id !== "string" || !ACCOUNT_KIND.test(id)) throw new Error(`${at} provider ${id} is not of the form [a-z][a-z0-9-]*`);
    if (seen.has(id) || kinds.has(id)) throw new Error(`${at} provider ${id} repeats or names a kind`);
    seen.add(id);
    if (typeof label !== "string" || [...label].length < 1 || [...label].length > ACCOUNT_LABEL_MAX) {
      throw new Error(`${at} provider ${id} label must be the label of a kind`);
    }
    if (typeof interfaceKind !== "string" || !kinds.has(interfaceKind)) {
      throw new Error(`${at} provider ${id} interface ${interfaceKind} is not a declared kind`);
    }
    if (typeof base !== "string" || !/^https?:\/\/[^\s/]+(?:\/[^\s]*)?$/.test(base) || base.endsWith("/")) {
      throw new Error(`${at} provider ${id} base must be an http or https address without a trailing slash`);
    }
    if (provider.models !== undefined) checkProviderModels(`${at} provider ${id}`, interfaceKind, provider.models);
  }
}

/** Checks the accounts declaration (docs/spec/plugins.md#accounts): the kinds of the accounts and the programs that the workbench runs for them. */
function checkAccounts(where, manifest) {
  const at = `${where}: accounts`;
  const { accounts } = manifest;
  if (!isObject(accounts) || !("kinds" in accounts) || !("programs" in accounts) ||
      Object.keys(accounts).some((key) => !["kinds", "programs", "providers"].includes(key))) {
    throw new Error(`${at} must be {kinds, programs}`);
  }
  const { kinds, programs } = accounts;
  const kindForm = (kind) => isObject(kind) && Object.keys(kind).length === 2 && "value" in kind && "label" in kind;
  if (!Array.isArray(kinds) || kinds.length === 0 || !kinds.every(kindForm)) throw new Error(`${at} kinds must be a non-empty list of {value, label}`);
  const seen = new Set();
  const kindValues = new Set();
  for (const { value, label } of kinds) {
    if (typeof value !== "string" || !ACCOUNT_KIND.test(value)) throw new Error(`${at} kind ${value} is not of the form [a-z][a-z0-9-]*`);
    if (seen.has(value)) throw new Error(`${at} kind ${value} repeats`);
    seen.add(value);
    kindValues.add(value);
    if (typeof label !== "string" || [...label].length < 1 || [...label].length > ACCOUNT_LABEL_MAX) {
      throw new Error(`${at} kind ${value} label must be 1 to ${ACCOUNT_LABEL_MAX} characters`);
    }
  }
  if (accounts.providers !== undefined) checkAccountProviders(at, accounts.providers, kindValues);
  const roles = ["status", "login", "logout"];
  if (!isObject(programs) || Object.keys(programs).length !== roles.length || !roles.every((role) => typeof programs[role] === "string")) {
    throw new Error(`${at} programs must be {status, login, logout}`);
  }
  for (const role of roles) {
    const name = programs[role];
    const entry = isObject(manifest.programs) ? manifest.programs[name] : undefined;
    if (!isObject(entry)) throw new Error(`${at} program ${name} is not declared`);
    // The workbench passes the kind and the home folder of the account as the two arguments (docs/spec/native-surfaces.md#account-runs).
    if (!Array.isArray(entry.args) || entry.args.length !== 2 || !entry.args.every((slot) => isObject(slot))) {
      throw new Error(`${at} program ${name} must take two pattern arguments`);
    }
  }
  const key = isObject(manifest.data) ? manifest.data.accounts : undefined;
  if (!isObject(key) || key.scope !== "plugin" || !Array.isArray(key.default) || key.default.length !== 0) {
    throw new Error(`${at} requires the data key accounts with the scope plugin and the default []`);
  }
}

function checkBackground(where, background, sidecars, settings = new Set()) {
  if (!isObject(background)) throw new Error(`${where}: background must be an object`);
  only(`${where} background`, background, ["sidecar", "operation", "settings", "directory", "params"]);
  // settings maps a request field name to a setting name that this plugin declares. When the core opens a session, it puts the value
  // of that setting into the request field.
  if (background.settings !== undefined) {
    if (!isObject(background.settings)) throw new Error(`${where} background: settings must map request fields to setting names`);
    for (const [field, setting] of sortedEntries(background.settings)) {
      if (field === "operation") throw new Error(`${where} background: a setting cannot replace operation`);
      // default: settings is an optional field of plugin.json; for a plugin without it, background has no setting to point to.
      if (typeof setting !== "string" || !settings.has(setting)) {
        throw new Error(`${where} background: setting ${setting} is not declared by the plugin`);
      }
    }
  }
  // directory names the request field that receives the start directory of the tab, and params maps request fields to tab parameters
  // (docs/spec/plugins.md#background-sessions). Neither names a field of settings, whose value would then depend on the order.
  // default: settings is an optional member; without it no field of settings exists.
  const settingFields = Object.keys(background.settings ?? {});
  if (background.directory !== undefined) {
    if (typeof background.directory !== "string" || background.directory.length === 0) {
      throw new Error(`${where} background: directory must be a request field name`);
    }
    if (background.directory === "operation") throw new Error(`${where} background: directory cannot replace operation`);
    if (settingFields.includes(background.directory)) {
      throw new Error(`${where} background: field ${background.directory} of settings is named again by directory`);
    }
  }
  if (background.params !== undefined) {
    if (!isObject(background.params)) throw new Error(`${where} background: params must map request fields to tab parameter names`);
    for (const [field, param] of sortedEntries(background.params)) {
      if (field === "operation") throw new Error(`${where} background: a tab parameter cannot replace operation`);
      if (typeof param !== "string" || param.length === 0) {
        throw new Error(`${where} background: the tab parameter of field ${field} must be a non-empty name`);
      }
      if (settingFields.includes(field)) throw new Error(`${where} background: field ${field} of settings is named again by params`);
    }
  }
  if (typeof background.sidecar !== "string" || !sidecars.includes(background.sidecar)) {
    throw new Error(`${where} background: sidecar must be declared by the plugin`);
  }
  if (typeof background.operation !== "string" || background.operation.length === 0) {
    throw new Error(`${where} background: operation must be a non-empty string`);
  }
}


/** Whether path is the path of a JavaScript file inside the package. */
function isModulePath(path) {
  return isText(path) && !path.startsWith("/") && !path.split("/").includes("..") && path.endsWith(".js");
}

// A bare specifier is a package name that is not a relative path, an absolute path or a URL, together with its subpath.
const BARE = /^(@[a-z0-9-]+\/)?[a-z0-9][a-z0-9._-]*(\/[A-Za-z0-9._-]+)*$/;

/** Validates the extension point declaration of a provider (docs/spec/plugins.md#extension-points). */
function checkExtends(where, points) {
  if (!isObject(points)) throw new Error(`${where}: extends must be an object`);
  for (const [name, point] of sortedEntries(points)) {
    if (!ID.test(name)) throw new Error(`${where}: invalid extension point ${name}`);
    const at = `${where} extension point ${name}`;
    if (!isObject(point)) throw new Error(`${at}: must be an object`);
    only(at, point, ["version", "schema", "modules"]);
    if (typeof point.version !== "string" || !VERSION.test(point.version)) throw new Error(`${at} version must be x.y.z`);
    checkSchema(`${at} schema`, point.schema);
    if (point.modules !== undefined) {
      if (!isObject(point.modules)) throw new Error(`${at}: modules must be an object`);
      for (const [specifier, path] of sortedEntries(point.modules)) {
        if (!BARE.test(specifier)) throw new Error(`${at} module ${specifier} is not a bare specifier`);
        if (!isModulePath(path)) throw new Error(`${at} module ${specifier} must be a JavaScript path inside the package`);
      }
    }
  }
}

/** Validates the contribution declaration of a contributor. The workbench validates the schema field of an entry with the declaration of the provider. */
function checkContributes(where, id, contributes) {
  if (!isObject(contributes)) throw new Error(`${where}: contributes must be an object`);
  for (const [name, items] of sortedEntries(contributes)) {
    const dot = name.indexOf(".");
    if (dot < 0 || !ID.test(name.slice(0, dot)) || !ID.test(name.slice(dot + 1))) {
      throw new Error(`${where}: contributes ${name} must be <plugin id>.<point>`);
    }
    if (name.slice(0, dot) === id) throw new Error(`${where}: contributes to its own extension point ${name}`);
    if (!Array.isArray(items) || items.length === 0) throw new Error(`${where}: contributes ${name} must be a non-empty array`);
    items.forEach((item, index) => {
      const at = `${where}: contributes ${name} item ${index + 1}`;
      if (!isObject(item)) throw new Error(`${at} must be an object`);
      if (!isRange(item.range)) throw new Error(`${at} range ${item.range} is invalid`);
      if (!isModulePath(item.module)) throw new Error(`${at} module must be a JavaScript path inside the package`);
    });
  }
}

/**
 * Validates one plugin.json. Throws when the format is wrong and returns the received value otherwise.
 *
 *     id        plugin id. Tabs and settings refer to this value
 *     name      name shown on the screen
 *     mark      short mark shown in the `+` menu and in the tab title. Required when surface exists
 *     icon      SVG element with a 16×16 view box. Required when surface exists
 *     surface   card surface. `{ page, composition }` declares the document inside the plugin and the composition permissions
 *     sections  sections that the sidebar can show, each a view with composition and height. The id has the form `<plugin id>.<name>`
 *     preview   colors of the library preview. `ink` is a theme token name (`--rail` and others). surface must exist
 *   dependencies  the version range of each sidecar that a view of the plugin uses and of each plugin that it contributes to
 *     exposes   status, command and element entries that the views register. A surface or sections must exist
 */
// The path segment that the binary store of a document region answers before it looks up a file
// (docs/spec/native-surfaces.md#document-regions), so a plugin file under it could not be served.
const BINARY_SEGMENT = ".binary";

/** Returns the files of a plugin package.json, and throws for a file whose path has a .binary segment. */
export function validateReleaseFiles(pkg) {
  if (!Array.isArray(pkg.files)) throw new Error("package.json files: expected an array");
  for (const file of pkg.files) {
    if (file.split("/").includes(BINARY_SEGMENT)) {
      throw new Error(`plugin release lists ${file}: the ${BINARY_SEGMENT} path is reserved for the binary store`);
    }
  }
  return pkg.files;
}

/**
 * surface.presentations is a list of different presentations among tab, modal and layer that holds tab, because a surface is a tab
 * surface first (docs/spec/plugins.md#presentations).
 */
const PRESENTATIONS = ["tab", "modal", "layer"];
function checkPresentations(where, presentations) {
  if (!Array.isArray(presentations)) throw new Error(`${where}: surface.presentations must be a list of presentations`);
  const seen = new Set();
  for (const value of presentations) {
    if (!PRESENTATIONS.includes(value)) throw new Error(`${where}: surface.presentations ${value} is not tab, modal or layer`);
    if (seen.has(value)) throw new Error(`${where}: surface.presentations ${value} is repeated`);
    seen.add(value);
  }
  if (!seen.has("tab")) throw new Error(`${where}: surface.presentations must hold tab`);
}

/**
 * Checks the list of categories and the list of requires of plugin.json: each entry is a plugin category of core and occurs once.
 * An entry of requires may not be one that categories lists (docs/spec/plugins.md#plugin-categories).
 */
function checkPluginCategories(where, member, categories, listed = []) {
  if (!Array.isArray(categories)) throw new Error(`${where}: ${member} must be a list of plugin categories`);
  const seen = new Set();
  for (const category of categories) {
    if (!PLUGIN_CATEGORIES.includes(category)) throw new Error(`${where}: ${member} category ${category} is not a plugin category of core`);
    if (member === "requires" && !PLUGIN_CATEGORY_FUNCTIONS.includes(category)) throw new Error(`${where}: ${member} category ${category} is catalog-only: no plugin provides it`);
    if (seen.has(category)) throw new Error(`${where}: ${member} category ${category} repeats`);
    if (listed.includes(category)) throw new Error(`${where}: ${member} category ${category} is in categories`);
    seen.add(category);
  }
}

/** The most overlays that tabOverlays lists and the most characters of the label of one (docs/spec/plugins.md#tab-overlays). */
const TAB_OVERLAYS_MAX = 8;
const TAB_OVERLAY_LABEL_MAX = 16;
/** The most characters of a program name that the apps of a tab overlay list, as the app of a program state (docs/spec/program-state.md#value). */
const TAB_OVERLAY_APP_MAX = 64;

/**
 * Checks tabOverlays: 1 to 8 overlays {id, label, on: {category, apps?}, state?, composition}, each id of the form of an id and listed
 * once, a label of 1 to 16 characters, a category that a plugin provides, apps as different program names of 1 to 64 characters, a
 * state {format, maxBytes} of positive integers (docs/spec/plugins.md#overlay-state), and a view composition of the form of
 * surface.composition (docs/spec/plugins.md#tab-overlays).
 */
function checkTabOverlays(where, overlays, sidecars, uiSurfaces) {
  // counts items: the tab overlays of a plugin.
  if (!Array.isArray(overlays) || overlays.length === 0 || overlays.length > TAB_OVERLAYS_MAX) {
    throw new Error(`${where}: tabOverlays must be a list of 1 to ${TAB_OVERLAYS_MAX} overlays`);
  }
  const seen = new Set();
  for (const overlay of overlays) {
    if (!isObject(overlay)) throw new Error(`${where}: a tab overlay must be an object`);
    only(`${where} tab overlay`, overlay, ["id", "label", "on", "state", "composition"]);
    if (typeof overlay.id !== "string" || !ID.test(overlay.id)) throw new Error(`${where}: tab overlay id ${overlay.id} must have the form [a-z][a-z0-9-]*`);
    const at = `${where}: tab overlay ${overlay.id}`;
    if (seen.has(overlay.id)) throw new Error(`${at} is repeated`);
    seen.add(overlay.id);
    if (typeof overlay.label !== "string" || [...overlay.label].length < 1 || [...overlay.label].length > TAB_OVERLAY_LABEL_MAX) {
      throw new Error(`${at} label must be 1 to ${TAB_OVERLAY_LABEL_MAX} characters`);
    }
    if (!isObject(overlay.on)) throw new Error(`${at} on must be an object`);
    only(`${where} tab overlay ${overlay.id} on`, overlay.on, ["category", "apps"]);
    if (!PLUGIN_CATEGORIES.includes(overlay.on.category) || !PLUGIN_CATEGORY_FUNCTIONS.includes(overlay.on.category)) {
      throw new Error(`${at} category ${overlay.on.category} must be a plugin category that a plugin provides`);
    }
    // default: apps is optional; an overlay without it matches every tab of the category.
    if (overlay.on.apps !== undefined) {
      const { apps } = overlay.on;
      if (!Array.isArray(apps) || apps.length === 0 ||
        apps.some((app) => typeof app !== "string" || [...app].length < 1 || [...app].length > TAB_OVERLAY_APP_MAX)) {
        throw new Error(`${at} apps must be a list of program names of 1 to ${TAB_OVERLAY_APP_MAX} characters`);
      }
      const listed = new Set();
      for (const app of apps) {
        if (listed.has(app)) throw new Error(`${at} app ${app} is repeated`);
        listed.add(app);
      }
    }
    // default: state is optional; an overlay without it keeps no overlay state (docs/spec/plugins.md#overlay-state).
    if (overlay.state !== undefined) checkStateDeclaration(where, `tab overlay ${overlay.id}`, "state", overlay.state);
    if (overlay.composition === undefined) throw new Error(`${at} requires a composition`);
    checkComposition(`${where} tab overlay ${overlay.id}`, overlay.composition, sidecars, uiSurfaces);
  }
}

export function validateManifest(manifest, options = {}) {
  if (!isObject(manifest)) throw new Error("plugin.json: expected an object");
  // The state module is removed: a plugin declares its project data with data (docs/spec/plugins.md#project-data).
  if (isObject(manifest) && manifest.state !== undefined) {
    throw new Error(`plugin ${manifest.id}: state is removed; a plugin declares its project data with data (docs/spec/plugins.md#project-data)`);
  }
  // The plugin host members are removed: a section is a view of the plugin (docs/spec/plugins.md#sections).
  for (const member of ["host", "hostOperations"]) {
    if (manifest[member] !== undefined) throw new Error(`plugin ${manifest.id}: ${member} is removed; a section is a view of the plugin`);
  }
  // The settings view is removed: a plugin declares its settings, which the settings tab draws (docs/spec/settings.md#controls).
  if (manifest.settingsView !== undefined) throw new Error(`plugin ${manifest.id}: settingsView is removed; a plugin declares its settings`);
  // The tab actions are removed: a plugin draws its view of a tab as a tab overlay over that tab (docs/spec/plugins.md#tab-overlays).
  if (manifest.tabActions !== undefined) throw new Error(`plugin ${manifest.id}: tabActions is removed; a plugin declares tabOverlays`);
  only("plugin.json", manifest, ["id", "name", "description", "maker", "mark", "icon", "surface", "sections", "service", "preview", "dependencies", "background", "programs",
    "exposes", "settings", "data", "sidebars", "dialogs", "extends", "contributes", "events", "sessions", "accounts", "categories", "requires", "grants", "tabOverlays", "ui"]);
  validateEventsPath("plugin.json", manifest.events);
  const { id } = manifest;
  if (typeof id !== "string" || !ID.test(id)) throw new Error(`plugin.json: invalid id ${id}`);
  // The core root is the reserved host `core` (docs/spec/plugin-processes.md rule 4), so no plugin may take that id.
  if (id === "core") throw new Error("plugin.json: plugin id core is reserved for the core root");
  const where = `plugin ${id}`;
  // The spec surfaces of the plugin (docs/spec/plugin-ui.md#declaration), read before the compositions that name them.
  if (manifest.ui !== undefined) checkUi(where, manifest.ui);
  const uiSurfaces = isObject(manifest.ui) ? manifest.ui.surfaces : undefined;
  if (!isText(manifest.name)) throw new Error(`${where}: name is required`);
  // The plugin list of the settings tab shows the description and searches it.
  if (typeof manifest.description !== "string" || scalarLength(manifest.description) < 1 ||
      scalarLength(manifest.description) > PLUGIN_DESCRIPTION_MAX) {
    throw new Error(`${where}: description must be 1 to ${PLUGIN_DESCRIPTION_MAX} characters`);
  }
  // maker is required: the registry index copies it (docs/spec/plugins.md#pluginjson).
  if (!("maker" in manifest)) throw new Error(`${where}: maker is required`);
  if (typeof manifest.maker !== "string" || [...manifest.maker].length < 1 || [...manifest.maker].length > PLUGIN_MAKER_MAX) {
    throw new Error(`${where}: maker must be 1 to ${PLUGIN_MAKER_MAX} characters`);
  }
  // A tab, a section, the service and a tab overlay are the views of a plugin (docs/spec/plugins.md#services).
  const hasView = manifest.surface !== undefined || manifest.sections !== undefined || manifest.service !== undefined ||
    manifest.tabOverlays !== undefined;
  if (manifest.data !== undefined) {
    // The views of a surface, of a section or of the service read and write project data (docs/spec/plugins.md#project-data).
    if (!hasView) throw new Error(`${where}: data requires a surface, sections, a service or tab overlays`);
    if (!isObject(manifest.data)) throw new Error(`${where}: data must be an object`);
    for (const [key, entry] of sortedEntries(manifest.data)) {
      if (!ID.test(key)) throw new Error(`${where}: invalid data key ${key}`);
      if (!isObject(entry) || !isObject(entry.schema) || !Object.hasOwn(entry, "default")) {
        throw new Error(`${where}: data ${key} requires schema and default`);
      }
      only(`${where} data ${key}`, entry, ["schema", "default", "format", "scope"]);
      // A key of the plugin scope belongs to the plugin instead of a project (docs/spec/plugins.md#plugin-data).
      if (Object.hasOwn(entry, "scope") && entry.scope !== "project" && entry.scope !== "plugin") {
        throw new Error(`${where}: data ${key} scope must be project or plugin`);
      }
      checkSchema(`${where} data ${key} schema`, entry.schema);
      if (!matchesSchema(entry.schema, entry.default)) throw new Error(`${where}: data ${key} default does not match its schema`);
      if (Object.hasOwn(entry, "format") && !(Number.isInteger(entry.format) && entry.format > 0)) {
        throw new Error(`${where}: data ${key} format must be a positive integer`);
      }
    }
  }
  if (manifest.dependencies !== undefined) {
    // A sidecar dependency serves a view of the plugin, and a plugin dependency serves the contributions
    // (docs/spec/plugins.md#pluginjson).
    if (!hasView && manifest.contributes === undefined) throw new Error(`${where}: dependencies require a surface, sections, a service, tab overlays or contributes`);
    checkDependencies(where, manifest.dependencies);
  }
  // A plugin serves the plugin categories it lists and requires the ones it lists in requires (docs/spec/plugins.md#plugin-categories).
  if (manifest.categories !== undefined) {
    if (manifest.surface === undefined) throw new Error(`${where}: categories require a surface`);
    checkPluginCategories(where, "categories", manifest.categories);
    // A web plugin opens an address as a tab or a modal with the params {url} (docs/spec/plugins.md#plugin-categories).
    if (manifest.categories.includes("web") && manifest.surface?.params?.properties?.url?.type !== "string") {
      throw new Error(`${where}: category web requires surface.params with a string url`);
    }
  }
  if (manifest.requires !== undefined) {
    if (!hasView) throw new Error(`${where}: requires require a surface, sections, a service or tab overlays`);
    checkPluginCategories(where, "requires", manifest.requires, manifest.categories);
  }
  checkGrants(where, manifest.grants, manifest);
  if (manifest.dialogs !== undefined) {
    if (manifest.surface === undefined && manifest.sections === undefined) throw new Error(`${where}: dialogs requires a surface or sections`);
    checkDialogs(where, manifest.dialogs, manifestSidecars(manifest));
  }
  if (manifest.extends !== undefined) {
    if (!hasView) throw new Error(`${where}: extends requires a surface, sections, a service or tab overlays`);
    checkExtends(where, manifest.extends);
  }
  if (manifest.contributes !== undefined) checkContributes(where, id, manifest.contributes);
  if (manifest.background !== undefined) {
    if (manifest.surface === undefined) throw new Error(`${where}: background requires a surface`);
    checkBackground(`${where}`, manifest.background, manifestSidecars(manifest), new Set(settingItemsByKey(manifest.settings).keys()));
  }
  // default: sessions is an optional field of plugin.json; without it the surfaces of the plugin open no owned session.
  // The persistent transport of the sidecar is checked by the host, which reads sidecar.json (docs/spec/plugins.md#owned-sessions).
  if (manifest.sessions !== undefined) {
    if (manifest.sessions !== true) throw new Error(`${where}: sessions must be true`);
    if (manifest.surface === undefined && manifest.service === undefined) throw new Error(`${where}: sessions requires a surface or a service`);
    if (manifestSidecars(manifest).length !== 1) throw new Error(`${where}: sessions requires one sidecar in dependencies`);
  }
  if (manifest.programs !== undefined) {
    if (!hasView) throw new Error(`${where}: programs requires a surface, sections, a service or tab overlays`);
    checkPrograms(where, manifest.programs);
  }
  if (manifest.accounts !== undefined) checkAccounts(where, manifest);
  if (manifest.surface !== undefined) {
    const surface = manifest.surface;
    if (!isObject(surface)) throw new Error(`${where}: surface must be an object`);
    only(`${where} surface`, surface, ["module", "composition", "drop", "program", "params", "opens", "save", "menu", "unload", "presentations"]);
    // The places where core presents the surface besides a tab (docs/spec/plugins.md#presentations).
    if (surface.presentations !== undefined) checkPresentations(where, surface.presentations);
    // The context menu of the surface (docs/spec/plugins.md#pluginjson).
    if (surface.menu !== undefined) {
      // counts items: the entries of the surface menu.
      if (!Array.isArray(surface.menu) || surface.menu.length === 0 || surface.menu.length > 16) {
        throw new Error(`${where}: surface menu must be an array of 1 to 16 items`);
      }
      const seen = new Set();
      for (const item of surface.menu) {
        if (!isObject(item)) throw new Error(`${where}: a surface menu item must be an object`);
        only(`${where} surface menu item`, item, ["command", "title"]);
        // default: exposes and its commands are optional; a plugin without declared commands has no menu command.
        if (!isText(item.command) || !declaredCommandNames(manifest).includes(item.command)) {
          throw new Error(`${where}: surface menu command ${item.command} must name a command declared in exposes`);
        }
        if (seen.has(item.command)) throw new Error(`${where}: surface menu command ${item.command} is repeated`);
        seen.add(item.command);
        if (typeof item.title !== "string" || scalarLength(item.title) < 1 || scalarLength(item.title) > MENU_TITLE_MAX) {
          throw new Error(`${where}: surface menu title of ${item.command} must be 1 to ${MENU_TITLE_MAX} characters`);
        }
      }
    }
    // The command that saves the surface's changes before a modified tab closes (docs/spec/plugins.md#tab-reports).
    if (surface.save !== undefined && (!isText(surface.save) ||
      // default: exposes and its commands are optional; a plugin without declared commands has no save command.
      !declaredCommandNames(manifest).includes(surface.save))) {
      throw new Error(`${where}: surface save must name a command declared in exposes`);
    }
    // The parameters of a tab of the plugin (docs/spec/plugins.md#pluginjson).
    if (surface.params !== undefined) {
      if (!isObject(surface.params) || surface.params.type !== "object") {
        throw new Error(`${where}: surface params must be a schema of type object`);
      }
      checkSchema(`${where} surface params`, surface.params);
    }
    // The files that the plugin opens with core.file.open (docs/spec/plugins.md#pluginjson).
    if (surface.opens !== undefined) {
      if (!isObject(surface.opens)) throw new Error(`${where}: surface opens must be an object`);
      only(`${where} surface opens`, surface.opens, ["extensions"]);
      if (surface.params?.properties?.path?.type !== "string") {
        throw new Error(`${where}: surface opens requires surface params with a string property path`);
      }
      const { extensions } = surface.opens;
      if (!Array.isArray(extensions) || extensions.length === 0) throw new Error(`${where}: surface opens extensions must be a non-empty array`);
      const seen = new Set();
      for (const extension of extensions) {
        if (!(typeof extension === "string" && /^[a-z0-9]+$/.test(extension))) {
          throw new Error(`${where}: surface opens extension ${extension} must be lowercase letters and digits`);
        }
        if (seen.has(extension)) throw new Error(`${where}: surface opens extension ${extension} is repeated`);
        seen.add(extension);
      }
    }
    // The drop command is a declared command that the page runs on a surface with {urls} when files are dropped on that surface.
    if (surface.drop !== undefined && (!isText(surface.drop) ||
      // default: exposes and its commands are optional fields; a plugin that declares no command has no drop command.
      !declaredCommandNames(manifest).includes(surface.drop))) {
      throw new Error(`${where}: surface drop must name a command declared in exposes`);
    }
    // The status that carries the program state of the tab (docs/spec/program-state.md#declaration).
    if (surface.program !== undefined) checkProgram(where, surface.program, manifest);
    // The surface module is removed: a surface is a view, and its page is declared in the composition (docs/spec/plugins.md#view-surfaces).
    if (surface.module !== undefined) throw new Error(`${where}: surface module is removed; a surface is a view (docs/spec/plugins.md#view-surfaces)`);
    if (surface.composition === undefined) throw new Error(`${where}: surface requires a composition`);
    checkComposition(`${where} surface`, surface.composition, manifestSidecars(manifest), uiSurfaces);
    // surface.unload is absent (the tabs are never unloaded, undeclared) or {format, maxBytes} (docs/spec/plugins.md#memory-saver).
    if (manifest.background !== undefined) {
      if (surface.unload !== undefined) throw new Error(`${where}: surface unload is forbidden beside background`);
    } else if (surface.unload !== undefined) {
      checkUnload(where, "surface", surface.unload);
    }
    if (!isText(manifest.mark)) throw new Error(`${where}: mark is required with a surface`);
    if (!isText(manifest.icon)) throw new Error(`${where}: icon is required with a surface`);
  }
  if (manifest.sections !== undefined) {
    if (!Array.isArray(manifest.sections)) throw new Error(`${where}: sections must be an array`);
    const seen = new Set();
    for (const section of manifest.sections) {
      if (!isObject(section)) throw new Error(`${where}: section must be an object`);
      // The status, module and fill members are removed: a section is a view with a composition and a height (docs/spec/plugins.md#sections).
      for (const field of ["fill", "module", "status", "actions"]) {
        if (section[field] !== undefined) throw new Error(`${where}: section ${section.id} ${field} is removed; a section takes composition and height`);
      }
      only(`${where} section`, section, ["id", "name", "composition", "height", "unload", "caption"]);
      if (typeof section.id !== "string" || !section.id.startsWith(`${id}.`) || !ID.test(section.id.slice(id.length + 1))) {
        throw new Error(`${where}: section id ${section.id} must be ${id}.<name>`);
      }
      if (seen.has(section.id)) throw new Error(`${where}: duplicate section ${section.id}`);
      seen.add(section.id);
      if (!isText(section.name)) throw new Error(`${where}: section ${section.id} requires a name`);
      if (section.composition === undefined) throw new Error(`${where}: section ${section.id} requires composition`);
      checkComposition(`${where} section ${section.id}`, section.composition, manifestSidecars(manifest), uiSurfaces);
      if (section.height === undefined) throw new Error(`${where}: section ${section.id} requires height`);
      if (section.height !== "fill" && !(Number.isInteger(section.height) && section.height > 0)) {
        throw new Error(`${where}: section ${section.id} height must be "fill" or a positive integer`);
      }
      // default: caption is optional; a section without it has no caption row in a list set.
      if (section.caption !== undefined && typeof section.caption !== "boolean") {
        throw new Error(`${where}: section ${section.id} caption must be a boolean`);
      }
      // default: unload is optional; a section without it is never unloaded.
      if (section.unload !== undefined) checkUnload(where, `section ${section.id}`, section.unload);
    }
  }
  if (manifest.service !== undefined) checkService(where, manifest.service);
  checkUiNames(where, manifest);
  if (manifest.preview !== undefined) {
    if (manifest.surface === undefined) throw new Error(`${where}: preview requires a surface`);
    if (!isObject(manifest.preview)) throw new Error(`${where}: preview must be an object`);
    only(`${where} preview`, manifest.preview, ["ink"]);
    if (typeof manifest.preview.ink !== "string" || !TOKEN.test(manifest.preview.ink)) {
      throw new Error(`${where}: preview.ink must be a theme token name`);
    }
  }
  if (manifest.tabOverlays !== undefined) checkTabOverlays(where, manifest.tabOverlays, manifestSidecars(manifest), uiSurfaces);
  if (manifest.exposes !== undefined) {
    // The exposes of a plugin declare its statuses, commands and elements (docs/spec/exposure.md).
    if (!hasView) throw new Error(`${where}: exposes require a surface, sections, a service or tab overlays`);
    // The member dom is removed: an exposed element is declared in exposes.element (docs/spec/exposure.md#declarations).
    if (isObject(manifest.exposes) && manifest.exposes.dom !== undefined) {
      throw new Error(`${where}: exposes.dom is removed; an exposed element is declared in exposes.element`);
    }
    validateExposes(id, manifest.exposes);
  }
  // A core declaration names the commands of the core option; a plugin names the commands it exposes.
  // default: a core option without commands names no command.
  checkSettings(`${where}`, manifest.settings, options.core, options.core === undefined ? declaredCommandNames(manifest) : options.core.commands ?? [], options.corePages === true);
  if (!hasView && manifest.contributes === undefined) throw new Error(`${where}: a plugin requires a surface, sections, a service, tab overlays or contributes`);
  if (manifest.sidebars !== undefined) validatePluginSidebarDefaults(manifest);
  return withSettingDefaults(manifest);
}

/* The declared default of each optional member of a settings item (docs/spec/settings.md#controls). A member that a component takes has its
 * default when the declaration omits it, so a renderer reads the member without a fallback. description and dependsOn are taken by every item.
 * kind and maxLength are required by Text, so the validator refuses their absence and they have no default. */
const SETTING_ITEM_DEFAULTS = Object.freeze({
  description: null, dependsOn: null, placeholder: null, icons: {}, step: 1, unit: "", variant: "secondary", size: "md", icon: null, rowControls: [],
});
const SETTING_ITEM_DEFAULT_COMPONENTS = Object.freeze({ placeholder: ["Text", "Search"], icons: ["Segmented"], step: ["Number"], unit: ["Number"],
  variant: ["Button"], size: ["Button"], icon: ["Button"], rowControls: ["Order"] });

// The copy of one settings item with each optional member it lacks set to its declared default (SETTING_ITEM_DEFAULTS).
function withItemDefaults(item) {
  if (!isObject(item)) return item;
  const filled = { ...item };
  for (const [field, value] of Object.entries(SETTING_ITEM_DEFAULTS)) {
    if (filled[field] !== undefined) continue;
    const takes = SETTING_ITEM_DEFAULT_COMPONENTS[field];
    if (takes !== undefined && !takes.includes(item.component)) continue;
    filled[field] = structuredClone(value);
  }
  return filled;
}

// The manifest with each settings item filled from SETTING_ITEM_DEFAULTS. The caller's manifest is not changed.
function withSettingDefaults(manifest) {
  if (!Array.isArray(manifest.settings)) return manifest;
  return {
    ...manifest,
    settings: manifest.settings.map((page) => ({
      ...page,
      sections: page.sections?.map((section) => ({ ...section, items: section.items?.map(withItemDefaults) })),
    })),
  };
}

/**
 * Validates one project data value of the plugin with the declared data and returns the value.
 * Throws when the key is not declared or the value does not match the schema (docs/spec/plugins.md#project-data).
 */
export function checkProjectData(plugin, data, key, value) {
  const entry = data?.[key];
  if (!entry) throw new Error(`${plugin} data ${key} is not declared`);
  if (!matchesSchema(entry.schema, value)) throw new Error(`${plugin} data ${key} does not match its schema`);
  return value;
}

/**
 * Validates one sidecar.json. Throws when the format is wrong and returns the received value otherwise.
 *
 *     executable  path of the built executable inside the sidecar. The native host looks for this file name
 *                             in the same directory as the application executable
 *     protocol    message format version. Currently 1
 *   helpers     optional; the helper programs of the sidecar, each with the name of its package.json and its executable
 */
/**
 * `events` of a manifest names the file of the event catalog of the package, a path inside the package like `executable`
 * (docs/spec/logging.md#catalog). It is optional.
 */
function validateEventsPath(where, events) {
  if (events === undefined) return;
  if (!isText(events) || events.startsWith("/") || events.split("/").includes("..")) {
    throw new Error(`${where}: events must be a path inside the package`);
  }
}

// A declared executable path names the program without the extension of Windows, which the file of the path on Windows adds
// (docs/spec/sidecars.md#executable-file).
function checkDeclaredExecutable(field, path) {
  if (path.toLowerCase().endsWith(".exe")) throw new Error(`sidecar.json: ${field} ${path} names the extension .exe, which Windows adds`);
}

export function validateSidecar(sidecar) {
  if (!isObject(sidecar)) throw new Error("sidecar.json: expected an object");
  // The host read operations are removed with the plugin host that read them (docs/spec/sidecars.md#messages).
  if (sidecar.hostReadOperations !== undefined) throw new Error("sidecar.json: hostReadOperations is removed");
  only("sidecar.json", sidecar, ["executable", "displayName", "protocol", "helpers", "transport", "events", "replay", "message", "processes", "grant"]);
  // A sidecar that starts processes for surfaces answers process queries (docs/spec/sidecars.md#process-identity).
  if (sidecar.processes !== undefined && sidecar.processes !== true) throw new Error("sidecar.json: processes must be true when it is present");
  // A sidecar that serves folder grant requests declares grant true (docs/spec/sidecars.md#folder-grant).
  if (sidecar.grant !== undefined && sidecar.grant !== true) throw new Error("sidecar.json: grant must be true when it is present");
  if (typeof sidecar.displayName !== "string" || !/^soksak:\/\/sidecar\/[a-z][a-z0-9-]*$/.test(sidecar.displayName)) {
    throw new Error("sidecar.json: displayName must be soksak://sidecar/ followed by one lowercase identifier");
  }
  // The message form that the body of a request to the sidecar takes; the host parses the body in this form (docs/spec/sidecars.md#messages).
  if (sidecar.message !== undefined) checkSidecarMessage("sidecar.json", sidecar.message);
  validateEventsPath("sidecar.json", sidecar.events);
  const { executable } = sidecar;
  if (!isText(executable) || executable.startsWith("/") || executable.split("/").includes("..")) {
    throw new Error("sidecar.json: executable must be a path inside the package");
  }
  checkDeclaredExecutable("executable", executable);
  if (sidecar.protocol !== 1) throw new Error("sidecar.json: protocol must be 1");
  if (sidecar.transport !== undefined && sidecar.transport !== "persistent") {
    throw new Error("sidecar.json: transport must be persistent");
  }
  if (sidecar.replay !== undefined) {
    const { replay } = sidecar;
    if (!isObject(replay)) throw new Error("sidecar.json: replay must be an object");
    only("sidecar.json replay", replay, ["role", "executable", "inputs"]);
    if (typeof replay.role !== "string" || !/^[a-z][a-z0-9]*$/.test(replay.role)) {
      throw new Error("sidecar.json replay: role must be a lowercase word");
    }
    const path = replay.executable;
    if (!isText(path) || path.startsWith("/") || path.split("/").includes("..")) {
      throw new Error("sidecar.json replay: executable must be a path inside the package");
    }
    checkDeclaredExecutable("replay.executable", path);
    // The kind of a replay input is the sidecar's choice of event name (docs/spec/replay.md#records), so the sidecar names it.
    if (!isObject(replay.inputs)) throw new Error("sidecar.json replay: inputs must be an object that names the event of each kind");
    only("sidecar.json replay inputs", replay.inputs, REPLAY_KINDS);
    for (const kind of REPLAY_KINDS) {
      const name = replay.inputs[kind];
      if (!isText(name) || !/^sidecar\.[a-z0-9_]+(\.[a-z0-9_]+)+$/.test(name)) {
        throw new Error(`sidecar.json replay inputs: ${kind} must be the name of an event of the layer sidecar, found ${JSON.stringify(name)}`);
      }
    }
  }
  if (sidecar.helpers !== undefined) {
    if (!Array.isArray(sidecar.helpers)) throw new Error("sidecar.json: helpers must be an array");
    // The host looks for the executable by file name, so one sidecar cannot require the same name twice.
    const names = new Set([executable.split("/").pop()]);
    for (const [index, helper] of sidecar.helpers.entries()) {
      if (!isObject(helper)) throw new Error("sidecar.json helpers: expected an object");
      only("sidecar.json helpers", helper, ["name", "executable"]);
      if (!isText(helper.name) || !PACKAGE.test(helper.name)) {
        throw new Error("sidecar.json helpers: name must be a package.json name");
      }
      const path = helper.executable;
      if (!isText(path) || path.startsWith("/") || path.split("/").includes("..")) {
        throw new Error("sidecar.json helpers: executable must be a path inside the helper folder");
      }
      checkDeclaredExecutable(`helpers[${index}].executable`, path);
      const file = path.split("/").pop();
      if (names.has(file)) throw new Error(`sidecar.json helpers: ${file} is declared twice`);
      names.add(file);
    }
  }
  return sidecar;
}

/**
 * The card nodes of the tree of `workspace.grid` in the order of the tree. A node is a cut `{cut, kids}`, whose
 * kids are `{share, node}`, or a card node; the layout library checks the shares and the axes of the tree when a space opens it
 * (docs/spec/plugins.md#environmentjson). Throws on a node of another form.
 */
function gridCards(grid) {
  const cards = [];
  const visit = (node) => {
    if (isObject(node) && node.cut !== undefined) {
      only("environment.json workspace.grid cut", node, ["cut", "kids"]);
      if (!Array.isArray(node.kids)) throw new Error("environment.json: a cut of workspace.grid requires kids");
      for (const kid of node.kids) {
        if (!isObject(kid)) throw new Error("environment.json: a kid of workspace.grid is not an object");
        only("environment.json workspace.grid kid", kid, ["share", "node"]);
        visit(kid.node);
      }
      return;
    }
    if (!isObject(node) || !isText(node.card)) throw new Error("environment.json: every card requires an id");
    cards.push(node);
  };
  visit(grid.root);
  return cards;
}

/**
 * Validates one environment.json. Throws when the format is wrong and returns the received value otherwise.
 *
 *     runtime    runtime module directory. A path relative to the application directory that contains index.js
 *     workspace  layout of a new space. focus is the id of the card to focus, grid holds the lines and cards
 *     sidebars   defaults of the sidebar sets (sets) and the slot links (links)
 *
 * Plugins come from the list installed in the configuration folder, not from environment.json (validateInstalledPlugins). References to plugin ids and
 * section ids are validated with checkReferences after the manifests are loaded.
 */
export function validateEnvironment(environment) {
  if (!isObject(environment)) throw new Error("environment.json: expected an object");
  only("environment.json", environment, ["runtime", "workspace", "sidebars", "settings", "sidecars", "starter", "install", "registry"]);
  if (environment.sidecars !== undefined && typeof environment.sidecars !== "boolean") {
    throw new Error("environment.json: sidecars must be true or false");
  }
  if (environment.starter !== undefined && !isText(environment.starter)) {
    throw new Error("environment.json: starter must be a pack name");
  }
  if (environment.install !== undefined && !isText(environment.install)) {
    throw new Error("environment.json: install must be a pack name");
  }
  // The default registry is the index location that the first run determines (docs/spec/installation.md#fetching).
  if (environment.registry !== undefined
    && !(isText(environment.registry) && /^(https:\/\/[^/?#]+|file:\/\/\/)/.test(environment.registry))) {
    throw new Error("environment.json: registry must be an https: or absolute file: URL");
  }
  // An application whose host has no main page has no runtime module; staging requires one for a main page (docs/spec/plugins.md#staged-layout).
  if (environment.runtime !== undefined
    && (!isText(environment.runtime) || environment.runtime.startsWith("/") || environment.runtime.split("/").includes(".."))) {
    throw new Error("environment.json: runtime must be a directory inside the application");
  }
  if (environment.settings !== undefined && !isObject(environment.settings)) {
    throw new Error("environment.json: settings must be an object");
  }
  const { workspace } = environment;
  if (!isObject(workspace)) throw new Error("environment.json: workspace is required");
  only("environment.json workspace", workspace, ["focus", "grid"]);
  const { grid } = workspace;
  if (!isObject(grid) || !isObject(grid.root)) throw new Error("environment.json: workspace.grid requires root");
  only("environment.json workspace.grid", grid, ["root"]);
  for (const card of gridCards(grid)) {
    // The card named by a side is the window sidebar of that side: it holds no tabs, and its size is the width of a left or
    // right sidebar and the height of a top or bottom sidebar (docs/spec/external-sidebars.md).
    const side = WINDOW_SIDES.includes(card.card);
    if (side && card.tabs !== undefined) throw new Error(`environment.json: card ${card.card} is a window sidebar and declares no tabs`);
    const size = card.card === "top" || card.card === "bottom" ? "height" : "width";
    only(`environment.json card ${card.card}`, card, ["card", size, "fixed", ...(side ? [] : ["tabs"])]);
    if (card[size] !== undefined && !(Number.isFinite(card[size]) && card[size] > 0)) {
      throw new Error(`environment.json: card ${card.card} ${size} must be a finite positive number`);
    }
    // A content card declares its tabs, an empty list for a card that a new space starts empty (docs/spec/plugins.md#environmentjson).
    if (!side && card.tabs === undefined) throw new Error(`environment.json: card ${card.card} is a content card and declares tabs`);
    if (card.tabs !== undefined) {
      if (!Array.isArray(card.tabs)) {
        throw new Error(`environment.json: card ${card.card} tabs must be an array`);
      }
      for (const tab of card.tabs) {
        if (!isObject(tab) || !isText(tab.plugin) || !isText(tab.title)) {
          throw new Error(`environment.json: card ${card.card} tabs require plugin and title`);
        }
        only(`environment.json card ${card.card} tab`, tab, ["plugin", "title"]);
      }
    }
  }
  if (!gridCards(grid).some((card) => card.card === workspace.focus && card.tabs)) {
    throw new Error("environment.json: workspace.focus must name a content card");
  }
  if (environment.sidebars !== undefined) validateSidebars(environment.sidebars, "environment.json");
  return environment;
}

/**
 * Checks that the plugin ids and section ids that environment.json references exist in the loaded manifests.
 * Throws when one does not.
 */
export function checkReferences(environment, manifests) {
  const cards = new Set(manifests.filter((m) => m.surface).map((m) => m.id));
  const ids = manifests.map((m) => m.id);
  if (new Set(ids).size !== ids.length) throw new Error("environment.json: two plugins declare the same id");
  const byId = new Map(manifests.map((manifest) => [manifest.id, manifest]));
  // default: settings is an optional field of environment.json; without it, the plugin setting defaults are not changed.
  for (const [pluginId, values] of Object.entries(environment.settings ?? {})) {
    const manifest = byId.get(pluginId);
    // The settings of a plugin that is not loaded are kept; they are neither validated nor applied (docs/spec/plugins.md).
    if (!manifest) continue;
    if (!isObject(values)) throw new Error(`environment.json: settings for ${pluginId} must be an object`);
    // default: settings is an optional field of plugin.json; a plugin without it has no settings.
    const declarations = localDeclarations(manifest.settings);
    for (const [key, value] of Object.entries(values)) {
      const declaration = declarations[key];
      if (!declaration) throw new Error(`environment.json: settings names unknown key ${pluginId}.${key}`);
      checkSettingValue(`environment.json: settings ${pluginId}.${key}`, declaration, value);
    }
  }
  for (const card of gridCards(environment.workspace.grid)) {
    // default: tabs is an optional field of an environment.json card; a card without it is an empty slot.
    for (const tab of card.tabs ?? []) {
      // The tab of a plugin that is not loaded opens as a placeholder card (docs/spec/plugins.md).
      if (byId.has(tab.plugin) && !cards.has(tab.plugin)) throw new Error(`environment.json: tab plugin ${tab.plugin} has no surface`);
    }
  }
  normalizeSidebarDefaults(environment, manifests);
}

/** Values that cannot be used as a set id. */
const RESERVED_SET_IDS = ["off", "inherit"];

/** The most characters of the title of a sidebar set (docs/spec/settings.md#stored-sets-and-links). */
export const SET_TITLE_LIMIT = 40;

/** The sides of a window; each holds at most one fixed window sidebar, whose card id is the side (docs/spec/external-sidebars.md). */
export const WINDOW_SIDES = Object.freeze(["left", "right", "top", "bottom"]);

/** The places of a sidebar link: the general side choices, the plugin window choices and the internal card sides (docs/spec/settings.md#sidebar-choices). */
export const LINK_PLACES = Object.freeze([...WINDOW_SIDES, ...WINDOW_SIDES.map((side) => `window-${side}`), "card-left", "card-right", "card-top", "card-bottom"]);

function validatePluginSidebarDefaults(manifest) {
  const where = `plugin ${manifest.id}`;
  const sidebars = manifest.sidebars;
  if (!isObject(sidebars)) throw new Error(`${where}: sidebars must be an object`);
  only(`${where} sidebars`, sidebars, ["sets", "card", "window"]);
  validateSidebars({ sets: sidebars.sets, links: [] }, where);
  for (const set of sidebars.sets) {
    if (!ID.test(set.id)) throw new Error(`${where}: invalid local set id ${set.id}`);
  }
  const ids = new Set(sidebars.sets.map((set) => set.id));
  for (const [kind, sides] of [["card", ["top", "bottom", "left", "right"]], ["window", WINDOW_SIDES]]) {
    const mapping = sidebars[kind];
    if (mapping === undefined) continue;
    if (kind === "card" && !manifest.surface) throw new Error(`${where}: card defaults require a surface`);
    if (!isObject(mapping)) throw new Error(`${where}: sidebar ${kind} defaults must be an object`);
    only(`${where} sidebar ${kind}`, mapping, sides);
    for (const [side, set] of sortedEntries(mapping)) {
      if (!ids.has(set)) throw new Error(`${where}: ${kind} ${side} names unknown set ${String(set)}`);
    }
  }
}

/**
 * Puts the sidebars of the environment beside the normalized plugin defaults (docs/spec/plugins.md#default-sidebar-sets): the
 * environment entries in their order, then each default set whose id and each default link whose {place, plugin} no environment entry
 * names, in their order.
 */
function besideDefaults(environment, defaults) {
  const linkKey = (link) => JSON.stringify([link?.place, link?.plugin]);
  const setIds = new Set(environment.sets.map((set) => set?.id));
  const linkKeys = new Set(environment.links.map(linkKey));
  return {
    sets: [...environment.sets, ...defaults.sets.filter((set) => !setIds.has(set.id))],
    links: [...environment.links, ...defaults.links.filter((link) => !linkKeys.has(linkKey(link)))],
  };
}

/** Normalizes the plugin defaults and puts the explicit environment lists beside them. */
export function normalizeSidebarDefaults(environment, manifests) {
  const defaults = { sets: [], links: [] };
  for (const manifest of manifests) {
    if (manifest.sidebars === undefined) continue;
    validatePluginSidebarDefaults(manifest);
    for (const set of manifest.sidebars.sets) {
      defaults.sets.push({ ...set, id: `${manifest.id}.${set.id}`, sections: [...set.sections] });
    }
    for (const kind of ["card", "window"]) {
      // default: a layout kind omitted from the declaration has no default link.
      for (const [side, set] of Object.entries(manifest.sidebars[kind] ?? {})) {
        defaults.links.push({ place: `${kind}-${side}`, plugin: manifest.id, set: `${manifest.id}.${set}` });
      }
    }
  }
  validateSidebars(defaults, "plugin defaults");
  checkSidebarReferences(defaults, manifests, "plugin defaults");
  if (environment.sidebars === undefined) return defaults;
  // The environment lists are checked for their form before they are put beside the defaults, with the texts of validateSidebars.
  const declared = environment.sidebars;
  if (!isObject(declared) || !Array.isArray(declared.sets) || !Array.isArray(declared.links)) {
    throw new Error("environment.json: sidebars requires sets and links");
  }
  only("environment.json sidebars", declared, ["sets", "links"]);
  const result = besideDefaults(structuredClone(declared), defaults);
  validateSidebars(result, "environment.json");
  checkSidebarReferences(result, manifests, "environment.json");
  return result;
}

/**
 * Validates the format of the sidebar sets (sets) and links (links). The sidebars of environment.json and the sets and links
 * stored in the settings follow the same rules. Throws an exception that starts with where when they are wrong. When loaded is the set of loaded plugin ids,
 * a link of a plugin that is not loaded is kept without requiring a known set, so that it is used again when that plugin is installed again.
 */
export function validateSidebars(sidebars, where, loaded = null) {
  if (!isObject(sidebars) || !Array.isArray(sidebars.sets) || !Array.isArray(sidebars.links)) {
    throw new Error(`${where}: sidebars requires sets and links`);
  }
  only(`${where} sidebars`, sidebars, ["sets", "links"]);
  const setIds = new Set();
  for (const set of sidebars.sets) {
    if (!isObject(set) || !isText(set.id) || typeof set.title !== "string" || !Array.isArray(set.sections)) {
      throw new Error(`${where}: every set requires id, title, and sections`);
    }
    only(`${where} set ${set.id}`, set, ["id", "title", "sections", "layout"]);
    if (scalarLength(set.title) < 1 || scalarLength(set.title) > SET_TITLE_LIMIT) {
      throw new Error(`${where}: set ${set.id} title must be 1 to ${SET_TITLE_LIMIT} characters`);
    }
    if (set.sections.some((id) => !isText(id))) throw new Error(`${where}: set ${set.id} sections must be section ids`);
    const listed = new Set();
    for (const id of set.sections) {
      if (listed.has(id)) throw new Error(`${where}: set ${set.id} lists section ${id} twice`);
      listed.add(id);
    }
    // A set shows all its sections stacked (list) or one at a time as tabs (tabs).
    if (!["list", "tabs"].includes(set.layout)) throw new Error(`${where}: set ${set.id} layout must be list or tabs`);
    // off of the setting choice and inherit of the per-card choice cannot be used as a set id.
    if (RESERVED_SET_IDS.includes(set.id)) throw new Error(`${where}: set id ${set.id} is reserved`);
    if (setIds.has(set.id)) throw new Error(`${where}: duplicate set ${set.id}`);
    setIds.add(set.id);
  }
  // The meaning of a link is the sidebar choice of docs/spec/settings.md. A side link whose plugin is null is a general choice;
  // the window (window-*) and card (card-*) links of a plugin are independent of each other and require a known set.
  const seen = new Set();
  for (const link of sidebars.links) {
    if (!isObject(link) || !LINK_PLACES.includes(link.place)) {
      throw new Error(`${where}: every link requires a place (${LINK_PLACES.join(", ")}) and a known set`);
    }
    only(`${where} link`, link, ["place", "plugin", "set"]);
    if (link.plugin !== null && !isText(link.plugin)) throw new Error(`${where}: a link plugin is null or a plugin id`);
    const general = WINDOW_SIDES.includes(link.place);
    if (general && link.plugin !== null) throw new Error(`${where}: a general window link requires plugin null`);
    if (!general && link.plugin === null) throw new Error(`${where}: a ${link.place} link names a plugin`);
    const kept = loaded !== null && link.plugin !== null && !loaded.has(link.plugin);
    if (!kept && !setIds.has(link.set)) throw new Error(`${where}: a ${link.place} link requires a known set`);
    // default: a link without plugin is a general sidebar link and is written as general in the overlap check key.
    const key = `${link.place} ${link.plugin ?? "general"}`;
    if (seen.has(key)) throw new Error(`${where}: link ${key} appears twice`);
    seen.add(key);
  }
  return sidebars;
}

/** The plugin id of a section id. A section id is `<plugin id>.<name>`. */
export const sectionPlugin = (id) => id.slice(0, id.indexOf("."));

/**
 * Validates the section ids of the sets and the plugin ids of the links with the loaded manifests. A section that a loaded plugin does not declare, and
 * a card side link of a loaded plugin that has no surface, throw an exception. A link that points to a plugin that is not loaded is kept
 * (docs/spec/plugins.md).
 */
export function checkSidebarReferences(sidebars, manifests, where) {
  const cards = new Set(manifests.filter((m) => m.surface).map((m) => m.id));
  const plugins = new Set(manifests.map((m) => m.id));
  // default: sections is an optional field of plugin.json; a plugin without it has no sections.
  const sections = new Set(manifests.flatMap((m) => (m.sections ?? []).map((s) => s.id)));
  for (const set of sidebars.sets) {
    for (const id of set.sections) {
      if (plugins.has(sectionPlugin(id)) && !sections.has(id)) throw new Error(`${where}: set ${set.id} names unknown section ${id}`);
    }
  }
  for (const link of sidebars.links) {
    if (link.plugin === null || !plugins.has(link.plugin)) continue;
    if (!link.place.startsWith("window-") && !cards.has(link.plugin)) {
      throw new Error(`${where}: link names plugin ${link.plugin} without a surface`);
    }
  }
}

/* ── Exposure ─────────────────────────────────────────────────────────
   The declaration format of the status, command and element entries that the core and plugins expose to
   external clients, and the functions that apply a request to the entries registered in a
   document. The specification is docs/spec/exposure.md. */

/** The keys of the declaration file and the registration kinds. A declaration is written as commands; registration and listing are written as command. */
export const EXPOSE_KINDS = Object.freeze({ status: "status", commands: "command", element: "element" });

/** The codes of request failures. */
export const EXPOSURE_ERRORS = Object.freeze({
  failed: -32000,
  unknownMethod: -32601,
  invalidParams: -32602,
  unknownName: 1001,
  unregistered: 1002,
  gone: 1003,
  unavailable: 1004,
  noResult: 1005,
  inactive: 1006,
  noControl: 1009,
  inert: 1010,
});

/** The refusal of an action on an element that an open dialog makes inert (docs/spec/exposure.md). */
export function inertRefusal(name) {
  return new ExposureError(EXPOSURE_ERRORS.inert, `element ${name} is behind the open dialog and takes no action`);
}

const OWNER = /^(core|host|[a-z][a-z0-9-]*)$/;
const NAME = /^[a-z0-9]+(?:[.-][a-z0-9]+)*$/;
const SCHEMA_TYPES = {
  string: (v) => typeof v === "string",
  number: (v) => typeof v === "number" && Number.isFinite(v),
  integer: (v) => Number.isInteger(v),
  boolean: (v) => typeof v === "boolean",
  object: isObject,
  array: Array.isArray,
  null: (v) => v === null,
};

/**
 * Validates one schema. The allowed keywords are type, properties, required, items, enum, minimum, maximum and secret
 * (docs/spec/exposure.md#entry-fields).
 */
function checkSchema(where, schema) {
  if (!isObject(schema)) throw new Error(`${where}: schema must be an object`);
  only(where, schema, ["type", "properties", "required", "items", "enum", "minimum", "maximum", "secret"]);
  if (schema.secret !== undefined && typeof schema.secret !== "boolean") throw new Error(`${where}: secret must be a boolean`);
  if (schema.type !== undefined) {
    const types = [].concat(schema.type);
    if (types.length === 0 || types.some((type) => typeof type !== "string" || !Object.hasOwn(SCHEMA_TYPES, type))) {
      throw new Error(`${where}: unknown schema type ${JSON.stringify(schema.type)}`);
    }
  }
  if (schema.properties !== undefined) {
    if (!isObject(schema.properties)) throw new Error(`${where}: properties must be an object`);
    for (const [key, value] of sortedEntries(schema.properties)) checkSchema(`${where}.${key}`, value);
  }
  if (schema.required !== undefined && (!Array.isArray(schema.required) || schema.required.length === 0
    || new Set(schema.required).size !== schema.required.length
    || schema.required.some((key) => typeof key !== "string" || !isObject(schema.properties) || !Object.hasOwn(schema.properties, key)))) {
    throw new Error(`${where}: required must be a non-empty list of distinct names of properties`);
  }
  if (schema.items !== undefined) checkSchema(`${where}[]`, schema.items);
  if (schema.enum !== undefined && (!Array.isArray(schema.enum) || schema.enum.length === 0)) {
    throw new Error(`${where}: enum must be a non-empty array`);
  }
  for (const bound of ["minimum", "maximum"]) {
    if (schema[bound] !== undefined && !SCHEMA_TYPES.number(schema[bound])) throw new Error(`${where}: ${bound} must be a number`);
  }
  if (schema.minimum !== undefined && schema.maximum !== undefined && schema.minimum > schema.maximum) {
    throw new Error(`${where}: minimum must not be greater than maximum`);
  }
}

/**
 * Why the parameters of a tab of plugin, whose surface.params is declaration, do not match it, or null when they match: no declaration,
 * the schema check, then the first member in code point order that the properties of the declaration do not name, as the parameters of
 * a command are refused (docs/spec/plugins.md#pluginjson). The workbench and the test host refuse a tab with this text.
 */
export function tabParamsProblem(plugin, declaration, params) {
  if (!declaration) return `plugin ${plugin} declares no tab params`;
  if (!matchesSchema(declaration, params)) return `params do not match ${plugin} surface.params`;
  // default: a declaration without properties names no parameter.
  const declared = declaration.properties ?? {};
  const unknown = Object.keys(params).sort().find((key) => !Object.hasOwn(declared, key));
  return unknown === undefined ? null : `params do not match ${plugin} surface.params: unknown parameter ${unknown}`;
}

/** Checks the parameters of a tab of plugin against declaration and returns a copy, or null for absent parameters. */
export function checkTabParams(plugin, declaration, params) {
  if (params === undefined || params === null) return null;
  const problem = tabParamsProblem(plugin, declaration, params);
  if (problem) throw new Error(problem);
  return structuredClone(params);
}

/**
 * Returns whether the value satisfies the schema. properties checks only the keys that the value has, and an object lacks no key
 * that required names.
 */
export function matchesSchema(schema, value) {
  if (schema.enum !== undefined && !schema.enum.some((item) => sameJson(item, value))) return false;
  if (schema.type !== undefined && ![].concat(schema.type).some((type) => SCHEMA_TYPES[type](value))) return false;
  // The range limits a number only; a value of another kind is not limited by it.
  if (typeof value === "number" && ((schema.minimum !== undefined && value < schema.minimum)
    || (schema.maximum !== undefined && value > schema.maximum))) return false;
  if (schema.required !== undefined && isObject(value) && schema.required.some((key) => !Object.hasOwn(value, key))) return false;
  if (schema.properties !== undefined && isObject(value)) {
    for (const [key, sub] of Object.entries(schema.properties)) {
      if (Object.hasOwn(value, key) && !matchesSchema(sub, value[key])) return false;
    }
  }
  if (schema.items !== undefined && Array.isArray(value)) return value.every((item) => matchesSchema(schema.items, item));
  return true;
}

/**
 * The refusal of the members of the parameters of a command by their names, or null (docs/spec/exposure.md#command-parameters): the first
 * member in code point order that properties of the schema does not name, then the first member of required that the parameters lack.
 * The check is written here and not taken from a JSON Schema library, because the registries of the Go and Rust hosts answer the same
 * texts, which the libraries of the three languages word differently.
 */
function parameterRefusal(name, schema, params) {
  // default: a schema without properties declares no parameter.
  const declared = schema.properties ?? {};
  const unknown = Object.keys(params).sort().find((key) => !Object.hasOwn(declared, key));
  if (unknown !== undefined) return `command ${name}: unknown parameter ${unknown}`;
  // default: a schema without required requires no parameter.
  const missing = (schema.required ?? []).find((key) => !Object.hasOwn(params, key));
  return missing === undefined ? null : `command ${name}: parameter ${missing} is required`;
}

/**
 * Validates one `exposes` declaration. Throws when the format is wrong and returns the received value otherwise.
 *
 *     owner   first part of the name: core, host or a plugin id
 *   status  {name, description, schema, summary?, activity?}
 *     commands {name, description, params, result, inert?}. params is a schema of type object; inert is true or absent, and only core declares it. A command has no time limit: its
 *                     reply or the end of its peer ends it, so a declaration with timeout is refused.
 *   element {name, description, many?}
 *
 * A name is `<owner>.<name>` and consists of lowercase letters, digits, dots and hyphens. A name is declared
 * only once within one kind. The same name can be used in different kinds.
 */
export function validateExposes(owner, exposes) {
  if (typeof owner !== "string" || !OWNER.test(owner)) throw new Error(`exposes: invalid owner ${owner}`);
  const where = `${owner} exposes`;
  if (!isObject(exposes)) throw new Error(`${where}: expected an object`);
  only(where, exposes, Object.keys(EXPOSE_KINDS));
  const seen = new Set();
  const fields = { status: ["schema"], commands: ["params", "result"], element: [] };
  for (const [key, entries] of sortedEntries(exposes)) {
    if (!Array.isArray(entries)) throw new Error(`${where}: ${key} must be an array`);
    for (const entry of entries) {
      if (!isObject(entry)) throw new Error(`${where}: ${key} entry must be an object`);
      const { name } = entry;
      if (typeof name !== "string" || !name.startsWith(`${owner}.`) || !NAME.test(name)) {
        throw new Error(`${where}: name ${name} must be ${owner}.<name> with lowercase letters, digits, dots, and hyphens`);
      }
      if (seen.has(`${key} ${name}`)) throw new Error(`${where}: duplicate ${key} ${name}`);
      seen.add(`${key} ${name}`);
      const at = `${where} ${name}`;
      // A command ends by its reply or by the end of its peer (docs/spec/exposure.md, command timeout), so the former member is
      // refused by its own name.
      if (key === "commands" && Object.hasOwn(entry, "timeout")) throw new Error(`${at}: timeout is not a member of a command declaration`);
      // Only a core command declares inert, because a plugin command acts on its own surfaces (docs/spec/exposure.md#entry-fields).
      only(at, entry, ["name", "description", ...fields[key], ...(key === "element" ? ["many"] : []), ...(key === "status" ? ["summary", "activity"] : []),
        ...(key === "commands" && owner === "core" ? ["inert"] : [])]);
      if (!isText(entry.description)) throw new Error(`${at}: description is required`);
      for (const field of fields[key]) {
        if (entry[field] === undefined) throw new Error(`${at}: ${field} is required`);
        checkSchema(`${at} ${field}`, entry[field]);
      }
      if (key === "commands" && entry.params.type !== "object") throw new Error(`${at}: params must be an object schema`);
      if (entry.many !== undefined && typeof entry.many !== "boolean") throw new Error(`${at}: many must be a boolean`);
      // A status with summary true is a tab summary (docs/spec/exposure.md#entry-fields).
      if (entry.summary !== undefined && typeof entry.summary !== "boolean") throw new Error(`${at}: summary must be a boolean`);
      // A status with activity true reports the activity of its surface as its value (docs/spec/activity.md#declaration).
      if (entry.activity !== undefined && entry.activity !== true) throw new Error(`${at}: activity must be true`);
      // A command with inert true is refused while the window shows a dialog or a modal (docs/spec/plugins.md#dialogs).
      if (entry.inert !== undefined && entry.inert !== true) throw new Error(`${at}: inert must be true`);
    }
  }
  return exposes;
}

/** The activities from the highest to the lowest (docs/spec/activity.md#activities). */
export const ACTIVITIES = Object.freeze(["attention", "running", "failed", "idle"]);

/**
 * Validates the diagnostics.json of a plugin together with the manifest. It is `{module, exposes}`; module is the
 * JavaScript path inside the plugin and exposes has the same format as exposes of plugin.json. Only a plugin with a view, that is a surface,
 * sections, a service or tab overlays, can have it, because a view page reads it from its start values, and a name is declared in only one of
 * plugin.json and diagnostics.json.
 */
export function validateDiagnostics(manifest, diagnostics) {
  const where = `plugin ${manifest.id} ${DIAGNOSTICS}`;
  if (manifest.surface === undefined && manifest.sections === undefined && manifest.service === undefined && manifest.tabOverlays === undefined) {
    throw new Error(`${where}: diagnostics require a surface, sections, a service or tab overlays`);
  }
  if (!isObject(diagnostics)) throw new Error(`${where}: expected an object`);
  only(where, diagnostics, ["module", "exposes"]);
  const { module } = diagnostics;
  if (!isText(module) || module.startsWith("/") || module.split("/").includes("..") || !module.endsWith(".js")) {
    throw new Error(`${where}: module must be a JavaScript path inside the package`);
  }
  validateExposes(manifest.id, diagnostics.exposes);
  // default: exposes is an optional field of plugin.json; a plugin without it exposes only the diagnostics entries.
  mergeExposes(manifest.exposes ?? {}, diagnostics.exposes);
  return diagnostics;
}

/** Merges two exposes declarations. Throws when the same name of the same kind is in both. */
export function mergeExposes(first, second) {
  declarationMap(second, declarationMap(first));
  return Object.fromEntries(Object.keys(EXPOSE_KINDS)
    .filter((key) => first[key] !== undefined || second[key] !== undefined)
    // default: each list of an exposure bundle is an optional field; a missing list is empty.
    .map((key) => [key, [...(first[key] ?? []), ...(second[key] ?? [])]]));
}

/**
 * Checks the form of /installed-plugins.json that the host provides. It returns { plugins } with the plugin list, or { error }
 * with the error text when the host cannot read the installation state and the document is { error }; a document of another
 * form throws.
 */
function installedDocument(document) {
  if (!isObject(document)) throw new Error(`${INSTALLED_PLUGINS}: expected an object`);
  if (document.error !== undefined) {
    if (!isText(document.error)) throw new Error(`${INSTALLED_PLUGINS}: error must be text`);
    return { error: `installed plugins: ${document.error}` };
  }
  only(INSTALLED_PLUGINS, document, ["plugins"]);
  if (!Array.isArray(document.plugins)) throw new Error(`${INSTALLED_PLUGINS}: plugins must be an array`);
  return { plugins: document.plugins };
}

/**
 * Checks one entry of /installed-plugins.json: { id, package, version, manifest, sidecars?, diagnostics? }; diagnostics comes only
 * from a diagnostic build. The error names the plugin.
 */
function checkInstalledPlugin(plugin) {
  if (!isObject(plugin)) throw new Error(`${INSTALLED_PLUGINS}: every plugin must be an object`);
  only(`${INSTALLED_PLUGINS} plugin ${plugin.id}`, plugin, ["id", "package", "version", "folder", "manifest", "sidecars", "diagnostics"]);
  if (!isText(plugin.id) || !ID.test(plugin.id)) throw new Error(`${INSTALLED_PLUGINS}: plugin id ${plugin.id} is invalid`);
  if (!isText(plugin.package) || !PACKAGE.test(plugin.package)) {
    throw new Error(`${INSTALLED_PLUGINS}: plugin ${plugin.id} package must be a package.json name`);
  }
  if (!isText(plugin.version)) throw new Error(`${INSTALLED_PLUGINS}: plugin ${plugin.id} version is required`);
  // The host writes the folder with the path interface of its system (docs/spec/hosts.md#absolute-paths).
  if (!isAbsolutePath(plugin.folder)) throw new Error(`${INSTALLED_PLUGINS}: plugin ${plugin.id} folder must be an absolute path`);
  if (plugin.manifest === undefined) throw new Error(`${INSTALLED_PLUGINS}: plugin ${plugin.id} manifest is required`);
  if (!isObject(plugin.manifest) || plugin.manifest.id !== plugin.id) {
    throw new Error(`${INSTALLED_PLUGINS}: plugin ${plugin.id} has a plugin.json with id ${plugin.manifest?.id}`);
  }
  try {
    validateManifest(plugin.manifest);
  } catch (error) {
    // States which installed plugin the rejected manifest belongs to. That file is plugins/<id>/<version>/plugin.json.
    throw new Error(`installed plugin ${plugin.id} ${plugin.version} (${plugin.package}): ${error.message}`);
  }
  // default: sidecars is an optional field of the installed plugin; without it the plugin has no sidecar facts.
  if (plugin.sidecars !== undefined) {
    // default: dependencies is an optional field of plugin.json; without it the plugin has no sidecar whose facts are checked.
    checkSidecarFacts(`${INSTALLED_PLUGINS}: plugin ${plugin.id}`, plugin.sidecars, plugin.manifest.dependencies ?? {});
  }
  if (plugin.diagnostics !== undefined && !isObject(plugin.diagnostics)) {
    throw new Error(`${INSTALLED_PLUGINS}: plugin ${plugin.id} diagnostics must be an object`);
  }
}

/** Throws when two plugins of the list have the same id or the same package. */
function checkUniquePlugins(plugins) {
  const ids = new Set();
  const packages = new Set();
  for (const plugin of plugins) {
    if (ids.has(plugin.id)) throw new Error(`${INSTALLED_PLUGINS}: plugin ${plugin.id} appears twice`);
    if (packages.has(plugin.package)) throw new Error(`${INSTALLED_PLUGINS}: package ${plugin.package} appears twice`);
    ids.add(plugin.id);
    packages.add(plugin.package);
  }
}

/**
 * Validates /installed-plugins.json and returns the plugin list. It throws at the first plugin that it refuses, and with the error
 * text of an { error } document.
 */
export function validateInstalledPlugins(document) {
  const { plugins, error } = installedDocument(document);
  if (error !== undefined) throw new Error(error);
  for (const plugin of plugins) checkInstalledPlugin(plugin);
  checkUniquePlugins(plugins);
  return plugins;
}

/**
 * Accepts the plugins of /installed-plugins.json one by one and returns { plugins, errors }: a plugin whose entry or manifest is refused is
 * left out and its error is returned as { plugin, text }, with plugin its id when it is text and null otherwise, so the page registers the
 * other plugins and shows each refusal as a notice of its plugin (docs/spec/installation.md#serving-installed-plugins). An { error } document
 * accepts no plugin and returns its error; a document of another form throws.
 */
export function acceptInstalledPlugins(document) {
  const { plugins, error } = installedDocument(document);
  if (error !== undefined) return { plugins: [], errors: [{ plugin: null, text: error }] };
  const accepted = [];
  const errors = [];
  for (const plugin of plugins) {
    try {
      checkInstalledPlugin(plugin);
      accepted.push(plugin);
    } catch (refusal) {
      // The caller shows the error of the plugin that is left out.
      errors.push({ plugin: isText(plugin?.id) ? plugin.id : null, text: refusal.message });
    }
  }
  checkUniquePlugins(accepted);
  return { plugins: accepted, errors };
}

/** Validates one core declaration file (exposure.json). The owner of a name is core. */
export function validateExposureFile(file) {
  if (!isObject(file)) throw new Error(`${EXPOSURE}: expected an object`);
  only(EXPOSURE, file, ["exposes"]);
  validateExposes("core", file.exposes);
  return file;
}

/** The entry kinds that the request methods handle. */
export const METHOD_KINDS = Object.freeze({
  "status.get": "status", "status.watch": "status", "status.unwatch": "status",
  "command.run": "command", "element.rect": "element", "element.act": "element",
});

/** The key of a declaration Map: the pair of kind and name. */
export const declarationKey = (kind, name) => `${kind} ${name}`;

/**
 * Converts declarations into a Map that finds {kind, declaration} by declarationKey(kind, name).
 * Throws when the key already exists.
 */
export function declarationMap(exposes, into = new Map()) {
  for (const [key, kind] of Object.entries(EXPOSE_KINDS)) {
    // default: each list of an exposure bundle is an optional field; a missing list is empty.
    for (const declaration of exposes[key] ?? []) {
      const at = declarationKey(kind, declaration.name);
      if (into.has(at)) throw new Error(`${kind} ${declaration.name} is declared twice`);
      into.set(at, { kind, declaration });
    }
  }
  return into;
}

/** Returns the package.json name of the module that holds a staged document path, or null for another path. */
export function pagePackage(pathname) {
  const parts = pathname.split("/").filter(Boolean);
  if (parts[0] !== "modules") return null;
  const name = parts[1]?.startsWith("@") ? parts.slice(1, 3).join("/") : parts[1];
  return name && PACKAGE.test(name) ? name : null;
}

/**
 * Returns the plugin of a page location, or null for a page that is not a plugin page. A `soksak://<host>` page belongs to the
 * plugin whose id is its host, and its manifest is on its own origin. A staged page of the main origin belongs to the package
 * named by its module path. A soksak host that is not a plugin id, or `core`, throws.
 */
export function pagePlugin(location) {
  if (location.protocol === "soksak:") {
    // core is the reserved host of the core root, so it names no plugin.
    if (!ID.test(location.host) || location.host === "core") {
      throw new Error(`${location.href}: host ${location.host} is not a plugin id`);
    }
    return { host: location.host, manifest: `/${MANIFEST}` };
  }
  const name = pagePackage(location.pathname);
  return name ? { package: name, manifest: `/${modulePath(name, MANIFEST)}` } : null;
}

/**
 * Returns the plugin id of a page location and its validated plugin.json, or null for a page that is not a plugin page.
 * `read(path)` returns the parsed JSON of a path on the origin of the page. A soksak page takes the id of its host, which its
 * plugin.json must carry. A staged page takes the id of the installed plugin whose package is its module name
 * (`installed-plugins.json`); a missing entry throws.
 */
export async function pageIdentity(location, read) {
  const page = pagePlugin(location);
  if (!page) return null;
  const manifest = validateManifest(await read(page.manifest));
  if (page.host !== undefined) {
    if (manifest.id !== page.host) throw new Error(`plugin.json id ${manifest.id} differs from the page plugin ${page.host}`);
    return { id: page.host, manifest };
  }
  // The entry of this page's plugin is found among the accepted plugins, so a plugin that another installed plugin cannot be
  // accepted beside still starts; when this plugin is refused, the error names the refusals.
  const { plugins, errors } = acceptInstalledPlugins(await read(`/${INSTALLED_PLUGINS}`));
  const entry = plugins.find((plugin) => plugin.package === page.package);
  if (!entry) throw new Error([`${page.package}: no installed plugin has this package in ${INSTALLED_PLUGINS}`, ...errors.map(({ text }) => text)].join("; "));
  if (manifest.id !== entry.id) throw new Error(`plugin.json id ${manifest.id} differs from the installed plugin ${entry.id}`);
  return { id: entry.id, manifest };
}

/** A request failure that has a code. The caller answers with {error: {code, message}}. */
export class ExposureError extends Error {
  constructor(code, message) {
    super(message);
    this.code = code;
  }
}

/** The rectangle of an element, in CSS pixels relative to the viewport of the document that the element belongs to, and its ARIA role. */
export function elementRect(element) {
  const r = element.getBoundingClientRect();
  return { x: r.left, y: r.top, width: r.width, height: r.height, zoom: effectiveZoom(element), role: roleOf(element) };
}

/**
 * The effective CSS zoom of the element: the product of the computed zoom of the element and of each ancestor of the flat tree
 * (a slotted element continues at its slot, a shadow root at its host). Every engine computes the zoom of each element, while
 * currentCSSZoom is absent from WebKit before 7624, so the product is read the same way on each supported engine.
 */
function effectiveZoom(element) {
  const view = element.ownerDocument.defaultView;
  let zoom = 1;
  // default: each step takes the next flat-tree parent: the slot of a slotted element, else the parent element, else the host
  // of a shadow root; the document element has none of them, so null ends the walk at the root of the flat tree.
  for (let node = element; node; node = node.assignedSlot ?? node.parentElement ?? node.getRootNode().host ?? null) {
    const computed = view.getComputedStyle(node).zoom;
    const value = Number(computed);
    if (!Number.isFinite(value) || value <= 0) throw new Error(`computed zoom ${computed} is not a positive number`);
    zoom *= value;
  }
  return zoom;
}

const KEYBOARD = /^key/;
const POINTER = /^pointer/;
const MOUSE = /^(mouse|click$|dblclick$|contextmenu$)/;

/**
 * Sends a synthetic DOM event to an element. The page receives an event whose isTrusted is false.
 *
 *   click     element.click()
 *     input     sets value and sends input and change
 *     dispatch  event = {type, ...init}. Creates a KeyboardEvent, PointerEvent,
 *                         MouseEvent or Event according to type. The default of bubbles is true
 */
export function actOn(element, { action, value, event }) {
  const view = element.ownerDocument.defaultView;
  if (action === "click") {
    element.click();
    return null;
  }
  if (action === "input") {
    if (typeof value !== "string") throw new ExposureError(EXPOSURE_ERRORS.invalidParams, "input requires a string value");
    element.value = value;
    element.dispatchEvent(new view.Event("input", { bubbles: true }));
    element.dispatchEvent(new view.Event("change", { bubbles: true }));
    return null;
  }
  if (action === "dispatch") {
    if (!isObject(event) || !isText(event.type)) {
      throw new ExposureError(EXPOSURE_ERRORS.invalidParams, "dispatch requires event.type");
    }
    const { type, ...init } = event;
    const Kind = KEYBOARD.test(type) ? view.KeyboardEvent
      : POINTER.test(type) ? view.PointerEvent
        : MOUSE.test(type) ? view.MouseEvent : view.Event;
    element.dispatchEvent(new Kind(type, { bubbles: true, cancelable: true, ...init }));
    return null;
  }
  throw new ExposureError(EXPOSURE_ERRORS.invalidParams, `unknown action ${action}`);
}

/**
 * The entries registered in one document. A name that the declarations (the result of declarationMap) do not contain cannot be registered.
 *
 * A status watch is an event subscription: status.watch sends the current value through changed(name, value, version) of the
 * request, and each later different value is sent with the next version until status.unwatch. A repeated status.watch sends the
 * current value again with its version, so a new subscriber of the same watch receives it (docs/spec/exposure.md#relay).
 *
 * dialogRefusal returns the refusal of a run of a command whose declaration carries inert while the window shows a dialog or a modal,
 * or null; the registry refuses such a run with it after the checks of the request and before the handler (docs/spec/plugins.md#dialogs).
 */
/** The most characters of the text of an element item of a window snapshot, Unicode scalar values (docs/spec/exposure.md#window-snapshot). */
export const ELEMENT_TEXT_LIMIT = 120;

/**
 * The text of an element item of a window snapshot: text with each run of white space joined into one space and cut to its first
 * ELEMENT_TEXT_LIMIT characters; the string iterator steps over code points, so a cut never splits a character.
 */
export function itemText(text) {
  let cut = "";
  let taken = 0;
  for (const character of text.replace(/\s+/g, " ")) {
    if (taken === ELEMENT_TEXT_LIMIT) break;
    cut += character;
    taken += 1;
  }
  return cut;
}

export function exposureEntries(declared, { place = () => null, inert = () => false, dialogRefusal = () => null } = {}) {
  // The owner of the document may know a place of an element that the document does not lay out; it answers null for any other element.
  const rectOf = (element) => {
    const placed = place(element);
    return placed ? { ...elementRect(element), ...placed } : elementRect(element);
  };
  const elementAnswer = (method, name, element, params) => {
    if (method === "element.rect") return rectOf(element);
    if (inert(element)) throw inertRefusal(name);
    return actOn(element, params);
  };
  const statuses = new Map();
  const commands = new Map();
  const elementEntries = new Map();
  // The resolver of each element entry that accepts an address (docs/spec/exposure.md, requests): resolve(address, elements) returns the element.
  const resolvers = new Map();
  const tables = { status: statuses, command: commands, element: elementEntries };

  const declaration = (kind, name) => {
    const found = declared.get(declarationKey(kind, name));
    if (!found) throw new Error(`${kind} ${name} is not declared`);
    return found.declaration;
  };

  /**
   * One element of an element entry in a window snapshot: its role and rectangle as element.rect gives them, its text with runs of white
   * space joined into one space and cut to its first 120 Unicode scalar values, so a cut never splits a character, and the command and
   * the params that it runs, its font size, font weight and corner radius as the computed style gives them, or null. An element that the document does not draw, one with an empty box, of hidden visibility or under
   * the hidden attribute, has no item and answers null.
   */
  const snapshotItem = (name, element, index, withInert) => {
    const { x, y, width, height, role } = rectOf(element);
    const view = element.ownerDocument.defaultView;
    const style = view.getComputedStyle(element);
    if (width <= 0 || height <= 0 || style.visibility === "hidden" || element.closest("[hidden]") !== null) return null;
    const paramsText = element.getAttribute("data-params");
    let params = null;
    if (paramsText !== null) {
      try {
        params = JSON.parse(paramsText);
      } catch (error) {
        throw new Error(`element ${name} index ${index} has data-params that is not JSON: ${error.message}`);
      }
    }
    return {
      index, role, text: itemText(element.textContent), rect: { x, y, width, height },
      disabled: element.matches(":disabled"),
      fontSize: parseFloat(style.fontSize), fontWeight: Number(style.fontWeight),
      radius: ["borderTopLeftRadius", "borderTopRightRadius", "borderBottomRightRadius", "borderBottomLeftRadius"].map((corner) => parseFloat(style[corner])),
      ...(withInert ? { inert: inert(element) } : {}),
      command: element.getAttribute("data-command"), params,
      ...statesOf(element, role),
    };
  };

  /**
   * The states of an element that its item carries: level, the rank of a heading from the tag h1 to h6 or aria-level, checked from
   * aria-checked and expanded from aria-expanded. A state that the element does not state is left out (docs/spec/exposure.md#window-snapshot).
   */
  const statesOf = (element, role) => {
    const states = {};
    if (role === "heading") {
      // default: a heading without aria-level takes its level from its h1 to h6 tag.
      const level = Number(element.getAttribute("aria-level") ?? /^h([1-6])$/i.exec(element.tagName)?.[1]);
      if (Number.isInteger(level) && level > 0) states.level = level;
    }
    for (const [key, attribute] of [["checked", "aria-checked"], ["expanded", "aria-expanded"]]) {
      const value = element.getAttribute(attribute);
      if (value === "true" || value === "false") states[key] = value === "true";
    }
    return states;
  };

  // default: an unregistered element name has no element, and the caller reports that case as an unregistered error.
  const elements = (name) => (elementEntries.get(name) ?? []).flatMap((provide) => provide()).filter((el) => el.isConnected !== false);

  // A status value is JSON, and null is its no-value (docs/spec/declared-ui.md). undefined is not a JSON value, so it is refused, and
  // a promise, which JSON writes as {}, is refused, because a read that answers later delivers the value that it resolves.
  function jsonStatusValue(name, value) {
    if (value === undefined) throw new ExposureError(EXPOSURE_ERRORS.failed, `status ${name} value is undefined; a status value is JSON, and null is its no-value`);
    if (typeof value?.then === "function") {
      throw new ExposureError(EXPOSURE_ERRORS.failed, `status ${name} value is a promise; a status value is JSON, and a read that answers later delivers the value it resolves`);
    }
    return value;
  }

  function status(name) {
    const entry = statuses.get(name);
    if (!entry) throw new ExposureError(EXPOSURE_ERRORS.unregistered, `status ${name} is not registered`);
    return entry;
  }

  function stop(entry) {
    entry.watching = false;
    entry.changed = null;
    entry.first = null;
    // The next watch sends the value it reads, also when that value equals the last value of this watch.
    entry.text = undefined;
    const stopper = entry.stop;
    entry.stop = null;
    if (typeof stopper === "function") stopper();
  }

  function update(entry, value) {
    if (!entry.watching) return;
    const text = JSON.stringify(jsonStatusValue(entry.name, value));
    if (text === entry.text) return;
    entry.text = text;
    entry.value = value;
    entry.version++;
    entry.changed(entry.name, entry.value, entry.version);
  }

  /**
   * The group of the entries registered in this document for exposure.snapshot (docs/spec/exposure.md#window-snapshot): each
   * registered status with its value or the error of its read, each registered command and each element entry with its items, in
   * declaration order and each in the declaration format. The statuses are read and the elements listed in the turn of the call.
   * With withInert, each item tells whether it is behind the open dialog; a surface document leaves it to the main page.
   */
  function snapshot({ withInert = false } = {}) {
    const entries = [...declared.values()];
    const reads = entries.filter(({ kind, declaration }) => kind === "status" && statuses.has(declaration.name)).map(({ declaration }) => {
      let read;
      try {
        // A status that reads the surface of its request has no value without one, as a status.get without a surface.
        if (statuses.get(declaration.name).surface) throw new Error(`status.get for ${declaration.name} requires a surface`);
        read = Promise.resolve(statuses.get(declaration.name).read()).then((value) => ({ ...declaration, value: jsonStatusValue(declaration.name, value) }));
      } catch (error) {
        read = Promise.reject(error);
      }
      // default: a thrown value that is not an Error is written as its own text.
      return read.catch((error) => ({ ...declaration, error: String(error?.message ?? error) }));
    });
    const commandList = entries.filter(({ kind, declaration }) => kind === "command" && commands.has(declaration.name))
      .map(({ declaration }) => ({ ...declaration }));
    const elementList = entries.filter(({ kind, declaration }) => kind === "element" && elements(declaration.name).length > 0)
      .map(({ declaration }) => ({ ...declaration,
        items: elements(declaration.name).map((element, index) => snapshotItem(declaration.name, element, index, withInert))
          .filter((item) => item !== null) }));
    return Promise.all(reads).then((status) => ({ status, commands: commandList, element: elementList }));
  }

  return {
    declared,

    /**
     * Follows one status registered in this document from inside the document. fn(value) is called with the current value and with each
     * later changed value. Throws when the name is not registered. Returns the function that stops following.
     */
    follow(name, fn, surface) {
      const entry = status(name);
      // A status that reads the surface of its request is refused without one before it subscribes, so no subscription stays.
      if (entry.surface && surface === undefined) throw new Error(`status.watch for ${name} requires a surface`);
      let active = true;
      let text;
      const deliver = (value) => {
        const next = JSON.stringify(jsonStatusValue(name, value));
        if (!active || next === text) return;
        text = next;
        fn(value);
      };
      const stopper = entry.subscribe(deliver, surface);
      let first;
      try {
        first = entry.read(surface);
      } catch (error) {
        // A first read that throws refuses the follow, so its subscription ends with it.
        active = false;
        if (typeof stopper === "function") stopper();
        throw error;
      }
      Promise.resolve(first).then(deliver);
      return () => {
        active = false;
        if (typeof stopper === "function") stopper();
      };
    },

    /** Whether the name is registered in this document. An element name is registered when an element is connected. */
    registered(kind, name) {
      return kind === "element" ? elements(name).length > 0 : tables[kind].has(name);
    },

    /**
     * Registers the status name with read(surface) and subscribe(fn, surface). With surface set, the status reads the surface of its
     * request, so a read, a watch and a follow without a surface are refused (docs/spec/exposure.md, the surface member of a request).
     */
    status(name, read, subscribe, { surface = false } = {}) {
      declaration("status", name);
      if (statuses.has(name)) throw new Error(`status ${name} is already registered`);
      if (typeof read !== "function" || typeof subscribe !== "function") {
        throw new Error(`status ${name} requires read and subscribe functions`);
      }
      statuses.set(name, { name, read, subscribe, surface, watching: false, stop: null, changed: null, first: null, text: undefined, value: null, version: 0 });
    },

    command(name, run) {
      declaration("command", name);
      if (commands.has(name)) throw new Error(`command ${name} is already registered`);
      if (typeof run !== "function") throw new Error(`command ${name} requires a function`);
      commands.set(name, run);
    },

    /** provide is a function that returns an array of elements. Unless many is set, it registers only once. */
    element(name, provide, resolve) {
      const { many } = declaration("element", name);
      if (!many && elementEntries.has(name)) throw new Error(`element ${name} is already registered`);
      if (resolve !== undefined) {
        if (typeof resolve !== "function") throw new Error(`element ${name} resolver must be a function`);
        if (resolvers.has(name)) throw new Error(`element ${name} resolver is already registered`);
        resolvers.set(name, resolve);
      }
      // default: for the first registration of this name, there is no earlier provider.
      elementEntries.set(name, [...(elementEntries.get(name) ?? []), provide]);
    },

    /** Releases every registration of this document. It also ends the watches. */
    clear() {
      for (const entry of statuses.values()) stop(entry);
      statuses.clear();
      commands.clear();
      elementEntries.clear();
    },

    snapshot,

    /**
     * Handles one request and returns the result. Throws ExposureError when it fails.
     * changed(name, value) is called when the value of a watched status changes.
     */
    async answer(method, params, changed = () => {}) {
      // The part of this document in a window snapshot; the main page adds the place of the document and inert.
      if (method === "exposure.snapshot") return snapshot();
      const kind = METHOD_KINDS[method];
      if (!kind) throw new ExposureError(EXPOSURE_ERRORS.unknownMethod, `unknown method ${method}`);
      if (!isObject(params) || typeof params.name !== "string") {
        throw new ExposureError(EXPOSURE_ERRORS.invalidParams, `${method} requires name`);
      }
      const { name } = params;
      const found = declared.get(declarationKey(kind, name));
      if (!found) throw new ExposureError(EXPOSURE_ERRORS.unknownName, `unknown ${kind} ${name}`);
      // The read receives the surface of the request when it names one, so a status of a tab reads the state of that tab
      // (docs/spec/exposure.md, the surface member of a request).
      if ((method === "status.get" || method === "status.watch") && status(name).surface && params.surface === undefined) {
        throw new ExposureError(EXPOSURE_ERRORS.invalidParams, `${method} for ${name} requires a surface`);
      }
      if (method === "status.get") return jsonStatusValue(name, await status(name).read(params.surface));
      if (method === "status.watch") {
        const entry = status(name);
        entry.changed = changed;
        if (entry.watching) {
          // A watch while the first read runs answers when that read ends, with its outcome; the read sends the value with the
          // changed of the latest watch (docs/spec/exposure.md#relay).
          if (entry.first) {
            await entry.first;
            return null;
          }
          changed(name, entry.value, entry.version);
          return null;
        }
        entry.watching = true;
        const listen = (value) => update(entry, value);
        entry.stop = entry.subscribe(listen, params.surface);
        const read = () => entry.read(params.surface);
        const first = Promise.resolve().then(read).then(listen);
        entry.first = first;
        try {
          await first;
        } catch (error) {
          // A failed first read ends the watch in the turn of the failure, so the next watch reads again and sends its value.
          if (entry.first === first) stop(entry);
          throw error;
        }
        if (entry.first === first) entry.first = null;
        return null;
      }
      if (method === "status.unwatch") {
        const entry = statuses.get(name);
        if (entry) stop(entry);
        return null;
      }
      if (method === "command.run") {
        const run = commands.get(name);
        if (!run) throw new ExposureError(EXPOSURE_ERRORS.unregistered, `command ${name} is not registered`);
        // command.run always carries params (docs/spec/exposure.md).
        if (!isObject(params.params)) {
          throw new ExposureError(EXPOSURE_ERRORS.invalidParams, `command.run for ${name} requires params`);
        }
        const input = params.params;
        const named = parameterRefusal(name, found.declaration.params, input);
        if (named) throw new ExposureError(EXPOSURE_ERRORS.invalidParams, named);
        if (!matchesSchema(found.declaration.params, input)) {
          throw new ExposureError(EXPOSURE_ERRORS.invalidParams, `invalid params for ${name}`);
        }
        // The cids of the cause of the request reach the handler as the member cids of its context, and none is dropped: an invalid
        // list is refused here, also for a handler that ignores them (docs/spec/exposure.md, requests).
        let cids;
        try {
          cids = causeCids(params.cids);
        } catch (error) {
          throw new ExposureError(EXPOSURE_ERRORS.invalidParams, `${method} for ${name}: ${error.message}`);
        }
        // Core sets the caller of every run from the channel of the request, and a run without one is refused before its handler
        // (docs/spec/exposure.md#the-caller-of-a-command).
        if (!isCommandCaller(params.caller)) throw new ExposureError(EXPOSURE_ERRORS.invalidParams, `command.run for ${name} requires a caller`);
        // A command whose effect lands on the workbench behind an open dialog is refused before its handler (docs/spec/plugins.md#dialogs).
        const refusal = found.declaration.inert === true ? dialogRefusal() : null;
        if (refusal !== null) throw new ExposureError(EXPOSURE_ERRORS.failed, refusal);
        const result = await run(input, { cids, ...(params.surface === undefined ? {} : { surface: params.surface }), caller: params.caller });
        // A command that declares no result (result type null) answers null when it returns nothing. Any other command
        // returns a JSON value, so undefined is refused.
        if (result === undefined && found.declaration.result?.type === "null") return null;
        if (result === undefined) throw new ExposureError(EXPOSURE_ERRORS.failed, `command ${name} result is undefined; a result is a JSON value or null`);
        return result;
      }
      if (params.address !== undefined) {
        if (params.index !== undefined) throw new ExposureError(EXPOSURE_ERRORS.invalidParams, "a request gives index or address, not both");
        const resolve = resolvers.get(name);
        if (!resolve) throw new ExposureError(EXPOSURE_ERRORS.invalidParams, `element ${name} takes no address`);
        const element = resolve(params.address, elements(name));
        if (!element) throw new ExposureError(EXPOSURE_ERRORS.noControl, `element ${name} has no element at the address`);
        return elementAnswer(method, name, element, params);
      }
      const list = elements(name);
      if (list.length === 0) throw new ExposureError(EXPOSURE_ERRORS.unregistered, `element ${name} has no element`);
      if (!found.declaration.many && list.length > 1) {
        throw new ExposureError(EXPOSURE_ERRORS.unregistered, `element ${name} has ${list.length} elements`);
      }
      // An absent index is the first element. A present index of another type, including null, is refused by the check below.
      const index = params.index === undefined ? 0 : params.index;
      if (!Number.isInteger(index) || index < 0) throw new ExposureError(EXPOSURE_ERRORS.invalidParams, "index must be a non-negative integer");
      const element = list[index];
      if (!element) throw new ExposureError(EXPOSURE_ERRORS.unregistered, `element ${name} has no element at index ${index}`);
      return elementAnswer(method, name, element, params);
    },
  };
}

/** Converts the result of a request into the answer format {result} or {error: {code, message}} of the relay. */
export async function replyPayload(work) {
  try {
    const result = await work();
    if (result === undefined) throw new ExposureError(EXPOSURE_ERRORS.failed, "a request returned undefined; a result is a JSON value or null");
    return { result };
  } catch (error) {
    // A general exception thrown by a registered function is a failure of execution, not of the request format.
    const code = error instanceof ExposureError ? error.code : EXPOSURE_ERRORS.failed;
    // default: the thrown value may not be an Error, so without message the value itself is written.
    return { error: { code, message: String(error?.message ?? error) } };
  }
}

/**
 * Sets the theme {scheme, tokens} on the root element of a document. A surface page, a modal page and a view are separate documents
 * and do not inherit the stylesheet of the main page, so each sets the theme that the host sent on its own root.
 */
export function applyTheme(root, theme) {
  // The theme is the generated viewTheme of docs/spec/components/frames.json (F1987-71.48).
  viewThemeApply(root, theme);
}

/**
 * Exposure registration of a surface page.
 *
 * port is page.exposure of the runtime and load is a function that returns a declaration bundle in the manifest format or a declaration Map.
 * port.caller is the caller of the commands that a press on a bound element of the document runs; without it, the document is a view
 * document whose start values name its surface.
 * The declarations are read once at the first registration. Registration happens after the declarations are read,
 * and the returned promise is rejected when the name is not declared. A request that the main page forwards is
 * answered with the entries registered in this document.
 *
 * A watch is an event subscription: after a forwarded status.watch, this document sends the current value and each later different
 * value with its version through port.changed(name, value, version) until the forwarded status.unwatch.
 *
 * A service registers a status on a spec surface of its plugin with status(name, read, subscribe, {surface}), which registers through
 * port.register("status", name, {surface}) once per surface. A forwarded request that carries `served` is answered from the
 * registrations of that surface, and each value of its watch goes through port.changed(name, value, version, served)
 * (docs/spec/plugin-ui.md#elements-and-statuses-of-a-spec-surface).
 */
export function createExpose(port, load) {
  // A reply that the host refuses is reported through port.report, so a port without it would leave that failure nowhere.
  if (typeof port?.report !== "function") throw new TypeError("createExpose requires the port report function");
  // The values of a watched status leave this document only through port.changed.
  if (typeof port.changed !== "function") throw new TypeError("createExpose requires the port changed function");
  // A press on a bound element of this document runs its command for the caller of the document (docs/spec/exposure.md#the-caller-of-a-command):
  // the caller that the port names, which a document without its own start values has, such as a module surface of the main page or a
  // modal document that core presents, or else the surface of the start values of the view document. A document with neither refuses
  // the press, and only the press: its statuses and its forwarded requests need no caller.
  if (port.caller !== undefined && !isCommandCaller(port.caller)) throw new TypeError("createExpose port caller is not a command caller");
  const pressCaller = () => {
    if (port.caller !== undefined) return port.caller;
    const ownSurface = globalThis.window?.sokSurface?.surface;
    if (typeof ownSurface === "string" && ownSurface !== "") return Object.freeze({ kind: "surface", surface: ownSurface });
    throw new TypeError("a press needs the port caller or the start values of a surface document");
  };
  // A failure that port.report cannot carry is given with both texts to reportError, which dispatches the error event of the page
  // that the page error path records.
  const reportFailure = async (text) => {
    try {
      await port.report(text);
    } catch (failure) {
      // default: a rejection that is not an Error carries its value as the failure text.
      globalThis.reportError(new Error(`${text}; report failed: ${String(failure?.message ?? failure)}`));
    }
  };
  // A change that the port refuses is reported; the next change still carries a newer version.
  const changedOn = (name, value, version, surface) => {
    Promise.resolve().then(() => port.changed(name, value, version, surface)).catch((error) =>
      // default: a rejection that is not an Error carries its value as the diagnostic reason.
      reportFailure(`exposure change ${name} on ${surface} version ${version}: ${String(error?.message ?? error)}`));
  };
  const changed = (name, value, version) => {
    Promise.resolve().then(() => port.changed(name, value, version)).catch((error) =>
      // default: a rejection that is not an Error carries its value as the diagnostic reason.
      reportFailure(`exposure change ${name} version ${version}: ${String(error?.message ?? error)}`));
  };
  let entries = null;
  let loaded = null;
  // The entries of each spec surface that a service registers statuses on, by surface.
  const served = new Map();
  const servedOf = (made, surface) => {
    if (!served.has(surface)) served.set(surface, exposureEntries(made.declared));
    return served.get(surface);
  };
  // The remover of the request listener that the port returns. Dispose calls it, so no request is answered after dispose.
  let stopRequests = null;
  // Set by dispose. A disposed exposure registers nothing, so a request listener is never added after dispose.
  let disposed = false;
  const ready = () => {
    // A registration or a binding after dispose is refused with an explicit error.
    if (disposed) return Promise.reject(new Error("exposure is disposed"));
    // default: concurrent requests share the same manifest loading Promise.
    entries ??= Promise.resolve().then(load).then(async (declarations) => {
      // A dispose that ran while the declarations were loading ends the exposure before its request listener is added.
      if (disposed) throw new Error("exposure is disposed");
      // The manifest file holds an array of bundles. The request path needs the canonical declaration map that
      // registry and exposureEntries use.
      const declared = declarations instanceof Map ? declarations : declarationMap(declarations);
      const made = exposureEntries(declared);
      loaded = made;
      stopRequests = await port.onRequest(({ id, method, params, served: surface }) => {
        const answer = () => {
          if (surface === undefined) return made.answer(method, params, changed);
          const own = served.get(surface);
          if (!own) throw new ExposureError(EXPOSURE_ERRORS.unregistered, `status ${params?.name} is not registered on ${surface}`);
          return own.answer(method, params, (name, value, version) => changedOn(name, value, version, surface));
        };
        replyPayload(answer).then(async (payload) => {
          try {
            await port.reply(id, payload);
          } catch (error) {
            // The host may have abandoned the request while the page was answering. The rejected reply is reported through
            // port.report; the host still owns the request and response decision.
            // default: a rejection that is not an Error carries its value as the diagnostic reason.
            await reportFailure(`exposure reply ${id}: ${String(error?.message ?? error)}`);
          }
        });
      });
      return made;
    });
    return entries;
  };
  const registered = new Set();
  const register = async (kind, name, add, surface) => {
    add(await ready());
    const key = surface === undefined ? declarationKey(kind, name) : `${declarationKey(kind, name)} ${surface}`;
    if (registered.has(key)) return;
    registered.add(key);
    if (surface === undefined) await port.register(kind, name);
    else await port.register(kind, name, { surface });
  };
  const bindings = new Set();
  const binder = createBinder((name, params) => ready().then((e) => e.answer("command.run", { name, params, caller: pressCaller() })), {
    check(name) {
      if (!loaded?.declared.has(declarationKey("command", name))) throw new Error(`command ${name} is not declared`);
    },
    changed: () => { for (const fn of bindings) fn(); },
  });
  /* The connection is made after the declarations are read. The returned promise is rejected when the command is not declared. */
  const binding = (fn) => async (...args) => {
    await ready();
    return fn(...args);
  };
  return {
    /** Connects an element to a command registered in this document. It is bind, mark and delegate of createBinder. */
    bind: binding(binder.bind),
    mark: binding(binder.mark),
    delegate: binding(binder.delegate),
    /** Runs a command declared in this document through the registry. */
    run: binding(binder.run),
    /** The operable elements in root that have neither a command nor an element name. */
    audit: (root) => binder.audit(root),
    /** Calls fn when the connections change. Returns the release function. */
    onBinding(fn) {
      bindings.add(fn);
      return () => bindings.delete(fn);
    },
    // options.surface names a spec surface of the plugin of a service, which holds the status (docs/spec/plugin-ui.md).
    status: (name, read, subscribe, options) => {
      const surface = options?.surface;
      if (surface === undefined) return register("status", name, (e) => e.status(name, read, subscribe));
      if (typeof surface !== "string" || surface === "") return Promise.reject(new TypeError(`status ${name} surface must be a non-empty text`));
      return register("status", name, (e) => {
        const own = servedOf(e, surface);
        // The same status of a surface registers once; a second registration keeps the first, as a document status does.
        if (!own.registered("status", name)) own.status(name, read, subscribe);
      }, surface);
    },
    command: (name, run) => register("command", name, (e) => e.command(name, run)),
    // target is one element, which the exposure marks with the name, or a function that returns the current elements of an element
    // entry of many, which each request reads again, so a list that replaces its row elements keeps no element it removed. The page
    // marks each element that such a function returns with the name (dataset.expose) when it draws it (docs/spec/exposure.md).
    element: (name, target) => {
      if (typeof target === "function") return register("element", name, (e) => e.element(name, target));
      if (typeof target?.dataset !== "object") {
        return Promise.reject(new TypeError(`element ${name} takes an element or a function that returns the current elements`));
      }
      return register("element", name, (e) => {
        e.element(name, () => [target]);
        target.dataset.expose = name;
      });
    },
    dispose: async () => {
      disposed = true;
      binder.dispose();
      // default: stopRequests is null when the page never became ready, so no request listener was added.
      stopRequests?.();
      stopRequests = null;
      loaded?.clear();
      for (const own of served.values()) own.clear();
      served.clear();
      registered.clear();
      // default: only a surface inside the main page unregisters. The port of a separate document has no unregister, and its registration ends with the document.
      await port.unregister?.();
    },
  };
}

// The reader of the plugin UI protocol, which the workbench page applies through the import map entry of the package (docs/spec/plugin-ui.md).
export { UI_CAPS, UiRefusal, applyUiMessageUndoable, newUiSurface, uiSurfaceBytes } from "./ui-protocol.js";
