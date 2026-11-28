// The state badge of a setup part has one table, read by the agents page and the status rows (docs/spec/settings.md#agents).
import assert from "node:assert/strict";
import test from "node:test";
import { setupStateBadge } from "../setup-badge.js";

const cases = [
  [{ part: "skill", state: "ok" }, ["설치됨", "ok"]],
  [{ part: "skill", state: "missing", reason: "skill differs" }, ["다름", "warn"]],
  [{ part: "mcp", state: "missing", reason: "differs" }, ["다름", "warn"]],
  [{ part: "mcp", state: "missing", reason: "absent" }, ["없음", "err"]],
  [{ part: "path", state: "missing", reason: "absent", enabled: true }, ["없음", "err"]],
  [{ part: "hook", state: "error", error: "unreadable" }, ["오류", "err"]],
  [{ part: "path", state: "ok", enabled: false }, ["사용 안 함", "neutral"]],
];

for (const [part, [text, tone]] of cases) {
  test(`a setup part in state ${part.state} (${part.reason ?? "no reason"}) shows ${text} with tone ${tone}`, () => {
    const badge = setupStateBadge(part);
    assert.deepEqual([badge.text, badge.tone], [text, tone]);
  });
}

test("a setup part in a state outside the table is rejected, not drawn with a guessed badge", () => {
  assert.throws(() => setupStateBadge({ part: "hook", state: "missing" }), /setup part hook has state missing and reason none/);
});
