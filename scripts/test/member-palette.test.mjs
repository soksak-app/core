// The member palette (F1987-6.99, docs/spec/settings.md#theme): a Card of a member color 0-5 stands on the token member-<k> of the theme,
// the k-th hue of rail, ok, focus, fail, warn and no at the alpha of acc-soft (0x2b) over card, with a border of the hue, as the design draws
// a soft fill of the accent (acc-soft) under a border of the accent (.prog). The tokens are derived by scripts/generate-member-palette.mjs,
// and the text fg on each keeps a contrast of 4.5:1 or more. This test reads the declarations and the sources; it starts no process.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { MEMBER_HUES, memberColor, contrast } from "../generate-member-palette.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const read = (path) => readFileSync(join(REPOSITORY, path), "utf8");
const DECLARATION = JSON.parse(read("packages/workbench/workbench.json"));
const COPIES = ["packages/host/go/src", "packages/host/rust/src", "packages/sok/go/src", "packages/workbench-mygo/src", "packages/workbench-gpuikit/src"];

test("every theme declares member-0 to member-5 in both modes, derived from its hues, with fg on each at 4.5:1 or more", () => {
  assert.deepEqual(MEMBER_HUES, ["rail", "ok", "focus", "fail", "warn", "no"]);
  for (const k of [0, 1, 2, 3, 4, 5]) assert.ok(DECLARATION.themeTokens.includes(`--member-${k}`), `themeTokens lacks --member-${k}`);
  for (const theme of DECLARATION.themes) {
    for (const mode of ["dark", "light"]) {
      const c = theme[mode];
      MEMBER_HUES.forEach((hue, k) => {
        assert.equal(c[`member-${k}`], memberColor(c[hue], c.card), `${theme.name} ${mode} member-${k}`);
        assert.ok(contrast(c.fg, c[`member-${k}`]) >= 4.5, `${theme.name} ${mode} fg on member-${k}`);
      });
    }
  }
  for (const copy of COPIES) assert.equal(read(`${copy}/workbench.json`), read("packages/workbench/workbench.json"), copy);
});

test("every host reads the member tokens into its palette", () => {
  for (const k of [0, 1, 2, 3, 4, 5]) {
    assert.ok(read("packages/workbench/theme-tokens.js").includes(`"--member-${k}": c["member-${k}"]`), `tokensOf member-${k}`);
    assert.ok(read("packages/workbench-mygo/src/components_palette.go").includes(`Member${k}: color("member-${k}")`), `mygo member-${k}`);
    assert.ok(read("packages/workbench-gpuikit/src/components.rs").includes(`member_${k}: color("member-${k}")?`), `gpuikit member-${k}`);
  }
});

test("a Card of a member color stands on member-<k> under a border of the hue, and the tone end draws over it", () => {
  const spec = JSON.parse(read("docs/spec/components/generic.json"));
  const card = spec.components.find((each) => each.name === "genericCard");
  const color = card.params.find((param) => param.name === "color");
  assert.deepEqual(color, { name: "color", kind: "choice", values: ["none", "0", "1", "2", "3", "4", "5"], default: "none" });
  const at = (modifier, value) => card.modifiers.findIndex((each) => each.modifier === modifier && each.value === value);
  MEMBER_HUES.forEach((hue, k) => {
    assert.deepEqual(card.modifiers[at("color", String(k))].look, { background: `member-${k}`, border: hue });
    assert.ok(at("color", String(k)) < at("tone", "end"), "the tone end comes after the colors");
  });
  const css = read("packages/workbench/app.css");
  assert.ok(css.includes('.spec-card[data-color="2"]{background:var(--member-2);border-color:var(--focus)}'), "page member 2");
  assert.match(read("packages/workbench-mygo/src/components_generic.go"), /if color == "2" \{\n\t\trow\.Background\(s\.palette\.Member2\)\.BorderColor\(s\.palette\.Focus\)/);
  assert.match(read("packages/workbench-gpuikit/src/components_generic.rs"), /member_2/);
});
