import assert from "node:assert/strict";
import { execFile } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { promisify } from "node:util";
import test from "node:test";
import { auditFigurativeVerbs, checklistCounts, checkChangelogTranslations, checkChecklistTranslations, checkSpecificationIds } from "../checklist.mjs";

const checker = fileURLToPath(new URL("../check-docs.mjs", import.meta.url));
const englishTable = "\n| Feature | Implementation | Validation | Release |\n| --- | --- | --- | --- |\n| Test | Source | Unverified | Unreleased |\n";
const koreanTable = "\n| 기능 | 구현 | 검증 | 배포 |\n| --- | --- | --- | --- |\n| 검사 | 소스 | 미검증 | 미배포 |\n";
// Each case starts git and the audit as processes of its own and waits for their ends. The limit of a case is the limit of a case of
// native-process behavior (docs/spec/verification.md#bounded-execution), which only ends a case whose process does not end: a run of
// the audit takes 0.4 s alone on Windows and several seconds while other tests run, so a shorter limit would judge the load of the
// machine. The runner then ends the processes that the case left.
const AUDIT_CASE_LIMIT_MS = 30_000;
const execute = promisify(execFile);

/** Runs a program to its end and gives its exit status and output. */
async function run(file, args, options = {}) {
  try {
    const { stdout, stderr } = await execute(file, args, { encoding: "utf8", ...options });
    return { status: 0, stdout, stderr };
  } catch (error) {
    if (typeof error.code !== "number") throw error;
    return { status: error.code, stdout: error.stdout, stderr: error.stderr };
  }
}

async function check(t, english, korean, previous = "", retirement, files = {}) {
  const root = mkdtempSync(join(tmpdir(), "checklist-audit-"));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  assert.equal((await run("git", ["init", "-q", root])).status, 0);
  mkdirSync(join(root, "docs"));
  const features = join(root, "docs/features.md");
  const featuresKorean = join(root, "docs/features.ko.md");
  const changelog = join(root, "CHANGELOG.md");
  const changelogKorean = join(root, "CHANGELOG.ko.md");
  writeFileSync(features, previous + englishTable);
  writeFileSync(featuresKorean, previous + koreanTable);
  if (retirement) {
    const changelogText = `# Changelog\n\n## Unreleased\n\n${retirement.english}\n`;
    const changelogKoreanText = `# 변경 기록\n\n## 미배포\n\n${retirement.korean}\n`;
    writeFileSync(changelog, changelogText);
    writeFileSync(changelogKorean, changelogKoreanText);
  }
  assert.equal((await run("git", ["add", "docs"], { cwd: root })).status, 0);
  assert.equal((await run("git", ["-c", "user.name=Checklist fixture", "-c", "user.email=fixture@example.invalid", "-c", "commit.gpgsign=false", "commit", "-qm", "fixture baseline"], { cwd: root })).status, 0);
  writeFileSync(features, english + englishTable);
  writeFileSync(featuresKorean, korean + koreanTable);
  for (const [path, text] of Object.entries(files)) {
    mkdirSync(join(root, path, ".."), { recursive: true });
    writeFileSync(join(root, path), text);
  }
  return run(process.execPath, [checker], { cwd: root });
}

test("checklist permits translated text and linked follow-up identifiers", { timeout: AUDIT_CASE_LIMIT_MS }, async (t) => {
  const result = await check(t, "- [o] G1 — done\n- [~] G1-1 — follow up. Remains: tests.\n", "- [o] G1 — 완료\n- [~] G1-1 — 후속 남은 것: 시험.\n");
  assert.equal(result.status, 0, result.stderr);
});

test("documentation audit requires a translation pair for the agent skill that sok serves", { timeout: AUDIT_CASE_LIMIT_MS }, async (t) => {
  const done = ["- [o] G1 — done\n", "- [o] G1 — 완료\n"];
  const skill = await check(t, ...done, "", undefined, { "packages/sok/go/src/agents/SKILL.md": "---\nname: soksak\n---\n" });
  assert.notEqual(skill.status, 0, "documentation audit accepted the agent skill without a translation pair");
  assert.match(skill.stderr, /packages\/sok\/go\/src\/agents\/SKILL\.md: missing translation pair packages\/sok\/go\/src\/agents\/SKILL\.ko\.md/);
  const paired = await check(t, ...done, "", undefined, { "packages/sok/go/src/agents/SKILL.md": "---\nname: soksak\n---\n", "packages/sok/go/src/agents/SKILL.ko.md": "---\nname: soksak\n---\n" });
  assert.equal(paired.status, 0, paired.stderr);
  const other = await check(t, ...done, "", undefined, { "packages/sok/go/src/notes.md": "# Notes\n" });
  assert.notEqual(other.status, 0, "documentation audit accepted a document without a translation pair");
  assert.match(other.stderr, /packages\/sok\/go\/src\/notes\.md: missing translation pair/);
});

test("documentation audit rejects a stale current claim about completed scope", { timeout: AUDIT_CASE_LIMIT_MS }, async (t) => {
  const result = await check(t,
    "- [o] G1 — done\n\nControlled-site pixels and restored/new-document validation remain open under F3.\n",
    "- [o] G1 — 완료\n");
  assert.notEqual(result.status, 0, "documentation audit accepted a stale current claim");
  assert.match(result.stderr, /F3 scope is reported as currently open/);
});

test("documentation audit requires dated modal evidence in both translations", { timeout: AUDIT_CASE_LIMIT_MS }, async (t) => {
  const result = await check(t,
    "- [o] F10.2 — done\n\nAt the 2026-09-21 audit snapshot. The later F10.2 correction creates the Wails child-WebView contract.\n",
    "- [o] F10.2 — 완료\n\n모달 구현에 더 큰 차이가 있다.\n");
  assert.notEqual(result.status, 0, "documentation audit accepted undated Korean history");
  assert.match(result.stderr, /docs\/features\.ko\.md: modal parity observation is not explicitly dated/);
});

test("documentation audit identifies the measured build in each translation", { timeout: AUDIT_CASE_LIMIT_MS }, async (t) => {
  const result = await check(t,
    "- [o] F0.1 — Unblock native input measurement. Package and structural checks passed for this F0.1 change.\n",
    "- [o] F0.1 — 네이티브 입력 측정. 패키지·구조 검사가 통과했다.\n");
  assert.notEqual(result.status, 0, "documentation audit accepted unidentified Korean build evidence");
  assert.match(result.stderr, /docs\/features\.ko\.md: F0\.1 evidence does not identify its build/);
});

test("historical documentation guards reject the counterpart language errors", { timeout: AUDIT_CASE_LIMIT_MS }, async (t) => {
  for (const [english, korean, expected] of [
    ["- [o] G1 — done\n", "- [o] G1 — 완료\n통제 사이트 픽셀과 복원/신규 문서 검증은 F3에서 미완료로 남아 있다.\n", /docs\/features\.ko\.md: F3 scope is reported as currently open/],
    ["- [o] F10.2 — done\nThe modal implementation has a larger confirmed gap.\n", "- [o] F10.2 — 완료\n2026-09-21 parity 감사 스냅샷 시점. 이후 F10.2 수정이 Wails 자식 WebView 계약을 만든다.\n", /docs\/features\.md: modal parity observation is not explicitly dated/],
    ["- [o] F0.1 — Unblock native input measurement. Package and structural checks passed for the build.\n", "- [o] F0.1 — 이 F0.1 변경의 근거.\n", /docs\/features\.md: F0\.1 evidence does not identify its build/],
  ]) {
    const result = await check(t, english, korean);
    assert.notEqual(result.status, 0, `documentation audit accepted ${expected}`);
    assert.match(result.stderr, expected);
  }
});

test("documentation audit accepts dated history and identified builds in both translations", { timeout: AUDIT_CASE_LIMIT_MS }, async (t) => {
  const result = await check(t,
    "- [o] F0.1 — Evidence for this F0.1 change.\n- [o] F10.2 — done\n\nAt the 2026-09-21 audit snapshot. The later F10.2 correction creates the Wails child-WebView contract.\n",
    "- [o] F0.1 — 이 F0.1 변경의 근거.\n- [o] F10.2 — 완료\n\n2026-09-21 parity 감사 스냅샷 시점. 이후 F10.2 수정이 Wails 자식 WebView 계약을 만든다.\n");
  assert.equal(result.status, 0, result.stderr);
});

test("checklist totals count every current state including nested rows", { timeout: 1000 }, () => {
  const source = [
    "- [ ] F1 — pending",
    "  - [~] F1-1 — implementing. Remains: tests.",
    "  - [o] F1-2 — complete",
    "- [!] F2 — held. Cause: missing package. Retry when: the package is available.",
    "- [-] F3 — Closed: superseded by the current contract.",
    "- [ ] F4 — pending",
  ].join("\n");
  assert.deepEqual(checklistCounts(source), { waiting: 2, active: 1, complete: 1, held: 1, closed: 1, total: 6 });
  assert.deepEqual(checklistCounts(source.replace("[~] F1-1", "[o] F1-1")), { waiting: 2, active: 0, complete: 2, held: 1, closed: 1, total: 6 });
  assert.throws(() => checklistCounts(source + "\n- [ ] F1 — duplicate"), /duplicate/);
  assert.throws(() => checklistCounts("- [x] F1 — invalid"), /invalid checklist state/);
});

test("the audit reads a committed checklist larger than one mebibyte", { timeout: AUDIT_CASE_LIMIT_MS }, async (t) => {
  // The default output limit of execFileSync is 1 MiB, so a checklist larger than that is used.
  const english = `- [o] G1 — ${"x".repeat(1100000)}\n`;
  const korean = `- [o] G1 — ${"가".repeat(400000)}\n`;
  const result = await check(t, english, korean, english);
  assert.equal(result.status, 0, result.stderr);
});

test("checklist permits retiring a completed entry when paired changelogs record why it was misclassified", { timeout: AUDIT_CASE_LIMIT_MS }, async (t) => {
  const retirement = {
    english: "- Retired checklist entry `G1`: it recorded an agent work rule, not project work.",
    korean: "- 체크리스트 항목 `G1` 폐기: 프로젝트 작업이 아니라 에이전트 업무 규칙을 기록한 항목이었다.",
  };
  const previous = "- [o] G1 — procedural rule\n";
  const result = await check(t, "- [~] G2 — task. Remains: tests.\n", "- [~] G2 — 작업 남은 것: 시험.\n", previous, retirement);
  assert.equal(result.status, 0, result.stderr);
});

test("completed checklist items cannot be removed without a paired retirement record", { timeout: AUDIT_CASE_LIMIT_MS }, async (t) => {
  const result = await check(t, "- [~] G2 — task. Remains: tests.\n", "- [~] G2 — 작업 남은 것: 시험.\n", "- [o] G1 — completed\n");
  assert.notEqual(result.status, 0, "documentation audit accepted an undocumented removal");
  assert.match(result.stderr, /completed checklist item G1 must remain complete/);
});

test("open, active and blocked checklist items cannot be removed without a paired retirement record", { timeout: AUDIT_CASE_LIMIT_MS }, async (t) => {
  for (const state of [" ", "~", "!"]) {
    const result = await check(t, "- [~] G2 — task. Remains: tests.\n", "- [~] G2 — 작업 남은 것: 시험.\n", `- [${state}] G1 — open work\n- [~] G2 — task. Remains: tests.\n`);
    assert.notEqual(result.status, 0, `documentation audit accepted the removal of a [${state}] item`);
    assert.match(result.stderr, /open checklist item G1 was removed; record its completion or closure, or retire it/);
  }
});

test("checklist permits an explicitly blocked item with a cause and retry condition", { timeout: AUDIT_CASE_LIMIT_MS }, async (t) => {
  const english = "- [!] G1 — blocked. Cause: the process is active. Retry when: the process exits.\n";
  const korean = "- [!] G1 — 보류. 원인: 프로세스가 실행 중이다. 재시도 조건: 프로세스가 종료된다.\n";
  const result = await check(t, english, korean);
  assert.equal(result.status, 0, result.stderr);
});

for (const [name, english, korean] of [
  ["missing cause", "- [!] G1 — blocked. Retry when: available.\n", "- [!] G1 — 보류. 원인: 이유. 재시도 조건: 가능할 때.\n"],
  ["empty cause", "- [!] G1 — blocked. Cause: . Retry when: available.\n", "- [!] G1 — 보류. 원인: 이유. 재시도 조건: 가능할 때.\n"],
  ["missing retry condition", "- [!] G1 — blocked. Cause: unavailable.\n", "- [!] G1 — 보류. 원인: 이유. 재시도 조건: 가능할 때.\n"],
  ["empty retry condition", "- [!] G1 — blocked. Cause: unavailable. Retry when: .\n", "- [!] G1 — 보류. 원인: 이유. 재시도 조건: 가능할 때.\n"],
]) {
  test(`checklist rejects [!] with ${name}`, { timeout: AUDIT_CASE_LIMIT_MS }, async (t) => {
    const result = await check(t, english, korean);
    assert.notEqual(result.status, 0, "documentation audit accepted an incomplete blocked record");
    assert.match(result.stderr, /blocked checklist item .* requires/);
  });
}

// [-] is an item closed because a failure observed once was not reproduced after the set attempts. The attempts must be recorded, and after closing the item
// is not reopened; when the failure occurs again, a new linked ID is opened.
test("checklist permits an item closed as not reproduced with the record of its attempts", { timeout: AUDIT_CASE_LIMIT_MS }, async (t) => {
  const english = "- [-] G1 — failed once. Not reproduced: three full runs, one under load.\n";
  const korean = "- [-] G1 — 한 번 실패했다. 재현되지 않음: 전체 실행 세 번, 한 번은 부하에서.\n";
  const result = await check(t, english, korean);
  assert.equal(result.status, 0, result.stderr);
});

test("checklist permits a platform-excluded item only with a named unavailable platform and unverified result", { timeout: AUDIT_CASE_LIMIT_MS }, async (t) => {
  const english = "- [-] F83-1 — Platform excluded: Windows runtime unavailable; startup behavior is unverified.\n";
  const korean = "- [-] F83-1 — 플랫폼 범위 제외: Windows runtime 환경이 없어 시작 동작은 미검증이다.\n";
  const accepted = await check(t, english, korean);
  assert.equal(accepted.status, 0, accepted.stderr);

  for (const [name, e, k] of [
    ["no named platform", "- [-] F83-1 — Platform excluded: runtime unavailable; behavior is unverified.\n", "- [-] F83-1 — 플랫폼 범위 제외: runtime 환경이 없어 동작은 미검증이다.\n"],
    ["no exclusion reason", "- [-] F83-1 — Platform excluded: Windows behavior is unverified.\n", "- [-] F83-1 — 플랫폼 범위 제외: Windows 동작은 미검증이다.\n"],
    ["no unverified result", "- [-] F83-1 — Platform excluded: Windows runtime is unavailable.\n", "- [-] F83-1 — 플랫폼 범위 제외: Windows runtime 환경이 없다.\n"],
  ]) {
    const rejected = await check(t, e, k);
    assert.notEqual(rejected.status, 0, `${name} was accepted`);
  }
});

test("checklist permits a fully specified unavailable-evidence record in both translations", { timeout: AUDIT_CASE_LIMIT_MS }, async (t) => {
  const english = "- [-] G1 — Evidence unavailable: Scope: the historical callback assertion. Evidence: retained runs pass, but the first run dump is absent. Result: Unverified because the original event cannot be inspected. Follow-up when: the original run artifact is recovered.\n";
  const korean = "- [-] G1 — 근거 복구 불가: 범위: 과거 callback assertion. 근거: 보존 실행은 통과했으나 최초 실행 dump는 없다. 결과: 미검증, 최초 event를 확인할 수 없다. 후속 조건: 최초 실행 artifact를 복구할 때.\n";
  const result = await check(t, english, korean);
  assert.equal(result.status, 0, result.stderr);
});

for (const [name, english, korean, expectedError] of [
  ["missing record", "- [-] G1 — failed once.\n", "- [-] G1 — 한 번 실패했다. 재현되지 않음: 세 번.\n", /docs\/features\.md:1: closed checklist item G1 requires a nonempty Closed: reason, a nonempty Not reproduced record or a complete Platform excluded record/],
  ["empty record", "- [-] G1 — failed once. Not reproduced: .\n", "- [-] G1 — 한 번 실패했다. 재현되지 않음: 세 번.\n", /docs\/features\.md:1: closed checklist item G1 requires a nonempty Closed: reason, a nonempty Not reproduced record or a complete Platform excluded record/],
  ["missing Korean record", "- [-] G1 — failed once. Not reproduced: three runs.\n", "- [-] G1 — 한 번 실패했다.\n", /docs\/features\.ko\.md:1: closed checklist item G1 requires a nonempty Closed: reason, a nonempty 재현되지 않음 record or a complete 플랫폼 범위 제외 record/],
]) {
  test(`checklist rejects [-] with ${name}`, { timeout: AUDIT_CASE_LIMIT_MS }, async (t) => {
    const result = await check(t, english, korean);
    assert.notEqual(result.status, 0, "documentation audit accepted a closed item without its attempts");
    assert.match(result.stderr, expectedError);
  });
}

test("an item closed as not reproduced cannot reopen", { timeout: AUDIT_CASE_LIMIT_MS }, async (t) => {
  const previous = "- [-] G1 — failed once. Not reproduced: three runs.\n";
  const result = await check(t, "- [~] G1 — failed again. Remains: tests.\n", "- [~] G1 — 다시 실패했다 남은 것: 시험.\n", previous);
  assert.notEqual(result.status, 0, "a closed item was reopened");
  assert.match(result.stderr, /closed checklist item G1 must remain closed/);
});

for (const updated of ["- [~] G1 — reopened. Remains: tests.\n", "- [~] G1-1 — replaced. Remains: tests.\n"]) {
  test(`checklist preserves completed scope: ${updated.trim()}`, { timeout: AUDIT_CASE_LIMIT_MS }, async (t) => {
    const result = await check(t, updated, updated, "- [o] G1 — completed\n");
    assert.notEqual(result.status, 0, "completed task was reopened or removed");
    assert.match(result.stderr, /completed checklist item G1/);
  });
}
for (const [name, english, korean, reason] of [
  ["duplicate IDs", "- [o] G1 — one\n- [ ] G1 — two\n", "- [o] G1 — 하나\n- [ ] G1 — 둘\n", "duplicate"],
  ["invalid states", "- [x] G1 — done\n", "- [x] G1 — 완료\n", "invalid checklist state"],
  ["different states", "- [o] G1 — done\n", "- [~] G1 — 작업 남은 것: 시험.\n", "checklist translations differ"],
  ["different ordering", "- [ ] G1 — first\n- [ ] G2 — second\n", "- [ ] G2 — 둘\n- [ ] G1 — 하나\n", "checklist translations differ"],
  ["different nested states", "- [~] G1 — first. Remains: tests.\n  - [o] nested\n", "- [~] G1 — 하나 남은 것: 시험.\n  - [ ] 하위\n", "checklist translations differ"],
  ["different nesting", "- [~] G1 — first. Remains: tests.\n  - [o] nested\n", "- [~] G1 — 하나 남은 것: 시험.\n- [o] 하위\n", "checklist translations differ"],
]) {
  test(`checklist rejects ${name}`, { timeout: AUDIT_CASE_LIMIT_MS }, async (t) => {
    const result = await check(t, english, korean);
    assert.notEqual(result.status, 0, "documentation audit accepted an invalid checklist");
    assert.match(result.stderr, new RegExp(reason));
  });
}

test("checklist translations with the same identifiers, ordering, nesting, and states pass when their labels differ", () => {
  assert.deepEqual(checkChecklistTranslations("- [o] G1 — done\n", "- [o] G1 — 완료\n"), []);
});

const englishLog = "# Changelog\n\n## Unreleased\n\n- F1-2: changed `a.js`.\n- Added `b`.\n\n## 2026-09-22\n\n- G3: done.\n";
const koreanLog = "# 변경 기록\n\n## 미배포\n\n- F1-2: `a.js`를 바꿨다.\n- `b`를 추가했다.\n\n## 2026-09-22\n\n- G3: 완료했다.\n";

test("changelog translations with the same sections, entries, identifiers, and code pass", () => {
  assert.deepEqual(checkChangelogTranslations(englishLog, koreanLog), []);
});

test("a missing, reordered, or altered changelog translation fails", () => {
  const missing = koreanLog.replace("- `b`를 추가했다.\n", "");
  assert.match(checkChangelogTranslations(englishLog, missing).join("\n"), /has 2 entries and its translation 1/);
  const reordered = koreanLog.replace("- F1-2: `a.js`를 바꿨다.\n- `b`를 추가했다.\n", "- `b`를 추가했다.\n- F1-2: `a.js`를 바꿨다.\n");
  assert.match(checkChangelogTranslations(englishLog, reordered).join("\n"), /entry 1 differs/);
  const altered = koreanLog.replace("`a.js`", "`a.ts`");
  assert.match(checkChangelogTranslations(englishLog, altered).join("\n"), /entry 1 differs/);
  const noSection = koreanLog.replace("## 2026-09-22\n\n", "");
  assert.match(checkChangelogTranslations(englishLog, noSection).join("\n"), /2 and 1 sections/);
  assert.match(checkChangelogTranslations("# Changelog\n\n- early\n", koreanLog).join("\n"), /entry before the first section heading/);
});

test("the documentation audit rejects a specification that cites a checklist ID", { timeout: AUDIT_CASE_LIMIT_MS }, async (t) => {
  const result = await check(t, "- [~] G1 — task. Remains: tests.\n", "- [~] G1 — 작업 남은 것: 시험.\n", "", undefined, {
    "docs/spec/fixture.md": "# Contract\n\n[한국어](fixture.ko.md)\n\nThe service reconnects at once (V5-106).\n",
    "docs/spec/fixture.ko.md": "# 계약\n\n[English](fixture.md)\n\n서비스는 즉시 다시 연결한다(V5-106).\n",
  });
  assert.notEqual(result.status, 0, "documentation audit accepted a checklist ID in a specification");
  assert.match(result.stderr, /docs\/spec\/fixture\.md:5: specification cites checklist ID V5-106/);
});

test("a specification that cites a checklist ID is rejected", () => {
  const text = "# Contract\n\nThe service reconnects at once (V5-106).\nNested work is tracked in V5-117-1-3 and G1.4-14-3.\nA plain contract line.\n";
  assert.deepEqual(checkSpecificationIds(text, "docs/spec/fixture.md"), [
    "docs/spec/fixture.md:3: specification cites checklist ID V5-106",
    "docs/spec/fixture.md:4: specification cites checklist ID V5-117-1-3",
    "docs/spec/fixture.md:4: specification cites checklist ID G1.4-14-3",
  ]);
  assert.deepEqual(checkSpecificationIds("Version 1.2-beta and UTF-8 text.\n", "docs/spec/fixture.md"), []);
});

test("check-docs fails on a conflict marker in a document or a source file and names the file and the line", { timeout: AUDIT_CASE_LIMIT_MS }, async (t) => {
  const [open, close] = ["<".repeat(7), ">".repeat(7)];
  const result = await check(t, "- [~] G1 — task. Remains: tests.\n", "- [~] G1 — 작업 남은 것: 시험.\n", "", undefined, {
    "guide.md": `one\n${open} HEAD\ntwo\n=======\nthree\n${close} main\n`,
    "guide.ko.md": "하나\n",
    "source.mjs": `const a = 1;\n${close} main\n`,
    ".gitignore": "ignored.mjs\n",
    "ignored.mjs": `${open} HEAD\n`,
    "image.bin": Buffer.concat([Buffer.from([0]), Buffer.from(`\n${open} HEAD\n`)]),
    "inline.mjs": `const text = "${open} HEAD";\n`,
  });
  assert.equal(result.status, 1, result.stdout);
  const errors = result.stderr.split("\n").filter((line) => line.includes("conflict marker")).sort();
  assert.deepEqual(errors, ["guide.md:2: a conflict marker", "guide.md:6: a conflict marker", "source.mjs:2: a conflict marker"]);
});

test("check-docs fails on a section reference of a source, a message or a text whose document or anchor is missing", { timeout: AUDIT_CASE_LIMIT_MS }, async (t) => {
  // The fixture names its folder through `docs`, so this file holds no reference to a document of the repository.
  const docs = "docs";
  const guide = "# Guide\n\n## Test parity\n\n<a id=\"following\"></a>The view follows the files.\n";
  const result = await check(t, "- [~] G1 — task. Remains: tests.\n", "- [~] G1 — 작업 남은 것: 시험.\n", "", undefined, {
    [`${docs}/guide.md`]: guide,
    [`${docs}/guide.ko.md`]: "# 안내\n\n## 테스트 동등성\n",
    "source.mjs": `// Runs each test (${docs}/guide.md#test-parity) and follows (${docs}/guide.md#following).\n`
      + `// Runs each test (${docs}/guide.md#test-runner).\nthrow new Error("see ${docs}/gone.md#usage");\n`,
    "notes.md": `The runner (\`${docs}/guide.md#test-runner\`) and the 안내는 \`${docs}/guide.ko.md#테스트-동등성\`이 정한다.\n`
      + `The [guide](${docs}/guide.md#test-parity) and packages/kit/${docs}/other.md#anything.\n`,
    "notes.ko.md": `참고 ${docs}/guide.ko.md#테스트-동등성이 정한다.\n`,
  });
  assert.equal(result.status, 1, result.stdout);
  const errors = result.stderr.split("\n").filter((line) => line.includes(` ${docs}/`)).sort();
  assert.deepEqual(errors, [
    `notes.ko.md:1: missing heading ${docs}/guide.ko.md#테스트-동등성이`,
    `notes.md:1: missing heading ${docs}/guide.md#test-runner`,
    `source.mjs:2: missing heading ${docs}/guide.md#test-runner`,
    `source.mjs:3: missing document ${docs}/gone.md#usage`,
  ]);
});

test("check-docs reads a link after a backtick that no run of its block closes", { timeout: AUDIT_CASE_LIMIT_MS }, async (t) => {
  const result = await check(t, "- [~] G1 — task. Remains: tests.\n", "- [~] G1 — 작업 남은 것: 시험.\n", "", undefined, {
    "guide.md": "# Guide\n\n- The `open quote of an item.\n- The [runner](missing.md) and `a span` and ``a `quoted` span``.\n",
    "guide.ko.md": "# 안내\n",
  });
  assert.equal(result.status, 1, result.stdout);
  assert.deepEqual(result.stderr.split("\n").filter((line) => line.includes("missing")), ["guide.md: missing link target missing.md"]);
});

test("check-docs passes a text that holds no conflict marker at the start of a line", { timeout: AUDIT_CASE_LIMIT_MS }, async (t) => {
  const result = await check(t, "- [~] G1 — task. Remains: tests.\n", "- [~] G1 — 작업 남은 것: 시험.\n", "", undefined, { "heading.md": "Title\n=======\n", "heading.ko.md": "제목\n=======\n" });
  assert.equal(result.status, 0, result.stderr);
});

// Documents state actions with literal verbs (F1036, F1061): the Korean verb stems U+B2FF and U+C9D3 (to build) and the figurative reach, drive and talk to are reported with their line,
// and code spans, code blocks and the Windows drive form are not.
test("auditFigurativeVerbs reports the figurative verbs outside code", () => {
  const source = [
    "The message reaches the agent.",
    "이 경로는 application에 닿는다.",
    "apply는 그 tree를 짓는다.",
    "거짓, 몸짓, 꼭짓점, 1초 남짓, 짝을 짓고, 이름 짓는, 관련짓는다는 그대로 둔다.",
    "The test drives the window.",
    "The page talks to the host.",
    "The test `records-reach-the-class-frame` passes.",
    "```",
    "reach",
    "```",
    "The `/<letter>:` (drive form) prefix is refused.",
    "The message is delivered to the agent.",
  ].join("\n");
  assert.deepEqual(auditFigurativeVerbs(source, "docs/a.md"), [
    "docs/a.md:1: figurative verb reaches; state the literal action",
    "docs/a.md:2: figurative verb 닿는다; state the literal action",
    "docs/a.md:3: figurative verb 짓는다; state the literal action",
    "docs/a.md:5: figurative verb drives; state the literal action",
    "docs/a.md:6: figurative verb talks to; state the literal action",
  ]);
});

test("an ended item that moves to the checklist of a release stays complete", { timeout: AUDIT_CASE_LIMIT_MS }, async (t) => {
  const result = await check(t, "- [ ] G2 — open\n", "- [ ] G2 — 열림\n", "- [ ] G2 — open\n- [o] G1 — done\n", undefined, {
    "docs/features/v0.0.61/features.md": "# Features of v0.0.61\n\n[한국어](features.ko.md)\n\n- [o] G1 — done\n",
    "docs/features/v0.0.61/features.ko.md": "# v0.0.61의 기능\n\n[English](features.md)\n\n- [o] G1 — 완료\n",
  });
  assert.doesNotMatch(result.stderr, /completed checklist item G1 must remain complete/);
});
