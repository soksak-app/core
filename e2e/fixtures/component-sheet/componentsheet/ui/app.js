// The surface of the component sheet fixture. It publishes the two statuses that the Badge and Status components of the sheet read,
// with the values of the form components section of the design (docs/design/settings-projects-plugins.html), and registers each declared command of the
// sheet with an empty answer, because the sheet's actions do nothing.
import { createExpose } from "@soksak/plugin-api";
import { createViewBridge, createViewReporter } from "@soksak/plugin-api/view";

const bridge = createViewBridge({
  handler: window.webkit.messageHandlers["sok-view"],
  report: createViewReporter({ reportError: window.reportError.bind(window), console: window.console }),
});
const expose = createExpose({
  register: bridge.exposure.register, reply: bridge.exposure.reply, changed: bridge.exposure.changed,
  report: (text) => bridge.runtime.error("componentsheet exposure", text),
  onRequest: (answer) => bridge.runtime.native.on("exposure-request", answer),
}, () => window.sokSurface.declarations);

// default: a static status value has no change to observe, so its subscription has nothing to release.
const fixed = (value) => [() => value, () => () => {}];

// The state badges of the design, in the order of the list below: installed ok, differs warn, absent neutral, override acc and
// follows global neutral. The design draws the absent badge in the error tone, which the Badge does not have: the tones are ok, warn, acc and neutral, and the error color belongs to the one error display
// path (AGENTS.md). So the absent badge takes neutral: the one declared difference from the design.
const [badges, subscribeBadges] = fixed([
  { label: "설치됨", tone: "ok" },
  { label: "다름", tone: "warn" },
  { label: "없음", tone: "neutral" },
  { label: "재정의", tone: "acc" },
  { label: "전역 따름", tone: "neutral" },
]);
await expose.status("componentsheet.badges", badges, subscribeBadges);

// The integration rows of the design, mcp and hook1, both in the state diff.
const [rows, subscribeRows] = fixed([
  { id: "mcp", label: "MCP 등록", path: "~/.claude.json", state: "diff" },
  { id: "hook1", label: "훅 · Claude", path: "~/.claude/settings.json", state: "diff" },
]);
await expose.status("componentsheet.status", rows, subscribeRows);

for (const name of ["componentsheet.act", "componentsheet.search", "componentsheet.chip", "componentsheet.status.fix"]) {
  await expose.command(name, () => ({}));
}
