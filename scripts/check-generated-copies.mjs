// Checks that each generated copy tracked in the repository is byte-identical to what its source produces now.
// The Go sok module embeds copies of three declarations (Makefile target copy-sok-json), packages/soksak/dist is the
// output of tsc over packages/soksak/src, and the view component kit of plugin-api holds the shapes, the stylesheet and the icons of the
// form components of the workbench (scripts/generate-view-ui.mjs), and the generated blocks of the component files of each workbench are what
// docs/spec/components/<family>.json gives (scripts/generate-components.mjs). A copy that differs from its source is a defect of the tracked state,
// so the check fails and names each file. The check writes the dist output into a temporary folder and removes it before it exits.
import { execFileSync } from 'node:child_process';
import { copyFileSync, existsSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { tmpdir } from 'node:os';
import { join, relative } from 'node:path';
import { fileURLToPath } from 'node:url';
import { emitDomReference } from '../packages/soksak/scripts/emit-dom-reference.mjs';
import { viewUiFindings } from './generate-view-ui.mjs';
import { isProgram } from "./program.mjs";
import { componentFindings, typescriptCompiler } from './generate-components.mjs';

const ROOT = fileURLToPath(new URL('../', import.meta.url));

/** The source of each copy that the Go sok module embeds, as [source, copy] paths from the repository root. */
export const SOK_COPIES = [
  ['packages/workbench/workbench.json', 'packages/sok/go/src/workbench.json'],
  ['packages/workbench/shortcuts.json', 'packages/sok/go/src/shortcuts.json'],
  ['docs/spec/cases/plugin-categories.json', 'packages/sok/go/src/plugin-categories.json'],
];

/**
 * The copies of workbench.json that a Go embed and a Rust crate read inside their own package: the host libraries and the two native
 * workbenches. Each is byte-equal to packages/workbench/workbench.json, as the sok copy is.
 */
export const WORKBENCH_COPIES = [
  ['packages/workbench/workbench.json', 'packages/host/go/src/workbench.json'],
  ['packages/workbench/workbench.json', 'packages/host/rust/src/workbench.json'],
  ['packages/workbench/workbench.json', 'packages/workbench-gpuikit/src/workbench.json'],
  ['packages/workbench/workbench.json', 'packages/workbench-mygo/src/workbench.json'],
];

/** Every tracked declaration copy that the check compares with its source: the sok copies and the workbench copies. */
export const DECLARATION_COPIES = [...SOK_COPIES, ...WORKBENCH_COPIES];

/** Lists the files below a folder as paths relative to it, sorted. */
export function filesUnder(folder, prefix = '') {
  return readdirSync(join(folder, prefix), { withFileTypes: true })
    .flatMap((entry) => (entry.isDirectory() ? filesUnder(folder, join(prefix, entry.name)) : [join(prefix, entry.name)]))
    .sort();
}

/** Returns one finding per copy whose bytes differ from its source, or that is missing. */
export function copyFindings(root, pairs = DECLARATION_COPIES) {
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

/** Writes each declaration copy from its source, so a copy that differs is replaced by the bytes of its source (--write). */
export function writeCopies(root, pairs = DECLARATION_COPIES) {
  for (const [source, copy] of pairs) copyFileSync(join(root, source), join(root, copy));
}

// The declarations of the custom elements of the plugin binding, which a view of TypeScript reads.
const ELEMENT_DECLARATIONS = 'packages/plugin-api/ui-elements.d.ts';

/**
 * Type-checks files (name → text) together with the tsc of the repository in strict mode against the DOM of the browser, and returns
 * one finding per error line of tsc. A view of TypeScript reads the declarations of the plugin binding so, and so the check finds a
 * declaration that TypeScript refuses.
 */
export function declarationFindings(root, files) {
  const folder = mkdtempSync(join(tmpdir(), 'soksak-declarations-'));
  try {
    for (const [name, text] of Object.entries(files)) writeFileSync(join(folder, name), text);
    execFileSync(process.execPath, [typescriptCompiler(root), '--noEmit', '--strict', '--target', 'ES2022', '--lib', 'ES2022,DOM', '--module', 'nodenext',
      '--moduleResolution', 'nodenext', ...Object.keys(files)], { cwd: folder, stdio: 'pipe' });
    return [];
  } catch (error) {
    if (error.status === undefined || error.stdout === undefined) throw error;
    const lines = String(error.stdout).split('\n').filter((line) => line.trim() !== '');
    if (lines.length === 0) throw error;
    return lines;
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
}

/**
 * Compiles packages/soksak/src with the tsc of its own dependencies into a temporary folder and returns one finding per
 * file of packages/soksak/dist whose bytes differ from the compiled file, or that the compile does not produce.
 */
export function distFindings(root) {
  const pkg = join(root, 'packages/soksak');
  const tsc = typescriptCompiler(root);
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

/** Runs the four comparisons and the type check of the element declarations under root and returns the findings. */
export async function generatedCopyFindings(root = ROOT) {
  const declarations = { 'ui-elements.d.ts': readFileSync(join(root, ELEMENT_DECLARATIONS), 'utf8') };
  return [...copyFindings(root), ...distFindings(root), ...await viewUiFindings(root), ...componentFindings(root),
    ...declarationFindings(root, declarations).map((finding) => `${ELEMENT_DECLARATIONS}: ${finding}`)];
}

if (isProgram(import.meta.url)) {
  // --write writes the declaration copies from their sources first; the other outputs have their own generators.
  if (process.argv.includes('--write')) writeCopies(ROOT);
  const findings = await generatedCopyFindings();
  if (findings.length > 0) {
    for (const finding of findings) console.error(`check-generated-copies: ${finding}`);
    console.error(`Generated copies check failed: ${findings.length} findings. Regenerate with node scripts/check-generated-copies.mjs --write, pnpm -F soksak build, node scripts/generate-view-ui.mjs and node scripts/generate-components.mjs.`);
    process.exit(1);
  }
  console.log('Generated copies check passed: the tracked copies match their sources.');
}
