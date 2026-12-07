// The shared cases of core.settings.theme (docs/spec/cases/settings-theme.json, docs/spec/settings.md#values) run against the command of
// the page: each case begins the settings with its stored common settings and no selected project, runs core.settings.theme with the
// parameters of the case, and compares the refusal and the common settings that the host stores with the case.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";
import { pageMemorySaver } from "./support/memory-saver.mjs";
import { connectSettingsWithAppearance } from "./support/settings-connect.mjs";
import { pageMarkup } from "./support/page-markup.mjs";

const file = JSON.parse(readFileSync(new URL("../../../docs/spec/cases/settings-theme.json", import.meta.url), "utf8"));

// contract: settings.theme.writes-the-shape
test("every case of settings-theme.json stores the theme with its shape or refuses it", { timeout: 5000 }, async (t) => {
  const dom = new JSDOM(pageMarkup(), { url: "http://localhost/" });
  dom.window.matchMedia = (query) => ({ media: query, matches: true, addEventListener: () => {}, removeEventListener: () => {} });
  globalThis.window = dom.window;
  globalThis.document = dom.window.document;
  globalThis.getComputedStyle = dom.window.getComputedStyle.bind(dom.window);
  globalThis.CSS = dom.window.CSS;
  globalThis.addEventListener = dom.window.addEventListener.bind(dom.window);
  t.after(() => dom.window.close());
  const memory = { common: {}, projects: [], writes: 0 };
  const { beginSettings, connectSettings } = await import("../settings.js");
  await connectSettingsWithAppearance(t, connectSettings, {
    snapshot: async () => ({ common: structuredClone(memory.common), projects: [] }),
    settings: async (id, values) => {
      assert.equal(id, null, "a change of the common scope carries no project id");
      memory.common = { ...memory.common, ...values };
      memory.writes += 1;
    },
    onChange: () => () => {},
  });
  const { registry } = await import("../exposure.js");
  registry.declare("core", JSON.parse(readFileSync(new URL("../exposure.json", import.meta.url), "utf8")).exposes);
  const { installCoreExposure } = await import("../core-exposure.js");
  await installCoreExposure({
    memorySaver: await pageMemorySaver(),
    home: { state: () => null }, renames: { state: () => null }, chrome: () => null, drawn: async () => {},
  });
  for (const { name, settings, params, error, stored } of file.cases) {
    memory.common = structuredClone(settings);
    memory.writes = 0;
    beginSettings({ common: structuredClone(settings), projects: [] }, null);
    if (error !== null) {
      await assert.rejects(registry.run("core.settings.theme", params), { message: error }, name);
      assert.equal(memory.writes, 0, `${name}: a refused request was stored`);
    } else {
      await registry.run("core.settings.theme", params);
      assert.equal(memory.writes, 1, `${name}: the request was stored in ${memory.writes} writes`);
    }
    assert.deepEqual(memory.common, stored, name);
  }
});
