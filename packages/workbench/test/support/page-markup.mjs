// The markup of the workbench page after its start mounted the shell, the component shell of components-shell.js that shell-mount.js
// mounts as the first import of the page. A test that builds the page in JSDOM starts from this markup, as JSDOM runs no module script.
import { readFileSync } from "node:fs";
import { JSDOM } from "jsdom";
import { shell } from "../../components-shell.js";

const source = readFileSync(new URL("../../index.html", import.meta.url), "utf8");

/** The markup of index.html with the shell mounted before the first script of its body. */
export function pageMarkup() {
  const dom = new JSDOM(source);
  dom.window.document.body.prepend(shell(dom.window.document));
  return dom.serialize();
}
