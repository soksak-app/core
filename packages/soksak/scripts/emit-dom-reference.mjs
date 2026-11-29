/**
 * Put the DOM lib reference back into `dist/dom.d.ts`.
 *
 * `src/dom.ts` carries `/// <reference lib="dom" />` and the build needs it —
 * `lib` in tsconfig.json is `ES2019` alone. tsc does not copy the directive
 * into the declaration file, so a consumer that compiles without the DOM lib
 * reads `HTMLElement` in the public types and fails. The core runs and
 * typechecks with no DOM; only the view needs one.
 *
 * The root check of the generated copies calls `emitDomReference` on the
 * output of its own compile, so both the build and the check apply one rule.
 */
import { readFileSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

/** Prepends the DOM reference to the declaration file at `file` when the file lacks it. */
export function emitDomReference(file) {
  const line = '/// <reference lib="dom" />';
  const text = readFileSync(file, 'utf8');
  if (!text.startsWith(line)) writeFileSync(file, `${line}\n${text}`);
}

// import.meta.main names the entry module through the resolved path, so a run through a linked folder writes the file as a direct run does.
if (import.meta.main) {
  emitDomReference(fileURLToPath(new URL('../dist/dom.d.ts', import.meta.url)));
}
