// make create-published-cases mirrors the case folders of the specification into the contract folder of the plugin API with their
// subfolders, removes what the specification removed, and copies only the page-wire and view-wire files that the contract publishes.
import assert from "node:assert/strict";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import test from "node:test";
import { createPublishedCases } from "../create-published-cases.mjs";

const write = (path, text) => {
  mkdirSync(dirname(path), { recursive: true });
  writeFileSync(path, text);
};

test("the published cases mirror the case folders with their subfolders and copy the published wire files", { timeout: 10000 }, (t) => {
  const root = mkdtempSync(join(tmpdir(), "published-cases-"));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const cases = join(root, "cases");
  const contract = join(root, "contract");
  write(join(cases, "sidecars/fixture.go"), "package main\n");
  write(join(cases, "sidecars/platform/unix/system.go"), "//go:build unix\n");
  write(join(cases, "layout/case.json"), "{}\n");
  write(join(cases, "status-values.json"), "{\"a\":1}\n");
  write(join(cases, "page-wire/published.json"), "[1]\n");
  write(join(cases, "page-wire/unpublished.json"), "[2]\n");
  write(join(cases, "view-wire/view.json"), "[3]\n");
  write(join(contract, "sidecars/removed.go"), "package main\n");
  write(join(contract, "page-wire/published.json"), "old\n");
  write(join(contract, "view-wire/view.json"), "old\n");
  mkdirSync(join(contract, "layout"), { recursive: true });

  createPublishedCases(cases, contract);

  assert.equal(readFileSync(join(contract, "sidecars/platform/unix/system.go"), "utf8"), "//go:build unix\n");
  assert.equal(readFileSync(join(contract, "sidecars/fixture.go"), "utf8"), "package main\n");
  assert.equal(existsSync(join(contract, "sidecars/removed.go")), false);
  assert.equal(readFileSync(join(contract, "layout/case.json"), "utf8"), "{}\n");
  assert.equal(readFileSync(join(contract, "status-values.json"), "utf8"), "{\"a\":1}\n");
  assert.equal(readFileSync(join(contract, "page-wire/published.json"), "utf8"), "[1]\n");
  assert.equal(existsSync(join(contract, "page-wire/unpublished.json")), false);
  assert.equal(readFileSync(join(contract, "view-wire/view.json"), "utf8"), "[3]\n");
});
