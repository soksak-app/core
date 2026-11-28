// The menu of the settings tab is the settingsMenu of the declaration: its groups in order with their labels, and in each group its pages
// with the label and the icon of their settingsPages entry (docs/spec/settings.md#menu). The fixture renames the plugin group and the page
// installed, and moves browse before installed, so a menu that keeps its own list shows the old names and order.
import assert from "node:assert/strict";
import test from "node:test";
import declaration from "../workbench.json" with { type: "json" };
import { menuGroups } from "../settings-rows.js";

test("the settings menu is the declared menu", () => {
  const edited = structuredClone(declaration);
  const plugins = edited.settingsMenu.find((group) => group.id === "plugins");
  plugins.label = "확장";
  plugins.pages = ["browse", "installed"];
  edited.settingsPages.find((page) => page.id === "installed").label = "설치한 플러그인";
  const groups = menuGroups(edited);
  assert.deepEqual(groups.map((group) => group.label), ["설정", "확장"]);
  assert.deepEqual(groups[1].pages.map((page) => [page.id, page.name, page.icon]), [["browse", "찾아보기", "search"], ["installed", "설치한 플러그인", "settings-installed"]]);
  assert.deepEqual([groups[0].pages[0].id, groups[0].pages[0].name, groups[0].pages[0].icon], ["look", "모양", "settings-look"]);
});

test("a menu page whose settingsPages entry declares no icon is refused by name", () => {
  const edited = structuredClone(declaration);
  edited.settingsPages.find((page) => page.id === "look").icon = undefined;
  assert.throws(() => menuGroups(edited), /the settings menu lists the page look, whose settingsPages entry declares no icon/);
});
