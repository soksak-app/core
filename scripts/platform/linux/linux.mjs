// The Linux implementation of the platform operations of scripts/platform/platform.js. The selector loads this module only when an
// operation runs for the platform `linux`; an operation that this module does not export throws PlatformOperationNotImplemented.
import { execFile } from 'node:child_process';
import { createHash } from 'node:crypto';
import { mkdirSync, readdirSync, readFileSync, realpathSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { promisify } from 'node:util';

export { applicationArtifact, applicationExecutables, verifyApplicationArtifact } from './artifacts.mjs';
export { listProcesses, quitApplication, waitForLockRelease } from './end-to-end.mjs';
export { processExecutable } from './process-executable.mjs';
export { executableFile, programFile } from '../unix/program-file.mjs';
export { openDisplaySession, removeEndedDisplaySession } from './session.mjs';
export { kernelLog, kernelLogCommand, memoryState } from './signal-end.mjs';

/**
 * The folder of the temporary folders of a test run: `/tmp` with its symbolic links resolved, as on macOS, so that the sockets of
 * the host tests keep the same room under the limit of a socket path on every unix system.
 */
export function processFolderRoot() {
  return realpathSync('/tmp');
}

/** The variables of the temporary folder of a process of a test run: TMPDIR, which ends with `/` as on macOS. */
export function temporaryFolderVariables(folder) {
  return { TMPDIR: `${folder}/` };
}

// The sources of the Linux library that use GNU declarations of the C library define _GNU_SOURCE before their first include. The
// precompiled header is read before the first line of a unit, so it and every unit are compiled with _GNU_SOURCE.
const GNU = '-D_GNU_SOURCE';
const SYSTEM_INCLUDE = /^\s*#\s*include\s*<[^>]+>/gm;
let libraryFlags;
const precompiled = new Map();

/** The compiler flags of the Linux library and of its toolkit packages, which pkg-config reads from soksak-linux.pc. */
function linuxLibraryFlags() {
  libraryFlags ??= promisify(execFile)('pkg-config', ['--cflags', '--static', 'soksak-linux'], { encoding: 'utf8' })
    .then(({ stdout }) => stdout.trim().split(/\s+/).filter(Boolean), (error) => {
      throw new Error(`pkg-config finds no soksak-linux, which make -C packages/native builds: ${error.stderr || error.message}`, { cause: error });
    });
  return libraryFlags;
}

/**
 * The precompiled header of the system headers that the C sources and headers of the folders `includes` and `file` include with
 * angle brackets, in the order in which they include them, built once in the folder `cwd` for each set of headers, so the units of
 * one folder share it.
 */
function systemHeaders(file, { cwd, defines, includes }, flags) {
  const texts = [];
  for (const folder of includes) {
    for (const name of readdirSync(folder).filter((entry) => /\.[ch]$/.test(entry)).sort()) texts.push(readFileSync(join(folder, name), 'utf8'));
  }
  texts.push(readFileSync(join(cwd, file), 'utf8'));
  const lines = [...new Set(texts.flatMap((text) => text.match(SYSTEM_INCLUDE) ?? []).map((line) => line.trim()))];
  const header = `${lines.join('\n')}\n`;
  const key = createHash('sha256').update(JSON.stringify([cwd, defines, header])).digest('hex').slice(0, 16);
  if (!precompiled.has(key)) {
    const folder = join(cwd, '.system-headers');
    mkdirSync(folder, { recursive: true });
    const source = join(folder, `${key}.h`);
    const output = `${source}.pch`;
    writeFileSync(source, header);
    precompiled.set(key, (async () => {
      await promisify(execFile)('clang', ['-x', 'c-header', '-std=gnu11', '-w', GNU, ...defines, ...flags, source, '-o', output],
        { cwd, encoding: 'utf8' });
      return output;
    })());
  }
  return precompiled.get(key);
}

/** The native layer of the main-thread audit: the Linux layer, whose C code GTK 3 and WebKitGTK 4.1 compile. */
export function mainThreadLayer() {
  return 'linux';
}

/**
 * The JSON AST of clang for the C translation unit `file`, compiled as the Makefile of packages/native compiles the Linux library:
 * GNU C11 with the flags of soksak-linux.pc, without warnings. The system headers come from a precompiled header, so the dump holds
 * the declarations of the unit and of the headers that it includes from `includes`: a dump with the declarations of GTK and
 * WebKitGTK holds about 300 MB of text for one unit, and a declaration that a precompiled header holds is not dumped. With `filter`,
 * the dump holds each declaration whose name contains `filter`, also one that the precompiled header holds, as a JSON object of its
 * own (`-ast-dump-filter`).
 */
export async function nativeSyntaxTree(file, { cwd, defines, includes, filter }) {
  const flags = await linuxLibraryFlags();
  const header = await systemHeaders(file, { cwd, defines, includes }, flags);
  const args = ['-x', 'c', '-std=gnu11', '-w', '-fsyntax-only', GNU, ...defines, '-include-pch', header, '-Xclang', '-ast-dump=json',
    ...(filter === undefined ? [] : ['-Xclang', `-ast-dump-filter=${filter}`]), ...includes.flatMap((folder) => ['-I', folder]), ...flags, file];
  const { stdout } = await promisify(execFile)('clang', args, { cwd, encoding: 'utf8', maxBuffer: 1 << 30 });
  return stdout;
}
