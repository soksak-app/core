// Selecting a project whose settings change the theme sends that theme to the host through the install that apply uses
// (docs/spec/native-surfaces.md#view-surfaces). Its own file: the settings module is connected once per process.
import { JSDOM } from "jsdom";
import test from "node:test";
import { selectPageWire } from "@soksak/runtime";
test("selecting a project whose settings change the theme sends that theme to the host", { timeout: 5000 }, async () => {
  const dom = new JSDOM("<html></html>");
  globalThis.document = dom.window.document;
  const wire = selectPageWire("settings-project-select-theme");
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
    await settings.selectProject("prj-one");
    await new Promise((resolve) => setImmediate(resolve));
    await wire.finish();
  } finally {
    dom.window.close();
    delete globalThis.document;
  }
});

