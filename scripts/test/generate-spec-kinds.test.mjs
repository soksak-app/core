// The kinds of the spec surface renderer (docs/spec/spec-renderer.md): the generator writes one drawer per generated component of mygo and
// gpuikit into spec_kinds.go and spec_kinds.rs, read from the signature that its own writer emits, so a plugin spec draws each component
// that core draws and no host draws a kind by hand. This test spawns nothing: it reads the spec and calls the writers of Go and Rust.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { SPEC_KIND_FILES, repositorySpec, specDrawerFindings, specKindFiles } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const files = specKindFiles(repositorySpec());
const go = files[SPEC_KIND_FILES.mygo];
const rust = files[SPEC_KIND_FILES.gpuikit];

test("the spec kind files are the files that the generator writes", () => {
  for (const [path, text] of Object.entries(files)) assert.equal(readFileSync(join(REPOSITORY, path), "utf8"), text, path);
});

test("every generated component of mygo and gpuikit has one drawer of its name", () => {
  for (const component of repositorySpec().filter((each) => each.family !== "room")) {
    assert.equal(go.split(`kinds[${JSON.stringify(component.name)}] = `).length, 2, `mygo ${component.name}`);
    assert.equal(rust.split(`kinds.insert(${JSON.stringify(component.name)}.into(), `).length, 2, `gpuikit ${component.name}`);
  }
});

test("a drawer of mygo calls the draw method with the element, the props and the event of the node", () => {
  assert.match(go, /\ts\.chromeAct\(c, n\.Expose, specCommand\(n, "press"\), specText\(n, "label"\), specText\(n, "icon"\), specParams\(n, "press"\)\)\n/);
  assert.match(go, /\ts\.statusBar\(c, n\.Expose, specAxis\(n, "size", 0\), specAxis\(n, "size", 1\), specLength\(n, "topLine"\), children\)\n/);
  assert.match(go, /\ts\.statusText\(c, n\.Expose, specText\(n, "text"\), specColor\(s, n, "color"\)\)\n/);
  assert.match(go, /\ts\.noticeProgressBar\(c, specFraction\(n, "fraction"\)\)\n/);
  assert.match(go, /\tstatusSpacer\(c\)\n/);
  assert.match(go, /specChoices\(n, "options"\), specNow\(n, "now"\), specFlag\(n, "disabled"\), specCommand\(n, "select"\), specSelect\(n\)\)/);
});

test("a drawer of gpuikit builds the component with the binder, the props, the press and the children of the node", () => {
  assert.match(rust, /ChromeAct::new\(\s*&binder,\s*n\.expose\.clone\(\),\s*spec_text\(n, "label"\),\s*spec_text\(n, "icon"\),\s*look,?\s*\)\s*\.on_press\(spec_press\(&press, n, "press"\)\)/);
  assert.match(rust, /NoticeHeading::new\(spec_text\(n, "text"\), look\)/);
  assert.match(rust, /\.named\(&binder, n\.expose\.clone\(\)\)/);
  assert.match(rust, /StatusBar::new\(\s*&binder,\s*n\.expose\.clone\(\),\s*spec_size\(n, "size"\),\s*spec_length\(n, "topLine"\),\s*look,?\s*\)\s*\.children\(children\)/);
  assert.match(rust, /\.on_choose\(spec_choose\(&press, n\)\)/);
});

test("only the renderer and the generated kinds hold drawers of a kind", () => {
  assert.deepEqual(specDrawerFindings(REPOSITORY), []);
  const planted = { "packages/workbench-mygo/src/chrome.go": "var x SpecDrawer\n", "packages/workbench-mygo/src/chrome_test.go": "var y SpecDrawer\n" };
  assert.deepEqual(specDrawerFindings(REPOSITORY, planted), [
    "packages/workbench-mygo/src/chrome.go: a SpecDrawer is written by hand; the drawers of the kinds come from scripts/generate-components.mjs",
  ]);
});
