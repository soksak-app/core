// The parts of the families card and sidebar in the inventory of the components spec (F1987, docs/spec/host-parity.md#components-from-one-spec):
// each part names the design that draws it, so its component takes the values of that design.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { fileURLToPath } from "node:url";

const inventory = JSON.parse(readFileSync(fileURLToPath(new URL("../../docs/spec/component-inventory.json", import.meta.url)), "utf8"));
const part = (name) => inventory.parts.find((item) => item.name === name);

test("the badge that the owner puts on a card head is a part of the card family drawn by the head of the canvas", () => {
  const badge = part("cardHeadBadge");
  assert.ok(badge, "the inventory names the part cardHeadBadge");
  assert.equal(badge.family, "card");
  assert.deepEqual(badge.design, [{ file: "canvas/Terminals.dc.html", line: 1091, selector: ".chead .set-badge" }]);
});

test("the badge of a card head is a placement of controlsBadge, the Badge of the view kit", () => {
  // docs/spec/groups.md: the badge of the owner of a group is the Badge of the view kit (tones ok, warn, err, acc, neutral), the part
  // controlsBadge. The head places that component and draws no badge of its own, so the part names controlsBadge, and it is written from
  // the spec once controlsBadge is generated and the head places it.
  const badge = part("cardHeadBadge");
  assert.equal(badge.spec, "controlsBadge");
  assert.match(badge.summary, /placement of controlsBadge/);
});

test("the status lines of a card and a card sidebar take no design from the status bar of the window of the canvas", () => {
  // The canvas .status is the one status bar at the bottom of each window; the cards of the canvas draw no foot, so the page is the
  // reference of both lines.
  for (const name of ["cardStatus", "sidebarStatus"]) {
    assert.deepEqual(part(name).design.filter((place) => place.file.startsWith("canvas/")), [], `${name} names no canvas design`);
  }
});

test("the layout word of a window sidebar head is the generated sidebarHeadLayout in the three workbenches", async () => {
  const { existsSync } = await import("node:fs");
  const { repositoryCoverage } = await import("../component-coverage.mjs");
  const specPath = fileURLToPath(new URL("../../docs/spec/components/sidebar.json", import.meta.url));
  assert.ok(existsSync(specPath), "the sidebar family has its spec file");
  const spec = JSON.parse(readFileSync(specPath, "utf8"));
  const layout = spec.components.find((component) => component.name === "sidebarHeadLayout");
  assert.ok(layout, "the spec declares sidebarHeadLayout");
  // The word is one line of the control text step in the mono font and the strong weight, in fg3, the steps that 11.5 and 600 of the
  // design and the page take on the scale (docs/spec/host-parity.md#the-scale).
  assert.deepEqual(layout.look, { size: "size-control", mono: true, weight: "weight-strong", wrap: "none", color: "fg3" });
  assert.equal(part("sidebarHeadLayout").spec, "sidebarHeadLayout");
  const state = repositoryCoverage().find((item) => item.name === "sidebarHeadLayout");
  assert.deepEqual({ page: state.hosts.page, mygo: state.hosts.mygo, gpuikit: state.hosts.gpuikit }, { page: "spec", mygo: "spec", gpuikit: "spec" });
});

/** The look of the component name of the sidebar spec, and the hosts of its part in the coverage. */
async function generatedSidebarPart(name) {
  const { repositoryCoverage } = await import("../component-coverage.mjs");
  const spec = JSON.parse(readFileSync(fileURLToPath(new URL("../../docs/spec/components/sidebar.json", import.meta.url)), "utf8"));
  const component = spec.components.find((item) => item.name === name);
  assert.ok(component, `the spec declares ${name}`);
  assert.equal(part(name).spec, name, `the part ${name} names its component`);
  const state = repositoryCoverage().find((item) => item.name === name);
  return { component, hosts: { page: state.hosts.page, mygo: state.hosts.mygo, gpuikit: state.hosts.gpuikit } };
}

test("the title of a window sidebar head is the generated sidebarHeadTitle in the three workbenches", async () => {
  const { component, hosts } = await generatedSidebarPart("sidebarHeadTitle");
  // The title is one line of the small text step in the mono font and the strong weight, in fg2, the steps that 11 and 600 of the
  // design .sb-h take on the scale (docs/spec/host-parity.md#the-scale), and it ends in an ellipsis where the head cuts it.
  assert.deepEqual(component.look, { size: "size-small", mono: true, weight: "weight-strong", wrap: "ellipsis", color: "fg2" });
  assert.deepEqual(hosts, { page: "spec", mygo: "spec", gpuikit: "spec" });
});

/** The component name of the spec of family, and the hosts of its part in the coverage. */
async function generatedPart(family, name) {
  const { repositoryCoverage } = await import("../component-coverage.mjs");
  const spec = JSON.parse(readFileSync(fileURLToPath(new URL(`../../docs/spec/components/${family}.json`, import.meta.url)), "utf8"));
  const component = spec.components.find((item) => item.name === name);
  assert.ok(component, `the ${family} spec declares ${name}`);
  assert.equal(part(name).spec, name, `the part ${name} names its component`);
  const state = repositoryCoverage().find((item) => item.name === name);
  return { component, hosts: { page: state.hosts.page, mygo: state.hosts.mygo, gpuikit: state.hosts.gpuikit } };
}

test("the text of a card status line is the generated cardStatusText in the three workbenches", async () => {
  const { component, hosts } = await generatedPart("card", "cardStatusText");
  // The text is one line at the caption size of the status line, in the color that the line gives it, which ends in an ellipsis where
  // the line cuts it; it is no element (docs/spec/notifications.md#card-status-line).
  assert.deepEqual(component.look, { scale: "text-caption-at-base", wrap: "ellipsis", color: "color" });
  assert.equal(component.element, null);
  assert.deepEqual(hosts, { page: "spec", mygo: "spec", gpuikit: "spec" });
});

test("the order badge of a window sidebar head is the generated sidebarHeadOrder in the three workbenches", async () => {
  const { component, hosts } = await generatedPart("sidebar", "sidebarHeadOrder");
  // The badge is one line of the caption step in the mono font and the strong weight, in fg on acc-soft, the steps that 10.5 and 600
  // of the design .ob-n take on the scale, in a box at least order-badge-min wide and high with the padding u-2 and the radius r-3
  // (docs/spec/external-sidebars.md#sidebar-head-and-edge). It is no element: the exposure declares none, so a test reads it through
  // the head core.sidebar.head.
  assert.deepEqual(component.look, {
    size: "size-caption", mono: true, weight: "weight-strong", wrap: "none", color: "fg", fill: "acc-soft", padding: ["u-0", "u-2"],
    radius: "r-3", height: "order-badge-min", minWidth: "order-badge-min", align: "center",
  });
  assert.equal(component.element, null);
  assert.deepEqual(hosts, { page: "spec", mygo: "spec", gpuikit: "spec" });
});

test("a window sidebar of no set shows the generated sidebarNoSet in the three workbenches", async () => {
  const { component, hosts } = await generatedPart("sidebar", "sidebarNoSet");
  // The text names where a set is chosen, as the design .sb-none draws it in place of the sections: 11 px in the mono font in fg3, the
  // step size-small, wrapping, below the head at u-3 and in from the sides at u-4 (docs/spec/external-sidebars.md#sidebar-head-and-edge).
  // It is no element.
  assert.deepEqual(component.look, { size: "size-small", mono: true, wrap: "wrap", color: "fg3", padding: ["u-3", "u-4"] });
  assert.equal(component.element, null);
  assert.deepEqual(hosts, { page: "spec", mygo: "spec", gpuikit: "spec" });
});

test("the caption of a section is the generated sidebarSectionHeader, whose height the layout of each workbench reads", async () => {
  const { component, hosts } = await generatedPart("sidebar", "sidebarSectionHeader");
  // The design .sb-sec stands 6 below the section above and 2 above its body around one line: the padding u-3 and u-1. The 10 px side of
  // the design .sb is no step, so it takes u-4, as sidebarNoSet does. The line of the design body is 1.5 of the text, the loose line
  // line-loose-caption, on the whole pixel: 16 at the base size, so the caption is 24 high in every workbench. It is a list item named by its section, the role
  // that mygo and gpuikit gave it and the page now gives it too (docs/spec/external-sidebars.md#sidebar-head-and-edge).
  assert.deepEqual(component.look, { align: "center", gap: "u-3", fixed: true, width: "fill", padding: ["u-3", "u-4", "u-1", "u-4"],
    height: { line: "line-loose-caption", space: "padding" } });
  assert.equal(component.role, "listitem");
  assert.deepEqual(hosts, { page: "spec", mygo: "spec", gpuikit: "spec" });
  // The layout of the set of each workbench reads the generated height of the caption and holds no number of its own.
  const read = (path) => readFileSync(fileURLToPath(new URL(`../../${path}`, import.meta.url)), "utf8");
  assert.match(read("packages/workbench/app.css"),
    /\.set__section\[data-height=fill\]\[data-caption\]:not\(\[hidden\]\)\{min-height:calc\(var\(--sidebar-section-header-height\) \+ var\(--section-min-h\)\)\}/);
  assert.match(read("packages/workbench-mygo/src/sidebar_screen.go"), /metrics\.SectionCapH = s\.sidebarSectionHeaderHeight\(\)/);
  assert.match(read("packages/workbench-gpuikit/src/components_sidebar.rs"), /section_cap_h: f32::from\(sidebar_section_header_height\(look\)\)/);
});

test("the name of a section in its caption is the generated sidebarSectionName in the three workbenches", async () => {
  const { component, hosts } = await generatedPart("sidebar", "sidebarSectionName");
  // The design .sb-sec is 600 10.5 px mono in fg3: the caption step, the strong weight and the loose line of caption; a long name ends in an
  // ellipsis. It is the element core.sidebar.section.name of the item <side>/<section>.
  assert.deepEqual(component.look, { size: "size-caption", line: "line-loose-caption", mono: true, weight: "weight-strong", wrap: "ellipsis", color: "fg3" });
  assert.equal(component.element, "name");
  assert.deepEqual(hosts, { page: "spec", mygo: "spec", gpuikit: "spec" });
});

test("the caption of a section reads no chrome metric of its own, so workbench.json declares none", () => {
  // The caption takes its size, weight, line and margins from the scale through the generated sidebarSectionHeader and
  // sidebarSectionName (F1987-6.47, F1987-6.48); the old chrome metrics of the caption are read by no host and are removed. The font
  // stays: sidebar-section-font gives plugin views --sidebar-section-font-stack.
  const read = (path) => JSON.parse(readFileSync(fileURLToPath(new URL(`../../${path}`, import.meta.url)), "utf8"));
  for (const path of ["packages/workbench/workbench.json", "packages/workbench-mygo/src/workbench.json", "packages/workbench-gpuikit/src/workbench.json",
    "packages/host/go/src/workbench.json", "packages/host/rust/src/workbench.json", "packages/sok/go/src/workbench.json"]) {
    const { chrome } = read(path);
    const left = ["sidebar-section-at-base", "sidebar-section-weight", "sidebar-section-mt", "sidebar-section-mb", "sidebar-section-line"]
      .filter((name) => Object.hasOwn(chrome, name));
    assert.deepEqual(left, [], `${path} declares the unread caption metrics ${left.join(", ")}`);
    assert.equal(chrome["sidebar-section-font"], "mono-system", path);
  }
});

test("the status line of a card sidebar is the generated sidebarStatus in the three workbenches", async () => {
  const { component, hosts } = await generatedPart("sidebar", "sidebarStatus");
  // The line is a status named by its sidebar <card>:<side> and labelled by what it shows: foot-h high, the width of its sidebar, under a
  // top line of bw in edge, padded u-4 at its sides with the gap u-3 (6, the old sidebar-status-gap), and muted. It holds the generated
  // cardStatusText or, in place of it, the sidebar notice (docs/spec/notifications.md#sidebar-notice).
  assert.deepEqual(component.look, { height: "foot-h", padX: "u-4", gap: "u-3", align: "center", fixed: true, width: "fill",
    borderTop: { width: "topLine", color: "edge" }, text: { color: "muted" } });
  assert.equal(component.role, "status");
  assert.deepEqual(hosts, { page: "spec", mygo: "spec", gpuikit: "spec" });
  const read = (path) => readFileSync(fileURLToPath(new URL(`../../${path}`, import.meta.url)), "utf8");
  assert.match(read("packages/workbench/components-card.js"), /sidebarStatusElement\(document\.createElement\("footer"\)\)/);
  assert.match(read("packages/workbench/sidebar-sections.js"), /cardParts\.cardStatusTextElement\(document, \{ text \}\)/);
  assert.match(read("packages/workbench-mygo/src/sidebar_screen.go"), /s\.sidebarStatus\(c, cardStatusName, label, frame\.Sidebar, metrics\.BorderWidth/);
  assert.match(read("packages/workbench-gpuikit/src/components_cards.rs"), /SidebarStatus::new\(/);
});

test("the tab strip of a card head is the generated cardTabStrip in the three workbenches", async () => {
  const { component, hosts } = await generatedPart("card", "cardTabStrip");
  // The strip scrolls horizontally over the tabs that do not fit with no scrollbar and takes the room that the head leaves; its gap is
  // card-tabs-gap, which mygo sets to nothing while the head shows one tab, as the tabs that it does not show stand in its flow
  // (docs/spec/example-model.md#card-tabs).
  assert.deepEqual(component.look, { align: "center", gap: "gap", scroll: "x" });
  assert.deepEqual(component.params.find((param) => param.name === "gap"), { name: "gap", kind: "length", default: "card-tabs-gap" });
  assert.deepEqual(hosts, { page: "spec", mygo: "spec", gpuikit: "spec" });
  const read = (path) => readFileSync(fileURLToPath(new URL(`../../${path}`, import.meta.url)), "utf8");
  assert.match(read("packages/workbench/components-card.js"), /return cardTabStripElement\(document\.createElement\("div"\)\);/);
  assert.match(read("packages/workbench-mygo/src/cards.go"), /s\.cardTabStrip\(c, id, gap, state, func\(\) \{/);
  assert.match(read("packages/workbench-gpuikit/src/components_cards.rs"), /CardTabStrip::new\(self\.key\.clone\(\), d\.length\("card-tabs-gap"\), &place\)/);
});
