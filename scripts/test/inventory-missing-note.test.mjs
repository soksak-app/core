// The warning of a sidebar plugin whose sections cannot be shown (the design .miss-note) is drawn as a notice of the notification path, a
// toast and an entry of the notice center (docs/spec/plugins.md#missing-plugins): it is no visible part of its own, so the inventory lists
// no sidebarMissingNote and the coverage counts none, and the sidebar shows the warning with the notice store, whose parts the inventory
// lists.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { INVENTORY } from "../component-coverage.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const read = (path) => readFileSync(join(REPOSITORY, path), "utf8");
const inventory = JSON.parse(read(INVENTORY));

test("the inventory lists no missing note of a sidebar, which is a notice", () => {
  assert.equal(inventory.parts.some((part) => part.name === "sidebarMissingNote"), false, "the inventory lists sidebarMissingNote");
});

test("the sidebar shows a missing plugin as a warning notice, drawn by the parts of the toast and the notice center", () => {
  const source = read("packages/workbench/sidebar-sections.js");
  const body = source.slice(source.indexOf("function reconcileMissing("));
  assert.match(body, /store\.show\(\{ kind: "warning"/, "reconcileMissing shows no warning notice");
  for (const name of ["toastBox", "noticeEntry"]) assert.ok(inventory.parts.some((part) => part.name === name), `the inventory lists no ${name}`);
});
