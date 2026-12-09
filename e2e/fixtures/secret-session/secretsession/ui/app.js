// The entry of the secret session probe view: it connects the view bridge and starts the probe.
import { createViewBridge, createViewReporter } from "@soksak/plugin-api/view";
import { startSecretSession } from "./secret-session.js";

const bridge = createViewBridge({
  handler: window.webkit.messageHandlers["sok-view"],
  report: createViewReporter({ reportError: window.reportError.bind(window), console: window.console }),
});
await startSecretSession({ bridge });
