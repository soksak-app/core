// The file system path of a file URL with forward slashes. The pathname of a URL is no path on Windows (`/D:/...`), so a
// script that finds a file beside its module takes the path through this function on every system.
import { fileURLToPath } from "node:url";

/** The path of the file URL url with forward slashes; options are those of fileURLToPath. */
export function urlPath(url, options) {
  return fileURLToPath(url, options).replaceAll("\\", "/");
}
