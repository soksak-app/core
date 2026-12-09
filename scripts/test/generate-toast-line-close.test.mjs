// The close control of the line form of a toast (F1987-7.51, docs/spec/host-parity.md#components-from-one-spec): on an inverted surface
// every foreground token is inverted too, so the close control of the inverted line takes the inverted secondary foreground fg2-inv, the
// theme token that relates to bg as fg2 relates to fg (docs/spec/settings.md#theme), and the page, mygo and gpuikit draw it from the
// component toastLineClose of docs/spec/components/toast.json.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const read = (path) => readFileSync(join(REPOSITORY, path), "utf8");
const DECLARATION = JSON.parse(read("packages/workbench/workbench.json"));

/** The hue, the saturation and the lightness of a hex color, each 0 to 1 (the hue in degrees). */
function hsl(hex) {
  const n = parseInt(hex.slice(1, 7), 16);
  const [r, g, b] = [(n >> 16) & 255, (n >> 8) & 255, n & 255].map((v) => v / 255);
  const max = Math.max(r, g, b), min = Math.min(r, g, b), l = (max + min) / 2;
  if (max === min) return [0, 0, l];
  const d = max - min;
  const s = l > 0.5 ? d / (2 - max - min) : d / (max + min);
  const h = max === r ? (g - b) / d + (g < b ? 6 : 0) : max === g ? (b - r) / d + 2 : (r - g) / d + 4;
  return [h * 60, s, l];
}

test("every theme declares fg2-inv in both modes, bg moved toward fg by the lightness that fg2 moves fg toward bg", () => {
  assert.ok(DECLARATION.themeTokens.includes("--fg2-inv"), "themeTokens lacks --fg2-inv");
  for (const theme of DECLARATION.themes) {
    for (const mode of ["dark", "light"]) {
      const c = theme[mode];
      assert.match(c["fg2-inv"] ?? "", /^#[0-9a-f]{6}$/, `${theme.name} ${mode} has no fg2-inv`);
      const [, , fg] = hsl(c.fg), [, , bg] = hsl(c.bg), [hue, saturation, fg2] = hsl(c.fg2);
      const [h, s, l] = hsl(c["fg2-inv"]);
      // The hex value rounds each channel, so the lightness may differ by half a step of 255 and the hue and the saturation a little more.
      assert.ok(Math.abs(l - (bg - (fg2 - fg))) < 0.01, `${theme.name} ${mode} fg2-inv lightness ${l} is not ${bg - (fg2 - fg)}`);
      assert.ok(Math.abs(s - saturation) < 0.04, `${theme.name} ${mode} fg2-inv saturation ${s} is not ${saturation}`);
      assert.ok(Math.abs(h - hue) < 4, `${theme.name} ${mode} fg2-inv hue ${h} is not ${hue}`);
    }
  }
  assert.ok(read("packages/workbench/theme-tokens.js").includes('"--fg2-inv": c["fg2-inv"]'), "tokensOf gives --fg2-inv no value");
  assert.ok(read("packages/workbench-mygo/src/components_palette.go").includes('Fg2Inv: color("fg2-inv")'), "the mygo palette has no Fg2Inv");
  assert.ok(read("packages/workbench-gpuikit/src/components.rs").includes('fg2_inv: color("fg2-inv")?'), "the gpuikit palette has no fg2_inv");
});

const toastSpec = () => Object.fromEntries(JSON.parse(read("docs/spec/components/toast.json")).components.map((component) => [component.name, component]));

test("the close control of the line is toastLineClose, the close control of a toast in the inverted foregrounds", () => {
  const spec = toastSpec();
  const close = spec.toastClose, line = spec.toastLineClose;
  assert.ok(line, "toast.json lacks toastLineClose");
  assert.equal(line.look.color, "fg2-inv");
  // The hover of the close control is fg on inset, so on the inverted line it is bg on the inset of bg.
  assert.deepEqual(line.states, [{ state: "hover", look: { color: "bg", background: { alpha: "inset-mix", of: "bg" } }, design: close.states[0].design }]);
  assert.deepEqual([line.element, line.role, line.parts, line.look.icon, line.look.radius, line.behaviors],
    [close.element, close.role, close.parts, close.look.icon, close.look.radius, close.behaviors]);
  assert.equal(line.targets.page.class, "toast-line__close");
});

test("the page, mygo and gpuikit draw the close control of the line from toastLineClose", () => {
  const css = read("packages/workbench/app.css");
  assert.ok(css.includes("button.toast-line__close{") && css.includes("color:var(--fg2-inv)"), "app.css has no generated toastLineClose rule");
  assert.ok(read("packages/workbench/notice-view.js").includes("toastLineCloseElement("), "notice-view.js does not draw toastLineCloseElement");
  const go = read("packages/workbench-mygo/src/errors_screen.go");
  assert.ok(go.includes("s.toastLineClose(c,"), "errors_screen.go does not call s.toastLineClose");
  assert.ok(read("packages/workbench-mygo/src/components_errors.go").includes("s.palette.Fg2Inv"), "mygo toastLineClose does not draw Fg2Inv");
  const screens = read("packages/workbench-gpuikit/src/screens.rs");
  assert.ok(screens.includes("ToastLineClose::new("), "screens.rs does not call ToastLineClose::new");
  assert.ok(read("packages/workbench-gpuikit/src/components_errors.rs").includes(".fg2_inv"), "gpuikit ToastLineClose does not draw fg2_inv");
});
