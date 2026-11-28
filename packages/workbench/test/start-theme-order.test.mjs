// A project that the start opens draws its own theme: the connected settings send the common theme, and the activation of the project
// (projects.js, the call of beginSettings) sends the theme of the project to the host (docs/spec/native-surfaces.md#view-surfaces).
import assert from "node:assert/strict";
import test from "node:test";
import { JSDOM } from "jsdom";
import { selectPageWire } from "@soksak/runtime";

test("the project that a start opens sends its own theme to the host", { timeout: 5000 }, async () => {
  const dom = new JSDOM("<html></html>");
  globalThis.document = dom.window.document;
  const wire = selectPageWire("settings-project-theme-start");
  try {
    const settings = await import("../settings.js");
    const memory = {
      common: { theme: "midnight" },
      projects: [{ id: "prj-one", root: "/work/one", settings: { theme: "mist" } }],
    };
    await settings.connectSettings({
      snapshot: async () => structuredClone(memory),
      settings: async () => {},
      onChange: () => () => {},
    });
    settings.beginSettings(structuredClone(memory), "prj-one");
    await new Promise((resolve) => setImmediate(resolve));
    await wire.finish();
  } finally {
    dom.window.close();
    delete globalThis.document;
  }
});
