// The head of a drawn window sidebar shows the position of its side in sidebarOrder, counted from 1, and its × turns the sidebar off with the
// scope of the side (docs/spec/external-sidebars.md#sidebar-head-and-edge).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";
import { selectPageWire } from "@soksak/runtime";
let pageMarkup;

const pluginId = "fixture-sidebar-head";
const setId = "fixture-set";

test("the head of the left window sidebar shows 1 and its × turns the sidebar off", { timeout: 5000 }, async () => {
  selectPageWire("plane-sidebar-head");
  // The support modules below read host, so they are imported after the case is selected (scripts/check-page-wire-imports.mjs).
  ({ pageMarkup } = await import("./support/page-markup.mjs"));
  const markup = pageMarkup();
  const dom = new JSDOM(markup, { url: "http://localhost/", pretendToBeVisual: true });
  dom.window.matchMedia = (query) => ({ media: query, matches: true, addEventListener: () => {}, removeEventListener: () => {} });
  globalThis.window = dom.window;
  globalThis.document = dom.window.document;
  globalThis.getComputedStyle = dom.window.getComputedStyle.bind(dom.window);
  globalThis.CSS = dom.window.CSS;
  globalThis.PointerEvent = dom.window.PointerEvent;
  globalThis.MouseEvent = dom.window.MouseEvent;
  globalThis.devicePixelRatio = 2;
  const planeEl = document.getElementById("plane");
  Object.defineProperty(planeEl, "clientWidth", { value: 800 });
  Object.defineProperty(planeEl, "clientHeight", { value: 600 });
  const style = document.createElement("style");
  style.textContent = ".card { --bw: 1px; --divider: 1px; }";
  document.head.appendChild(style);

  const { installEnvironment } = await import("../environment.js");
  assert.deepEqual(installEnvironment({
    runtime: "runtime",
    workspace: { focus: "main", grid: { root: { card: "main", tabs: [{ plugin: pluginId, title: "main" }] } } },
    sidebars: { sets: [{ id: setId, title: "Fixture", layout: "list", sections: [] }], links: [{ place: "left", plugin: null, set: setId }] },
  }, { plugins: [{ id: pluginId, package: "@fixture/sidebar-head", version: "0.0.1", folder: "/installed/plugin", manifest: {
    id: pluginId, name: "Fixture", description: "검사용 표면.", maker: "soksak fixtures", mark: "f", icon: "<path/>",
    surface: { composition: { kind: "view", page: "ui/index.html" } },
  } }] }), [], "the fixture environment refused a plugin");
  const { registry } = await import("../exposure.js");
  registry.declare("core", JSON.parse(readFileSync(new URL("../exposure.json", import.meta.url), "utf8")).exposes);
  const plane = await import("../plane.js");
  const { value } = await import("../settings.js");
  try {
    let held = null;
    plane.onLayout((made, draw) => { held = draw; });
    const drawHeld = () => { const draw = held; held = null; draw(); };
    plane.adopt(plane.fresh(), "spc-aaaaaa");
    drawHeld();
    const side = document.querySelector('[data-card-id="left"]');
    assert.ok(side, "the left window sidebar is drawn");
    const order = value("sidebarOrder").indexOf("left") + 1;
    // The head row is the top row of the sidebar: the position, the name of the set, its layout badge and the × (docs/spec/external-sidebars.md#sidebar-head-and-edge).
    const head = side.querySelector(":scope > header.sidebar-head");
    assert.ok(head, "the sidebar has no head row");
    assert.equal(head.querySelector(".sidebar-head__order").textContent, String(order), "the head shows the position of the side in sidebarOrder");
    assert.equal(head.querySelector(".sidebar-head__name").textContent, "Fixture", "the head shows the name of the set");
    assert.equal(head.querySelector(".sidebar-head__layout").textContent, "목록", "the head shows the layout badge of the set");
    assert.equal(side.querySelector(":scope > .status"), null, "the sidebar keeps its status line below the head");
    const fold = head.querySelector(":scope > .sidebar-head__fold-hold > .sidebar-head__fold");
    assert.ok(fold, "the head has the × control");
    assert.equal(fold.dataset.expose, "core.sidebar.fold");
    assert.equal(fold.dataset.command, "core.settings.change");
    assert.equal(fold.dataset.key, "left");
    assert.match(fold.innerHTML, /<svg width="16" height="16" viewBox="0 0 16 16"/, "the × of the head is the design icon on the 16 viewBox");
    assert.match(fold.innerHTML, /M4\.5 4\.5l7 7M11\.5 4\.5l-7 7/, "the × of the head is the design close path");
  } finally {
    dom.window.close();
  }
});

// The order badge of the head is the generated sidebarHeadOrder: the accent-soft background, the text color fg, the declared minimum box
// with the padding u-2 and the radius r-3 of the scale, the mono font at the steps size-caption and weight-strong, which 10.5 and 600 of
// the design take (docs/spec/external-sidebars.md#sidebar-head-and-edge; docs/spec/host-parity.md#the-scale).
test("the order badge of the head has the design box, colors and font", () => {
  const css = readFileSync(new URL("../app.css", import.meta.url), "utf8");
  const rule = css.match(/\.sidebar-head__order\{([^}]*)\}/);
  assert.ok(rule, "the head has no rule for the order badge");
  for (const declaration of [
    "background:var(--acc-soft)", "color:var(--fg)", "font-weight:var(--weight-strong)", "font-size:var(--size-caption)",
    "font-family:var(--font-mono)", "min-width:var(--order-badge-min)", "height:var(--order-badge-min)",
    "padding:0 var(--u-2)", "border-radius:var(--r-3)",
  ]) {
    assert.ok(rule[1].includes(declaration), `the order badge rule lacks ${declaration}`);
  }
});

// The head text of a window sidebar is the design text: the name is 11 px at the base size in the mono font at weight 600 in fg2, and the
// layout word is the generated sidebarHeadLayout, the steps size-control, mono and weight-strong of the scale in fg3, which 11.5 px of
// .c-desc and the head weight 600 take (docs/design/settings-projects-plugins.html, .sb-h and .c-desc; docs/spec/host-parity.md#the-scale).
test("the head name and layout word draw the design text sizes, weight and colors", () => {
  const css = readFileSync(new URL("../app.css", import.meta.url), "utf8");
  const declared = JSON.parse(readFileSync(new URL("../workbench.json", import.meta.url), "utf8"));
  const head = css.match(/\.sidebar-head\{([^}]*)\}/)?.[1] ?? "";
  // The generated sidebarHead draws no text of its own: its name and layout word state the font, size and weight below, so the head
  // states no font.
  assert.doesNotMatch(head, /font-(family|size|weight):/, "the head states no font that no text of its own reads");
  assert.match(head, /color:var\(--fg2\)/, "the head text is fg2");
  // The name is the generated sidebarHeadTitle: the steps size-small, mono and weight-strong that 11 px and 600 of .sb-h take, in fg2,
  // one line that ends in an ellipsis where the head cuts it.
  const name = css.match(/\.sidebar-head__name\{([^}]*)\}/)?.[1] ?? "";
  assert.match(name, /font-family:var\(--font-mono\)/, "the name states the mono font");
  assert.match(name, /font-size:var\(--size-small\)/, "the name is the small step of the scale");
  assert.match(name, /font-weight:var\(--weight-strong\)/, "the name is the strong weight of the scale");
  assert.match(name, /text-overflow:ellipsis/, "the name ends in an ellipsis where the head cuts it");
  assert.match(name, /color:var\(--fg2\)/, "the name is fg2");
  const word = css.match(/\.sidebar-head__layout\{([^}]*)\}/)?.[1] ?? "";
  assert.match(word, /font-family:var\(--font-mono\)/, "the layout word states the mono font of the head");
  assert.match(word, /font-size:var\(--size-control\)/, "the layout word is the control step of the scale");
  assert.match(word, /font-weight:var\(--weight-strong\)/, "the layout word is the strong weight of the scale");
  assert.match(word, /color:var\(--fg3\)/, "the layout word is fg3");
  assert.match(css, /--sidebar-head-font-size:calc\(var\(--size\) \* var\(--sidebar-head-at-base\) \/ var\(--text-base\)\)/);
  assert.equal(declared.chrome["sidebar-head-at-base"], "11");
  assert.equal(declared.chrome["sidebar-head-font"], "mono-system");
});

// The caption of a section in a list sidebar is the design caption .sb-sec (docs/design/settings-projects-plugins.html): its name is the
// generated sidebarSectionName, the chrome metric sidebar-section-at-base in the mono font at the strong weight in fg3, on the line step of caption.
// The caption is the name of the section in its row, not the tab of a tabbed set.
test("the section caption draws the design caption size, weight, font and color", () => {
  const css = readFileSync(new URL("../app.css", import.meta.url), "utf8");
  const name = css.match(/\.set__name\{([^}]*)\}/)?.[1] ?? "";
  assert.match(name, /font-family:var\(--font-mono\)/, "the caption reads the mono font of the design");
  assert.match(name, /font-size:calc\(var\(--size\) \* var\(--sidebar-section-at-base\) \/ var\(--text-base\)\)/, "the caption size is the chrome metric sidebar-section-at-base, 10.5 px at the base size");
  assert.match(name, /font-weight:var\(--sidebar-section-weight\)/, "the caption weight is the chrome metric sidebar-section-weight, 600");
  assert.match(name, /line-height:var\(--sidebar-section-line\)/, "the caption line is the chrome metric sidebar-section-line");
  assert.match(name, /color:var\(--fg3\)/, "the caption is fg3");
  assert.match(name, /text-overflow:ellipsis/, "a long name ends in an ellipsis");
});

// The caption head takes its margins from the chrome metrics sidebar-section-mt and -mb, and its height is the line of its caption, the
// size times sidebar-section-line, with the two margins (F1290-14-4n).
test("the section caption head takes its margins and its height from the chrome metrics", () => {
  const css = readFileSync(new URL("../app.css", import.meta.url), "utf8");
  const head = css.match(/\.set__head\{([^}]*)\}/)?.[1] ?? "";
  assert.match(head, /padding:var\(--sidebar-section-mt\) var\(--u-4\) var\(--sidebar-section-mb\) var\(--u-4\)/, "the head pads by the margins mt and mb");
  const height = css.match(/--sidebar-section-header-height:([^}]*)\}/)?.[1] ?? "";
  assert.match(height, /var\(--sidebar-section-mt\)/, "the height counts the top margin");
  assert.match(height, /var\(--sidebar-section-mb\)/, "the height counts the bottom margin");
  assert.match(height, /var\(--sidebar-section-at-base\)/, "the height of the line is the size of the caption");
  assert.match(height, /var\(--sidebar-section-line\)/, "the height of the line is the metric line");
});

// A window sidebar is a card, so its head is the head of a card: head-h high with no space below it, and its items are the design
// sidebar-head-gap apart (docs/spec/external-sidebars.md#sidebar-head-and-edge). The grid row of the sidebar card is the card head row.
test("the window head is the height of a card head, with the design gap between its items", () => {
  const css = readFileSync(new URL("../app.css", import.meta.url), "utf8");
  const declared = JSON.parse(readFileSync(new URL("../workbench.json", import.meta.url), "utf8"));
  const head = css.match(/\.sidebar-head\{([^}]*)\}/)?.[1] ?? "";
  assert.match(head, /height:var\(--head-h\)/, "the head is not the height of a card head");
  assert.doesNotMatch(head, /margin-bottom|min-height/, "the head has a space below it or a height of its own");
  assert.match(head, /gap:var\(--sidebar-head-gap\)/, "the items of the head are 6 px apart");
  assert.match(css, /\.sidebar-window\{position:absolute;display:flex;flex-direction:column;/,
    "the frame of a window sidebar is not the column whose first row is the head");
  assert.equal(declared.chrome["sidebar-head-min-h"], undefined, "the chrome metrics declare a head height of the window sidebar");
  assert.equal(declared.chrome["sidebar-head-margin"], undefined, "the chrome metrics declare a space below the window sidebar head");
  assert.equal(declared.chrome["sidebar-head-gap"], "6px");
});

// The head of a window sidebar draws no line below it: the design .sb-h has no border, and the space below it separates it from the
// set (docs/design/settings-projects-plugins.html; docs/spec/external-sidebars.md#sidebar-head-and-edge).
test("the window head draws no border line, as the design .sb-h", () => {
  const css = readFileSync(new URL("../app.css", import.meta.url), "utf8");
  const head = css.match(/\.sidebar-head\{([^}]*)\}/)?.[1] ?? "";
  assert.doesNotMatch(head, /border/, "the head has no border");
});

// The caption of a section in a list set is the design text line .sb-sec (docs/design/settings-projects-plugins.html): the generated
// sidebarSectionHeader, the padding u-3 above and u-1 below one line of caption (6, 16 and 2 at the base size), no background and no rule; the
// head height and the band belong to the tabs of a tabbed set only. A fill section reads the same generated height for its caption.
test("the section caption is the design text line without a band or a rule", () => {
  const css = readFileSync(new URL("../app.css", import.meta.url), "utf8");
  const caption = css.match(/\.set__head\{([^}]*)\}/)?.[1] ?? "";
  assert.match(css, /:root\{--sidebar-section-header-height:calc\(round\(up, calc\(var\(--size\) \* var\(--sidebar-section-at-base\) \/ var\(--text-base\) \* var\(--sidebar-section-line\)\), var\(--pixel\)\) \+ var\(--sidebar-section-mt\) \+ var\(--sidebar-section-mb\)\)\}/,
    "the height of the caption is its line between its padding");
  assert.match(caption, /height:var\(--sidebar-section-header-height\);box-sizing:border-box/, "the caption is as high as its line and its padding");
  assert.match(caption, /padding:var\(--sidebar-section-mt\) var\(--u-4\) var\(--sidebar-section-mb\) var\(--u-4\)/, "the caption keeps the design margins 6 and 2, the chrome metrics mt and mb");
  assert.doesNotMatch(caption, /background|box-shadow|border[:-](?!box)/, "the caption draws no band and no rule");
  const block = css.slice(css.indexOf("/* generated:begin sidebarSection by"), css.indexOf("/* generated:end sidebarSection */"));
  assert.match(block, /\.set__section\[data-height=fill\]\[data-caption\]:not\(\[hidden\]\)\{min-height:calc\(var\(--sidebar-section-header-height\) \+ var\(--section-min-h\)\)\}/,
    "a fill section that declares caption keeps its caption and the minimum height");
  assert.match(block, /\.set__section\[data-height=fill\]:not\(\[hidden\]\)\{flex:1 1 0;min-height:var\(--section-min-h\)/, "a fill section without caption keeps only the minimum height");
  assert.doesNotMatch(css.replace(block, ""), /data-height/, "no hand rule sizes a section by its height");
  assert.equal(css.match(/\.set__head\{/g).length, 1, "no hand rule draws the caption");
});
