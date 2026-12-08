// Selects the read-only folder of the system that runs the tests: the mode of the folder, and the immutable attribute for a user that
// overrides the mode, on macOS and Linux (../read-only-folder.mjs), and the access list of the folder on Windows, where the mode of a
// folder stops no removal (./windows/read-only-folder.mjs).
const implementation = process.platform === "win32" ? await import("./windows/read-only-folder.mjs") : await import("../read-only-folder.mjs");

export const { lockFolder, unlockFolder } = implementation;
