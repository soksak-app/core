// Verifies the recipes of the Makefiles: every recipe of the root Makefile finds cargo under GNU Make 3.81, which runs a recipe
// line without shell characters itself and looks its program up in the PATH that make started with, not in the PATH that the
// Makefile exports; and every recipe that runs $(MAKE) names a target of the Makefile that it runs.
import test from "node:test";
import assert from "node:assert/strict";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { homedir, tmpdir } from "node:os";
import { dirname, join, relative, resolve } from "node:path";
import { execFileSync, spawnSync } from "node:child_process";

const root = resolve(import.meta.dirname, "../..");
// The PATH of a shell that did not read the profile, which adds the cargo folder of rustup.
const BARE_PATH = "/usr/bin:/bin";

// The cargo of the toolchain that rustup selects. A test links this real executable into the cargo folder that it names.
// rustup is found as the Makefile finds cargo: on the PATH with $CARGO_HOME/bin (~/.cargo/bin when CARGO_HOME is not set) in
// front, because the rustup installer puts it in that folder, which a shell may leave off its PATH, and a package manager puts
// it in a folder of the PATH.
function realCargo() {
  const cargoBin = join(process.env.CARGO_HOME ?? join(homedir(), ".cargo"), "bin");
  return execFileSync("rustup", ["which", "cargo"], { encoding: "utf8", env: { ...process.env, PATH: `${cargoBin}:${process.env.PATH}` } }).trim();
}

// The make files of each system beside `makefile` (make/platform/<os>/<os>.mk), which make/platform/platform.mk includes, as
// `{ file, system, text }` with the value of SYSTEM that selects the file, and the Makefile itself, which no system selects.
function makeSources(makefile) {
  const sources = [{ file: makefile, system: undefined, text: readFileSync(join(root, makefile), "utf8") }];
  for (const [os, system] of [["darwin", "Darwin"], ["linux", "Linux"], ["windows", "Windows_NT"]]) {
    const file = join(dirname(makefile), "make", "platform", os, `${os}.mk`);
    if (existsSync(join(root, file))) sources.push({ file, system, text: readFileSync(join(root, file), "utf8") });
  }
  return sources;
}

// The variables of a make file text with their values: each assignment, and each canned recipe of `define`, whose value is its
// lines. A continued line is one line.
function definitions(text) {
  const joined = text.replace(/\\\n/g, " ");
  return [
    ...[...joined.matchAll(/^([A-Za-z0-9_.-]+) *[:?+]?= ?(.*)$/gm)].map((match) => ({ name: match[1], value: match[2] })),
    ...[...joined.matchAll(/^define ([A-Za-z0-9_.-]+)\n([\s\S]*?)^endef$/gm)].map((match) => ({ name: match[1], value: match[2] })),
  ];
}

// The lines of shell of a make file text: each recipe line, the value of each assignment and each line of a canned recipe. A
// continued line is one line, and a comment is no line of shell.
function shellLines(text) {
  const lines = [];
  let canned = false;
  for (const line of text.replace(/\\\n/g, " ").split("\n")) {
    if (/^define /.test(line)) canned = true;
    else if (line === "endef") canned = false;
    else if (/^\s*#/.test(line)) continue;
    else if (canned || line.startsWith("\t")) lines.push(line);
    else {
      const value = line.match(/^(?:export\s+)?[A-Za-z0-9_.-]+ *[:?+]?= *(.*)$/)?.[1];
      if (value !== undefined) lines.push(value);
    }
  }
  return lines;
}

test("managed mygo verification prepares declared native fixtures and selects CGO0", () => {
  const text = readFileSync(join(root, "Makefile"), "utf8");
  const rule = (name) => {
    const match = text.match(new RegExp(`^${name}:([^\\n]*)\\n((?:\\t[^\\n]*\\n)*)`, "m"));
    assert.ok(match, `missing ${name} target`);
    return { prerequisites: match[1].trim().split(/\s+/), recipe: match[2] };
  };
  const mygo = rule("test-mygo");
  assert.ok(mygo.prerequisites.includes("build-native-mygo"));
  assert.ok(mygo.prerequisites.includes("build-native-tests"));
  assert.match(mygo.recipe, /CGO_ENABLED=0[^\n]*scripts\/go-tests\.mjs/);
  // F694: a cgo-free link still needs Go's public internal-linker macOS
  // minimum. Generic linker flags are mandatory; cgo external flags stay out.
  const darwin = readFileSync(join(root, "make/platform/darwin/darwin.mk"), "utf8");
  assert.ok(/^GO_INTERNAL_LINK\s*=\s*-macos=\$\(MACOS_MINIMUM\)\s*$/m.test(darwin), "GO_INTERNAL_LINK of macOS must declare -macos=$(MACOS_MINIMUM)");
  const workbench = mygo.recipe.split("\n").find((line) => line.includes("scripts/go-tests.mjs"));
  const contract = mygo.recipe.split("\n").find((line) => line.includes("scripts/test-hosts.mjs"));
  assert.match(workbench, /--ldflags=['"]\$\(GO_INTERNAL_LINK\)['"]/);
  assert.match(contract, /--go-ldflags=['"]\$\(GO_INTERNAL_LINK\)['"]/);
  assert.doesNotMatch(mygo.recipe, /--cgo-ldflags|\$\(GO_LINK\)|-extldflags/);
  for (const name of ["test-hosts", "test-wailsv3"]) {
    const selected = rule(name);
    assert.ok(selected.prerequisites.includes("build-native-tests"), name);
    assert.match(selected.recipe, /--cgo-ldflags=/);
  }
  assert.match(rule("test-hosts").recipe, /--go-ldflags=['"]\$\(GO_INTERNAL_LINK\)['"]/, "the mixed host run must retain the internal macOS minimum in its CGO0 profile");
  // The Wails host runs without cgo on macOS and Linux: it loads the dynamic native library with purego, like mygo.
  assert.match(rule("test-wailsv3").recipe, /--go-ldflags=['"]\$\(GO_INTERNAL_LINK\)['"]/, "the Wails host run must take the internal macOS minimum in its CGO0 profile");
  assert.ok(rule("test-wailsv3").prerequisites.includes("build-native-mygo"), "the Wails host run needs the dynamic native library");
  const repeat = rule("repeat-go");
  assert.doesNotMatch(repeat.recipe, /go-repeat-inputs\.mjs/);
  assert.match(repeat.recipe, /--cgo-ldflags=/);
  assert.match(repeat.recipe, /--ldflags='\$\(GO_LDFLAGS\)'/, "portable repeat-go must forward caller-selected generic GO_LDFLAGS");
  const debug = rule("check-host-debug");
  for (const directory of ["apps/mygo", "packages/host/mygo"]) {
    const line = debug.recipe.split("\n").find((line) => line.includes(`go vet -C ${directory} `));
    assert.match(line, /CGO_ENABLED=0/);
    assert.doesNotMatch(line, /\$\(GO_ENV\)/);
  }
  const benchmark = rule("benchmark-empty-window").recipe;
  assert.match(benchmark, /CGO_ENABLED=0/);
  assert.match(benchmark, /-ldflags ['"]\$\(GO_INTERNAL_LINK\)['"]/);
  assert.doesNotMatch(benchmark, /\$\(GO_LINK\)|-extldflags/);
});

// The native library and the native test libraries that the host tests load are those of the system that runs make: the static
// library, the dynamic library of mygo and the callback fixtures on macOS, and the shared object and its host test library on
// Linux, where packages/native builds no macOS object. SYSTEM selects the commands of a system on any system, and MAKE=true prints
// each make of packages/native without running it; a make of the default goal build prints as "build".
test("the native build targets select the native library of the system", () => {
  // The make of Windows writes its output in text mode, which ends each line with CR LF.
  const commands = (system, target) => execFileSync("make", ["-n", "MAKE=true", `SYSTEM=${system}`, target], { cwd: root, encoding: "utf8" })
    .split(/\r?\n/).filter((line) => line.startsWith("true -C packages/native "))
    .map((line) => line.replace(/^true -C packages\/native MACOS_MINIMUM=\S+ ?/, "") || "build");
  assert.deepEqual(commands("Darwin", "build-native-tests"), ["build-host-test build-host-callback-abi build-host-callback-worker"]);
  assert.deepEqual(commands("Darwin", "build-native-mygo"), ["build-mygo"]);
  assert.deepEqual(commands("Linux", "build-native-tests"), ["build", "build-host-test"]);
  assert.deepEqual(commands("Linux", "build-native-mygo"), ["build"]);
});

// The release check reads the macOS application bundles that the macOS release publishes, so it runs on macOS, and on Linux each
// release check target builds nothing and fails with the reason (docs/operations/examples.md#release). SYSTEM selects the
// recipes of a system on any system.
test("the release check targets run on macOS and refuse Linux with the reason", () => {
  for (const target of ["check-release", "check-release-wailsv3", "check-release-tauriv2", "check-release-mygo"]) {
    const plan = execFileSync("make", ["-n", "MAKE=true", "SYSTEM=Darwin", target], { cwd: root, encoding: "utf8" });
    assert.match(plan, /node scripts\/check-release\.mjs/, `${target} checks the bundles on macOS`);
    const refused = spawnSync("make", ["SYSTEM=Linux", target], { cwd: root, encoding: "utf8", timeout: 30000 });
    assert.notEqual(refused.status, 0, `${target} fails on Linux`);
    assert.match(refused.stderr, new RegExp(`${target} reads the macOS application bundles .* not on Linux`), `${target} states the reason`);
    assert.doesNotMatch(refused.stdout + refused.stderr, /go build|cargo|check-release\.mjs/, `${target} builds and checks nothing on Linux`);
  }
});

// Runs make with only HOME, the bare PATH and, when given, CARGO_HOME in its environment, so no variable of the environment of
// the test (CARGO, CARGO_HOME, MAKEFLAGS) reaches it.
function make({ home, cargoHome }, makefiles, target) {
  return spawnSync("/usr/bin/make", [...makefiles.flatMap((file) => ["-f", file]), target], {
    cwd: root, encoding: "utf8", timeout: 60000,
    env: { HOME: home, PATH: BARE_PATH, ...(cargoHome === undefined ? {} : { CARGO_HOME: cargoHome }) },
  });
}

// A make file that runs $(CARGO) --version on a recipe line without shell characters.
function cargoProbe(t) {
  const folder = mkdtempSync(join(tmpdir(), "soksak-make-cargo-"));
  t.after(() => rmSync(folder, { recursive: true, force: true }));
  const probe = join(folder, "probe.mk");
  writeFileSync(probe, "probe-cargo:\n\t$(CARGO) --version\n");
  return { folder, probe };
}

// The programs that a line of shell runs: the first word of each command, after its variable assignments and the
// references to make variables that hold assignments (`$(call go-env)`). Quoted text and make references are not programs.
function programs(line) {
  const text = line
    .replace(/"(?:[^"\\]|\\.)*"|'[^']*'/g, "''")
    .replace(/\$\((?:[^()]|\([^()]*\))*\)/g, "$REF");
  return text.split(/;|&&|\|\||\||\(|\)|\s--\s|\bthen\b|\bdo\b|\belse\b/).flatMap((command) => {
    const words = command.trim().replace(/^[@+-]+/, "").split(/\s+/).filter(Boolean);
    while (words.length > 0 && (/^[A-Za-z_][A-Za-z0-9_]*=/.test(words[0]) || words[0] === "$REF" && words.length > 1)) words.shift();
    return words.length > 0 ? [words[0]] : [];
  });
}

test("a recipe line without shell characters runs CARGO when the PATH of make holds no cargo folder", (t) => {
  // rustup installs cargo in $CARGO_HOME/bin, which is ~/.cargo/bin when CARGO_HOME is not set; the cargo folder of HOME holds
  // the real cargo of the toolchain.
  const { folder, probe } = cargoProbe(t);
  const home = join(folder, "home");
  mkdirSync(join(home, ".cargo", "bin"), { recursive: true });
  const cargo = realCargo();
  symlinkSync(cargo, join(home, ".cargo", "bin", "cargo"));
  const version = execFileSync(cargo, ["--version"], { encoding: "utf8" }).trim();
  const result = make({ home }, ["Makefile", probe], "probe-cargo");
  assert.equal(result.status, 0, result.stdout + result.stderr);
  assert.ok(result.stdout.split("\n").includes(version), result.stdout + result.stderr);
});

test("a recipe line runs the cargo of CARGO_HOME when CARGO_HOME is not the cargo folder of HOME", (t) => {
  // A hosted runner sets CARGO_HOME to a folder outside HOME; the cargo folder there holds the real cargo of the toolchain.
  const { folder, probe } = cargoProbe(t);
  const cargoHome = join(folder, "cargo-home");
  mkdirSync(join(cargoHome, "bin"), { recursive: true });
  const cargo = realCargo();
  symlinkSync(cargo, join(cargoHome, "bin", "cargo"));
  const version = execFileSync(cargo, ["--version"], { encoding: "utf8" }).trim();
  const result = make({ home: "/nonexistent", cargoHome }, ["Makefile", probe], "probe-cargo");
  assert.equal(result.status, 0, result.stdout + result.stderr);
  assert.ok(result.stdout.split("\n").includes(version), result.stdout + result.stderr);
});

test("no recipe or variable of the Makefile runs cargo other than through CARGO", () => {
  const found = [];
  for (const { file, text } of makeSources("Makefile")) {
    for (const line of shellLines(text.replace(/^CARGO :?= .*$/gm, ""))) {
      if (programs(line).includes("cargo")) found.push(`${file}: ${line.trim()}`);
    }
  }
  assert.deepEqual(found, [], `recipes that run cargo by name:\n${found.join("\n")}`);
});

test("each target whose recipe runs CARGO requires check-cargo", () => {
  const sources = makeSources("Makefile");
  const variables = sources.flatMap(({ text }) => definitions(text));
  const cargoVariables = [];
  const runsCargo = (line) => line.includes("$(CARGO)") || cargoVariables.some((name) => line.includes(`$(call ${name},`) || line.includes(`$(${name})`));
  // A variable runs cargo when its value runs CARGO or a variable that runs cargo, such as cargo-copy through cargo-target.
  for (let found = true; found;) {
    const added = variables.filter(({ name, value }) => !cargoVariables.includes(name) && runsCargo(value)).map(({ name }) => name);
    cargoVariables.push(...added);
    found = added.length > 0;
  }
  const missing = [];
  let rule = null;
  for (const line of sources[0].text.replace(/\\\n/g, " ").split("\n")) {
    const header = line.match(/^([A-Za-z0-9_. -]+):(?!=)(.*)$/);
    // check-cargo reads CARGO and runs no cargo.
    if (header) rule = header[1].trim() === "check-cargo" ? null : { targets: header[1].trim().split(/\s+/), prerequisites: header[2].trim().split(/\s+/) };
    else if (rule && line.startsWith("\t") && runsCargo(line) && !rule.prerequisites.includes("check-cargo")) {
      missing.push(rule.targets.join(" "));
      rule = null;
    }
  }
  assert.ok(cargoVariables.length > 0, "the Makefile defines no variable that runs $(CARGO)");
  assert.deepEqual(missing, [], `targets that run cargo without check-cargo: ${missing.join(", ")}`);
});

// cargo writes its executables into the target folder that cargo metadata reports: CARGO_TARGET_DIR, the build.target-dir of the cargo
// configuration, or target/ of the workspace. A recipe that copies an executable that cargo built takes it from that folder, so a
// CARGO_TARGET_DIR outside the checkout gives the recipe the executable of its own build (docs/operations/examples.md#temporary-folders).
test("a recipe copies an executable that cargo built from the target folder that cargo metadata reports", (t) => {
  const folder = mkdtempSync(join(tmpdir(), "soksak-make-target-"));
  t.after(() => rmSync(folder, { recursive: true, force: true }));
  const target = join(folder, "elsewhere");
  mkdirSync(join(target, "release"), { recursive: true });
  writeFileSync(join(target, "release", "sok-probe"), "built by cargo\n");
  const probe = join(folder, "probe.mk");
  // The recipe line is a line of sh, which reads a backslash outside quotes as an escape, so the destination is quoted as a recipe
  // quotes a literal path: unquoted, a Windows path lost its backslashes and named a file in the checkout.
  writeFileSync(probe, `probe-copy:\n\t@$(call cargo-copy,sok-probe,release,'${join(folder, "copied")}')\n`);
  const untracked = () => spawnSync("git", ["ls-files", "--others", "--exclude-standard"], { cwd: root, encoding: "utf8", timeout: 20000 }).stdout;
  const before = untracked();
  const result = spawnSync("make", ["--no-print-directory", "-f", "Makefile", "-f", probe, "probe-copy"], {
    cwd: root, encoding: "utf8", timeout: 60000, env: { ...process.env, CARGO_TARGET_DIR: target },
  });
  assert.equal(result.status, 0, result.stdout + result.stderr);
  assert.equal(untracked(), before, "the recipe wrote a file into the checkout");
  assert.ok(existsSync(join(folder, "copied")), `the recipe copied nothing: ${result.stdout}${result.stderr}`);
  assert.equal(readFileSync(join(folder, "copied"), "utf8"), "built by cargo\n");
  // Every copy of an executable that cargo built goes through cargo-copy; a copy from a path under target/ of the checkout does not
  // follow the target folder of cargo.
  const lines = makeSources("Makefile").flatMap(({ text }) => text.replace(/\\\n/g, " ").split("\n")).filter((line) => !/^\s*#/.test(line));
  const copies = lines.filter((line) => /\bcp\s+"?target\//.test(line)).map((line) => line.trim());
  assert.deepEqual(copies, [], `recipes that copy from target/ of the checkout:\n${copies.join("\n")}`);
  // Every recipe and variable that runs or passes an executable that cargo built takes it from the same folder; a path of a cargo
  // executable under target/ of the checkout names an executable that a CARGO_TARGET_DIR elsewhere does not write.
  const reads = lines
    .filter((line) => /(?<![\w/$.-])target\/(debug|release)\/sok(-[a-z0-9]+)?(?![\w.$-])/.test(line))
    .map((line) => line.trim());
  assert.deepEqual(reads, [], `recipes and variables that read a cargo executable from target/ of the checkout:\n${reads.join("\n")}`);
});

test("check-cargo stops with a message when neither the PATH of make nor the cargo folder of HOME holds cargo", () => {
  const result = make({ home: "/nonexistent" }, ["Makefile"], "check-cargo");
  assert.notEqual(result.status, 0, result.stdout + result.stderr);
  assert.match(result.stderr, /cargo is on neither PATH nor \/nonexistent\/\.cargo\/bin; rustup installs it there/, result.stderr);
});

// The tracked Makefiles of the repository.
function trackedMakefiles() {
  const result = spawnSync("git", ["ls-files", "--", "Makefile", "*/Makefile"], { cwd: root, encoding: "utf8", timeout: 20000 });
  assert.equal(result.status, 0, result.stderr);
  return result.stdout.split("\n").filter(Boolean);
}

// The targets that make knows in `folder`: the explicit targets and the pattern rules of its database, each pattern rule with
// its prerequisites. make prints the database for a goal that has no rule and runs no recipe of the Makefile.
function knownTargets(folder, system) {
  const goal = "no-such-goal-of-the-recipe-test";
  const selected = system === undefined ? [] : [`SYSTEM=${system}`];
  const result = spawnSync("make", ["-pRrq", "-C", folder, "--no-print-directory", ...selected, goal], { cwd: root, encoding: "utf8", timeout: 60000 });
  // GNU Make 3.81 quotes the target as `goal', GNU Make 4 as 'goal'.
  assert.match(result.stderr, new RegExp(`No rule to make target [\`']${goal}'`), result.stderr);
  const explicit = new Set();
  const patterns = [];
  // The make of Windows writes its output in text mode, which ends each line with CR LF.
  const lines = result.stdout.split(/\r?\n/);
  for (const [index, line] of lines.entries()) {
    if (lines[index - 1] === "# Not a target:") continue;
    const rule = line.match(/^([^\s#:][^:=]*?)::?(?!=)(.*)$/);
    if (!rule) continue;
    if (rule[1].includes("%")) patterns.push({ pattern: rule[1], prerequisites: rule[2].split("|")[0].trim().split(/\s+/).filter(Boolean) });
    else explicit.add(rule[1]);
  }
  return { explicit, patterns };
}

// Whether make in `folder` has a rule for `target`: an explicit target, or a pattern rule whose first prerequisite for the
// stem of the target is a file or a target.
function hasRule(folder, { explicit, patterns }, target) {
  if (explicit.has(target)) return true;
  return patterns.some(({ pattern, prerequisites }) => {
    const [prefix, suffix] = pattern.split("%");
    if (!target.startsWith(prefix) || !target.endsWith(suffix) || target.length < prefix.length + suffix.length) return false;
    const first = prerequisites[0]?.replace("%", target.slice(prefix.length, target.length - suffix.length));
    return first === undefined || explicit.has(first) || existsSync(resolve(folder, first));
  });
}

// The words of the command that starts at `text`, up to the end of the command: a `;`, `|`, `&` or a `)` that closes no make
// reference of the command. A make reference `$(...)` stays inside its word.
function commandWords(text) {
  const words = [];
  let word = "";
  let depth = 0;
  for (let index = 0; index < text.length; index += 1) {
    const character = text[index];
    if (character === "$" && text[index + 1] === "(") {
      depth += 1;
      word += "$(";
      index += 1;
    } else if (depth > 0) {
      if (character === ")") depth -= 1;
      word += character;
    } else if (/[;|&)]/.test(character)) {
      break;
    } else if (/\s/.test(character)) {
      if (word) words.push(word);
      word = "";
    } else {
      word += character;
    }
  }
  if (word) words.push(word);
  return words;
}

// The runs of $(MAKE) in the recipes and canned recipes of `makefile` and of its make files of each system: the folder that each
// runs in, the goals that it names and the system whose file holds it. $(CURDIR) is the folder of the Makefile.
function subMakes(makefile) {
  const folder = join(root, dirname(makefile));
  const runs = [];
  for (const { file, system, text } of makeSources(makefile)) for (const line of shellLines(text)) {
    for (const match of line.matchAll(/\$\(MAKE\)/g)) {
      const written = commandWords(line.slice(match.index + match[0].length));
      const words = written.map((word) => word.replaceAll("$(CURDIR)", folder));
      let runFolder = folder;
      const goals = [];
      for (let index = 0; index < words.length; index += 1) {
        const word = words[index];
        if (word === "-C" || word === "-f") {
          if (word === "-C") runFolder = resolve(folder, words[index + 1]);
          index += 1;
        } else if (!word.startsWith("-") && !word.includes("=")) {
          goals.push(word);
        }
      }
      runs.push({ file, system, command: ["$(MAKE)", ...written].join(" "), folder: runFolder, goals });
    }
  }
  return runs;
}

test("each run of $(MAKE) in a recipe of a Makefile names targets of the Makefile that it runs", () => {
  const databases = new Map();
  const missing = [];
  let goals = 0;
  for (const makefile of trackedMakefiles()) {
    for (const run of subMakes(makefile)) {
      const key = `${run.folder} ${run.system}`;
      if (!databases.has(key)) databases.set(key, knownTargets(run.folder, run.system));
      for (const goal of run.goals) {
        goals += 1;
        if (goal.includes("$") || !hasRule(run.folder, databases.get(key), goal)) {
          missing.push(`${run.file}: ${goal} is no target of ${relative(root, run.folder) || "."}: ${run.command}`);
        }
      }
    }
  }
  assert.ok(goals > 0, "no run of $(MAKE) names a goal");
  assert.deepEqual(missing, [], missing.join("\n"));
});
