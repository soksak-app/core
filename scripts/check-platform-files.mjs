// Checks that operating-system-specific code exists only under platform/<os>/.
//
// So that adding another operating system needs only one more directory, operating-system conditions and operating-system
// suffix files are placed only in platform/<os>/ of the owning package. In C and Objective-C files, an Objective-C source,
// an Objective-C section of a header, an include of a system framework or of an interface of one operating system, and a
// preprocessor condition on the operating system are such code: Objective-C in this repository runs on the Apple runtime
// with Foundation, so it compiles for macOS only. The following are not checked.
//
//   scripts/check-tools.sh the build tool checks the running host
//   Cargo.toml                        the target-specific dependency tables are declarations
//   platform/platform.{go,js}         implementation selection files
//   scripts/check-platform-files.mjs  this check itself
//
// A Rust platform/platform.rs selects the implementation of the system only through its mod and use items, so an OS condition on
// another item, such as a branch in a function body, and an OS module without the condition of its system are findings.
//
// A Makefile, a make include (.mk), a shell script and a JavaScript source outside platform/<os>/ call no tool of one system, and
// a Makefile holds no condition of make on the system, no Unix home folder and no PATH list joined with a colon: the make targets
// call such a tool through make/platform/<os>/<os>.mk, which make/platform/platform.mk includes for the system that runs make, and
// the scripts through the platform module of their package (docs/spec/hosts.md#structure-checks). A JavaScript test is not read
// for tools: it names a tool as the expected launch of the module under test, and it calls a tool only through that module.
//
// A source of platform/<os>/ other than a test holds no Hangul, as a character or as the escapes of its code point or of its UTF-8
// bytes: a text that a person reads, such as the title of a menu item, comes from the table of the caller that holds each language
// (docs/spec/hosts.md#launcher-actions), and code, comments and records are written in English.
//
//   node scripts/check-platform-files.mjs
import { execFileSync } from "node:child_process";
import { existsSync, readFileSync } from "node:fs";
import { parse } from "acorn";
import { urlPath } from "./url-path.mjs";

const ROOT = urlPath(new URL("../", import.meta.url));
const OS = "(darwin|macos|linux|windows|unix|other|freebsd|ios|android)";
const SOURCE = /\.(js|mjs|go|rs|c|m|h|sh)$/;
// An include of an Apple framework or of X11 (<Name/...> with a capital first letter), of the Objective-C runtime, of Mach, of
// libproc, of libdispatch, of os/, of GTK, GDK, WebKitGTK, GLib and GIO, or of the Windows API.
const C_OS_INCLUDE = /^\s*#\s*(include|import)\s*<([A-Z]\w*\/|objc\/|mach\/|mach-o\/|libproc\.h|dispatch\/|os\/|gtk\/|gdk\/|gdk-pixbuf\/|webkit2\/|glib|gio\/|windows\.h)/;
// A preprocessor condition that names the operating system, or the Objective-C language.
const C_OS_CONDITION = /^\s*#\s*(if|ifdef|ifndef|elif)\b.*\b(__APPLE__|__MACH__|__linux__|_WIN32|_WIN64|TARGET_OS_\w+|__OBJC__)\b/;
const SKIPPED = [
  /^scripts\/check-tools\.sh$/,
  // This file checks whether the command supervisor supports the current host.
  // That is an execution environment contract, not an OS implementation.
  /^scripts\/test-command\.mjs$/,
  /(^|\/)platform\/platform\.(go|js)$/,
  /^scripts\/check-platform-files\.mjs$/,
];
// A cfg attribute, cfg_attr attribute or cfg! macro whose predicate names the system, in any nesting of any, all and not. The
// predicate of cfg_attr is its first argument; the attribute that it applies, such as windows_subsystem, is no condition.
const OS_PREDICATE = /\b(target_os|target_family|target_vendor|unix|windows)\b/;
const RUST_OS_CONDITION = {
  test(line) {
    for (const match of line.matchAll(/\bcfg(_attr)?(!)?\(/g)) {
      let depth = 1;
      let end = match.index + match[0].length;
      for (; end < line.length && depth > 0; end += 1) {
        if (line[end] === "(") depth += 1;
        if (line[end] === ")") depth -= 1;
        if (match[1] && depth === 1 && line[end] === ",") break;
      }
      if (OS_PREDICATE.test(line.slice(match.index + match[0].length, end))) return true;
    }
    return false;
  },
};
// The condition that the module of each system carries in platform.rs.
const MODULE_CONDITIONS = {
  darwin: /target_os = "macos"/,
  windows: /\bwindows\b/,
  linux: /target_os = "linux"/,
  // platform/unix/ holds the code of darwin and linux (F1998).
  unix: /\bunix\b/,
};
const RULES = [
  { what: "Go runtime.GOOS", pattern: /\bruntime\.GOOS\b/ },
  { what: "Go OS build tag", pattern: new RegExp(`^//go:build .*\\b!?${OS}\\b`) },
  { what: "Rust OS cfg", pattern: RUST_OS_CONDITION },
  // The name of the operating system that runs a Rust program, the counterpart of runtime.GOOS.
  { what: "Rust std::env::consts::OS", pattern: /\bconsts::(OS\b|\{[^}]*\bOS\b)/ },
  { what: "Node process.platform", pattern: /\bprocess\.platform\b/ },
];
// The tools that only one system provides, by the system that provides them. macOS: the tools of Xcode and of the developer
// directory (xcrun, xcodebuild, xcode-select, actool, lipo, otool, install_name_tool, notarytool, codesign), the tools of the system
// (plutil, defaults, launchctl, security, sips, iconutil, ditto, hdiutil, osascript, sw_vers, mdls, mdfind, pkgutil, productbuild,
// spctl, lsregister, screencapture, footprint, vmmap, leaks, sample, spindump) and shasum, which macOS ships and a Linux system
// replaces with sha256sum of coreutils. Linux: the X server and session tools (Xvfb, xvfb-run, dbus-run-session, xdotool, xprop,
// xwininfo), the package tools of Debian (apt-get, dpkg) and the tools of ELF (ldd, patchelf). Windows: the command shells (cmd.exe,
// powershell.exe) and signtool.
export const ONE_SYSTEM_TOOLS = Object.freeze({
  darwin: Object.freeze([
    "actool", "codesign", "defaults", "ditto", "footprint", "hdiutil", "iconutil", "install_name_tool", "launchctl", "leaks", "lipo",
    "lsregister", "mdfind", "mdls", "notarytool", "osascript", "otool", "pkgutil", "plutil", "productbuild", "sample", "screencapture",
    "security", "shasum", "sips", "spctl", "spindump", "sw_vers", "vmmap", "xcode-select", "xcodebuild", "xcrun",
  ]),
  linux: Object.freeze(["Xvfb", "apt-get", "dbus-run-session", "dpkg", "ldd", "patchelf", "xdotool", "xprop", "xvfb-run", "xwininfo"]),
  windows: Object.freeze(["cmd.exe", "powershell.exe", "signtool"]),
});
const TOOL_SYSTEM = new Map(Object.entries(ONE_SYSTEM_TOOLS).flatMap(([system, tools]) => tools.map((tool) => [tool, system])));
// A tool in the command position of a line of make or of the shell, by its name or as the last part of a path: at the start of the
// line after the recipe prefixes of make, after a separator or a command substitution, after an assignment, and after a word that
// runs the following words as a command. A word of a message, such as the text of echo, is in no command position.
const TOOL_NAMES = [...TOOL_SYSTEM.keys()].map((tool) => tool.replace(/[.+]/g, "\\$&")).join("|");
const COMMAND_START = String.raw`(?:^[\t ]*[@+-]*|[;&|(${"`"}]\s*|=\s*|\$\(shell\s+|\b(?:env|exec|then|do|else|xargs)\s+)`;
const SHELL_TOOL = new RegExp(String.raw`${COMMAND_START}(?:[^\s;&|()${"`"}'"=]*/)?(${TOOL_NAMES})(?=$|[\s;&|)${"`"}'"])`, "g");
// The driver flag -arch of clang, which only the clang of Apple takes.
const CLANG_ARCH = /\bclang\b.*\s-arch\s/;
// A condition of make on the system, and a reading of the system name with uname.
const MAKE_OS_CONDITION = /^\s*(ifeq|ifneq)\b.*(\$\(SYSTEM\)|\$\(OS\)|\buname\b|\bDarwin\b|\bLinux\b|\bWindows_NT\b)/;
const UNAME = /(?:^|[\s;&|(`'"=])uname(?=$|[\s;&|)`'"])/;
const MAKE_FILE = /(^|\/)(Makefile|[^/]+\.mk)$/;
// The home folder of a Unix account and a PATH list that a colon separates: the folder where a tool such as cargo is installed
// and the separator of the program path are those of the system, and a make on Windows resolves neither the same way.
const MAKE_HOME = /\$[({]HOME[)}]/;
const MAKE_PATH_LIST = /^\s*(export\s+)?PATH\s*[:+?]?=.*:\$[({]PATH[)}]/;

/** The text of a line of make or of the shell without its comment: the part before a # that starts a word. */
const withoutComment = (line) => line.replace(/(^|\s)#.*$/, "$1");

/** Reports each tool of one system that a line of a Makefile or a shell script calls, and each condition of make on the system. */
export function auditShellTools(path, source) {
  const errors = [];
  const make = MAKE_FILE.test(path);
  source.split("\n").forEach((raw, index) => {
    const line = withoutComment(raw);
    const where = `${path}:${index + 1}`;
    for (const match of line.matchAll(SHELL_TOOL)) {
      errors.push(`${where}: ${match[1]} of ${TOOL_SYSTEM.get(match[1])} outside platform/<os>/`);
    }
    if (CLANG_ARCH.test(line)) errors.push(`${where}: clang -arch of darwin outside platform/<os>/`);
    if (make && MAKE_OS_CONDITION.test(line)) errors.push(`${where}: make OS condition outside platform/<os>/`);
    else if (UNAME.test(line)) errors.push(`${where}: uname outside platform/<os>/`);
    if (make && MAKE_HOME.test(line)) errors.push(`${where}: make HOME folder outside platform/<os>/`);
    if (make && MAKE_PATH_LIST.test(line)) errors.push(`${where}: make PATH list separator outside platform/<os>/`);
  });
  return errors;
}

/** The first word of a string, or the last part of its path: the program that a command string names. */
function programOf(text) {
  const word = text.trimStart().split(/\s/, 1)[0];
  return word.slice(word.lastIndexOf("/") + 1);
}

// The functions that start a process with the program of their first argument: those of node:child_process and the wrappers of
// the scripts around them.
const LAUNCHERS = new Set(["exec", "execFile", "execFileSync", "execSync", "execute", "run", "runProcess", "spawn", "spawnSync"]);
// An absolute path of a tool, such as /usr/bin/sample, names the tool wherever it stands, as a program or as an argument of
// another program.
const TOOL_PATH = new RegExp(String.raw`^/(?:[^\s/]+/)*(${TOOL_NAMES})$`);
const TEST_SOURCE = /(^|\/)(test|tests)\/|\.test\.m?js$/;

/** The name of the function that a call expression calls: an identifier, or the property of a member expression. */
function calleeName(callee) {
  if (callee.type === "Identifier") return callee.name;
  if (callee.type === "MemberExpression" && !callee.computed) return callee.property.name;
  return undefined;
}

/** The text of a string literal or of the first part of a template literal, or undefined for another node. */
function stringText(node) {
  if (node?.type === "Literal" && typeof node.value === "string") return node.value;
  if (node?.type === "TemplateLiteral") return node.quasis[0].value.cooked ?? "";
  return undefined;
}

/**
 * Reports each tool of one system that a JavaScript source starts: the program of the first argument of a launcher, and an absolute
 * path of a tool anywhere in the source. A test source is not read.
 */
export function auditScriptTools(path, source) {
  if (!/\.(js|mjs)$/.test(path) || TEST_SOURCE.test(path)) return [];
  if (![...TOOL_SYSTEM.keys()].some((tool) => source.includes(tool)) && !/\bclang\b/.test(source)) return [];
  const ast = parse(source, { ecmaVersion: "latest", sourceType: "module", locations: true, allowHashBang: true });
  const errors = [];
  const report = (node, program) => {
    errors.push(`${path}:${node.loc.start.line}: ${program} of ${TOOL_SYSTEM.get(program)} outside platform/<os>/`);
  };
  const visit = (node) => {
    if (!node || typeof node !== "object") return;
    const text = stringText(node);
    if (text !== undefined) {
      const match = TOOL_PATH.exec(text);
      if (match) report(node, match[1]);
      if (CLANG_ARCH.test(` ${text} `)) errors.push(`${path}:${node.loc.start.line}: clang -arch of darwin outside platform/<os>/`);
    }
    if (node.type === "CallExpression" && LAUNCHERS.has(calleeName(node.callee))) {
      const program = stringText(node.arguments[0]);
      if (program !== undefined && !TOOL_PATH.test(program) && TOOL_SYSTEM.has(programOf(program))) {
        report(node.arguments[0], programOf(program));
      }
    }
    for (const [key, value] of Object.entries(node)) {
      if (key === "loc" || key === "start" || key === "end") continue;
      if (Array.isArray(value)) {
        for (const child of value) if (child?.type) visit(child);
      } else if (value?.type) {
        visit(value);
      }
    }
  };
  visit(ast);
  return errors;
}

// The Hangul Jamo, the Hangul Compatibility Jamo and the Hangul Syllables blocks of Unicode.
const HANGUL = /[\u1100-\u11ff\u3130-\u318f\uac00-\ud7a3]/;
// A code point escape of Rust (\u{c0c8}) or of Go, C and JavaScript (\uc0c8), and a run of byte escapes of C, Go and Rust (\xec\x83\x88).
const CODE_POINT_ESCAPE = /\\u\{([0-9a-fA-F]{1,6})\}|\\u([0-9a-fA-F]{4})/g;
const BYTE_ESCAPES = /(?:\\x[0-9a-fA-F]{2})+/g;

/** Whether line holds Hangul as a character, as a code point escape, or as the escapes of its UTF-8 bytes. */
export function holdsHangul(line) {
  if (HANGUL.test(line)) return true;
  for (const match of line.matchAll(CODE_POINT_ESCAPE)) {
    if (HANGUL.test(String.fromCodePoint(Number.parseInt(match[1] ?? match[2], 16)))) return true;
  }
  for (const match of line.matchAll(BYTE_ESCAPES)) {
    const bytes = Buffer.from(match[0].split("\\x").slice(1).map((byte) => Number.parseInt(byte, 16)));
    if (HANGUL.test(bytes.toString("utf8"))) return true;
  }
  return false;
}

/** Reports each line of a platform source other than a test that holds Hangul. */
export function auditPlatformText(path, source) {
  if (testPath(path) || !SOURCE.test(path)) return [];
  const errors = [];
  source.split("\n").forEach((line, index) => {
    if (holdsHangul(line)) errors.push(`${path}:${index + 1}: Hangul in a platform source; the caller passes the text from its table`);
  });
  return errors;
}

const testPath = (path) => /(^|\/)(test|tests)(\/|$)|\.test\.[^/]+$|(^|\/)[^/]+_test\.(go|rs)$/.test(path);

function nodePlatformFindings(path, source) {
  if (!/\.(js|mjs)$/.test(path) || !source.includes("process.platform")) return [];
  const ast = parse(source, { ecmaVersion: "latest", sourceType: "module", locations: true });
  const findings = [];
  const visit = (node, ancestors = []) => {
    if (!node || typeof node !== "object") return;
    if (node.type === "MemberExpression" && !node.computed
      && node.object?.type === "Identifier" && node.object.name === "process"
      && node.property?.type === "Identifier" && node.property.name === "platform") {
      const line = node.loc.start.line;
      const property = ancestors.at(-1);
      const object = ancestors.at(-2);
      const returned = ancestors.at(-3);
      const environment = ancestors.findLast((ancestor) =>
        (ancestor.type === "FunctionDeclaration" || ancestor.type === "FunctionExpression")
        && ancestor.id?.name === "environment");
      const metadataField = property?.type === "Property" && property.value === node
        && property.key?.type === "Identifier" && property.key.name === "platform"
        && object?.type === "ObjectExpression" && returned?.type === "ReturnStatement"
        && returned.argument === object && environment !== undefined;
      const call = ancestors.at(-1);
      const comparedValue = call?.type === "CallExpression" && call.arguments[1] === node
        && call.callee?.type === "MemberExpression" && call.callee.object?.name === "assert"
        && ["equal", "strictEqual"].includes(call.callee.property?.name)
        && call.arguments[0]?.type === "MemberExpression" && call.arguments[0].property?.name === "platform"
        && call.arguments[0].object?.type === "MemberExpression"
        && call.arguments[0].object.property?.name === "environment"
        && call.arguments[0].object.object?.name === "result";
      if (!metadataField && !(testPath(path) && comparedValue)) findings.push(line);
    }
    for (const [key, value] of Object.entries(node)) {
      if (key === "loc" || key === "start" || key === "end") continue;
      if (Array.isArray(value)) {
        for (const child of value) if (child?.type) visit(child, [...ancestors, node]);
      } else if (value?.type) {
        visit(value, [...ancestors, node]);
      }
    }
  };
  visit(ast);
  return findings;
}

/** Reports platform selectors outside implementation boundaries, permitting the benchmark's runtime metadata contract. */
export function auditPlatformSource(path, source) {
  const errors = [];
  const extension = path.slice(path.lastIndexOf(".") + 1);
  if (["c", "h", "m"].includes(extension)) {
    if (extension === "m") errors.push(`${path}: Objective-C source outside platform/<os>/`);
    source.split("\n").forEach((line, index) => {
      if (C_OS_INCLUDE.test(line)) errors.push(`${path}:${index + 1}: C OS include outside platform/<os>/`);
      if (C_OS_CONDITION.test(line)) errors.push(`${path}:${index + 1}: C OS condition outside platform/<os>/`);
    });
    return errors;
  }
  if (["js", "mjs"].includes(extension)) {
    for (const line of nodePlatformFindings(path, source)) {
      errors.push(`${path}:${line}: Node process.platform outside platform/<os>/`);
    }
    return errors;
  }
  source.split("\n").forEach((line, index) => {
    for (const rule of RULES) {
      if (rule.what === "Node process.platform") continue;
      if (rule.what.startsWith("Go ") && extension !== "go") continue;
      if (rule.what.startsWith("Rust ") && extension !== "rs") continue;
      if (!rule.pattern.test(line)) continue;
      errors.push(`${path}:${index + 1}: ${rule.what} outside platform/<os>/`);
    }
  });
  return errors;
}

/** Reports an OS condition of a Rust platform.rs on an item other than mod or use, and an OS module without its condition. */
export function auditPlatformSelection(path, source) {
  const errors = [];
  const lines = source.split("\n");
  const attribute = (line) => /^\s*#!?\[/.test(line);
  lines.forEach((line, index) => {
    if (RUST_OS_CONDITION.test(line)) {
      let item = index + 1;
      while (attribute(line) && item < lines.length && attribute(lines[item])) item += 1;
      const target = attribute(line) ? (lines[item] ?? "") : line;
      if (!attribute(line) || !/^\s*(pub(\([^)]*\))?\s+)?(mod|use)\s/.test(target)) {
        errors.push(`${path}:${index + 1}: Rust OS cfg on an item other than mod or use: ${target.trim()}`);
      }
    }
    const module = line.match(/^\s*(pub(\([^)]*\))?\s+)?mod (darwin|windows|linux|unix)\b/);
    if (!module) return;
    let first = index;
    while (first > 0 && attribute(lines[first - 1])) first -= 1;
    const conditions = lines.slice(first, index).filter((attr) => /^\s*#\[cfg\(/.test(attr));
    if (!conditions.some((condition) => MODULE_CONDITIONS[module[3]].test(condition))) {
      errors.push(`${path}:${index + 1}: mod ${module[3]} without the condition of its system`);
    }
  });
  return errors;
}

// The architectures that Go accepts after an operating system in a file name, as in name_linux_amd64.go.
const ARCH = "(386|amd64|arm|arm64|loong64|mips|mipsle|mips64|mips64le|ppc64|ppc64le|riscv64|s390x|wasm)";
// Go builds name_<os>.go, name_<os>_<arch>.go and the same names with _test only on that system, so the test form is an
// operating system file too.
const OS_FILE = new RegExp(`_${OS}(_${ARCH})?(_test)?\\.(go|rs|m|h)$`);

/** Reports a source file named for one operating system outside platform/<os>/. */
export function auditPlatformFileName(path) {
  return OS_FILE.test(path) ? [`${path}: operating system file suffix`] : [];
}

// A platform adapter may be grouped under a domain directory (for example
// platform/pty.rs). The owning platform root is still explicit.
const inPlatform = (path) => /(^|\/)platform\//.test(path);
const files = execFileSync("git", ["ls-files", "--cached", "--others", "--exclude-standard", "-z"],
  { cwd: ROOT, encoding: "utf8" }).split("\0").filter((path) => path && existsSync(`${ROOT}${path}`));
function main() {
  const errors = [];
  for (const path of files) {
    if (SKIPPED.some((skip) => skip.test(path))) continue;
    if (/(^|\/)platform\/platform\.rs$/.test(path)) {
      errors.push(...auditPlatformSelection(path, readFileSync(`${ROOT}${path}`, "utf8")));
      continue;
    }
    if (inPlatform(path)) {
      errors.push(...auditPlatformText(path, readFileSync(`${ROOT}${path}`, "utf8")));
      continue;
    }
    errors.push(...auditPlatformFileName(path));
    if (MAKE_FILE.test(path) || /\.sh$/.test(path)) errors.push(...auditShellTools(path, readFileSync(`${ROOT}${path}`, "utf8")));
    if (/\.(js|mjs)$/.test(path)) errors.push(...auditScriptTools(path, readFileSync(`${ROOT}${path}`, "utf8")));
    if (!SOURCE.test(path)) continue;
    errors.push(...auditPlatformSource(path, readFileSync(`${ROOT}${path}`, "utf8")));
  }
  if (errors.length) {
    console.error(errors.join("\n"));
    process.exitCode = 1;
  } else {
    console.log(`Platform checks passed: ${files.length} files`);
  }
}

if (import.meta.main) main();
