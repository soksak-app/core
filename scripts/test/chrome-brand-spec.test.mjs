// The logo of the title bar from the spec (F1987-7.17): chromeBrand of docs/spec/components/menu.json draws the logo in every workbench
// inside its generated block. The image icon that the block draws through, mygo drawImageIcon and gpuikit ImageIcon, is the icon runtime
// of the workbench for any declared icon of the shape image, as iconMarkup is on the page (mygo draws the logo of the project home through
// it too), so the inventory names only the generated
// block in each host.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const read = (path) => readFileSync(join(REPOSITORY, path), "utf8");

test("the inventory names only the generated chromeBrand in each workbench", () => {
  const part = JSON.parse(read("docs/spec/component-inventory.json")).parts.find((each) => each.name === "chromeBrand");
  assert.deepEqual(part.mygo, [{ file: "packages/workbench-mygo/src/components_chrome.go", symbol: "chromeBrand" }]);
  assert.deepEqual(part.gpuikit, [{ file: "packages/workbench-gpuikit/src/components_chrome.rs", symbol: "ChromeBrand" }]);
});

test("the image icon stays the icon runtime that the logo of the project home shares", () => {
  assert.match(read("packages/workbench-mygo/src/components_home.go"), /func \(s \*Shell\) homeLogo\([^)]*\) ui\.Element \{\n\treturn ui\.Box\(c\)[^\n]*\n\t\ts\.drawImageIcon\(/);
  assert.match(read("packages/workbench-gpuikit/src/components.rs"), /pub struct ImageIcon \{/);
});
