// The one text rule of an absolute path of an operating system (docs/spec/hosts.md#absolute-paths). A host writes such a path with
// the path interface of its own system, and a page, which runs in a web view or a browser, cannot read which system that is, so the
// rule accepts the absolute form of each system that a host runs on: a POSIX path that starts with /, and a Windows path that starts
// with a drive letter, a colon and a separator, or with \\ and a name (a UNC share or the \\?\ prefix). The forms that name no
// absolute folder on either system are refused: // (implementation-defined on POSIX), /<letter>: (the path of a file URL with a drive
// letter), a drive letter without a separator (relative to the current folder of that drive letter), a single \ at the start (relative
// to the drive letter of the current folder), and a NUL byte.
export function isAbsolutePath(path) {
  if (typeof path !== "string" || path.includes("\u0000")) return false;
  if (path.startsWith("/")) return !path.startsWith("//") && !/^\/[A-Za-z]:/.test(path);
  return /^(?:[A-Za-z]:[\\/]|\\\\[^\\/])/.test(path);
}
