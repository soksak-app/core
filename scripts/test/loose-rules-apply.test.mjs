// The apply of a class of the loose hand rules (F1987-27.101): node scripts/loose-rules.mjs --apply <class> does the work for the whole
// class at once and the oracle decides whether it may write: what the page draws must stay the same on every element of the recorded
// page cases. The class dead removes the rules that no element can match. A rule that was read dead while an element of the page cases
// matches it changes what the page draws: it stays, and the apply names the element, the property and both values.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import test from "node:test";
import { classifyRules, planDead, planOverride, repositoryLooseRules, sheetSelectors, withoutRules } from "../loose-rules.mjs";
import { readSpec, TARGETS } from "../generate-components.mjs";

const SHEET = "packages/workbench/app.css";
const CSS = [".live{color:red}", ".dead-one{display:flex;", "  gap:1px}", "/* a comment */", ".dead-one:hover{color:blue}", ".kept{gap:0}"].join("\n");
const rule = (selector, line, body) => ({ file: SHEET, line, selector, head: selector, body, class: "dead", target: null, subject: null, selectors: [selector] });

test("withoutRules removes each rule from its first line to the line that closes it and keeps the rest", () => {
  assert.equal(withoutRules(CSS, [2]), [".live{color:red}", "/* a comment */", ".dead-one:hover{color:blue}", ".kept{gap:0}"].join("\n"));
  assert.equal(withoutRules(CSS, [2, 5]), [".live{color:red}", "/* a comment */", ".kept{gap:0}"].join("\n"));
  assert.equal(withoutRules(CSS, []), CSS);
});

test("the plan of the class dead removes the dead rules when what the page draws stays the same", () => {
  // The record holds every selector of the stylesheet before and after: an element that matches nothing is no element of it.
  const record = { selectors: [".live", ".dead-one", ".dead-one:hover", ".kept"], classes: ["live"], contexts: [["div.live < body < html", { rest: [0] }]] };
  const plan = planDead([rule(".dead-one", 2, "display:flex; gap:1px"), rule(".dead-one:hover", 5, "color:blue")], [{ path: SHEET, text: CSS }], record);
  assert.deepEqual(plan.found, []);
  assert.deepEqual(plan.removed.map((each) => each.selector), [".dead-one", ".dead-one:hover"]);
  assert.equal(plan.files[0].text, [".live{color:red}", "/* a comment */", ".kept{gap:0}"].join("\n"));
});

test("a rule read dead that an element of the page cases matches stays: the oracle names what its leaving would draw", () => {
  // The element carries the class although no page code names it: the rule is not dead.
  const record = {
    selectors: [".live", ".dead-one", ".dead-one:hover", ".kept"],
    classes: ["live", "dead-one"],
    contexts: [["div.dead-one < body < html", { rest: [1] }], ["div.live < body < html", { rest: [0] }]],
  };
  const plan = planDead([rule(".dead-one", 2, "display:flex; gap:1px")], [{ path: SHEET, text: CSS }], record);
  assert.deepEqual(plan.removed, []);
  assert.deepEqual(plan.found.map(({ element, property, before, after }) => ({ element, property, before, after })), [
    { element: "div.dead-one < body < html", property: "display", before: "flex", after: null },
    { element: "div.dead-one < body < html", property: "gap", before: "1px", after: null },
  ]);
  assert.equal(plan.files[0].text, CSS);
});

test("a rule whose :has() names a class that no element carries is dead: nothing can match it", () => {
  const world = { code: "row.className = \"set-row\";", generated: new Map(), carried: new Set(["set-row"]), creators: () => [], parts: [], hand: null };
  const [has, not] = classifyRules([{ file: SHEET, line: 1, selector: ".set-row:has(.set-reset)", head: ".set-row:has(.set-reset)", body: "gap:0" }, { file: SHEET, line: 2, selector: ".set-row:not(.set-reset)", head: ".set-row:not(.set-reset)", body: "gap:0" }], world);
  assert.equal(has.class, "dead");
  assert.equal(not.class, "holder");
});

test("--apply dead without a record refuses, and with one it plans and writes nothing when --dry is given", () => {
  const folder = mkdtempSync(join(tmpdir(), "soksak-loose-rules-"));
  try {
    const script = fileURLToPath(new URL("../loose-rules.mjs", import.meta.url));
    const refused = spawnSync(process.execPath, [script, "--apply", "dead", "--dry", join(folder, "none.json")], { encoding: "utf8" });
    assert.equal(refused.status, 2);
    // A record of every selector of the stylesheets and of no element: it holds the matches of no element, which is what the oracle reads.
    const record = join(folder, "record.json");
    writeFileSync(record, JSON.stringify({ selectors: sheetSelectors(), classes: [], contexts: [] }));
    const dry = spawnSync(process.execPath, [script, "--apply", "dead", "--dry", record], { encoding: "utf8" });
    assert.equal(dry.status, 0, dry.stderr);
    // Every rule that leaves is named with its place, and the count of the plan is the count of the dead rules of the repository;
    // the apply of 27.103 removed the twelve that were dead, so the plan of the repository is empty now.
    const leaving = dry.stdout.split("\n").filter((line) => /^\S+\s+packages\/workbench\/[^:]+:\d+$/.test(line));
    const dead = repositoryLooseRules({ selectors: sheetSelectors(), classes: [], contexts: [] }).rules.filter((rule) => rule.class === "dead");
    assert.deepEqual(leaving, dead.map((rule) => `${rule.selector}  ${rule.file}:${rule.line}`));
    assert.match(dry.stdout, /the page draws the same: \d+ rules leave\n--dry: nothing is written/);
    const unknown = spawnSync(process.execPath, [script, "--apply", "gone"], { encoding: "utf8" });
    assert.equal(unknown.status, 2);
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
});

// The component an override moves into, as the repository holds it, and the stylesheet of the apply: the block the generator
// writes for it and a hand rule for each outcome of a move.
const DECLARATION = JSON.parse(readFileSync(new URL("../../packages/workbench/workbench.json", import.meta.url), "utf8"));
const family = (name) => JSON.parse(readFileSync(new URL(`../../docs/spec/components/${name}.json`, import.meta.url), "utf8"));
const cssOf = (raw) => TARGETS.find(({ target, comment }) => target === "page" && comment === "css").write(readSpec({ components: [raw] }, DECLARATION)[0]);
const blockOf = (raw) => [`/* generated:begin ${raw.name} by scripts/generate-components.mjs from docs/spec/components/${raw.family}.json; edit the spec, not this block */`, ...cssOf(raw).split("\n"), `/* generated:end ${raw.name} */`].join("\n");
const override = (component, selector, line, body) => ({ file: SHEET, line, selector, head: selector, body, class: "override", target: component.name, subject: component.targets.page.class, selectors: [selector] });
const recordOf = (...texts) => ({ selectors: texts.flatMap((text) => sheetSelectors([{ path: SHEET, text }])), classes: [], contexts: [] });

test("the plan of the class override moves a rule of an empty draft into the look of its component, drops a rule its block draws and keeps the rest", () => {
  const tools = family("menu").components.find(({ name }) => name === "chromeTools");
  const block = blockOf(tools);
  // The hand rules: a margin the look lacks (the draft is A), the gap the block already draws, and an alignment no look field holds.
  const text = [block, ".chrome-bar__acts{margin:var(--u-1)}", ".chrome-bar__acts{gap:var(--u-1)}", ".chrome-bar__acts{align-items:baseline}", ""].join("\n");
  const last = block.split("\n").length;
  const plan = planOverride([override(tools, ".chrome-bar__acts", last + 1, "margin:var(--u-1)"), override(tools, ".chrome-bar__acts", last + 2, "gap:var(--u-1)"), override(tools, ".chrome-bar__acts", last + 3, "align-items:baseline")], {
    record: recordOf(text),
    sheets: [{ path: SHEET, text }],
    spec: { "docs/spec/components/menu.json": JSON.stringify({ family: "menu", components: [tools] }) },
    declaration: DECLARATION,
  });
  assert.deepEqual(plan.found, []);
  assert.deepEqual(plan.moved.map(({ rule, into }) => [rule.selector, into.place]), [[".chrome-bar__acts", "look"]]);
  assert.deepEqual(plan.redundant.map((rule) => rule.selector), [".chrome-bar__acts"]);
  assert.deepEqual(plan.stays.map(({ rule, why }) => [rule.body, why]), [["align-items:baseline", ["look field for align-items"]]]);
  // The block writes the margin the look names; the rule that stays is the only hand rule left.
  const after = plan.sheets[0].text.split("\n");
  assert.ok(after[1].endsWith(";margin:var(--u-1)}"), plan.sheets[0].text);
  assert.deepEqual(after.slice(-2), [".chrome-bar__acts{align-items:baseline}", ""]);
  const spec = JSON.parse(plan.spec.get("docs/spec/components/menu.json"));
  assert.deepEqual(spec.components[0].look.margin, ["u-1"]);
});

test("a rule whose field the generator refuses stays with the refusal, and a move the oracle tells apart stays with what it draws", () => {
  const divider = family("card").components.find(({ name }) => name === "planeDivider");
  const block = blockOf(divider);
  // position:relative is the look stage of the generator, and a seam, which its caller places, takes a level only (F1987-46.1).
  const text = [block, ".sp-divider{position:relative}", ""].join("\n");
  const spec = { "docs/spec/components/card.json": JSON.stringify({ family: "card", components: [divider] }) };
  const [refused] = planOverride([override(divider, ".sp-divider", block.split("\n").length + 1, "position:relative")], { record: recordOf(text), sheets: [{ path: SHEET, text }], spec, declaration: DECLARATION }).stays;
  assert.match(refused.why.join("; "), /generator refuses: the look has the unknown field stage/);
  // A rule whose block is not in the stylesheet cannot move: nothing would write the look.
  const tools = family("menu").components.find(({ name }) => name === "chromeTools");
  const [noBlock] = planOverride([override(tools, ".chrome-bar__acts", 1, "margin:var(--u-1)")], { record: recordOf(".chrome-bar__acts{margin:var(--u-1)}"), sheets: [{ path: SHEET, text: ".chrome-bar__acts{margin:var(--u-1)}" }], spec: { "docs/spec/components/menu.json": JSON.stringify({ family: "menu", components: [tools] }) }, declaration: DECLARATION }).stays;
  assert.deepEqual(noBlock.why, ["no generated block of the stylesheets holds chromeTools"]);
});

test("--apply override with --dry names the rules that leave, those that move and those that stay, and writes nothing", () => {
  const folder = mkdtempSync(join(tmpdir(), "soksak-loose-rules-"));
  try {
    const script = fileURLToPath(new URL("../loose-rules.mjs", import.meta.url));
    writeFileSync(join(folder, "record.json"), JSON.stringify({ selectors: sheetSelectors(), classes: [], contexts: [] }));
    const dry = spawnSync(process.execPath, [script, "--apply", "override", "--dry", join(folder, "record.json")], { encoding: "utf8" });
    assert.equal(dry.status, 0, dry.stderr);
    // A rule that leaves is an override of the repository whose block draws it for the element of its own selector.
    const overrides = new Set(repositoryLooseRules({ selectors: sheetSelectors(), classes: [], contexts: [] }).rules.filter((rule) => rule.class === "override").map((rule) => rule.selector));
    const drawnByBlock = dry.stdout.split("\n").filter((line) => line.startsWith("leaves, ")).map((line) => line.slice("leaves, drawn by its block: ".length).split(/\s/)[0]);
    // The apply of 27.111 removed the three that the merged tip drew twice; a later change may give others.
    for (const selector of drawnByBlock) assert.ok(overrides.has(selector), selector);
    assert.match(dry.stdout, /^the page draws the same: (\d+) rules leave, (\d+) move into the spec, (\d+) stay\n--dry: nothing is written$/m);
    const [leaving, moving, staying] = dry.stdout.match(/the page draws the same: (\d+) rules leave, (\d+) move into the spec, (\d+) stay/).slice(1).map(Number);
    assert.equal(dry.stdout.split("\n").filter((line) => /^(leaves|moves|stays)\b/.test(line)).length, leaving + moving + staying);
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
});

// The parts of the family sidebar that read a flag of sidebarCard by a holder entry, sidebarSet and sidebarStatus by folded (F1987-54.02):
// a fixture that holds sidebarCard holds them too, since a flag that no part reads is refused.
const cardReaders = (sidebar) => sidebar.components.filter((component) => (component.holders ?? []).some((entry) => entry.holder === "sidebarCard" && entry.flag === "folded"));

// A rule under one holder in a condition moves into a holder entry of its component (F1987-45.34): .card-sidebar[data-side=left] > .x
// {margin-right} is the holder rule {holder: sidebarCard, flag: side, value: left, direct, look: {margin}} of the component of .x, which
// the page writes under the selector of the holder and mygo and gpuikit by the flag that the holder sets.
test("the plan of the class override moves a rule under one holder in a condition into a holder entry of its component", () => {
  const sidebar = family("sidebar");
  const card = sidebar.components.find(({ name }) => name === "sidebarCard");
  const body = sidebar.components.find(({ name }) => name === "sidebarSectionBody");
  const cssBoth = (raw) => TARGETS.find(({ target, comment }) => target === "page" && comment === "css").write(readSpec({ components: [card, raw, ...cardReaders(sidebar)] }, DECLARATION)[1]);
  const blockBoth = (raw) => [`/* generated:begin ${raw.name} by scripts/generate-components.mjs from docs/spec/components/${raw.family}.json; edit the spec, not this block */`, ...cssBoth(raw).split("\n"), `/* generated:end ${raw.name} */`].join("\n");
  const block = blockBoth(body);
  const text = [block, ".card-sidebar[data-side=left] > .set__body{margin-right:var(--divider)}", ""].join("\n");
  const rule = override(body, ".card-sidebar[data-side=left] > .set__body", block.split("\n").length + 1, "margin-right:var(--divider)");
  // The record holds the selectors of the stylesheet before and after, as --apply records them again for a need of the plan.
  const after = '.card-sidebar[data-side="left"] > .set__body{margin:0 var(--divider) 0 0}';
  const plan = planOverride([rule], {
    record: recordOf(text, after),
    sheets: [{ path: SHEET, text }],
    spec: { "docs/spec/components/sidebar.json": JSON.stringify({ family: "sidebar", components: [card, body, ...cardReaders(sidebar)] }) },
    declaration: DECLARATION,
  });
  assert.deepEqual(plan.stays.map(({ why }) => why), []);
  assert.deepEqual(plan.moved.map(({ into }) => [into.place, into.holder]), [["holder", "sidebarCard"]]);
  const spec = JSON.parse(plan.spec.get("docs/spec/components/sidebar.json"));
  assert.deepEqual(spec.components.find(({ name }) => name === "sidebarSectionBody").holders,
    [{ holder: "sidebarCard", flag: "side", value: "left", direct: true, look: { margin: ["u-0", "divider", "u-0", "u-0"] } }]);
  assert.ok(plan.sheets[0].text.includes('.card-sidebar[data-side="left"] > .set__body{margin:0 var(--divider) 0 0}'), plan.sheets[0].text);
  assert.ok(!plan.sheets[0].text.includes(".card-sidebar[data-side=left] > .set__body{margin-right"), plan.sheets[0].text);
});

// A move whose block names a selector the record does not hold is a need of the plan (F1987-45.39), also when nothing else moves, so
// --apply records again with that selector and plans again; the rule stays for that need and not as one the generator draws apart.
test("the plan of the class override names a selector of a moved block that the record does not hold as a need", () => {
  const sidebar = family("sidebar");
  const card = sidebar.components.find(({ name }) => name === "sidebarCard");
  const body = sidebar.components.find(({ name }) => name === "sidebarSectionBody");
  const block = blockOf(body);
  const text = [block, ".card-sidebar[data-side=left] > .set__body{margin-right:var(--divider)}", ""].join("\n");
  const rule = override(body, ".card-sidebar[data-side=left] > .set__body", block.split("\n").length + 1, "margin-right:var(--divider)");
  const plan = planOverride([rule], {
    record: recordOf(text),
    sheets: [{ path: SHEET, text }],
    spec: { "docs/spec/components/sidebar.json": JSON.stringify({ family: "sidebar", components: [card, body, ...cardReaders(sidebar)] }) },
    declaration: DECLARATION,
  });
  assert.deepEqual(plan.needs, ['.card-sidebar[data-side="left"] > .set__body']);
  assert.deepEqual(plan.stays.map(({ why }) => why), [["the record holds no match of .card-sidebar[data-side=\"left\"] > .set__body"]]);
});

// A rule that hides a part while the caller sets its hidden attribute, .x[hidden]{display:none}, is the look hidden of a row or a button
// (F1987-45.35), which the generator writes as that same rule.
// The fixture is the repository component without its look hidden, so the rule reads as a move and not as one its block draws,
// also after the apply wrote look hidden into the repository spec.
const bareHint = () => {
  const { hidden, ...look } = family("menu").components.find(({ name }) => name === "closedHint").look;
  return { ...family("menu").components.find(({ name }) => name === "closedHint"), look };
};

test("the plan of the class override moves a rule of the hidden attribute into the look hidden of a row", () => {
  const hint = bareHint();
  const block = blockOf(hint);
  const text = [block, ".closed-hint[hidden]{display:none}", ""].join("\n");
  const plan = planOverride([override(hint, ".closed-hint[hidden]", block.split("\n").length + 1, "display:none")], {
    record: recordOf(text),
    sheets: [{ path: SHEET, text }],
    spec: { "docs/spec/components/menu.json": JSON.stringify({ family: "menu", components: [hint] }) },
    declaration: DECLARATION,
  });
  assert.deepEqual(plan.stays.map(({ why }) => why), []);
  assert.deepEqual(plan.moved.map(({ into }) => into), [{ place: "look" }]);
  assert.equal(JSON.parse(plan.spec.get("docs/spec/components/menu.json")).components[0].look.hidden, true);
  // The generated block writes the rule, and the hand rule after the block is gone.
  const [inBlock, after] = plan.sheets[0].text.split("/* generated:end closedHint */");
  assert.ok(inBlock.includes(".closed-hint[hidden]{display:none}"), plan.sheets[0].text);
  assert.ok(!after.includes(".closed-hint[hidden]"), plan.sheets[0].text);
});

// A move writes the spec file again with only the component it moves changed (F1987-45.35): every other byte of the file stays, the
// compact one-line objects of the other components included, and the moved field is the one new line of the component.
test("the plan of the class override keeps every byte of the spec file outside what it moves", () => {
  const hint = bareHint();
  const brand = family("menu").components.find(({ name }) => name === "chromeBrand");
  const indent = (text) => text.split("\n").map((line) => `    ${line}`).join("\n");
  const fileOf = (component) => `{\n  "family": "menu",\n  "components": [\n${indent(JSON.stringify(component, null, 2))},\n    ${JSON.stringify(brand)}\n  ]\n}\n`;
  const block = blockOf(hint);
  const text = [block, ".closed-hint[hidden]{display:none}", ""].join("\n");
  const plan = planOverride([override(hint, ".closed-hint[hidden]", block.split("\n").length + 1, "display:none")], {
    record: recordOf(text),
    sheets: [{ path: SHEET, text }],
    spec: { "docs/spec/components/menu.json": fileOf(hint) },
    declaration: DECLARATION,
  });
  assert.deepEqual(plan.moved.map(({ into }) => into), [{ place: "look" }]);
  assert.equal(plan.spec.get("docs/spec/components/menu.json"), fileOf({ ...hint, look: { ...hint.look, hidden: true } }));
});

// A rule of a part directly after a shown sibling, .<sibling>:not([hidden]) + .<part>, is a holder entry after: true of the part
// (F1987-46.2), which the generator writes as that same rule.
test("the plan of the class override moves a rule after a shown sibling into a holder entry after the sibling", () => {
  const card = family("card");
  const overlays = card.components.find(({ name }) => name === "cardOverlayRow");
  const { holders, ...tools } = card.components.find(({ name }) => name === "cardToolRow");
  const cssBoth = (raw) => TARGETS.find(({ target, comment }) => target === "page" && comment === "css").write(readSpec({ components: [overlays, raw] }, DECLARATION)[1]);
  const block = [`/* generated:begin ${tools.name} by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block */`, ...cssBoth(tools).split("\n"), `/* generated:end ${tools.name} */`].join("\n");
  const text = [block, ".chrome__overlays:not([hidden]) + .chrome__acts{margin-left:0}", ""].join("\n");
  const rule = override(tools, ".chrome__overlays:not([hidden]) + .chrome__acts", block.split("\n").length + 1, "margin-left:0");
  const after = ".chrome__overlays:not([hidden]) + .chrome__acts{margin:0 0 0 0}";
  const plan = planOverride([rule], {
    record: recordOf(text, after),
    sheets: [{ path: SHEET, text }],
    spec: { "docs/spec/components/card.json": JSON.stringify({ family: "card", components: [overlays, tools] }) },
    declaration: DECLARATION,
  });
  assert.deepEqual(plan.stays.map(({ why }) => why), []);
  assert.deepEqual(plan.moved.map(({ into }) => into.entry), [{ holder: "cardOverlayRow", after: true }]);
  assert.deepEqual(JSON.parse(plan.spec.get("docs/spec/components/card.json")).components[1].holders,
    [{ holder: "cardOverlayRow", after: true, look: { margin: ["u-0", "u-0", "u-0", "u-0"] } }]);
  const [inBlock, rest] = plan.sheets[0].text.split("/* generated:end cardToolRow */");
  assert.ok(inBlock.includes(after), plan.sheets[0].text);
  assert.ok(!rest.includes(".chrome__overlays:not([hidden]) + .chrome__acts"), plan.sheets[0].text);
});
