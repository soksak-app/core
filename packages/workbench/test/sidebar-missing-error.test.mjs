// A refused or a requires plugin of a sidebar section is an error of the one error path, not a warning notice: the error has the place
// `sidebar <sidebar> plugin <id>` and the text of the state, and no warning entry stands for it (docs/spec/plugins.md#missing-plugins).
import assert from "node:assert/strict";
import test from "node:test";
import { JSDOM } from "jsdom";

const dom = new JSDOM('<body><div id="plane"></div></body>', { url: "https://example.test/" });
globalThis.window = dom.window;
globalThis.document = dom.window.document;
globalThis.ErrorEvent = dom.window.ErrorEvent;
globalThis.dispatchEvent = (event) => dom.window.dispatchEvent(event);

const { registry } = await import("../exposure.js");
const { readFileSync } = await import("node:fs");
registry.declare("core", JSON.parse(readFileSync(new URL("../exposure.json", import.meta.url), "utf8")).exposes);
const { registerPlugin, registerSection } = await import("../registry.js");
const { drawSet } = await import("../sidebar-sections.js");
const { setPluginRows } = await import("../missing-plugins.js");
const { notificationStore } = await import("../tab-reports.js");
const { errorToasts } = await import("../shown-errors.js");

registerPlugin({ id: "probe", name: "Probe", mark: "p", svg: "<path/>", ink: null, background: null, drop: null, surface: () => null });
const composition = { kind: "view", page: "ui/tree.html" };
registerSection({ actions: [], id: "probe.tree", name: "Tree", composition, height: "fill", plugin: "probe",
  surface: (surfaceId, start) => ({ composition, surfaceId, pluginId: "probe", declarations: {}, sidecars: [], diagnostics: null,
    unload: false, params: null, section: start }) });

const windowContext = { space: "spc-mmmmmm", orientation: "horizontal", window: true, statusText: "왼쪽 창 사이드바" };

function sidebar() {
  const container = document.createElement("div");
  container.className = "set";
  document.getElementById("plane").append(container);
  return container;
}

test("a refused plugin of a sidebar section is an error of its sidebar place, and no warning entry stands for it", () => {
  setPluginRows(() => [{ id: "refd", name: "Refd", state: "refused", latest: null }]);
  drawSet(sidebar(), "win-refused", { id: "list", title: "List", layout: "list", sections: ["refd.a", "probe.tree"] }, windowContext, null);
  const text = errorToasts(document).text("sidebar win-refused plugin refd");
  assert.equal(text, "플러그인을 불러오지 못해 섹션 1개를 못 보여 준다.", "the refused plugin is an error of the place sidebar win-refused plugin refd");
  assert.equal(notificationStore().entries().some((e) => e.kind === "warning" && e.title === "refd(refd)"), false, "the refused plugin has no warning entry");
});

test("a requires plugin of a sidebar section is an error of its sidebar place, and no warning entry stands for it", () => {
  setPluginRows(() => [{ id: "needs", name: "Needs", state: "requires", latest: null }]);
  drawSet(sidebar(), "win-requires", { id: "list", title: "List", layout: "list", sections: ["needs.a", "needs.b", "probe.tree"] }, windowContext, null);
  assert.equal(errorToasts(document).text("sidebar win-requires plugin needs"), "플러그인을 불러오지 못해 섹션 2개를 못 보여 준다.",
    "the requires plugin is an error of the place sidebar win-requires plugin needs");
});
