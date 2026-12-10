// The card that Installed shows below its rows, which opens Browse, is a dashed box with the metrics of the design: a line on the token
// line, a radius of 10 points, 14 points above, 12 points above and below and 14 points at the start and the end, and 12 points between its
// two parts (docs/spec/settings.md#plugins). The card settingsBrowseCard pads the 14 points above its box settingsBrowseBox, as spacing
// belongs to a container and the spec has no margin.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const css = readFileSync(new URL("../settings.css", import.meta.url), "utf8");
const declared = JSON.parse(readFileSync(new URL("../workbench.json", import.meta.url), "utf8"));

test("the browse card takes its box from the declared metrics and the dashed line token", () => {
  const card = css.match(/(?:^|\})\s*\.set-browse-card\s*\{([^}]*)\}/m)?.[1];
  assert.ok(card, "settings.css has no rule .set-browse-card");
  assert.match(card, /padding:\s*var\(--set-browse-card-mt\) 0 0 0\s*;/, "the space above is not set-browse-card-mt");
  const rule = css.match(/(?:^|\})\s*\.set-browse-card__box\s*\{([^}]*)\}/m)?.[1];
  assert.ok(rule, "settings.css has no rule .set-browse-card__box");
  assert.match(rule, /display:\s*flex\s*;/, "the box is not a flex box");
  assert.doesNotMatch(rule, /flex-direction/, "the title and the button are not side by side");
  assert.match(rule, /justify-content:\s*space-between\s*;/, "the title and the button do not sit at the two ends");
  assert.match(rule, /align-items:\s*center\s*;/, "the title and the button are not centred");
  assert.match(rule, /gap:\s*var\(--set-browse-card-gap\)\s*;/, "the gap is not set-browse-card-gap");
  assert.match(rule, /padding:\s*var\(--set-browse-card-pad-y\)\s+var\(--set-browse-card-pad-x\)\s*;/, "the padding is not set-browse-card-pad-y and set-browse-card-pad-x");
  assert.match(rule, /border:\s*var\(--bw\)\s+dashed\s+var\(--edge\)\s*;/, "the border is not a dashed line of the edge token, the design line2");
  assert.match(rule, /border-radius:\s*var\(--set-browse-card-r\)\s*(;|$)/, "the radius is not set-browse-card-r");
});

test("the declared browse card metrics hold the design values", () => {
  assert.equal(declared.chrome["set-browse-card-gap"], "12px", "set-browse-card-gap is not 12px");
  assert.equal(declared.chrome["set-browse-card-mt"], "14px", "set-browse-card-mt is not 14px");
  assert.equal(declared.chrome["set-browse-card-pad-y"], "12px", "set-browse-card-pad-y is not 12px");
  assert.equal(declared.chrome["set-browse-card-pad-x"], "14px", "set-browse-card-pad-x is not 14px");
  assert.equal(declared.chrome["set-browse-card-r"], "10px", "set-browse-card-r is not 10px");
});

// The list of Installed holds one PluginRow under another (docs/spec/settings.md#special-components), so it takes no box of the browse card,
// whose row direction put the plugin rows side by side.
test("the installed list stacks its plugin rows in a column without the box of the browse card", () => {
  // The comments are removed, so a comment before a selector is not read as part of it.
  const plain = css.replace(/\/\*[\s\S]*?\*\//g, "");
  const selectors = [...plain.matchAll(/([^{}]*)\{([^{}]*)\}/g)].filter(([, list]) => list.split(",").map((s) => s.trim()).includes(".set-plugin-list"));
  assert.equal(selectors.length, 1, "settings.css has not exactly one rule for .set-plugin-list");
  const [[, list, rule]] = selectors;
  assert.ok(!list.includes(".set-browse-card"), "the installed list shares the rule of the browse card");
  assert.match(rule, /display:\s*flex\s*;/, "the list is not a flex box");
  assert.match(rule, /flex-direction:\s*column\s*;/, "the plugin rows do not stand one under another");
});

// Only the browse card is a dashed box (docs/spec/settings.md#installed). An account row stacks its head, captions and buttons, and the
// control of a setup part stacks its state and its file, as the native workbench draws them, without a box.
test("only the browse card takes the dashed box; an account row and a setup control are columns without it", () => {
  const plain = css.replace(/\/\*[\s\S]*?\*\//g, "");
  const rules = [...plain.matchAll(/([^{}]*)\{([^{}]*)\}/g)].map(([, list, body]) => ({ list: list.split(",").map((s) => s.trim()), body }));
  const dashed = rules.filter((rule) => /dashed/.test(rule.body) && rule.list.includes(".set-browse-card__box"));
  assert.deepEqual(dashed.map((rule) => rule.list), [[".set-browse-card__box"]], "the dashed box of the browse card is shared");
  for (const [selector, gap] of [[".set-account", "var(--u-4)"]]) {
    const own = rules.filter((rule) => rule.list.includes(selector)).map((rule) => rule.body).join(";");
    assert.match(own, /flex-direction:\s*column/, `${selector} does not stack its parts`);
    assert.ok(own.replace(/:\s+/g, ":").includes(`gap:${gap}`), `${selector} does not take the gap ${gap}`);
  }
  // The control of a setup part is the generated setupControl of home.css (F1987-34.14).
  const home = readFileSync(new URL("../home.css", import.meta.url), "utf8");
  const setup = home.match(/(?:^|\n)\.set-setup\{([^}]*)\}/)?.[1] ?? "";
  assert.match(setup, /flex-direction:column/, ".set-setup does not stack its parts");
  assert.ok(setup.includes("gap:var(--set-caption-gap)"), ".set-setup does not take the gap var(--set-caption-gap)");
  assert.doesNotMatch(setup, /dashed/, ".set-setup takes a dashed box");
});
