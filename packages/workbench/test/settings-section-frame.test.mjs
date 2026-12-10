// Every section of the settings tab is the Section of the component set, the group of the design (.c-grp): an optional title (.c-grp-t),
// an optional description (.c-grp-d), its rows in one box (.c-card), including a component that draws its own card, such as an Order, and no
// separator line; a core page and a plugin page draw the same section (docs/spec/settings.md#controls). Two pages of the design draw other
// parts around the box: the sets page draws its set rows without a box (renderSets, docs/spec/settings.md#sidebar-sets), and Installed draws
// its tool row before the box and its browse card after it (pluginsPageC, docs/spec/settings.md#installed), and Browse draws its head,
// its rows and its row of more in the column settingsBrowseColumn without a box (browsePageC, docs/spec/settings.md#browse, F1987-37.56).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { startSettingsTab, openSettingsTab } from "./support/settings-tab-window.mjs";
import { CHROME } from "../chrome-metrics.js";

const SURFACE = { composition: { kind: "view", page: "ui/page.html", regions: [{ name: "page", kind: "document", input: "native" }], overlays: [] } };
const ctx = await startSettingsTab(null, {
  wireCase: "settings-section-frame",
  setup: async () => {
    const { installEnvironment } = await import("../environment.js");
    const refused = installEnvironment({
      runtime: "runtime",
      workspace: { focus: "main", grid: { root: { card: "main", tabs: [{ plugin: "alpha", title: "알파" }] } } },
      sidebars: { sets: [], links: [] },
    }, { plugins: [{ id: "alpha", package: "@fixture/alpha", version: "1.0.0", folder: "/installed/plugin", manifest: {
      id: "alpha", name: "알파", description: "알파 표면.", maker: "soksak fixtures", mark: "a", icon: "<path/>", surface: SURFACE,
      settings: [{ id: "main", label: "기본", description: "알파 설정.", sections: [{ id: "work", label: "동작", description: "움직이는 값.",
        items: [{ component: "Toggle", key: "dim", label: "흐리게", default: false }] }] }],
    } }] });
    if (refused.length > 0) throw new Error(`fixture refused: ${refused.join(", ")}`);
    return { common: { mode: "dark", sets: [{ id: "set-1", title: "탐색기", sections: [], layout: "list" }] }, projects: [] };
  },
});

for (const link of [...document.querySelectorAll('link[rel="stylesheet"]')]) {
  const style = document.createElement("style");
  style.textContent = readFileSync(new URL(`../${link.getAttribute("href")}`, import.meta.url), "utf8");
  link.replaceWith(style);
}

const PAGES = [
  ["look", () => ctx.run("core.settings-tab.nav", { page: "look" })],
  ["workspace", () => ctx.run("core.settings-tab.nav", { page: "workspace" })],
  ["sets", () => ctx.run("core.settings-tab.nav", { page: "sets" })],
  ["behavior", () => ctx.run("core.settings-tab.nav", { page: "behavior" })],
  ["agents", () => ctx.run("core.settings-tab.nav", { page: "agents" })],
  ["diag", () => ctx.run("core.settings-tab.nav", { page: "diag" })],
  ["installed", () => ctx.run("core.settings-tab.nav", { page: "installed" })],
  ["browse", () => ctx.run("core.settings-tab.nav", { page: "browse" })],
  ["plugin alpha", () => ctx.run("core.settings-tab.plugin", { plugin: "alpha" })],
];

// The structure of one section: [title?, description?, "box" or "card", ...after], with the classes of the Section component.
function shape(section) {
  return [...section.children].map((child) => {
    if (child.matches("h3.set-group__name")) return "title";
    if (child.matches("p.set-group__desc")) return "desc";
    if (child.matches("div.set-box")) return "box";
    if (child.matches("div.set-order-block")) return "card";
    // The look preview is its own box, the container of its cards (docs/spec/settings.md#look).
    if (child.matches("div.set-preview")) return "card";
    if (child.matches("div.sets")) return "sets";
    if (child.matches("div.set-browse-column")) return "column";
    if (child.matches("div.set-tool")) return "tool";
    return `after:${child.tagName.toLowerCase()}.${child.className}`;
  });
}

test("every section of every page is the Section: a title, a description, one box of rows or one card, and no separator", async () => {
  await openSettingsTab(ctx);
  const titleColors = new Set();
  const found = [];
  for (const [name, open] of PAGES) {
    await open();
    const pane = document.querySelector('#settingsTab [data-expose="core.settings-tab.pane"]');
    const sections = [...pane.querySelectorAll("section")];
    assert.ok(sections.length > 0, `the page ${name} draws no section`);
    for (const section of sections) {
      const parts = shape(section);
      const where = `${name}: section ${section.querySelector(":scope > h3")?.textContent ?? "(no title)"}`;
      assert.equal(section.className, "set-group", `${where} has the classes ${section.className}`);
      if (name === "sets" || name === "browse") {
        const bare = name === "sets" ? "sets" : "column";
        assert.deepEqual(parts.filter((part) => part !== "title" && part !== "desc"), [bare], `${where} has the parts ${parts.join(", ")}, not the ${bare} without a box`);
        found.push(where);
        continue;
      }
      assert.equal(parts.filter((part) => part === "box" || part === "card").length, 1, `${where} has the parts ${parts.join(", ")}, not one box or card`);
      // A component that draws its own card, such as an Order, sits inside the box of the design's .c-card (sideGridC), so the rows of a side list are in one card.
      const card = section.querySelector(".set-order");
      if (card !== null) assert.equal(card.parentElement, section.querySelector(":scope > .set-box"), `${where} draws its Order card outside the box`);
      const box = parts.findIndex((part) => part === "box" || part === "card");
      const before = name === "installed" ? ["tool"] : [];
      assert.deepEqual(parts.slice(0, box).filter((part) => part !== "title" && part !== "desc"), before, `${where} has ${parts.join(", ")} before its box`);
      const title = section.querySelector(":scope > h3");
      if (title) titleColors.add(getComputedStyle(title).color);
      found.push(where);
    }
  }
  assert.equal(titleColors.size, 1, `the titles have the colors ${[...titleColors].join(", ")}`);
  assert.ok(found.some((where) => where.startsWith("plugin alpha: section 창 사이드바")), "the plugin page has no 창 사이드바 section");
});

test("the Section has the styles of the design's .c-grp, .c-grp-t, .c-grp-d and .c-card", () => {
  const rule = (selector, property) => {
    for (const sheet of document.styleSheets) {
      for (const item of sheet.cssRules) {
        if (item.selectorText === selector && item.style.getPropertyValue(property) !== "") return item.style.getPropertyValue(property);
      }
    }
    return null;
  };
  // The section is settingsSection of the spec, whose margin is one shorthand.
  assert.deepEqual([rule(".set-group", "margin"), rule(".set-group", "border-bottom-style")], ["0 0 var(--set-grp-gap) 0", null]);
  assert.deepEqual([rule(".set-group__name", "font-size"), rule(".set-group__name", "font-weight"), rule(".set-group__name", "color")],
    ["var(--set-text-sm)", "var(--set-grp-t-weight)", "var(--fg)"]);
  assert.equal(CHROME["set-grp-t-weight"], "650");
  assert.deepEqual([rule(".set-group__desc", "font-size"), rule(".set-group__desc", "color")], ["var(--set-text-help)", "var(--muted)"]);
  assert.deepEqual([rule(".set-box", "border"), rule(".set-box", "background")], ["var(--bw) solid var(--rule)", "var(--card)"]);
});

test("the description of a section wraps within the reading width w-reading, 600 points", () => {
  const css = readFileSync(new URL("../settings.css", import.meta.url), "utf8");
  const rule = /(?:^|\})\s*\.set-group__desc\s*\{([^}]*)\}/m.exec(css);
  assert.ok(rule, "settings.css has the rule .set-group__desc");
  assert.match(rule[1].replace(/\s+/g, ""), /max-width:var\(--w-reading\)/);
  const scale = JSON.parse(readFileSync(new URL("../workbench.json", import.meta.url), "utf8")).scale;
  assert.equal(scale.width.reading, 600);
  assert.equal(CHROME["set-grp-d-w"], undefined, "no metric of its own holds the width");
});

test("the Mark of a project and a plugin is one rule that reads mark, mark-r, mark-saturation and mark-lightness (docs/spec/projects.md#mark)", () => {
  // The rule is the generated block projectMark of home.css (F1987-34.05).
  const css = readFileSync(new URL("../home.css", import.meta.url), "utf8");
  const rule = /(?:^|\})\s*\.mark\s*\{([^}]*)\}/m.exec(css);
  assert.ok(rule, "home.css has the rule .mark");
  const body = rule[1].replace(/\s+/g, "");
  for (const part of ["width:var(--mark)", "height:var(--mark)", "border-radius:var(--mark-r)", "background:hsl(var(--hue)var(--mark-saturation)var(--mark-lightness))"]) {
    assert.ok(body.includes(part), `.mark has ${part}`);
  }
  assert.deepEqual([CHROME.mark, CHROME["mark-r"], CHROME["mark-saturation"], CHROME["mark-lightness"]], ["28px", "6px", "42%", "42%"]);
});
