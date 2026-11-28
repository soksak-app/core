// The core pages are declared in settingsPages only, so a declaration whose rows member holds groups, the earlier second declaration of
// their rows, is refused with the file and the member (docs/spec/settings.md#declarations).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { checkRowsDeclaration } from "../settings-rows.js";

const declaration = JSON.parse(readFileSync(new URL("../workbench.json", import.meta.url), "utf8"));

test("a declaration with rows.groups is refused with the file and the member", () => {
  assert.doesNotThrow(() => checkRowsDeclaration(declaration));
  const earlier = { ...declaration, rows: { ...declaration.rows, groups: { behavior: [] } } };
  assert.throws(() => checkRowsDeclaration(earlier), { message: "workbench.json: rows.groups is not read; the core pages are declared in settingsPages" });
});
