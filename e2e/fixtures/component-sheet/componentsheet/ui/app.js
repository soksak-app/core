// The surface of the component sheet fixture. It publishes the two statuses that the Badge and Status components of the sheet read,
// with the values of the form components section of the design (settings-36 11.html), and registers each declared command of the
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

// The state badges of the design: 설치됨 ok, 다름 warn, 없음 and 전역 따름 neutral, 재정의 acc. The design draws 없음 in the error tone,
// which the spec never uses for a setup state badge (docs/spec/settings.md#controls), so the sheet declares the spec tone: the one
// declared difference from the design. The error color is reserved for the one error display path (AGENTS.md).
const [badges, subscribeBadges] = fixed([
  { label: "설치됨", tone: "ok" },
  { label: "다름", tone: "warn" },
  { label: "없음", tone: "neutral" },
  { label: "재정의", tone: "acc" },
  { label: "전역 따름", tone: "neutral" },
]);
await expose.status("componentsheet.badges", badges, subscribeBadges);

// The integration rows of the design: MCP 등록 and 훅 · Claude, both 다름.
const [rows, subscribeRows] = fixed([
  { id: "mcp", label: "MCP 등록", path: "~/.claude.json", state: "diff" },
  { id: "hook1", label: "훅 · Claude", path: "~/.claude/settings.json", state: "diff" },
]);
await expose.status("componentsheet.status", rows, subscribeRows);

for (const name of ["componentsheet.act", "componentsheet.search", "componentsheet.chip", "componentsheet.status.fix"]) {
  await expose.command(name, () => ({}));
}
