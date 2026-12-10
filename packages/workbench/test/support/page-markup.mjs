// The markup of the workbench page after its start mounted the shell, the component shell of components-shell.js that shell-mount.js
// mounts as the first import of the page. A test that builds the page in JSDOM starts from this markup, as JSDOM runs no module script.
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { JSDOM } from "jsdom";

// The shell is loaded when the markup is first asked for, not when a test file imports this module: the page modules behind it read the
// host of the runtime once, so a test selects its page wire before it asks for the markup.
const require = createRequire(import.meta.url);

const source = readFileSync(new URL("../../index.html", import.meta.url), "utf8");

/** The markup of index.html with the shell mounted before the first script of its body. */
export function pageMarkup() {
  const dom = new JSDOM(source);
  const { shell } = require("../../components-shell.js");
  dom.window.document.body.prepend(shell(dom.window.document));
  return dom.serialize();
}
