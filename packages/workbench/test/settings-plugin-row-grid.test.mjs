// A plugin row of the settings tab is a grid of two columns: the lead on the left and the actions on the right, with the gap and the
// padding of the declared metrics (docs/spec/settings.md#plugins). The lead holds the letter icon and the head; the actions hold the buttons.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { startSettingsTab, openSettingsTab } from "./support/settings-tab-window.mjs";

const css = readFileSync(new URL("../settings.css", import.meta.url), "utf8");
const declared = JSON.parse(readFileSync(new URL("../workbench.json", import.meta.url), "utf8"));

test("a plugin row takes its columns, gap and padding from the declared plugin row metrics", () => {
  // The row is settingsPluginRow of the spec: the lead takes the rest of the row and the actions, settingsPluginActions, the 260-point
  // action column.
  const rule = css.match(/(?:^|\})\s*\.set-plugin-row\s*\{([^}]*)\}/m)?.[1];
  assert.ok(rule, "settings.css has no rule .set-plugin-row");
  assert.match(css, /^\.set-plugin-row__lead\{[^}]*flex:1 1 0/m, "the lead does not take the rest of the row");
  assert.match(css, /^\.set-plugin-row__actions\{[^}]*flex:0 0 auto;width:var\(--set-control-w\)/m, "the actions are not the 260-point action column");
  assert.match(rule, /gap:\s*var\(--set-plugin-row-gap\)\s*;/, "the gap is not set-plugin-row-gap");
  assert.match(rule, /padding:\s*var\(--set-plugin-row-pad-y\)\s+var\(--set-plugin-row-pad-x\)\s*;/, "the padding is not set-plugin-row-pad-y and set-plugin-row-pad-x");
});

test("the declared plugin row metrics hold the design values of 16, 10 and 14 points", () => {
  assert.equal(declared.chrome["set-plugin-row-gap"], "16px", "set-plugin-row-gap is not 16px");
  assert.equal(declared.chrome["set-plugin-row-pad-y"], "10px", "set-plugin-row-pad-y is not 10px");
  assert.equal(declared.chrome["set-plugin-row-pad-x"], "14px", "set-plugin-row-pad-x is not 14px");
});

const SURFACE = { composition: { kind: "view", page: "ui/page.html", regions: [{ name: "page", kind: "document", input: "native" }], overlays: [] } };
const manifest = (id, name, description, categories) => ({ id, name, description, maker: "soksak fixtures", mark: name[0], icon: "<path/>", surface: SURFACE, categories });

const ctx = await startSettingsTab(null, {
  wireCase: "settings-plugin-row-grid",
  setup: async () => {
    const { installEnvironment } = await import("../environment.js");
    const result = installEnvironment({
      runtime: "runtime",
      workspace: { focus: "main", grid: { root: { card: "main", tabs: [{ plugin: "alpha", title: "Alpha" }] } } },
      sidebars: { sets: [], links: [] },
    }, {
      plugins: [
        { id: "alpha", package: "@fixture/alpha", version: "1.0.0", folder: "/installed/alpha", manifest: manifest("alpha", "Alpha", "Runs a shell.", ["terminal"]) },
      ],
    });
    if (result.length > 0) throw new Error(`fixture refused: ${result.join(", ")}`);
  },
});
await openSettingsTab(ctx);
await ctx.run("core.settings-tab.nav", { page: "installed" });

test("a plugin row holds its lead and then its actions, the two columns of the grid", () => {
  const row = document.querySelector(".set-plugin-row[data-plugin='alpha']");
  assert.ok(row, "the installed page shows no row of alpha");
  assert.deepEqual([...row.children].map((el) => el.className), ["set-plugin-row__lead", "set-plugin-row__actions"], "the row is not the lead and the actions");
});

// The own rule of a selector in settings.css, the declarations between its braces: the selector follows the end of a rule or of a
// comment, so a selector list that holds it is not its own rule.
const ownRule = (selector) => css.match(new RegExp(`(?:\\}|\\*/)\\s*${selector.replace(/[.]/g, "\\.")}\\s*\\{([^}]*)\\}`))?.[1];

// The lead holds the letter icon and the head set-plugin-lead-gap apart; the name line holds the name at set-text in weight 550 and the
// badges set-plugin-lab-gap apart, at least set-plugin-lab-min-h high; the actions stand at the start of their column, u-4 apart
// (docs/spec/settings.md#installed).
test("the lead, the name line and the actions of a plugin row take the gaps and the weight of the design", () => {
  assert.match(ownRule(".set-plugin-row__lead") ?? "", /gap:\s*var\(--set-plugin-lead-gap\)\s*;/, "the lead is not set-plugin-lead-gap apart");
  const lab = ownRule(".set-plugin-row__lab") ?? "";
  assert.match(lab, /gap:\s*var\(--set-plugin-lab-gap\)\s*;/, "the name line is not set-plugin-lab-gap apart");
  assert.match(lab, /min-height:\s*var\(--set-plugin-lab-min-h\)\s*(;|$)/, "the name line is not at least set-plugin-lab-min-h high");
  // The name is controlsRowName, the name of every settings row (F1987-8.82).
  const name = ownRule(".set-row__name") ?? "";
  assert.match(name, /font-weight:\s*var\(--set-row-name-weight\)\s*;/, "the name is not in the weight set-row-name-weight");
  assert.match(name, /font-size:\s*var\(--set-text\)\s*;/, "the name is not at set-text");
  assert.equal(declared.chrome["set-row-name-weight"], "550");
  const actions = ownRule(".set-plugin-row__actions") ?? "";
  assert.match(actions, /gap:\s*var\(--u-4\)\s*;/, "the actions are not u-4 apart");
  // The line settingsPluginActions sets no justify-content, so its actions stand at the start of the column (flex-start).
  assert.doesNotMatch(actions, /justify-content:\s*(?!flex-start)/, "the actions do not stand at the start of their column");
  assert.equal(declared.chrome["set-plugin-lead-gap"], "10px");
  assert.equal(declared.chrome["set-plugin-lab-gap"], "6px");
  assert.equal(declared.chrome["set-plugin-lab-min-h"], "22px");
});

// The page stands as the tool row, the card of the rows and the browse card, and only the rows stand in the card.
test("the tool row and the browse card of Installed stand outside the card of the rows", () => {
  const group = document.querySelector(".set-plugin-row[data-plugin='alpha']")?.closest(".set-group");
  assert.ok(group, "the row of alpha stands in no group");
  const parts = [...group.children].filter((el) => !el.matches(".set-group__name, .set-group__desc")).map((el) => el.className);
  assert.deepEqual(parts, ["set-tool", "set-box", "set-browse-card"], "the group is not the tool row, the card of the rows and the browse card");
  assert.deepEqual([...group.querySelector(".set-box").children].map((el) => el.className), ["set-plugin-list"], "the card holds more than the rows");
});
