// The view of the component sheet fixture: it publishes the two statuses that the Badge and the Status items of the sheet read
// (componentsheet.badges and componentsheet.status), with the values of the form-component section of the settings design, and
// registers the commands of the sheet, which answer an empty object and change nothing.
import { createExpose } from "@soksak/plugin-api";
import { createViewBridge, createViewReporter } from "@soksak/plugin-api/view";

const BADGES = [
  { label: "설치됨", tone: "ok" }, { label: "다름", tone: "warn" }, { label: "없음", tone: "err" },
  { label: "재정의", tone: "acc" }, { label: "전역 따름", tone: "neutral" },
];
const PARTS = [{ id: "mcp", label: "MCP 등록", path: "~/.claude.json", state: "differs" }];

const bridge = createViewBridge({
  handler: window.webkit.messageHandlers["sok-view"],
  report: createViewReporter({ reportError: window.reportError.bind(window), console: window.console }),
});
const expose = createExpose({
  register: bridge.exposure.register,
  reply: bridge.exposure.reply,
  changed: bridge.exposure.changed,
  report: (text) => bridge.runtime.error("componentsheet exposure", text),
  onRequest: (answer) => bridge.runtime.native.on("exposure-request", answer),
}, () => window.sokSurface.declarations);
// The values do not change, so no subscriber is ever called.
await expose.status("componentsheet.badges", () => BADGES, () => () => {});
await expose.status("componentsheet.status", () => PARTS, () => () => {});
for (const name of ["componentsheet.act", "componentsheet.search", "componentsheet.chip", "componentsheet.status.fix"]) {
  await bridge.commands.register(name, () => ({}));
}
