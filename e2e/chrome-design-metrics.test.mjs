// Checks the chrome of the main window of each host against the design (settings-36 11.html, row F1217-18-16 of docs/features.md). The
// sizes are the rects of the declared elements: the title bar row is 38 points (.tb), a card header is 28 points (.card-h), the top-bar
// project chip is 24 points (.tchip), and a space tab is 22 points (.ptab). The title bar background is a pixel of a frame that the window
// delivers, compared with the design token --bg2 of the midnight theme in dark and light mode (themeVars in the design file). The fonts of
// the design are not read here.
import assert from "node:assert/strict";
import test from "node:test";

import { APPS, open } from "@soksak/window-check/app.mjs";
import { frames } from "@soksak/window-check/frame.mjs";
import { requireNoLostStills } from "@soksak/window-check/stills.mjs";
import { pixelAt, readFrame } from "./benchmark/cases/frame-pixels.mjs";
import { fresh } from "./fixture.mjs";

const TITLE_BAR_HEIGHT = 38;
const CARD_HEADER_HEIGHT = 28;
const PROJECT_CHIP_HEIGHT = 24;
const SPACE_TAB_HEIGHT = 22;

// The --bg2 token of the midnight theme (hue 232): dark is hsl(232 20% 11.5%) and light is hsl(232 12% 97%), by the design's H(l, sat).
const MIDNIGHT_TITLE_BAR = { dark: { h: 232, s: 20, l: 11.5 }, light: { h: 232, s: 12, l: 97 } };
// The colour difference that a rendered pixel may differ from the design value, per channel.
const COLOUR_TOLERANCE = 4;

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

for (const app of Object.values(APPS)) {
  test(`${app.name}: the chrome of the main window has the design sizes and title bar colour`, { timeout: 300000 }, async (t) => {
    console.info(`START ${app.name}: chrome design sizes and colour`);
    const s = await open(t, app);
    await fresh(s);
    await s.presented();

    const bar = await s.rect("core.chrome.bar");
    assert.equal(bar.height, TITLE_BAR_HEIGHT, `${app.name}: the title bar row is ${bar.height} points high, want ${TITLE_BAR_HEIGHT}`);
    const header = await s.rect("core.card.header", 0);
    assert.equal(header.height, CARD_HEADER_HEIGHT, `${app.name}: the card header is ${header.height} points high, want ${CARD_HEADER_HEIGHT}`);
    const chip = await s.rect("core.project-tab", 0);
    assert.equal(chip.height, PROJECT_CHIP_HEIGHT, `${app.name}: the top-bar project chip is ${chip.height} points high, want ${PROJECT_CHIP_HEIGHT}`);
    const tab = await s.rect("core.space-tab", 0);
    assert.equal(tab.height, SPACE_TAB_HEIGHT, `${app.name}: the space tab is ${tab.height} points high, want ${SPACE_TAB_HEIGHT}`);

    for (const mode of ["dark", "light"]) {
      await s.run("core.settings.theme", { name: "midnight", mode });
      await s.presented();
      const { refreshRate } = await s.get("host.window");
      const gap = 1000 / refreshRate;
      const recording = await s.record({ frames: 1 });
      const start = (await s.presented()).displayed;
      let displayed = start;
      while (displayed - start < gap) displayed = (await s.presented()).displayed;
      const stopped = await recording.stop({ after: start });
      requireNoLostStills(recording.judge(), `the ${mode} recording`);
      const files = frames(stopped.frames);
      assert.ok(files.length >= 1, `${app.name}: the ${mode} recording holds no frame`);
      const frame = readFrame(files[0]);
      // A point near the bottom edge of the bar, clear of the text and the controls that the bar draws in its middle and at its ends.
      const point = { x: bar.x + 2, y: bar.y + bar.height - 4 };
      const [r, g, b] = pixelAt(frame, point);
      const want = hslToRgb(MIDNIGHT_TITLE_BAR[mode]);
      const got = [r, g, b];
      const off = got.some((value, index) => Math.abs(value - want[index]) > COLOUR_TOLERANCE);
      assert.equal(off, false, `${app.name}: the ${mode} title bar pixel is rgb(${got.join(", ")}), the design --bg2 is rgb(${want.join(", ")})`);
    }
  });
}
