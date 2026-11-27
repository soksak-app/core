#!/usr/bin/env node
// Fetches the fonts of the settings font list from their upstream releases and places them in packages/workbench/fonts.
//
//   node scripts/fetch-fonts.mjs <work directory> [--python <interpreter with fontTools>]
//
// Each release is pinned by its release URL and its sha256; a download whose sha256 differs is refused and nothing is written.
// The TrueType files are the registered faces of the mygo host (CoreText reads no woff2). The woff2 of D2Coding is converted from its ttf with fontTools, without recalculating the head timestamp so that the conversion repeats
// byte for byte (the release ships no woff2). Every output is checked against
// its pinned sha256. The work directory receives the downloaded releases; it is not part of the repository.
// The license file of each font is written next to the font, with the source of the font and its version (docs/spec/settings.md#pages).

import { createHash } from "node:crypto";
import { execFileSync } from "node:child_process";
import { mkdirSync, readFileSync, writeFileSync, existsSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const fontsDir = join(root, "packages", "workbench", "fonts");

const releases = {
  "jetbrains-mono": {
    url: "https://github.com/JetBrains/JetBrainsMono/releases/download/v2.304/JetBrainsMono-2.304.zip",
    sha256: "6f6376c6ed2960ea8a963cd7387ec9d76e3f629125bc33d1fdcd7eb7012f7bbf",
    project: "JetBrains Mono 2.304 (https://github.com/JetBrains/JetBrainsMono, release v2.304)",
  },
  "d2coding": {
    url: "https://github.com/naver/d2codingfont/releases/download/VER1.4.0/D2Coding-Ver1.4.0-20261003.zip",
    sha256: "17e2da5e2879006eb725b87943f7988736ef8b6c9f8b84bc8e3bdbcb8dd46744",
    project: "D2Coding Ver 1.4.0 (https://github.com/naver/d2codingfont, release VER1.4.0)",
  },
};

// Outputs: the file in the font folder, the release it comes from, and its pinned sha256.
const outputs = [
  { file: "JetBrainsMono-Regular.woff2", from: "jetbrains-mono", entry: "fonts/webfonts/JetBrainsMono-Regular.woff2", sha256: "a9cb1cd82332b23a47e3a1239d25d13c86d16c4220695e34b243effa999f45f2" },
  { file: "D2Coding-Regular.woff2", from: "d2coding", entry: "D2Coding/D2Coding-Ver1.4.0-20261003.ttf", convert: true, sha256: "76def7a188d179bb51e626731f6c2583e31b4ca37175175ed6f319aa713d951c" },
  { file: "JetBrainsMono-Regular.ttf", from: "jetbrains-mono", entry: "fonts/ttf/JetBrainsMono-Regular.ttf", sha256: "a0bf60ef0f83c5ed4d7a75d45838548b1f6873372dfac88f71804491898d138f" },
  { file: "D2Coding-Regular.ttf", from: "d2coding", entry: "D2Coding/D2Coding-Ver1.4.0-20261003.ttf", sha256: "d5f2b6bf5b1826cfbf3734c70582f0cd42ea2e1d6c2636ae681b612bc9c5682f" },
  { file: "OFL-JetBrainsMono.txt", from: "jetbrains-mono", entry: "OFL.txt", sha256: "30f0c136e3c88e422d0791acd97238870f9054a9729bc34cf2ff0d4ed8cac4ad" },
  { file: "OFL-D2Coding.txt", from: "d2coding", entry: "OFL.txt", sha256: "1807e8dec4d65f474cbf9be39f5e2254ecb81702babc320749e272ea66ffcc69" },
];

const sha256 = (bytes) => createHash("sha256").update(bytes).digest("hex");

const workDir = resolve(process.argv[2] ?? "");
if (!process.argv[2]) throw new Error("usage: node scripts/fetch-fonts.mjs <work directory> [--python <interpreter>]");
const pythonIndex = process.argv.indexOf("--python");
const python = pythonIndex > 0 ? process.argv[pythonIndex + 1] : "python3";
mkdirSync(workDir, { recursive: true });

const releaseFiles = {};
for (const [name, releaseFile] of Object.entries(releases)) {
  const path = join(workDir, `${name}.zip`);
  if (!existsSync(path) || sha256(readFileSync(path)) !== releaseFile.sha256) {
    const response = await fetch(releaseFile.url);
    if (!response.ok) throw new Error(`download of ${releaseFile.url} failed: ${response.status}`);
    writeFileSync(path, Buffer.from(await response.arrayBuffer()));
  }
  const bytes = readFileSync(path);
  if (sha256(bytes) !== releaseFile.sha256) throw new Error(`sha256 of ${releaseFile.url} is ${sha256(bytes)}, want ${releaseFile.sha256}`);
  releaseFiles[name] = path;
}

const extracted = {};
for (const output of outputs) {
  const releasePath = releaseFiles[output.from];
  if (!extracted[output.from]) {
    extracted[output.from] = join(workDir, `${output.from}-extracted`);
    execFileSync("unzip", ["-o", "-q", releasePath, "-d", extracted[output.from]]);
  }
  const source = join(extracted[output.from], output.entry);
  let bytes;
  if (output.convert) {
    const converted = join(workDir, output.file);
    execFileSync(python, ["-c", "import sys; from fontTools.ttLib import TTFont; f = TTFont(sys.argv[1], recalcTimestamp=False); f.flavor = 'woff2'; f.save(sys.argv[2])", source, converted]);
    bytes = readFileSync(converted);
  } else {
    bytes = readFileSync(source);
  }
  const digest = sha256(bytes);
  if (!output.sha256) throw new Error(`no pinned sha256 for ${output.file}: its digest is ${digest}`);
  if (digest !== output.sha256) throw new Error(`sha256 of ${output.file} is ${digest}, want ${output.sha256}`);
  mkdirSync(fontsDir, { recursive: true });
  writeFileSync(join(fontsDir, output.file), bytes);
}

const notice = [
  "# Font notices",
  "",
  "The settings font list of the workbench uses these fonts. Each is licensed under the SIL Open Font License, Version 1.1; its full text is in the file named below it.",
  "",
  `- JetBrains Mono: ${releases["jetbrains-mono"].project}, files JetBrainsMono-Regular.woff2 (from fonts/webfonts) and JetBrainsMono-Regular.ttf (from fonts/ttf), license OFL-JetBrainsMono.txt.`,
  `- D2Coding: ${releases.d2coding.project}, files D2Coding-Regular.woff2 (converted to woff2 from D2Coding-Ver1.4.0-20261003.ttf) and D2Coding-Regular.ttf (the same file), license OFL-D2Coding.txt.`,
  "",
].join("\n");
writeFileSync(join(fontsDir, "NOTICE.md"), notice);
console.log(`fonts written to ${fontsDir}`);
