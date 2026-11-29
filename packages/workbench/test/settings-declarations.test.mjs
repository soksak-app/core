import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { validateManifest } from "@soksak/plugin-api";

// The core settings pages pass the manifest reader with the core option: the theme defaults name tokens of the themes, and the
// icon names and shortcut commands name core's declarations (docs/spec/settings.md#declarations).
const core = JSON.parse(readFileSync(new URL("../workbench.json", import.meta.url), "utf8"));
const shortcuts = JSON.parse(readFileSync(new URL("../shortcuts.json", import.meta.url), "utf8")).shortcuts;
// The commands of an AccountList name the core commands that exposure.json exposes (docs/spec/settings.md#declarations).
const exposure = JSON.parse(readFileSync(new URL("../exposure.json", import.meta.url), "utf8"));
const coreOption = {
  themes: core.themes,
  icons: core.icons,
  shortcuts: shortcuts.map((entry) => entry.command),
  commands: exposure.exposes.commands.map((entry) => entry.name),
};

const probe = {
  id: "probe", name: "Probe", description: "Core settings declaration.", maker: "soksak fixtures", mark: "c", icon: "<path/>",
  surface: { composition: { kind: "view", page: "ui/page.html", regions: [{ name: "page", kind: "document", input: "native" }], overlays: [] } },
};

test("core settingsPages pass the manifest reader with the core option", () => {
  assert.ok(Array.isArray(core.settingsPages) && core.settingsPages.length > 0, "workbench.json holds settingsPages");
  assert.doesNotThrow(() => validateManifest({ ...probe, settings: core.settingsPages }, { core: coreOption, corePages: true }));
});

// A section takes the optional rules of the spec (docs/spec/settings.md#declarations): a rule names minBelowMax or inRange with its items.
function sectionRulePage(rules) {
  return { id: "rules", label: "Rules", description: "Rules of a section.", sections: [{ id: "main", label: "Main", description: "Main section.", items: [], rules }] };
}

test("a section takes rules that name minBelowMax and inRange", () => {
  const rules = [{ rule: "minBelowMax", min: "probe.low", max: "probe.high" }, { rule: "inRange", key: "probe.mid", min: "probe.low", max: "probe.high", fix: true }];
  assert.doesNotThrow(() => validateManifest({ ...probe, settings: [sectionRulePage(rules)] }, { core: coreOption }));
});

test("a section rule that names no known rule is refused by name", () => {
  assert.throws(() => validateManifest({ ...probe, settings: [sectionRulePage([{ rule: "sum", min: "a", max: "b" }])] }, { core: coreOption }),
    /rule 0: rule must be minBelowMax or inRange/);
});

test("settingsMenu names every declared page once, in declared order", () => {
  const declared = core.settingsPages.map((page) => page.id);
  const listed = core.settingsMenu.flatMap((group) => group.pages);
  assert.deepEqual(listed, declared);
});

// A section rule names Slider items of its own section; another rule kind or another name is refused (docs/spec/settings.md#declarations).
function sizePage(rules) {
  return {
    id: "workspace", label: "Workspace", description: "Probe page.",
    sections: [{
      id: "sidebar-size", label: "Size", description: "Probe section.", rules,
      items: [
        { component: "Slider", label: "Min", key: "sidebarMinWidth", default: 120, min: 80, max: 400, step: 10, unit: "pt", scope: "global" },
        { component: "Slider", label: "Max", key: "sidebarMaxWidth", default: 480, min: 200, max: 800, step: 10, unit: "pt", scope: "global" },
      ],
    }],
  };
}

test("a section rule of an unknown kind is refused with its section", () => {
  assert.throws(
    () => validateManifest({ ...probe, settings: [sizePage([{ rule: "maxBelowMin", min: "sidebarMinWidth", max: "sidebarMaxWidth" }])] }, { core: coreOption }),
    /section sidebar-size, rule 0: rule must be minBelowMax or inRange/,
  );
});

test("a section rule names a Slider item of its section", () => {
  assert.throws(
    () => validateManifest({ ...probe, settings: [sizePage([{ rule: "minBelowMax", min: "sidebarMinWidth", max: "sidebarWidth" }])] }, { core: coreOption }),
    /section sidebar-size, rule 0: max must name a Slider item of the section/,
  );
});
