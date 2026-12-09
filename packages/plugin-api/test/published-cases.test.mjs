// The published contract cases of the plugin API are the cases of the core specification: each published folder holds the same files
// with the same bytes as its folder in docs/spec/cases, and no other file (docs/spec/cases/sidecars, docs/spec/cases/layout). The page
// wire cases published under contract/page-wire are the listed files of docs/spec/cases/page-wire: the tab report and notify cases of
// the view calls, and the exposure registration, forward and disposal cases that a stand-in of the tab host and the exposure port answers.
import assert from "node:assert/strict";
import { existsSync, readdirSync, readFileSync } from "node:fs";
import test from "node:test";

// Each pair is [published folder of this package, case folder of the specification]. Each folder is a relative path from this test file,
// written as a literal of the `../` form, so the boundary check reads the case folder of the specification from the source.
const PUBLISHED = [
  ["packages/plugin-api/contract/sidecars", "../contract/sidecars/", "docs/spec/cases/sidecars", "../../../docs/spec/cases/sidecars/"],
  ["packages/plugin-api/contract/layout", "../contract/layout/", "docs/spec/cases/layout", "../../../docs/spec/cases/layout/"],
];

function filesOf(folder, label) {
  return readdirSync(new URL(folder, import.meta.url), { withFileTypes: true })
    .map((entry) => {
      assert.ok(entry.isFile(), `${label}/${entry.name} must be a regular file`);
      return entry.name;
    })
    .sort();
}

for (const [published, publishedPath, source, sourcePath] of PUBLISHED) {
  test(`the published ${published} holds the files of ${source} with the same bytes`, () => {
    const sourceFiles = filesOf(sourcePath, source);
    assert.deepEqual(filesOf(publishedPath, published), sourceFiles, "the published files differ from the case files of the specification; run make create-published-cases");
    for (const name of sourceFiles) {
      const expected = readFileSync(new URL(`${sourcePath}${name}`, import.meta.url));
      const actual = readFileSync(new URL(`${publishedPath}${name}`, import.meta.url));
      assert.ok(expected.equals(actual), `${published}/${name} differs from ${source}/${name}; run make create-published-cases`);
    }
  });
}

// The plugin category list that the validator reads is the published copy of the case file of the specification.
test("the published plugin-categories.json is the case file of docs/spec/cases with the same bytes", () => {
  const expected = readFileSync(new URL("../../../docs/spec/cases/plugin-categories.json", import.meta.url));
  const actual = readFileSync(new URL("../contract/plugin-categories.json", import.meta.url));
  assert.ok(expected.equals(actual), "contract/plugin-categories.json differs from docs/spec/cases/plugin-categories.json");
});

// The text length cases that a plugin replays, such as the cut of the sender name of the terminal plugin, are the case file of
// docs/spec/cases with the same bytes (docs/spec/text-limits.md).
test("the published text-lengths.json is the case file of docs/spec/cases with the same bytes", () => {
  const published = new URL("../contract/text-lengths.json", import.meta.url);
  assert.ok(existsSync(published), "the plugin API publishes no contract/text-lengths.json; run make create-published-cases");
  const expected = readFileSync(new URL("../../../docs/spec/cases/text-lengths.json", import.meta.url));
  assert.ok(expected.equals(readFileSync(published)), "contract/text-lengths.json differs from docs/spec/cases/text-lengths.json; run make create-published-cases");
});

// The page wire cases that script the tab host calls (title, directory, footer, error and notify) and the exposure port calls (status and
// element registration, command registration, status watch and unwatch, command run, disposal) of a view.
const PAGE_WIRE = [
  "view-calls-tab-reports",
  "view-calls-tab-notify-keep",
  "view-calls-tab-notify-keep-refused",
  "view-calls-registered",
  "view-calls-registered-command",
  "view-calls-changed",
  "surface-view-exposure-register",
  "surface-view-dispose-registrations",
  "exposure-registry-no-timeout",
  "exposure-registry-change-refused",
  "exposure-registry-observation-ended",
];

test("the published page-wire cases are the listed case files of docs/spec/cases/page-wire, with the same bytes", () => {
  assert.deepEqual(filesOf("../contract/page-wire/"), PAGE_WIRE.map((name) => `${name}.json`).sort(), "the published page-wire files differ from the list; run make create-published-cases");
  for (const name of PAGE_WIRE) {
    const expected = readFileSync(new URL(`../../../docs/spec/cases/page-wire/${name}.json`, import.meta.url));
    const actual = readFileSync(new URL(`../../../packages/plugin-api/contract/page-wire/${name}.json`, import.meta.url));
    assert.ok(expected.equals(actual), `contract/page-wire/${name}.json differs from docs/spec/cases/page-wire/${name}.json; run make create-published-cases`);
  }
});

// The view wire case that the tab host stand-in needs for a refused tab title: the view reports a title that the host refuses.
test("the published view-wire case is the file of docs/spec/cases/view-wire, with the same bytes", () => {
  const name = "layout-probe-fixture-tab-report-refused.json";
  assert.deepEqual(filesOf("../contract/view-wire/"), [name], "the published view-wire files differ from the list");
  const expected = readFileSync(new URL(`../../../docs/spec/cases/view-wire/${name}`, import.meta.url));
  const actual = readFileSync(new URL(`../../../packages/plugin-api/contract/view-wire/${name}`, import.meta.url));
  assert.ok(expected.equals(actual), `contract/view-wire/${name} differs from docs/spec/cases/view-wire/${name}`);
});

// The status value cases of core: the values that core answers for core.grid and core.sessions in its fixtures, so a plugin view fixture
// feeds the values that core sends.
test("the published status value cases are the file of docs/spec/cases, with the same bytes", () => {
  const name = "status-values.json";
  const expected = readFileSync(new URL("../../../docs/spec/cases/status-values.json", import.meta.url));
  const actual = readFileSync(new URL(`../contract/${name}`, import.meta.url));
  assert.ok(expected.equals(actual), `contract/${name} differs from docs/spec/cases/${name}`);
});
