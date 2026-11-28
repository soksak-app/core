// The meta line of the Use row ends with the contributions of the plugin, each as <point> <n> · <state label>, joined by " · "
// (docs/spec/settings.md#plugin-page).
import assert from "node:assert/strict";
import test from "node:test";
import { startSettingsTab, openSettingsTab } from "./support/settings-tab-window.mjs";

const SURFACE = { composition: { kind: "view", page: "ui/page.html", regions: [{ name: "page", kind: "document", input: "native" }], overlays: [] } };
const ctx = await startSettingsTab(null, {
  wireCase: "settings-use-contributions",
  setup: async () => {
    const { installEnvironment } = await import("../environment.js");
    const refused = installEnvironment({
      runtime: "runtime",
      workspace: { focus: "main", grid: { root: { card: "main", tabs: [{ plugin: "alpha", title: "알파" }] } } },
      sidebars: { sets: [], links: [] },
    }, { plugins: [
      { id: "alpha", package: "@fixture/alpha", version: "1.0.0", folder: "/installed/plugin", manifest: {
        id: "alpha", name: "알파", description: "알파 표면.", maker: "soksak fixtures", mark: "a", icon: "<path/>", surface: SURFACE, categories: ["terminal"],
        contributes: { "fixture.language": [{ range: "^1.0.0", module: "ui/language.js", name: "alpha" }] },
      } },
    ] });
    if (refused.length > 0) throw new Error(`fixture refused: ${refused.join(", ")}`);
  },
});

test("the meta line of the Use row ends with the contribution of the plugin and its state label", async () => {
  await openSettingsTab(ctx);
  const { useMetaOf } = await import("../settings-plugins.js");
  const meta = useMetaOf({ id: "alpha", package: "@fixture/alpha", installed: { version: "1.0.0" }, latest: "1.0.0", sidecars: [] });
  assert.equal(meta, "터미널 · @fixture/alpha · 설치 1.0.0 · 최신 · fixture.language 1 · 제공자 없음", `the meta line is ${JSON.stringify(meta)}`);
});
