// The state badge of a setup part, read by every setup row of the web host (docs/spec/settings.md#agents). Both the agents page and
// the status rows draw their setup parts through this one table.

/** The icon of each tone: ok and warn have a design icon, err and neutral none. */
const TONE_ICON = { ok: "badge-ok", warn: "badge-warn", err: null, neutral: null };

/**
 * The label, tone and icon of the state badge of a setup part: a part in state error shows Error with tone err; a path part switched off
 * shows Off with tone neutral; a part in state ok shows Installed with tone ok; a differing part shows Differs with tone warn; a part with
 * reason absent shows None with tone err. A state outside this table throws, so no row is drawn with a guessed badge.
 */
export function setupStateBadge(part) {
  const badge = (text, tone) => ({ text, tone, icon: TONE_ICON[tone] });
  if (part.state === "error") return badge("오류", "err");
  if (part.part === "path" && part.enabled === false) return badge("사용 안 함", "neutral");
  if (part.state === "ok") return badge("설치됨", "ok");
  if (part.state === "missing" && part.reason?.endsWith("differs") === true) return badge("다름", "warn");
  if (part.state === "missing" && part.reason?.endsWith("absent") === true) return badge("없음", "err");
  // default: a part without a reason is named as none in the error text.
  throw new Error(`setup part ${part.part} has state ${part.state} and reason ${part.reason ?? "none"}`);
}
