// The member palette of the themes (F1987-6.99, docs/spec/settings.md#theme): member-<k> is the k-th hue of MEMBER_HUES at the alpha of
// acc-soft (0x2b) over the card color of the mode, an opaque color, as the design draws a soft fill of the accent under a border of the
// accent (.prog). Run with node to write the tokens into packages/workbench/workbench.json and its copies; it starts no process.
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

/** The hues of the member colors 0 to 5, theme tokens of every mode. */
export const MEMBER_HUES = Object.freeze(["rail", "ok", "focus", "fail", "warn", "no"]);

/** The alpha of acc-soft, the soft fill of the design over which its text stays fg. */
const SOFT = 0x2b / 255;

const channels = (hex) => [1, 3, 5].map((at) => parseInt(hex.slice(at, at + 2), 16));

/** The color of hue at the alpha of acc-soft over base, both #rrggbb, as #rrggbb. */
export function memberColor(hue, base) {
  const under = channels(base);
  return `#${channels(hue).map((value, at) => Math.round(value * SOFT + under[at] * (1 - SOFT)).toString(16).padStart(2, "0")).join("")}`;
}

const luminance = (hex) => {
  const [r, g, b] = channels(hex).map((value) => {
    const c = value / 255;
    return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
};

/** The WCAG contrast ratio of two #rrggbb colors. */
export function contrast(a, b) {
  const [high, low] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (high + 0.05) / (low + 0.05);
}

/** The text of the declaration text with the member tokens of every mode of every theme after bg0, and the names in themeTokens. */
export function withMemberPalette(text) {
  const declaration = JSON.parse(text);
  let out = text.replace(/,\n *"member-\d": "#[0-9a-f]{6}"/g, "").replace(/\n {4}"--member-\d",/g, "");
  let at = 0;
  for (const theme of declaration.themes) {
    for (const mode of ["dark", "light"]) {
      const c = theme[mode];
      const line = `"bg0": "${c.bg0}"`;
      const found = out.indexOf(line, at);
      if (found < 0) throw new Error(`theme ${theme.name} ${mode} has no bg0 line`);
      const indent = out.slice(out.lastIndexOf("\n", found) + 1, found);
      const added = MEMBER_HUES.map((hue, k) => `,\n${indent}"member-${k}": "${memberColor(c[hue], c.card)}"`).join("");
      out = `${out.slice(0, found + line.length)}${added}${out.slice(found + line.length)}`;
      at = found + line.length + added.length;
    }
  }
  const after = '\n    "--fg2-inv",';
  if (!out.includes(after)) throw new Error("themeTokens has no --fg2-inv");
  return out.replace(after, `${after}${MEMBER_HUES.map((_, k) => `\n    "--member-${k}",`).join("")}`);
}

const COPIES = ["packages/workbench", "packages/host/go/src", "packages/host/rust/src", "packages/sok/go/src", "packages/workbench-mygo/src", "packages/workbench-gpuikit/src"];

if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) {
  const root = fileURLToPath(new URL("../", import.meta.url));
  const text = withMemberPalette(readFileSync(join(root, "packages/workbench/workbench.json"), "utf8"));
  JSON.parse(text);
  for (const copy of COPIES) writeFileSync(join(root, copy, "workbench.json"), text);
  console.log(`Wrote the member palette into ${COPIES.length} declarations.`);
}
