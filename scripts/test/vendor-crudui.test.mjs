// 폼 라이브러리를 묶어 넣는 스크립트가 출처를 정할 수 없는 체크아웃을 쓰기 전에 거부하는지 검사한다.
import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import test from "node:test";

const script = fileURLToPath(new URL("../vendor-crudui.mjs", import.meta.url));
const run = (...args) => spawnSync(process.execPath, [script, ...args], { encoding: "utf8", timeout: 20000 });

/** 파일 하나를 커밋한 git 저장소. */
function checkout(t) {
  const dir = mkdtempSync(join(tmpdir(), "soksak-vendor-crudui-"));
  t.after(() => rmSync(dir, { recursive: true }));
  const git = (...args) => execFileSync("git", ["-C", dir, ...args], { encoding: "utf8" });
  git("init", "-q");
  writeFileSync(join(dir, "package.json"), "{}\n");
  git("add", "package.json");
  git("-c", "user.name=check", "-c", "user.email=check@example.invalid", "commit", "-q", "-m", "initial");
  return dir;
}

test("the vendor script requires a checkout", { timeout: 30000 }, () => {
  const result = run();
  assert.notEqual(result.status, 0);
  assert.match(result.stderr, /usage: node scripts\/vendor-crudui\.mjs <crudui checkout>/);
});

test("the vendor script refuses a checkout with uncommitted changes", { timeout: 30000 }, (t) => {
  const dir = checkout(t);
  writeFileSync(join(dir, "package.json"), "{\"changed\": true}\n");
  const result = run(dir);
  assert.notEqual(result.status, 0);
  assert.match(result.stderr, /has uncommitted changes/);
});

test("the vendor script refuses a checkout whose packages are not built", { timeout: 30000 }, (t) => {
  const dir = checkout(t);
  const result = run(dir);
  assert.notEqual(result.status, 0);
  assert.match(result.stderr, /generator-core\/dist\/index\.mjs is missing: build the core input/);
});
