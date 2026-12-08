// Selects the unreadable file of the system that runs the tests: the mode of the file on macOS and Linux (./darwin/unreadable-file.mjs and
// ./linux/unreadable-file.mjs), and the access list of the file on Windows, where Node gives the mode of a file only as the read-only
// attribute, which stops no read (./windows/unreadable-file.mjs).
const modules = new Map([["darwin", "./darwin/unreadable-file.mjs"], ["linux", "./linux/unreadable-file.mjs"], ["win32", "./windows/unreadable-file.mjs"]]);
if (!modules.has(process.platform)) throw new Error(`no unreadable file of the system ${process.platform}`);
const implementation = await import(modules.get(process.platform));

export const { UNREADABLE_CODE, lockFile, unlockFile } = implementation;
/** The name of the system that runs the tests, as the os field of package.json names it. */
export const SYSTEM = process.platform;
