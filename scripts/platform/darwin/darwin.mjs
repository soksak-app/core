// The macOS implementation of the platform operations of scripts/platform/platform.js. The selector loads this module only when an
// operation runs for the platform `darwin`.
import { execFile } from 'node:child_process';
import { realpathSync } from 'node:fs';
import { promisify } from 'node:util';
import { macosMinimum } from '../../macos-minimum.mjs';

export { executableFile, programFile } from '../unix/program-file.mjs';

export { applicationArtifact, applicationExecutables, verifyApplicationArtifact } from './artifacts.mjs';
export { crashReports, listProcesses, openApplication, openDisplaySession, quitApplication, removeEndedDisplaySession, runNativeTests, waitForLockRelease }
  from './end-to-end.mjs';
export { processExecutable } from './process-executable.mjs';
export { kernelLog, kernelLogCommand, memoryState } from './signal-end.mjs';
export { flockWait as processLockWait, launchdServices as processServices, sampleProcess as processStacks } from '@soksak/window-check/stall-sample.mjs';

/**
 * The folder of the temporary folders of a test run. The temporary folder of the user has 49 bytes, which leaves the sockets of the
 * host tests too little room, so the folders lie in `/tmp`, with its symbolic links resolved so that the path a test resolves has the
 * same length.
 */
export function processFolderRoot() {
  return realpathSync('/tmp');
}

/** The variables of the temporary folder of a process of a test run: TMPDIR, which ends with `/` as the system sets it. */
export function temporaryFolderVariables(folder) {
  return { TMPDIR: `${folder}/` };
}

/** The native layer of the main-thread audit: the darwin layer, whose C code the macOS SDK compiles. */
export function mainThreadLayer() {
  return 'darwin';
}

/**
 * The JSON AST of clang for the Objective-C translation unit `file`, compiled as cgo compiles the darwin layer: with blocks, with the
 * modules of the Apple frameworks (`#import <Cocoa/Cocoa.h>`) and for the macOS minimum of the Makefile, without warnings. With
 * `filter`, the dump holds each declaration whose name contains `filter` as a JSON object of its own (`-ast-dump-filter`).
 */
export async function nativeSyntaxTree(file, { cwd, defines, includes, filter }) {
  const args = ['-x', 'objective-c', '-fmodules', '-fblocks', `-mmacosx-version-min=${macosMinimum()}`, '-w', '-fsyntax-only',
    '-Xclang', '-ast-dump=json', ...(filter === undefined ? [] : ['-Xclang', `-ast-dump-filter=${filter}`]), ...defines,
    ...includes.flatMap((folder) => ['-I', folder]), file];
  const { stdout } = await promisify(execFile)('clang', args, { cwd, encoding: 'utf8', maxBuffer: 1 << 30 });
  return stdout;
}
