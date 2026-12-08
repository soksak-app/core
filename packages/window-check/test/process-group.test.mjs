import assert from "node:assert/strict";
import test from "node:test";

import { runningMembers } from "../process-group.mjs";

// The case of a group that a signal ends, which only macOS and Linux have, is in process-cases.mjs.

test("does not count a member that is exiting as running", () => {
  // The kernel marks a process that is trying to exit (P_WEXIT). The measured exiting member of F292-58 counted as running under a
  // zombie-only check and failed a passing test.
  assert.deepEqual(runningMembers(10, [{ pid: 11, state: "exiting" }, { pid: 13, state: "zombie" }]), []);
  assert.deepEqual(runningMembers(10, [{ pid: 14, state: "running" }, { pid: 15, state: "exiting" }]), [{ pid: 14, state: "running" }]);
});

