// Checks the chrome of the main window of each host against the design (docs/design/settings-projects-plugins.html, row F1217-18-16 of docs/features.md). The
// sizes are the rects of the declared elements: the title bar row is 38 points (.tb), a card header is 28 points (.card-h), the top-bar
// project chip is 24 points (.tchip), and a space tab is 22 points (.ptab). The colours are pixels of a frame that the window delivers,
// at each element's rect, compared with the design tokens of the midnight theme in dark and light mode (themeVars in the design file):
// the title bar background (--bg2), the active chip (its project colour over --bg2, the tint of the selected project tab), the space
// tab row (--bg1), the active space tab (.ptab.on, --acc-soft over --bg1) and an inactive space tab (.ptab, no fill). The card header
// font is not read here.
import assert from "node:assert/strict";
import test from "node:test";

import { APPS, open } from "@soksak/window-check/app.mjs";
import { frames } from "@soksak/window-check/frame.mjs";
import { requireNoLostStills } from "@soksak/window-check/stills.mjs";
import { pixelAt, readFrame } from "./benchmark/cases/frame-pixels.mjs";
import { fresh, startTab } from "./fixture.mjs";
import { tabElementIndex } from "./input-probe.mjs";
import { mkdtempSync, realpathSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const TITLE_BAR_HEIGHT = 38;
const CARD_HEADER_HEIGHT = 28;
const PROJECT_CHIP_HEIGHT = 24;
const SPACE_TAB_HEIGHT = 22;

// The tokens of the midnight theme (hue 232), by the design's H(l, sat): hsl(232 sat% l%) with the saturation of each token.
const MIDNIGHT = {
  dark: { bg1: { h: 232, s: 20, l: 9 }, bg2: { h: 232, s: 20, l: 11.5 }, bg4: { h: 232, s: 20, l: 16 }, fg2: { h: 232, s: 8, l: 71 }, acc: "#7b82ff" },
  light: { bg1: { h: 232, s: 10, l: 99.5 }, bg2: { h: 232, s: 12, l: 97 }, bg4: { h: 232, s: 14, l: 93 }, fg2: { h: 232, s: 10, l: 32 }, acc: "#4a50d0" },
};
// The space of the active tab is --acc-soft, the accent at 17 percent over the background of the row.
const ACCENT_SOFT_ALPHA = 0.17;
// The selected project tab is its project colour at --project-tab-mix, 24 percent, over the title bar (app.css
// .bar-tab[data-tinted=true], workbench.json).
const PROJECT_TAB_MIX = 0.24;
// The colour difference that a rendered pixel may differ from the design value, per channel.
const COLOUR_TOLERANCE = 4;
// The name of a card tab is drawn in glyph pixels. A pixel matches --fg2 within this difference per channel, and the name needs at least
// GLYPH_MIN_PIXELS matching pixels, so one stray or anti-aliased pixel cannot pass the check.
const GLYPH_TOLERANCE = 24;
const GLYPH_MIN_PIXELS = 3;
// The card tab labels of the two fixture probes: the first probe sets "Layout probe" with its declared command layoutprobe.title, and the
// second probe declares "Layout probe 2" in its view (tab.title, docs/spec/plugins.md:324). Their lengths differ by two characters.
const LABEL_SHORT = "Layout probe";
const LABEL_LONG = "Layout probe 2";
// The text size of the card tab (card-tab-at-base, 11.5 points) and the advance of a monospace character at that size, 0.6 em, which the
// monospace stack of the design (--mono) gives. The advance measured from the width difference of two labels must match it within 0.6 points.
const CARD_TAB_SIZE = 11.5;
const CARD_TAB_ADVANCE = 0.6 * CARD_TAB_SIZE;
const ADVANCE_TOLERANCE = 0.6;

/** Converts an hsl colour of the design to its rgb channels, with hue in degrees and saturation and lightness in percent. */
function hslToRgb({ h, s, l }) {
  const sat = s / 100;
  const light = l / 100;
  const a = sat * Math.min(light, 1 - light);
  const channel = (n) => {
    const k = (n + h / 30) % 12;
    return light - a * Math.max(-1, Math.min(k - 3, 9 - k, 1));
  };
  return [channel(0), channel(8), channel(4)].map((value) => Math.round(value * 255));
}

/** Converts a #rrggbb colour of the design to its rgb channels. */
function hexToRgb(hex) {
  const n = parseInt(hex.slice(1), 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
}

/** The rgb channels of colour at alpha over the background, the design's color-mix of colour with transparent. */
function over(colour, alpha, background) {
  return colour.map((value, index) => Math.round(value * alpha + background[index] * (1 - alpha)));
}

/** Fails with a message when the rgb channels of the pixel at point differ from the expected ones by more than the tolerance. */
function assertColour(frame, point, want, message) {
  const got = pixelAt(frame, point).slice(0, 3);
  const off = got.some((value, index) => Math.abs(value - want[index]) > COLOUR_TOLERANCE);
  assert.equal(off, false, `${message}: the pixel is rgb(${got.join(", ")}), the design is rgb(${want.join(", ")})`);
}

/** Whether the rgb channels of a pixel are within the difference of the expected channels. */
const closeTo = (pixel, want, difference) => want.every((value, index) => Math.abs(pixel[index] - value) <= difference);

/** A point of a rect at a horizontal offset from its left edge, at the middle height, inside the padding of the element. */
const inside = (rect, dx = 3) => ({ x: rect.x + dx, y: rect.y + rect.height / 2 });

for (const app of Object.values(APPS)) {
  test(`${app.name}: the chrome of the main window has the design sizes and fills`, { timeout: 300000 }, async (t) => {
    console.info(`START ${app.name}: chrome design sizes and fills`);
    const s = await open(t, app);
    await fresh(s);
    await s.presented();

    const bar = await s.rect("core.chrome.bar");
    assert.equal(bar.height, TITLE_BAR_HEIGHT, `${app.name}: the title bar row is ${bar.height} points high, want ${TITLE_BAR_HEIGHT}`);
    const header = await s.rect("core.card.header", 0);
    assert.equal(header.height, CARD_HEADER_HEIGHT, `${app.name}: the card header is ${header.height} points high, want ${CARD_HEADER_HEIGHT}`);
    // A second project opens from a folder of this check, so the chip of the first project is the active one and the chip of the second is inactive.
    const firstProject = (await s.get("core.project")).id;
    const secondRoot = realpathSync(mkdtempSync(join(tmpdir(), "chrome-check-")));
    const second = await s.run("core.project.open", { root: secondRoot, color: "#7db4ff" });
    // The project leaves the registry and its folder is removed when the check ends, also when an assertion fails: the application
    // logs an error for a project that it still lists while its folder is gone, so the cleanup comes before the error audit.
    s.cleanups.push(async () => {
      if ((await s.get("core.projects")).some((project) => project.id === second.id)) await s.run("core.project.close", { id: second.id });
      rmSync(secondRoot, { recursive: true, force: true });
    });
    await s.run("core.project.activate", { id: firstProject });
    const chips = await s.get("core.projects");
    const projectColour = hexToRgb(chips.find((project) => project.id === firstProject).color);
    const chip = await s.rect("core.project-tab", chips.findIndex((project) => project.id === firstProject));
    const inactiveChip = await s.rect("core.project-tab", chips.findIndex((project) => project.id === second.id));
    assert.equal(chip.height, PROJECT_CHIP_HEIGHT, `${app.name}: the top-bar project chip is ${chip.height} points high, want ${PROJECT_CHIP_HEIGHT}`);

    // An inactive space tab is needed for the off state, so the check adds a space and makes the first space the active one again.
    const firstSpace = (await s.get("core.project")).activeSpaceId;
    await s.run("core.space.add");
    await s.run("core.space.activate", { id: firstSpace });
    const project = await s.get("core.project");
    const activeTab = await s.rect("core.space-tab", project.spaces.findIndex((space) => space.id === firstSpace));
    const inactiveTab = await s.rect("core.space-tab", project.spaces.findIndex((space) => space.id !== firstSpace));
    assert.equal(activeTab.height, SPACE_TAB_HEIGHT, `${app.name}: the space tab is ${activeTab.height} points high, want ${SPACE_TAB_HEIGHT}`);

    // The card header font: the first probe tab takes three labels with its declared command layoutprobe.title, and the second probe tab
    // shows LABEL_LONG in the same card. "iiii..." and "MMMM..." have the length of LABEL_LONG, so a monospace face gives three equal tab
    // widths, which checks equal advance across letters. The advance is the width difference of LABEL_LONG and LABEL_SHORT over their
    // length difference.
    const start = await startTab(s);
    const focused = (await s.get("core.grid")).cards.find((entry) => entry.focused);
    const added = await s.run("core.card.add-tab", { card: focused.id, plugin: "layoutprobe2" });
    const widthOf = async (text) => {
      await s.run("layoutprobe.title", { text }, start.surface);
      await s.presented();
      return s.rect("core.card.tab", tabElementIndex(await s.get("core.grid"), start.surface));
    };
    const narrow = await widthOf("i".repeat(LABEL_LONG.length));
    const wide = await widthOf("M".repeat(LABEL_LONG.length));
    const short = await widthOf(LABEL_SHORT);
    const long = await s.rect("core.card.tab", tabElementIndex(await s.get("core.grid"), added.tab));
    assert.ok(Math.abs(narrow.width - wide.width) <= 1 && Math.abs(wide.width - long.width) <= 1,
      `${app.name}: the tab widths of the labels i and M of ${LABEL_LONG.length} characters and of ${LABEL_LONG} are ${narrow.width}, ${wide.width} and ${long.width} points, want equal within 1 point`);
    const advance = (long.width - short.width) / (LABEL_LONG.length - LABEL_SHORT.length);
    assert.ok(Math.abs(advance - CARD_TAB_ADVANCE) <= ADVANCE_TOLERANCE, `${app.name}: the card tab advance is ${advance.toFixed(2)} points, want ${CARD_TAB_ADVANCE.toFixed(2)} for a monospace face at ${CARD_TAB_SIZE} points`);
    assert.ok(short.height >= CARD_TAB_SIZE && short.height <= CARD_HEADER_HEIGHT, `${app.name}: the card tab is ${short.height} points high, between ${CARD_TAB_SIZE} and ${CARD_HEADER_HEIGHT} points`);

    for (const mode of ["dark", "light"]) {
      const token = MIDNIGHT[mode];
      await s.run("core.settings.theme", { name: "midnight", mode });
      await s.presented();
      // displayed is the display time of the refresh that shows the theme, which is up to one refresh after the reply, so a still
      // planned at the start of the recording can precede it. The recording plans a still each refresh, stop ends it once a still
      // requested at or after displayed has completed, and the last still shows the theme (docs/spec/endpoint.md).
      const start = (await s.presented()).displayed;
      const recording = await s.record();
      const stopped = await recording.stop({ after: start });
      requireNoLostStills(recording.judge(), `the ${mode} recording`);
      const files = frames(stopped.frames);
      assert.ok(files.length >= 1, `${app.name}: the ${mode} recording holds no frame`);
      const frame = readFrame(files.at(-1));

      const bg1 = hslToRgb(token.bg1);
      const bg2 = hslToRgb(token.bg2);
      const bg4 = hslToRgb(token.bg4);
      const accent = hexToRgb(token.acc);
      // The title bar background, a point in its bottom strip clear of the text and the controls.
      assertColour(frame, { x: bar.x + 2, y: bar.y + bar.height - 4 }, bg2, `${app.name}: the ${mode} title bar background`);
      // The active project chip is its project colour over the title bar, and its padding is clear of the text.
      // The inactive project chip has no fill over the title bar, which is --bg2.
      assertColour(frame, inside(inactiveChip), bg2, `${app.name}: the ${mode} inactive project chip fill`);
      assertColour(frame, inside(chip), over(projectColour, PROJECT_TAB_MIX, bg2), `${app.name}: the ${mode} active project chip fill`);
      // The active space tab is --acc-soft over the row, and the inactive one has no fill over the row background --bg1.
      assertColour(frame, inside(activeTab), over(accent, ACCENT_SOFT_ALPHA, bg1), `${app.name}: the ${mode} active space tab fill`);
      assertColour(frame, inside(inactiveTab), bg1, `${app.name}: the ${mode} inactive space tab fill`);
      // The inactive card tab draws its name in --fg2: at least GLYPH_MIN_PIXELS pixels of its rect match that token.
      const fg2 = hslToRgb(token.fg2);
      let matches = 0;
      for (let x = Math.floor(short.x); x < short.x + short.width; x += 1) {
        for (let y = Math.floor(short.y); y < short.y + short.height; y += 1) {
          if (closeTo(pixelAt(frame, { x, y }).slice(0, 3), fg2, GLYPH_TOLERANCE)) matches += 1;
        }
      }
      assert.ok(matches >= GLYPH_MIN_PIXELS, `${app.name}: the ${mode} card tab name has ${matches} pixels of --fg2 rgb(${fg2.join(", ")}), want at least ${GLYPH_MIN_PIXELS}`);
    }
    assert.equal(inactiveChip.height, PROJECT_CHIP_HEIGHT, `${app.name}: the inactive project chip is ${inactiveChip.height} points high, want ${PROJECT_CHIP_HEIGHT}`);
    // The project that the check opened leaves the registry as it was.
    await s.run("core.project.close", { id: second.id });
  });
}
