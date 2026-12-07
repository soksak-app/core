// The address and target rules of core.url.open (docs/spec/cli.md#opening-an-address), from the shared cases of
// docs/spec/cases/url-open.json that the mygo workbench and sok in Go and in Rust read too.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { parseUrlTarget, urlRefusal } from "../url-open.js";

const cases = JSON.parse(readFileSync(new URL("../../../docs/spec/cases/url-open.json", import.meta.url), "utf8"));

for (const entry of cases.targets) {
  test(`target ${JSON.stringify(entry.target)} ${entry.refused ? "is refused" : "parses"}`, () => {
    if (entry.refused) assert.throws(() => parseUrlTarget(entry.target), { message: `target ${entry.target}: ${entry.refused}` });
    else assert.deepEqual(parseUrlTarget(entry.target), entry.parsed);
  });
}

for (const entry of cases.addresses) {
  test(`address ${JSON.stringify(entry.url)} is ${entry.accepted ? "accepted" : "refused"}`, () => {
    assert.equal(urlRefusal(entry.url), entry.accepted ? null : `${entry.url} is not an http or https address`);
  });
}

test("an absent target is the target modal and an address of more than 8192 characters is refused", () => {
  assert.deepEqual(parseUrlTarget(undefined), parseUrlTarget("modal"));
  const long = `https://example.com/${"a".repeat(8192)}`;
  assert.equal(urlRefusal(long), `${long} is not an http or https address`);
});
