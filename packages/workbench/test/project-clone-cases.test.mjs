// The shared cases of the clone of a git address that the project home imports (docs/spec/cases/project-clone.json,
// docs/spec/projects.md#project-folder): the address and the target of the clone, or the refusal of the address.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";
import { pageMarkup } from "./support/page-markup.mjs";

const cases = JSON.parse(readFileSync(new URL("../../../docs/spec/cases/project-clone.json", import.meta.url), "utf8"));

// The page of the window is drawn in this document, which the plane reads at its import (plane.js).
const dom = new JSDOM(pageMarkup(), { url: "http://localhost/" });
dom.window.matchMedia = (query) => ({ media: query, matches: true, addEventListener: () => {}, removeEventListener: () => {} });
globalThis.window = dom.window;
globalThis.document = dom.window.document;
globalThis.location = dom.window.location;
globalThis.getComputedStyle = dom.window.getComputedStyle.bind(dom.window);
globalThis.CSS = dom.window.CSS;

const { cloneTarget, repositoryName } = await import("../home.js");

// contract: project.clone.target-and-refusals
test("each shared project clone case gives the target or the refusal of its address", () => {
  for (const item of cases.addresses) {
    if (item.target !== undefined) {
      const { address, name } = repositoryName(item.address);
      assert.deepEqual({ address, target: cloneTarget(cases.destination, name) }, { address: item.address.trim(), target: item.target }, item.name);
    } else {
      assert.throws(() => repositoryName(item.address), { message: item.error }, item.name);
    }
  }
});
