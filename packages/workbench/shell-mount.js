// Mounts the shell of the workbench page, the component shell of components-shell.js, before the first script of the body. Every module
// that reads an element of the shell imports this module first, so the shell stands before that module reads it.
import { shell } from "./components-shell.js";

document.body.prepend(shell(document));
