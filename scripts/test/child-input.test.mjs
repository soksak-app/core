// Verifies that a child process reads a large standard input whole from scripts/child-input.mjs, that its end is reported as
// spawnSync and execFileSync of Node report it, and that no script gives a child its input through a socket.
import test from "node:test";
import assert from "node:assert/strict";
import { createHash, randomBytes } from "node:crypto";
import { execFileSync, spawnSync } from "node:child_process";
import { readFileSync, readdirSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { execWithInput, spawnWithInput } from "../child-input.mjs";

const SCRIPTS = new URL("../", import.meta.url).pathname;
const node = (source) => ["-e", source];
const left = () => readdirSync(tmpdir()).filter((name) => name.startsWith("soksak-child-input-"));

test("a child reads 20 MB of input byte for byte", () => {
  const input = randomBytes(20 * 1024 * 1024);
  const output = execWithInput(process.execPath, node("process.stdin.pipe(process.stdout)"), { input, maxBuffer: 1 << 26 });
  assert.equal(output.length, input.length);
  assert.equal(createHash("sha256").update(output).digest("hex"), createHash("sha256").update(input).digest("hex"));
  const done = spawnWithInput(process.execPath, node("process.stdin.pipe(process.stdout)"), { input, maxBuffer: 1 << 26 });
  assert.deepEqual([done.status, done.stdout.equals(input)], [0, true]);
  assert.deepEqual(left(), []);
});

test("a failed child gives the error of execFileSync: its message, status, output and errors", () => {
  const args = node("process.stdin.resume(); process.stdin.on('end', () => { console.log('out'); console.error('err'); process.exitCode = 3; })");
  const options = { input: "x", encoding: "utf8" };
  const caught = (run) => { try { run(); } catch (error) { return [error.message, error.status, error.signal, error.stdout, error.stderr]; } return null; };
  const want = caught(() => execFileSync(process.execPath, args, { ...options, stdio: ["pipe", "pipe", "pipe"] }));
  assert.equal(want[1], 3);
  assert.deepEqual(caught(() => execWithInput(process.execPath, args, { ...options, errors: "pipe" })), want);
  assert.deepEqual(left(), []);
});

test("an input that is absent is empty, as in spawnSync", () => {
  const args = node("process.stdin.pipe(process.stdout)");
  assert.equal(execWithInput(process.execPath, args, { input: undefined, encoding: "utf8" }), "");
  assert.equal(spawnWithInput(process.execPath, args, { encoding: "utf8" }).status, 0);
});

test("a program that is missing and an output over maxBuffer fail with the code of spawnSync", () => {
  const code = (run) => { try { run(); } catch (error) { return error.code; } return null; };
  assert.equal(code(() => execWithInput("soksak-no-program", [], { input: "x" })), "ENOENT");
  const loud = node("process.stdout.write('x'.repeat(100000))");
  assert.equal(code(() => execWithInput(process.execPath, loud, { input: "", maxBuffer: 10 })), "ENOBUFS");
  assert.equal(spawnWithInput(process.execPath, loud, { input: "", maxBuffer: 10 }).error.code, spawnSync(process.execPath, loud, { input: "", maxBuffer: 10 }).error.code);
});

test("the error output of a child reaches the error output of the caller unless it keeps it", () => {
  const source = (errors) => `import { execWithInput } from ${JSON.stringify(new URL("../child-input.mjs", import.meta.url).href)};
    execWithInput(process.execPath, ["-e", "console.error('from the child')"], { input: "x"${errors} });`;
  const errorsOf = (errors) => spawnSync(process.execPath, ["--input-type=module", "-e", source(errors)], { encoding: "utf8" }).stderr;
  assert.equal(errorsOf(""), "from the child\n");
  assert.equal(errorsOf(', errors: "pipe"'), "");
});

test("no script gives a child its input through a socket: each call with an input is one of scripts/child-input.mjs", () => {
  const found = [];
  for (const name of readdirSync(SCRIPTS).filter((each) => each.endsWith(".mjs"))) {
    const text = readFileSync(join(SCRIPTS, name), "utf8");
    for (const call of text.matchAll(/\b(?:spawnSync|execFileSync|execSync)\((?:[^;]|\n)*?;/g)) {
      if (/[{,\s]input\s*[:,}]/.test(call[0])) found.push(`${name}:${text.slice(0, call.index).split("\n").length}`);
    }
  }
  assert.deepEqual(found, []);
});
