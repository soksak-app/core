// The markup of the workbench page after its start mounted the shell, the component shell of components-shell.js that shell-mount.js
// mounts as the first import of the page. A test that builds the page in JSDOM starts from this markup, as JSDOM runs no module script.
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { JSDOM } from "jsdom";

// The shell is loaded when a test asks for the markup, not when this module is imported: components-shell.js imports the page graph,
// whose modules read the host of the page when they are evaluated (host.js, page-log.js), so a test that imports this module before it
// selects its page wire must not evaluate them without a host.
const load = createRequire(import.meta.url);

const source = readFileSync(new URL("../../index.html", import.meta.url), "utf8");

/** The markup of index.html with the shell mounted before the first script of its body. */
export function pageMarkup() {
  const dom = new JSDOM(source);
  const { shell } = load("../../components-shell.js");
  dom.window.document.body.prepend(shell(dom.window.document));
  return dom.serialize();
}
