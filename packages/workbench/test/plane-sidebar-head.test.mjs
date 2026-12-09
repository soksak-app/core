// The head of a drawn window sidebar shows the position of its side in sidebarOrder, counted from 1, and its × turns the sidebar off with the
// scope of the side (docs/spec/external-sidebars.md#sidebar-head-and-edge).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";
import { selectPageWire } from "@soksak/runtime";
import { pageMarkup } from "./support/page-markup.mjs";

const pluginId = "fixture-sidebar-head";
const setId = "fixture-set";

test("the head of the left window sidebar shows 1 and its × turns the sidebar off", { timeout: 5000 }, async () => {
  selectPageWire("plane-sidebar-head");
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
    const head = side.querySelector(":scope > header.chrome.sidebar-head");
    assert.ok(head, "the sidebar has no head row");
    assert.equal(head.querySelector(".sidebar-head__order").textContent, String(order), "the head shows the position of the side in sidebarOrder");
    assert.equal(head.querySelector(".sidebar-head__name").textContent, "Fixture", "the head shows the name of the set");
    assert.equal(head.querySelector(".sidebar-head__layout").textContent, "목록", "the head shows the layout badge of the set");
    assert.equal(side.querySelector(":scope > .status"), null, "the sidebar keeps its status line below the head");
    const fold = head.querySelector(":scope > .sidebar-head__fold");
    assert.ok(fold, "the head has the × control");
    assert.equal(fold.dataset.expose, "core.sidebar.fold");
    assert.equal(fold.dataset.command, "core.settings.change");
    assert.equal(fold.dataset.side, "left");
    assert.match(fold.innerHTML, /<svg width="16" height="16" viewBox="0 0 16 16"/, "the × of the head is the design icon on the 16 viewBox");
    assert.match(fold.innerHTML, /M4\.5 4\.5l7 7M11\.5 4\.5l-7 7/, "the × of the head is the design close path");
  } finally {
    dom.window.close();
  }
});

// The order badge of the head is the design box: the accent-soft background, the text color fg, the declared minimum box with its
// padding and radius, the mono font at the declared size and weight (docs/spec/external-sidebars.md#sidebar-head-and-edge).
test("the order badge of the head has the design box, colors and font", () => {
  const css = readFileSync(new URL("../app.css", import.meta.url), "utf8");
  const rule = css.match(/\.sidebar-head__order\{([^}]*)\}/);
  assert.ok(rule, "the head has no rule for the order badge");
  for (const declaration of [
    "background:var(--acc-soft)", "color:var(--fg)", "font-weight:var(--order-badge-weight)", "font-size:var(--order-badge-font-size)",
    "font-family:var(--order-badge-font-stack)", "min-width:var(--order-badge-min)", "height:var(--order-badge-min)",
    "padding:0 var(--order-badge-pad)", "border-radius:var(--order-badge-radius)",
  ]) {
    assert.ok(rule[1].includes(declaration), `the order badge rule lacks ${declaration}`);
  }
  assert.match(css, /--order-badge-font-size:calc\(var\(--size\) \* var\(--order-badge-at-base\) \/ var\(--text-base\)\)/);
});

// The head text of a window sidebar is the design text: the name is 11 px at the base size in the mono font at weight 600 in fg2, and the
// layout word is the generated sidebarHeadLayout, the steps size-control, mono and weight-strong of the scale in fg3, which 11.5 px of
// .c-desc and the head weight 600 take (docs/design/settings-projects-plugins.html, .sb-h and .c-desc; docs/spec/host-parity.md#the-scale).
test("the head name and layout word draw the design text sizes, weight and colors", () => {
  const css = readFileSync(new URL("../app.css", import.meta.url), "utf8");
  const declared = JSON.parse(readFileSync(new URL("../workbench.json", import.meta.url), "utf8"));
  const head = css.match(/\.sidebar-head\{([^}]*)\}/)?.[1] ?? "";
  assert.match(head, /font-family:var\(--sidebar-head-font-stack\)/, "the head reads the mono font of the design");
  assert.match(head, /font-size:var\(--sidebar-head-font-size\)/, "the head text is 11 px at the base size");
  assert.match(head, /font-weight:var\(--sidebar-head-weight\)/, "the head text is weight 600");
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
  assert.equal(declared.chrome["sidebar-head-weight"], "600");
  assert.equal(declared.chrome["sidebar-head-font"], "mono-system");
});

// The caption of a section in a list sidebar is the design caption: 10.5 px at the base size in the mono font at weight 600 in fg3
// (docs/design/settings-projects-plugins.html, .sb-sec). The caption is the name of the section in the head band, not the tab of a tabbed set.
test("the section caption draws the design caption size, weight, font and color", () => {
  const css = readFileSync(new URL("../app.css", import.meta.url), "utf8");
  const declared = JSON.parse(readFileSync(new URL("../workbench.json", import.meta.url), "utf8"));
  const settings = readFileSync(new URL("../theme-tokens.js", import.meta.url), "utf8");
  const caption = css.match(/\.set__head\{([^}]*)\}/)?.[1] ?? "";
  assert.match(caption, /font-family:var\(--sidebar-section-font-stack\)/, "the caption reads the mono font of the design");
  assert.match(caption, /font-size:var\(--sidebar-section-font-size\)/, "the caption is 10.5 px at the base size");
  assert.match(caption, /font-weight:var\(--sidebar-section-weight\)/, "the caption is weight 600");
  assert.match(caption, /color:var\(--fg3\)/, "the caption is fg3");
  assert.match(css, /--sidebar-section-font-size:calc\(var\(--size\) \* var\(--sidebar-section-at-base\) \/ var\(--text-base\)\)/);
  assert.match(settings, /"--sidebar-section-font-stack": fontOf\(CHROME\["sidebar-section-font"\]\)\.stack/);
  assert.equal(declared.chrome["sidebar-section-at-base"], "10.5");
  assert.equal(declared.chrome["sidebar-section-weight"], "600");
  assert.equal(declared.chrome["sidebar-section-font"], "mono-system");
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
  assert.match(css, /\.card:has\(> \.sidebar-head\)\{grid-template-rows:minmax\(0,var\(--head-h\)\) minmax\(0,1fr\)\}/,
    "the grid row of the head is not the card head row");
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

// The caption of a section in a list set is the design text line .sb-sec (docs/design/settings-projects-plugins.html): margin 6px 0 2px, one line at the line
// height 1.5 of the design body, no background and no rule; the head height and the band belong to the tabs of a tabbed set only.
test("the section caption is the design text line without a band or a rule", () => {
  const css = readFileSync(new URL("../app.css", import.meta.url), "utf8");
  const declared = JSON.parse(readFileSync(new URL("../workbench.json", import.meta.url), "utf8"));
  const caption = css.match(/\.set__head\{([^}]*)\}/)?.[1] ?? "";
  assert.match(caption, /height:auto/, "the caption is as high as its line and margins, not the head height");
  assert.match(caption, /padding:var\(--sidebar-section-mt\) var\(--section-head-pad\) var\(--sidebar-section-mb\)/, "the caption keeps the design margins 6 and 2");
  assert.match(caption, /line-height:var\(--sidebar-section-line\)/, "the caption line is 1.5 of its size");
  assert.match(caption, /background:none/, "the caption draws no band");
  assert.match(caption, /box-shadow:none/, "the caption draws no rule");
  assert.match(css, /min-height:calc\(var\(--sidebar-section-mt\) \+ var\(--sidebar-section-font-size\) \* var\(--sidebar-section-line\) \+ var\(--sidebar-section-mb\) \+ var\(--section-min-h\)\)/,
    "a fill section keeps its caption and the minimum height");
  assert.match(css, /\.set__section\[data-height=fill\]:not\(\[hidden\]\)\{[^}]*min-height:var\(--section-min-h\)/,
    "a fill section without caption keeps only the minimum height");
  assert.match(css, /\.set__section\[data-height=fill\]\[data-caption\]:not\(\[hidden\]\)\{min-height:calc\(/,
    "only a fill section that declares caption counts its caption");
  assert.equal(declared.chrome["sidebar-section-mt"], "6px");
  assert.equal(declared.chrome["sidebar-section-mb"], "2px");
  assert.equal(declared.chrome["sidebar-section-line"], "1.5");
});
