// A recording answers projectOpen as the host of one window does (packages/host/go/src/projects.go ProjectOpen): the window owns every
// project that it opens, an open of a project that projectShown has not committed answers staged true, an open of a committed project
// answers staged false, and projectRelease ends the ownership. Without this reply a recording of the projects switch stopped at its first
// projectOpen, and every later call of the page was refused (docs/spec/cases/page-wire/README.md).
import assert from "node:assert/strict";
import test from "node:test";

process.env.PAGE_WIRE_RECORD = "page-wire-record-project-open";
const { SHAPE } = await import("./runtime/page-wire.js");

test("a recording answers projectOpen with the ownership of one window", () => {
  const replies = SHAPE.recordReplies;
  assert.equal(typeof replies.projectOpen, "function", "a recording has no known reply for projectOpen");
  const open = (id) => replies.projectOpen({ name: "projectOpen", payload: { id, root: `/work/${id}`, separate: true, geometry: null } });
  assert.deepEqual(open("prj-one"), { result: { local: true, staged: true } });
  replies.projectShown({ name: "projectShown", payload: { project: { id: "prj-one", root: "/work/prj-one", title: "one" } } });
  assert.deepEqual(open("prj-one"), { result: { local: true, staged: false } });
  assert.deepEqual(open("prj-two"), { result: { local: true, staged: true } });
  replies.projectRelease({ name: "projectRelease", payload: "prj-one" });
  assert.deepEqual(open("prj-one"), { result: { local: true, staged: true } });
});
