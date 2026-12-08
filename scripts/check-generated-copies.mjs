// Checks that each generated copy tracked in the repository is byte-identical to what its source produces now.
// The Go sok module embeds copies of three declarations (Makefile target copy-sok-json), packages/soksak/dist is the
// output of tsc over packages/soksak/src, and the view component kit of plugin-api holds the shapes, the stylesheet and the icons of the
// form components of the workbench (scripts/generate-view-ui.mjs), and the generated blocks of the component files of each workbench are what
// docs/spec/components/<family>.json gives (scripts/generate-components.mjs). A copy that differs from its source is a defect of the tracked state,
// so the check fails and names each file. The check writes the dist output into a temporary folder and removes it before it exits.
import { execFileSync } from 'node:child_process';
import { existsSync, mkdtempSync, readFileSync, readdirSync, rmSync } from 'node:fs';
import { createRequire } from 'node:module';
import { tmpdir } from 'node:os';
import { join, relative } from 'node:path';
import { fileURLToPath } from 'node:url';
import { emitDomReference } from '../packages/soksak/scripts/emit-dom-reference.mjs';
import { viewUiFindings } from './generate-view-ui.mjs';
import { componentFindings } from './generate-components.mjs';

const ROOT = fileURLToPath(new URL('../', import.meta.url));

/** The source of each copy that the Go sok module embeds, as [source, copy] paths from the repository root. */
export const SOK_COPIES = [
  ['packages/workbench/workbench.json', 'packages/sok/go/src/workbench.json'],
  ['packages/workbench/shortcuts.json', 'packages/sok/go/src/shortcuts.json'],
  ['docs/spec/cases/plugin-categories.json', 'packages/sok/go/src/plugin-categories.json'],
];

/** Lists the files below a folder as paths relative to it, sorted. */
export function filesUnder(folder, prefix = '') {
  return readdirSync(join(folder, prefix), { withFileTypes: true })
    .flatMap((entry) => (entry.isDirectory() ? filesUnder(folder, join(prefix, entry.name)) : [join(prefix, entry.name)]))
    .sort();
}

/** Returns one finding per copy whose bytes differ from its source, or that is missing. */
export function copyFindings(root, pairs = SOK_COPIES) {
  const findings = [];
  for (const [source, copy] of pairs) {
    if (!existsSync(join(root, copy))) {
      findings.push(`${copy}: the tracked copy is missing; its source is ${source}`);
      continue;
    }
    if (!readFileSync(join(root, source)).equals(readFileSync(join(root, copy)))) {
      findings.push(`${copy}: the tracked copy differs from its source ${source}`);
    }
  }
  return findings;
}

/**
 * Compiles packages/soksak/src with the tsc of its own dependencies into a temporary folder and returns one finding per
 * file of packages/soksak/dist whose bytes differ from the compiled file, or that the compile does not produce.
 */
export function distFindings(root) {
  const pkg = join(root, 'packages/soksak');
  const require = createRequire(join(pkg, 'package.json'));
  const tscPackage = require.resolve('typescript/package.json');
  const tsc = join(tscPackage, '..', JSON.parse(readFileSync(tscPackage, 'utf8')).bin.tsc);
  const out = mkdtempSync(join(tmpdir(), 'soksak-dist-check-'));
  try {
    execFileSync(process.execPath, [tsc, '-p', join(pkg, "tsconfig.json"), '--outDir', out], { stdio: 'pipe' });
    emitDomReference(join(out, 'dom.d.ts'));
    const dist = join(pkg, 'dist');
    const built = filesUnder(out);
    const tracked = filesUnder(dist);
    const findings = [];
    for (const file of built) {
      const shown = relative(root, join(dist, file));
      if (!tracked.includes(file)) {
        findings.push(`${shown}: the tracked copy is missing; the source compiles to it`);
      } else if (!readFileSync(join(out, file)).equals(readFileSync(join(dist, file)))) {
        findings.push(`${shown}: the tracked copy differs from the output of packages/soksak/src`);
      }
    }
    for (const file of tracked) {
      if (!built.includes(file)) findings.push(`${relative(root, join(dist, file))}: no source of packages/soksak/src compiles to it`);
    }
    return findings;
  } finally {
    rmSync(out, { recursive: true, force: true });
  }
}

/** Runs the four comparisons under root and returns the findings. */
export async function generatedCopyFindings(root = ROOT) {
  return [...copyFindings(root), ...distFindings(root), ...await viewUiFindings(root), ...componentFindings(root)];
}

if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) {
  const findings = await generatedCopyFindings();
  if (findings.length > 0) {
    for (const finding of findings) console.error(`check-generated-copies: ${finding}`);
    console.error(`Generated copies check failed: ${findings.length} findings. Regenerate with make copy-sok-json, pnpm -F soksak build, node scripts/generate-view-ui.mjs and node scripts/generate-components.mjs.`);
    process.exit(1);
  }
  console.log('Generated copies check passed: the tracked copies match their sources.');
}
