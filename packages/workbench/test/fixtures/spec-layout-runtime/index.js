// The runtime of the page of the spec layout cases (packages/workbench/test/spec-layout-cases.test.mjs): no native host, as the browser
// runtime (apps/browser/runtime/index.js), and the same clock. It imports no workbench module, so the workbench modules that read the
// runtime load after it.
import { platformClock } from "@soksak/plugin-api/log-batch.js";

export const host = null;
export const clock = platformClock;
export const page = null;
